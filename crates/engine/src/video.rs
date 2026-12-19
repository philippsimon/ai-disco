//! Music videos and beat-synced visuals on 1..n screens, also on other
//! computers. Screens are web pages (`video.html`) that the engine serves on
//! the local network; they follow the engine's show clock, so screens on
//! several computers stay in sync. A screen shows its crop of one large
//! virtual canvas, which makes video walls across several monitors.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::analysis::{Analysis, SectionKind};
use crate::library::Track;
use crate::lights::Look;

/// Music video file types. Screens play them in the WebView: mp4, m4v and
/// webm everywhere, mov and mkv depending on the platform's codecs.
pub use crate::library::VIDEO_EXTENSIONS;

/// Part of the virtual canvas, all values 0..1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        }
    }
}

impl Crop {
    /// Column `i` of `n` equal columns (horizontal video wall).
    pub fn column(i: usize, n: usize) -> Self {
        let n = n.max(1) as f64;
        Self {
            x: i as f64 / n,
            y: 0.0,
            w: 1.0 / n,
            h: 1.0,
        }
    }

    /// Clamped to the canvas, at least 1% wide and high.
    pub fn clamped(self) -> Self {
        let w = self.w.clamp(0.01, 1.0);
        let h = self.h.clamp(0.01, 1.0);
        Self {
            x: self.x.clamp(0.0, 1.0 - w),
            y: self.y.clamp(0.0, 1.0 - h),
            w,
            h,
        }
    }
}

/// What a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ScreenContent {
    /// Music video when there is one, visuals otherwise.
    #[default]
    VideoOrVisuals,
    /// Only generated visuals.
    Visuals,
    /// Karaoke: the song's lyrics over dimmed visuals.
    Lyrics,
}

/// Artistic look of lyrics on a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum LyricsStyle {
    /// Two lines at the bottom, the sung part wiped in the show colour.
    #[default]
    Classic,
    /// One glowing line that breathes with the beat.
    Neon,
    /// The current word big in the centre (kinetic typography).
    Kinetic,
    /// A scrolling column of lines, the current one sharp and large.
    Flow,
    /// Huge bold capitals, a word per row, each word in its own palette
    /// colour, words appear as they are sung (concert poster look).
    Poster,
}

/// How the word being sung is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WordHighlight {
    None,
    #[default]
    Glow,
    Underline,
    /// A ball bouncing from word to word.
    Ball,
}

/// Lyrics on a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LyricsDisplay {
    pub style: LyricsStyle,
    pub highlight: WordHighlight,
    /// Also show lyrics over videos and visuals (other contents).
    pub overlay: bool,
}

/// One output screen (a monitor here or on another computer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    /// Short id used in the screen URL.
    pub id: String,
    pub name: String,
    pub crop: Crop,
    pub content: ScreenContent,
    #[serde(default)]
    pub lyrics: LyricsDisplay,
    /// Projection mapping (#117): where the picture's corners go on the
    /// screen, top-left, top-right, bottom-right, bottom-left, as fractions
    /// of the screen. `None` fills the screen.
    #[serde(default)]
    pub corners: Option<Corners>,
}

/// Four corner points `[x, y]`, fractions of the screen.
pub type Corners = [[f64; 2]; 4];

/// Corners kept near the screen (a corner may reach half a screen past
/// the edge); `None` for non-numbers.
pub fn clamp_corners(c: Corners) -> Option<Corners> {
    if c.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    Some(c.map(|p| p.map(|v| v.clamp(-0.5, 1.5))))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VideoSettings {
    /// Extra folder with music videos named like the songs.
    pub video_dir: Option<PathBuf>,
    pub screens: Vec<Screen>,
    /// Secret in screen URLs; screens without it see nothing.
    pub key: String,
    /// Beat flashes over videos and visuals.
    pub effects: bool,
    /// Now-playing, wish and info overlays on every screen.
    pub overlays: Overlays,
    /// Folder of royalty-free VJ loops for the clip mix (#115).
    pub loops_dir: Option<PathBuf>,
    /// AI VJ: screens without a music video cut loops on the beat instead
    /// of drawing generated visuals.
    pub clip_mix: bool,
    /// Live camera on the screens (#116), off by default.
    pub camera: Camera,
}

/// Where the live camera appears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CameraMode {
    /// Small picture in a corner.
    #[default]
    Pip,
    /// The whole canvas.
    Full,
    /// The whole canvas during choruses, hidden otherwise.
    Chorus,
}

