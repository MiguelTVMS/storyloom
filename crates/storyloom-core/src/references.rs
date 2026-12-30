use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::gallery::{self, GalleryRecord};
use crate::image_layout::ImageLaunch;
use crate::image_prompts::{fill, ImagePrompts};
use crate::models::InstalledModel;
use crate::paths::AppPaths;
use crate::profiles::{self, Profile};
use crate::store;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferencePhoto {
    #[serde(default)]
    pub profile_id: String,
    pub id: String,
    pub path: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ReferenceReport {
    pub used: Vec<ReferencePhoto>,
    pub total: usize,
    pub missing_projector: bool,
}

pub fn normalize(ids: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for id in ids {
        if !id.trim().is_empty() && !result.contains(id) {
            result.push(id.clone());
        }
    }
    result
}

pub fn photos(paths: &AppPaths, profile: &Profile) -> Result<Vec<ReferencePhoto>> {
    let records = gallery::list_gallery(paths, &profile.id)?;
    let mut photos: Vec<ReferencePhoto> = Vec::new();
    for id in normalize(&profile.base_image_ids) {
        let photo = if id == "avatar" {
            profile
                .avatar_path
                .as_deref()
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(|path| ReferencePhoto {
                    profile_id: profile.id.clone(),
                    id: id.clone(),
                    path: path.to_string(),
                    label: String::new(),
                })
        } else {
            records
                .iter()
                .find(|record| record.id == id && record.kind == "image")
                .map(|record| ReferencePhoto {
                    profile_id: profile.id.clone(),
                    id: id.clone(),
                    path: record.path.trim().to_string(),
                    label: record.prompt.clone(),
                })
        };
        if let Some(photo) = photo {
            if Path::new(&photo.path).is_file()
                && !photos.iter().any(|known| known.path == photo.path)
            {
                photos.push(photo);
            }
        }
    }
    Ok(photos)
}

pub fn set_references(paths: &AppPaths, profile_id: &str, ids: &[String]) -> Result<Profile> {
    profiles::migrate_reference_order(paths)?;
    let mut profile = profiles::profile_by_id(paths, profile_id)?;
    let records = gallery::list_gallery(paths, profile_id)?;
    for id in ids {
        let valid = if id == "avatar" {
            profile
                .avatar_path
                .as_deref()
                .map(|path| !path.trim().is_empty())
                .unwrap_or(false)
        } else {
            records
                .iter()
                .any(|record| record.id == *id && record.kind == "image")
        };
        if !valid {
            return Err(Error::msg(format!(
                "reference image {id} is not in this profile's gallery"
            )));
        }
    }
    profile.base_image_ids = normalize(ids);
    profiles::write_references(paths, profile_id, &profile.base_image_ids)?;
    profiles::profile_by_id(paths, profile_id)
}

fn image_extension(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("gif")
    } else if data.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

pub fn upload(
    paths: &AppPaths,
    profile_id: &str,
    name: &str,
    data: &[u8],
) -> Result<GalleryRecord> {
    profiles::profile_by_id(paths, profile_id)?;
    if data.len() > 30 * 1024 * 1024 {
        return Err(Error::msg("gallery image is larger than 30 MB"));
    }
    let (kind, extension) = if let Some(ext) = image_extension(data) {
        ("image", ext)
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WAVE") {
        ("audio", "wav")
    } else if data.starts_with(b"ID3") || data.starts_with(&[0xff, 0xfb]) {
        ("audio", "mp3")
    } else if data.starts_with(b"fLaC") {
        ("audio", "flac")
    } else if data.starts_with(b"OggS") {
        ("audio", "ogg")
    } else if data.len() > 12 && data.get(4..8) == Some(b"ftyp") {
        if data.get(8..12) == Some(b"M4A ") {
            ("audio", "m4a")
        } else {
            ("video", "mp4")
        }
    } else if data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        ("video", "webm")
    } else {
        return Err(Error::msg("Unsupported gallery media format"));
    };
    paths.ensure_layout()?;
    let id = profiles::new_id("gallery");
    let path = paths.outputs_dir().join(format!("{id}.{extension}"));
    let label = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    std::fs::write(&path, data)?;
    let record = GalleryRecord {
        id,
        profile_id: profile_id.to_string(),
        path: path.to_string_lossy().into(),
        kind: kind.into(),
        prompt: label,
        chat_id: None,
        chat_name: None,
        created_at: store::now_ms(),
        generation: None,
    };
    if let Err(err) = gallery::record_upload(paths, &record) {
        let _ = std::fs::remove_file(&path);
        return Err(err);
    }
    Ok(record)
}

