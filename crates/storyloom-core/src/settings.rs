use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::hardware::DeviceChoice;
use crate::i18n::{self, Locale};
use crate::logging::LogLevel;
use crate::paths::AppPaths;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub device: DeviceChoice,
    pub temperature: f32,
    #[serde(default = "default_top_p")]
    pub top_p: f32,
    pub max_tokens: u32,
    pub context_length: u32,
    #[serde(default = "default_image_steps")]
    pub image_steps: u32,
    #[serde(default = "default_image_cfg")]
    pub image_cfg: f32,
    #[serde(default = "default_image_size")]
    pub image_width: u32,
    #[serde(default = "default_image_size")]
    pub image_height: u32,
    #[serde(default = "default_image_seed")]
    pub image_seed: i64,
    #[serde(default = "default_audio_voice")]
    pub audio_voice: String,
    #[serde(default = "default_audio_speed")]
    pub audio_speed: f32,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub last_chat_id: Option<String>,
    #[serde(default = "default_window_width")]
    pub window_width: u32,
    #[serde(default = "default_window_height")]
    pub window_height: u32,
    #[serde(default)]
    pub window_x: Option<i32>,
    #[serde(default)]
    pub window_y: Option<i32>,
    #[serde(default)]
    pub window_maximized: bool,
    /// Empty until the window saves its state for the first time.
    #[serde(default)]
    pub window_state: Option<crate::window_state::WindowMode>,
    #[serde(default)]
    pub disclaimer_ack: bool,
    #[serde(default)]
    pub use_mock: bool,
    #[serde(default = "default_conversation_style")]
    pub conversation_style: String,
    #[serde(default = "default_scene_descriptions")]
    pub scene_descriptions: bool,
    #[serde(default = "default_media_frequency")]
    pub media_frequency: String,
    #[serde(default = "default_video_requires_accepted_image")]
    pub video_requires_accepted_image: bool,
    #[serde(default = "default_adapt")]
    pub adapt: bool,
    /// Default image art style. A persona style replaces this when the persona sets one.
    #[serde(default = "default_art_style")]
    pub art_style: String,
    /// Wording the app adds around image requests.
    #[serde(default)]
    pub image_prompts: crate::image_prompts::ImagePrompts,
    #[serde(default = "default_top_k")]
    pub top_k: u32,
    #[serde(default)]
    pub memory_limit_gb: u32,
    #[serde(default)]
    pub speculative_decoding: bool,
    #[serde(default)]
    pub speculative_draft_model: String,
    #[serde(default = "default_autofit_min_context")]
    pub autofit_min_context: u32,
    #[serde(default)]
    pub omlx_prompt_cache_gib: u32,
    #[serde(default = "default_guardrails")]
    pub guardrails: String,
    #[serde(default)]
    pub guardrail_memory_gb: u32,
    #[serde(default = "default_runtime_gguf")]
    pub runtime_gguf: String,
    #[serde(default = "default_runtime_mlx")]
    pub runtime_mlx: String,
    #[serde(default = "default_runtime_image")]
    pub runtime_image: String,
    #[serde(default = "default_runtime_audio")]
    pub runtime_audio: String,
    #[serde(default = "default_runtime_vision")]
    pub runtime_vision: String,
    #[serde(default = "default_chat_rail")]
    pub chat_rail: u32,
    #[serde(default = "default_chat_panel")]
    pub chat_panel: u32,
    #[serde(default = "default_profile_rail")]
    pub profile_rail: u32,
    #[serde(default = "default_profile_panel")]
    pub profile_panel: u32,
    #[serde(default = "default_model_rail")]
    pub model_rail: u32,
    #[serde(default = "default_model_panel")]
    pub model_panel: u32,
    #[serde(default = "default_settings_rail")]
    pub settings_rail: u32,
    #[serde(default = "default_settings_panel")]
    pub settings_panel: u32,
    #[serde(default = "default_search_results")]
    pub search_results: u32,
    #[serde(default = "default_help_nav")]
    pub help_nav: u32,
    #[serde(default = "default_memory_rail")]
    pub memory_rail: u32,
    #[serde(default)]
    pub conversation_model_id: String,
    #[serde(default)]
    pub assistant_model_id: String,
    #[serde(default)]
    pub conversation_setup_id: String,
    /// True once a Conversation model was picked, which completes the guided setup.
    #[serde(default)]
    pub conversation_chosen: bool,
    #[serde(default)]
    pub image_recognition_model_id: String,
    #[serde(default)]
    pub image_recognition_setup_id: String,
    #[serde(default)]
    pub image_generation_model_id: String,
    #[serde(default)]
    pub image_generation_setup_id: String,
    #[serde(default)]
    pub embedding_model_id: String,
    #[serde(default)]
    pub embedding_setup_id: String,
    #[serde(default = "default_embedding_query_prefix")]
    pub embedding_query_prefix: String,
    #[serde(default = "default_embedding_passage_prefix")]
    pub embedding_passage_prefix: String,
    #[serde(default = "default_embedding_max_length")]
    pub embedding_max_length: u32,
    #[serde(default = "default_embedding_pooling")]
    pub embedding_pooling: String,
    /// The content guard model and the values kept for running it.
    #[serde(default)]
    pub guard_model_id: String,
    #[serde(default = "default_block")]
    pub block_uncertain: bool,
    #[serde(default = "default_block")]
    pub block_minor_profiles: bool,
    #[serde(default = "default_block")]
    pub block_minor_images: bool,
    #[serde(default)]
    pub guard_temperature: f32,
    #[serde(default = "default_guard_max_tokens")]
    pub guard_max_tokens: u32,
    #[serde(default = "default_guard_context_length")]
    pub guard_context_length: u32,
    #[serde(default)]
    pub audio_model_id: String,
    /// Model types set to None, which use no model until one is chosen again.
    #[serde(default)]
    pub cleared_model_types: Vec<String>,
    #[serde(default = "default_memory_instructions")]
    pub memory_instructions: String,
    /// Master switch for web search. Off turns off every web search provider.
    #[serde(default = "default_web_search")]
    pub web_search_enabled: bool,
    #[serde(default = "default_web_search")]
    pub duckduckgo_search_enabled: bool,
    /// Off until the user turns Brave Search on, even when a key is saved.
    #[serde(default)]
    pub brave_search_enabled: bool,
    /// Brave Search subscription token. Empty means Brave Search reports that the key is missing.
    #[serde(default)]
    pub brave_api_key: String,
    /// Shows the helper persona, chat, and memory for debugging in Advanced settings.
    #[serde(default)]
    pub helper_debug: bool,
    #[serde(default = "crate::logging::enabled_by_default")]
    pub logging_enabled: bool,
    #[serde(default)]
    pub log_level: LogLevel,
    #[serde(default)]
    pub log_disable_privacy: bool,
    #[serde(default = "crate::logging::default_log_max_mib")]
    pub log_max_mib: u32,
    /// `auto` uses the OS speech service when present. `os` or `local` forces one engine.
    #[serde(default = "default_speech_engine")]
    pub speech_engine: String,
    /// Language for speech input and output. `auto` follows the app language.
    #[serde(default = "default_speech_engine")]
    pub speech_language: String,
    #[serde(default)]
    pub gpu_id: String,
    /// True once the first-launch safety notice was acknowledged.
    #[serde(default)]
    pub safety_notice_ack: bool,
    /// Thinking for one generation. Saved choices live in `model-thinking.json`.
    #[serde(skip)]
    pub thinking: crate::thinking::ThinkingChoice,
}