/// Beat-synced camera effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CameraEffect {
    None,
    /// Left half mirrored to the right.
    #[default]
    Mirror,
    /// Four mirrored quarters turning with the beat.
    Kaleidoscope,
    /// Two-tone picture in the song colours.
    Palette,
}

/// Live camera (a webcam of the computer that shows the screen). Screens
/// show a visible "live" mark while the camera is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Camera {
    pub enabled: bool,
    pub mode: CameraMode,
    pub effect: CameraEffect,
}

/// Overlays on the screens: a lower third with the song at its start, a QR
/// code for guest wishes, an info line and a countdown. All off by default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Overlays {
    /// Title and artist for a few seconds when a song starts.
    pub now_playing: bool,
    /// QR code of the guest wish page in a corner (only while guest wishes
    /// are open).
    pub wish_qr: bool,
    /// Wi-Fi hint under the QR code, e.g. "Wi-Fi: Party · Password: disco".
    pub wifi: String,
    /// Info line, e.g. "Buffet opens at 19:00". Empty = off.
    pub info: String,
    /// Local date and time to count down to, `YYYY-MM-DDTHH:MM`. Empty = off.
    pub countdown_to: String,
    /// Shown when the countdown reaches zero, e.g. "Happy New Year!".
    pub countdown_label: String,
}

impl Overlays {
    pub const MAX_TEXT: usize = 120;

    /// Trims texts and cuts them to [`Self::MAX_TEXT`] characters.
    pub fn cleaned(mut self) -> Self {
        for t in [
            &mut self.wifi,
            &mut self.info,
            &mut self.countdown_to,
            &mut self.countdown_label,
        ] {
            *t = t.trim().chars().take(Self::MAX_TEXT).collect();
        }
        self
    }
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            video_dir: None,
            screens: vec![Screen {
                id: "1".into(),
                name: "Screen 1".into(),
                crop: Crop::default(),
                content: ScreenContent::VideoOrVisuals,
                lyrics: LyricsDisplay::default(),
                corners: None,
            }],
            key: String::new(),
            effects: true,
            overlays: Overlays::default(),
            loops_dir: None,
            clip_mix: false,
            camera: Camera::default(),
        }
    }
}

/// Random key for screen URLs.
pub fn new_key() -> String {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).expect("system random");
    hex::encode(b)
}

/// The music video of a song: a file with the same name and a video
/// extension next to the song or in the video folder.
/// A song that is a video itself is its own music video: no file with the
/// same name is needed.
pub fn find_video(track: &Track, video_dir: Option<&Path>) -> Option<PathBuf> {
    if crate::library::is_video_file(&track.path) && track.path.is_file() {
        return Some(track.path.clone());
    }
    let stem = track.path.file_stem()?;
    let dirs = [track.path.parent(), video_dir];
    dirs.into_iter().flatten().find_map(|dir| {
        VIDEO_EXTENSIONS.iter().find_map(|ext| {
            let mut name = stem.to_os_string();
            name.push(".");
            name.push(ext);
            let p = dir.join(name);
            p.is_file().then_some(p)
        })
    })
}

