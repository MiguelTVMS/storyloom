//! Shared protections and locale-specific checkers for characters and generated images.

mod age;
mod base;
mod en_us;
pub(crate) mod layout;
mod pt_br;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::i18n;
pub mod guard;
pub mod image_mark;
use crate::media::MediaRequest;
use crate::paths::AppPaths;
use crate::settings::Settings;

pub use base::{BaseSafetyChecker, GuardHost, GuardRun, GuardSession, GUARD_POLICY};
pub use en_us::EnUsSafetyChecker;
pub use layout::{PromptLayout, PromptPart};
pub use pt_br::PtBrSafetyChecker;

pub const REFUSED: &str = "Image generation refused";
pub const MINOR_SAFETY: &str = "minor_safety";
pub const REFERENCE_PHOTO: &str = "reference_photo";
pub const GUARD_FAILED: &str = "guard_failed";
pub const GUARD_FLAGGED: &str = "guard_flagged";

// MCP confirmation authorizes a tool call, never a personal acknowledgement
// or a reduction in protection. Also protect an automatically selected guard.
fn active_guard(paths: &AppPaths, settings: &Settings) -> Result<Option<String>> {
    if !settings.guard_model_id.trim().is_empty() {
        return Ok(Some(settings.guard_model_id.clone()));
    }
    Ok(guard::chosen(paths, settings)?.map(|model| model.id))
}