fn default_embedding_query_prefix() -> String {
    "query: ".into()
}
fn default_embedding_passage_prefix() -> String {
    "passage: ".into()
}
fn default_embedding_max_length() -> u32 {
    512
}
fn default_embedding_pooling() -> String {
    "mean".into()
}
fn default_block() -> bool {
    true
}

fn default_guard_max_tokens() -> u32 {
    20
}
fn default_guard_context_length() -> u32 {
    4096
}

fn default_web_search() -> bool {
    true
}

fn default_speech_engine() -> String {
    "auto".into()
}

pub fn default_memory_instructions() -> String {
    "After each reply, keep lasting facts the user stated. Use one short present-tense line for each fact.\nDo not copy the reply or an internal id. Do not store a passing action, a scene beat, or a reply-like line.\nUse the profile name and the user's name. Do not call the character by the model name.\nIf a lasting fact or the place changed, write the new fact and mark the earlier fact past.\nIf a fact already exists, update that line.\nOn cleanup, merge duplicates, keep lasting facts, keep an earlier lasting fact as past, and drop passing actions, scene beats, and repeated reply lines.".into()
}

fn previous_memory_instructions() -> [&'static str; 3] {
    [
        "After each reply, write only new facts. Use one short present-tense line for each fact.\nDo not copy the reply, the user's words, or any internal id.\nIf the place or mood changed, mark the old scene as past.\nIf a fact already exists, update that line.\nOn cleanup, merge duplicates, keep the current scene and lasting facts, and drop repeated chat lines.",
        "After each reply, write only new facts. Use one short present-tense line for each fact.\nDo not copy the reply, the user's words, or any internal id.\nUse the profile name and the user's name. Do not call the character by the model name.\nIf the place or mood changed, mark the old scene as past.\nIf a fact already exists, update that line.\nOn cleanup, merge duplicates, keep the current scene and lasting facts, and drop repeated chat lines.",
        "After each reply, keep lasting facts the user stated. Use one short present-tense line for each fact.\nDo not copy the reply or an internal id. Do not store a passing action.\nUse the profile name and the user's name. Do not call the character by the model name.\nIf a lasting fact or the place changed, write the new fact and mark the earlier fact past.\nIf a fact already exists, update that line.\nOn cleanup, merge duplicates, keep the current scene and lasting facts, keep earlier facts as past, and drop repeated reply lines.",
    ]
}

fn default_top_p() -> f32 {
    0.9
}
fn default_image_steps() -> u32 {
    4
}
fn default_image_cfg() -> f32 {
    1.0
}
fn default_image_size() -> u32 {
    512
}
fn default_image_seed() -> i64 {
    42
}
fn default_audio_voice() -> String {
    "af_heart".into()
}
fn default_audio_speed() -> f32 {
    1.0
}
fn default_theme() -> String {
    "system".into()
}
fn default_language() -> String {
    "system".into()
}
fn default_window_width() -> u32 {
    1280
}
fn default_window_height() -> u32 {
    800
}
fn default_conversation_style() -> String {
    "long".into()
}
fn default_scene_descriptions() -> bool {
    true
}
fn default_media_frequency() -> String {
    "sometimes".into()
}
fn default_video_requires_accepted_image() -> bool {
    true
}
fn default_adapt() -> bool {
    true
}
pub fn default_art_style() -> String {
    "photorealistic".into()
}
fn default_top_k() -> u32 {
    40
}
fn default_autofit_min_context() -> u32 {
    2048
}
fn default_guardrails() -> String {
    "balanced".into()
}
fn default_runtime_gguf() -> String {
    "llama.cpp".into()
}
fn default_runtime_mlx() -> String {
    "mlx".into()
}
fn default_runtime_image() -> String {
    "stable-diffusion.cpp".into()
}
fn default_runtime_audio() -> String {
    "kokoro".into()
}
fn default_runtime_vision() -> String {
    "llama.cpp".into()
}
fn default_chat_rail() -> u32 {
    280
}
fn default_chat_panel() -> u32 {
    300
}
fn default_profile_rail() -> u32 {
    280
}
fn default_profile_panel() -> u32 {
    300
}
fn default_model_rail() -> u32 {
    280
}
fn default_model_panel() -> u32 {
    300
}
fn default_settings_rail() -> u32 {
    280
}
fn default_settings_panel() -> u32 {
    320
}
fn default_search_results() -> u32 {
    420
}
fn default_help_nav() -> u32 {
    260
}
fn default_memory_rail() -> u32 {
    280
}

