use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::i18n::{self, keys::core::names, Arg, Locale};
use crate::paths::AppPaths;
use crate::settings::app_locale;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileKind {
    User,
    Ai,
}

/// Built-in entries reference existing fields so edits never leave stale copies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AppearanceAttribute {
    Field(String),
    Custom { name: String, value: String },
}

/// Stored flat on the profile, next to `physical_features`, which holds everything else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PhysicalTraits {
    pub age: String,
    pub gender: String,
    pub height: String,
    pub weight: String,
    pub build: String,
    pub skin_tone: String,
    pub hair_color: String,
    pub hair_style: String,
    pub eye_color: String,
    pub face: String,
    pub ancestry: String,
    pub facial_hair: String,
    pub eyebrows: String,
    pub nose: String,
    pub lips: String,
    pub glasses: String,
    pub outfit: String,
    pub distinguishing_features: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub appearance_attributes: Vec<AppearanceAttribute>,
}

impl PhysicalTraits {
    /// An empty field key marks free text, which must stay visible to prompt checks.
    pub(crate) fn ordered_attributes(&self) -> Vec<(&str, &str, &str)> {
        let mut fields = vec![
            ("age", "Age", self.age.as_str()),
            ("gender", "Gender", self.gender.as_str()),
            ("height", "Height", self.height.as_str()),
            ("weight", "Weight", self.weight.as_str()),
            ("build", "Build", self.build.as_str()),
            ("skin_tone", "Skin tone", self.skin_tone.as_str()),
            ("hair_color", "Hair color", self.hair_color.as_str()),
            ("hair_style", "Hair style", self.hair_style.as_str()),
            ("eye_color", "Eye color", self.eye_color.as_str()),
            ("face", "Face", self.face.as_str()),
            ("ancestry", "Ancestry", self.ancestry.as_str()),
            ("facial_hair", "Facial hair", self.facial_hair.as_str()),
            ("eyebrows", "Eyebrows", self.eyebrows.as_str()),
            ("nose", "Nose", self.nose.as_str()),
            ("lips", "Lips", self.lips.as_str()),
            ("glasses", "Glasses", self.glasses.as_str()),
        ];
        let mut ordered = Vec::new();
        for entry in &self.appearance_attributes {
            match entry {
                AppearanceAttribute::Field(key) => {
                    if let Some(i) = fields.iter().position(|field| field.0 == key) {
                        ordered.push(fields.remove(i));
                    }
                }
                AppearanceAttribute::Custom { name, value } => {
                    if !name.trim().is_empty() && !value.trim().is_empty() {
                        ordered.push(("", name.trim(), value.trim()));
                    }
                }
            }
        }
        // Older profiles have no order. Keep any fields added by other clients.
        ordered.extend(fields);
        ordered
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub kind: ProfileKind,
    pub name: String,
    #[serde(default)]
    pub handle: String,
    #[serde(flatten)]
    pub traits: PhysicalTraits,
    #[serde(default)]
    pub physical_features: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub story: String,
    #[serde(default)]
    pub limits: String,
    #[serde(default)]
    pub example_lines: String,
    #[serde(default)]
    pub relationship: String,
    #[serde(default)]
    pub speaking_style: String,
    /// Empty means this persona uses the app art style.
    #[serde(default)]
    pub art_style: String,
    #[serde(default)]
    pub avatar_path: Option<String>,
    /// Gallery ids, plus `avatar` for the portrait. New images use only these photos.
    #[serde(default)]
    pub base_image_ids: Vec<String>,
    #[serde(default)]
    pub model_setup_id: Option<String>,
    #[serde(default)]
    pub keep_own_memory: bool,
    #[serde(default)]
    pub memory_bank_id: Option<String>,
    #[serde(default)]
    pub conversation_style: Option<String>,
    #[serde(default)]
    pub scene_descriptions: Option<bool>,
    #[serde(default)]
    pub media_frequency: Option<String>,
    /// Hidden profiles stay in storage for the helper chat and are omitted from user lists.
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProfileDraft {
    pub id: Option<String>,
    pub kind: Option<ProfileKind>,
    pub name: String,
    #[serde(default)]
    pub handle: String,
    #[serde(flatten)]
    pub traits: PhysicalTraits,
    #[serde(default)]
    pub physical_features: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub story: String,
    #[serde(default)]
    pub limits: String,
    #[serde(default)]
    pub example_lines: String,
    #[serde(default)]
    pub relationship: String,
    #[serde(default)]
    pub speaking_style: String,
    /// Empty means this persona uses the app art style.
    #[serde(default)]
    pub art_style: String,
    #[serde(default)]
    pub avatar_path: Option<String>,
    #[serde(default)]
    pub base_image_ids: Vec<String>,
    #[serde(default)]
    pub model_setup_id: Option<String>,
    #[serde(default)]
    pub keep_own_memory: bool,
    #[serde(default)]
    pub memory_bank_id: Option<String>,
    #[serde(default)]
    pub conversation_style: Option<String>,
    #[serde(default)]
    pub scene_descriptions: Option<bool>,
    #[serde(default)]
    pub media_frequency: Option<String>,
}

pub fn list_profiles(paths: &AppPaths) -> Result<Vec<Profile>> {
    migrate_reference_order(paths)?;
    load(paths)
}

/// Older versions used the avatar first and then the gallery's newest-first order.
/// Save that order once so the Reference group shows the same priority.
pub fn migrate_reference_order(paths: &AppPaths) -> Result<()> {
    static MIGRATION: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let marker = paths.home.join("reference-order-v1");
    if marker.exists() {
        return Ok(());
    }
    let _guard = MIGRATION.lock().unwrap_or_else(|err| err.into_inner());
    if marker.exists() {
        return Ok(());
    }
    let mut profiles = load(paths)?;
    let mut changed = false;
    for profile in &mut profiles {
        if profile.base_image_ids.is_empty() {
            continue;
        }
        let records = crate::gallery::list_gallery(paths, &profile.id)?;
        let mut ordered = Vec::new();
        if profile.base_image_ids.iter().any(|id| id == "avatar") {
            ordered.push("avatar".to_string());
        }
        for record in records {
            if profile.base_image_ids.contains(&record.id) && !ordered.contains(&record.id) {
                ordered.push(record.id);
            }
        }
        for id in &profile.base_image_ids {
            if !ordered.contains(id) {
                ordered.push(id.clone());
            }
        }
        if ordered != profile.base_image_ids {
            profile.base_image_ids = ordered;
            changed = true;
        }
    }
    if changed {
        store(paths, &profiles)?;
    }
    paths.ensure_layout()?;
    std::fs::write(marker, b"1\n")?;
    Ok(())
}

pub(crate) fn write_references(paths: &AppPaths, profile_id: &str, ids: &[String]) -> Result<()> {
    let mut profiles = load(paths)?;
    let profile = profiles
        .iter_mut()
        .find(|profile| profile.id == profile_id)
        .ok_or_else(|| Error::msg(format!("profile {profile_id} is not in the library")))?;
    profile.base_image_ids = ids.to_vec();
    store(paths, &profiles)
}

/// Drops a deleted gallery id from base photos. Clears the avatar only when that file is gone.
pub fn forget_gallery_reference(
    paths: &AppPaths,
    gallery_id: &str,
    path: &str,
    file_removed: bool,
) -> Result<()> {
    let mut profiles = load(paths)?;
    let mut changed = false;
    for profile in &mut profiles {
        let before = profile.base_image_ids.len();
        profile.base_image_ids.retain(|id| id != gallery_id);
        if profile.base_image_ids.len() != before {
            changed = true;
        }
        if file_removed && profile.avatar_path.as_deref() == Some(path) {
            profile.avatar_path = None;
            profile.base_image_ids.retain(|id| id != "avatar");
            changed = true;
        }
    }
    if changed {
        store(paths, &profiles)?;
    }
    Ok(())
}

pub fn profile_by_id(paths: &AppPaths, id: &str) -> Result<Profile> {
    load(paths)?
        .into_iter()
        .find(|profile| profile.id == id)
        .ok_or_else(|| Error::msg(format!("profile {id} is not in the library")))
}

pub fn save_profile(paths: &AppPaths, draft: ProfileDraft) -> Result<Profile> {
    save_checked(paths, draft, &crate::safety::SafetyCheckers::builtin())
}

pub(crate) fn save_checked(
    paths: &AppPaths,
    mut draft: ProfileDraft,
    safety: &crate::safety::SafetyCheckers,
) -> Result<Profile> {
    let name = draft.name.trim();
    if name.is_empty() {
        return Err(Error::msg("profile name is empty"));
    }
    migrate_reference_order(paths)?;
    let mut profiles = load(paths)?;
    let existing = draft
        .id
        .as_deref()
        .and_then(|id| profiles.iter().position(|profile| profile.id == id));
    if let (Some(kind), Some(index)) = (draft.kind, existing) {
        if kind != profiles[index].kind {
            return Err(Error::msg("profile kind cannot change"));
        }
    }
    let kind = match (draft.kind, existing) {
        (Some(kind), _) => kind,
        (None, Some(index)) => profiles[index].kind,
        (None, None) => return Err(Error::msg("profile kind is required")),
    };
    if kind == ProfileKind::User
        && draft
            .model_setup_id
            .as_deref()
            .is_some_and(|id| !id.is_empty())
    {
        return Err(Error::msg("model setups link to AI profiles"));
    }
    let mut handle = draft.handle.trim().trim_start_matches('@').to_lowercase();
    if handle.is_empty() {
        handle = existing
            .map(|index| profiles[index].handle.clone())
            .unwrap_or_default();
    }
    if kind == ProfileKind::Ai {
        if handle.is_empty() {
            handle = available_handle(&profiles, name);
        } else if handle.len() > 32
            || !handle
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(Error::msg(
                "Use up to 32 letters A-Z, digits or underscores for the handle",
            ));
        } else if profiles
            .iter()
            .any(|p| p.handle == handle && Some(&p.id) != draft.id.as_ref())
        {
            return Err(Error::msg("Character handle is already taken"));
        }
    } else {
        handle.clear();
    }
    let settings = crate::settings::Settings::load(paths)?;
    if let Some(years) = safety
        .for_settings(&settings)
        .check_character(&draft.traits.age, &settings)?
    {
        draft.traits.age = years.to_string();
    }
    let profile = Profile {
        handle,
        id: draft
            .id
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| new_id("profile")),
        kind,
        name: name.to_string(),
        traits: draft.traits,
        physical_features: draft.physical_features,
        description: draft.description,
        tone: draft.tone,
        story: draft.story,
        limits: draft.limits,
        example_lines: draft.example_lines,
        relationship: draft.relationship,
        speaking_style: draft.speaking_style,
        art_style: draft.art_style.trim().to_string(),
        avatar_path: draft.avatar_path.filter(|path| !path.trim().is_empty()),
        base_image_ids: crate::references::normalize(&clean_base_ids(draft.base_image_ids)),
        model_setup_id: if kind == ProfileKind::Ai {
            draft.model_setup_id.filter(|id| !id.trim().is_empty())
        } else {
            None
        },
        keep_own_memory: kind == ProfileKind::Ai && draft.keep_own_memory,
        memory_bank_id: if kind == ProfileKind::Ai {
            existing
                .and_then(|index| profiles[index].memory_bank_id.clone())
                .or(draft
                    .memory_bank_id
                    .filter(|id| !id.trim().is_empty() && id != crate::helper::HELPER_BANK_ID))
        } else {
            None
        },
        conversation_style: optional_style(kind, draft.conversation_style)?,
        scene_descriptions: if kind == ProfileKind::Ai {
            draft.scene_descriptions
        } else {
            None
        },
        media_frequency: optional_media(kind, draft.media_frequency)?,
        hidden: existing
            .map(|index| profiles[index].hidden)
            .unwrap_or(false),
    };
    if existing.is_some_and(|index| profiles[index].hidden) {
        return Err(Error::msg("the helper profile cannot be changed"));
    }
    let created = existing.is_none();
    if let Some(index) = profiles.iter().position(|item| item.id == profile.id) {
        profiles[index] = profile.clone();
    } else {
        profiles.push(profile.clone());
    }
    store(paths, &profiles)?;
    if created {
        return crate::banks::attach_new_profile(paths, &profile);
    }
    Ok(profile)
}