fn model_name(model: &InstalledModel) -> String {
    format!("{} {} {}", model.id, model.name, model.path.display())
        .to_lowercase()
        .replace('_', "-")
}

pub fn is_qwen_edit(model: &InstalledModel) -> bool {
    model_name(model).contains("qwen-image-edit")
}

/// ChrisColeTech's uncensored Qwen-Image-Edit-2511 has the Turbo LoRA merged in.
pub fn is_qwen_edit_turbo(model: &InstalledModel) -> bool {
    let name = model_name(model);
    is_qwen_edit(model)
        && (name.contains("qwen-image-edit-2511-uncensored")
            || name.contains("chriscoletech") && name.contains("qwen-image-edit-uncensored"))
}

pub fn is_qwen21(model: &InstalledModel) -> bool {
    let name = model_name(model);
    name.contains("qwen-image-2.1")
        || name.contains("qwen-image-2-1")
        || name.contains("qwen-image21")
}

pub fn vision_projector(
    paths: &AppPaths,
    model: &InstalledModel,
    launch: &ImageLaunch,
) -> Option<PathBuf> {
    // Qwen Image 2.1 is the only split layout launched with a blank negative prompt.
    let detected = if launch.split && launch.blank_negative {
        "qwen_image21"
    } else {
        ""
    };
    let family = crate::image_layout::projector_family(model, detected)?;
    crate::image_layout::find_projector(
        paths,
        model,
        family,
        Some(&launch.diffusion),
        launch.text_encoder.as_deref(),
    )
}

pub const CHAT_SCENE_PREFIX: &str = "Full-body scene of ";
pub const CHAT_SCENE_FRAMING: &str =
    " The whole figure is visible from head to shoes, with the surrounding place filling the background.";

/// Guidance for new scenes made from reference photos with Qwen Image 2.1.
pub const QWEN21_REFERENCE_CFG: f32 = 4.5;

/// Opens the plain-language sentence that carries a profile's written appearance.
pub const APPEARANCE_PREFIX: &str = "Show the person as ";
pub const DESCRIPTION_PREFIX: &str = "The person in the picture is described this way. ";

/// Combined reference budget of Ideogram 4.6, one token per 32 by 32 pixels.
pub const IDEOGRAM46_REFERENCE_TOKENS: u64 = 20_480;

/// Turns the internal art style marker into wording the image model will not print as a label.
#[cfg(test)]
pub fn runner_prompt(prompt: &str) -> String {
    runner_prompt_with(prompt, &ImagePrompts::default())
}

pub fn runner_prompt_with(prompt: &str, prompts: &ImagePrompts) -> String {
    let Some(rest) = prompt.trim_start().strip_prefix("Art style:") else {
        return prompt.to_string();
    };
    let (style, body) = rest.split_once('\n').unwrap_or((rest, ""));
    let style = style.trim();
    let body = body.trim();
    let styled = body.starts_with("Photorealistic photograph")
        || prompts.is_style_line(body.lines().next().unwrap_or("").trim());
    if style.eq_ignore_ascii_case("photorealistic") && styled {
        return body.to_string();
    }
    let look = prompts.style_sentence(style);
    if body.is_empty() {
        look
    } else {
        format!("{look}\n{body}")
    }
}

/// Asks a reference-capable model for a new scene of the same person instead of an edit of the photo.
#[cfg(test)]
pub fn scene_prompt(prompt: &str, references: usize) -> String {
    referenced_scene(prompt, references, true, &ImagePrompts::default())
}

/// Ideogram 4.6 has no numbered image tags and may print them as text.
#[cfg(test)]
pub fn ideogram_scene_prompt(prompt: &str, references: usize) -> String {
    referenced_scene(prompt, references, false, &ImagePrompts::default())
}

/// `<image1>, <image2> and <image3>`.
fn reference_tags(references: usize) -> String {
    let mut tags: Vec<String> = (1..=references)
        .map(|index| format!("<image{index}>"))
        .collect();
    let last = tags.pop().unwrap_or_default();
    if tags.is_empty() {
        last
    } else {
        format!("{} and {last}", tags.join(", "))
    }
}

