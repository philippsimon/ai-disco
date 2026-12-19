//! Local song database: one human-readable YAML file per song with what the
//! app knows about it (tags, tempo, sections, notes) and its light scenes,
//! one per DMX rig. People can read and edit the files; the app keeps
//! unknown edits to notes and scenes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::analysis::{Analysis, SectionKind};
use crate::library::Track;
use crate::lights::figures::{Cue, LightPlan, SectionPlan};
use crate::lights::PatchedFixture;

/// A section as stored for people to read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionSummary {
    pub start: f64,
    pub end: f64,
    pub kind: SectionKind,
    pub energy: f32,
}

/// Draft scenes come from the AI; the DJ approves them after the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SceneStatus {
    #[default]
    Draft,
    Approved,
}

/// Where a scene came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SceneOrigin {
    /// Planned by the AI from the rig description.
    #[default]
    Ai,
    /// Changed by the AI on the DJ's request.
    Revised,
    /// Adapted by the AI from a scene for another rig.
    Adapted,
}

/// Which figures fixtures show in one section kind. Fixtures by name,
/// channels by number (from 1), figures by range name ("#3" if unnamed).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SceneSection {
    pub section: Option<SectionKind>,
    pub idea: String,
    /// Look from the look library, if the scene uses one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub look: String,
    /// Target the moving heads point at in this section, if any.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub target: String,
    pub change_every_bars: u32,
    pub dark: Vec<String>,
    pub cues: Vec<SceneCue>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SceneCue {
    pub fixture: String,
    pub channel: usize,
    pub figures: Vec<String>,
}

/// The light scene of a song for one rig.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LightScene {
    /// Rig hash (see `lightplan::rig_hash`).
    pub rig: String,
    /// The rig's fixtures, for people reading the file.
    pub rig_fixtures: Vec<String>,
    pub status: SceneStatus,
    pub origin: SceneOrigin,
    /// The DJ's change requests, oldest first.
    pub requests: Vec<String>,
    pub sections: Vec<SceneSection>,
}

/// Everything known about one song.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SongRecord {
    pub id: String,
    pub file: PathBuf,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub duration_secs: f64,
    pub bpm: Option<f64>,
    pub sections: Vec<SectionSummary>,
    /// Detected start of the music and mix-out point, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected_cue_in: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected_cue_out: Option<f64>,
    /// The DJ's own start and mix-out points; they win over the detected ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue_in: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue_out: Option<f64>,
    /// Free notes by the DJ.
    pub notes: String,
    pub scenes: Vec<LightScene>,
}

impl SongRecord {
    pub fn scene(&self, rig: u64) -> Option<&LightScene> {
        let key = rig_key(rig);
        self.scenes.iter().find(|s| s.rig == key)
    }

    /// The newest approved scene for another rig (to adapt it).
    pub fn approved_elsewhere(&self, rig: u64) -> Option<&LightScene> {
        let key = rig_key(rig);
        self.scenes
            .iter()
            .rev()
            .find(|s| s.rig != key && s.status == SceneStatus::Approved)
    }
}

pub fn rig_key(rig: u64) -> String {
    format!("{rig:016x}")
}

/// Rounds to `digits` decimals, so files show 251.2 and not 251.20000000000002.
fn round(v: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v * k).round() / k
}

/// Label of a range: its name, or "#n" if it has none.
pub fn range_label(index: usize, name: &str) -> String {
    if name.trim().is_empty() {
        format!("#{}", index + 1)
    } else {
        name.trim().to_string()
    }
}

