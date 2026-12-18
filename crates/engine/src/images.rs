//! Event images: logos and photos the DJ adds for a party. Each image has
//! tags and a priority; the show picks images per song section from them
//! (screens show the picture, lights take its colours).
//!
//! The choice is a pure function of track id, section and image list, so
//! all screens and computers show the same image at the same time.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::analysis::SectionKind;

/// Largest accepted image file.
pub const MAX_BYTES: usize = 25 * 1024 * 1024;
/// Highest priority; 0 means "never shown".
pub const MAX_PRIORITY: u8 = 5;
/// Tag that makes an image the permanent corner logo.
pub const WATERMARK: &str = "watermark";
/// Tags that limit an image to matching moments of a song.
pub const MOMENT_TAGS: [&str; 7] = [
    "intro", "verse", "chorus", "break", "outro", "calm", "party",
];
/// Weight of "no image" in the per-section draw: priority² of all fitting
/// images competes against it, so higher priority = shown more often.
const NO_IMAGE_WEIGHT: u32 = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventImage {
    /// Content hash, also the file name stem.
    pub id: String,
    /// Original file name, shown in the UI.
    pub name: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    /// Lower-case tags, e.g. "chorus", "party", "rock", "watermark".
    pub tags: Vec<String>,
    /// 0 (off) ..= 5.
    pub priority: u8,
    /// Up to three dominant colours (RGB), most important first.
    pub colors: Vec<[u8; 3]>,
}

impl EventImage {
    fn file_name(&self) -> String {
        format!("{}.{}", self.id, ext_for(&self.mime))
    }

    pub fn is_watermark(&self) -> bool {
        self.tags.iter().any(|t| t == WATERMARK)
    }

    /// The image's colours as a light show palette (none if it has no
    /// saturated colours).
    pub fn palette(&self) -> Option<crate::palette::Palette> {
        (!self.colors.is_empty()).then(|| crate::palette::Palette {
            colors: self
                .colors
                .iter()
                .map(|c| c.map(|v| f32::from(v) / 255.0))
                .collect(),
            source: crate::palette::PaletteSource::Image,
        })
    }
}

/// What the DJ can change on an image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageUpdate {
    pub tags: Vec<String>,
    pub priority: u8,
}

/// Image settings for the show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageSettings {
    /// Lights take the colours of the image on screen.
    pub light_colors: bool,
}

impl Default for ImageSettings {
    fn default() -> Self {
        Self { light_colors: true }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ImageError {
    #[error("The file is larger than 25 MB.")]
    TooLarge,
    #[error("Unsupported image. Use PNG, JPEG, WebP or GIF.")]
    Unsupported,
    #[error("Unknown image.")]
    Unknown,
    #[error("Cannot store the image: {0}")]
    Io(String),
}

/// The current song moment the show is in.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment<'a> {
    pub track_id: &'a str,
    /// Index of the section in the song (changes the pick per section).
    pub section_index: usize,
    pub section: SectionKind,
    /// 0..1.
    pub energy: f32,
    pub genre: Option<&'a str>,
}

/// An image the show uses right now.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageCue {
    pub id: String,
    /// Share of the screen's shorter side, 0..1. From 0.6 the image is
    /// shown big in the centre, below that as a corner badge.
    pub scale: f32,
}

/// Images and their files in `<config>/images/`.
#[derive(Debug, Default)]
pub struct ImageStore {
    dir: Option<PathBuf>,
    images: Vec<EventImage>,
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("images.json")
}