pub fn parse_guardrails(value: &str) -> Result<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" | "relaxed" | "balanced" | "strict" | "custom" => {
            Ok(value.trim().to_ascii_lowercase())
        }
        other => Err(Error::msg(format!("unknown guardrail mode: {other}"))),
    }
}

pub fn clamp_column(value: u32) -> u32 {
    value.clamp(180, 720)
}

/// Returns an error when the selected guardrail or memory limit refuses this model.
pub fn check_model_load(settings: &Settings, ram_bytes: u64, model_bytes: u64) -> Result<()> {
    if model_bytes == 0 {
        return Ok(());
    }
    if settings.memory_limit_gb > 0 {
        let limit = u64::from(settings.memory_limit_gb) * 1024 * 1024 * 1024;
        if model_bytes > limit {
            return Err(Error::msg(format!(
                "this model is larger than the {} GB memory limit",
                settings.memory_limit_gb
            )));
        }
    }
    let mode = parse_guardrails(&settings.guardrails)?;
    if mode == "off" || ram_bytes == 0 {
        return Ok(());
    }
    let allowed = match mode.as_str() {
        "relaxed" => ram_bytes,
        "balanced" => ram_bytes / 100 * 85,
        "strict" => ram_bytes / 100 * 70,
        "custom" => u64::from(settings.guardrail_memory_gb) * 1024 * 1024 * 1024,
        _ => ram_bytes,
    };
    if allowed > 0 && model_bytes > allowed {
        return Err(Error::msg(
            "model loading guardrails refused this model. Choose a smaller model or relax the guardrails.",
        ));
    }
    Ok(())
}

/// Persona style wins when it is set. Otherwise the app default, and photorealistic if that is empty.
pub fn resolved_art_style(persona_style: &str, app_style: &str) -> String {
    let persona = persona_style.trim();
    if !persona.is_empty() {
        return persona.to_string();
    }
    let app = app_style.trim();
    if app.is_empty() {
        default_art_style()
    } else {
        app.to_string()
    }
}

pub fn with_art_style(prompt: &str, style: &str) -> String {
    let style = style.trim();
    let prompt = prompt.trim();
    if style.is_empty() {
        return prompt.to_string();
    }
    let marker = format!("Art style: {style}");
    if prompt
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case(&marker))
    {
        prompt.to_string()
    } else if prompt.is_empty() {
        marker
    } else {
        format!("{marker}\n{prompt}")
    }
}

pub fn adaptive_limits(ram_bytes: u64, model_bytes: u64) -> (u32, u32) {
    let gb = ram_bytes / (1024 * 1024 * 1024);
    let mut context = if gb >= 64 {
        16384
    } else if gb >= 32 {
        8192
    } else if gb >= 16 {
        4096
    } else {
        2048
    };
    if model_bytes > 0 && ram_bytes > 0 && model_bytes.saturating_mul(2) > ram_bytes {
        context = context.min(2048);
    }
    let max_tokens = if context >= 8192 { 512 } else { 256 };
    (max_tokens, context)
}

/// The previous setup recommendation for Qwen4, which saved 40 percent of its context limit.
pub const LEGACY_OVERSIZED_CONTEXT: u32 = 419_430;

pub fn apply_runtime_defaults(settings: &Settings, ram_bytes: u64, model_bytes: u64) -> Settings {
    let (_, context) = adaptive_limits(ram_bytes, model_bytes);
    apply_context_defaults(settings, context, None)
}

/// Fills automatic reply and context lengths, and keeps the context within the model's limit.
pub fn apply_context_defaults(settings: &Settings, context: u32, limit: Option<u32>) -> Settings {
    let mut next = settings.clone();
    let tokens = if context >= 8192 { 512 } else { 256 };
    if next.max_tokens == 0 || (next.adapt && next.max_tokens == 64) {
        next.max_tokens = tokens;
    }
    if next.context_length == 0
        || next.context_length == LEGACY_OVERSIZED_CONTEXT
        || (next.adapt && next.context_length == 2048)
    {
        next.context_length = context;
    }
    if next.adapt && next.autofit_min_context > 0 {
        next.context_length = next.context_length.max(next.autofit_min_context);
    }
    if let Some(limit) = limit {
        next.context_length = next.context_length.min(limit.max(1));
    }
    next
}

pub fn os_prefers_dark() -> bool {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .is_some_and(|text| text.trim().eq_ignore_ascii_case("dark"))
    }
    #[cfg(windows)]
    {
        windows_apps_use_light_theme().is_some_and(|light| !light)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        false
    }
}