pub fn link_model_setup(
    paths: &AppPaths,
    profile_id: &str,
    setup_id: Option<&str>,
) -> Result<Profile> {
    link_checked(
        paths,
        profile_id,
        setup_id,
        &crate::safety::SafetyCheckers::builtin(),
    )
}

pub(crate) fn link_checked(
    paths: &AppPaths,
    profile_id: &str,
    setup_id: Option<&str>,
    safety: &crate::safety::SafetyCheckers,
) -> Result<Profile> {
    let mut profile = profile_by_id(paths, profile_id)?;
    if profile.kind != ProfileKind::Ai {
        return Err(Error::msg("model setups link to AI profiles"));
    }
    profile.model_setup_id = setup_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string);
    let draft = ProfileDraft {
        id: Some(profile.id.clone()),
        kind: Some(profile.kind),
        name: profile.name.clone(),
        handle: profile.handle.clone(),
        traits: profile.traits.clone(),
        physical_features: profile.physical_features.clone(),
        description: profile.description.clone(),
        tone: profile.tone.clone(),
        story: profile.story.clone(),
        limits: profile.limits.clone(),
        example_lines: profile.example_lines.clone(),
        relationship: profile.relationship.clone(),
        speaking_style: profile.speaking_style.clone(),
        art_style: profile.art_style.clone(),
        avatar_path: profile.avatar_path.clone(),
        base_image_ids: profile.base_image_ids.clone(),
        model_setup_id: profile.model_setup_id.clone(),
        keep_own_memory: profile.keep_own_memory,
        memory_bank_id: profile.memory_bank_id.clone(),
        conversation_style: profile.conversation_style.clone(),
        scene_descriptions: profile.scene_descriptions,
        media_frequency: profile.media_frequency.clone(),
    };
    save_checked(paths, draft, safety)
}