impl ImageStore {
    /// Opens the store in `dir` (created when the first image is added).
    /// Without a dir images live in memory only (tests, headless).
    pub fn open(dir: Option<PathBuf>) -> Self {
        let images = dir
            .as_deref()
            .and_then(|d| std::fs::read_to_string(index_path(d)).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self { dir, images }
    }

    pub fn list(&self) -> &[EventImage] {
        &self.images
    }

    fn save(&self) -> Result<(), ImageError> {
        let Some(dir) = &self.dir else { return Ok(()) };
        let io = |e: std::io::Error| ImageError::Io(e.to_string());
        std::fs::create_dir_all(dir).map_err(io)?;
        let json = serde_json::to_string_pretty(&self.images)
            .map_err(|e| ImageError::Io(e.to_string()))?;
        std::fs::write(index_path(dir), json).map_err(io)
    }

    /// Adds an image from its bytes. Adding the same picture again returns
    /// the existing entry.
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<EventImage, ImageError> {
        if bytes.len() > MAX_BYTES {
            return Err(ImageError::TooLarge);
        }
        let format = image::guess_format(bytes).map_err(|_| ImageError::Unsupported)?;
        let mime = match format {
            image::ImageFormat::Png => "image/png",
            image::ImageFormat::Jpeg => "image/jpeg",
            image::ImageFormat::WebP => "image/webp",
            image::ImageFormat::Gif => "image/gif",
            _ => return Err(ImageError::Unsupported),
        };
        let id = hex::encode(&Sha256::digest(bytes)[..8]);
        if let Some(existing) = self.images.iter().find(|i| i.id == id) {
            return Ok(existing.clone());
        }
        let img = image::load_from_memory_with_format(bytes, format)
            .map_err(|_| ImageError::Unsupported)?;
        let entry = EventImage {
            id,
            name: name.to_string(),
            mime: mime.into(),
            width: img.width(),
            height: img.height(),
            tags: Vec::new(),
            priority: 3,
            colors: dominant_colors(&img),
        };
        if let Some(dir) = &self.dir {
            std::fs::create_dir_all(dir).map_err(|e| ImageError::Io(e.to_string()))?;
            std::fs::write(dir.join(entry.file_name()), bytes)
                .map_err(|e| ImageError::Io(e.to_string()))?;
        }
        self.images.push(entry.clone());
        self.save()?;
        Ok(entry)
    }

    pub fn update(&mut self, id: &str, u: ImageUpdate) -> Result<EventImage, ImageError> {
        let img = self
            .images
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or(ImageError::Unknown)?;
        img.tags = normalize_tags(&u.tags);
        img.priority = u.priority.min(MAX_PRIORITY);
        let out = img.clone();
        self.save()?;
        Ok(out)
    }

    pub fn remove(&mut self, id: &str) -> Result<(), ImageError> {
        let pos = self
            .images
            .iter()
            .position(|i| i.id == id)
            .ok_or(ImageError::Unknown)?;
        let img = self.images.remove(pos);
        if let Some(dir) = &self.dir {
            let _ = std::fs::remove_file(dir.join(img.file_name()));
        }
        self.save()
    }

    /// The stored file and its MIME type.
    pub fn file(&self, id: &str) -> Option<(PathBuf, String)> {
        let img = self.images.iter().find(|i| i.id == id)?;
        let dir = self.dir.as_ref()?;
        Some((dir.join(img.file_name()), img.mime.clone()))
    }
}

fn ext_for(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "gif",
    }
}

/// Trims, lower-cases and de-duplicates tags; drops empty ones.
pub fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = t.trim().to_lowercase();
        if !t.is_empty() && t.chars().count() <= 40 && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

fn moment_tags(m: &Moment) -> Vec<&'static str> {
    let mut v = vec![match m.section {
        SectionKind::Intro => "intro",
        SectionKind::Verse => "verse",
        SectionKind::Chorus => "chorus",
        SectionKind::Break => "break",
        SectionKind::Outro => "outro",
    }];
    if m.energy < 0.4 {
        v.push("calm");
    }
    if m.energy >= 0.7 {
        v.push("party");
    }
    v
}

fn genre_matches(tag: &str, genre: Option<&str>) -> bool {
    let Some(g) = genre.map(str::to_lowercase) else {
        return false;
    };
    !g.is_empty() && (g.contains(tag) || tag.contains(g.as_str()))
}

/// Weight of an image at a moment, 0 if it does not fit.
///
/// - Priority 0 and watermark images are never drawn.
/// - Moment tags (intro, chorus, calm, party, ...) limit the image to those
///   moments; without any it fits everywhere.
/// - Other tags are free labels; one that matches the song's genre makes
///   the image three times as likely.
pub fn weight(img: &EventImage, m: &Moment) -> u32 {
    if img.priority == 0 || img.is_watermark() {
        return 0;
    }
    let now = moment_tags(m);
    let limits: Vec<&String> = img
        .tags
        .iter()
        .filter(|t| MOMENT_TAGS.contains(&t.as_str()))
        .collect();
    if !limits.is_empty() && !limits.iter().any(|t| now.contains(&t.as_str())) {
        return 0;
    }
    let mut w = u32::from(img.priority).pow(2);
    if !limits.is_empty() {
        w *= 2;
    }
    if img
        .tags
        .iter()
        .filter(|t| !MOMENT_TAGS.contains(&t.as_str()) && *t != WATERMARK)
        .any(|t| genre_matches(t, m.genre))
    {
        w *= 3;
    }
    w
}

fn draw(m: &Moment, total: u32) -> u32 {
    let mut h = DefaultHasher::new();
    // DefaultHasher::new() uses fixed keys, so this is stable within a build.
    (m.track_id, m.section_index).hash(&mut h);
    (h.finish() % u64::from(total)) as u32
}