/// The operating system's interface language. The desktop's own setting wins
/// over environment variables.
pub fn os_language() -> String {
    #[cfg(windows)]
    let desktop = windows_ui_language();
    #[cfg(target_os = "macos")]
    let desktop = {
        static LOCALE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        LOCALE.get_or_init(macos_preferred_language).clone()
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let desktop = None;
    pick_os_language(desktop, |name| std::env::var(name).ok())
}

fn pick_os_language(desktop: Option<String>, var: impl Fn(&str) -> Option<String>) -> String {
    desktop
        .filter(|value| names_language(value))
        .or_else(|| {
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(var)
                .find(|value| names_language(value))
        })
        .unwrap_or_else(|| Locale::default().id().into())
}

/// Whether a locale value names a language, leaving out `C` and `POSIX`.
fn names_language(value: &str) -> bool {
    let tag = value.trim().split(['.', '@']).next().unwrap_or_default();
    !tag.is_empty() && !tag.eq_ignore_ascii_case("C") && !tag.eq_ignore_ascii_case("POSIX")
}

/// Asks CoreFoundation from this process, so a language chosen for this app
/// in System Settings wins over the system-wide list.
#[cfg(target_os = "macos")]
fn macos_preferred_language() -> Option<String> {
    use std::ffi::{c_char, c_void, CStr};

    type Ref = *const c_void;
    const UTF8: u32 = 0x0800_0100;
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFLocaleCopyPreferredLanguages() -> Ref;
        fn CFArrayGetCount(array: Ref) -> isize;
        fn CFArrayGetValueAtIndex(array: Ref, index: isize) -> Ref;
        fn CFStringGetCString(text: Ref, buffer: *mut c_char, size: isize, encoding: u32) -> u8;
        fn CFRelease(value: Ref);
    }

    // SAFETY: the copied array is released once, and only a string it holds is read before that.
    unsafe {
        let languages = CFLocaleCopyPreferredLanguages();
        if languages.is_null() {
            return None;
        }
        let mut buffer = [0 as c_char; 128];
        let read = CFArrayGetCount(languages) > 0
            && CFStringGetCString(
                CFArrayGetValueAtIndex(languages, 0),
                buffer.as_mut_ptr(),
                128,
                UTF8,
            ) != 0;
        CFRelease(languages);
        read.then(|| {
            CStr::from_ptr(buffer.as_ptr())
                .to_string_lossy()
                .into_owned()
        })
    }
}

/// The language used for speech input and output.
pub fn speech_language(settings: &Settings) -> &'static str {
    match settings.speech_language.as_str() {
        "pt-BR" => "pt-BR",
        "en-US" => "en-US",
        _ => resolve_language(&settings.language, &os_language()),
    }
}

#[cfg(windows)]
fn windows_ui_language() -> Option<String> {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut buffer = [0u16; 85];
    let written = unsafe {
        LCIDToLocaleName(
            u32::from(GetUserDefaultUILanguage()),
            buffer.as_mut_ptr(),
            buffer.len() as i32,
            0,
        )
    };
    if written <= 1 {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer[..(written as usize - 1)]))
}

#[cfg(windows)]
fn windows_apps_use_light_theme() -> Option<bool> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let value: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
    let mut data: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    if status == ERROR_SUCCESS {
        Some(data != 0)
    } else {
        None
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            device: DeviceChoice::Auto,
            temperature: 0.7,
            top_p: default_top_p(),
            max_tokens: 64,
            context_length: 2048,
            image_steps: default_image_steps(),
            image_cfg: default_image_cfg(),
            image_width: default_image_size(),
            image_height: default_image_size(),
            image_seed: default_image_seed(),
            audio_voice: default_audio_voice(),
            audio_speed: default_audio_speed(),
            theme: default_theme(),
            language: default_language(),
            last_chat_id: None,
            window_width: default_window_width(),
            window_height: default_window_height(),
            window_x: None,
            window_y: None,
            window_maximized: false,
            window_state: None,
            disclaimer_ack: false,
            use_mock: false,
            conversation_style: default_conversation_style(),
            scene_descriptions: default_scene_descriptions(),
            media_frequency: default_media_frequency(),
            video_requires_accepted_image: default_video_requires_accepted_image(),
            adapt: default_adapt(),
            art_style: default_art_style(),
            image_prompts: crate::image_prompts::ImagePrompts::default(),
            top_k: default_top_k(),
            memory_limit_gb: 0,
            speculative_decoding: false,
            speculative_draft_model: String::new(),
            autofit_min_context: default_autofit_min_context(),
            omlx_prompt_cache_gib: 0,
            guardrails: default_guardrails(),
            guardrail_memory_gb: 0,
            runtime_gguf: default_runtime_gguf(),
            runtime_mlx: default_runtime_mlx(),
            runtime_image: default_runtime_image(),
            runtime_audio: default_runtime_audio(),
            runtime_vision: default_runtime_vision(),
            chat_rail: default_chat_rail(),
            chat_panel: default_chat_panel(),
            profile_rail: default_profile_rail(),
            profile_panel: default_profile_panel(),
            model_rail: default_model_rail(),
            model_panel: default_model_panel(),
            settings_rail: default_settings_rail(),
            settings_panel: default_settings_panel(),
            search_results: default_search_results(),
            help_nav: default_help_nav(),
            memory_rail: default_memory_rail(),
            conversation_model_id: String::new(),
            assistant_model_id: String::new(),
            conversation_setup_id: String::new(),
            conversation_chosen: false,
            image_recognition_model_id: String::new(),
            image_recognition_setup_id: String::new(),
            image_generation_model_id: String::new(),
            image_generation_setup_id: String::new(),
            embedding_model_id: String::new(),
            embedding_setup_id: String::new(),
            embedding_query_prefix: default_embedding_query_prefix(),
            embedding_passage_prefix: default_embedding_passage_prefix(),
            embedding_max_length: default_embedding_max_length(),
            embedding_pooling: default_embedding_pooling(),
            guard_model_id: String::new(),
            block_uncertain: default_block(),
            block_minor_profiles: default_block(),
            block_minor_images: default_block(),
            guard_temperature: 0.0,
            guard_max_tokens: default_guard_max_tokens(),
            guard_context_length: default_guard_context_length(),
            audio_model_id: String::new(),
            cleared_model_types: Vec::new(),
            memory_instructions: default_memory_instructions(),
            web_search_enabled: default_web_search(),
            duckduckgo_search_enabled: default_web_search(),
            brave_search_enabled: false,
            brave_api_key: String::new(),
            helper_debug: false,
            logging_enabled: crate::logging::enabled_by_default(),
            log_level: LogLevel::default(),
            log_disable_privacy: false,
            log_max_mib: crate::logging::default_log_max_mib(),
            speech_engine: default_speech_engine(),
            speech_language: default_speech_engine(),
            gpu_id: String::new(),
            safety_notice_ack: false,
            thinking: crate::thinking::ThinkingChoice::Saved,
        }
    }
}

