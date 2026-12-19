//! Update check: asks GitHub Releases for a newer version of the chosen
//! channel. The desktop shows it as a chip; on Windows and the Linux AppImage
//! the Tauri shell downloads and, after the DJ confirms, installs it
//! (src-tauri/src/updater.rs, ADR-0011, #101).

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Which releases count as updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    /// Final releases only.
    #[default]
    Stable,
    /// Also `vX.Y.Z-test` pre-releases (for testers).
    Test,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateSettings {
    /// Look for new versions at start and once a day.
    pub check: bool,
    pub channel: Channel,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check: true,
            channel: Channel::Stable,
        }
    }
}

/// A newer release.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    /// Release page with notes and installers.
    pub url: String,
    pub test: bool,
}

/// One entry of the GitHub releases API.
#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub html_url: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
}

/// `v1.2.3` or `1.2.3-test` → ((1, 2, 3), is_test). Other tags (e.g.
/// `main-latest`) are not versions.
pub fn parse_version(tag: &str) -> Option<((u32, u32, u32), bool)> {
    let v = tag.strip_prefix('v').unwrap_or(tag);
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let test = match pre {
        None => false,
        Some("test") => true,
        Some(_) => return None,
    };
    let mut parts = core.split('.').map(|p| p.parse::<u32>().ok());
    let n = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() {
        return None;
    }
    Some((n, test))
}

/// The newest release of the channel that is newer than `current`. A test
/// build of a version is older than its final release.
pub fn newest(releases: &[Release], current: &str, channel: Channel) -> Option<UpdateInfo> {
    let rank = |(n, test): ((u32, u32, u32), bool)| (n, !test);
    let (cur, cur_test) = parse_version(current)?;
    let best = releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| parse_version(&r.tag_name).map(|v| (v, r)))
        .filter(|((_, test), _)| channel == Channel::Test || !test)
        .max_by_key(|(v, _)| rank(*v))?;
    if rank(best.0) <= rank((cur, cur_test)) {
        return None;
    }
    let ((n, test), r) = best;
    Some(UpdateInfo {
        version: format!("{}.{}.{}{}", n.0, n.1, n.2, if test { "-test" } else { "" }),
        url: r.html_url.clone(),
        test,
    })
}

const RELEASES: &str = "https://api.github.com/repos/philippsimon/ai-disco/releases?per_page=30";
const USER_AGENT: &str = concat!("AI Disco/", env!("CARGO_PKG_VERSION"));

/// Asks GitHub for the releases (no account or token needed).
pub fn check(channel: Channel) -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let releases: Vec<Release> = client
        .get(RELEASES)
        .header("Accept", "application/vnd.github+json")
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;
    Ok(newest(&releases, env!("CARGO_PKG_VERSION"), channel))
}

impl crate::Engine {
    pub fn update_settings_get(&self) -> UpdateSettings {
        self.settings().updates
    }

    pub fn set_update_settings(&self, u: UpdateSettings) {
        self.update_settings(|s| s.updates = u);
    }

    /// The newer release, if the check is on and one exists.
    pub fn check_for_update(&self) -> Result<Option<UpdateInfo>, String> {
        let u = self.settings().updates;
        if !u.check {
            return Ok(None);
        }
        check(u.channel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            html_url: format!("https://github.com/philippsimon/ai-disco/releases/tag/{tag}"),
            draft: false,
            prerelease: tag.contains('-'),
        }
    }

    #[test]
    fn versions_parse() {
        assert_eq!(parse_version("v0.3.0"), Some(((0, 3, 0), false)));
        assert_eq!(parse_version("0.10.2-test"), Some(((0, 10, 2), true)));
        assert_eq!(parse_version("main-latest"), None);
        assert_eq!(parse_version("v1.2.3-beta"), None);
    }

    #[test]
    fn stable_channel_ignores_test_builds() {
        let r = [rel("v0.2.0"), rel("v0.3.0-test"), rel("main-latest")];
        assert_eq!(newest(&r, "0.2.0", Channel::Stable), None);
        let u = newest(&r, "0.2.0", Channel::Test).unwrap();
        assert_eq!(u.version, "0.3.0-test");
        assert!(u.test);
    }

    #[test]
    fn final_release_beats_its_test_build() {
        let r = [rel("v0.3.0-test"), rel("v0.3.0"), rel("v0.2.0")];
        let u = newest(&r, "0.3.0-test", Channel::Test).unwrap();
        assert_eq!(u.version, "0.3.0");
        assert_eq!(newest(&r, "0.3.0", Channel::Test), None);
        assert_eq!(
            newest(&r, "0.4.0", Channel::Stable),
            None,
            "never a downgrade"
        );
    }
}