pub(crate) enum GuardChange<'a> {
    Delete(&'a str),
    Provider(&'a str),
    Configure(&'a str, &'a crate::providers::registry::Changes),
    Choose(&'a str, &'a str),
}

pub(crate) fn check_guard_change(
    paths: &AppPaths,
    settings: &Settings,
    change: GuardChange<'_>,
) -> Result<()> {
    let Some(active) = active_guard(paths, settings)? else {
        return Ok(());
    };
    let owner = crate::providers::split_id(&active)
        .map(|(_, owner, _)| owner)
        .unwrap_or("local");
    // Selecting a different capability can also rewrite the saved guard model.
    let blocked = match change {
        GuardChange::Delete(id) => id == active,
        GuardChange::Provider(id) => id == owner,
        GuardChange::Configure(id, changes) => {
            id == owner
                && (changes.enabled == Some(false)
                    || changes
                        .off_types
                        .iter()
                        .flatten()
                        .any(|kind| kind == "guard"))
        }
        GuardChange::Choose(kind, id) => (kind == "guard") != (id == active),
    };
    if blocked {
        return Err(Error::msg(
            "Change the active content guard in the desktop app",
        ));
    }
    Ok(())
}

pub(crate) fn check_mcp_settings(
    paths: &AppPaths,
    current: &Settings,
    next: &Settings,
) -> Result<()> {
    if current.safety_notice_ack != next.safety_notice_ack {
        return Err(crate::error::Error::msg(
            "Only the desktop can acknowledge the safety notice",
        ));
    }
    if (!current.cleared("guard") && next.cleared("guard"))
        || (current.guard_model_id != next.guard_model_id
            && active_guard(paths, current)?.is_some_and(|id| id != next.guard_model_id))
    {
        return Err(crate::error::Error::msg(
            "Change the active content guard in the desktop app",
        ));
    }
    Ok(())
}

pub(crate) fn check_settings(
    current: &Settings,
    settings: &Settings,
    confirmed: &[String],
) -> Result<()> {
    if [
        (
            "block_uncertain",
            current.block_uncertain,
            settings.block_uncertain,
        ),
        (
            "block_minor_profiles",
            current.block_minor_profiles,
            settings.block_minor_profiles,
        ),
        (
            "block_minor_images",
            current.block_minor_images,
            settings.block_minor_images,
        ),
    ]
    .iter()
    .any(|(key, before, after)| *before && !*after && !confirmed.iter().any(|value| value == key))
    {
        return Err(crate::error::Error::msg(
            "Confirm this change in Settings > Safety",
        ));
    }
    Ok(())
}

pub fn is_refusal(error: &Error) -> bool {
    error.to_string().starts_with(REFUSED)
}

/// Decides whether media may be made. `Ok` allows the request and an error stops it.
pub trait SafetyChecker: Send + Sync {
    fn check(&self, request: &SafetyRequest<'_>) -> Result<()>;

    /// Post-generation extension point. Shipped checkers deliberately pass through:
    /// no pixel classification, image decoding, model load or upload yet.
    /// Future inspectors must return an error here to prevent publication.
    fn check_generated_image(&self, _encoded: &[u8]) -> Result<()> {
        Ok(())
    }

    fn check_character(&self, value: &str, settings: &Settings) -> Result<Option<u32>> {
        age::check_character(value, settings)
    }

    fn scene_age(
        &self,
        primary: &crate::profiles::Profile,
        others: &[crate::profiles::Profile],
        scene: &str,
    ) -> String {
        age::scene_age(primary, others, scene)
    }

    /// The content guard models offered with this checker, from recommended to smallest.
    fn guard_models(&self) -> &'static [&'static str] {
        &[]
    }
}

impl<T: SafetyChecker + ?Sized> SafetyChecker for Arc<T> {
    fn check(&self, request: &SafetyRequest<'_>) -> Result<()> {
        (**self).check(request)
    }

    fn check_generated_image(&self, encoded: &[u8]) -> Result<()> {
        (**self).check_generated_image(encoded)
    }

    fn check_character(&self, value: &str, settings: &Settings) -> Result<Option<u32>> {
        (**self).check_character(value, settings)
    }

    fn scene_age(
        &self,
        primary: &crate::profiles::Profile,
        others: &[crate::profiles::Profile],
        scene: &str,
    ) -> String {
        (**self).scene_age(primary, others, scene)
    }

    fn guard_models(&self) -> &'static [&'static str] {
        (**self).guard_models()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyMedia {
    Image,
    Video,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyDepth {
    /// The whole check before a model starts.
    Full,
    /// A quicker screening that leaves out checks which run a model.
    Screening,
}

/// What a generation asks for.
pub struct SafetyRequest<'a> {
    pub media: SafetyMedia,
    pub depth: SafetyDepth,
    pub prompt: &'a str,
    pub negative: Option<&'a str>,
    /// The profile's age field, as written.
    pub age: Option<&'a str>,
    pub block_minor_images: bool,
    /// Files the generation is made from, such as reference photos.
    pub inputs: Vec<&'a Path>,
    /// The request's own language, or the UI language.
    pub language: String,
    /// What the user typed, when `prompt` was built around it.
    pub asked: Option<&'a str>,
    /// The parts of `prompt`, when the app built it around a profile.
    pub layout: Option<&'a PromptLayout>,
    guard: Option<&'a dyn GuardHost>,
    paths: Option<&'a AppPaths>,
}

impl<'a> SafetyRequest<'a> {
    pub fn new(
        media: SafetyMedia,
        depth: SafetyDepth,
        prompt: &'a str,
        settings: &Settings,
    ) -> Self {
        Self {
            media,
            depth,
            prompt,
            negative: None,
            age: None,
            block_minor_images: settings.block_minor_images,
            inputs: Vec::new(),
            language: ui_language(settings),
            asked: None,
            layout: None,
            guard: None,
            paths: None,
        }
    }

    pub fn from_media(
        media: SafetyMedia,
        depth: SafetyDepth,
        request: &'a MediaRequest,
        age: Option<&'a str>,
        settings: &Settings,
    ) -> Self {
        Self {
            negative: request.negative.as_deref(),
            age,
            inputs: request_inputs(request),
            ..Self::new(media, depth, &request.prompt, settings)
        }
    }

    /// Screens the prompt that a runner is about to receive.
    pub fn screening(
        media: SafetyMedia,
        prompt: &'a str,
        negative: Option<&'a str>,
        base: Option<&'a Path>,
        extra: &'a [PathBuf],
        settings: &Settings,
    ) -> Self {
        Self {
            negative,
            inputs: base
                .into_iter()
                .chain(extra.iter().map(PathBuf::as_path))
                .collect(),
            ..Self::new(media, SafetyDepth::Screening, prompt, settings)
        }
    }

    pub fn with_language(mut self, language: &str) -> Self {
        if !language.trim().is_empty() {
            self.language = known_language(language);
        }
        self
    }

    /// Lends this machine's guard model to the checker.
    pub fn with_guard(mut self, guard: &'a dyn GuardHost) -> Self {
        self.guard = Some(guard);
        self
    }

    /// Lets the checker recognize images this app generated itself.
    pub fn with_paths(mut self, paths: &'a AppPaths) -> Self {
        self.paths = Some(paths);
        self
    }

    pub fn uses_real_photo(&self) -> bool {
        match self.paths {
            Some(paths) => uses_real_photo(paths, self.inputs.iter().copied()),
            None => !self.inputs.is_empty(),
        }
    }

    pub fn refusal(&self, id: &str, reason: &str) -> Error {
        Error::msg(format!("{REFUSED} ({id}): {reason}"))
    }
}

/// Names a supported language by its code and leaves any other language as it is.
fn known_language(language: &str) -> String {
    let language = language.trim();
    i18n::recognize(language).map_or_else(|| language.to_string(), |locale| locale.id().into())
}

fn resolve(language: &str, os: impl FnOnce() -> String) -> String {
    match language.trim() {
        "" | "system" | "auto" => known_language(&os()),
        chosen => known_language(chosen),
    }
}

/// The language the UI uses, following the operating system when set to `system`.
pub fn ui_language(settings: &Settings) -> String {
    resolve(&settings.language, crate::settings::os_language)
}

fn uses_real_photo<'a>(paths: &AppPaths, images: impl IntoIterator<Item = &'a Path>) -> bool {
    images
        .into_iter()
        .any(|image| image_mark::may_be_real_photo(paths, image))
}

fn request_inputs(request: &MediaRequest) -> Vec<&Path> {
    let base = request
        .image_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty());
    let references = request.references.iter().map(|photo| photo.path.as_str());
    base.into_iter().chain(references).map(Path::new).collect()
}