impl Settings {
    pub fn load(paths: &AppPaths) -> Result<Self> {
        let path = paths.settings_path();
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        let mut settings: Self = serde_json::from_str(&text)?;
        if settings.memory_instructions.trim().is_empty()
            || previous_memory_instructions()
                .iter()
                .any(|previous| settings.memory_instructions.trim() == *previous)
        {
            settings.memory_instructions = default_memory_instructions();
        }
        settings.validate()?;
        settings.language = parse_language(&settings.language)?;
        settings.settle_cleared();
        Ok(settings)
    }

    fn chosen_for(&self, kind: &str) -> &str {
        match kind {
            "conversation" => &self.conversation_model_id,
            "image_recognition" => &self.image_recognition_model_id,
            "image_generation" => &self.image_generation_model_id,
            "audio" => &self.audio_model_id,
            "embedding" => &self.embedding_model_id,
            _ => &self.guard_model_id,
        }
    }

    /// Whether a model type was set to None.
    pub fn cleared(&self, kind: &str) -> bool {
        self.cleared_model_types.iter().any(|item| item == kind)
            && self.chosen_for(kind).trim().is_empty()
    }

    /// Sets a model type to None.
    pub fn clear_model(&mut self, kind: &str) -> Result<()> {
        let (model, setup) = match kind {
            "conversation" => {
                self.conversation_chosen = false;
                (
                    &mut self.conversation_model_id,
                    Some(&mut self.conversation_setup_id),
                )
            }
            "image_recognition" => (
                &mut self.image_recognition_model_id,
                Some(&mut self.image_recognition_setup_id),
            ),
            "image_generation" => (
                &mut self.image_generation_model_id,
                Some(&mut self.image_generation_setup_id),
            ),
            "embedding" => (
                &mut self.embedding_model_id,
                Some(&mut self.embedding_setup_id),
            ),
            "audio" => (&mut self.audio_model_id, None),
            "guard" => (&mut self.guard_model_id, None),
            other => return Err(Error::msg(format!("unknown model type: {other}"))),
        };
        model.clear();
        if let Some(setup) = setup {
            setup.clear();
        }
        self.cleared_model_types.push(kind.to_string());
        self.settle_cleared();
        Ok(())
    }

    /// Forgets None for every type that has a model again.
    pub fn settle_cleared(&mut self) {
        let kept = crate::model_options::TYPES
            .iter()
            .filter(|kind| self.cleared(kind))
            .map(|kind| kind.to_string())
            .collect();
        self.cleared_model_types = kept;
    }

    pub fn save(&self, paths: &AppPaths) -> Result<()> {
        self.validate()?;
        paths.ensure_layout()?;
        let text = if self.cleared_model_types.is_empty() {
            serde_json::to_string_pretty(self)?
        } else {
            let mut settled = self.clone();
            settled.settle_cleared();
            serde_json::to_string_pretty(&settled)?
        };
        crate::paths::write_replacing(&paths.settings_path(), text)?;
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        if !(crate::logging::MIN_LOG_MIB..=crate::logging::MAX_LOG_MIB).contains(&self.log_max_mib)
        {
            return Err(Error::msg(format!(
                "log_max_mib must be between {} and {}",
                crate::logging::MIN_LOG_MIB,
                crate::logging::MAX_LOG_MIB,
            )));
        }
        if let Some(kind) = self
            .cleared_model_types
            .iter()
            .find(|kind| !crate::model_options::TYPES.contains(&kind.as_str()))
        {
            return Err(Error::msg(format!("unknown model type: {kind}")));
        }
        parse_theme(&self.theme)?;
        parse_language(&self.language)?;
        crate::conversation::parse_style(&self.conversation_style)?;
        crate::conversation::parse_media_frequency(&self.media_frequency)?;
        if self.art_style.trim().is_empty() {
            return Err(Error::msg("art style is empty"));
        }
        self.image_prompts.validate()?;
        if self.memory_instructions.trim().is_empty() {
            return Err(Error::msg("memory instructions cannot be blank"));
        }
        if self.window_width < 640 || self.window_height < 480 {
            return Err(Error::msg("window size is too small"));
        }
        parse_guardrails(&self.guardrails)?;
        crate::recommended::validate(self)?;
        if !matches!(self.speech_engine.as_str(), "auto" | "os" | "local") {
            return Err(Error::msg(format!(
                "unknown speech engine: {}",
                self.speech_engine
            )));
        }
        if !matches!(self.speech_language.as_str(), "auto" | "en-US" | "pt-BR") {
            return Err(Error::msg(format!(
                "unknown speech language: {}",
                self.speech_language
            )));
        }
        for runtime in [
            &self.runtime_gguf,
            &self.runtime_mlx,
            &self.runtime_image,
            &self.runtime_audio,
            &self.runtime_vision,
        ] {
            if runtime.trim().is_empty() {
                return Err(Error::msg("runtime selection is empty"));
            }
        }
        Ok(())
    }
}