/// A plan in readable form.
pub fn scene_sections(plan: &LightPlan, patch: &[PatchedFixture]) -> Vec<SceneSection> {
    let name = |f: usize| patch.get(f).map(|p| p.name.clone()).unwrap_or_default();
    plan.sections
        .iter()
        .map(|s| SceneSection {
            section: Some(s.kind),
            idea: s.idea.clone(),
            look: s.look.clone(),
            target: s.target.clone(),
            change_every_bars: s.change_every_bars,
            dark: s.dark.iter().map(|f| name(*f)).collect(),
            cues: s
                .cues
                .iter()
                .map(|c| SceneCue {
                    fixture: name(c.fixture),
                    channel: c.channel + 1,
                    figures: c
                        .ranges
                        .iter()
                        .filter_map(|r| {
                            let range = patch
                                .get(c.fixture)?
                                .profile
                                .channels
                                .get(c.channel)?
                                .ranges
                                .get(*r)?;
                            Some(range_label(*r, &range.name))
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

/// Resolves a readable scene against the rig (unknown names are dropped).
pub fn scene_plan(sections: &[SceneSection], patch: &[PatchedFixture]) -> LightPlan {
    let fixture = |n: &str| patch.iter().position(|f| f.name.trim() == n.trim());
    LightPlan {
        sections: sections
            .iter()
            .filter_map(|s| {
                Some(SectionPlan {
                    kind: s.section?,
                    idea: s.idea.clone(),
                    look: s.look.clone(),
                    target: s.target.clone(),
                    change_every_bars: s.change_every_bars,
                    dark: s.dark.iter().filter_map(|n| fixture(n)).collect(),
                    cues: s
                        .cues
                        .iter()
                        .filter_map(|c| {
                            let fi = fixture(&c.fixture)?;
                            let ci = c.channel.checked_sub(1)?;
                            let ranges = &patch[fi].profile.channels.get(ci)?.ranges;
                            Some(Cue {
                                fixture: fi,
                                channel: ci,
                                ranges: c
                                    .figures
                                    .iter()
                                    .filter_map(|label| {
                                        ranges
                                            .iter()
                                            .enumerate()
                                            .position(|(ri, r)| range_label(ri, &r.name) == *label)
                                    })
                                    .collect(),
                            })
                        })
                        .collect(),
                })
            })
            .collect(),
    }
    .validated(patch)
}

/// A new scene for a plan made for `patch`.
pub fn new_scene(
    plan: &LightPlan,
    patch: &[PatchedFixture],
    rig: u64,
    origin: SceneOrigin,
) -> LightScene {
    LightScene {
        rig: rig_key(rig),
        rig_fixtures: patch.iter().map(|f| f.name.clone()).collect(),
        status: SceneStatus::Draft,
        origin,
        requests: Vec::new(),
        sections: scene_sections(plan, patch),
    }
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.chars().count() >= 60 {
            break;
        }
    }
    out.trim_end_matches('-').to_string()
}

/// The song files. Without a folder (tests) it only keeps records in memory.
#[derive(Default)]
pub struct SongDb {
    dir: Option<PathBuf>,
    songs: HashMap<String, (PathBuf, SongRecord)>,
    /// Rigs that scenes were made for, by rig key (`rigs/<key>.yaml`).
    rigs: HashMap<String, Vec<PatchedFixture>>,
}

/// A stored rig: the patch a scene was made for.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RigFile {
    rig: String,
    patch: Vec<PatchedFixture>,
}

impl SongDb {
    /// Loads every `*.yaml` file of the folder; broken files are skipped.
    pub fn open(dir: Option<PathBuf>) -> Self {
        let mut songs = HashMap::new();
        if let Some(entries) = dir.as_deref().and_then(|d| std::fs::read_dir(d).ok()) {
            for e in entries.flatten() {
                let path = e.path();
                if path.extension().and_then(|x| x.to_str()) != Some("yaml") {
                    continue;
                }
                let parsed = std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|s| {
                        serde_saphyr::from_str::<SongRecord>(&s).map_err(|e| e.to_string())
                    });
                match parsed {
                    Ok(r) if !r.id.is_empty() => {
                        songs.insert(r.id.clone(), (path, r));
                    }
                    Ok(_) => {}
                    Err(err) => tracing::warn!("skipping song file {}: {err}", path.display()),
                }
            }
        }
        let mut rigs = HashMap::new();
        if let Some(entries) = dir
            .as_deref()
            .and_then(|d| std::fs::read_dir(d.join("rigs")).ok())
        {
            for e in entries.flatten() {
                let rig = std::fs::read_to_string(e.path())
                    .ok()
                    .and_then(|s| serde_saphyr::from_str::<RigFile>(&s).ok());
                if let Some(r) = rig {
                    rigs.insert(r.rig, r.patch);
                }
            }
        }
        Self { dir, songs, rigs }
    }

    /// The patch a scene was made for.
    pub fn rig(&self, key: &str) -> Option<&[PatchedFixture]> {
        self.rigs.get(key).map(Vec::as_slice)
    }

    /// Remembers a rig so its scenes can be adapted later.
    pub fn put_rig(&mut self, rig: u64, patch: &[PatchedFixture]) {
        let key = rig_key(rig);
        if self.rigs.contains_key(&key) {
            return;
        }
        if let Some(dir) = &self.dir {
            let file = RigFile {
                rig: key.clone(),
                patch: patch.to_vec(),
            };
            let written = std::fs::create_dir_all(dir.join("rigs"))
                .map_err(|e| e.to_string())
                .and_then(|_| serde_saphyr::to_string(&file).map_err(|e| e.to_string()))
                .and_then(|yaml| {
                    std::fs::write(dir.join("rigs").join(format!("{key}.yaml")), yaml)
                        .map_err(|e| e.to_string())
                });
            if let Err(e) = written {
                tracing::warn!("cannot save rig {key}: {e}");
            }
        }
        self.rigs.insert(key, patch.to_vec());
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// The YAML file of a song (only with a folder).
    pub fn file_of(&self, id: &str) -> Option<PathBuf> {
        self.dir.as_ref()?;
        self.songs.get(id).map(|(p, _)| p.clone())
    }

    pub fn get(&self, id: &str) -> Option<&SongRecord> {
        self.songs.get(id).map(|(_, r)| r)
    }

    pub fn all(&self) -> impl Iterator<Item = &SongRecord> {
        self.songs.values().map(|(_, r)| r)
    }

    /// Stores tags and analysis summary, keeping notes and scenes.
    pub fn upsert_track(&mut self, t: &Track, a: Option<&Analysis>) {
        let mut r = self.get(&t.id).cloned().unwrap_or_default();
        let before = r.clone();
        r.id = t.id.clone();
        r.file = t.path.clone();
        r.title = t.title.clone();
        r.artist = t.artist.clone();
        r.album = t.album.clone();
        r.genre = t.genre.clone();
        r.year = t.year;
        r.duration_secs = round(t.duration_secs, 1);
        if let Some(a) = a {
            r.bpm = Some(round(a.bpm, 1));
            r.detected_cue_in = Some(round(a.cue_in, 2));
            r.detected_cue_out = a.cue_out.map(|v| round(v, 2));
            r.sections = a
                .sections
                .iter()
                .map(|s| SectionSummary {
                    start: round(s.start, 2),
                    end: round(s.end, 2),
                    kind: s.kind,
                    energy: (s.energy * 100.0).round() / 100.0,
                })
                .collect();
        }
        if r != before {
            self.save(r);
        }
    }

    /// Replaces the scene for the same rig (or adds it) and saves.
    pub fn put_scene(&mut self, id: &str, scene: LightScene) -> bool {
        let Some(mut r) = self.get(id).cloned() else {
            return false;
        };
        r.scenes.retain(|s| s.rig != scene.rig);
        r.scenes.push(scene);
        self.save(r);
        true
    }

    /// Writes a record (to a temporary file first, then renamed).
    pub fn save(&mut self, r: SongRecord) {
        let file = match self.songs.get(&r.id) {
            Some((p, _)) => p.clone(),
            None => {
                let name = format!("{} {}", r.artist.as_deref().unwrap_or_default(), r.title);
                let short: String = r.id.chars().take(8).collect();
                let stem = match slug(&name) {
                    s if s.is_empty() => short,
                    s => format!("{s}-{short}"),
                };
                self.dir
                    .as_deref()
                    .map(|d| d.join(format!("{stem}.yaml")))
                    .unwrap_or_default()
            }
        };
        if let Some(dir) = &self.dir {
            let header = "# AI Disco song file: what the app knows about this song and its light\n\
                          # scenes per DMX rig. You may edit notes and scenes; keep the id.\n";
            let written = std::fs::create_dir_all(dir)
                .map_err(|e| e.to_string())
                .and_then(|_| serde_saphyr::to_string(&r).map_err(|e| e.to_string()))
                .and_then(|yaml| {
                    let tmp = file.with_extension("yaml.tmp");
                    std::fs::write(&tmp, format!("{header}{yaml}"))
                        .and_then(|_| std::fs::rename(&tmp, &file))
                        .map_err(|e| e.to_string())
                });
            if let Err(e) = written {
                tracing::warn!("cannot save song file {}: {e}", file.display());
            }
        }
        self.songs.insert(r.id.clone(), (file, r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::Section;
    use crate::lights::builtin_profiles;

    fn track() -> Track {
        Track {
            id: "0123456789abcdef".into(),
            path: "/music/Band/Song.flac".into(),
            title: "Golden Hour: Groove!".into(),
            artist: Some("Lena & The Lights".into()),
            album: None,
            genre: Some("Disco".into()),
            year: Some(2024),
            duration_secs: 251.234,
        }
    }

    fn analysis() -> Analysis {
        Analysis {
            version: 1,
            bpm: 121.96,
            bpm_start: None,
            tempo_changes: false,
            beats: vec![],
            downbeats: vec![],
            energy: vec![],
            sections: vec![Section {
                start: 0.0,
                end: 30.123,
                kind: SectionKind::Intro,
                energy: 0.4567,
            }],
            duration: 251.2,
            ..Default::default()
        }
    }

    fn rig() -> Vec<PatchedFixture> {
        let laser = builtin_profiles().pop().unwrap();
        vec![
            PatchedFixture {
                name: "Par".into(),
                profile: builtin_profiles()[1].clone(),
                address: 1,
                ..Default::default()
            },
            PatchedFixture {
                name: "Laser left".into(),
                profile: laser,
                address: 10,
                ..Default::default()
            },
        ]
    }

    fn plan() -> LightPlan {
        LightPlan {
            sections: vec![SectionPlan {
                look: String::new(),
                target: String::new(),
                kind: SectionKind::Chorus,
                cues: vec![Cue {
                    fixture: 1,
                    channel: 1,
                    ranges: vec![1, 3],
                }],
                change_every_bars: 4,
                dark: vec![0],
                idea: "Tunnel, then stars".into(),
            }],
        }
    }

    #[test]
    fn readable_scene_round_trip() {
        let patch = rig();
        let s = scene_sections(&plan(), &patch);
        assert_eq!(s[0].cues[0].fixture, "Laser left");
        assert_eq!(s[0].cues[0].channel, 2);
        assert_eq!(s[0].cues[0].figures, vec!["Tunnel", "Star"]);
        assert_eq!(s[0].dark, vec!["Par"]);
        assert_eq!(scene_plan(&s, &patch), plan());
        // A renamed fixture drops out instead of pointing elsewhere.
        let mut other = rig();
        other[1].name = "Laser right".into();
        assert!(scene_plan(&s, &other).sections[0].cues.is_empty());
    }

    #[test]
    fn saves_readable_yaml_and_keeps_notes() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = SongDb::open(Some(dir.path().into()));
        db.upsert_track(&track(), Some(&analysis()));
        let file = dir
            .path()
            .join("lena-the-lights-golden-hour-groove-01234567.yaml");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# AI Disco song file"), "{text}");
        assert!(
            text.contains("title: 'Golden Hour: Groove!'")
                || text.contains("title: \"Golden Hour: Groove!\""),
            "{text}"
        );
        assert!(text.contains("bpm: 122"), "{text}");

        // The DJ edits the notes by hand; the app keeps them.
        assert!(text.contains("durationSecs: 251.2\n"), "{text}");
        std::fs::write(&file, text.replace("notes: \"\"", "notes: Great opener")).unwrap();
        let mut db = SongDb::open(Some(dir.path().into()));
        assert_eq!(db.get(&track().id).unwrap().notes, "Great opener");
        let patch = rig();
        let rig_hash = crate::lightplan::rig_hash(&patch);
        assert!(db.put_scene(
            &track().id,
            new_scene(&plan(), &patch, rig_hash, SceneOrigin::Ai)
        ));
        db.upsert_track(&track(), Some(&analysis()));

        let db = SongDb::open(Some(dir.path().into()));
        let r = db.get(&track().id).unwrap();
        assert_eq!(r.notes, "Great opener");
        assert_eq!(r.sections[0].end, 30.12);
        let scene = r.scene(rig_hash).unwrap();
        assert_eq!(scene.status, SceneStatus::Draft);
        assert_eq!(scene_plan(&scene.sections, &patch), plan());
        assert!(r.approved_elsewhere(rig_hash).is_none());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);

        let mut db = SongDb::open(Some(dir.path().into()));
        db.put_rig(rig_hash, &patch);
        let db = SongDb::open(Some(dir.path().into()));
        assert_eq!(db.rig(&rig_key(rig_hash)), Some(&patch[..]));
    }

    #[test]
    fn broken_files_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("x.yaml"), "id: [").unwrap();
        std::fs::write(dir.path().join("y.txt"), "hello").unwrap();
        assert_eq!(SongDb::open(Some(dir.path().into())).all().count(), 0);
    }
}