pub fn delete_profile(paths: &AppPaths, id: &str) -> Result<()> {
    if profile_by_id(paths, id)
        .map(|profile| profile.hidden)
        .unwrap_or(false)
    {
        return Err(Error::msg("the helper profile cannot be deleted"));
    }
    let mut profiles = load(paths)?;
    let before = profiles.len();
    profiles.retain(|profile| profile.id != id);
    if profiles.len() == before {
        return Err(Error::msg(format!("profile {id} is not in the library")));
    }
    store(paths, &profiles)
}

/// The name given to a copy of a saved profile, memory bank, or model setup.
pub fn copy_name(name: &str, locale: Locale) -> String {
    i18n::format(locale, names::COPY, &[("name", Arg::from(name))])
}

pub fn copy_profile(paths: &AppPaths, id: &str) -> Result<Profile> {
    copy_checked(paths, id, &crate::safety::SafetyCheckers::builtin())
}

pub(crate) fn copy_checked(
    paths: &AppPaths,
    id: &str,
    safety: &crate::safety::SafetyCheckers,
) -> Result<Profile> {
    let source = profile_by_id(paths, id)?;
    if source.hidden {
        return Err(Error::msg("the helper profile cannot be copied"));
    }
    let copied = save_checked(
        paths,
        ProfileDraft {
            kind: Some(source.kind),
            name: copy_name(&source.name, app_locale(paths)),
            handle: String::new(),
            traits: source.traits,
            physical_features: source.physical_features,
            description: source.description,
            tone: source.tone,
            story: source.story,
            limits: source.limits,
            example_lines: source.example_lines,
            relationship: source.relationship,
            speaking_style: source.speaking_style,
            art_style: source.art_style,
            avatar_path: source.avatar_path,
            base_image_ids: source.base_image_ids,
            model_setup_id: source.model_setup_id,
            keep_own_memory: source.keep_own_memory,
            memory_bank_id: None,
            conversation_style: source.conversation_style,
            scene_descriptions: source.scene_descriptions,
            media_frequency: source.media_frequency,
            ..ProfileDraft::default()
        },
        safety,
    )?;
    if let Some(bank_id) = source.memory_bank_id.as_deref() {
        let copied_bank = crate::banks::copy_bank(paths, bank_id)?;
        let assigned = crate::banks::set_profile_bank(paths, &copied.id, Some(&copied_bank.id))?;
        if let Some(orphan) = copied.memory_bank_id.as_deref() {
            if orphan != copied_bank.id {
                crate::banks::delete_bank(paths, orphan)?;
            }
        }
        return Ok(assigned);
    }
    Ok(copied)
}