pub fn runtime_for_format(settings: &Settings, format: crate::catalog::ModelFormat) -> &str {
    match format {
        crate::catalog::ModelFormat::Gguf => settings.runtime_gguf.as_str(),
        crate::catalog::ModelFormat::Mlx => settings.runtime_mlx.as_str(),
        crate::catalog::ModelFormat::Image => settings.runtime_image.as_str(),
        crate::catalog::ModelFormat::Audio => settings.runtime_audio.as_str(),
        crate::catalog::ModelFormat::Vision => settings.runtime_vision.as_str(),
        crate::catalog::ModelFormat::Embedding => settings.runtime_gguf.as_str(),
    }
}

pub fn parse_theme(value: &str) -> Result<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "system" | "ocean" | "porcelain" => Ok(value.trim().to_ascii_lowercase()),
        other => Err(Error::msg(format!("unknown theme: {other}"))),
    }
}

pub fn parse_appearance(value: &str) -> Result<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "auto" | "system" => Ok("system".into()),
        "light" | "porcelain" => Ok("porcelain".into()),
        "dark" | "ocean" => Ok("ocean".into()),
        other => Err(Error::msg(format!("unknown appearance: {other}"))),
    }
}

pub fn parse_language(value: &str) -> Result<String> {
    match value.trim() {
        "system" | "auto" => Ok("system".into()),
        other => i18n::parse(other)
            .map(|locale| locale.id().to_string())
            .ok_or_else(|| Error::msg(format!("unknown language: {other}"))),
    }
}

pub fn resolve_theme(theme: &str, os_dark: bool) -> &'static str {
    match theme {
        "ocean" => "ocean",
        "porcelain" => "porcelain",
        _ if os_dark => "ocean",
        _ => "porcelain",
    }
}

pub fn resolve_language(language: &str, os_language: &str) -> &'static str {
    i18n::resolve(language, os_language).id()
}