/// Builds the prompt for a new scene of the one person in the reference photos.
/// `tagged` is false for Ideogram 4.6, which has no numbered image tags.
pub fn referenced_scene(
    prompt: &str,
    references: usize,
    tagged: bool,
    prompts: &ImagePrompts,
) -> String {
    let mut style = "";
    let mut lines = Vec::new();
    for line in prompt
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let lower = line.to_lowercase();
        if lower.starts_with("art style:") {
            style = line["art style:".len()..].trim();
        } else if !lines.is_empty()
            && (line.starts_with(prompts.appearance_start.trim())
                || line.starts_with(prompts.description_start.trim())
                || line.starts_with(APPEARANCE_PREFIX)
                || line.starts_with(DESCRIPTION_PREFIX)
                || lower.starts_with("name:")
                || lower.starts_with("age:"))
        {
            // The gallery appends the profile's written appearance here. The photos carry it instead.
            break;
        } else if !prompts.is_style_line(line) {
            lines.push(line);
        }
    }
    let mut scene = lines.join(" ");
    let (before, after) = prompts.chat_start();
    let (before, after) = (before.trim_start(), after.trim_end());
    if let Some((_, moment)) = scene
        .strip_prefix(before)
        .filter(|_| !before.is_empty() && !after.is_empty())
        .and_then(|rest| rest.split_once(after))
    {
        let moment = moment.trim_start();
        let framing = prompts.chat_scene_framing.trim_end();
        let kept = moment
            .find(framing)
            .map_or(moment, |end| &moment[..end + framing.len()]);
        scene = kept.to_string();
    }
    if !scene.ends_with(['.', '!', '?']) {
        scene.push('.');
    }
    let template = if references > 1 && !tagged {
        &prompts.reference_scene_ideogram
    } else if references > 1 {
        &prompts.reference_scene
    } else {
        &prompts.reference_scene_single
    };
    let tags = if tagged {
        reference_tags(references)
    } else {
        String::new()
    };
    let lower = scene.to_lowercase();
    let close = ["close-up", "closeup", "close up", "headshot", "portrait"]
        .iter()
        .any(|word| lower.contains(word));
    let framing = if close {
        &prompts.reference_close_framing
    } else {
        &prompts.reference_framing
    };
    let face = if lower.contains("from behind") || lower.contains("back to the camera") {
        ""
    } else {
        prompts.reference_face.as_str()
    };
    let look = if style.is_empty() || style.eq_ignore_ascii_case("photorealistic") {
        prompts.reference_photo_look.clone()
    } else {
        prompts.style_sentence(style)
    };
    fill(
        template,
        &[
            ("scene", &scene),
            ("references", &tags),
            ("framing", framing),
            ("face", face),
            ("look", &look),
        ],
    )
    .trim()
    .to_string()
}

/// Moves a fixed seed for a referenced scene. Reusing the seed that made a reference photo
/// makes the model redraw that photo's pose and framing.
pub fn scene_seed(seed: i64, prompt: &str) -> i64 {
    if seed < 0 {
        return seed;
    }
    let hash = prompt
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    let offset = 1_000 + (hash % 1_000_000_000) as i64;
    seed % 1_000_000_000 + offset
}

/// Number of leading reference photos that fit Ideogram 4.6's budget.
pub fn ideogram_limit(photos: &[ReferencePhoto]) -> usize {
    let mut used = 0;
    photos
        .iter()
        .take_while(|photo| {
            let size = std::fs::read(&photo.path)
                .ok()
                .and_then(|data| image_size(&data));
            let (width, height) = size.unwrap_or((1024, 1024));
            used += ideogram_tokens(width, height);
            used <= IDEOGRAM46_REFERENCE_TOKENS
        })
        .count()
}

/// Tokens stable-diffusion.cpp charges for one Ideogram 4.6 reference image.
fn ideogram_tokens(width: u32, height: u32) -> u64 {
    let (width, height) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let scale = (4096.0 * 4096.0 / (width * height)).sqrt().min(1.0);
    let side = |length: f64| ((length * scale) as u64 / 32).max(1);
    side(width) * side(height)
}