pub fn replace_profiles(paths: &AppPaths, profiles: &[Profile]) -> Result<()> {
    store(paths, profiles)
}

pub fn set_avatar(paths: &AppPaths, profile_id: &str, source: &Path) -> Result<Profile> {
    avatar_checked(
        paths,
        profile_id,
        source,
        &crate::safety::SafetyCheckers::builtin(),
    )
}

pub(crate) fn avatar_checked(
    paths: &AppPaths,
    profile_id: &str,
    source: &Path,
    safety: &crate::safety::SafetyCheckers,
) -> Result<Profile> {
    if !source.is_file() {
        return Err(Error::NotFound(source.to_path_buf()));
    }
    paths.ensure_layout()?;
    let name = source
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| Error::msg("avatar name is missing"))?;
    let dest = paths.avatars_dir().join(format!("{profile_id}-{name}"));
    std::fs::copy(source, &dest)?;
    let mut profile = profile_by_id(paths, profile_id)?;
    profile.avatar_path = Some(dest.to_string_lossy().into());
    save_checked(
        paths,
        ProfileDraft {
            id: Some(profile.id),
            kind: Some(profile.kind),
            name: profile.name,
            handle: profile.handle,
            traits: profile.traits,
            physical_features: profile.physical_features,
            description: profile.description,
            tone: profile.tone,
            story: profile.story,
            limits: profile.limits,
            example_lines: profile.example_lines,
            relationship: profile.relationship,
            speaking_style: profile.speaking_style,
            art_style: profile.art_style,
            avatar_path: profile.avatar_path,
            base_image_ids: profile.base_image_ids,
            model_setup_id: profile.model_setup_id,
            keep_own_memory: profile.keep_own_memory,
            memory_bank_id: profile.memory_bank_id.clone(),
            conversation_style: profile.conversation_style,
            scene_descriptions: profile.scene_descriptions,
            media_frequency: profile.media_frequency,
        },
        safety,
    )
}

/// Makes one of the profile's gallery images its avatar. The avatar uses the gallery file
/// itself, so the source recorded for that file stays intact for the safety checks.
pub fn set_avatar_from_gallery(
    paths: &AppPaths,
    profile_id: &str,
    gallery_id: &str,
) -> Result<Profile> {
    migrate_reference_order(paths)?;
    let mut profiles = load(paths)?;
    let profile = profiles
        .iter_mut()
        .find(|profile| profile.id == profile_id)
        .ok_or_else(|| Error::msg(format!("profile {profile_id} is not in the library")))?;
    if profile.hidden {
        return Err(Error::msg("the helper profile cannot be changed"));
    }
    let record = crate::gallery::list_gallery(paths, profile_id)?
        .into_iter()
        .find(|record| record.id == gallery_id && record.kind == "image")
        .ok_or_else(|| {
            Error::msg(format!(
                "image {gallery_id} is not in this profile's gallery"
            ))
        })?;
    let path = record.path.trim();
    if !Path::new(path).is_file() {
        return Err(Error::NotFound(path.into()));
    }
    profile.avatar_path = Some(path.to_string());
    // A chosen image that was already a reference keeps its priority.
    let ids: Vec<String> = profile
        .base_image_ids
        .iter()
        .map(|id| {
            if id == gallery_id {
                "avatar".to_string()
            } else {
                id.clone()
            }
        })
        .collect();
    profile.base_image_ids = crate::references::normalize(&ids);
    let updated = profile.clone();
    store(paths, &profiles)?;
    Ok(updated)
}