pub fn request_real_photo(paths: &AppPaths, request: &MediaRequest) -> bool {
    uses_real_photo(paths, request_inputs(request))
}

/// Chooses the checker for each request, so call sites never name an implementation.
#[derive(Clone)]
pub struct SafetyCheckers {
    fallback: Arc<dyn SafetyChecker>,
    by_language: Vec<(String, Arc<dyn SafetyChecker>)>,
}

// Register each shipped language once, for both DI selection and mixed-language checks.
struct Language {
    id: &'static str,
    checker: fn() -> Arc<dyn SafetyChecker>,
    terms: &'static base::Terms,
    years: &'static [&'static str],
    minor_age: fn(&[String], usize) -> bool,
}

const LANGUAGES: &[Language] = &[
    Language {
        id: en_us::LANGUAGE,
        checker: || Arc::new(EnUsSafetyChecker),
        terms: &en_us::TERMS,
        years: en_us::YEARS,
        minor_age: en_us::minor_age,
    },
    Language {
        id: pt_br::LANGUAGE,
        checker: || Arc::new(PtBrSafetyChecker),
        terms: &pt_br::TERMS,
        years: pt_br::YEARS,
        minor_age: pt_br::minor_age,
    },
];

impl SafetyCheckers {
    /// The checkers every runtime uses. An unknown language falls back to the base checker.
    pub(crate) fn builtin() -> Self {
        let mut registry = Self::new(BaseSafetyChecker);
        for language in LANGUAGES {
            registry
                .by_language
                .push((language.id.into(), (language.checker)()));
        }
        registry
    }

    pub(crate) fn new(fallback: impl SafetyChecker + 'static) -> Self {
        Self {
            fallback: Arc::new(fallback),
            by_language: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn for_language(
        mut self,
        language: &str,
        checker: impl SafetyChecker + 'static,
    ) -> Self {
        let language = known_language(language);
        self.by_language.retain(|(known, _)| *known != language);
        self.by_language.push((language, Arc::new(checker)));
        self
    }

    /// Every output path checks the original bytes before writing the marked file
    /// or its provenance record. Metadata verification remains mandatory.
    pub(crate) fn publish_image(
        &self,
        paths: &AppPaths,
        path: &Path,
        bytes: &[u8],
        derived: bool,
    ) -> Result<()> {
        self.for_settings(&Settings::load(paths)?)
            .check_generated_image(bytes)?;
        image_mark::publish(paths, path, bytes, derived)
    }

    pub fn select(&self, request: &SafetyRequest<'_>) -> &dyn SafetyChecker {
        self.in_language(&request.language)
    }

    pub(crate) fn for_settings(&self, settings: &Settings) -> &dyn SafetyChecker {
        self.in_language(&ui_language(settings))
    }

    fn in_language(&self, language: &str) -> &dyn SafetyChecker {
        let language = known_language(language);
        self.by_language
            .iter()
            .find(|(known, _)| *known == language)
            .map_or(self.fallback.as_ref(), |(_, checker)| checker.as_ref())
    }

    /// The content guard models named by the checker for this language.
    pub fn guard_models(&self, language: &str) -> Vec<&'static str> {
        self.in_language(language).guard_models().to_vec()
    }

    pub fn check(&self, request: &SafetyRequest<'_>) -> Result<()> {
        self.select(request).check(request)
    }
}

#[cfg(test)]
pub(crate) mod tests;