/// Width and height read from an image header.
fn image_size(data: &[u8]) -> Option<(u32, u32)> {
    let byte = |at: usize| data.get(at).map(|value| u32::from(*value));
    let be16 = |at: usize| Some(byte(at)? << 8 | byte(at + 1)?);
    let le16 = |at: usize| Some(byte(at)? | byte(at + 1)? << 8);
    let le24 = |at: usize| Some(le16(at)? | byte(at + 2)? << 16);
    let le32 = |at: usize| Some(le16(at)? | le16(at + 2)? << 16);
    let be32 = |at: usize| Some(be16(at)? << 16 | be16(at + 2)?);
    let size = match image_extension(data) {
        Some("png") if data.get(12..16) == Some(b"IHDR") => (be32(16)?, be32(20)?),
        Some("gif") => (le16(6)?, le16(8)?),
        Some("bmp") if le32(14)? == 12 => (le16(18)?, le16(20)?),
        Some("bmp") => (
            (le32(18)? as i32).unsigned_abs(),
            (le32(22)? as i32).unsigned_abs(),
        ),
        Some("jpg") => {
            let mut at = 2;
            loop {
                if byte(at)? != 0xff {
                    return None;
                }
                let marker = byte(at + 1)?;
                match marker {
                    0xff => at += 1,
                    0x01 | 0xd0..=0xd8 => at += 2,
                    0xc0..=0xcf if !matches!(marker, 0xc4 | 0xc8 | 0xcc) => {
                        break (be16(at + 7)?, be16(at + 5)?);
                    }
                    0xda | 0xd9 => return None,
                    _ => at += 2 + be16(at + 2)?.max(2) as usize,
                }
            }
        }
        _ if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") => {
            match data.get(12..16)? {
                b"VP8X" => (le24(24)? + 1, le24(27)? + 1),
                b"VP8L" => {
                    let bits = le32(21)?;
                    ((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1)
                }
                b"VP8 " => (le16(26)? & 0x3fff, le16(28)? & 0x3fff),
                _ => return None,
            }
        }
        _ => return None,
    };
    (size.0 > 0 && size.1 > 0).then_some(size)
}

/// Number of reference photos the selected image model accepts.
pub fn limit(model: &InstalledModel, projector: bool) -> usize {
    if crate::model_runtime::mflux_model(model).is_some_and(|kind| kind.edit.is_some()) {
        return 4;
    }
    let name = model_name(model);
    if is_qwen_edit(model) {
        if !projector {
            0
        } else if name.contains("2509") || name.contains("2511") {
            3
        } else {
            1
        }
    } else if projector || is_qwen21(model) {
        if projector {
            10
        } else {
            0
        }
    } else if name.contains("kontext") {
        1
    } else {
        0
    }
}

fn report_table(conn: &rusqlite::Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS image_reference_reports (
            output_path TEXT PRIMARY KEY,
            profile_id TEXT NOT NULL,
            report TEXT NOT NULL
        );",
    )?;
    Ok(())
}

pub fn save_report(
    paths: &AppPaths,
    output: &Path,
    profile_id: &str,
    report: &ReferenceReport,
) -> Result<()> {
    let conn = store::open(paths)?;
    report_table(&conn)?;
    conn.execute(
        "INSERT OR REPLACE INTO image_reference_reports(output_path, profile_id, report) VALUES (?1, ?2, ?3)",
        rusqlite::params![
            output.to_string_lossy(),
            profile_id,
            serde_json::to_string(report)?
        ],
    )?;
    Ok(())
}

