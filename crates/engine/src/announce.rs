//! AI MC: spoken announcements (welcome, dinner, first dance, last call)
//! at a planned time or by button. The desktop speaks them with a system
//! voice; the engine ducks the music, shows the text on the screens and
//! calms the lights while they run.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::llm::{Effort, Llm, Prompt};

/// Music level while an announcement runs, in dB.
pub const DEFAULT_DUCK_DB: f64 = -18.0;
/// Light level while an announcement runs (fraction of the show).
pub const CALM_LIGHTS: f32 = 0.35;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Announcement {
    pub id: String,
    /// Short label for the DJ, e.g. "Dinner".
    pub title: String,
    /// What is said and shown.
    pub text: String,
    /// Local time "HH:MM" to speak it by itself; None = by button only.
    pub at: Option<String>,
    /// Spoken already (scheduled ones are not repeated).
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct McSettings {
    pub announcements: Vec<Announcement>,
    /// Music level while speaking, in dB.
    pub duck_db: f64,
    /// Show the text on the video screens while speaking.
    pub show_text: bool,
    /// Name of the system voice; None = default voice of the language.
    pub voice: Option<String>,
}

impl Default for McSettings {
    fn default() -> Self {
        Self {
            announcements: Vec::new(),
            duck_db: DEFAULT_DUCK_DB,
            show_text: true,
            voice: None,
        }
    }
}

impl McSettings {
    /// The first scheduled announcement that is due at `minute` (local
    /// minutes after midnight) and not spoken yet. Due means its time has
    /// come within the last 10 minutes, so a late start still speaks it.
    pub fn due(&self, minute: u32) -> Option<&Announcement> {
        self.announcements.iter().find(|a| {
            !a.done
                && !a.text.trim().is_empty()
                && a.at
                    .as_deref()
                    .and_then(crate::volume::parse_hhmm)
                    .is_some_and(|at| (minute + 1440 - at) % 1440 < 10)
        })
    }
}

/// What the screens and the desktop see while an announcement runs.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McStatus {
    /// Text being spoken now.
    pub speaking: Option<String>,
    /// Scheduled announcement the desktop should speak now.
    pub due: Option<Announcement>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Written {
    /// The announcement, ready to be read aloud.
    text: String,
}

const SYSTEM: &str = "You are the MC of a private party (wedding, birthday, company party). \
Write one short announcement that a DJ reads aloud through the speakers: warm, clear, \
at most three sentences, no emojis, no stage directions, easy to speak. \
Answer as JSON {\"text\": \"...\"}.";

/// Lets the AI write an announcement for `what` (e.g. "dinner is served")
/// at `occasion`, in `language` (e.g. "de").
pub async fn write(
    llm: &Llm,
    occasion: &str,
    what: &str,
    language: &str,
) -> Result<String, crate::ai::AiError> {
    let user = format!(
        "Occasion: {}\nAnnouncement: {what}\nLanguage: {language}",
        if occasion.trim().is_empty() {
            "a party"
        } else {
            occasion
        }
    );
    let w: Written = llm
        .parse(&Prompt {
            system: SYSTEM,
            catalogue: "",
            user: &user,
            effort: Effort::Low,
            max_tokens: 600,
        })
        .await?;
    let text = w.text.trim().to_string();
    if text.is_empty() {
        return Err(crate::ai::AiError::Output("empty announcement".into()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(id: &str, at: Option<&str>, done: bool) -> Announcement {
        Announcement {
            id: id.into(),
            title: id.into(),
            text: "Dinner is served".into(),
            at: at.map(Into::into),
            done,
        }
    }

    #[test]
    fn scheduled_announcements_are_due_once_within_ten_minutes() {
        let s = McSettings {
            announcements: vec![
                a("btn", None, false),
                a("dinner", Some("19:30"), false),
                a("old", Some("19:30"), true),
            ],
            ..Default::default()
        };
        assert_eq!(s.due(19 * 60 + 29), None);
        assert_eq!(s.due(19 * 60 + 30).unwrap().id, "dinner");
        assert_eq!(s.due(19 * 60 + 39).unwrap().id, "dinner");
        assert_eq!(s.due(19 * 60 + 40), None);
        let late = McSettings {
            announcements: vec![a("midnight", Some("23:58"), false)],
            ..Default::default()
        };
        assert!(late.due(3).is_some(), "across midnight");
    }
}
