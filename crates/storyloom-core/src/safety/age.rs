//! Age policy shared across the localized checkers. Profile storage and LAN
//! messages retain their string format for compatibility with existing libraries.
use super::{base::normalize, ui_language, LANGUAGES};
use crate::error::{Error, Result};
use crate::i18n::{self, keys::core::safety};
use crate::profiles::Profile;
use crate::settings::Settings;

pub(super) fn age_years(value: &str) -> Option<u32> {
    let normalized = icu_normalizer::ComposingNormalizer::new_nfkc().normalize(value);
    let value = normalized.trim().to_lowercase();
    let unit = value.trim_start_matches(|ch: char| ch.is_ascii_digit());
    if !unit.is_empty()
        && !LANGUAGES
            .iter()
            .any(|lang| lang.years.contains(&unit.trim()))
    {
        return None;
    }
    value[..value.len() - unit.len()].parse().ok()
}

// None means no profile. Some("") denotes a profile without an age.
pub(super) fn needs_age_protection(age: Option<&str>) -> bool {
    age.is_some_and(|value| age_years(value).is_none_or(|years| years < 18))
}

pub(super) fn check_character(age: &str, settings: &Settings) -> Result<Option<u32>> {
    if age.trim().is_empty() {
        return Ok(None);
    }
    let key = match age_years(age) {
        Some(years) if settings.block_minor_profiles && years < 18 => safety::MINOR_PROFILES,
        Some(years) => return Ok(Some(years)),
        None => safety::INVALID_AGE,
    };
    Err(Error::msg(i18n::text(
        i18n::resolve(&ui_language(settings), ""),
        key,
    )))
}

/// Only consider participants named in the image request, not unrelated chat history.
pub(super) fn scene_age(primary: &Profile, others: &[Profile], scene: &str) -> String {
    let mut age = primary.traits.age.clone();
    let words = |s: &str| format!(" {} ", normalize(s));
    let scene = words(scene);
    for other in others {
        if [&other.name, &other.handle]
            .iter()
            .any(|name| !name.trim().is_empty() && scene.contains(&words(name)))
        {
            let years = age_years(&other.traits.age);
            if years.is_some_and(|n| n < 18) {
                return other.traits.age.clone();
            }
            if years.is_none() && age_years(&age).is_some_and(|n| n >= 18) {
                age.clear();
            }
        }
    }
    age
}