pub fn reports(
    paths: &AppPaths,
    profile_id: Option<&str>,
) -> Result<HashMap<String, ReferenceReport>> {
    let conn = store::open(paths)?;
    report_table(&conn)?;
    let mut stmt = conn.prepare(
        "SELECT output_path, report FROM image_reference_reports WHERE ?1 IS NULL OR profile_id = ?1 ORDER BY rowid",
    )?;
    let rows = stmt.query_map(rusqlite::params![profile_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut result = HashMap::new();
    for row in rows {
        let (path, report) = row?;
        result.insert(path, serde_json::from_str(&report)?);
    }
    Ok(result)
}

pub fn save_for_request(
    paths: &AppPaths,
    output: &Path,
    photos: &[ReferencePhoto],
    report: &ReferenceReport,
) -> Result<()> {
    if let Some(first) = photos.first().filter(|photo| !photo.profile_id.is_empty()) {
        save_report(paths, output, &first.profile_id, report)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_referenced_scenes_as_new_poses() {
        let gallery = format!("Art style: photorealistic\nPhotorealistic photograph, natural skin, real fabric, camera photo, DSLR, 35mm, unedited photo.\nShe runs on the beach\n{APPEARANCE_PREFIX}34 years old.");
        let prompt = scene_prompt(&gallery, 1);
        assert!(prompt.contains("the input image"));
        assert!(
            prompt.contains("following new scene: She runs on the beach. Show exactly one person")
        );
        assert!(prompt.contains("pull back"));
        assert!(prompt.contains("Realistic photograph"));
        assert!(!prompt.contains("34 years") && !prompt.contains("DSLR"));
        assert!(!scene_prompt("Harbor\nName: Tessa", 1).contains("Tessa"));
        assert!(
            !scene_prompt(&format!("Harbor\n{DESCRIPTION_PREFIX}Keeper."), 1).contains("Keeper")
        );

        let prompt = ideogram_scene_prompt("She runs on the beach", 3);
        assert!(prompt.contains("shown in the first input image"));
        assert!(!prompt.contains("<image"));

        let chat = format!(
            "Art style: watercolor\n{CHAT_SCENE_PREFIX}Mara. Mara waits on the pier.{CHAT_SCENE_FRAMING} Mara: age 30."
        );
        let prompt = scene_prompt(&chat, 3);
        assert!(prompt.contains("<image2> and <image3>"));
        assert!(prompt.contains("scene: Mara waits on the pier."));
        assert!(!prompt.contains("age 30"));
        assert!(prompt.ends_with("Rendered as watercolor artwork."));

        let prompt = scene_prompt("A close-up portrait from behind.", 1);
        assert!(!prompt.contains("pull back") && !prompt.contains("clearly visible"));

        assert_eq!(scene_seed(-1, "a"), -1);
        assert!(scene_seed(42, "a") > 1000);
        assert_ne!(scene_seed(42, "a"), scene_seed(42, "b"));
    }

    #[test]
    fn names_every_reference_as_the_same_one_person() {
        let prompt = scene_prompt("running", 6);
        assert!(prompt.contains(
            "<image1>, <image2>, <image3>, <image4>, <image5> and <image6> all show that same person, so draw this one person only once."
        ));
        assert!(prompt.contains("new scene: running."));
        assert!(!prompt.contains("further details the scene needs"));
        for prompt in [
            prompt,
            scene_prompt("running", 1),
            ideogram_scene_prompt("running", 6),
        ] {
            assert!(prompt.contains(
                "Show exactly one person in the scene unless the scene description asks for more people."
            ));
            assert!(!prompt.contains('{') && !prompt.contains("  "), "{prompt}");
            assert!(prompt.contains("Keep the face clearly visible. Use a new background"));
        }
        assert!(ideogram_scene_prompt("running", 6)
            .contains("Every input image shows that same person"));
        assert!(
            scene_prompt("a close-up from behind", 2).contains("<image1>. Use a new background")
        );
        assert_eq!(reference_tags(1), "<image1>");
    }

    #[test]
    fn uses_edited_templates() {
        let prompts = ImagePrompts {
            reference_scene: "Tags {references}; {scene} {framing} {face} {look}".into(),
            reference_scene_ideogram: "Plain {scene}".into(),
            reference_scene_single: "One {scene}".into(),
            reference_framing: "Wide.".into(),
            reference_face: "Face.".into(),
            reference_photo_look: "Film.".into(),
            art_style: "{style} look.".into(),
            photo_style: "Film still.".into(),
            appearance_start: "Looks like ".into(),
            chat_scene_start: "Scene with {name}: ".into(),
            chat_scene_framing: " Whole body.".into(),
            ..ImagePrompts::default()
        };
        prompts.validate().unwrap();
        let chat = "Art style: photorealistic\nFilm still.\nScene with Mara: Mara rows. Whole body. Looks like tall.";
        assert_eq!(
            referenced_scene(chat, 2, true, &prompts),
            "Tags <image1> and <image2>; Mara rows. Whole body. Wide. Face. Film."
        );
        assert_eq!(
            referenced_scene("harbor\nLooks like tall.", 2, false, &prompts),
            "Plain harbor."
        );
        assert_eq!(referenced_scene("harbor", 1, true, &prompts), "One harbor.");
        assert_eq!(
            runner_prompt_with("Art style: ink\nharbor", &prompts),
            "ink look.\nharbor"
        );
        assert_eq!(
            runner_prompt_with("Art style: photorealistic\nFilm still.\nharbor", &prompts),
            "Film still.\nharbor"
        );
    }

    #[test]
    fn removes_the_style_label_before_rendering() {
        assert_eq!(runner_prompt("harbor"), "harbor");
        assert_eq!(
            runner_prompt(
                "Art style: photorealistic\nPhotorealistic photograph, natural skin.\nharbor"
            ),
            "Photorealistic photograph, natural skin.\nharbor"
        );
        assert_eq!(
            runner_prompt("Art style: watercolor\nharbor"),
            "Rendered as watercolor artwork.\nharbor"
        );
        assert_eq!(
            runner_prompt("Art style: watercolor"),
            "Rendered as watercolor artwork."
        );
    }

    #[test]
    fn fits_ideogram_references_in_the_token_budget() {
        let png = |width: u32, height: u32| {
            let mut data = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
            data.extend(width.to_be_bytes());
            data.extend(height.to_be_bytes());
            data
        };
        assert_eq!(image_size(&png(1024, 768)), Some((1024, 768)));
        assert_eq!(image_size(&png(0, 768)), None);
        assert_eq!(image_size(b"\x89PNG\r\n\x1a\nimage"), None);
        assert_eq!(image_size(b"GIF89a\x40\x00\x20\x00"), Some((64, 32)));

        let mut bmp = vec![0; 26];
        bmp[..2].copy_from_slice(b"BM");
        bmp[14] = 40;
        bmp[18..22].copy_from_slice(&100i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&(-50i32).to_le_bytes());
        assert_eq!(image_size(&bmp), Some((100, 50)));
        bmp[14] = 12;
        bmp[20] = 50;
        assert_eq!(image_size(&bmp), Some((100, 50)));

        let jpeg = [
            0xff, 0xd8, 0xff, 0xff, 0xe0, 0x00, 0x02, 0xff, 0x01, 0xff, 0xc4, 0x00, 0x02, 0xff,
            0xc2, 0x00, 0x0b, 0x08, 0x01, 0x00, 0x02, 0x00,
        ];
        assert_eq!(image_size(&jpeg), Some((512, 256)));
        assert_eq!(image_size(&[0xff, 0xd8, 0xff, 0xda, 0, 2]), None);
        assert_eq!(image_size(&[0xff, 0xd8, 0xff, 0xe0, 0, 2, 0, 0]), None);
        assert_eq!(image_size(&[0xff, 0xd8, 0xff, 0xe0]), None);

        let webp = |kind: &[u8]| {
            let mut data = b"RIFF\0\0\0\0WEBP".to_vec();
            data.extend(kind);
            data.resize(30, 0);
            data
        };
        let mut extended = webp(b"VP8X");
        extended[24..27].copy_from_slice(&[0xff, 0x03, 0]);
        extended[27..30].copy_from_slice(&[0xff, 0x01, 0]);
        assert_eq!(image_size(&extended), Some((1024, 512)));
        let mut lossless = webp(b"VP8L");
        lossless[21..25].copy_from_slice(&(63u32 | 31 << 14).to_le_bytes());
        assert_eq!(image_size(&lossless), Some((64, 32)));
        let mut lossy = webp(b"VP8 ");
        lossy[26..30].copy_from_slice(&[64, 0, 32, 0]);
        assert_eq!(image_size(&lossy), Some((64, 32)));
        assert_eq!(image_size(&webp(b"ANIM")), None);

        assert_eq!(ideogram_tokens(1024, 1024), 1024);
        assert_eq!(ideogram_tokens(10, 10), 1);
        assert_eq!(ideogram_tokens(8192, 8192), 16_384);

        let dir = tempfile::tempdir().unwrap();
        let photo = |name: &str, data: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, data).unwrap();
            ReferencePhoto {
                profile_id: String::new(),
                id: name.into(),
                path: path.to_string_lossy().into(),
                label: String::new(),
            }
        };
        let large = photo("large.png", &png(4096, 4096));
        let medium = photo("medium.png", &png(2048, 2048));
        let unknown = photo("unknown.png", b"png");
        assert_eq!(
            ideogram_limit(&[large.clone(), medium.clone(), unknown.clone()]),
            2
        );
        assert_eq!(ideogram_limit(&[unknown.clone(), unknown]), 2);
        assert_eq!(ideogram_limit(&[large.clone(), large, medium]), 1);
    }
}