/// The app language chosen in settings, or the OS language.
pub fn app_locale(paths: &AppPaths) -> Locale {
    let stored = Settings::load(paths)
        .map(|settings| settings.language)
        .unwrap_or_default();
    i18n::resolve(&stored, &os_language())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn os_language_prefers_the_desktop_and_skips_neutral_locales() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.to_string())
            }
        };
        let all = env(&[
            ("LANG", "en_US.UTF-8"),
            ("LC_MESSAGES", "pt_BR.UTF-8"),
            ("LC_ALL", "fr_FR.UTF-8"),
        ]);
        assert_eq!(pick_os_language(Some("pt-PT".into()), all), "pt-PT");
        assert_eq!(pick_os_language(None, all), "fr_FR.UTF-8");
        assert_eq!(pick_os_language(Some(" ".into()), all), "fr_FR.UTF-8");
        assert_eq!(
            pick_os_language(
                None,
                env(&[("LC_ALL", "C.UTF-8"), ("LC_MESSAGES", "pt_BR")])
            ),
            "pt_BR"
        );
        assert_eq!(
            pick_os_language(
                None,
                env(&[("LC_ALL", "POSIX"), ("LC_MESSAGES", ""), ("LANG", "pt_PT")])
            ),
            "pt_PT"
        );
        assert_eq!(pick_os_language(None, env(&[("LANG", "C")])), "en-US");
        assert_eq!(pick_os_language(None, env(&[])), "en-US");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_language_comes_from_the_app_preferences() {
        const PROBE: &str = "STORYLOOM_LANGUAGE_PROBE";
        if std::env::var_os(PROBE).is_some() {
            assert_eq!(os_language(), "pt-BR");
            return;
        }
        let output = std::process::Command::new("/usr/bin/defaults")
            .args(["read", "-g", "AppleLanguages"])
            .output()
            .unwrap();
        let listing = String::from_utf8_lossy(&output.stdout);
        if let Some(system) = listing
            .split(|ch: char| ch.is_whitespace() || "(),\"".contains(ch))
            .find(|tag| !tag.is_empty())
        {
            assert_eq!(os_language(), system);
        }
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "settings::tests::macos_language_comes_from_the_app_preferences",
                "--",
                "-AppleLanguages",
                "(pt-BR)",
            ])
            .env(PROBE, "1")
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        let report = String::from_utf8_lossy(&child.stdout);
        assert!(
            child.status.success() && report.contains("1 passed"),
            "{report}"
        );
    }

    #[test]
    fn language_choices_follow_the_manifest() {
        for locale in Locale::all() {
            for name in std::iter::once(&locale.id()).chain(locale.aliases()) {
                assert_eq!(parse_language(name).unwrap(), locale.id());
                assert_eq!(resolve_language(name, "xx"), locale.id());
            }
        }
        assert_eq!(parse_language(" PT_br ").unwrap(), "pt-BR");
        assert_eq!(resolve_language("pt", "en-US"), "pt-BR");
        assert_eq!(resolve_language("system", "de_DE.UTF-8"), "en-US");

        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        Settings {
            language: "pt".into(),
            ..Settings::default()
        }
        .save(&paths)
        .unwrap();
        assert_eq!(Settings::load(&paths).unwrap().language, "pt-BR");
    }

    #[test]
    fn default_settings_round_trip() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let loaded = Settings::load(&paths).unwrap();
        assert_eq!(loaded.device, DeviceChoice::Auto);
        assert_eq!(loaded.theme, "system");
        assert_eq!(loaded.language, "system");
        let mut settings = loaded;
        settings.device = DeviceChoice::Cpu;
        settings.temperature = 0.2;
        settings.theme = "ocean".into();
        settings.language = "pt-BR".into();
        settings.last_chat_id = Some("chat-1".into());
        settings.window_width = 1400;
        settings.disclaimer_ack = true;
        settings.save(&paths).unwrap();
        let again = Settings::load(&paths).unwrap();
        assert_eq!(again.device, DeviceChoice::Cpu);
        assert_eq!(again.temperature, 0.2);
        assert_eq!(again.max_tokens, 64);
        assert_eq!(again.image_steps, 4);
        assert_eq!(again.audio_voice, "af_heart");
        assert_eq!(again.theme, "ocean");
        assert_eq!(again.language, "pt-BR");
        assert_eq!(again.last_chat_id.as_deref(), Some("chat-1"));
        assert_eq!(again.window_width, 1400);
        assert!(again.disclaimer_ack);
        std::fs::write(
            paths.settings_path(),
            r#"{"device":"auto","temperature":0.7,"max_tokens":64,"context_length":2048}"#,
        )
        .unwrap();
        let legacy = Settings::load(&paths).unwrap();
        assert_eq!(legacy.image_width, 512);
        assert_eq!(legacy.image_cfg, 1.0);
        assert_eq!(legacy.top_p, 0.9);
        assert_eq!(legacy.theme, "system");
        assert_eq!(legacy.language, "system");
        assert_eq!(legacy.window_height, 800);
        assert_eq!(legacy.window_x, None);
        assert_eq!(legacy.window_y, None);
        assert!(!legacy.window_maximized);
        assert_eq!(legacy.help_nav, 260);
        assert_eq!(legacy.model_panel, 300);
        assert_eq!(legacy.memory_rail, 280);
        assert_eq!(legacy.settings_panel, 320);
        assert!(legacy.conversation_model_id.is_empty());
        assert!(!legacy.conversation_chosen);
        assert!(legacy.embedding_setup_id.is_empty());
        assert_eq!(legacy.memory_instructions, default_memory_instructions());
        let mut blank = Settings::default();
        blank.memory_instructions = "   ".into();
        assert!(blank.validate().is_err());
        blank.memory_instructions = default_memory_instructions();
        assert!(blank.validate().is_ok());
        assert!(!legacy.disclaimer_ack);
        assert!(!legacy.safety_notice_ack);
        assert!(legacy.block_uncertain && legacy.block_minor_profiles && legacy.block_minor_images);
        let mut old = serde_json::to_value(&legacy).unwrap();
        for key in [
            "image_safety_enabled",
            "image_safety_rules",
            "reference_photo_rule",
        ] {
            assert!(old.get(key).is_none(), "{key}");
            old[key] = false.into();
        }
        assert_eq!(serde_json::from_value::<Settings>(old).unwrap(), legacy);
        assert!(!legacy.use_mock);
        assert_eq!(legacy.conversation_style, "long");
        assert!(legacy.scene_descriptions);
        assert_eq!(legacy.media_frequency, "sometimes");
        assert!(legacy.video_requires_accepted_image);
        assert!(legacy.adapt);
        assert_eq!(legacy.art_style, "photorealistic");
        assert_eq!(resolved_art_style("", "photorealistic"), "photorealistic");
        assert_eq!(
            resolved_art_style(" ink drawing ", "photorealistic"),
            "ink drawing"
        );
        assert_eq!(resolved_art_style("", "  "), "photorealistic");
        assert_eq!(
            with_art_style("harbor", "photorealistic"),
            "Art style: photorealistic\nharbor"
        );
        assert_eq!(
            with_art_style("Art style: photorealistic\nharbor", "photorealistic"),
            "Art style: photorealistic\nharbor"
        );
    }

    #[test]
    fn web_search_defaults_to_duckduckgo_and_leaves_brave_off() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let fresh = Settings::load(&paths).unwrap();
        assert!(fresh.web_search_enabled && fresh.duckduckgo_search_enabled);
        assert!(!fresh.brave_search_enabled);
        let mut old = serde_json::to_value(&fresh).unwrap();
        for key in [
            "web_search_enabled",
            "duckduckgo_search_enabled",
            "brave_search_enabled",
        ] {
            old.as_object_mut().unwrap().remove(key);
        }
        old["brave_api_key"] = "saved".into();
        paths.ensure_layout().unwrap();
        std::fs::write(paths.settings_path(), old.to_string()).unwrap();
        let mut migrated = Settings::load(&paths).unwrap();
        assert!(migrated.web_search_enabled && migrated.duckduckgo_search_enabled);
        assert!(!migrated.brave_search_enabled);
        assert_eq!(migrated.brave_api_key, "saved");
        migrated.brave_search_enabled = true;
        migrated.save(&paths).unwrap();
        assert!(Settings::load(&paths).unwrap().brave_search_enabled);
    }

    #[test]
    fn theme_language_and_window_are_validated() {
        assert_eq!(parse_theme("Ocean").unwrap(), "ocean");
        assert_eq!(parse_theme("porcelain").unwrap(), "porcelain");
        assert!(parse_theme("neon").is_err());
        assert_eq!(parse_language("en").unwrap(), "en-US");
        assert_eq!(parse_language("pt-br").unwrap(), "pt-BR");
        assert!(parse_language("fr").is_err());
        assert_eq!(resolve_theme("system", true), "ocean");
        assert_eq!(resolve_theme("system", false), "porcelain");
        assert_eq!(resolve_theme("ocean", false), "ocean");
        assert_eq!(resolve_theme("porcelain", true), "porcelain");
        assert_eq!(resolve_language("system", "pt-PT"), "pt-BR");
        assert_eq!(resolve_language("system", "en-GB"), "en-US");
        assert_eq!(resolve_language("pt-BR", "en-US"), "pt-BR");
        let mut settings = Settings::default();
        settings.theme = "neon".into();
        assert!(settings.validate().is_err());
        settings.theme = "system".into();
        settings.language = "de".into();
        assert!(settings.validate().is_err());
        settings.language = "system".into();
        settings.window_width = 100;
        assert!(settings.validate().is_err());
        settings.window_width = 1280;
        settings.max_tokens = 0;
        settings.context_length = 0;
        assert!(settings.validate().is_ok());
        settings.max_tokens = 64;
        settings.context_length = 2048;
        settings.conversation_style = "novel".into();
        assert!(settings.validate().is_err());
        settings.conversation_style = "short".into();
        settings.media_frequency = "often".into();
        assert!(settings.validate().is_err());
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        std::fs::create_dir_all(&paths.home).unwrap();
        std::fs::write(paths.settings_path(), r#"{"device":"auto","temperature":0.7,"max_tokens":64,"context_length":2048,"theme":"neon"}"#).unwrap();
        assert!(Settings::load(&paths).is_err());
    }

    #[test]
    fn runtime_defaults_follow_memory_and_model_size() {
        assert_eq!(adaptive_limits(4 * 1024 * 1024 * 1024, 100), (256, 2048));
        assert_eq!(adaptive_limits(16 * 1024 * 1024 * 1024, 100), (256, 4096));
        assert_eq!(adaptive_limits(32 * 1024 * 1024 * 1024, 100), (512, 8192));
        assert_eq!(adaptive_limits(128 * 1024 * 1024 * 1024, 100), (512, 16384));
        assert_eq!(
            adaptive_limits(128 * 1024 * 1024 * 1024, 80 * 1024 * 1024 * 1024),
            (256, 2048)
        );
        let adapted = apply_runtime_defaults(&Settings::default(), 128 * 1024 * 1024 * 1024, 100);
        assert_eq!(adapted.max_tokens, 512);
        assert_eq!(adapted.context_length, 16384);
        let mut locked = Settings::default();
        locked.adapt = false;
        locked.max_tokens = 64;
        locked.context_length = 2048;
        let kept = apply_runtime_defaults(&locked, 128 * 1024 * 1024 * 1024, 100);
        assert_eq!(kept.max_tokens, 64);
        assert_eq!(kept.context_length, 2048);
        let mut custom = Settings::default();
        custom.max_tokens = 128;
        custom.context_length = 4096;
        let custom = apply_runtime_defaults(&custom, 128 * 1024 * 1024 * 1024, 100);
        assert_eq!(custom.max_tokens, 128);
        assert_eq!(custom.context_length, 4096);
        for adapt in [true, false] {
            let mut legacy = Settings::default();
            legacy.adapt = adapt;
            legacy.context_length = LEGACY_OVERSIZED_CONTEXT;
            let ram = 128 * 1024 * 1024 * 1024;
            assert_eq!(
                apply_runtime_defaults(&legacy, ram, 100).context_length,
                16384
            );
            legacy.context_length = 32768;
            assert_eq!(
                apply_runtime_defaults(&legacy, ram, 100).context_length,
                32768
            );
        }
        let mut auto = Settings::default();
        auto.max_tokens = 0;
        auto.context_length = 0;
        let auto = apply_runtime_defaults(&auto, 8 * 1024 * 1024 * 1024, 100);
        assert_eq!(auto.max_tokens, 256);
        assert_eq!(auto.context_length, 2048);
        let mut raised = Settings::default();
        raised.autofit_min_context = 8192;
        let raised = apply_runtime_defaults(&raised, 8 * 1024 * 1024 * 1024, 100);
        assert_eq!(raised.context_length, 8192);
        let mut off = Settings::default();
        off.guardrails = "off".into();
        assert!(check_model_load(&off, 8_000_000_000, 7_000_000_000).is_ok());
        let mut strict = Settings::default();
        strict.guardrails = "strict".into();
        assert!(check_model_load(&strict, 8_000_000_000, 7_000_000_000).is_err());
        let mut custom = Settings::default();
        custom.guardrails = "custom".into();
        custom.guardrail_memory_gb = 4;
        assert!(check_model_load(&custom, 16_000_000_000, 5 * 1024 * 1024 * 1024).is_err());
        let mut limited = Settings::default();
        limited.memory_limit_gb = 2;
        assert!(check_model_load(&limited, 16_000_000_000, 3 * 1024 * 1024 * 1024).is_err());
        assert!(check_model_load(&Settings::default(), 8_000_000_000, 0).is_ok());
        assert_eq!(parse_guardrails("Relaxed").unwrap(), "relaxed");
        assert!(parse_guardrails("wild").is_err());
        assert_eq!(clamp_column(10), 180);
        assert_eq!(clamp_column(900), 720);
        assert_eq!(
            runtime_for_format(&Settings::default(), crate::catalog::ModelFormat::Mlx),
            "mlx"
        );
        let mut bad = Settings::default();
        bad.guardrails = "wild".into();
        assert!(bad.validate().is_err());
        bad.guardrails = "balanced".into();
        bad.runtime_mlx = " ".into();
        assert!(bad.validate().is_err());
        assert_eq!(parse_appearance("dark").unwrap(), "ocean");
        assert_eq!(parse_appearance("LIGHT").unwrap(), "porcelain");
        assert_eq!(parse_appearance("auto").unwrap(), "system");
        assert!(parse_appearance("forest").is_err());
        assert_eq!(parse_language("auto").unwrap(), "system");
        let _ = os_prefers_dark();
        let _ = os_language();
        let mut speech = Settings::default();
        speech.language = "en-US".into();
        assert_eq!(speech_language(&speech), "en-US");
        speech.speech_language = "pt-BR".into();
        assert_eq!(speech_language(&speech), "pt-BR");
        speech.speech_language = "en-US".into();
        assert_eq!(speech_language(&speech), "en-US");
        speech.speech_language = "fr".into();
        assert!(speech.validate().is_err());
    }
}