/// A playing deck as screens see it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowDeck {
    pub track_id: String,
    pub title: String,
    pub artist: Option<String>,
    /// Song position in seconds at `ShowFrame::at_ms`.
    pub position: f64,
    /// Mix gain 0..1; screens blend videos with it.
    pub gain: f32,
    pub has_video: bool,
    /// YouTube song (#183): screens embed this video instead of a file.
    pub youtube_id: Option<String>,
    /// Screens load the lyrics from `/api/show/lyrics/{track_id}`.
    pub has_lyrics: bool,
    pub bpm: Option<f64>,
    /// Time of the beat before `position` (for beat-synced visuals).
    pub last_beat: Option<f64>,
    pub section: Option<SectionKind>,
    /// Loudness 0..1 at `position`.
    pub energy: f32,
    /// The song's colours, shared with the light show.
    pub palette: Vec<crate::palette::Rgb>,
    pub palette_source: crate::palette::PaletteSource,
}

/// Show clock and state, pushed to screens about ten times a second.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowFrame {
    /// Server clock (ms) when this frame was taken.
    pub at_ms: f64,
    pub playing: bool,
    pub decks: Vec<ShowDeck>,
    /// Average colour of the light show, 0..1 RGB.
    pub color: [f32; 3],
    pub effects: bool,
    pub strobe_allowed: bool,
    /// Event image chosen for this song section (see `images::choose`).
    pub image: Option<crate::images::ImageCue>,
    /// Id of the permanent corner logo, if any.
    pub watermark: Option<String>,
    /// Overlays to show; `wish_qr` is only on while guest wishes are open.
    pub overlays: Overlays,
    /// A guest's approved dedication for the song that just started.
    pub dedication: Option<crate::requests::Dedication>,
    /// Clip mix for the lead song's section, when the AI VJ is on and the
    /// song has no music video.
    pub vj: Option<crate::vj::VjFrame>,
    /// Live camera, when it is on.
    pub camera: Option<Camera>,
    /// Text of the announcement the MC speaks now.
    pub announcement: Option<String>,
}

/// Builds a deck entry from the mixer's view and the song's analysis.
pub fn show_deck(
    track: Option<&Track>,
    id: &str,
    position: f64,
    gain: f32,
    analysis: Option<&Analysis>,
    has_video: bool,
) -> ShowDeck {
    let last_beat = analysis.and_then(|a| {
        let i = a.beats.partition_point(|b| *b <= position);
        i.checked_sub(1).map(|i| a.beats[i])
    });
    ShowDeck {
        track_id: id.to_string(),
        title: track.map(|t| t.title.clone()).unwrap_or_default(),
        artist: track.and_then(|t| t.artist.clone()),
        position,
        gain,
        has_video,
        youtube_id: None,
        has_lyrics: false,
        bpm: analysis.map(|a| a.bpm),
        last_beat,
        section: analysis
            .and_then(|a| a.section_at(position))
            .map(|s| s.kind),
        energy: analysis.map(|a| a.energy_at(position)).unwrap_or(0.5),
        palette: Vec::new(),
        palette_source: crate::palette::PaletteSource::Lights,
    }
}