/// Picks the image for a song section, or none. Deterministic.
pub fn choose(images: &[EventImage], m: &Moment) -> Option<ImageCue> {
    let weights: Vec<u32> = images.iter().map(|i| weight(i, m)).collect();
    let sum: u32 = weights.iter().sum();
    if sum == 0 {
        return None;
    }
    let mut r = draw(m, sum + NO_IMAGE_WEIGHT);
    for (img, w) in images.iter().zip(weights) {
        if r < w {
            let mut scale = 0.25 + 0.15 * f32::from(img.priority - 1);
            if m.section == SectionKind::Chorus {
                scale += 0.1;
            }
            return Some(ImageCue {
                id: img.id.clone(),
                scale: scale.min(0.95),
            });
        }
        r -= w;
    }
    None
}

/// The corner logo: the watermark image with the highest priority.
pub fn watermark(images: &[EventImage]) -> Option<&EventImage> {
    images
        .iter()
        .filter(|i| i.is_watermark() && i.priority > 0)
        .max_by_key(|i| i.priority)
}

/// Hue 0..1 of an RGB colour.
pub fn hue([r, g, b]: [u8; 3]) -> f32 {
    let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    if d == 0.0 {
        return 0.0;
    }
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h / 6.0
}

/// Up to three saturated colours of an image, most common first. Grey,
/// dark and transparent pixels are ignored (they make poor light colours).
pub fn dominant_colors(img: &image::DynamicImage) -> Vec<[u8; 3]> {
    const BINS: usize = 12;
    let small = img.thumbnail(48, 48).to_rgba8();
    let mut weight = [0f32; BINS];
    let mut sum = [[0f32; 3]; BINS];
    for p in small.pixels() {
        let [r, g, b, a] = p.0;
        if a < 128 {
            continue;
        }
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        if max < 50 {
            continue;
        }
        let sat = f32::from(max - min) / f32::from(max);
        if sat < 0.3 {
            continue;
        }
        let bin = ((hue([r, g, b]) * BINS as f32) as usize).min(BINS - 1);
        weight[bin] += sat;
        for (s, v) in sum[bin].iter_mut().zip([r, g, b]) {
            *s += f32::from(v) * sat;
        }
    }
    let total: f32 = weight.iter().sum();
    let mut bins: Vec<usize> = (0..BINS)
        .filter(|&i| total > 0.0 && weight[i] / total >= 0.08)
        .collect();
    bins.sort_by(|a, b| weight[*b].total_cmp(&weight[*a]));
    bins.into_iter()
        .take(3)
        .map(|i| sum[i].map(|s| (s / weight[i]).round().clamp(0.0, 255.0) as u8))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(colors: &[[u8; 4]]) -> Vec<u8> {
        // Vertical stripes, one per colour.
        let n = colors.len() as u32;
        let img =
            image::RgbaImage::from_fn(10 * n, 10, |x, _| image::Rgba(colors[(x / 10) as usize]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn img(id: &str, priority: u8, tags: &[&str]) -> EventImage {
        EventImage {
            id: id.into(),
            name: id.into(),
            mime: "image/png".into(),
            width: 1,
            height: 1,
            tags: tags.iter().map(|t| t.to_string()).collect(),
            priority,
            colors: vec![],
        }
    }

    fn moment(section: SectionKind, energy: f32, i: usize) -> Moment<'static> {
        Moment {
            track_id: "track",
            section_index: i,
            section,
            energy,
            genre: Some("Rock"),
        }
    }

    #[test]
    fn add_update_remove_persist() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("images");
        let mut s = ImageStore::open(Some(d.clone()));
        let bytes = png(&[[255, 0, 0, 255]]);
        let a = s.add("logo.png", &bytes).unwrap();
        assert_eq!((a.width, a.height, a.priority), (10, 10, 3));
        assert_eq!(s.add("again.png", &bytes).unwrap().id, a.id, "deduplicated");
        let u = s
            .update(
                &a.id,
                ImageUpdate {
                    tags: vec![" Chorus ".into(), "chorus".into(), "".into()],
                    priority: 9,
                },
            )
            .unwrap();
        assert_eq!(u.tags, vec!["chorus"]);
        assert_eq!(u.priority, MAX_PRIORITY);
        let (path, mime) = s.file(&a.id).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(mime, "image/png");
        // Reopened store keeps the images.
        let mut s2 = ImageStore::open(Some(d));
        assert_eq!(s2.list(), s.list());
        s2.remove(&a.id).unwrap();
        assert!(s2.list().is_empty() && !path.exists());
        assert_eq!(s2.remove(&a.id), Err(ImageError::Unknown));
    }

    #[test]
    fn rejects_non_images() {
        let mut s = ImageStore::open(None);
        assert_eq!(s.add("x.txt", b"hello"), Err(ImageError::Unsupported));
    }

    #[test]
    fn dominant_colours_skip_grey_and_transparent() {
        let bytes = png(&[
            [255, 0, 0, 255],
            [255, 0, 0, 255],
            [0, 0, 255, 255],
            [128, 128, 128, 255],
            [0, 255, 0, 0],
        ]);
        let c = dominant_colors(&image::load_from_memory(&bytes).unwrap());
        assert_eq!(c.len(), 2);
        assert!(c[0][0] > 200 && c[0][2] < 50, "red first: {c:?}");
        assert!(c[1][2] > 200, "then blue: {c:?}");
    }

    #[test]
    fn moment_tags_limit_images() {
        let chorus_only = img("a", 5, &["chorus"]);
        assert!(weight(&chorus_only, &moment(SectionKind::Chorus, 0.5, 0)) > 0);
        assert_eq!(weight(&chorus_only, &moment(SectionKind::Verse, 0.5, 0)), 0);
        let calm = img("b", 2, &["calm"]);
        assert!(weight(&calm, &moment(SectionKind::Verse, 0.2, 0)) > 0);
        assert_eq!(weight(&calm, &moment(SectionKind::Verse, 0.9, 0)), 0);
        assert_eq!(
            weight(&img("c", 0, &[]), &moment(SectionKind::Verse, 0.5, 0)),
            0
        );
        assert_eq!(
            weight(
                &img("d", 5, &[WATERMARK]),
                &moment(SectionKind::Verse, 0.5, 0)
            ),
            0
        );
    }

    #[test]
    fn genre_tags_and_priority_raise_frequency() {
        let m = moment(SectionKind::Verse, 0.5, 0);
        assert_eq!(weight(&img("a", 2, &["sponsor"]), &m), 4);
        assert_eq!(weight(&img("a", 2, &["rock"]), &m), 12);
        // Priority 5 is shown far more often than priority 1 over many sections.
        let images = [img("hi", 5, &[]), img("lo", 1, &[])];
        let mut count = std::collections::HashMap::new();
        for i in 0..2000 {
            if let Some(c) = choose(&images, &moment(SectionKind::Verse, 0.5, i)) {
                *count.entry(c.id).or_insert(0) += 1;
            }
        }
        let (hi, lo) = (count["hi"], count.get("lo").copied().unwrap_or(0));
        assert!(hi > 10 * lo.max(1), "hi {hi} lo {lo}");
        assert!(hi + lo < 2000, "some sections stay without image");
    }

    #[test]
    fn choice_is_deterministic_and_scaled_by_priority() {
        let images = [img("a", 5, &[]), img("b", 1, &[])];
        let m = moment(SectionKind::Chorus, 0.8, 3);
        assert_eq!(choose(&images, &m), choose(&images, &m));
        let big = (0..50)
            .filter_map(|i| choose(&[img("a", 5, &[])], &moment(SectionKind::Chorus, 0.8, i)))
            .next()
            .unwrap();
        assert!(big.scale >= 0.6);
        let small = (0..500)
            .filter_map(|i| choose(&[img("b", 1, &[])], &moment(SectionKind::Verse, 0.5, i)))
            .next()
            .unwrap();
        assert!(small.scale < 0.6);
        assert_eq!(choose(&[], &m), None);
    }

    #[test]
    fn watermark_is_highest_priority_logo() {
        let images = [
            img("a", 2, &[WATERMARK]),
            img("b", 4, &[WATERMARK]),
            img("c", 5, &[]),
        ];
        assert_eq!(watermark(&images).unwrap().id, "b");
    }

    #[test]
    fn image_colours_become_a_palette() {
        let mut i = img("a", 3, &[]);
        assert_eq!(i.palette(), None);
        i.colors = vec![[255, 0, 0], [0, 0, 255]];
        let p = i.palette().unwrap();
        assert_eq!(p.colors, vec![[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        assert_eq!(p.source, crate::palette::PaletteSource::Image);
    }

    #[test]
    fn hues() {
        assert_eq!(hue([255, 0, 0]), 0.0);
        assert!((hue([0, 255, 0]) - 1.0 / 3.0).abs() < 1e-6);
        assert!((hue([0, 0, 255]) - 2.0 / 3.0).abs() < 1e-6);
    }
}