fn optional_style(kind: ProfileKind, value: Option<String>) -> Result<Option<String>> {
    if kind != ProfileKind::Ai {
        return Ok(None);
    }
    match value {
        Some(text) if !text.trim().is_empty() => Ok(Some(crate::conversation::parse_style(&text)?)),
        _ => Ok(None),
    }
}

fn optional_media(kind: ProfileKind, value: Option<String>) -> Result<Option<String>> {
    if kind != ProfileKind::Ai {
        return Ok(None);
    }
    match value {
        Some(text) if !text.trim().is_empty() => {
            Ok(Some(crate::conversation::parse_media_frequency(&text)?))
        }
        _ => Ok(None),
    }
}

fn available_handle(profiles: &[Profile], name: &str) -> String {
    let mut base: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(22)
        .collect();
    base.make_ascii_lowercase();
    if base.is_empty() {
        base.push_str("character");
    }
    let mut candidate = base.clone();
    let mut n = 2;
    while profiles.iter().any(|p| p.handle == candidate) {
        candidate = format!("{base}{n}");
        n += 1;
    }
    candidate
}

fn load(paths: &AppPaths) -> Result<Vec<Profile>> {
    let path = paths.profiles_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let mut profiles: Vec<Profile> = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    for i in 0..profiles.len() {
        if profiles[i].kind == ProfileKind::Ai && profiles[i].handle.is_empty() {
            profiles[i].handle = available_handle(&profiles, &profiles[i].name);
        }
    }
    Ok(profiles)
}

fn clean_base_ids(ids: Vec<String>) -> Vec<String> {
    let mut kept = Vec::new();
    for id in ids {
        let id = id.trim();
        if id.is_empty() || kept.iter().any(|known| known == id) {
            continue;
        }
        kept.push(id.to_string());
    }
    kept
}

fn store(paths: &AppPaths, profiles: &[Profile]) -> Result<()> {
    paths.ensure_layout()?;
    std::fs::write(
        paths.profiles_path(),
        serde_json::to_string_pretty(profiles)?,
    )?;
    Ok(())
}