/// Average colour of fixture looks (black when there are none).
pub fn average_color(looks: &[Look]) -> [f32; 3] {
    if looks.is_empty() {
        return [0.0; 3];
    }
    let n = looks.len() as f32;
    let mut c = [0.0f32; 3];
    for l in looks {
        let w = l.w * 0.8;
        c[0] += ((l.r + w) * l.dimmer).min(1.0);
        c[1] += ((l.g + w) * l.dimmer).min(1.0);
        c[2] += ((l.b + w) * l.dimmer).min(1.0);
    }
    c.map(|v| v / n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(path: &Path) -> Track {
        Track {
            id: "t".into(),
            path: path.to_path_buf(),
            title: "T".into(),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: 10.0,
        }
    }

    #[test]
    fn finds_video_next_to_song_or_in_video_folder() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("Song One.mp3");
        std::fs::write(&song, b"").unwrap();
        assert_eq!(find_video(&track(&song), None), None);

        let vids = dir.path().join("videos");
        std::fs::create_dir(&vids).unwrap();
        std::fs::write(vids.join("Song One.webm"), b"").unwrap();
        assert_eq!(
            find_video(&track(&song), Some(&vids)),
            Some(vids.join("Song One.webm"))
        );
        // Next to the song wins.
        std::fs::write(dir.path().join("Song One.mp4"), b"").unwrap();
        assert_eq!(
            find_video(&track(&song), Some(&vids)),
            Some(dir.path().join("Song One.mp4"))
        );
    }

    #[test]
    fn a_video_song_is_its_own_music_video() {
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("Clip.mov");
        std::fs::write(&clip, b"").unwrap();
        // A same-named mp4 elsewhere is not needed and not taken.
        let vids = dir.path().join("videos");
        std::fs::create_dir(&vids).unwrap();
        std::fs::write(vids.join("Clip.mp4"), b"").unwrap();
        std::fs::write(dir.path().join("Clip.mp4"), b"").unwrap();
        assert_eq!(find_video(&track(&clip), Some(&vids)), Some(clip));
    }

    #[test]
    fn youtube_songs_have_no_video_file() {
        let yt = crate::youtube::track("dQw4w9WgXcQ", None, None, 10.0);
        assert_eq!(find_video(&yt, None), None);
    }

    #[test]
    fn crops() {
        assert_eq!(
            Crop::column(2, 3),
            Crop {
                x: 2.0 / 3.0,
                y: 0.0,
                w: 1.0 / 3.0,
                h: 1.0
            }
        );
        let c = Crop {
            x: 0.9,
            y: -1.0,
            w: 0.5,
            h: 2.0,
        }
        .clamped();
        assert_eq!(
            c,
            Crop {
                x: 0.5,
                y: 0.0,
                w: 0.5,
                h: 1.0
            }
        );
    }

    #[test]
    fn deck_has_beat_and_section() {
        let a = Analysis {
            version: 1,
            bpm: 120.0,
            bpm_start: None,
            tempo_changes: false,
            beats: vec![0.5, 1.0, 1.5],
            downbeats: vec![0.5],
            energy: vec![0.2; 20],
            sections: vec![],
            duration: 2.0,
            ..Default::default()
        };
        let d = show_deck(None, "x", 1.2, 1.0, Some(&a), false);
        assert_eq!(d.last_beat, Some(1.0));
        assert_eq!(d.bpm, Some(120.0));
        let d = show_deck(None, "x", 0.1, 1.0, Some(&a), false);
        assert_eq!(d.last_beat, None);
    }

    #[test]
    fn overlay_texts_are_trimmed_and_cut() {
        let o = Overlays {
            info: format!("  {}  ", "x".repeat(200)),
            wifi: " Wi-Fi: Party ".into(),
            ..Default::default()
        }
        .cleaned();
        assert_eq!(o.info.len(), Overlays::MAX_TEXT);
        assert_eq!(o.wifi, "Wi-Fi: Party");
        // Older settings files without overlays still load.
        let v: VideoSettings = serde_json::from_str(r#"{"screens":[],"key":"k"}"#).unwrap();
        assert_eq!(v.overlays, Overlays::default());
        assert!(!v.overlays.now_playing);
        assert!(!v.camera.enabled, "the camera is off by default");
    }

    #[test]
    fn corners_are_clamped() {
        let c = clamp_corners([[-2.0, 0.0], [1.0, 0.1], [0.9, 3.0], [0.0, 1.0]]).unwrap();
        assert_eq!(c, [[-0.5, 0.0], [1.0, 0.1], [0.9, 1.5], [0.0, 1.0]]);
        assert_eq!(clamp_corners([[f64::NAN, 0.0]; 4]), None);
        let s: Screen = serde_json::from_str(
            r#"{"id":"1","name":"S","crop":{"x":0,"y":0,"w":1,"h":1},"content":"visuals"}"#,
        )
        .unwrap();
        assert_eq!(s.corners, None, "older settings load without mapping");
    }

    #[test]
    fn average_of_looks() {
        let l = Look {
            dimmer: 1.0,
            r: 1.0,
            g: 0.0,
            b: 0.5,
            w: 0.0,
            ..Default::default()
        };
        assert_eq!(average_color(&[l]), [1.0, 0.0, 0.5]);
        assert_eq!(average_color(&[]), [0.0; 3]);
    }
}