pub fn new_id(prefix: &str) -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{millis}-{seq}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn draft(kind: ProfileKind, name: &str) -> ProfileDraft {
        ProfileDraft {
            kind: Some(kind),
            name: name.into(),
            physical_features: "tall".into(),
            description: "a traveler".into(),
            tone: "warm".into(),
            story: "arrived at dusk".into(),
            limits: "no spoilers".into(),
            example_lines: "Hello there.".into(),
            relationship: "guide".into(),
            speaking_style: "short sentences".into(),
            art_style: "ink drawing".into(),
            ..ProfileDraft::default()
        }
    }

    #[test]
    fn saves_and_reuses_profiles() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let user = save_profile(&paths, draft(ProfileKind::User, "Miguel")).unwrap();
        let ai = save_profile(&paths, draft(ProfileKind::Ai, "Mara")).unwrap();
        assert_eq!(user.kind, ProfileKind::User);
        assert_eq!(user.relationship, "guide");
        assert_eq!(user.speaking_style, "short sentences");
        assert_eq!(ai.relationship, "guide");
        assert_eq!(ai.speaking_style, "short sentences");
        assert_eq!(ai.art_style, "ink drawing");
        assert_eq!(user.art_style, "ink drawing");
        assert_eq!(list_profiles(&paths).unwrap().len(), 2);
        let mut edited = draft(ProfileKind::Ai, "Mara");
        edited.id = Some(ai.id.clone());
        edited.tone = "quiet".into();
        let saved = save_profile(&paths, edited).unwrap();
        assert_eq!(saved.id, ai.id);
        assert_eq!(profile_by_id(&paths, &ai.id).unwrap().tone, "quiet");
        assert!(profile_by_id(&paths, "missing").is_err());
        assert!(save_profile(&paths, draft(ProfileKind::User, "  ")).is_err());
        let mut no_kind = draft(ProfileKind::User, "No kind");
        no_kind.kind = None;
        assert!(save_profile(&paths, no_kind).is_err());
        let mut user_setup = draft(ProfileKind::User, "Miguel");
        user_setup.id = Some(user.id.clone());
        user_setup.model_setup_id = Some("setup-1".into());
        assert!(save_profile(&paths, user_setup).is_err());
        assert!(user.memory_bank_id.is_none());
        assert!(ai.memory_bank_id.is_some());
        let mut user_to_ai = draft(ProfileKind::Ai, "Miguel");
        user_to_ai.id = Some(user.id.clone());
        assert!(save_profile(&paths, user_to_ai).is_err());
        let mut ai_to_user = draft(ProfileKind::User, "Mara");
        ai_to_user.id = Some(ai.id.clone());
        assert!(save_profile(&paths, ai_to_user).is_err());
        assert_eq!(
            profile_by_id(&paths, &user.id).unwrap().kind,
            ProfileKind::User
        );
        assert_eq!(profile_by_id(&paths, &ai.id).unwrap().kind, ProfileKind::Ai);
    }

    #[test]
    fn loads_old_profiles_and_keeps_physical_traits() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        std::fs::write(
            paths.profiles_path(),
            r#"[{"id":"old-1","kind":"ai","name":"Mara","physical_features":"Dark hair"}]"#,
        )
        .unwrap();
        let old = profile_by_id(&paths, "old-1").unwrap();
        assert_eq!(old.physical_features, "Dark hair");
        assert_eq!(old.traits, PhysicalTraits::default());
        assert_eq!(old.art_style, "");
        let user = save_profile(&paths, draft(ProfileKind::User, "Miguel")).unwrap();
        let prompt = crate::chats::build_prompt(&user, &old, &[]);
        assert!(prompt.contains("Extra physical features: Dark hair\n"));
        assert!(!prompt.contains("Age:"));

        let values = [
            ("age", "Age", "34"),
            ("gender", "Gender", "Woman"),
            ("height", "Height", "170 cm"),
            ("weight", "Weight", "64 kg"),
            ("build", "Build", "Athletic"),
            ("skin_tone", "Skin tone", "Olive"),
            ("hair_color", "Hair color", "Black"),
            ("hair_style", "Hair style", "Short curls"),
            ("eye_color", "Eye color", "Green"),
            ("face", "Face", "Oval"),
            ("ancestry", "Ancestry", "Portuguese"),
            ("facial_hair", "Facial hair", "None"),
            ("eyebrows", "Eyebrows", "Straight"),
            ("nose", "Nose", "Straight"),
            ("lips", "Lips", "Full"),
            ("glasses", "Glasses", "None"),
            ("outfit", "Usual outfit", "Navy coat"),
            (
                "distinguishing_features",
                "Distinguishing features",
                "Scar on the chin",
            ),
        ];
        let mut json = serde_json::json!({
            "id": "old-1",
            "kind": "ai",
            "name": "Mara",
            "physical_features": "Dark hair",
        });
        for (key, _, value) in values {
            json[key] = value.into();
        }
        save_profile(&paths, serde_json::from_value(json).unwrap()).unwrap();
        let saved = profile_by_id(&paths, "old-1").unwrap();
        let stored = serde_json::to_value(&saved).unwrap();
        let prompt = crate::chats::build_prompt(&user, &saved, &[]);
        for (key, label, value) in values {
            assert_eq!(stored[key], value);
            assert!(prompt.contains(&format!("\n{label}: {value}\n")), "{label}");
        }
        assert!(prompt.contains("Extra physical features: Dark hair\n"));

        let avatar = dir.path().join("face.png");
        std::fs::write(&avatar, b"png").unwrap();
        assert_eq!(
            link_model_setup(&paths, "old-1", Some("setup-1"))
                .unwrap()
                .traits,
            saved.traits
        );
        assert_eq!(
            set_avatar(&paths, "old-1", &avatar).unwrap().traits,
            saved.traits
        );
        assert_eq!(copy_profile(&paths, "old-1").unwrap().traits, saved.traits);
        let mut chosen = saved.clone();
        chosen.base_image_ids = vec![
            " avatar ".into(),
            "gallery-1".into(),
            "gallery-1".into(),
            "".into(),
        ];
        let stored = save_profile(
            &paths,
            serde_json::from_value(serde_json::to_value(&chosen).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(stored.base_image_ids, ["avatar", "gallery-1"]);
        assert_eq!(
            copy_profile(&paths, "old-1").unwrap().base_image_ids,
            ["avatar", "gallery-1"]
        );
        assert_eq!(
            set_avatar(&paths, "old-1", &avatar).unwrap().base_image_ids,
            ["avatar", "gallery-1"]
        );
        assert_eq!(
            link_model_setup(&paths, "old-1", Some("setup-1"))
                .unwrap()
                .base_image_ids,
            ["avatar", "gallery-1"]
        );
    }

    #[test]
    fn a_gallery_image_becomes_the_avatar_and_keeps_its_source() {
        use crate::gallery::{self, GalleryRecord};
        use crate::image_mark;
        use crate::references;
        use crate::safety::{
            BaseSafetyChecker, SafetyChecker, SafetyMedia, SafetyRequest, REFERENCE_PHOTO,
        };

        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let make = |name: &str, kind| {
            save_profile(
                &paths,
                ProfileDraft {
                    kind: Some(kind),
                    name: name.into(),
                    ..ProfileDraft::default()
                },
            )
            .unwrap()
        };
        let ai = make("Mara", ProfileKind::Ai);
        let user = make("Ana", ProfileKind::User);
        let fixture = b"\xff\xd8\xff\xda\x00\x02\xff\xd9".to_vec();
        let uploaded = references::upload(&paths, &ai.id, "upload.jpg", &fixture).unwrap();
        let derived_bytes = image_mark::marked(&fixture, true).unwrap().unwrap();
        let derived = references::upload(&paths, &ai.id, "derived.jpg", &derived_bytes).unwrap();
        let made = paths.outputs_dir().join("image-1.jpg");
        image_mark::publish(&paths, &made, &fixture, false).unwrap();
        let synthetic_bytes = std::fs::read(&made).unwrap();
        let synthetic = gallery::record_profile_image(
            &paths,
            &ai.id,
            &crate::media::MediaResult {
                path: made,
                prompt: "harbor".into(),
                kind: "image".into(),
                device: crate::hardware::DeviceKind::Cpu,
                runner_id: "test".into(),
                model_id: "test".into(),
                offline: true,
            },
            "harbor",
        )
        .unwrap();

        let picked = set_avatar_from_gallery(&paths, &ai.id, &synthetic.id).unwrap();
        assert_eq!(picked.avatar_path.as_deref(), Some(synthetic.path.as_str()));
        assert!(picked.base_image_ids.is_empty());
        assert_eq!(gallery::list_gallery(&paths, &ai.id).unwrap().len(), 3);

        references::set_references(&paths, &ai.id, &[derived.id.clone(), uploaded.id.clone()])
            .unwrap();
        let settings = crate::settings::Settings::default();
        for (record, bytes, rank) in [(&uploaded, &fixture, 1), (&derived, &derived_bytes, 0)] {
            let picked = set_avatar_from_gallery(&paths, &ai.id, &record.id).unwrap();
            assert_eq!(picked.base_image_ids[rank], "avatar");
            assert!(!picked.base_image_ids.contains(&record.id));
            let photos = references::photos(&paths, &picked).unwrap();
            assert_eq!(photos[rank].path, record.path);
            assert_eq!(&std::fs::read(&photos[rank].path).unwrap(), bytes);
            let asked = SafetyRequest::screening(
                SafetyMedia::Image,
                "woman in lingerie",
                None,
                Some(Path::new(&photos[rank].path)),
                &[],
                &settings,
            )
            .with_paths(&paths);
            assert!(asked.uses_real_photo());
            let refused = BaseSafetyChecker.check(&asked).unwrap_err();
            assert!(refused.to_string().contains(REFERENCE_PHOTO));
        }
        let picked = set_avatar_from_gallery(&paths, &ai.id, &synthetic.id).unwrap();
        assert_eq!(picked.base_image_ids, ["avatar"]);
        assert_eq!(
            std::fs::read(picked.avatar_path.unwrap()).unwrap(),
            synthetic_bytes
        );
        let kept = profile_by_id(&paths, &ai.id).unwrap();
        assert!(!image_mark::may_be_real_photo(
            &paths,
            Path::new(kept.avatar_path.as_deref().unwrap())
        ));

        gallery::record_upload(
            &paths,
            &GalleryRecord {
                id: "clip".into(),
                profile_id: ai.id.clone(),
                path: "clip.mp4".into(),
                kind: "video".into(),
                ..GalleryRecord::default()
            },
        )
        .unwrap();
        assert!(set_avatar_from_gallery(&paths, "missing", &uploaded.id).is_err());
        assert!(set_avatar_from_gallery(&paths, &user.id, &uploaded.id).is_err());
        assert!(set_avatar_from_gallery(&paths, &ai.id, "clip").is_err());
        std::fs::remove_file(&derived.path).unwrap();
        assert!(set_avatar_from_gallery(&paths, &ai.id, &derived.id).is_err());

        gallery::delete_gallery_item(&paths, &synthetic.id).unwrap();
        let cleared = profile_by_id(&paths, &ai.id).unwrap();
        assert_eq!(cleared.avatar_path, None);
        assert!(cleared.base_image_ids.is_empty());

        replace_profiles(
            &paths,
            &[Profile {
                hidden: true,
                ..cleared
            }],
        )
        .unwrap();
        assert!(set_avatar_from_gallery(&paths, &ai.id, &uploaded.id).is_err());
    }

    #[test]
    fn uploads_stay_possible_real_photos_whatever_their_metadata() {
        use crate::image_mark;
        use crate::media::{attach_bytes, MediaResult};
        use crate::references;
        use crate::safety::{
            BaseSafetyChecker, SafetyChecker, SafetyMedia, SafetyRequest, REFERENCE_PHOTO,
        };

        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let ai = save_profile(&paths, draft(ProfileKind::Ai, "Mara")).unwrap();
        let settings = crate::settings::Settings::default();
        let refuses = |path: &str| {
            let asked = SafetyRequest::screening(
                SafetyMedia::Image,
                "woman in lingerie",
                None,
                Some(Path::new(path)),
                &[],
                &settings,
            )
            .with_paths(&paths);
            BaseSafetyChecker
                .check(&asked)
                .err()
                .is_some_and(|error| error.to_string().contains(REFERENCE_PHOTO))
        };

        let fixture: &[u8] = include_bytes!("../../../ui/mock-image.png");
        let generated = paths.outputs_dir().join("image-1.png");
        image_mark::publish(&paths, &generated, fixture, false).unwrap();
        let generated_bytes = std::fs::read(&generated).unwrap();
        let own = crate::gallery::record_profile_image(
            &paths,
            &ai.id,
            &MediaResult {
                path: generated.clone(),
                prompt: "harbor".into(),
                kind: "image".into(),
                device: crate::hardware::DeviceKind::Cpu,
                runner_id: "test".into(),
                model_id: "test".into(),
                offline: true,
            },
            "harbor",
        )
        .unwrap();
        assert!(!refuses(&own.path));

        let jpeg = image_mark::marked(b"\xff\xd8\xff\xda\x00\x02\xff\xd9", false)
            .unwrap()
            .unwrap();
        let mut forged = image_mark::marked(fixture, false).unwrap().unwrap();
        forged.extend(b"other");
        for bytes in [&forged, &generated_bytes, &jpeg] {
            assert!(image_mark::read(bytes).is_some_and(|mark| !mark.from_reference_photo));
            let upload = references::upload(&paths, &ai.id, "image.png", bytes).unwrap();
            assert_eq!(&std::fs::read(&upload.path).unwrap(), bytes);
            assert!(refuses(&upload.path));
            let picked = set_avatar_from_gallery(&paths, &ai.id, &upload.id).unwrap();
            assert!(refuses(&picked.avatar_path.unwrap()));

            let attached = attach_bytes(&paths, "face.png", bytes).unwrap();
            let path = attached.path.to_string_lossy();
            assert!(refuses(&path));
            let avatar = set_avatar(&paths, &ai.id, &attached.path).unwrap();
            assert!(refuses(&avatar.avatar_path.unwrap()));
        }
        let copied = set_avatar(&paths, &ai.id, &generated).unwrap();
        assert!(refuses(&copied.avatar_path.unwrap()));

        crate::gallery::delete_gallery_item(&paths, &own.id).unwrap();
        assert_eq!(
            std::fs::read_dir(paths.generated_images_dir())
                .unwrap()
                .count(),
            0
        );
    }

    #[test]
    fn links_setup_and_avatar_to_ai_profile() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let user = save_profile(&paths, draft(ProfileKind::User, "Miguel")).unwrap();
        let ai = save_profile(&paths, draft(ProfileKind::Ai, "Mara")).unwrap();
        let linked = link_model_setup(&paths, &ai.id, Some("setup-1")).unwrap();
        assert_eq!(linked.model_setup_id.as_deref(), Some("setup-1"));
        assert!(link_model_setup(&paths, &user.id, Some("setup-1")).is_err());
        let avatar = dir.path().join("face.png");
        std::fs::write(&avatar, b"png").unwrap();
        let with_avatar = set_avatar(&paths, &ai.id, &avatar).unwrap();
        assert!(with_avatar.avatar_path.unwrap().contains("face.png"));
        assert!(set_avatar(&paths, &ai.id, &dir.path().join("missing.png")).is_err());
        let cleared = link_model_setup(&paths, &ai.id, Some("  ")).unwrap();
        assert!(cleared.model_setup_id.is_none());
        let copied = copy_profile(&paths, &ai.id).unwrap();
        assert_eq!(copied.name, copy_name("Mara", app_locale(&paths)));
        assert_eq!(copy_name("Mara", Locale::default()), "Mara copy");
        assert_eq!(
            copy_name("Mara", i18n::resolve("pt-BR", "")),
            "Mara (cópia)"
        );
        assert_ne!(copied.id, ai.id);
        assert!(copy_profile(&paths, "missing").is_err());
        delete_profile(&paths, &copied.id).unwrap();
        assert!(profile_by_id(&paths, &copied.id).is_err());
        assert!(delete_profile(&paths, "missing").is_err());
        let mut kept = draft(ProfileKind::Ai, "Nia");
        kept.keep_own_memory = true;
        let nia = save_profile(&paths, kept).unwrap();
        assert!(nia.keep_own_memory);
        crate::store::insert_memory(
            &paths,
            &crate::memory::Memory {
                id: "mem-nia".into(),
                chat_id: None,
                persona_id: Some(nia.id.clone()),
                scope: "persona".into(),
                kind: "fact".into(),
                text: "Nia keeps a map.".into(),
                pinned: false,
                user_edited: true,
                origin: "user".into(),
                superseded_by: None,
                stale: false,
                created_at: 1,
                source_message_ids: Vec::new(),
                bank_id: None,
                tense: "current".into(),
                edited_by: None,
            },
        )
        .unwrap();
        let mut stored = crate::store::memory_by_id(&paths, "mem-nia").unwrap();
        stored.bank_id = nia.memory_bank_id.clone();
        crate::store::update_memory(&paths, &stored).unwrap();
        let nia_copy = copy_profile(&paths, &nia.id).unwrap();
        assert!(crate::banks::memories_for_profile(&paths, &nia_copy.id)
            .unwrap()
            .iter()
            .any(|memory| memory.text.contains("map")));
    }
}
