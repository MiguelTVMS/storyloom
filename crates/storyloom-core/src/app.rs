use serde::{Deserialize, Serialize};

use crate::catalog::{
    ensure_format_supported, ensure_model_supported, model_supported, recommend, ModelFormat,
    Recommendation, AUDIO_MODEL_ID, IMAGE_MODEL_ID, MOCK_AUDIO_MODEL_ID, MOCK_CHAT_MODEL_ID,
    MOCK_IMAGE_MODEL_ID, SMOKE_MODEL_ID,
};
use crate::chats::{
    accept_chat_image, append_message, append_rich_message, branch_chat, build_prompt_for,
    chat_by_id, edit_message, list_chats, prepare_regenerate, rename_chat, roleplay_messages,
    rollback_chat, save_chat_conversation, trim_reply, Chat, ChatMessage, ReplyStream,
};
use crate::context::{
    self, assemble_prompt, fold_history, is_small_model, parse_tool_call, recover_history_detail,
    run_history_tool, with_history_stretch,
};
use crate::conversation::{
    conversation_instructions, model_media_allowed, recent_model_media, resolve_conversation,
    split_short_replies, take_image_request, user_asked_for_image, ConversationLayer,
    ResolvedConversation, IMAGE_BUTTON_INSTRUCTION, SCENE_IMAGE_PROMPT,
};
use crate::embed::{self, recommend_embedding_models, EmbeddingRecommendation};
use crate::error::Result;
use crate::fetch::{Downloader, HttpDownloader};
use crate::gallery::{self, GalleryRecord};
use crate::generate::{generate_stream, GenerateRequest, GenerateResult};
use crate::hardware::{detect, DeviceChoice, DeviceKind, HardwareInfo, HardwareProbe, SystemProbe};
use crate::hub::{hub_model_for, search_models_cached, ModelDetail, SearchHit, SearchRequest};
use crate::image_prompts::{fill, pieces, ImagePrompts, Piece};
use crate::media::{
    attach_bytes, attach_file, generate_audio, generate_image_checked, AttachedFile, MediaRequest,
    MediaResult,
};
use crate::memory::{
    self, apply_memory_update, consolidate_memories, memories_in_play, memory_update_prompt,
    similar_memories, turn_blob, Memory, MemoryDraft,
};
use crate::mock::{self, is_mock_model, mock_requested};
use crate::models::{
    delete_installed_model, download_model, list_installed_models, list_models, model_file,
    model_present, InstalledModel, ModelStatus,
};
use crate::paths::AppPaths;
use crate::profiles::{profile_by_id, Profile, ProfileDraft};
use crate::response::{self, ResponseSettings};
use crate::runners::{
    clear_stop, install_runner, installed_runner, list_runners, load_installed, request_stop,
    InstalledRunner, ProcessRunner, RunnerStatus, StdProcessRunner,
};
use crate::safety::layout::STYLE_PREFIX;
use crate::safety::{
    PromptLayout, PromptPart, SafetyCheckers, SafetyDepth, SafetyMedia, SafetyRequest,
};
use crate::search;
use crate::settings::{
    apply_runtime_defaults, check_model_load, clamp_column, parse_appearance, parse_language,
    resolved_art_style, with_art_style, Settings,
};
use crate::setups::{
    copy_setup, delete_setup, list_setups, save_setup, settings_for_setup, setup_by_id, ModelSetup,
    ModelSetupDraft,
};
use crate::speech::SpeechResult;

mod external;
mod guard;
mod remote;
mod runtimes;
use guard::Subject;
pub(crate) use remote::{
    preferred_models, speech_ready, RemoteEmbedder, RoutedEmbedder, SPEECH_JOB,
};
pub(crate) use runtimes::{local_runners_state, require_local};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnSizes {
    pub chat_rail: u32,
    pub chat_panel: u32,
    pub profile_rail: u32,
    pub profile_panel: u32,
    pub model_rail: u32,
    pub model_panel: u32,
    pub settings_rail: u32,
    pub settings_panel: u32,
    pub search_results: u32,
    pub help_nav: u32,
    pub memory_rail: u32,
}

pub struct Runtime {
    pub paths: AppPaths,
    probe: Box<dyn HardwareProbe>,
    downloader: Box<dyn Downloader>,
    processes: Box<dyn ProcessRunner>,
    safety: SafetyCheckers,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusReport {
    #[serde(default)]
    pub desktop_reserve_bytes: u64,
    #[serde(default)]
    pub model_budget_bytes: u64,
    #[serde(default)]
    pub local_runner_limit: usize,
    pub hardware: HardwareInfo,
    pub device: DeviceKind,
    pub recommendation: Recommendation,
    pub settings: Settings,
    pub runners: Vec<RunnerStatus>,
    pub models: Vec<ModelStatus>,
    pub data_dir: String,
    pub mock: bool,
    pub os_dark: bool,
    /// The operating system's interface language, shared with the UI.
    pub os_language: String,
    /// The conversation models that fit this computer.
    #[serde(default)]
    pub conversation_picks: Option<crate::conversation_picks::ConversationPicks>,
}

fn messages_in_summary_body(active: &[crate::store::StoredMessage], body: &str) -> Vec<String> {
    for start in 0..active.len() {
        let mut collected = String::new();
        let mut ids = Vec::new();
        for message in active.iter().skip(start).take(4) {
            collected.push_str(&format!("{}: {}\n", message.role, message.text));
            ids.push(message.id.clone());
            if collected == body {
                return ids;
            }
            if collected.len() >= body.len() {
                break;
            }
        }
    }
    Vec::new()
}

fn stopped_generation(runner_id: &str, model_id: &str, device: DeviceKind) -> GenerateResult {
    GenerateResult {
        text: String::new(),
        device,
        runner_id: runner_id.to_string(),
        model_id: model_id.to_string(),
        offline: true,
        stopped: true,
    }
}

impl Runtime {
    pub fn open() -> Result<Self> {
        let runtime = Self {
            paths: AppPaths::resolve()?,
            probe: Box::new(SystemProbe),
            downloader: Box::new(HttpDownloader),
            processes: Box::new(StdProcessRunner),
            safety: SafetyCheckers::builtin(),
        };
        if mock_requested() {
            let ready = runtime.settings()?.use_mock
                && [MOCK_CHAT_MODEL_ID, MOCK_IMAGE_MODEL_ID, MOCK_AUDIO_MODEL_ID]
                    .iter()
                    .all(|id| {
                        model_file(&runtime.paths, id).is_ok_and(|model| model_present(&model))
                    });
            if !ready {
                runtime.enable_mocks()?;
            }
        }
        crate::helper::ensure(&runtime.paths)?;
        Ok(runtime)
    }

    pub fn with_parts(
        paths: AppPaths,
        probe: Box<dyn HardwareProbe>,
        downloader: Box<dyn Downloader>,
        processes: Box<dyn ProcessRunner>,
    ) -> Self {
        Self {
            paths,
            probe,
            downloader,
            processes,
            safety: SafetyCheckers::builtin(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_safety_checkers(mut self, safety: SafetyCheckers) -> Self {
        self.safety = safety;
        self
    }

    pub fn hardware(&self) -> HardwareInfo {
        detect(self.probe.as_ref())
    }

    fn schedule_model(
        &self,
        model: &InstalledModel,
        bytes: u64,
        kind: crate::scheduler::Kind,
        settings: &Settings,
        cancel: &dyn Fn() -> bool,
        waiting: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<crate::scheduler::Permit> {
        let bytes = if is_mock_model(&model.id) { 0 } else { bytes };
        let job = crate::scheduler::Job::new(&model.id, bytes, kind);
        self.schedule_job(job, settings, cancel, waiting)
    }

    fn schedule_job(
        &self,
        job: crate::scheduler::Job,
        settings: &Settings,
        cancel: &dyn Fn() -> bool,
        waiting: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<crate::scheduler::Permit> {
        if !crate::scheduler::enabled() {
            return crate::scheduler::acquire(
                job,
                &mut |_| Ok(crate::scheduler::MemoryDecision::Ready),
                cancel,
                waiting,
            );
        }
        let hardware = if self.probe.os() == "macos" {
            static HARDWARE: std::sync::OnceLock<HardwareInfo> = std::sync::OnceLock::new();
            HARDWARE.get_or_init(|| self.hardware()).clone()
        } else {
            self.hardware()
        };
        crate::scheduler::acquire(
            job.clone(),
            &mut |active| {
                crate::resources::schedule_memory(
                    &job,
                    active,
                    settings,
                    &hardware,
                    self.probe.as_ref(),
                )
            },
            cancel,
            waiting,
        )
    }

    pub fn settings(&self) -> Result<Settings> {
        Settings::load(&self.paths)
    }

    pub fn enable_mocks(&self) -> Result<Settings> {
        mock::enable(&self.paths)?;
        let mut settings = self.settings()?;
        settings.use_mock = true;
        settings.save(&self.paths)?;
        Ok(settings)
    }

    fn mocks_active(&self) -> Result<bool> {
        Ok(self.settings()?.use_mock || mock_requested())
    }

    pub fn set_device(&self, choice: DeviceChoice) -> Result<Settings> {
        let mut settings = self.settings()?;
        settings.device = choice;
        settings.save(&self.paths)?;
        Ok(settings)
    }

    pub fn set_theme(&self, choice: &str) -> Result<Settings> {
        let mut settings = self.settings()?;
        settings.theme = parse_appearance(choice)?;
        settings.save(&self.paths)?;
        Ok(settings)
    }

    pub fn set_language(&self, choice: &str) -> Result<Settings> {
        let mut settings = self.settings()?;
        settings.language = parse_language(choice)?;
        settings.save(&self.paths)?;
        Ok(settings)
    }

    /// The working context this computer's memory leaves for a model.
    fn working_context(
        &self,
        settings: &Settings,
        hardware: &HardwareInfo,
        model: &InstalledModel,
        limit: u32,
    ) -> u32 {
        let weights = crate::resources::chat_model_bytes(model);
        let usable = crate::conversation_picks::Machine::usable_memory(
            settings,
            hardware,
            self.probe.metal_working_set(),
            weights,
        );
        let held = crate::resident::held_snapshot();
        let live = crate::resources::budget(
            settings,
            hardware,
            self.probe.available_memory(hardware.ram_bytes),
            held.bytes,
        )
        .unwrap_or(usable);
        let usable = usable.min(live);
        let mut loaded = crate::scheduler::running_models();
        loaded.push((held.model_id, held.bytes));
        crate::context_limit::working_context(
            crate::context_limit::ContextMemory {
                usable,
                model: weights,
                others: crate::resources::other_loaded_bytes(&model.id, &loaded),
            },
            limit,
        )
    }

    fn local_defaults(
        &self,
        settings: &Settings,
        hardware: &HardwareInfo,
        model: &InstalledModel,
    ) -> Settings {
        let limit = if model.format.is_text() && !is_mock_model(&model.id) {
            crate::context_limit::read_context_limit(&model.path)
        } else {
            None
        };
        match limit {
            Some(limit) => crate::settings::apply_context_defaults(
                settings,
                self.working_context(settings, hardware, model, limit),
                Some(limit),
            ),
            None => apply_runtime_defaults(settings, hardware.ram_bytes, model.size_bytes),
        }
    }

    fn adapted_settings(&self, settings: Settings, model_id: &str) -> Settings {
        if crate::providers::is_external(model_id) {
            return crate::providers::adapt(&self.paths, settings, model_id);
        }
        if crate::network::is_remote(model_id) {
            let mut settings = settings;
            let limit = crate::network::remote_limit(&self.paths, model_id).ok();
            if settings.context_length == 0 || (settings.adapt && settings.context_length == 2048) {
                settings.context_length = limit
                    .as_ref()
                    .and_then(|limit| limit.recommended_context)
                    .unwrap_or(4096);
            }
            if let Some(max) = limit.and_then(|limit| limit.context_limit) {
                settings.context_length = settings.context_length.min(max.max(1));
            }
            if settings.max_tokens == 0 || (settings.adapt && settings.max_tokens == 64) {
                settings.max_tokens = if settings.context_length >= 8192 {
                    512
                } else {
                    256
                };
            }
            return settings;
        }
        let hardware = self.hardware();
        match model_file(&self.paths, model_id) {
            Ok(model) => self.local_defaults(&settings, &hardware, &model),
            Err(_) => apply_runtime_defaults(&settings, hardware.ram_bytes, 0),
        }
    }

    pub fn set_last_chat(&self, chat_id: Option<&str>) -> Result<Settings> {
        let mut settings = self.settings()?;
        settings.last_chat_id = chat_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string);
        if let Some(id) = settings.last_chat_id.as_deref() {
            chat_by_id(&self.paths, id)?;
        }
        settings.save(&self.paths)?;
        Ok(settings)
    }

    pub fn remember_window(&self, width: u32, height: u32) -> Result<Settings> {
        self.remember_window_frame(width, height, None, None, false)
    }

    pub fn remember_window_frame(
        &self,
        width: u32,
        height: u32,
        x: Option<i32>,
        y: Option<i32>,
        maximized: bool,
    ) -> Result<Settings> {
        crate::window_state::save(
            &self.paths,
            crate::window_state::WindowFrame {
                mode: crate::window_state::WindowMode::observe(false, maximized),
                width,
                height,
                x,
                y,
            },
        )
    }

    pub fn save_settings(&self, settings: Settings) -> Result<Settings> {
        self.save_desktop_settings(settings, &[])
    }

    /// The desktop Save dialog confirms each protection being disabled separately.
    pub fn save_desktop_settings(
        &self,
        mut settings: Settings,
        confirmed: &[String],
    ) -> Result<Settings> {
        let current = self.settings()?;
        crate::safety::check_settings(&current, &settings, confirmed)?;
        settings.window_width = current.window_width;
        settings.window_height = current.window_height;
        settings.window_x = current.window_x;
        settings.window_y = current.window_y;
        settings.window_maximized = current.window_maximized;
        settings.window_state = current.window_state;
        settings.chat_rail = current.chat_rail;
        settings.chat_panel = current.chat_panel;
        settings.profile_rail = current.profile_rail;
        settings.profile_panel = current.profile_panel;
        settings.model_rail = current.model_rail;
        settings.model_panel = current.model_panel;
        settings.settings_rail = current.settings_rail;
        settings.settings_panel = current.settings_panel;
        settings.search_results = current.search_results;
        settings.help_nav = current.help_nav;
        settings.memory_rail = current.memory_rail;
        if let Ok(language) = parse_language(&settings.language) {
            settings.language = language;
        }
        let embedder = &settings.embedding_model_id;
        if *embedder != current.embedding_model_id && crate::providers::is_external(embedder) {
            // Hosted embedding models expect plain text unless they belong to the E5 family.
            let e5 = embedder.to_lowercase().contains("e5");
            settings.embedding_query_prefix = if e5 { "query: ".into() } else { String::new() };
            settings.embedding_passage_prefix = if e5 {
                "passage: ".into()
            } else {
                String::new()
            };
        } else if *embedder != current.embedding_model_id
            && crate::providers::is_external(&current.embedding_model_id)
            && settings.embedding_query_prefix == current.embedding_query_prefix
            && settings.embedding_passage_prefix == current.embedding_passage_prefix
        {
            let defaults = Settings::default();
            settings.embedding_query_prefix = defaults.embedding_query_prefix;
            settings.embedding_passage_prefix = defaults.embedding_passage_prefix;
        }
        settings.settle_cleared();
        settings.save(&self.paths)?;
        if current.conversation_style != settings.conversation_style {
            response::select_legacy(&self.paths, &settings.conversation_style)?;
        }
        crate::helper::ensure(&self.paths)?;
        Ok(settings)
    }

    pub fn response_settings(&self) -> Result<ResponseSettings> {
        response::load(&self.paths)
    }

    pub fn save_response_settings(&self, value: ResponseSettings) -> Result<ResponseSettings> {
        let saved = response::save(&self.paths, &value)?;
        let mut settings = self.settings()?;
        let style = if saved
            .formats
            .iter()
            .any(|format| format.id == saved.selected_format && format.split_messages)
        {
            "short"
        } else {
            "long"
        };
        if settings.conversation_style != style {
            settings.conversation_style = style.into();
            settings.save(&self.paths)?;
        }
        Ok(saved)
    }

    pub fn remember_columns(&self, columns: ColumnSizes) -> Result<Settings> {
        let mut settings = self.settings()?;
        settings.chat_rail = clamp_column(columns.chat_rail);
        settings.chat_panel = clamp_column(columns.chat_panel);
        settings.profile_rail = clamp_column(columns.profile_rail);
        settings.profile_panel = clamp_column(columns.profile_panel);
        settings.model_rail = clamp_column(columns.model_rail);
        settings.model_panel = clamp_column(columns.model_panel);
        settings.settings_rail = clamp_column(columns.settings_rail);
        settings.settings_panel = clamp_column(columns.settings_panel);
        settings.search_results = clamp_column(columns.search_results);
        settings.help_nav = clamp_column(columns.help_nav);
        settings.memory_rail = clamp_column(columns.memory_rail);
        settings.save(&self.paths)?;
        Ok(settings)
    }

    pub fn status(&self) -> Result<StatusReport> {
        self.paths.ensure_layout()?;
        let hardware = self.hardware();
        let settings = self.settings()?;
        let device = hardware.select_device(settings.device)?;
        let recommendation = recommend(&hardware);
        let runners = list_runners(&self.paths, &hardware, &recommendation.preferred_runner)?;
        let mut models = list_models(&self.paths)?;
        for model in &mut models {
            model.supported = runtimes::installed_supported(&hardware, model)
                .unwrap_or_else(|| model_supported(&hardware, &model.spec));
        }
        models.extend(crate::network::remote_statuses(&self.paths));
        models.extend(crate::providers::statuses(&self.paths));
        let machine = crate::conversation_picks::Machine::measure(
            &settings,
            &hardware,
            self.probe.metal_working_set(),
        );
        let picks = crate::model_options::conversation_picks(
            &machine,
            crate::model_options::app_language(&settings),
        );
        Ok(StatusReport {
            desktop_reserve_bytes: crate::resources::desktop_reserve(hardware.ram_bytes),
            model_budget_bytes: crate::resources::budget(&settings, &hardware, None, 0)?,
            local_runner_limit: crate::resources::runner_limit(&hardware),
            conversation_picks: Some(picks),
            hardware,
            device,
            recommendation,
            mock: settings.use_mock,
            settings,
            runners,
            models,
            data_dir: self.paths.home.display().to_string(),
            os_dark: crate::settings::os_prefers_dark(),
            os_language: crate::settings::os_language(),
        })
    }

    pub fn install_runner(&self, id: &str) -> Result<InstalledRunner> {
        if id != crate::mock::MOCK_RUNNER_ID {
            require_local(&self.paths)?;
        }
        install_runner(
            &self.paths,
            &self.hardware(),
            self.downloader.as_ref(),
            self.processes.as_ref(),
            id,
        )
    }

    pub fn download_model(&self, id: &str) -> Result<InstalledModel> {
        if let Some((repo, file)) = crate::model_options::find(id)
            .and_then(|_| crate::download::hub_target(&self.paths, id))
        {
            return self.download_hub_model(&repo, file.as_deref());
        }
        if !is_mock_model(id) {
            if let Ok(spec) = crate::catalog::model_by_id(id) {
                ensure_model_supported(&self.hardware(), &spec)?;
            }
        }
        let model = download_model(&self.paths, self.downloader.as_ref(), id)?;
        Ok(self.provisioned(model))
    }

    pub fn download_model_controlled(&self, id: &str) -> Result<InstalledModel> {
        if let Some((repo, file)) = crate::download::hub_target(&self.paths, id) {
            return self.download_hub_model_controlled(&repo, file.as_deref());
        }
        if !is_mock_model(id) {
            if let Ok(spec) = crate::catalog::model_by_id(id) {
                ensure_model_supported(&self.hardware(), &spec)?;
            }
        }
        let model =
            crate::download::run_catalog_download(&self.paths, self.downloader.as_ref(), id)?;
        if crate::model_options::find(id).is_some() {
            crate::embed_runtime::note_downloaded_embedding(&self.paths, &model)?;
        }
        Ok(self.provisioned(model))
    }

    /// The model options for a language, or for the app language when none is given.
    pub fn model_options(
        &self,
        language: Option<&str>,
        kind: Option<&str>,
    ) -> Result<Vec<crate::model_options::ModelOption>> {
        let language = self.option_language(language)?;
        crate::model_options::options(
            &self.paths,
            &self.safety,
            &self.option_machine()?,
            &language,
            kind,
        )
    }

    pub fn model_option(
        &self,
        language: Option<&str>,
        kind: &str,
        tier: &str,
    ) -> Result<crate::model_options::ModelOption> {
        let language = self.option_language(language)?;
        crate::model_options::option(
            &self.paths,
            &self.safety,
            &self.option_machine()?,
            &language,
            kind,
            tier,
        )
    }

    fn option_machine(&self) -> Result<crate::conversation_picks::Machine> {
        Ok(crate::conversation_picks::Machine::measure(
            &self.settings()?,
            &self.hardware(),
            self.probe.metal_working_set(),
        ))
    }

    /// Downloads an image part the app suggests, or any matching one while Model Search is on.
    pub fn download_offered_image_part(
        &self,
        model_id: &str,
        role: &str,
        repo: &str,
        file: &str,
    ) -> Result<crate::image_layout::ImageLayout> {
        if !crate::model_options::search_enabled() {
            let wanted = crate::image_layout::normalize_part_role(role)?;
            let layout = self.image_model_layout(model_id)?;
            let family = if wanted == crate::image_layout::PROJECTOR_ROLE {
                crate::image_layout::projector_family_of(&self.paths, model_id)?
            } else {
                layout.family.as_str()
            };
            let offered = crate::image_layout::companion_options(family, wanted)
                .iter()
                .any(|option| option.repo == repo && option.file == file);
            if !offered {
                return Err(crate::error::Error::msg(format!(
                    "{file} is not one of the app's suggested image parts"
                )));
            }
        }
        self.download_image_part(model_id, role, repo, file)
    }

    fn option_language(&self, language: Option<&str>) -> Result<String> {
        match language
            .map(str::trim)
            .filter(|language| !language.is_empty())
        {
            Some(language) => Ok(language.to_string()),
            None => Ok(crate::model_options::app_language(&self.settings()?).to_string()),
        }
    }

    pub fn search_models(&self, request: SearchRequest) -> Result<Vec<SearchHit>> {
        let hardware = self.hardware();
        if let Some(format) = request.format {
            ensure_format_supported(&hardware, format)?;
        }
        let mut hits = search_models_cached(
            &self.paths,
            self.downloader.as_ref(),
            &request,
            self.fit_budget(&hardware)?,
        )?;
        hits.retain(|hit| crate::catalog::format_supported(&hardware, hit.format));
        Ok(hits)
    }

    pub fn recommend_models(&self, request: SearchRequest) -> Result<Vec<SearchHit>> {
        self.recommend_models_cached(request, false)
    }

    pub fn recommend_models_cached(
        &self,
        request: SearchRequest,
        refresh: bool,
    ) -> Result<Vec<SearchHit>> {
        let hardware = self.hardware();
        if let Some(format) = request.format {
            ensure_format_supported(&hardware, format)?;
        }
        let mut hits = crate::hub::recommend_models_cached(
            &self.paths,
            self.downloader.as_ref(),
            &request,
            self.fit_budget(&hardware)?,
            refresh,
        )?;
        hits.retain(|hit| crate::catalog::format_supported(&hardware, hit.format));
        Ok(hits)
    }

    pub(crate) fn search_budget(&self) -> Result<crate::hub::FitBudget> {
        self.fit_budget(&self.hardware())
    }

    fn fit_budget(&self, hardware: &HardwareInfo) -> Result<crate::hub::FitBudget> {
        Ok(crate::hub::FitBudget::measure(
            &self.settings()?,
            hardware,
            self.probe.as_ref(),
            crate::resident::held_estimated_bytes(),
        ))
    }

    pub fn hub_model(&self, repo: &str) -> Result<ModelDetail> {
        self.hub_model_for(repo, None)
    }

    pub fn hub_model_for(&self, repo: &str, category: Option<&str>) -> Result<ModelDetail> {
        let hardware = self.hardware();
        let mut detail = hub_model_for(
            self.downloader.as_ref(),
            repo,
            self.fit_budget(&hardware)?,
            category,
        )?;
        detail
            .options
            .retain(|option| crate::catalog::format_supported(&hardware, option.format));
        Ok(detail)
    }

    pub fn download_hub_model(&self, repo: &str, file: Option<&str>) -> Result<InstalledModel> {
        let spec = crate::hub::hub_spec(self.downloader.as_ref(), repo, file)?;
        ensure_format_supported(&self.hardware(), spec.format)?;
        let model =
            crate::hub::download_hub_model(&self.paths, self.downloader.as_ref(), repo, file)?;
        Ok(self.provisioned(model))
    }

    pub fn download_hub_model_controlled(
        &self,
        repo: &str,
        file: Option<&str>,
    ) -> Result<InstalledModel> {
        let spec = crate::hub::hub_spec(self.downloader.as_ref(), repo, file)?;
        ensure_format_supported(&self.hardware(), spec.format)?;
        let installed =
            crate::download::run_hub_download(&self.paths, self.downloader.as_ref(), repo, file)?;
        crate::embed_runtime::note_downloaded_embedding(&self.paths, &installed)?;
        Ok(self.provisioned(installed))
    }

    pub fn memory_embedding_plan(&self) -> Result<crate::embed_runtime::MemoryEmbeddingPlan> {
        crate::embed_runtime::memory_embedding_plan(&self.paths, self.downloader.as_ref())
    }

    pub fn embedding_error(&self) -> Result<Option<String>> {
        crate::store::embedding_error(&self.paths)
    }

    pub fn ensure_memory_embedding(&self) -> Result<()> {
        if crate::embed_runtime::ensure_memory_embedding(&self.paths, self.downloader.as_ref())?
            .is_some()
        {
            let result = crate::embed_runtime::memory_embedder(&self.paths).and_then(|embedder| {
                match embedder {
                    Some(embedder) => {
                        crate::embed_runtime::reindex_memories(&self.paths, embedder.as_ref())
                    }
                    None => Ok(()),
                }
            });
            crate::embed_runtime::record_reindex(&self.paths, result)?;
        }
        Ok(())
    }

    pub fn list_installed_models(&self) -> Result<Vec<InstalledModel>> {
        list_installed_models(&self.paths)
    }

    pub fn delete_installed_model(&self, id: &str) -> Result<()> {
        if crate::download::download_running_for(&self.paths, id) {
            return Err(crate::error::Error::msg(
                "stop or delete the download before deleting this model",
            ));
        }
        delete_installed_model(&self.paths, id)?;
        let mut settings = self.settings()?;
        if settings.guard_model_id == id {
            settings.guard_model_id.clear();
            settings.save(&self.paths)?;
        }
        Ok(())
    }

    /// The first installed real GGUF or MLX model, then the mock, then the smoke model.
    fn default_chat_model(&self, use_mock: bool) -> Result<String> {
        let installed = list_installed_models(&self.paths)?;
        let real = installed.iter().find(|model| {
            model_present(model)
                && matches!(model.format, ModelFormat::Gguf | ModelFormat::Mlx)
                && !is_mock_model(&model.id)
                && !crate::recommended::is_guard_model(model)
                && !crate::embed_runtime::looks_like_embedding(&model.id, &model.name)
        });
        if let Some(model) = real {
            return Ok(model.id.clone());
        }
        if use_mock || installed.iter().any(|model| model.id == MOCK_CHAT_MODEL_ID) {
            return Ok(MOCK_CHAT_MODEL_ID.to_string());
        }
        Ok(SMOKE_MODEL_ID.to_string())
    }

    /// The mock is used only when the real model is missing and mocks are active.
    fn default_media_model(&self, real: &str, mock: &str) -> Result<String> {
        if model_file(&self.paths, real).is_err() && self.mocks_active()? {
            return Ok(mock.to_string());
        }
        Ok(real.to_string())
    }

    fn generation_target(
        &self,
        request: &GenerateRequest,
    ) -> Result<(InstalledRunner, InstalledModel, Settings, DeviceKind)> {
        self.generation_target_with(request, self.settings()?)
    }

    fn generation_target_with(
        &self,
        request: &GenerateRequest,
        settings: Settings,
    ) -> Result<(InstalledRunner, InstalledModel, Settings, DeviceKind)> {
        let hardware = self.hardware();
        let device = hardware.select_device(settings.device)?;
        let model_id = match request.model_id.clone() {
            Some(id) => id,
            None => self.default_chat_model(settings.use_mock)?,
        };
        if is_mock_model(&model_id) && model_file(&self.paths, &model_id).is_err() {
            mock::enable(&self.paths)?;
        }
        let model = model_file(&self.paths, &model_id)?;
        let mut settings = settings;
        self.apply_setup_gpu(&mut settings, &model)?;
        if model.format == crate::catalog::ModelFormat::Gguf && !is_mock_model(&model.id) {
            crate::context_limit::reject_companion_gguf(&model.path)?;
        }
        let runners = load_installed(&self.paths)?;
        let runner = if is_mock_model(&model.id) {
            installed_runner(&runners, crate::mock::MOCK_RUNNER_ID)?.clone()
        } else {
            if runtimes::automatic() {
                self.provision(&model, &settings)?;
            }
            let runners = if runtimes::automatic() {
                load_installed(&self.paths)?
            } else {
                runners
            };
            runner_for_format(&runners, &model, &settings)?
        };
        if !is_mock_model(&model.id) {
            let resident = model
                .size_bytes
                .saturating_sub(crate::resources::disk_backed_bytes(&model));
            check_model_load(&settings, hardware.ram_bytes, resident)?;
        }
        if settings.speculative_decoding && settings.speculative_draft_model.trim().is_empty() {
            return Err(crate::error::Error::msg(
                "speculative decoding needs a draft model",
            ));
        }
        let mut settings = self.local_defaults(&settings, &hardware, &model);
        crate::thinking::resolve(&self.paths, &model, &mut settings);
        Ok((runner, model, settings, device))
    }

    pub fn generate(&self, request: GenerateRequest) -> Result<GenerateResult> {
        if request.image_path.is_some() {
            return self.generate_with_image(request);
        }
        self.generate_stream(request, |_| Ok(()))
    }

    /// Applies the temperature and reply length saved on the Image recognition setup.
    fn vision_settings(&self, model_id: Option<&str>) -> Result<Settings> {
        let mut settings = self.settings()?;
        let model_id = model_id.unwrap_or("").trim();
        let chosen = settings.image_recognition_model_id.trim();
        let setup_id = if model_id == chosen {
            settings.image_recognition_setup_id.as_str()
        } else {
            ""
        };
        if !model_id.is_empty() {
            if let Some(setup) = self
                .type_setup(setup_id, model_id)?
                .filter(|setup| setup.model_id == model_id)
            {
                // A setup left at the factory defaults keeps values customized in Settings.
                let factory = Settings::default();
                if (setup.temperature - factory.temperature).abs() > f32::EPSILON {
                    settings.temperature = setup.temperature;
                }
                if setup.max_tokens != factory.max_tokens {
                    settings.max_tokens = setup.max_tokens;
                }
                if !setup.gpu_id.is_empty() {
                    settings.gpu_id = setup.gpu_id;
                }
            }
        }
        Ok(settings)
    }

    fn generate_with_image(&self, request: GenerateRequest) -> Result<GenerateResult> {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        let log = crate::logging::Operation::start(&self.paths, "model", "vision", Some(&request));
        let result = self.generate_with_image_inner(request);
        log.finish(&result);
        result
    }

    fn generate_with_image_inner(&self, request: GenerateRequest) -> Result<GenerateResult> {
        self.paths.ensure_layout()?;
        let base = self.vision_settings(request.model_id.as_deref())?;
        if request
            .model_id
            .as_deref()
            .is_some_and(crate::providers::is_external)
        {
            return self.external_text(request, &base, &[], &mut |_| Ok(()), &mut |_| Ok(()));
        }
        let kind = crate::network::JobKind::Vision;
        if self.runs_directly(kind, request.model_id.as_deref()) {
            return self.remote_text(request, &base, &[], &mut |_| Ok(()), &mut |_| Ok(()));
        }
        if crate::network::service(&self.paths).is_some() {
            let routed = self.routed_text(
                crate::network::JobKind::Vision,
                &request,
                &base,
                &[],
                &mut |_| Ok(()),
                &mut |_| Ok(()),
            );
            if let Some(result) = routed {
                return result;
            }
        }
        let request = self.request_here(kind, request)?;
        if request
            .model_id
            .as_deref()
            .is_some_and(|id| model_file(&self.paths, id).is_ok() && !self.sees_images(id))
        {
            return Err(crate::error::Error::msg(
                "attach an image only when the selected model can see images",
            ));
        }
        let (runner, model, settings, device) = self.generation_target_with(&request, base)?;
        if !crate::model_runtime::sees_images(&model) {
            return Err(crate::error::Error::msg(
                "attach an image only when the selected model can see images",
            ));
        }
        let image = request
            .image_path
            .as_deref()
            .ok_or_else(|| crate::error::Error::msg("image path is missing"))?;
        let _permit = self.schedule_other(&model, &settings)?;
        let cancel = crate::model_runtime::MediaCancel::new(&self.paths, Some(&_permit));
        self.read_image(
            &runner,
            &model,
            self.processes.as_ref(),
            &request.prompt,
            std::path::Path::new(image),
            &settings,
            device,
            &cancel,
        )
    }

    pub fn generate_stream<F>(
        &self,
        request: GenerateRequest,
        on_chunk: F,
    ) -> Result<GenerateResult>
    where
        F: FnMut(&str) -> Result<()>,
    {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        self.generate_stream_with(request, self.settings()?, on_chunk)
    }

    pub(crate) fn generate_stream_with<F>(
        &self,
        request: GenerateRequest,
        settings: Settings,
        on_chunk: F,
    ) -> Result<GenerateResult>
    where
        F: FnMut(&str) -> Result<()>,
    {
        self.generate_stream_status(request, settings, on_chunk, |_| Ok(()))
    }

    fn generate_chat_status<F, S>(
        &self,
        request: GenerateRequest,
        settings: Settings,
        turns: &[crate::chats::ChatTurn],
        on_chunk: F,
        on_status: S,
    ) -> Result<GenerateResult>
    where
        F: FnMut(&str) -> Result<()>,
        S: FnMut(&str) -> Result<()>,
    {
        let log =
            crate::logging::Operation::start(&self.paths, "model", "chat", Some((&request, turns)));
        let result = self.generate_chat_status_inner(request, settings, turns, on_chunk, on_status);
        log.finish(&result);
        result
    }

    fn generate_chat_status_inner<F, S>(
        &self,
        request: GenerateRequest,
        settings: Settings,
        turns: &[crate::chats::ChatTurn],
        mut on_chunk: F,
        mut on_status: S,
    ) -> Result<GenerateResult>
    where
        F: FnMut(&str) -> Result<()>,
        S: FnMut(&str) -> Result<()>,
    {
        self.paths.ensure_layout()?;
        if request
            .model_id
            .as_deref()
            .is_some_and(crate::providers::is_external)
        {
            return self.external_text(request, &settings, turns, &mut on_chunk, &mut on_status);
        }
        let kind = crate::network::JobKind::Text;
        if self.runs_directly(kind, request.model_id.as_deref()) {
            return self.remote_text(request, &settings, turns, &mut on_chunk, &mut on_status);
        }
        if let Some(result) = self.routed_text(
            kind,
            &request,
            &settings,
            turns,
            &mut on_chunk,
            &mut on_status,
        ) {
            return result;
        }
        let request = self.request_here(kind, request)?;
        let (runner, model, settings, device) = self.generation_target_with(&request, settings)?;
        if !matches!(
            model.format,
            ModelFormat::Gguf | ModelFormat::Mlx | ModelFormat::Vision
        ) {
            return Err(crate::error::Error::msg(format!(
                "{} models use their own generate command",
                model.format.as_str()
            )));
        }
        let stop_path = self.paths.generate_stop_path();
        let Some(_permit) = self.wait_for_text(&model, &settings, &mut on_status)? else {
            return Ok(stopped_generation(&runner.id, &model.id, device));
        };
        let warm = if is_mock_model(&model.id) {
            crate::resident::model_is_warm(&self.paths, &model.id)
        } else {
            crate::resident::model_is_held(&model.id)
        };
        if !warm {
            on_status("loading:0")?;
        } else {
            on_status("thinking")?;
        }
        let wrote = std::cell::Cell::new(false);
        let status = std::cell::RefCell::new(&mut on_status);
        let mut forward = |chunk: &str| {
            if !wrote.get() {
                wrote.set(true);
                status.borrow_mut()("")?;
            }
            on_chunk(chunk)
        };
        let cancel = crate::scheduler::GenerationCancel::new(stop_path.clone(), &_permit);
        let result = if is_mock_model(&model.id) {
            status.borrow_mut()("thinking")?;
            mock::generate_stream(&request.prompt, device, &cancel, &mut forward)
        } else {
            match crate::resident::generate_kept_chat(
                &runner,
                &model,
                &request.prompt,
                turns,
                &settings,
                device,
                &cancel,
                &mut forward,
                &mut || status.borrow_mut()("thinking"),
                &mut |percent| status.borrow_mut()(&format!("loading:{percent}")),
            ) {
                Ok(Some(kept)) => Ok(kept),
                Ok(None) if !wrote.get() && model.format != ModelFormat::Vision => {
                    status.borrow_mut()("thinking")?;
                    generate_stream(
                        &runner,
                        &model,
                        self.processes.as_ref(),
                        &request.prompt,
                        &settings,
                        device,
                        &cancel,
                        &mut forward,
                    )
                }
                Ok(None) if model.format == ModelFormat::Vision => Err(crate::error::Error::msg(
                    "the vision model needs the resident llama-server",
                )),
                Ok(None) => Err(crate::error::Error::msg(
                    "local generation returned empty text",
                )),
                Err(err) if _permit.preempted() => Err(err),
                Err(_) if !wrote.get() && model.format != ModelFormat::Vision => {
                    status.borrow_mut()("thinking")?;
                    generate_stream(
                        &runner,
                        &model,
                        self.processes.as_ref(),
                        &request.prompt,
                        &settings,
                        device,
                        &cancel,
                        &mut forward,
                    )
                }
                Err(err) => Err(err),
            }
        };
        if _permit.preempted() {
            let _ = status.borrow_mut()("");
            return Err(crate::error::Error::msg(crate::scheduler::PREEMPTED));
        }
        if result.is_ok() {
            let _ = crate::resident::remember_warm(&self.paths, &model.id);
        }
        let _ = status.borrow_mut()("");
        if !(crate::scheduler::enabled() && crate::scheduler::is_background()) {
            clear_stop(&stop_path)?;
        }
        result
    }

    pub(crate) fn generate_tools(
        &self,
        model_id: &str,
        settings: Settings,
        prompt: &str,
        chat: &mut crate::tool_chat::ToolChat,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<crate::tool_chat::ToolReply> {
        let log = crate::logging::Operation::start(
            &self.paths,
            "model",
            "tools",
            Some((model_id, prompt, &*chat)),
        );
        let result = self.generate_tools_inner(model_id, settings, prompt, chat, on_status);
        log.finish(&result);
        result
    }

    fn generate_tools_inner(
        &self,
        model_id: &str,
        settings: Settings,
        prompt: &str,
        chat: &mut crate::tool_chat::ToolChat,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<crate::tool_chat::ToolReply> {
        self.paths.ensure_layout()?;
        let request = GenerateRequest {
            prompt: prompt.to_string(),
            model_id: Some(model_id.to_string()),
            image_path: None,
        };
        if crate::providers::is_external(model_id) {
            return self.external_tools(request, &settings, chat, on_status);
        }
        let kind = crate::network::JobKind::Text;
        if self.runs_directly(kind, Some(model_id)) {
            return self.remote_tools(request, &settings, chat, on_status);
        }
        if let Some(result) = self.routed_tools(&request, &settings, chat, on_status) {
            return result;
        }
        let request = self.request_here(kind, request)?;
        let _here = crate::network::routes::Scope::here();
        let (runner, model, mut settings, device) =
            self.generation_target_with(&request, settings)?;
        if !model.format.is_text() && model.format != ModelFormat::Vision {
            return Err(crate::error::Error::msg(format!(
                "{} models use their own generate command",
                model.format.as_str()
            )));
        }
        let stop_path = self.paths.generate_stop_path();
        if is_mock_model(&model.id) {
            let result = self.generate_stream_with(request, settings, |_| Ok(()))?;
            return Ok(crate::tool_chat::from_text(&result.text));
        }
        let limit = crate::context_limit::model_context_limit(&self.paths, &model.id)
            .ok()
            .and_then(|limit| limit.context_limit)
            .unwrap_or(u32::MAX);
        settings.context_length = settings
            .context_length
            .max(crate::tool_chat::HELPER_CONTEXT)
            .min(limit.max(1));
        settings.max_tokens = settings.max_tokens.max(crate::tool_chat::HELPER_TOKENS);
        settings.temperature = settings.temperature.min(0.3);
        let Some(permit) = self.wait_for_text(&model, &settings, on_status)? else {
            return Ok(crate::tool_chat::ToolReply::default());
        };
        on_status(if crate::resident::model_is_held(&model.id) {
            "thinking"
        } else {
            "loading:0"
        })?;
        let cancel = crate::scheduler::GenerationCancel::new(stop_path.clone(), &permit);
        let status = std::cell::RefCell::new(on_status);
        let result = crate::resident::generate_kept_tools(
            &runner,
            &model,
            prompt,
            chat,
            &settings,
            device,
            &cancel,
            &mut || status.borrow_mut()("thinking"),
            &mut |percent| status.borrow_mut()(&format!("loading:{percent}")),
        );
        if permit.preempted() {
            let _ = status.borrow_mut()("");
            return Err(crate::error::Error::msg(crate::scheduler::PREEMPTED));
        }
        let result = match result {
            Ok(None) if model.format != ModelFormat::Vision => generate_stream(
                &runner,
                &model,
                self.processes.as_ref(),
                prompt,
                &settings,
                device,
                &cancel,
                &mut |_| Ok(()),
            )
            .map(|result| crate::tool_chat::from_text(&result.text)),
            Ok(None) => Err(crate::error::Error::msg(
                "the vision model needs the resident llama-server",
            )),
            other => other.map(|_| std::mem::take(&mut chat.reply)),
        };
        let _ = status.borrow_mut()("");
        if result.is_ok() {
            let _ = crate::resident::remember_warm(&self.paths, &model.id);
        }
        if !(crate::scheduler::enabled() && crate::scheduler::is_background()) {
            clear_stop(&stop_path)?;
        }
        result
    }

    fn generate_stream_status<F, S>(
        &self,
        request: GenerateRequest,
        settings: Settings,
        on_chunk: F,
        on_status: S,
    ) -> Result<GenerateResult>
    where
        F: FnMut(&str) -> Result<()>,
        S: FnMut(&str) -> Result<()>,
    {
        let log = crate::logging::Operation::start(&self.paths, "model", "text", Some(&request));
        let result = self.generate_stream_status_inner(request, settings, on_chunk, on_status);
        log.finish(&result);
        result
    }

    fn generate_stream_status_inner<F, S>(
        &self,
        request: GenerateRequest,
        settings: Settings,
        mut on_chunk: F,
        mut on_status: S,
    ) -> Result<GenerateResult>
    where
        F: FnMut(&str) -> Result<()>,
        S: FnMut(&str) -> Result<()>,
    {
        self.paths.ensure_layout()?;
        if request.image_path.is_some() {
            return self.generate_with_image(request);
        }
        if request
            .model_id
            .as_deref()
            .is_some_and(crate::providers::is_external)
        {
            return self.external_text(request, &settings, &[], &mut on_chunk, &mut on_status);
        }
        let kind = crate::network::JobKind::Text;
        if self.runs_directly(kind, request.model_id.as_deref()) {
            return self.remote_text(request, &settings, &[], &mut on_chunk, &mut on_status);
        }
        if let Some(result) = self.routed_text(
            kind,
            &request,
            &settings,
            &[],
            &mut on_chunk,
            &mut on_status,
        ) {
            return result;
        }
        let request = self.request_here(kind, request)?;
        let (runner, model, settings, device) = self.generation_target_with(&request, settings)?;
        if !matches!(
            model.format,
            ModelFormat::Gguf | ModelFormat::Mlx | ModelFormat::Vision
        ) {
            return Err(crate::error::Error::msg(format!(
                "{} models use their own generate command",
                model.format.as_str()
            )));
        }
        let stop_path = self.paths.generate_stop_path();
        let Some(_permit) = self.wait_for_text(&model, &settings, &mut on_status)? else {
            return Ok(stopped_generation(&runner.id, &model.id, device));
        };
        let warm = if is_mock_model(&model.id) {
            crate::resident::model_is_warm(&self.paths, &model.id)
        } else {
            crate::resident::model_is_held(&model.id)
        };
        if !warm {
            on_status("loading:0")?;
        } else {
            on_status("thinking")?;
        }
        let wrote = std::cell::Cell::new(false);
        let status = std::cell::RefCell::new(&mut on_status);
        let mut forward = |chunk: &str| {
            if !wrote.get() {
                wrote.set(true);
                status.borrow_mut()("")?;
            }
            on_chunk(chunk)
        };
        let cancel = crate::scheduler::GenerationCancel::new(stop_path.clone(), &_permit);
        let result = if is_mock_model(&model.id) {
            {
                status.borrow_mut()("thinking")?;
                mock::generate_stream(&request.prompt, device, &cancel, &mut forward)
            }
        } else {
            match crate::resident::generate_kept(
                &runner,
                &model,
                &request.prompt,
                &settings,
                device,
                &cancel,
                &mut forward,
                &mut || status.borrow_mut()("thinking"),
                &mut |percent| status.borrow_mut()(&format!("loading:{percent}")),
            ) {
                Ok(Some(kept)) => Ok(kept),
                Ok(None) if model.format != ModelFormat::Vision => {
                    status.borrow_mut()("thinking")?;
                    generate_stream(
                        &runner,
                        &model,
                        self.processes.as_ref(),
                        &request.prompt,
                        &settings,
                        device,
                        &cancel,
                        &mut forward,
                    )
                }
                Ok(None) => Err(crate::error::Error::msg(
                    "the vision model needs the resident llama-server",
                )),
                Err(err) if _permit.preempted() => Err(err),
                Err(err) if !wrote.get() && model.format != ModelFormat::Vision => {
                    let _ = err;
                    status.borrow_mut()("thinking")?;
                    generate_stream(
                        &runner,
                        &model,
                        self.processes.as_ref(),
                        &request.prompt,
                        &settings,
                        device,
                        &cancel,
                        &mut forward,
                    )
                }
                Err(err) => Err(err),
            }
        };
        if _permit.preempted() {
            let _ = status.borrow_mut()("");
            return Err(crate::error::Error::msg(crate::scheduler::PREEMPTED));
        }
        if result.is_ok() {
            let _ = crate::resident::remember_warm(&self.paths, &model.id);
        }
        let _ = status.borrow_mut()("");
        result
    }

    fn wait_for_text(
        &self,
        model: &InstalledModel,
        settings: &Settings,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<Option<crate::scheduler::Permit>> {
        let stop_path = self.paths.generate_stop_path();
        if !crate::scheduler::enabled() {
            clear_stop(&stop_path)?;
            return self
                .schedule_model(
                    model,
                    0,
                    crate::scheduler::Kind::Text,
                    settings,
                    &|| false,
                    on_status,
                )
                .map(Some);
        }
        let background = crate::scheduler::is_background();
        let token = crate::scheduler::stop_token();
        let image = crate::image_job::in_session(&self.paths);
        let cancel = || {
            if background {
                crate::scheduler::shutting_down()
            } else {
                crate::scheduler::stopped_since(token)
                    || (image && crate::image_job::check_stopped(&self.paths).is_err())
            }
        };
        let bytes = crate::context_limit::text_bytes(
            crate::resources::chat_model_bytes(model),
            settings.context_length,
        );
        let mut image_waited = false;
        let result = self.schedule_model(
            model,
            bytes,
            crate::scheduler::Kind::Text,
            settings,
            &cancel,
            &mut |reason| {
                if image {
                    image_waited = true;
                    crate::image_job::set_waiting(&self.paths, Some(reason));
                }
                on_status(reason)
            },
        );
        if image_waited {
            crate::image_job::set_waiting(&self.paths, None);
        }
        match result {
            Ok(permit) => {
                if !background {
                    clear_stop(&stop_path)?;
                    if crate::scheduler::stopped_since(token) {
                        request_stop(&stop_path)?;
                    }
                }
                Ok(Some(permit))
            }
            Err(err) if err.to_string() == crate::scheduler::STOPPED => {
                let _ = on_status("");
                if background {
                    Err(crate::error::Error::msg(crate::scheduler::PREEMPTED))
                } else {
                    Ok(None)
                }
            }
            Err(err) => {
                let _ = on_status("");
                Err(err)
            }
        }
    }

    pub fn request_stop(&self) -> Result<()> {
        self.paths.ensure_layout()?;
        crate::scheduler::stop_waiting();
        crate::model_runtime::stop_media(&self.paths);
        crate::image_job::stop(&self.paths)?;
        request_stop(&self.paths.generate_stop_path())
    }

    pub fn prepare_smoke(&self) -> Result<GenerateResult> {
        let runners = load_installed(&self.paths)?;
        if installed_runner(&runners, "llama.cpp").is_err() {
            self.install_runner("llama.cpp")?;
        }
        if model_file(&self.paths, SMOKE_MODEL_ID).is_err() {
            self.download_model(SMOKE_MODEL_ID)?;
        }
        self.generate(GenerateRequest {
            prompt: "Reply with one short greeting.".into(),
            model_id: Some(SMOKE_MODEL_ID.into()),
            image_path: None,
        })
    }

    pub fn generate_image(&self, request: MediaRequest) -> Result<MediaResult> {
        self.generate_aged_image(request, None)
    }

    pub(crate) fn generate_aged_image(
        &self,
        request: MediaRequest,
        age: Option<&str>,
    ) -> Result<MediaResult> {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        self.generate_subject_image(request, Subject::aged(age))
    }

    fn generate_subject_image(
        &self,
        request: MediaRequest,
        subject: Subject<'_>,
    ) -> Result<MediaResult> {
        let model_id = request.model_id.clone();
        self.generate_images(request, None, subject, 1, &mut |_| Ok(()))
            .map(|mut batch| batch.images.remove(0))
            .inspect_err(|error| {
                let model_id = model_id.or_else(|| {
                    self.settings()
                        .ok()
                        .map(|settings| settings.image_generation_model_id)
                        .filter(|id| !id.trim().is_empty())
                });
                crate::helper_memory::model_failed(
                    &self.paths,
                    model_id.as_deref().unwrap_or(IMAGE_MODEL_ID),
                    error,
                );
            })
    }

    fn generate_image_with_settings(
        &self,
        request: MediaRequest,
        given: Option<Settings>,
        subject: Subject<'_>,
    ) -> Result<(MediaResult, crate::references::ReferenceReport)> {
        let mut batch = self.generate_images(request, given, subject, 1, &mut |_| Ok(()))?;
        Ok((batch.images.remove(0), batch.report))
    }

    #[cfg(test)]
    pub(crate) fn image_batch(
        &self,
        request: MediaRequest,
        count: u32,
        finished: &mut dyn FnMut(&MediaResult) -> Result<()>,
    ) -> Result<Vec<MediaResult>> {
        self.generate_images(request, None, Subject::default(), count, finished)
            .map(|batch| batch.images)
    }

    /// Makes images one at a time and hands each one to `finished` as soon as it is ready.
    fn generate_images(
        &self,
        request: MediaRequest,
        given: Option<Settings>,
        subject: Subject<'_>,
        count: u32,
        finished: &mut dyn FnMut(&MediaResult) -> Result<()>,
    ) -> Result<ImageBatch> {
        let log = crate::logging::Operation::start(
            &self.paths,
            "model",
            "image",
            Some((&request, count)),
        );
        let result = self.generate_images_inner(request, given, subject, count, finished);
        log.finish(&result.as_ref().map(|batch| &batch.images));
        result
    }

    fn generate_images_inner(
        &self,
        mut request: MediaRequest,
        given: Option<Settings>,
        subject: Subject<'_>,
        count: u32,
        finished: &mut dyn FnMut(&MediaResult) -> Result<()>,
    ) -> Result<ImageBatch> {
        self.paths.ensure_layout()?;
        let _session = crate::image_job::ImageSession::begin(&self.paths)?;
        crate::image_job::check_stopped(&self.paths)?;
        let model_id = match request.model_id.take() {
            Some(id) => id,
            None => {
                let saved = self.settings()?;
                if saved.cleared("image_generation") {
                    return Err(crate::error::Error::msg(NO_MODEL_CHOSEN));
                }
                let chosen = saved.image_generation_model_id;
                if chosen.trim().is_empty() {
                    self.default_media_model(IMAGE_MODEL_ID, MOCK_IMAGE_MODEL_ID)?
                } else {
                    chosen
                }
            }
        };
        let safety = match &given {
            Some(settings) => settings.clone(),
            None => self.settings()?,
        };
        self.check_image_safety(&safety, &request, subject)?;
        if crate::providers::is_external(&model_id) {
            return self.external_images(&model_id, &request, &safety, subject, count, finished);
        }
        let kind = crate::network::JobKind::Image;
        if self.runs_directly(kind, Some(&model_id)) {
            return self.remote_images(&model_id, &request, subject, count, finished);
        }
        let (mut made, done) = self.routed_images(&model_id, &request, subject, count, finished)?;
        if done && !made.images.is_empty() {
            return Ok(made);
        }
        let model_id = self.here_instead(kind, &model_id)?;
        if !made.images.is_empty() {
            let first = u32::try_from(made.images.len()).unwrap_or(count);
            let mut settings = match given {
                Some(settings) => settings,
                None => self.settings()?,
            };
            if settings.image_seed >= 0 {
                settings.image_seed = settings.image_seed.wrapping_add(i64::from(first));
            }
            request.model_id = Some(model_id);
            let _here = crate::network::routes::Scope::here();
            let rest =
                self.generate_images(request, Some(settings), subject, count - first, finished)?;
            made.images.extend(rest.images);
            made.report = rest.report;
            return Ok(made);
        }
        let generate = GenerateRequest {
            prompt: request.prompt.clone(),
            model_id: Some(model_id),
            image_path: None,
        };
        let base = match given {
            Some(settings) => settings,
            None => self.settings()?,
        };
        let (runner, model, mut settings, device) = self.generation_target_with(&generate, base)?;
        // Turbo defaults at cfg 1 and 4 steps drifted into illustration even when the prompt asked for a photograph.
        // A persona reference at those higher settings collapsed the scene back into a close portrait.
        let layout = crate::image_layout::inspect_image_model(&self.paths, &model)?;
        if settings.image_prompts.has_photo_style(&request.prompt)
            && request.image_path.is_none()
            && layout.family != "qwen_image21"
            && crate::image_layout::family_defaults(&layout.family).is_none()
            && !crate::references::is_qwen_edit_turbo(&model)
        {
            settings.image_steps = settings.image_steps.max(6);
            if settings.image_cfg <= 1.0 {
                settings.image_cfg = 1.4;
            }
        }
        let original = settings.clone();
        crate::image_layout::fit_settings(&mut settings, &layout);
        let mut init_image = request
            .image_path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(std::path::Path::new);
        let qwen_edit = crate::references::is_qwen_edit(&model);
        let mut photos = request.references.clone();
        if request.persona_reference && photos.is_empty() {
            if let Some(path) = init_image {
                photos.push(crate::references::ReferencePhoto {
                    profile_id: String::new(),
                    id: String::new(),
                    path: path.to_string_lossy().into(),
                    label: String::new(),
                });
            }
        }
        let mut used = Vec::new();
        let mut projector = None;
        let mut reference = false;
        let mut prepared_launch = None;
        if !is_mock_model(&model.id) {
            let launch = crate::image_layout::launch_for(&self.paths, &model)?;
            if request.persona_reference {
                projector = crate::references::vision_projector(&self.paths, &model, &launch);
            }
            prepared_launch = Some(launch);
        }
        if request.persona_reference {
            let limit = if layout.family == "ideogram46" {
                crate::references::ideogram_limit(&photos)
            } else {
                crate::references::limit(&model, projector.is_some())
            };
            used = photos.iter().take(limit).cloned().collect::<Vec<_>>();
            reference = !used.is_empty();
            // Models without reference-image support generate the scene from the written description.
            init_image = used
                .first()
                .map(|photo| std::path::Path::new(photo.path.as_str()));
        } else if qwen_edit && init_image.is_some() {
            if let Some(launch) = prepared_launch.as_ref() {
                projector = crate::references::vision_projector(&self.paths, &model, launch);
            }
            reference = true;
        }
        if qwen_edit {
            if init_image.is_none() && !(request.persona_reference && !photos.is_empty()) {
                return Err(crate::error::Error::msg(
                    "Qwen Image Edit needs a reference image. Move an image into the profile's Reference group.",
                ));
            }
            if projector.is_none() {
                return Err(crate::error::Error::msg(
                    "Qwen Image Edit is missing its vision projector. Download the vision projector under Image model parts.",
                ));
            }
        }
        if let Some(path) = init_image {
            if !path.is_file() {
                return Err(crate::error::Error::msg("reference image is missing"));
            }
        }
        let report = crate::references::ReferenceReport {
            used: used.clone(),
            total: photos.len(),
            missing_projector: request.persona_reference
                && !photos.is_empty()
                && projector.is_none()
                && layout.family == "qwen_image21",
        };
        if is_mock_model(&model.id) {
            let _permit = self.schedule_other(&model, &settings)?;
            let mut batch = ImageBatch::new(report);
            for index in 1..=count {
                crate::image_job::set_count(&self.paths, index, count);
                crate::image_job::check_stopped(&self.paths)?;
                let derived = crate::safety::request_real_photo(&self.paths, &request);
                let image = mock::generate_derived_image(
                    &self.safety,
                    &self.paths,
                    &request.prompt,
                    device,
                    derived,
                )?;
                crate::references::save_for_request(
                    &self.paths,
                    &image.path,
                    &photos,
                    &batch.report,
                )?;
                let mut generation =
                    crate::image_generation::ImageGeneration::for_model(&model, &runner, device);
                generation.prompt =
                    crate::references::runner_prompt_with(&request.prompt, &settings.image_prompts);
                generation.requested(&settings, request.negative.as_deref());
                if settings.image_seed >= 0 {
                    generation.set(
                        "seed",
                        settings
                            .image_seed
                            .wrapping_add(i64::from(index - 1))
                            .to_string(),
                    );
                }
                if reference {
                    generation.set("reference_images", used.len().to_string());
                } else if init_image.is_some() {
                    generation.set(
                        "strength",
                        format!("{:.2}", request.strength.unwrap_or(0.55).clamp(0.35, 0.9)),
                    );
                }
                crate::image_generation::app_choices(
                    &mut generation,
                    &request.prompt,
                    &settings.image_prompts,
                    settings.adapt,
                );
                crate::image_generation::save(&self.paths, &image.path, &generation)?;
                finished(&image)?;
                batch.images.push(image);
            }
            return Ok(batch);
        }
        let mut launch = match prepared_launch {
            Some(launch) => launch,
            None => crate::image_layout::launch_for(&self.paths, &model)?,
        };
        launch.reference = reference;
        if reference {
            launch.extra_references = used
                .iter()
                .skip(1)
                .map(|photo| std::path::PathBuf::from(&photo.path))
                .collect();
            launch.vision_projector = projector;
        }
        launch.qwen_edit = qwen_edit;
        let asked = request.prompt.clone();
        let prompts = &settings.image_prompts;
        let scene = (reference && request.persona_reference).then(|| {
            crate::references::referenced_scene(
                &request.prompt,
                used.len(),
                layout.family != "ideogram46",
                prompts,
            )
        });
        if prompts.edited() {
            let made = scene.as_deref().unwrap_or(&request.prompt);
            self.check_final_image_prompt(&settings, &request, made, subject.age)?;
        }
        if layout.family == "qwen_image21" {
            launch.sampling = "euler".into();
        }
        let qwen_defaults = original.image_steps == 4
            && ((original.image_cfg - 1.0).abs() < f32::EPSILON
                || (original.image_cfg - 1.4).abs() < f32::EPSILON);
        let image_bytes = if crate::scheduler::enabled() {
            let mut minimum = settings.clone();
            if settings.adapt {
                minimum.image_width = settings.image_width.min(640);
                minimum.image_height = settings.image_height.min(640);
            }
            crate::resources::image_weights(&model, &launch).saturating_add(
                crate::resources::working_bytes(
                    minimum.image_width,
                    minimum.image_height,
                    minimum.image_cfg,
                ),
            )
        } else {
            0
        };
        let scheduled = self.schedule_model(
            &model,
            image_bytes,
            crate::scheduler::Kind::Image,
            &settings,
            &|| crate::image_job::check_stopped(&self.paths).is_err(),
            &mut |reason| {
                crate::image_job::set_waiting(&self.paths, Some(reason));
                Ok(())
            },
        );
        crate::image_job::check_stopped(&self.paths)?;
        let _permit = scheduled?;
        crate::image_job::set_waiting(&self.paths, None);
        let hardware = self.hardware();
        settings = original;
        crate::resources::prepare_image(
            &mut settings,
            &layout,
            &model,
            &launch,
            &hardware,
            device,
            self.probe.as_ref(),
        )?;
        if qwen_edit {
            if qwen_defaults && !crate::references::is_qwen_edit_turbo(&model) {
                settings.image_steps = if settings.adapt { 20 } else { 40 };
                settings.image_cfg = 2.5;
            }
            settings.image_width = (settings.image_width / 16).max(1) * 16;
            settings.image_height = (settings.image_height / 16).max(1) * 16;
        }
        if reference && request.persona_reference {
            request.prompt = scene.unwrap_or(request.prompt);
            request.negative = None;
            settings.image_seed =
                crate::references::scene_seed(settings.image_seed, &request.prompt);
            if layout.family == "qwen_image21" && qwen_defaults {
                settings.image_cfg = crate::references::QWEN21_REFERENCE_CFG;
            }
        }
        crate::image_job::check_stopped(&self.paths)?;
        let mut batch = ImageBatch::new(report);
        let seed = settings.image_seed;
        let derived = crate::safety::request_real_photo(&self.paths, &request);
        for index in 1..=count {
            crate::image_job::set_count(&self.paths, index, count);
            if seed >= 0 {
                settings.image_seed = seed.wrapping_add(i64::from(index - 1));
            }
            crate::image_job::check_stopped(&self.paths)?;
            let image = generate_image_checked(
                &self.safety,
                derived,
                &self.paths,
                &runner,
                &model,
                self.processes.as_ref(),
                &request.prompt,
                &settings,
                device,
                init_image,
                request.strength,
                request.negative.as_deref(),
                &launch,
            )?;
            crate::references::save_for_request(&self.paths, &image.path, &photos, &batch.report)?;
            let mut generation =
                crate::image_generation::find(&self.paths, &image.path)?.unwrap_or_default();
            crate::image_generation::app_choices(
                &mut generation,
                &asked,
                &settings.image_prompts,
                settings.adapt,
            );
            crate::image_generation::save(&self.paths, &image.path, &generation)?;
            finished(&image)?;
            batch.images.push(image);
        }
        Ok(batch)
    }

    /// Runs the full safety check on the prompt a model receives when edited templates rewrote it.
    fn check_final_image_prompt(
        &self,
        settings: &Settings,
        request: &MediaRequest,
        prompt: &str,
        age: Option<&str>,
    ) -> Result<()> {
        let prompt = crate::references::runner_prompt_with(prompt, &settings.image_prompts);
        if prompt == request.prompt {
            return Ok(());
        }
        let checked = MediaRequest {
            prompt,
            ..request.clone()
        };
        self.check_image_safety(settings, &checked, Subject::aged(age))
    }

    fn image_prompts(&self) -> ImagePrompts {
        self.settings()
            .map(|settings| settings.image_prompts)
            .unwrap_or_default()
    }

    pub fn image_model_layout(&self, model_id: &str) -> Result<crate::image_layout::ImageLayout> {
        if crate::network::is_remote(model_id) || crate::providers::is_external(model_id) {
            self.usable_model(model_id)?;
            return Ok(crate::image_layout::ImageLayout {
                recommended: None,
                effective: None,
                model_id: model_id.into(),
                layout: "single".into(),
                family: String::new(),
                ready: true,
                missing: Vec::new(),
                parts: Vec::new(),
                note: String::new(),
            });
        }
        let model = crate::models::load_installed(&self.paths)?
            .into_iter()
            .find(|item| item.id == model_id)
            .ok_or_else(|| crate::error::Error::msg("image model is not installed"))?;
        let mut layout = crate::image_layout::inspect_image_model(&self.paths, &model)?;
        let hardware = self.hardware();
        crate::image_layout::fit_options(&mut layout, &hardware);
        crate::image_layout::list_choices(&self.paths, &model, &mut layout);
        let settings = self.settings()?;
        let device = hardware.select_device(settings.device)?;
        let weights = crate::image_layout::launch_for(&self.paths, &model)
            .map(|launch| crate::resources::image_weights(&model, &launch))
            .unwrap_or(model.size_bytes);
        let limit = crate::resources::budget(
            &settings,
            &hardware,
            self.probe.available_memory(hardware.ram_bytes),
            crate::resident::held_estimated_bytes(),
        )?;
        crate::image_layout::describe_settings(
            &mut layout,
            &model,
            weights,
            &settings,
            &hardware,
            device,
            limit,
        );
        Ok(layout)
    }

    pub fn use_image_part(
        &self,
        model_id: &str,
        role: &str,
        path: &str,
    ) -> Result<crate::image_layout::ImageLayout> {
        self.use_image_parts(model_id, &[(role.to_string(), path.to_string())])
    }

    pub fn use_image_parts(
        &self,
        model_id: &str,
        choices: &[(String, String)],
    ) -> Result<crate::image_layout::ImageLayout> {
        crate::image_layout::choose_parts(&self.paths, model_id, choices)?;
        self.image_model_layout(model_id)
    }

    pub fn download_image_part(
        &self,
        model_id: &str,
        role: &str,
        repo: &str,
        file: &str,
    ) -> Result<crate::image_layout::ImageLayout> {
        let layout = self.image_model_layout(model_id)?;
        let role = crate::image_layout::normalize_part_role(role).unwrap_or(role);
        let family = if role == crate::image_layout::PROJECTOR_ROLE {
            crate::image_layout::projector_family_of(&self.paths, model_id)?
        } else {
            layout.family.as_str()
        };
        if !crate::image_layout::companion_allowed(family, role, repo, file) {
            return Err(crate::error::Error::msg(
                "that file is not a matching image part",
            ));
        }
        let dest = crate::image_layout::companion_dest(&self.paths, model_id, file);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let url = crate::image_layout::companion_url(repo, file);
        let role = crate::image_layout::normalize_part_role(role)?;
        let option = layout
            .parts
            .iter()
            .find(|part| part.role == role)
            .and_then(|part| {
                part.options
                    .iter()
                    .find(|option| option.repo == repo && option.file == file)
                    .or_else(|| part.options.first())
            });
        let name = option
            .map(|option| option.label.clone())
            .unwrap_or_else(|| file.to_string());
        let total = option.map(|option| option.size_bytes).unwrap_or(0);
        let id = format!("image-part|{model_id}|{role}");
        crate::download::run_file_download(
            &self.paths,
            self.downloader.as_ref(),
            &id,
            &name,
            &url,
            &dest,
            total,
        )?;
        crate::image_layout::remember_part(&self.paths, model_id, role, &dest)?;
        self.image_model_layout(model_id)
    }

    pub fn generate_audio(&self, request: MediaRequest) -> Result<MediaResult> {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        let log = crate::logging::Operation::start(&self.paths, "model", "audio", Some(&request));
        let result = self.generate_audio_inner(request);
        log.finish(&result);
        result
    }

    fn generate_audio_inner(&self, request: MediaRequest) -> Result<MediaResult> {
        self.paths.ensure_layout()?;
        let model_id = match request.model_id {
            Some(id) => id,
            None => {
                let saved = self.settings()?;
                if saved.cleared("audio") {
                    return Err(crate::error::Error::msg(NO_MODEL_CHOSEN));
                }
                let chosen = saved.audio_model_id;
                let usable = !chosen.trim().is_empty()
                    && self
                        .usable_model(&chosen)
                        .is_ok_and(|model| model.format == ModelFormat::Audio);
                if usable {
                    chosen
                } else {
                    self.default_media_model(self.default_audio_model()?, MOCK_AUDIO_MODEL_ID)?
                }
            }
        };
        if crate::providers::is_external(&model_id) {
            return self.external_audio(&model_id, &request.prompt);
        }
        let kind = crate::network::JobKind::Audio;
        if self.runs_directly(kind, Some(&model_id)) {
            return self.remote_audio(&model_id, &request.prompt);
        }
        if let Some(result) = self.routed_audio(&model_id, &request.prompt) {
            return result;
        }
        let model_id = self.here_instead(kind, &model_id)?;
        let generate = GenerateRequest {
            prompt: request.prompt.clone(),
            model_id: Some(model_id),
            image_path: None,
        };
        let (runner, model, settings, device) = self.generation_target(&generate)?;
        let _permit = self.schedule_other(&model, &settings)?;
        if is_mock_model(&model.id) {
            return mock::generate_audio(&self.paths, &request.prompt, device);
        }
        let cancel = crate::model_runtime::MediaCancel::new(&self.paths, Some(&_permit));
        let processes = crate::model_runtime::Cancellable {
            inner: self.processes.as_ref(),
            cancel: &cancel,
        };
        generate_audio(
            &self.paths,
            &runner,
            &model,
            &processes,
            &request.prompt,
            &settings,
            device,
        )
    }

    pub fn attach_file(&self, path: &str) -> Result<AttachedFile> {
        attach_file(&self.paths, std::path::Path::new(path))
    }

    pub fn attach_bytes(&self, name: &str, data: &[u8]) -> Result<AttachedFile> {
        attach_bytes(&self.paths, name, data)
    }

    fn schedule_other(
        &self,
        model: &InstalledModel,
        settings: &Settings,
    ) -> Result<crate::scheduler::Permit> {
        let image = crate::image_job::in_session(&self.paths);
        let bytes = if crate::scheduler::enabled() && !is_mock_model(&model.id) {
            crate::context_limit::text_bytes(
                crate::resources::chat_model_bytes(model),
                if crate::model_runtime::sees_images(model) {
                    settings.context_length
                } else {
                    0
                },
            )
        } else {
            0
        };
        let result = self.schedule_model(
            model,
            bytes,
            crate::scheduler::Kind::Other,
            settings,
            &|| image && crate::image_job::check_stopped(&self.paths).is_err(),
            &mut |reason| {
                if image {
                    crate::image_job::set_waiting(&self.paths, Some(reason));
                }
                Ok(())
            },
        );
        if image {
            crate::image_job::set_waiting(&self.paths, None);
        }
        if image {
            crate::image_job::check_stopped(&self.paths)?;
        }
        result
    }

    fn schedule_speech(&self, settings: &Settings) -> Result<crate::scheduler::Permit> {
        // Automatic recognition can fall back to the local model and projector.
        let bytes = if settings.speech_engine == "os" {
            crate::resources::GIB / 8
        } else {
            crate::resources::GIB
        };
        self.schedule_job(
            crate::scheduler::Job::new("speech", bytes, crate::scheduler::Kind::Other),
            settings,
            &|| false,
            &mut |_| Ok(()),
        )
    }

    pub fn transcribe(&self, path: &str) -> Result<SpeechResult> {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        let log = crate::logging::Operation::start(&self.paths, "model", "transcribe", Some(path));
        let result = self.transcribe_inner(path);
        log.finish(&result);
        result
    }

    fn transcribe_inner(&self, path: &str) -> Result<SpeechResult> {
        let clip = std::path::Path::new(path);
        if let Some(result) =
            self.routed_speech(&|| crate::network::jobs::JobFile::read(clip), clip)
        {
            return result;
        }
        let settings = self.settings()?;
        let _permit = self.schedule_speech(&settings)?;
        let cancel = crate::model_runtime::MediaCancel::new(&self.paths, Some(&_permit));
        let processes = crate::model_runtime::Cancellable {
            inner: self.processes.as_ref(),
            cancel: &cancel,
        };
        crate::speech::transcribe_with(
            &self.paths,
            &processes,
            std::path::Path::new(path),
            &settings.speech_engine,
            crate::settings::speech_language(&settings),
            crate::speech::os_speech_available(),
        )
    }

    pub fn transcribe_recording(&self, data: &[u8]) -> Result<SpeechResult> {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        let log = crate::logging::Operation::start(
            &self.paths,
            "model",
            "transcribe_recording",
            Some(data.len()),
        );
        let result = self.transcribe_recording_inner(data);
        log.finish(&result);
        result
    }

    fn transcribe_recording_inner(&self, data: &[u8]) -> Result<SpeechResult> {
        let recording = self.paths.outputs_dir().join("speech-recording.wav");
        let file = || {
            if data.len() < 44 || !data.starts_with(b"RIFF") {
                return Err(crate::error::Error::msg("the recording is not WAV audio"));
            }
            Ok(crate::network::jobs::JobFile::from_bytes("wav", data))
        };
        if let Some(result) = self.routed_speech(&file, &recording) {
            return result;
        }
        let settings = self.settings()?;
        let _permit = self.schedule_speech(&settings)?;
        let cancel = crate::model_runtime::MediaCancel::new(&self.paths, Some(&_permit));
        let processes = crate::model_runtime::Cancellable {
            inner: self.processes.as_ref(),
            cancel: &cancel,
        };
        crate::speech::transcribe_recording(
            &self.paths,
            &processes,
            data,
            &settings.speech_engine,
            crate::settings::speech_language(&settings),
        )
    }

    pub fn speech_plan(&self) -> Result<crate::speech::SpeechPlan> {
        let settings = self.settings()?;
        let os = crate::speech::os_hears(
            crate::speech::os_speech_available(),
            cfg!(windows),
            crate::settings::speech_language(&settings),
        );
        let mut plan = crate::speech::plan(&self.paths, &settings.speech_engine, os);
        if crate::speech::uses_mlx(
            &self.paths,
            cfg!(all(target_os = "macos", target_arch = "aarch64")),
        ) {
            plan = crate::speech::mlx_plan(plan);
        }
        if crate::network::routes::available_model(
            &self.paths,
            crate::network::JobKind::Speech,
            None,
        )
        .is_some()
        {
            plan.engine = "remote".into();
            plan.needs_download = false;
        }
        Ok(plan)
    }

    pub fn install_speech_model(&self) -> Result<crate::speech::SpeechPlan> {
        self.install_speech_for(self.hardware().apple_silicon)?;
        self.speech_plan()
    }

    pub fn list_profiles(&self) -> Result<Vec<Profile>> {
        crate::helper::visible_profiles(&self.paths)
    }

    pub fn save_profile(&self, mut draft: ProfileDraft) -> Result<Profile> {
        if let Some(setup_id) = draft
            .model_setup_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
        {
            setup_by_id(&self.paths, setup_id)?;
        } else {
            draft.model_setup_id = None;
        }
        crate::profiles::save_checked(&self.paths, draft, &self.safety)
    }

    pub fn set_profile_avatar(&self, profile_id: &str, path: &str) -> Result<Profile> {
        crate::profiles::avatar_checked(
            &self.paths,
            profile_id,
            std::path::Path::new(path),
            &self.safety,
        )
    }

    pub fn set_profile_avatar_from_gallery(
        &self,
        profile_id: &str,
        gallery_id: &str,
    ) -> Result<Profile> {
        crate::profiles::set_avatar_from_gallery(&self.paths, profile_id, gallery_id)
    }

    pub fn link_profile_setup(&self, profile_id: &str, setup_id: Option<&str>) -> Result<Profile> {
        if let Some(setup_id) = setup_id.map(str::trim).filter(|id| !id.is_empty()) {
            setup_by_id(&self.paths, setup_id)?;
            crate::profiles::link_checked(&self.paths, profile_id, Some(setup_id), &self.safety)
        } else {
            crate::profiles::link_checked(&self.paths, profile_id, None, &self.safety)
        }
    }

    pub fn list_setups(&self) -> Result<Vec<ModelSetup>> {
        list_setups(&self.paths)
    }

    pub fn model_thinking(&self, model_id: &str) -> Result<crate::thinking::ModelThinking> {
        let model = self.usable_model(model_id)?;
        let key = if crate::providers::is_external(model_id) {
            None
        } else if crate::network::is_remote(model_id) {
            crate::network::remote_thinking(&self.paths, model_id)
        } else {
            crate::thinking::model_key(&model)
        };
        Ok(crate::thinking::ModelThinking {
            model_id: model_id.into(),
            supported: key.is_some(),
            enabled: key.is_some() && crate::thinking::saved(&self.paths, model_id),
        })
    }

    pub fn set_model_thinking(
        &self,
        model_id: &str,
        enabled: bool,
    ) -> Result<crate::thinking::ModelThinking> {
        let mut state = self.model_thinking(model_id)?;
        if !state.supported {
            return Err(crate::error::Error::msg(
                "this model cannot turn thinking on or off",
            ));
        }
        crate::thinking::save(&self.paths, model_id, enabled)?;
        state.enabled = enabled;
        Ok(state)
    }

    pub fn model_context_limit(
        &self,
        model_id: &str,
    ) -> Result<crate::context_limit::ModelContextLimit> {
        if crate::providers::is_external(model_id) {
            return crate::providers::context_limit(&self.paths, model_id);
        }
        if crate::network::is_remote(model_id) {
            return crate::network::remote_limit(&self.paths, model_id);
        }
        let mut limit = crate::context_limit::model_context_limit(&self.paths, model_id)?;
        if let Some(value) = limit.context_limit {
            let model = model_file(&self.paths, model_id)?;
            let mut settings = self.settings()?;
            self.apply_setup_gpu(&mut settings, &model)?;
            limit.recommended_context =
                Some(self.working_context(&settings, &self.hardware(), &model, value));
        }
        Ok(limit)
    }

    pub fn save_setup(&self, draft: ModelSetupDraft) -> Result<ModelSetup> {
        let model_id = draft.model_id.trim();
        let model = list_models(&self.paths)?
            .into_iter()
            .chain(crate::network::remote_statuses(&self.paths))
            .chain(crate::providers::statuses(&self.paths))
            .find(|item| item.spec.id == model_id)
            .ok_or_else(|| {
                crate::error::Error::msg(format!("model {model_id} is not installed"))
            })?;
        if model.spec.format == ModelFormat::Audio {
            return Err(crate::error::Error::msg(
                "a model setup needs a conversation, image, or embedding model",
            ));
        }
        let mut draft = draft;
        if crate::providers::is_external(&model.spec.id)
            && draft.id.as_deref().unwrap_or("").is_empty()
        {
            draft.max_tokens = draft.max_tokens.or(Some(crate::providers::DEFAULT_TOKENS));
            if draft.context_length.unwrap_or(0) == 0 {
                draft.context_length =
                    crate::providers::context_limit(&self.paths, &model.spec.id)?
                        .recommended_context;
            }
        }
        if self.hardware().gpus.len() < 2 {
            draft.gpu_id = Some(String::new());
        }
        if model.spec.format.is_text() {
            if let Some(max) = self
                .model_context_limit(&model.spec.id)
                .ok()
                .and_then(|limit| limit.context_limit)
            {
                draft.context_length = draft.context_length.map(|value| value.min(max.max(1)));
            }
        }
        save_setup(&self.paths, draft)
    }

    pub fn copy_setup(&self, id: &str) -> Result<ModelSetup> {
        copy_setup(&self.paths, id)
    }

    pub fn delete_setup(&self, id: &str) -> Result<()> {
        delete_setup(&self.paths, id)
    }

    pub fn copy_profile(&self, id: &str) -> Result<Profile> {
        crate::profiles::copy_checked(&self.paths, id, &self.safety)
    }

    pub fn delete_profile(&self, id: &str) -> Result<()> {
        let profile = profile_by_id(&self.paths, id)?;
        if profile.hidden {
            return Err(crate::error::Error::msg(
                "the helper profile cannot be deleted",
            ));
        }
        if let Some(bank_id) = profile
            .memory_bank_id
            .as_deref()
            .filter(|bank| !bank.is_empty())
        {
            let shared = crate::profiles::list_profiles(&self.paths)?
                .iter()
                .any(|other| other.id != id && other.memory_bank_id.as_deref() == Some(bank_id));
            if !shared {
                crate::banks::delete_bank(&self.paths, bank_id)?;
            }
        }
        for memory in crate::store::list_memories(&self.paths, None, Some(id))? {
            crate::memory::delete_memory(&self.paths, &memory.id)?;
        }
        crate::profiles::delete_profile(&self.paths, id)
    }

    fn require_writable_chat(&self, chat_id: &str) -> Result<()> {
        let chat = chat_by_id(&self.paths, chat_id)?;
        if chat.helper {
            return Ok(());
        }
        let settings = self.settings()?;
        let checker = self.safety.for_settings(&settings);
        for id in chat
            .user_profile_ids
            .iter()
            .chain(chat.ai_profile_ids.iter())
        {
            let profile = profile_by_id(&self.paths, id).map_err(|_| {
                crate::error::Error::msg("this chat is read-only because a profile was deleted")
            })?;
            checker.check_character(&profile.traits.age, &settings)?;
        }
        Ok(())
    }

    pub fn list_memories(&self, chat_id: &str) -> Result<Vec<Memory>> {
        let chat = chat_by_id(&self.paths, chat_id)?;
        if chat.helper {
            return Ok(Vec::new());
        }
        if let Some(persona) = chat.ai_profile_ids.first() {
            if profile_by_id(&self.paths, persona).is_ok() {
                let banked = crate::banks::memories_for_profile(&self.paths, persona)?;
                if !banked.is_empty() {
                    return Ok(banked);
                }
            }
        }
        let persona = chat.ai_profile_ids.first().cloned();
        memory::list_for_chat(&self.paths, chat_id, persona.as_deref())
    }

    pub fn list_memory_banks(&self) -> Result<Vec<crate::banks::MemoryBank>> {
        Ok(crate::banks::list_banks(&self.paths)?
            .into_iter()
            .filter(|bank| bank.id != crate::helper::HELPER_BANK_ID)
            .collect())
    }

    pub fn create_memory_bank(&self, name: &str) -> Result<crate::banks::MemoryBank> {
        crate::banks::create_bank(&self.paths, name)
    }

    pub fn rename_memory_bank(&self, id: &str, name: &str) -> Result<crate::banks::MemoryBank> {
        crate::banks::rename_bank(&self.paths, id, name)
    }

    pub fn delete_memory_bank(&self, id: &str) -> Result<()> {
        crate::banks::delete_bank(&self.paths, id)
    }

    pub fn copy_memory_bank(&self, id: &str) -> Result<crate::banks::MemoryBank> {
        crate::banks::copy_bank(&self.paths, id)
    }

    pub fn set_profile_bank(&self, profile_id: &str, bank_id: Option<&str>) -> Result<Profile> {
        crate::banks::set_profile_bank(&self.paths, profile_id, bank_id)
    }

    pub fn list_bank_memories(&self, bank_id: &str) -> Result<Vec<Memory>> {
        visible_bank(bank_id)?;
        crate::banks::list_bank_memories(&self.paths, bank_id)
    }

    pub fn save_bank_memory(&self, bank_id: &str, draft: MemoryDraft) -> Result<Memory> {
        visible_bank(bank_id)?;
        if let Some(id) = draft.id.as_deref() {
            visible_memory(&self.paths, id)?;
        }
        self.ensure_memory_embedding()?;
        crate::banks::save_bank_memory(&self.paths, bank_id, draft)
    }

    pub fn list_bank_summaries(&self, bank_id: &str) -> Result<Vec<crate::banks::BankSummary>> {
        visible_bank(bank_id)?;
        crate::banks::list_bank_summaries(&self.paths, bank_id)
    }

    pub fn save_bank_summary(
        &self,
        bank_id: &str,
        id: Option<&str>,
        text: &str,
    ) -> Result<crate::banks::BankSummary> {
        visible_bank(bank_id)?;
        crate::banks::save_bank_summary(&self.paths, bank_id, id, text)
    }

    pub fn delete_bank_summary(&self, id: &str) -> Result<()> {
        crate::banks::delete_bank_summary(&self.paths, id)
    }

    pub fn save_memory(&self, draft: MemoryDraft) -> Result<Memory> {
        if draft.persona_id.as_deref() == Some(crate::helper::HELPER_PERSONA_ID)
            || draft.chat_id.as_deref() == Some(crate::helper::HELPER_CHAT_ID)
        {
            return Err(crate::error::Error::msg("the helper memory is hidden"));
        }
        if let Some(id) = draft.id.as_deref() {
            visible_memory(&self.paths, id)?;
        }
        self.ensure_memory_embedding()?;
        memory::save_memory(&self.paths, draft)
    }

    pub fn delete_memory(&self, id: &str) -> Result<()> {
        visible_memory(&self.paths, id)?;
        memory::delete_memory(&self.paths, id)
    }

    pub fn mark_memory_persona(&self, id: &str, persona_id: &str) -> Result<Memory> {
        visible_memory(&self.paths, id)?;
        if persona_id == crate::helper::HELPER_PERSONA_ID {
            return Err(crate::error::Error::msg("the helper memory is hidden"));
        }
        memory::mark_persona_scope(&self.paths, id, persona_id)
    }

    pub fn search_history(
        &self,
        chat_id: Option<&str>,
        query: &str,
    ) -> Result<Vec<crate::store::StoredMessage>> {
        search::search_history(&self.paths, chat_id, query)
    }

    pub fn recommend_embedding_models(&self) -> Vec<EmbeddingRecommendation> {
        recommend_embedding_models(&self.hardware())
    }

    pub fn embedding_change_warning(&self, model_id: &str) -> Result<Option<String>> {
        embed::ensure_embedding_model(&self.paths, model_id)
    }

    pub fn reindex_embeddings(&self, model_id: Option<&str>) -> Result<usize> {
        let _background =
            crate::scheduler::enabled().then(crate::scheduler::BackgroundScope::enter);
        let mock = self.mocks_active()?;
        let saved = self.settings()?;
        if saved.cleared("embedding") {
            return Err(crate::error::Error::msg(NO_MODEL_CHOSEN));
        }
        let chosen = saved.embedding_model_id;
        let remote = crate::network::is_remote(&chosen) || crate::providers::is_external(&chosen);
        let routed = crate::network::routes::available_model(
            &self.paths,
            crate::network::JobKind::Embedding,
            Some(&chosen),
        )
        .is_some();
        if remote || routed || (!mock && model_id != Some(embed::MOCK_EMBED_MODEL_ID)) {
            crate::embed_runtime::ensure_memory_embedding(&self.paths, self.downloader.as_ref())?;
            if let Some(embedder) = crate::embed_runtime::memory_embedder(&self.paths)? {
                let mut texts = Vec::new();
                for memory in crate::store::list_memories(&self.paths, None, None)? {
                    texts.push(("memory".into(), memory.id, memory.text));
                }
                for chat in list_chats(&self.paths)? {
                    for message in chat.messages {
                        texts.push(("message".into(), message.id, message.text));
                    }
                }
                let result = embed::reindex(&self.paths, embedder.as_ref(), &texts);
                crate::embed_runtime::record_reindex(
                    &self.paths,
                    result
                        .as_ref()
                        .map(|_| ())
                        .map_err(|err| crate::error::Error::msg(err.to_string())),
                )?;
                return result;
            }
            if remote {
                let id = self.settings()?.embedding_model_id;
                return Err(crate::network::remote_unavailable(&self.paths, &id));
            }
        }
        let embedder = embed::embedder_for(model_id, mock || model_id.is_none())?;
        if let Some(warning) = embed::ensure_embedding_model(&self.paths, &embedder.model_id)? {
            let _ = warning;
        }
        let mut texts = Vec::new();
        for memory in crate::store::list_memories(&self.paths, None, None)? {
            texts.push(("memory".into(), memory.id, memory.text));
        }
        for chat in list_chats(&self.paths)? {
            for message in chat.messages {
                texts.push(("message".into(), message.id, message.text));
            }
        }
        embed::reindex(&self.paths, &embedder, &texts)
    }

    pub fn list_chats(&self) -> Result<Vec<Chat>> {
        crate::helper::ordered_chats(&self.paths)
    }

    pub fn chat(&self, id: &str) -> Result<Chat> {
        chat_by_id(&self.paths, id)
    }

    pub fn start_chat(&self, user_id: &str, ai_id: &str) -> Result<Chat> {
        self.start_group(user_id, ai_id, &[])
    }

    pub fn start_group(&self, user: &str, ai: &str, others: &[String]) -> Result<Chat> {
        crate::chats::start_checked(&self.paths, user, ai, others, &self.safety)
    }

    pub fn rename_chat(&self, id: &str, name: &str) -> Result<Chat> {
        rename_chat(&self.paths, id, name)
    }

    pub fn delete_chat(&self, id: &str, delete_memories: bool) -> Result<()> {
        crate::chats::delete_chat(&self.paths, id, delete_memories)?;
        let mut settings = self.settings()?;
        if settings.last_chat_id.as_deref() == Some(id) {
            settings.last_chat_id = None;
            settings.save(&self.paths)?;
        }
        Ok(())
    }

    pub fn send_chat(&self, chat_id: &str, text: &str) -> Result<Chat> {
        self.send_chat_stream(chat_id, text, |_| Ok(()))
    }

    pub fn send_chat_stream<F>(&self, chat_id: &str, text: &str, on_chunk: F) -> Result<Chat>
    where
        F: FnMut(&str) -> Result<()>,
    {
        self.send_chat_stream_status(chat_id, text, on_chunk, |_| Ok(()))
    }

    pub fn send_chat_stream_status<F, S>(
        &self,
        chat_id: &str,
        text: &str,
        on_chunk: F,
        on_status: S,
    ) -> Result<Chat>
    where
        F: FnMut(&str) -> Result<()>,
        S: FnMut(&str) -> Result<()>,
    {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        self.require_writable_chat(chat_id)?;
        let chat = chat_by_id(&self.paths, chat_id)?;
        let user_id = chat
            .user_profile_ids
            .first()
            .ok_or_else(|| crate::error::Error::msg("chat has no user profile"))?;
        let user = profile_by_id(&self.paths, user_id)?;
        append_message(&self.paths, chat_id, "user", &user.id, text)?;
        self.reply_chat_stream(chat_id, on_chunk, on_status)
    }

    pub fn reply_chat(&self, chat_id: &str) -> Result<Chat> {
        self.reply_chat_now(chat_id, |_| Ok(()))
    }

    pub fn reply_chat_now<F>(&self, chat_id: &str, on_chunk: F) -> Result<Chat>
    where
        F: FnMut(&str) -> Result<()>,
    {
        self.reply_chat_now_status(chat_id, on_chunk, |_| Ok(()))
    }

    pub fn reply_chat_now_status<F, S>(
        &self,
        chat_id: &str,
        on_chunk: F,
        on_status: S,
    ) -> Result<Chat>
    where
        F: FnMut(&str) -> Result<()>,
        S: FnMut(&str) -> Result<()>,
    {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        self.reply_chat_stream(chat_id, on_chunk, on_status)
    }

    pub fn save_chat_conversation(
        &self,
        chat_id: &str,
        conversation_style: Option<String>,
        scene_descriptions: Option<bool>,
        media_frequency: Option<String>,
    ) -> Result<Chat> {
        self.require_writable_chat(chat_id)?;
        save_chat_conversation(
            &self.paths,
            chat_id,
            conversation_style,
            scene_descriptions,
            media_frequency,
        )
    }

    pub fn resolved_conversation(&self, chat_id: &str) -> Result<ResolvedConversation> {
        let chat = chat_by_id(&self.paths, chat_id)?;
        let settings = self.settings()?;
        let persona = crate::chats::next_character(&self.paths, &chat)
            .ok()
            .and_then(|id| profile_by_id(&self.paths, &id).ok());
        resolve_conversation(
            &ConversationLayer {
                style: Some(settings.conversation_style),
                scene_descriptions: Some(settings.scene_descriptions),
                media_frequency: Some(settings.media_frequency),
            },
            &ConversationLayer {
                style: persona
                    .as_ref()
                    .and_then(|item| item.conversation_style.clone()),
                scene_descriptions: persona.as_ref().and_then(|item| item.scene_descriptions),
                media_frequency: persona
                    .as_ref()
                    .and_then(|item| item.media_frequency.clone()),
            },
            &ConversationLayer {
                style: chat.conversation_style,
                scene_descriptions: chat.scene_descriptions,
                media_frequency: chat.media_frequency,
            },
        )
    }

    pub fn accept_chat_image(&self, chat_id: &str, message_id: &str) -> Result<Chat> {
        self.require_writable_chat(chat_id)?;
        accept_chat_image(&self.paths, chat_id, message_id)
    }

    pub fn preview_chat_image(&self, chat_id: &str) -> Result<String> {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        self.require_writable_chat(chat_id)?;
        let chat = chat_by_id(&self.paths, chat_id)?;
        let ai = self.image_character(&chat)?;
        let scene = chat_scene_prompt(&chat.messages);
        Ok(self.image_subprompt(&scene, &ai))
    }

    fn image_character(&self, chat: &Chat) -> Result<Profile> {
        let last = chat.messages.iter().rev().find(|m| !m.hidden);
        let id = match last {
            Some(m) if chat.ai_profile_ids.contains(&m.speaker_id) => m.speaker_id.clone(),
            _ => crate::chats::next_character(&self.paths, chat)?,
        };
        profile_by_id(&self.paths, &id)
    }

    fn scene_age(&self, chat: &Chat, primary: &Profile, scene: &str) -> Result<String> {
        let others = chat
            .ai_profile_ids
            .iter()
            .chain(&chat.user_profile_ids)
            .filter(|id| **id != primary.id)
            .map(|id| profile_by_id(&self.paths, id))
            .collect::<Result<Vec<_>>>()?;
        Ok(self
            .safety
            .for_settings(&self.settings()?)
            .scene_age(primary, &others, scene))
    }

    pub fn request_chat_image(&self, chat_id: &str) -> Result<Chat> {
        self.request_chat_image_with_prompt(chat_id, None)
    }

    pub fn request_chat_image_with_prompt(
        &self,
        chat_id: &str,
        prompt: Option<&str>,
    ) -> Result<Chat> {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        self.require_writable_chat(chat_id)?;
        let _foreground = crate::scheduler::ForegroundScope::enter();
        self.paths.ensure_layout()?;
        let _session = crate::image_job::ImageSession::begin(&self.paths)?;
        crate::image_job::set_source(&self.paths, "chat", Some(chat_id));
        let chat = chat_by_id(&self.paths, chat_id)?;
        let user_id = chat
            .user_profile_ids
            .first()
            .ok_or_else(|| crate::error::Error::msg("chat has no user profile"))?;
        let user = profile_by_id(&self.paths, user_id)?;
        let ai = self.image_character(&chat)?;
        let ai_id = &ai.id;
        append_rich_message(
            &self.paths,
            chat_id,
            ChatMessage {
                role: "user".into(),
                speaker_id: user.id,
                text: IMAGE_BUTTON_INSTRUCTION.into(),
                hidden: true,
                ..ChatMessage::default()
            },
        )?;
        let (request, layout) = match prompt.map(str::trim).filter(|p| !p.is_empty()) {
            Some(edited) => self.scene_parts(&chat_scene_prompt(&chat.messages), edited, &ai),
            None => self.chat_moment_parts(&chat.messages, &ai, None),
        };
        crate::image_job::check_stopped(&self.paths)?;
        let age = self.scene_age(&chat, &ai, &request.prompt)?;
        self.check_safety(
            SafetyMedia::Image,
            SafetyDepth::Screening,
            &self.settings()?,
            &request,
            Some(&age),
        )?;
        let image = self.generate_subject_image(request, Subject::profile(&age, &layout))?;
        let updated = append_rich_message(
            &self.paths,
            chat_id,
            ChatMessage {
                role: "assistant".into(),
                speaker_id: ai_id.clone(),
                text: String::new(),
                image_path: Some(image.path.to_string_lossy().into()),
                media_source: Some("button".into()),
                ..ChatMessage::default()
            },
        )?;
        gallery::record_chat_image(&self.paths, &updated, &image)?;
        Ok(updated)
    }

    pub fn list_gallery(&self, profile_id: &str) -> Result<Vec<GalleryRecord>> {
        crate::profiles::migrate_reference_order(&self.paths)?;
        gallery::list_gallery(&self.paths, profile_id)
    }

    pub fn upload_gallery_image(
        &self,
        profile_id: &str,
        name: &str,
        data: &[u8],
    ) -> Result<GalleryRecord> {
        crate::references::upload(&self.paths, profile_id, name, data)
    }

    pub fn set_gallery_references(&self, profile_id: &str, ids: &[String]) -> Result<Profile> {
        crate::references::set_references(&self.paths, profile_id, ids)
    }

    pub fn image_reference_reports(
        &self,
    ) -> Result<std::collections::HashMap<String, crate::references::ReferenceReport>> {
        crate::references::reports(&self.paths, None)
    }

    pub fn delete_gallery_item(&self, id: &str) -> Result<()> {
        gallery::delete_gallery_item(&self.paths, id)
    }

    /// `prompt` goes to the image model. `user_prompt` is the typed part, kept on the record.
    pub fn generate_gallery_image(
        &self,
        profile_id: &str,
        prompt: &str,
        user_prompt: &str,
        image_path: Option<&str>,
    ) -> Result<GalleryRecord> {
        let mut made =
            self.generate_gallery_images(profile_id, prompt, user_prompt, image_path, 1)?;
        Ok(made.remove(0))
    }

    /// Adds each of `count` images to the gallery as it finishes. A stop or failure keeps those images.
    pub fn generate_gallery_images(
        &self,
        profile_id: &str,
        prompt: &str,
        user_prompt: &str,
        image_path: Option<&str>,
        count: u32,
    ) -> Result<Vec<GalleryRecord>> {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        let count = crate::media::check_image_count(count)?;
        let profile = profile_by_id(&self.paths, profile_id)?;
        let user_prompt = user_prompt.trim();
        if user_prompt.is_empty() {
            return Err(crate::error::Error::msg("prompt is empty"));
        }
        // The caller may still send a viewed image. New pictures use only the photos chosen on the profile.
        let _ = image_path;
        let _foreground = crate::scheduler::ForegroundScope::enter();
        let _session = crate::image_job::ImageSession::begin(&self.paths)?;
        crate::image_job::set_source(&self.paths, "gallery", None);
        crate::image_job::set_count(&self.paths, 1, count);
        crate::profiles::migrate_reference_order(&self.paths)?;
        let profile = profile_by_id(&self.paths, &profile.id)?;
        let references = crate::references::photos(&self.paths, &profile)?;
        let base = references.first().map(|photo| photo.path.clone());
        // Older callers sent labeled profile facts here. The appearance now comes from the profile.
        let _ = prompt;
        let (body, layout) =
            gallery_image_parts_with(user_prompt, &profile, &self.settings()?.image_prompts);
        let (request, layout) = self.styled_image_parts(
            MediaRequest {
                prompt: body,
                model_id: None,
                persona_reference: base.is_some(),
                image_path: base,
                strength: None,
                negative: None,
                references,
            },
            layout,
            &profile,
        );
        self.check_safety(
            SafetyMedia::Image,
            SafetyDepth::Screening,
            &self.settings()?,
            &request,
            Some(&profile.traits.age),
        )?;
        let mut records = Vec::new();
        self.generate_images(
            request,
            None,
            Subject::profile(&profile.traits.age, &layout),
            count,
            &mut |image| {
                records.push(gallery::record_profile_image(
                    &self.paths,
                    &profile.id,
                    image,
                    user_prompt,
                )?);
                Ok(())
            },
        )
        .inspect_err(|error| {
            let model_id = self
                .settings()
                .ok()
                .map(|settings| settings.image_generation_model_id)
                .filter(|id| !id.trim().is_empty());
            crate::helper_memory::model_failed(
                &self.paths,
                model_id.as_deref().unwrap_or(IMAGE_MODEL_ID),
                error,
            );
        })?;
        Ok(records)
    }

    pub fn edit_message(&self, chat_id: &str, message_id: &str, text: &str) -> Result<Chat> {
        self.require_writable_chat(chat_id)?;
        edit_message(&self.paths, chat_id, message_id, text)
    }

    pub fn rollback_chat(&self, chat_id: &str, message_id: &str) -> Result<Chat> {
        self.require_writable_chat(chat_id)?;
        rollback_chat(&self.paths, chat_id, message_id)
    }

    pub fn branch_chat(&self, chat_id: &str, message_id: &str) -> Result<Chat> {
        self.require_writable_chat(chat_id)?;
        branch_chat(&self.paths, chat_id, message_id)
    }

    pub fn regenerate_chat(&self, chat_id: &str, message_id: Option<&str>) -> Result<Chat> {
        self.regenerate_chat_stream(chat_id, message_id, |_| Ok(()))
    }

    pub fn regenerate_chat_stream<F>(
        &self,
        chat_id: &str,
        message_id: Option<&str>,
        on_chunk: F,
    ) -> Result<Chat>
    where
        F: FnMut(&str) -> Result<()>,
    {
        self.regenerate_chat_stream_status(chat_id, message_id, on_chunk, |_| Ok(()))
    }

    pub fn regenerate_chat_stream_status<F, S>(
        &self,
        chat_id: &str,
        message_id: Option<&str>,
        on_chunk: F,
        on_status: S,
    ) -> Result<Chat>
    where
        F: FnMut(&str) -> Result<()>,
        S: FnMut(&str) -> Result<()>,
    {
        let _turn = crate::generation_queue::Turn::enter(&self.paths);
        self.require_writable_chat(chat_id)?;
        prepare_regenerate(&self.paths, chat_id, message_id)?;
        self.reply_chat_stream(chat_id, on_chunk, on_status)
    }

    fn reply_chat_stream<F, S>(&self, chat_id: &str, mut on_chunk: F, on_status: S) -> Result<Chat>
    where
        F: FnMut(&str) -> Result<()>,
        S: FnMut(&str) -> Result<()>,
    {
        let _foreground = crate::scheduler::ForegroundScope::enter();
        let _chat_status = crate::scheduler::ChatStatusScope::enter();
        let chat = chat_by_id(&self.paths, chat_id)?;
        if chat.helper {
            return crate::helper::reply(self, chat_id, on_chunk, on_status);
        }
        self.require_writable_chat(chat_id)?;
        let user_id = chat
            .user_profile_ids
            .first()
            .ok_or_else(|| crate::error::Error::msg("chat has no user profile"))?;
        let ai_id = &crate::chats::next_character(&self.paths, &chat)?;
        let user = profile_by_id(&self.paths, user_id)?;
        let ai = profile_by_id(&self.paths, ai_id)?;
        let (model_id, settings, setup) = self.chat_model(&ai)?;
        let query = chat
            .messages
            .iter()
            .rev()
            .find(|message| message.role == "user" && !message.hidden)
            .map(|message| message.text.clone())
            .unwrap_or_default();
        self.ensure_memory_embedding()?;
        let mut resolved = self.resolved_conversation(chat_id)?;
        let override_style = [
            chat.conversation_style.as_deref(),
            ai.conversation_style.as_deref(),
        ]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|style| !style.is_empty());
        let response = response::choose(&self.paths, override_style)?;
        resolved.style = if response.split_messages {
            "short".into()
        } else {
            "long".into()
        };
        if response.format_id == response::SMS {
            resolved.scene_descriptions = false;
        }
        let mut reply_settings = settings.clone();
        reply_settings.max_tokens = response.token_allowance(settings.max_tokens);
        let assembled = assemble_prompt(
            &self.paths,
            &user,
            &ai,
            &chat.messages,
            setup.as_ref(),
            &query,
        )?;
        let mut history_stretch = None;
        if setup
            .as_ref()
            .map(|item| item.history_fallback)
            .unwrap_or(false)
            && context::tools_useful(&query, &assembled.memories)
        {
            if let Some((stretch, _)) = recover_history_detail(&self.paths, chat_id, &query)? {
                let adds_earlier_line = stretch.lines().any(|line| {
                    let rest = line
                        .split_once(": ")
                        .map(|(_, rest)| rest.trim())
                        .unwrap_or(line.trim());
                    !rest.is_empty() && !rest.eq_ignore_ascii_case(query.trim())
                });
                if adds_earlier_line {
                    history_stretch = Some(stretch);
                }
            }
        }
        let mut prompt =
            prompt_with_conversation(&assembled.prompt, &user, &ai, &chat.messages, &resolved);
        let old_instructions = conversation_instructions(&resolved);
        let old_style = old_instructions.lines().next().unwrap_or("");
        prompt = prompt.replacen(&format!("{old_style}\n"), &response.instructions(), 1);
        if let Some(stretch) = history_stretch.as_deref() {
            prompt = with_history_stretch(&prompt, stretch);
        }
        let mut turn = ReplyStream::new(&user, &ai);
        let mut turns = roleplay_messages(&prompt, &user, &ai, &chat.messages);
        if chat.ai_profile_ids.len() > 1 {
            let members = chat
                .ai_profile_ids
                .iter()
                .map(|id| profile_by_id(&self.paths, id))
                .collect::<Result<Vec<_>>>()?;
            let roster = members
                .iter()
                .map(|p| format!("{} (@{})", p.name, p.handle))
                .collect::<Vec<_>>()
                .join(", ");
            turns[0].content.push_str(&format!(
                "\nGroup chat with {} and {}. You are @{}. Only speak for yourself.",
                user.name, roster, ai.handle
            ));
            for (turn, message) in turns.iter_mut().skip(1).zip(
                chat.messages
                    .iter()
                    .filter(|m| !m.hidden && !m.text.trim().is_empty()),
            ) {
                if let Some(other) = members
                    .iter()
                    .find(|p| p.id == message.speaker_id && p.id != ai.id)
                {
                    turn.role = "user".into();
                    turn.content = format!("@{}: {}", other.handle, turn.content);
                }
            }
        }
        // Expand a small context in fixed steps so the prompt and the reply both fit.
        let prompt_chars: usize = turns.iter().map(|turn| turn.content.chars().count()).sum();
        let estimated_prompt = u32::try_from(prompt_chars / 3)
            .unwrap_or(u32::MAX)
            .saturating_add(128)
            .max(512);
        let required_context = reply_settings.max_tokens.saturating_add(estimated_prompt);
        while reply_settings.context_length < required_context {
            reply_settings.context_length =
                reply_settings.context_length.max(512).saturating_mul(2);
            if reply_settings.context_length == u32::MAX {
                break;
            }
        }
        if let Some(max) = self
            .model_context_limit(&model_id)
            .ok()
            .and_then(|limit| limit.context_limit)
        {
            reply_settings.context_length = reply_settings.context_length.min(max.max(1));
        }
        #[cfg(test)]
        tests::RECORDED_REPLIES.with(|recorded| {
            recorded.borrow_mut().push((
                prompt.clone(),
                reply_settings.max_tokens,
                reply_settings.context_length,
            ));
        });
        let mut result = self
            .generate_chat_status(
                GenerateRequest {
                    prompt: prompt.clone(),
                    model_id: Some(model_id.clone()),
                    image_path: None,
                },
                reply_settings.clone(),
                &turns,
                |chunk| {
                    let delta = turn.push(chunk);
                    if !delta.is_empty() {
                        on_chunk(delta.as_str())?;
                    }
                    if turn.ended() {
                        // Ending a chat turn is internal and must not cancel an unrelated image.
                        let _ = request_stop(&self.paths.generate_stop_path());
                    }
                    Ok(())
                },
                on_status,
            )
            .inspect_err(|error| {
                crate::helper_memory::model_failed(&self.paths, &model_id, error)
            })?;
        let delta = turn.finish();
        if !delta.is_empty() {
            on_chunk(delta.as_str())?;
        }
        if !turn.raw().is_empty() {
            result.text = turn.raw().to_string();
        }
        if assembled.tools_offered {
            if let Some(tool) = parse_tool_call(&result.text) {
                let found = run_history_tool(&self.paths, chat_id, &tool)?;
                if setup
                    .as_ref()
                    .map(|item| item.write_history_finds)
                    .unwrap_or(false)
                {
                    context::maybe_write_find(&self.paths, chat_id, &ai.id, true, &found)?;
                }
                let follow = format!("{}\nTOOL_RESULT\n{found}", prompt);
                result = self.generate_stream_with(
                    GenerateRequest {
                        prompt: follow,
                        model_id: Some(model_id.clone()),
                        image_path: None,
                    },
                    reply_settings.clone(),
                    |_| Ok(()),
                )?;
            }
        }
        let trimmed = trim_reply(&remove_think_blocks(&result.text), &user, &ai);
        let (reply_text, model_image) = take_image_request(&trimmed);
        let asked = pending_user_image_ask(&chat.messages);
        let (model_images, assistant_turns) = recent_model_media(&chat.messages);
        let allow_model =
            model_media_allowed(&resolved.media_frequency, model_images, assistant_turns);
        let image_prompt = if asked {
            Some(
                chat.messages
                    .iter()
                    .rev()
                    .find(|message| message.role == "user" && !message.hidden)
                    .map(|message| message.text.clone())
                    .unwrap_or_else(|| SCENE_IMAGE_PROMPT.into()),
            )
        } else if model_image.is_some() && allow_model {
            model_image.clone()
        } else {
            None
        };
        let media_source = if asked {
            Some("user".to_string())
        } else if image_prompt.is_some() {
            Some("model".to_string())
        } else {
            None
        };
        let image = if image_prompt.is_some() {
            let _session = crate::image_job::ImageSession::begin(&self.paths)?;
            crate::image_job::set_source(&self.paths, "chat", Some(chat_id));
            let mut moment_messages = chat.messages.clone();
            if !reply_text.trim().is_empty() {
                moment_messages.push(ChatMessage {
                    role: "assistant".into(),
                    text: reply_text.clone(),
                    ..ChatMessage::default()
                });
            }
            self.check_chat_image_ask(&ai, image_prompt.as_deref().unwrap_or_default())?;
            let (request, layout) =
                self.chat_moment_parts(&moment_messages, &ai, image_prompt.as_deref());
            crate::image_job::check_stopped(&self.paths)?;
            let age = self.scene_age(&chat, &ai, &request.prompt)?;
            self.check_safety(
                SafetyMedia::Image,
                SafetyDepth::Screening,
                &self.settings()?,
                &request,
                Some(&age),
            )?;
            Some(self.generate_subject_image(request, Subject::profile(&age, &layout))?)
        } else {
            None
        };
        let image_path = image
            .as_ref()
            .map(|image| image.path.to_string_lossy().into_owned());
        if reply_text.is_empty() && image_path.is_none() {
            return Ok(chat);
        }
        let parts = if resolved.style == "short" && !reply_text.is_empty() {
            split_short_replies(&reply_text)
        } else if reply_text.is_empty() {
            vec![String::new()]
        } else {
            vec![reply_text]
        };
        let last = parts.len().saturating_sub(1);
        for (index, part) in parts.into_iter().enumerate() {
            append_rich_message(
                &self.paths,
                chat_id,
                ChatMessage {
                    role: "assistant".into(),
                    speaker_id: ai.id.clone(),
                    text: part,
                    image_path: if index == last {
                        image_path.clone()
                    } else {
                        None
                    },
                    media_source: if index == last {
                        media_source.clone()
                    } else {
                        None
                    },
                    ..ChatMessage::default()
                },
            )?;
        }
        let updated = chat_by_id(&self.paths, chat_id)?;
        if let Some(image) = image.as_ref() {
            gallery::record_chat_image(&self.paths, &updated, image)?;
        }
        if let Some(setup) = setup.as_ref() {
            if crate::scheduler::enabled() {
                let user_id = updated
                    .messages
                    .iter()
                    .rev()
                    .find(|message| message.role == "user" && !message.hidden)
                    .map(|message| message.id.clone());
                let reply_id = updated
                    .messages
                    .iter()
                    .rev()
                    .find(|message| message.role == "assistant" && !message.hidden)
                    .map(|message| message.id.clone());
                let replies = updated
                    .messages
                    .iter()
                    .filter(|message| message.role == "assistant" && !message.hidden)
                    .count();
                crate::background::enqueue(
                    &self.paths,
                    crate::background::MemoryTask {
                        chat_id: chat_id.to_string(),
                        persona_id: ai.id.clone(),
                        model_id: model_id.clone(),
                        settings: settings.clone(),
                        setup: setup.clone(),
                        turns: vec![crate::background::Turn { user_id, reply_id }],
                        summary_sources: Vec::new(),
                        cleanup: replies > 0 && replies % 4 == 0,
                    },
                );
            } else {
                self.refresh_story_memory(chat_id, &ai.id, &model_id, &settings, setup)?;
            }
        }
        store_chat(self, chat_id)
    }

    fn refresh_story_memory(
        &self,
        chat_id: &str,
        persona_id: &str,
        model_id: &str,
        settings: &Settings,
        setup: &crate::setups::ModelSetup,
    ) -> Result<()> {
        let extract_model = setup
            .memory_model_id
            .clone()
            .unwrap_or_else(|| model_id.to_string());
        let before: Vec<String> = crate::store::list_summaries(&self.paths, chat_id)?
            .into_iter()
            .map(|summary| summary.id)
            .collect();
        if setup.summarization {
            let fold_model = model_id.to_string();
            fold_history(&self.paths, chat_id, setup, |prompt| {
                let result = self.generate_stream_with(
                    GenerateRequest {
                        prompt: prompt.to_string(),
                        model_id: Some(fold_model.clone()),
                        image_path: None,
                    },
                    settings.clone(),
                    |_| Ok(()),
                )?;
                Ok(result.text)
            })?;
        }
        if setup.memory_extraction {
            let summaries = crate::store::list_summaries(&self.paths, chat_id)?;
            for summary in summaries.iter().filter(|summary| {
                summary.level == 0 && !summary.stale && !before.iter().any(|id| id == &summary.id)
            }) {
                self.check_memory_messages(
                    chat_id,
                    persona_id,
                    &extract_model,
                    settings,
                    &summary.source_message_ids,
                )?;
            }
            let chat = chat_by_id(&self.paths, chat_id)?;
            let mut source_ids = Vec::new();
            let mut user_text = String::new();
            let mut reply_text = String::new();
            if let Some(reply) = chat
                .messages
                .iter()
                .rev()
                .find(|message| message.role == "assistant" && !message.hidden)
            {
                source_ids.push(reply.id.clone());
                reply_text = reply.text.clone();
            }
            if let Some(user) = chat
                .messages
                .iter()
                .rev()
                .find(|message| message.role == "user" && !message.hidden)
            {
                source_ids.push(user.id.clone());
                user_text = user.text.clone();
            }
            self.check_memory_turn(
                chat_id,
                persona_id,
                &extract_model,
                settings,
                &source_ids,
                &turn_blob(&user_text, &reply_text),
            )?;
            let replies = chat
                .messages
                .iter()
                .filter(|message| message.role == "assistant" && !message.hidden)
                .count();
            if replies > 0 && replies % 4 == 0 {
                self.cleanup_memories_with_model(chat_id, persona_id, &extract_model, settings)?;
                consolidate_memories(&self.paths, chat_id, persona_id)?;
            }
        }
        let _ = is_small_model(model_id, settings.context_length);
        Ok(())
    }

    pub(crate) fn run_combined_memory(
        &self,
        task: &mut crate::background::MemoryTask,
    ) -> Result<()> {
        let chat_id = task.chat_id.clone();
        let persona_id = task.persona_id.clone();
        let Ok(chat) = chat_by_id(&self.paths, &chat_id) else {
            // The conversation was deleted while its memory update was waiting.
            return Ok(());
        };
        let active = crate::store::active_stored_messages(&self.paths, &chat_id)?;
        let settings = task.settings.clone();
        let setup = task.setup.clone();
        let model_id = task.model_id.clone();
        let extract_model = setup
            .memory_model_id
            .clone()
            .unwrap_or_else(|| model_id.clone());

        let mut turn_ids: Vec<String> = Vec::new();
        for turn in &task.turns {
            for id in [&turn.user_id, &turn.reply_id].into_iter().flatten() {
                if active.iter().any(|message| &message.id == id) && !turn_ids.contains(id) {
                    turn_ids.push(id.clone());
                }
            }
        }

        let render = |ids: &[String]| -> String {
            ids.iter()
                .filter_map(|id| active.iter().find(|message| &message.id == id))
                .map(|message| format!("{}: {}", message.role, message.text))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let memory_prompt = |text: &str, cleanup: bool| -> String {
            let memories = memories_in_play(&self.paths, &chat_id, &persona_id).unwrap_or_default();
            let stored = if cleanup {
                memories
                    .into_iter()
                    .filter(|memory| !memory.stale && memory.superseded_by.is_none())
                    .rev()
                    .take(20)
                    .collect::<Vec<_>>()
            } else {
                similar_memories(&memories, text, 6)
            };
            let mut prompt = memory_update_prompt(
                text,
                &stored,
                &settings.memory_instructions,
                &self.memory_character_name(&persona_id),
                &self.memory_user_name(&chat_id),
            );
            if cleanup {
                prompt.push_str(
                    "\nAlso clean the stored memories in this same answer: merge duplicates, keep lasting facts, and mark earlier lasting facts as past when they changed.\n",
                );
            }
            prompt
        };

        let mut combined: Option<String> = None;
        let mut combined_ids: Vec<String> = Vec::new();
        let before: Vec<String> = crate::store::list_summaries(&self.paths, &chat_id)?
            .into_iter()
            .map(|summary| summary.id)
            .collect();

        let fold_result = if setup.summarization {
            fold_history(&self.paths, &chat_id, &setup, |prompt| {
                let mut request_settings = settings.clone();
                let mut request_prompt = prompt.to_string();
                let mut combining = false;
                if setup.memory_extraction
                    && extract_model == model_id
                    && combined.is_none()
                    && prompt.starts_with("STORYLOOM_SUMMARIZE\n")
                {
                    let mut ids = task.summary_sources.clone();
                    let body = prompt
                        .split_once("\nMessages:\n")
                        .map(|(_, body)| body)
                        .unwrap_or("");
                    for message in messages_in_summary_body(&active, body) {
                        if !ids.contains(&message) {
                            ids.push(message);
                        }
                    }
                    for id in &turn_ids {
                        if !ids.contains(id) {
                            ids.push(id.clone());
                        }
                    }
                    let text = render(&ids);
                    let candidate = format!(
                        "{prompt}\nIn the same response, also extract memories. First write only the summary. Then write a line containing only {}. After that line, write the memory updates.\n\n{}",
                        crate::background::MEMORY_SEPARATOR,
                        memory_prompt(&text, task.cleanup)
                    );
                    let limit = settings.context_length.saturating_sub(settings.max_tokens.max(192) + 192);
                    if !text.trim().is_empty() && context::estimate_tokens(&candidate) <= limit {
                        request_prompt = candidate;
                        request_settings.max_tokens = settings.max_tokens.saturating_add(192);
                        combining = true;
                        combined_ids = ids;
                    }
                }
                let result = self.generate_stream_with(
                    GenerateRequest {
                        prompt: request_prompt,
                        model_id: Some(model_id.clone()),
                        image_path: None,
                    },
                    request_settings,
                    |_| Ok(()),
                )?;
                if combining {
                    let (summary, memories) = crate::background::split_combined(&result.text);
                    combined = memories;
                    Ok(summary)
                } else {
                    Ok(result.text)
                }
            })
            .map(|_| ())
        } else {
            Ok(())
        };

        for summary in crate::store::list_summaries(&self.paths, &chat_id)? {
            if summary.level == 0 && !summary.stale && !before.contains(&summary.id) {
                for id in summary.source_message_ids {
                    if !task.summary_sources.contains(&id) {
                        task.summary_sources.push(id);
                    }
                }
            }
        }
        crate::background::save_progress(task);
        fold_result?;

        if setup.memory_extraction {
            let mut ids = task.summary_sources.clone();
            ids.retain(|id| active.iter().any(|message| &message.id == id));
            for id in &turn_ids {
                if !ids.contains(id) {
                    ids.push(id.clone());
                }
            }
            // Keep chronological order.
            ids.sort_by_key(|id| active.iter().position(|message| &message.id == id));
            let text = render(&ids);
            if !text.trim().is_empty() {
                let extracted = match combined {
                    Some(memories) if ids.iter().all(|id| combined_ids.contains(id)) => memories,
                    _ => {
                        let mut memory_settings = settings.clone();
                        memory_settings.max_tokens = memory_settings.max_tokens.max(192);
                        let mut bounded = text.clone();
                        let limit = (settings.context_length / 2).max(256) as usize * 4;
                        if bounded.len() > limit {
                            let mut start = bounded.len() - limit;
                            while !bounded.is_char_boundary(start) {
                                start += 1;
                            }
                            bounded = bounded[start..].to_string();
                        }
                        self.generate_stream_with(
                            GenerateRequest {
                                prompt: memory_prompt(&bounded, task.cleanup),
                                model_id: Some(extract_model),
                                image_path: None,
                            },
                            memory_settings,
                            |_| Ok(()),
                        )?
                        .text
                    }
                };
                // Do not write memories if the conversation was deleted or rolled back meanwhile.
                if chat_by_id(&self.paths, &chat_id).is_err() {
                    return Ok(());
                }
                let now = crate::store::active_stored_messages(&self.paths, &chat_id)?;
                let unchanged = ids.iter().all(|id| {
                    let old = active.iter().find(|message| &message.id == id);
                    let new = now.iter().find(|message| &message.id == id);
                    matches!((old, new), (Some(old), Some(new)) if old.text == new.text)
                });
                if unchanged {
                    apply_memory_update(
                        &self.paths,
                        &chat_id,
                        &persona_id,
                        &ids,
                        &extracted,
                        &text,
                    )?;
                }
            }
            if task.cleanup && chat_by_id(&self.paths, &chat.id).is_ok() {
                consolidate_memories(&self.paths, &chat_id, &persona_id)?;
            }
        }
        Ok(())
    }

    fn memory_character_name(&self, persona_id: &str) -> String {
        profile_by_id(&self.paths, persona_id)
            .map(|profile| profile.name)
            .unwrap_or_default()
    }

    fn memory_user_name(&self, chat_id: &str) -> String {
        chat_by_id(&self.paths, chat_id)
            .ok()
            .and_then(|chat| chat.user_profile_ids.first().cloned())
            .and_then(|id| profile_by_id(&self.paths, &id).ok())
            .map(|profile| profile.name)
            .unwrap_or_default()
    }

    fn cleanup_memories_with_model(
        &self,
        chat_id: &str,
        persona_id: &str,
        model_id: &str,
        settings: &Settings,
    ) -> Result<()> {
        let stored = memories_in_play(&self.paths, chat_id, persona_id)?;
        if stored.is_empty() {
            return Ok(());
        }
        let chat_lines: Vec<String> = crate::store::all_messages(&self.paths, chat_id)?
            .into_iter()
            .filter(|message| !message.hidden && !message.text.trim().is_empty())
            .map(|message| message.text)
            .collect();
        let mut memory_settings = settings.clone();
        memory_settings.max_tokens = memory_settings.max_tokens.max(192);
        let extracted = self.generate_stream_with(
            GenerateRequest {
                prompt: crate::memory::memory_cleanup_prompt(
                    &stored,
                    &chat_lines,
                    &settings.memory_instructions,
                    &self.memory_character_name(persona_id),
                    &self.memory_user_name(chat_id),
                ),
                model_id: Some(model_id.to_string()),
                image_path: None,
            },
            memory_settings,
            |_| Ok(()),
        )?;
        apply_memory_update(&self.paths, chat_id, persona_id, &[], &extracted.text, "")?;
        Ok(())
    }

    fn check_memory_messages(
        &self,
        chat_id: &str,
        persona_id: &str,
        model_id: &str,
        settings: &Settings,
        source_ids: &[String],
    ) -> Result<()> {
        let messages = crate::store::all_messages(&self.paths, chat_id)?;
        let turn = source_ids
            .iter()
            .filter_map(|id| {
                messages
                    .iter()
                    .find(|message| message.id == *id)
                    .map(|message| format!("{}: {}", message.role, message.text))
            })
            .collect::<Vec<_>>()
            .join("\n");
        if turn.trim().is_empty() {
            return Ok(());
        }
        self.check_memory_turn(chat_id, persona_id, model_id, settings, source_ids, &turn)
    }

    fn check_memory_turn(
        &self,
        chat_id: &str,
        persona_id: &str,
        model_id: &str,
        settings: &Settings,
        source_ids: &[String],
        turn: &str,
    ) -> Result<()> {
        let stored = similar_memories(
            &memories_in_play(&self.paths, chat_id, persona_id)?,
            turn,
            6,
        );
        let mut memory_settings = settings.clone();
        memory_settings.max_tokens = memory_settings.max_tokens.max(192);
        let extracted = self.generate_stream_with(
            GenerateRequest {
                prompt: memory_update_prompt(
                    turn,
                    &stored,
                    &settings.memory_instructions,
                    &self.memory_character_name(persona_id),
                    &self.memory_user_name(chat_id),
                ),
                model_id: Some(model_id.to_string()),
                image_path: None,
            },
            memory_settings,
            |_| Ok(()),
        )?;
        apply_memory_update(
            &self.paths,
            chat_id,
            persona_id,
            source_ids,
            &extracted.text,
            turn,
        )?;
        Ok(())
    }

    #[cfg(test)]
    fn chat_moment_image(
        &self,
        messages: &[ChatMessage],
        ai: &Profile,
        extra: Option<&str>,
    ) -> MediaRequest {
        self.chat_moment_parts(messages, ai, extra).0
    }

    fn chat_moment_parts(
        &self,
        messages: &[ChatMessage],
        ai: &Profile,
        extra: Option<&str>,
    ) -> (MediaRequest, PromptLayout) {
        let mut moment = chat_scene_prompt(messages);
        if let Some(extra) = extra.map(str::trim).filter(|text| !text.is_empty()) {
            if moment == SCENE_IMAGE_PROMPT {
                moment = extra.to_string();
            } else if !moment.contains(extra) {
                moment = format!("{moment} {extra}");
            }
        }
        let subprompt = self.image_subprompt(&moment, ai);
        self.scene_parts(&moment, &subprompt, ai)
    }

    fn scene_parts(
        &self,
        moment: &str,
        subprompt: &str,
        ai: &Profile,
    ) -> (MediaRequest, PromptLayout) {
        let include_persona = moment_includes_persona(moment, subprompt, &ai.name);
        let appearance = if include_persona
            && visual_description(ai).is_empty()
            && !persona_reference_paths(&self.paths, ai).is_empty()
        {
            self.persona_appearance(ai)
        } else {
            String::new()
        };
        let prompts = self.image_prompts();
        let (mut request, layout) =
            chat_scene_image_parts_with(subprompt, ai, include_persona, &appearance, &prompts);
        // Every chat scene prompt depicts the character, even when the conversation
        // refers to the character without using their name.
        let _ = crate::profiles::migrate_reference_order(&self.paths);
        let current = profile_by_id(&self.paths, &ai.id).unwrap_or_else(|_| ai.clone());
        request.references = crate::references::photos(&self.paths, &current).unwrap_or_default();
        request.image_path = request.references.first().map(|photo| photo.path.clone());
        request.persona_reference = request.image_path.is_some();
        request.negative = Some(prompts.chat_negative).filter(|text| !text.trim().is_empty());
        self.styled_image_parts(request, layout, ai)
    }

    /// Checks what was asked before the chat model rewrites it as an image prompt.
    fn check_chat_image_ask(&self, ai: &Profile, ask: &str) -> Result<()> {
        let (mut request, scene) =
            chat_scene_image_parts_with(ask, ai, true, "", &self.settings()?.image_prompts);
        request.prompt = format!("{ask}\n{}", request.prompt);
        let mut layout = PromptLayout::default();
        layout.push(PromptPart::Request(ask.trim_start().into()));
        layout.frame("\n");
        layout.extend(scene);
        request.references = crate::references::photos(&self.paths, ai).unwrap_or_default();
        request.image_path = request.references.first().map(|photo| photo.path.clone());
        let (request, layout) = self.styled_image_parts(request, layout, ai);
        let mut safety = SafetyRequest::from_media(
            SafetyMedia::Image,
            SafetyDepth::Full,
            &request,
            Some(&ai.traits.age),
            &self.settings()?,
        );
        safety.asked = Some(ask);
        safety.layout = Some(&layout);
        self.check_safety_request(safety)
    }

    fn styled_image_parts(
        &self,
        mut request: MediaRequest,
        layout: PromptLayout,
        profile: &Profile,
    ) -> (MediaRequest, PromptLayout) {
        let (app_style, prompts) = self
            .settings()
            .map(|settings| (settings.art_style, settings.image_prompts))
            .unwrap_or_default();
        let style = resolved_art_style(&profile.art_style, &app_style);
        let body = request.prompt.trim().len();
        request.prompt = with_art_style(&request.prompt, &style);
        let mut laid = style_parts(&style, &request.prompt, body, layout);
        if style.eq_ignore_ascii_case("photorealistic") {
            // The short photograph line kept a referenced scene facing the camera. The longer camera line is for text-only scenes.
            let photo = if request.image_path.is_some() {
                prompts.photo_style.as_str()
            } else {
                prompts.camera_style.as_str()
            };
            if !photo.trim().is_empty() && !prompts.has_photo_style(&request.prompt) {
                request.prompt = request.prompt.replacen(
                    "Art style: photorealistic",
                    &format!("{STYLE_PREFIX}photorealistic\n{photo}"),
                    1,
                );
                if laid.parts.get(1) == Some(&PromptPart::Style("photorealistic".into())) {
                    laid.parts.insert(2, PromptPart::Frame("\n".into()));
                    laid.parts.insert(3, PromptPart::Frame(photo.into()));
                }
            }
            if !prompts.photo_negative.trim().is_empty() {
                request.negative = Some(merge_negative(
                    request.negative.as_deref(),
                    &prompts.photo_negative,
                ));
            }
        }
        (request, laid)
    }

    fn persona_appearance(&self, ai: &Profile) -> String {
        let Some(avatar) = ai
            .avatar_path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty() && std::path::Path::new(path).is_file())
        else {
            return profile_appearance(ai);
        };
        let cache = self
            .paths
            .outputs_dir()
            .join(format!("appearance-{}.txt", ai.id));
        let stamp = format!("{}:look4", avatar_stamp(avatar));
        if let Ok(saved) = std::fs::read_to_string(&cache) {
            let mut lines = saved.lines();
            if lines.next() == Some(stamp.as_str()) {
                let body = lines.collect::<Vec<_>>().join(" ");
                if !body.trim().is_empty() {
                    return body;
                }
            }
        }
        // SmolVLM answers these plain questions. Asking for one short sentence made it drop the coat.
        let hair = self.vision_caption(
            avatar,
            "What color is the hair, and is it curly or straight?",
        );
        let clothes = self.vision_caption(avatar, "What colors are the scarf and the coat?");
        let mut parts = Vec::new();
        if hair.split_whitespace().count() >= 3 {
            parts.push(hair);
        } else {
            let profile = profile_appearance(ai);
            if !profile.is_empty() {
                parts.push(profile);
            }
        }
        if usable_appearance(&clothes) {
            parts.push(clothes);
        }
        let appearance = parts.join(" ");
        if !appearance.is_empty() {
            let _ = std::fs::create_dir_all(self.paths.outputs_dir());
            let _ = std::fs::write(&cache, format!("{stamp}\n{appearance}\n"));
        }
        appearance
    }

    fn vision_caption(&self, image: &str, prompt: &str) -> String {
        if crate::image_job::check_stopped(&self.paths).is_err() {
            return String::new();
        }
        let saved = self.settings().unwrap_or_default();
        let sees = |id: &str| self.sees_images(id);
        // A Conversation model that reads images does the work of the Image recognition page.
        let chosen = if sees(&saved.conversation_model_id) {
            saved.conversation_model_id
        } else if saved.cleared("image_recognition") {
            return String::new();
        } else {
            saved.image_recognition_model_id
        };
        let request = GenerateRequest {
            prompt: prompt.into(),
            model_id: Some(chosen.clone()).filter(|id| !id.trim().is_empty()),
            image_path: Some(image.into()),
        };
        if crate::network::service(&self.paths).is_some() && !crate::providers::is_external(&chosen)
        {
            let settings = self
                .vision_settings(request.model_id.as_deref())
                .unwrap_or_default();
            let kind = crate::network::JobKind::Vision;
            if let Some(result) =
                self.routed_text(kind, &request, &settings, &[], &mut |_| Ok(()), &mut |_| {
                    Ok(())
                })
            {
                return result
                    .map(|result| clean_caption(&result.text))
                    .unwrap_or_default();
            }
        }
        let follows =
            crate::network::routes::follows(&self.paths, crate::network::JobKind::Vision, &chosen);
        let _here = crate::network::routes::Scope::here();
        let chosen = if follows {
            crate::network::routes::fallback_model(
                &self.paths,
                crate::network::JobKind::Vision,
                &chosen,
            )
            .unwrap_or_default()
        } else {
            chosen
        };
        let model_id = if sees(&chosen) {
            chosen
        } else if model_file(&self.paths, crate::catalog::VISION_MODEL_ID).is_err() {
            return String::new();
        } else {
            crate::catalog::VISION_MODEL_ID.into()
        };
        match self.generate(GenerateRequest {
            model_id: Some(model_id),
            ..request
        }) {
            Ok(result) => clean_caption(&result.text),
            Err(_) => String::new(),
        }
    }

    fn image_subprompt(&self, moment: &str, ai: &Profile) -> String {
        let prompts = self.image_prompts();
        let fallback = fallback_image_subprompt_with(moment, &ai.name, &prompts);
        if crate::image_job::check_stopped(&self.paths).is_err() {
            return fallback;
        }
        let Ok((model_id, settings, _)) = self.chat_model(ai) else {
            return fallback;
        };
        let mut summarize = settings;
        summarize.max_tokens = summarize.max_tokens.clamp(256, 384);
        let result = self.generate_stream_with(
            GenerateRequest {
                prompt: image_subprompt_request_with(moment, &ai.name, &prompts),
                model_id: Some(model_id),
                image_path: None,
            },
            summarize,
            |_| Ok(()),
        );
        match result {
            Ok(generated) => {
                let cleaned = clean_image_subprompt(&generated.text);
                if usable_image_subprompt(&cleaned) {
                    completed_image_description(&generated.text, &cleaned, &fallback)
                } else {
                    fallback
                }
            }
            Err(_) => fallback,
        }
    }

    fn apply_setup_gpu(
        &self,
        settings: &mut Settings,
        model: &crate::models::InstalledModel,
    ) -> Result<()> {
        if !settings.gpu_id.trim().is_empty() {
            return Ok(());
        }
        let base = self.settings()?;
        let (setup_id, model_id) = match model.format {
            ModelFormat::Image => (
                base.image_generation_setup_id,
                base.image_generation_model_id,
            ),
            ModelFormat::Vision => (
                base.image_recognition_setup_id,
                base.image_recognition_model_id,
            ),
            ModelFormat::Gguf | ModelFormat::Mlx => {
                (base.conversation_setup_id, base.conversation_model_id)
            }
            ModelFormat::Audio | ModelFormat::Embedding => return Ok(()),
        };
        if let Some(setup) = self.type_setup(&setup_id, &model_id)? {
            settings.gpu_id = setup.gpu_id;
        }
        Ok(())
    }

    fn type_setup(&self, setup_id: &str, model_id: &str) -> Result<Option<ModelSetup>> {
        let setup_id = setup_id.trim();
        if !setup_id.is_empty() {
            if let Ok(setup) = setup_by_id(&self.paths, setup_id) {
                return Ok(Some(setup));
            }
        }
        let model_id = model_id.trim();
        if model_id.is_empty() {
            return Ok(None);
        }
        Ok(list_setups(&self.paths)?
            .into_iter()
            .find(|setup| setup.model_id == model_id))
    }

    fn setup_choice(
        &self,
        base: &Settings,
        setup: ModelSetup,
    ) -> Result<(String, Settings, Option<ModelSetup>)> {
        let mut setup = setup;
        if setup
            .embedding_model_id
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
            && !base.embedding_model_id.trim().is_empty()
        {
            setup.embedding_model_id = Some(base.embedding_model_id.clone());
        }
        let settings = self.adapted_settings(settings_for_setup(base, &setup), &setup.model_id);
        setup.max_tokens = settings.max_tokens;
        setup.context_length = settings.context_length;
        Ok((setup.model_id.clone(), settings, Some(setup)))
    }

    pub(crate) fn chat_model_for_helper(&self) -> Result<(String, Settings, Option<ModelSetup>)> {
        let base = self.settings()?;
        if !base.assistant_model_id.is_empty() {
            let id = base.assistant_model_id.clone();
            if let Some(setup) = self.type_setup("", &id)? {
                return self.setup_choice(&base, setup);
            }
            return Ok((id.clone(), self.adapted_settings(base, &id), None));
        }
        let persona = profile_by_id(&self.paths, crate::helper::HELPER_PERSONA_ID)?;
        self.chat_model(&persona)
    }

    pub(crate) fn downloader(&self) -> &dyn Downloader {
        self.downloader.as_ref()
    }

    pub(crate) fn processes(&self) -> &dyn ProcessRunner {
        self.processes.as_ref()
    }

    pub(crate) fn downloader_text(&self, url: &str) -> Result<String> {
        self.downloader.get_text(url)
    }

    fn chat_model(&self, ai: &Profile) -> Result<(String, Settings, Option<ModelSetup>)> {
        let base = self.settings()?;
        if base.cleared("conversation") {
            return Err(crate::error::Error::msg(NO_MODEL_CHOSEN));
        }
        // Profiles inherit the Conversation model. The profile setup is kept, and it is
        // used only when Conversation has no model or setup of its own.
        if let Some(setup) =
            self.type_setup(&base.conversation_setup_id, &base.conversation_model_id)?
        {
            return self.setup_choice(&base, setup);
        }
        if !base.conversation_model_id.trim().is_empty() {
            let model_id = base.conversation_model_id.clone();
            let settings = self.adapted_settings(base.clone(), &model_id);
            return Ok((model_id, settings, None));
        }
        if let Some(setup_id) = ai.model_setup_id.as_deref() {
            let setup = setup_by_id(&self.paths, setup_id)?;
            return self.setup_choice(&base, setup);
        }
        let model_id = self.default_chat_model(base.use_mock)?;
        let settings = self.adapted_settings(base, &model_id);
        Ok((model_id, settings, None))
    }
}

const NO_MODEL_CHOSEN: &str = "no model is chosen for this; choose one on Models";

struct ImageBatch {
    images: Vec<MediaResult>,
    report: crate::references::ReferenceReport,
}

impl ImageBatch {
    fn new(report: crate::references::ReferenceReport) -> Self {
        Self {
            images: Vec::new(),
            report,
        }
    }
}

fn visible_memory(paths: &AppPaths, id: &str) -> Result<()> {
    match crate::store::memory_by_id(paths, id) {
        Ok(memory) if memory.persona_id.as_deref() == Some(crate::helper::HELPER_PERSONA_ID) => {
            Err(crate::error::Error::msg("the helper memory is hidden"))
        }
        _ => Ok(()),
    }
}

fn visible_bank(bank_id: &str) -> Result<()> {
    if bank_id == crate::helper::HELPER_BANK_ID {
        return Err(crate::error::Error::msg("the helper memory is hidden"));
    }
    Ok(())
}

fn store_chat(runtime: &Runtime, chat_id: &str) -> Result<Chat> {
    chat_by_id(&runtime.paths, chat_id)
}

fn prompt_with_conversation(
    prompt: &str,
    user: &crate::profiles::Profile,
    ai: &crate::profiles::Profile,
    messages: &[ChatMessage],
    resolved: &ResolvedConversation,
) -> String {
    let mut prompt = prompt.to_string();
    if !resolved.scene_descriptions {
        let with_scenes = build_prompt_for(user, ai, messages, true);
        let without_scenes = build_prompt_for(user, ai, messages, false);
        if let (Some(scene_line), Some(speech_line)) =
            (with_scenes.lines().nth(1), without_scenes.lines().nth(1))
        {
            prompt = prompt.replace(scene_line, speech_line);
        }
    }
    let instructions = conversation_instructions(resolved);
    if let Some(index) = prompt.find("Conversation:\n") {
        prompt.insert_str(index, &instructions);
    } else {
        prompt.push_str(&instructions);
    }
    prompt
}

fn pending_user_image_ask(messages: &[ChatMessage]) -> bool {
    messages
        .iter()
        .rev()
        .take_while(|message| message.role != "assistant")
        .any(|message| {
            message.role == "user" && !message.hidden && user_asked_for_image(&message.text)
        })
}

fn runner_for_format(
    runners: &[InstalledRunner],
    model: &InstalledModel,
    settings: &crate::settings::Settings,
) -> Result<InstalledRunner> {
    let id = crate::model_runtime::runner_id(model, settings);
    Ok(installed_runner(runners, id)?.clone())
}

fn chat_scene_prompt(messages: &[ChatMessage]) -> String {
    let visible: Vec<&ChatMessage> = messages
        .iter()
        .filter(|message| !message.hidden && !message.text.trim().is_empty())
        .collect();
    let Some(last) = visible.last() else {
        return SCENE_IMAGE_PROMPT.to_string();
    };
    // An instruction is the current moment. An assistant reply can repeat an earlier place.
    // A question does not move the scene, so the latest reply stays the current moment.
    if let Some((index, user)) = visible
        .iter()
        .enumerate()
        .rev()
        .find(|(_, message)| message.role == "user")
    {
        let text = user.text.trim();
        if text.ends_with('?') {
            if let Some(reply) = visible[index + 1..]
                .iter()
                .rev()
                .find(|message| message.role == "assistant" && !message.text.trim().is_empty())
            {
                return reply.text.trim().to_string();
            }
        }
        return text.to_string();
    }
    last.text.trim().to_string()
}

/// The request comes first because image models give the start of a prompt the most weight.
#[cfg(test)]
fn gallery_image_prompt(request: &str, profile: &Profile) -> String {
    gallery_image_parts(request, profile).0
}

#[cfg(test)]
fn gallery_image_parts(request: &str, profile: &Profile) -> (String, PromptLayout) {
    gallery_image_parts_with(request, profile, &ImagePrompts::default())
}

fn gallery_image_parts_with(
    request: &str,
    profile: &Profile,
    prompts: &ImagePrompts,
) -> (String, PromptLayout) {
    let look = plain_look(&profile.description);
    let mut layout = PromptLayout::default();
    layout.push(PromptPart::Request(request.trim().into()));
    let appearance = visual_parts_with(profile, prompts);
    if !layout.parts.is_empty() && !(appearance.parts.is_empty() && look.is_empty()) {
        layout.frame("\n");
    }
    let described = !appearance.parts.is_empty();
    layout.extend(appearance);
    if !look.is_empty() {
        layout.frame(if described {
            " "
        } else {
            &prompts.description_start
        });
        layout.push(PromptPart::Profile(look));
        layout.frame(".");
    }
    (layout.prompt(), layout)
}

/// Places the art style before the parts of a prompt, as `with_art_style` writes it.
fn style_parts(style: &str, styled: &str, body: usize, mut layout: PromptLayout) -> PromptLayout {
    if layout.parts.last() == Some(&PromptPart::Frame(" ".into())) {
        layout.parts.pop();
    }
    let style = style.trim();
    let own = format!("{STYLE_PREFIX}{style}\n");
    if styled.strip_prefix(own.as_str()).map(str::len) != Some(body) {
        return layout;
    }
    let mut laid = PromptLayout::default();
    laid.frame(STYLE_PREFIX);
    laid.push(PromptPart::Style(style.into()));
    laid.frame("\n");
    laid.extend(layout);
    laid
}

fn plain_look(value: &str) -> String {
    let text = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = text.replace(':', ",");
    text.trim().trim_end_matches(['.', ',']).trim().to_string()
}

const IMAGE_PROMPT_MARKER: &str = "STORYLOOM_IMAGE_PROMPT";

#[cfg(test)]
fn image_subprompt_request(moment: &str, persona: &str) -> String {
    image_subprompt_request_with(moment, persona, &ImagePrompts::default())
}

fn image_subprompt_request_with(moment: &str, persona: &str, prompts: &ImagePrompts) -> String {
    let moment = clean_image_subprompt(moment);
    let instructions = fill(
        &prompts.chat_instructions,
        &[("persona", persona), ("moment", &moment)],
    );
    format!("{IMAGE_PROMPT_MARKER}\n{instructions}")
}

fn remove_think_blocks(text: &str) -> String {
    let mut rest = text;
    if let Some(end) = rest.find("</think>") {
        if !rest[..end].contains("<think>") {
            rest = &rest[end + "</think>".len()..];
        }
    }
    let mut out = String::new();
    loop {
        if let Some(start) = rest.find("<think>") {
            out.push_str(&rest[..start]);
            match rest[start..].find("</think>") {
                Some(end) => rest = &rest[start + end + "</think>".len()..],
                None => break,
            }
        } else {
            out.push_str(rest);
            break;
        }
    }
    out
}

fn clean_image_subprompt(text: &str) -> String {
    let mut text = remove_think_blocks(text);
    for marker in [
        IMAGE_PROMPT_MARKER,
        "STORYLOOM_IMAGE_BUTTON:",
        "STORYLOOM_IMAGE_BUTTON",
        "```",
        "**",
    ] {
        text = text.replace(marker, " ");
    }
    // Turn repeated labels into separate clauses, even when the model puts them on one line.
    let labels = [
        "latest place:",
        "latest action:",
        "image subprompt:",
        "image prompt:",
        "subprompt:",
        "prompt:",
        "image:",
        "place:",
        "action:",
        "time:",
        "weather:",
        "moment:",
        "persona:",
        "base photo:",
    ];
    let mut normalized = String::new();
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        let boundary = index == 0
            || text[..index]
                .chars()
                .next_back()
                .is_some_and(|ch| !ch.is_alphanumeric());
        let label = if boundary {
            labels.iter().find(|label| {
                rest.get(..label.len())
                    .is_some_and(|part| part.eq_ignore_ascii_case(label))
            })
        } else {
            None
        };
        if let Some(label) = label {
            normalized.push('\n');
            index += label.len();
        } else {
            let ch = rest.chars().next().unwrap();
            normalized.push(ch);
            index += ch.len_utf8();
        }
    }

    let mut segments = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = normalized.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if ch == '\n' || ch == '\r' {
            if !current.trim().is_empty() {
                segments.push(current.trim().to_string());
            }
            current.clear();
            continue;
        }
        current.push(ch);
        if matches!(ch, '.' | '!' | '?' | '。')
            && chars.get(i + 1).is_none_or(|next| next.is_whitespace())
        {
            if !current.trim().is_empty() {
                segments.push(current.trim().to_string());
            }
            current.clear();
        }
    }
    if !current.trim().is_empty() {
        segments.push(current.trim().to_string());
    }

    let instructions = [
        "write one short image prompt",
        "write one complete image",
        "write an image prompt",
        "write a short image prompt",
        "write two or three complete sentences",
        "use only the latest",
        "do not mix an earlier",
        "use at most ",
        "include the place, the action",
        "the persona may appear",
        "do not write a close portrait",
        "return only ",
        "show the current scene as an image",
        "do not mention this instruction",
        "use only the chosen base photos",
        "keep the same face",
        "if the moment changes the clothes",
        "show the whole figure from head to shoes",
        "fact:",
        "scene:",
    ];
    let mut parts: Vec<String> = Vec::new();
    for segment in segments {
        let body = segment
            .trim()
            .trim_matches(|ch: char| ch == '"' || ch == '`')
            .trim();
        if body.is_empty() {
            continue;
        }
        let lower = body.to_lowercase();
        if instructions.iter().any(|prefix| lower.starts_with(prefix)) {
            continue;
        }
        let body = body.trim_end_matches(['.', ',', ';', ':']).trim();
        if body.is_empty() {
            continue;
        }
        let ending = if segment.ends_with('?') {
            "?"
        } else if segment.ends_with('!') {
            "!"
        } else {
            "."
        };
        let sentence = format!("{body}{ending}");
        if !parts
            .iter()
            .any(|part| part.to_lowercase() == sentence.to_lowercase())
        {
            parts.push(sentence);
        }
    }
    parts.join(" ")
}

fn completed_image_description(raw: &str, cleaned: &str, fallback: &str) -> String {
    let raw = raw.trim().trim_end_matches(['"', '`', '*']).trim();
    if raw.ends_with(['.', '!', '?', '。']) {
        return cleaned.to_string();
    }
    // If the chat model ran out of tokens, keep only the sentences it finished.
    let Some(end) = raw.rfind(['.', '!', '?', '。']) else {
        return fallback.to_string();
    };
    let end = end + raw[end..].chars().next().map(char::len_utf8).unwrap_or(0);
    let complete = clean_image_subprompt(&raw[..end]);
    if usable_image_subprompt(&complete) {
        complete
    } else {
        fallback.to_string()
    }
}

fn usable_image_subprompt(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.chars().count() < 24 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower != "hello from local model" && !lower.starts_with("fact:")
}

#[cfg(test)]
fn fallback_image_subprompt(moment: &str, persona: &str) -> String {
    fallback_image_subprompt_with(moment, persona, &ImagePrompts::default())
}

fn fallback_image_subprompt_with(moment: &str, persona: &str, prompts: &ImagePrompts) -> String {
    let moment = moment.trim();
    let cleaned = clean_image_subprompt(moment);
    let (figure, scenery) = (&prompts.fallback_figure, &prompts.fallback_scenery);
    if cleaned.is_empty() || moment == SCENE_IMAGE_PROMPT {
        format!("{persona} {figure} {scenery}.")
    } else {
        format!("{persona} {figure}. {cleaned}")
    }
}

fn moment_includes_persona(moment: &str, subprompt: &str, name: &str) -> bool {
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return false;
    }
    let haystack = format!("{moment} {subprompt}").to_lowercase();
    if haystack.contains(&name) {
        return true;
    }
    // Chat lines often use the first name only. "Neris" still means Neris Calder is in the scene.
    let first = name.split_whitespace().next().unwrap_or("");
    first.len() >= 3
        && haystack
            .split(|ch: char| !ch.is_alphanumeric())
            .any(|word| word == first)
}

fn stable_look(appearance: &str) -> String {
    let text = appearance.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_ascii_lowercase();
    let mut parts = Vec::new();
    // The vision caption says red and cream. Those words drifted indoors. Copper, knitted green, and beige held the same clothes.
    if lower.contains("curly") && (lower.contains("red") || lower.contains("copper")) {
        parts.push("curly copper hair");
    }
    if lower.contains("scarf") && lower.contains("green") {
        parts.push("bright green knitted scarf");
    }
    if lower.contains("coat")
        && (lower.contains("cream") || lower.contains("beige") || lower.contains("tan"))
    {
        parts.push("beige coat");
    }
    match parts.as_slice() {
        [] => text.to_string(),
        [one] => (*one).to_string(),
        [first, second] => format!("{first} and {second}"),
        [first, second, third, ..] => format!("{first}, {second}, and {third}"),
    }
}

fn profile_appearance(profile: &Profile) -> String {
    let mut parts = Vec::new();
    let hair = profile.traits.hair_color.trim();
    if !hair.is_empty() {
        parts.push(format!("{hair} hair."));
    }
    let eyes = profile.traits.eye_color.trim();
    if !eyes.is_empty() {
        parts.push(format!("{eyes} eyes."));
    }
    parts.join(" ")
}

fn avatar_stamp(path: &str) -> String {
    let modified = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    format!("{path}:{modified}")
}

fn clean_caption(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .next_back()
        .unwrap_or("")
        .trim_matches('"')
        .chars()
        .take(180)
        .collect::<String>()
        .trim()
        .to_string()
}

fn usable_appearance(text: &str) -> bool {
    let text = text.trim();
    text.len() >= 12 && text.split_whitespace().count() >= 4
}

#[cfg(test)]
fn usable_persona_reference(prompt: &str) -> bool {
    // A finished scene can drift from the avatar. Later scenes should keep using the earlier persona pictures.
    !prompt.contains("Full-body scene")
}

fn merge_negative(existing: Option<&str>, extra: &str) -> String {
    match existing.map(str::trim).filter(|text| !text.is_empty()) {
        Some(current) if current.contains(extra) => current.to_string(),
        Some(current) => format!("{current}, {extra}"),
        None => extra.to_string(),
    }
}

#[cfg(test)]
fn chosen_base(profile: &Profile, id: &str) -> bool {
    profile.base_image_ids.iter().any(|chosen| chosen == id)
}

fn persona_reference_paths(
    paths: &crate::paths::AppPaths,
    profile: &Profile,
) -> Vec<std::path::PathBuf> {
    crate::references::photos(paths, profile)
        .unwrap_or_default()
        .into_iter()
        .map(|photo| std::path::PathBuf::from(photo.path))
        .collect()
}

/// Describes the profile's written appearance in plain words. Image models can print
/// labels such as "Name:" as text in the picture.
fn visual_description(profile: &Profile) -> String {
    visual_parts(profile).prompt()
}

fn visual_parts(profile: &Profile) -> PromptLayout {
    visual_parts_with(profile, &ImagePrompts::default())
}

fn visual_parts_with(profile: &Profile, prompts: &ImagePrompts) -> PromptLayout {
    let traits = &profile.traits;
    let mut layout = PromptLayout::default();
    let mut attributes = traits.ordered_attributes();
    attributes.extend([
        ("outfit", "", traits.outfit.as_str()),
        (
            "distinguishing_features",
            "",
            traits.distinguishing_features.as_str(),
        ),
        ("physical_features", "", profile.physical_features.as_str()),
    ]);
    for (field, label, value) in attributes {
        if field.is_empty() {
            layout.frame(if layout.parts.is_empty() {
                &prompts.appearance_start
            } else {
                ", "
            });
            layout.push(PromptPart::Profile(format!(
                "{}: {}",
                plain_look(label),
                plain_look(value)
            )));
            continue;
        }
        let (before, after) = prompts.trait_frame(field);
        let value = plain_look(value);
        let lower = value.to_lowercase();
        if ["", "none", "n/a", "nenhum", "nenhuma", "no"].contains(&lower.as_str()) {
            continue;
        }
        let noun = after.trim();
        let numeric_only = noun == "years old" && !value.chars().all(|ch| ch.is_ascii_digit());
        let repeated = !noun.is_empty() && lower.contains(noun);
        let after = if repeated || numeric_only { "" } else { after };
        layout.frame(if layout.parts.is_empty() {
            &prompts.appearance_start
        } else {
            ", "
        });
        layout.add_trait(field, &value, before, after);
    }
    if !layout.parts.is_empty() {
        layout.frame(".");
    }
    layout
}

#[cfg(test)]
fn chat_scene_image_request(
    subprompt: &str,
    profile: &Profile,
    include_persona: bool,
    appearance: &str,
) -> MediaRequest {
    chat_scene_image_parts(subprompt, profile, include_persona, appearance).0
}

#[cfg(test)]
fn chat_scene_image_parts(
    subprompt: &str,
    profile: &Profile,
    include_persona: bool,
    appearance: &str,
) -> (MediaRequest, PromptLayout) {
    chat_scene_image_parts_with(
        subprompt,
        profile,
        include_persona,
        appearance,
        &ImagePrompts::default(),
    )
}

fn chat_scene_image_parts_with(
    subprompt: &str,
    profile: &Profile,
    include_persona: bool,
    appearance: &str,
    prompts: &ImagePrompts,
) -> (MediaRequest, PromptLayout) {
    let subprompt = clean_image_subprompt(subprompt);
    let moment = if subprompt.is_empty() {
        fallback_image_subprompt_with(SCENE_IMAGE_PROMPT, &profile.name, prompts)
    } else {
        subprompt
    };
    let name = profile.name.trim();
    let mut layout = PromptLayout::default();
    let (before, after) = prompts.chat_start();
    layout.frame(before);
    layout.push(PromptPart::Profile(name.into()));
    layout.frame(after);
    layout.extend(scene_parts_with(&moment, name, prompts));
    layout.frame(&prompts.chat_scene_framing);
    let description = visual_parts_with(profile, prompts);
    if !description.parts.is_empty() {
        layout.frame(" ");
        layout.extend(description);
    } else if include_persona && !appearance.trim().is_empty() {
        let look = stable_look(appearance);
        layout.frame(" ");
        let values = [("name", name), ("look", look.trim_end_matches('.'))];
        for piece in pieces(&prompts.chat_look, &values) {
            match piece {
                Piece::Text(text) => layout.frame(text),
                Piece::Value(_, value) => layout.push(PromptPart::Profile(value.into())),
            }
        }
    } else if !profile.description.trim().is_empty() {
        layout.frame(" ");
        layout.push(PromptPart::Profile(clean_image_subprompt(
            &profile.description,
        )));
    }
    let request = MediaRequest {
        prompt: layout.prompt(),
        model_id: None,
        image_path: None,
        strength: None,
        negative: None,
        persona_reference: false,
        references: Vec::new(),
    };
    (request, layout)
}

/// Keeps the scene itself and sets apart the app's fallback wording before it.
#[cfg(test)]
fn scene_parts(moment: &str, name: &str) -> PromptLayout {
    scene_parts_with(moment, name, &ImagePrompts::default())
}

fn scene_parts_with(moment: &str, name: &str, prompts: &ImagePrompts) -> PromptLayout {
    let mut layout = PromptLayout::default();
    let (shape, scenery) = (
        prompts.fallback_figure.as_str(),
        prompts.fallback_scenery.as_str(),
    );
    let figure = format!("{name} {shape}");
    let Some(rest) = moment
        .strip_prefix(figure.as_str())
        .filter(|_| !name.is_empty())
    else {
        match moment
            .strip_prefix(mock::MOCK_SCENE)
            .and_then(|rest| rest.strip_prefix(' '))
        {
            Some(scene) => {
                layout.frame(mock::MOCK_SCENE);
                layout.frame(" ");
                layout.push(PromptPart::Request(scene.into()));
            }
            None => layout.push(PromptPart::Request(moment.into())),
        }
        return layout;
    };
    layout.push(PromptPart::Profile(name.into()));
    layout.frame(" ");
    layout.frame(shape);
    if rest == format!(" {scenery}.") {
        layout.frame(" ");
        layout.frame(scenery);
        layout.frame(".");
    } else if let Some(scene) = rest.strip_prefix(". ") {
        layout.frame(". ");
        layout.push(PromptPart::Request(scene.into()));
    } else {
        layout.push(PromptPart::Request(rest.into()));
    }
    layout
}

#[cfg(test)]
fn persona_image_request(scene: &str, profile: &Profile) -> MediaRequest {
    let image_path = if chosen_base(profile, "avatar") {
        profile
            .avatar_path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty() && std::path::Path::new(path).is_file())
            .map(str::to_string)
    } else {
        None
    };
    MediaRequest {
        prompt: gallery_image_prompt(scene, profile),
        model_id: None,
        image_path,
        strength: None,
        negative: None,
        persona_reference: false,
        references: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{llama_cpp_url, model_by_id, ModelFormat, LLAMA_CPP_VERSION};
    use crate::chats::default_chat_name;
    use crate::error::Error;
    use crate::hardware::HardwareProbe;
    use crate::profiles::copy_name;
    use crate::runners::ProcessOutput;
    use crate::settings::app_locale;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::collections::HashMap;
    use tar::Builder;
    use tempfile::tempdir;

    struct FakeProbe;

    impl HardwareProbe for FakeProbe {
        fn os(&self) -> String {
            "macos".into()
        }
        fn arch(&self) -> String {
            "aarch64".into()
        }
        fn sysctl(&self, key: &str) -> Option<String> {
            match key {
                "machdep.cpu.brand_string" => Some("Apple M5 Max".into()),
                "hw.logicalcpu" => Some("18".into()),
                "hw.memsize" => Some("137438953472".into()),
                "hw.optional.arm64" => Some("1".into()),
                _ => None,
            }
        }
        fn displays_json(&self) -> Option<String> {
            Some(
                r#"{"SPDisplaysDataType":[{"sppci_model":"Apple M5 Max","spdisplays_mtlgpufamilysupport":"Metal 4","sppci_cores":"40"}]}"#
                    .into(),
            )
        }
    }

    struct FakeDownloader {
        files: HashMap<String, Vec<u8>>,
    }

    impl Downloader for FakeDownloader {
        fn download(&self, url: &str, dest: &std::path::Path) -> Result<u64> {
            let bytes = self
                .files
                .get(url)
                .ok_or_else(|| Error::msg(format!("missing {url}")))?;
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(dest, bytes)?;
            Ok(bytes.len() as u64)
        }
    }

    struct OkProcess;

    impl ProcessRunner for OkProcess {
        fn run_env(
            &self,
            _program: &str,
            args: &[String],
            _cwd: Option<&std::path::PathBuf>,
            env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            assert!(
                args.iter().any(|arg| arg == "--offline")
                    || env
                        .iter()
                        .any(|(key, value)| key == "HF_HUB_OFFLINE" && value == "1")
            );
            Ok(ProcessOutput {
                status: 0,
                stdout: "hello from local model".into(),
                stderr: String::new(),
            })
        }
    }

    fn llama_archive() -> Vec<u8> {
        let mut encoded = Vec::new();
        {
            let encoder = GzEncoder::new(&mut encoded, Compression::default());
            let mut builder = Builder::new(encoder);
            let mut header = tar::Header::new_gnu();
            let data = b"bin";
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, "llama-b13721/llama-completion", &data[..])
                .unwrap();
            builder.finish().unwrap();
        }
        encoded
    }

    #[test]
    fn runtime_status_install_download_and_generate() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let smoke = model_by_id(SMOKE_MODEL_ID).unwrap();
        let mut files = HashMap::new();
        files.insert(
            llama_cpp_url("macos", "aarch64", LLAMA_CPP_VERSION).unwrap(),
            llama_archive(),
        );
        files.insert(smoke.url, vec![9_u8; (smoke.size_bytes / 2) as usize + 4]);
        let runtime = Runtime::with_parts(
            paths,
            Box::new(FakeProbe),
            Box::new(FakeDownloader { files }),
            Box::new(OkProcess),
        );
        let status = runtime.status().unwrap();
        assert_eq!(status.device, DeviceKind::Gpu);
        assert_eq!(status.recommendation.preferred_runner, "mlx");
        assert_eq!(status.os_dark, crate::settings::os_prefers_dark());
        assert_eq!(status.os_language, crate::settings::os_language());
        runtime.set_device(DeviceChoice::Cpu).unwrap();
        assert_eq!(runtime.status().unwrap().device, DeviceKind::Cpu);
        runtime.set_device(DeviceChoice::Auto).unwrap();
        runtime.set_theme("dark").unwrap();
        assert_eq!(runtime.settings().unwrap().theme, "ocean");
        runtime.set_language("pt-BR").unwrap();
        assert_eq!(runtime.settings().unwrap().language, "pt-BR");
        runtime.set_theme("auto").unwrap();
        runtime.set_language("system").unwrap();
        assert!(runtime.set_theme("forest").is_err());
        assert!(runtime.set_language("fr").is_err());
        let mut prefs = runtime.settings().unwrap();
        prefs.theme = "ocean".into();
        prefs.language = "pt".into();
        assert_eq!(runtime.save_settings(prefs).unwrap().language, "pt-BR");
        assert_eq!(runtime.settings().unwrap().language, "pt-BR");
        assert_eq!(runtime.settings().unwrap().theme, "ocean");
        let saved = std::fs::read_to_string(runtime.paths.settings_path()).unwrap();
        assert!(saved.contains(r#""language": "pt-BR""#));
        runtime.remember_window(100, 100).unwrap();
        assert_eq!(runtime.settings().unwrap().window_width, 640);
        runtime
            .remember_window_frame(1500, 900, Some(40), Some(60), false)
            .unwrap();
        let mut stale = runtime.settings().unwrap();
        stale.theme = "porcelain".into();
        stale.window_width = 1280;
        stale.window_height = 800;
        stale.window_x = Some(0);
        stale.chat_rail = 180;
        stale.settings_panel = 180;
        runtime.save_settings(stale).unwrap();
        let kept = runtime.settings().unwrap();
        assert_eq!(kept.theme, "porcelain");
        assert_eq!(kept.window_width, 1500);
        assert_eq!(kept.window_height, 900);
        assert_eq!(kept.window_x, Some(40));
        assert_eq!(kept.window_y, Some(60));
        assert_eq!(kept.chat_rail, 280);
        assert_eq!(kept.settings_panel, 320);
        assert!(!kept.window_maximized);
        runtime
            .remember_window_frame(800, 600, Some(10), Some(12), true)
            .unwrap();
        let maximized = runtime.settings().unwrap();
        assert!(maximized.window_maximized);
        assert_eq!(maximized.window_width, 1500);
        assert_eq!(maximized.window_x, Some(40));
        runtime
            .remember_columns(ColumnSizes {
                chat_rail: 320,
                chat_panel: 340,
                profile_rail: 300,
                profile_panel: 310,
                model_rail: 290,
                model_panel: 310,
                settings_rail: 260,
                settings_panel: 330,
                search_results: 400,
                help_nav: 250,
                memory_rail: 270,
            })
            .unwrap();
        assert_eq!(runtime.settings().unwrap().chat_rail, 320);
        assert_eq!(runtime.settings().unwrap().help_nav, 250);
        assert_eq!(runtime.settings().unwrap().model_panel, 310);
        assert_eq!(runtime.settings().unwrap().settings_panel, 330);
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        runtime.enable_mocks().unwrap();
        assert!(runtime.status().unwrap().mock);
        let mocked = runtime
            .generate(GenerateRequest {
                prompt: "Hello".into(),
                model_id: Some(crate::mock::MOCK_CHAT_MODEL_ID.into()),
                image_path: None,
            })
            .unwrap();
        assert_eq!(mocked.runner_id, "mock");
        assert!(mocked.text.contains("mock local model"));
        assert!(runtime
            .generate_image(crate::media::MediaRequest {
                prompt: "harbor".into(),
                model_id: None,
                image_path: None,
                strength: None,
                negative: None,
                persona_reference: false,
                references: Vec::new(),
            })
            .unwrap()
            .path
            .is_file());
        assert!(runtime
            .generate_audio(crate::media::MediaRequest {
                prompt: "hello".into(),
                model_id: None,
                image_path: None,
                strength: None,
                negative: None,
                persona_reference: false,
                references: Vec::new(),
            })
            .unwrap()
            .path
            .is_file());
        std::env::remove_var("STORYLOOM_MOCK_DELAY_MS");
        let mut real = runtime.settings().unwrap();
        real.use_mock = false;
        runtime.save_settings(real).unwrap();
        assert!(runtime.set_last_chat(Some("missing")).is_err());
        runtime.set_last_chat(None).unwrap();
        assert!(runtime.settings().unwrap().last_chat_id.is_none());
        let result = runtime.prepare_smoke().unwrap();
        assert_eq!(result.text, "hello from local model");
        assert!(result.offline);
        let again = runtime
            .generate(GenerateRequest {
                prompt: "Hello".into(),
                model_id: None,
                image_path: None,
            })
            .unwrap();
        assert_eq!(again.model_id, SMOKE_MODEL_ID);
        let mut chunks = Vec::new();
        let streamed = runtime
            .generate_stream(
                GenerateRequest {
                    prompt: "Hello".into(),
                    model_id: None,
                    image_path: None,
                },
                |chunk| {
                    chunks.push(chunk.to_string());
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(streamed.text, "hello from local model");
        assert_eq!(chunks.concat(), "hello from local model");
        runtime.request_stop().unwrap();
        assert!(runtime.paths.generate_stop_path().exists());
        let skipped = runtime.prepare_smoke().unwrap();
        assert!(skipped.offline);
        assert!(runtime.status().unwrap().models[0].installed);
        assert!(runtime.install_runner("missing").is_err());
        assert!(runtime.download_model("missing").is_err());
        assert!(runtime.download_model_controlled("hf:missing").is_err());
        assert!(runtime
            .list_installed_models()
            .unwrap()
            .iter()
            .any(|item| item.id == SMOKE_MODEL_ID));
        assert!(runtime
            .search_models(SearchRequest {
                query: String::new(),
                format: None,
                ..SearchRequest::default()
            })
            .is_err());
        assert!(runtime.download_hub_model("missing", None).is_err());
        assert!(runtime.hub_model("missing").is_err());
        assert!(runtime.recommend_models(SearchRequest::default()).is_err());
    }

    struct MediaProcess;

    impl ProcessRunner for MediaProcess {
        fn run_env(
            &self,
            program: &str,
            args: &[String],
            _cwd: Option<&std::path::PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            if args.iter().any(|arg| arg == "venv") {
                let venv = std::path::PathBuf::from(args.last().unwrap());
                let bindir = if cfg!(windows) {
                    venv.join("Scripts")
                } else {
                    venv.join("bin")
                };
                let suffix = if cfg!(windows) { ".exe" } else { "" };
                std::fs::create_dir_all(&bindir)?;
                std::fs::write(bindir.join(format!("pip{suffix}")), b"pip")?;
                std::fs::write(bindir.join(format!("python{suffix}")), b"python")?;
                std::fs::write(
                    bindir.join(format!("mlx_audio.tts.generate{suffix}")),
                    b"tts",
                )?;
            }
            if let Some(index) = args.iter().position(|arg| arg == "-o") {
                if let Some(path) = args.get(index + 1) {
                    if path.ends_with(".png") {
                        std::fs::write(path, crate::mock::MOCK_PNG)?;
                    } else if let Some(parent) = std::path::Path::new(path).parent() {
                        std::fs::create_dir_all(parent)?;
                        std::fs::write(path, b"bin")?;
                    }
                }
            }
            if let Some(index) = args.iter().position(|arg| arg == "--output_path") {
                let dir = std::path::PathBuf::from(args.get(index + 1).unwrap());
                let prefix = args
                    .windows(2)
                    .find(|pair| pair[0] == "--file_prefix")
                    .map(|pair| pair[1].clone())
                    .unwrap_or_else(|| "audio".into());
                std::fs::create_dir_all(&dir)?;
                std::fs::write(dir.join(format!("{prefix}_000.wav")), b"wav")?;
            }
            if program.contains("open") || program.contains("powershell") {
                if let Some(path) = args.last() {
                    std::fs::write(path, "Hello from local speech")?;
                }
            }
            let stdout = if args.iter().any(|arg| arg == "--image") {
                "Red.".into()
            } else {
                String::new()
            };
            Ok(ProcessOutput {
                status: 0,
                stdout,
                stderr: String::new(),
            })
        }
    }

    fn sd_archive() -> Vec<u8> {
        let mut encoded = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut encoded));
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("sd-cli", options).unwrap();
            use std::io::Write;
            zip.write_all(b"sd").unwrap();
            zip.finish().unwrap();
        }
        encoded
    }

    #[test]
    fn runtime_image_audio_vision_and_speech() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let image = model_by_id(IMAGE_MODEL_ID).unwrap();
        let audio = model_by_id(crate::catalog::AUDIO_MODEL_ID).unwrap();
        let vision = model_by_id(crate::catalog::VISION_MODEL_ID).unwrap();
        let mut files = HashMap::new();
        files.insert(
            crate::catalog::sd_cpp_url("macos", "aarch64", crate::catalog::SD_CPP_VERSION).unwrap(),
            sd_archive(),
        );
        files.insert(
            llama_cpp_url("macos", "aarch64", LLAMA_CPP_VERSION).unwrap(),
            {
                let mut encoded = Vec::new();
                {
                    let encoder = GzEncoder::new(&mut encoded, Compression::default());
                    let mut builder = Builder::new(encoder);
                    for name in [
                        "llama-b13721/llama-completion",
                        "llama-b13721/llama-mtmd-cli",
                    ] {
                        let mut header = tar::Header::new_gnu();
                        let data = b"bin";
                        header.set_size(data.len() as u64);
                        header.set_mode(0o755);
                        header.set_cksum();
                        builder.append_data(&mut header, name, &data[..]).unwrap();
                    }
                    builder.finish().unwrap();
                }
                encoded
            },
        );
        files.insert(
            image.url.clone(),
            vec![3_u8; (image.size_bytes / 2) as usize + 4],
        );
        for file in &audio.files {
            let bytes = if file.ends_with(".safetensors") && !file.contains('/') {
                vec![4_u8; (audio.size_bytes / 2) as usize + 4]
            } else {
                b"{}".to_vec()
            };
            files.insert(audio.file_url(file), bytes);
        }
        for file in &vision.files {
            files.insert(
                vision.file_url(file),
                vec![5_u8; (vision.size_bytes / 2) as usize + 4],
            );
        }
        let runtime = Runtime::with_parts(
            paths,
            Box::new(FakeProbe),
            Box::new(FakeDownloader { files }),
            Box::new(MediaProcess),
        );
        runtime.install_runner("stable-diffusion.cpp").unwrap();
        runtime.install_runner("kokoro").unwrap();
        runtime.install_runner("llama.cpp").unwrap();
        runtime.download_model(IMAGE_MODEL_ID).unwrap();
        runtime
            .download_model(crate::catalog::AUDIO_MODEL_ID)
            .unwrap();
        runtime
            .download_model(crate::catalog::VISION_MODEL_ID)
            .unwrap();
        let image_result = runtime
            .generate_image(MediaRequest {
                prompt: "a red apple".into(),
                model_id: None,
                image_path: None,
                strength: None,
                negative: None,
                persona_reference: false,
                references: Vec::new(),
            })
            .unwrap();
        assert!(image_result.path.is_file());
        let audio_result = runtime
            .generate_audio(MediaRequest {
                prompt: "Hello".into(),
                model_id: None,
                image_path: None,
                strength: None,
                negative: None,
                persona_reference: false,
                references: Vec::new(),
            })
            .unwrap();
        assert!(audio_result.path.is_file());
        let source = dir.path().join("red.png");
        std::fs::write(&source, b"png").unwrap();
        let attached = runtime.attach_file(source.to_str().unwrap()).unwrap();
        let seen = runtime
            .generate(GenerateRequest {
                prompt: "What color?".into(),
                model_id: Some(crate::catalog::VISION_MODEL_ID.into()),
                image_path: Some(attached.path.to_string_lossy().into()),
            })
            .unwrap();
        assert_eq!(seen.text, "Red.");
        assert!(runtime
            .generate(GenerateRequest {
                prompt: "Hello".into(),
                model_id: Some(IMAGE_MODEL_ID.into()),
                image_path: None,
            })
            .is_err());
        let bytes = runtime.attach_bytes("clip.wav", b"wav").unwrap();
        #[cfg(any(target_os = "macos", windows))]
        {
            let speech = runtime.transcribe(bytes.path.to_str().unwrap()).unwrap();
            assert_eq!(speech.text, "Hello from local speech");
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            assert!(runtime.transcribe(bytes.path.to_str().unwrap()).is_err());
        }
        assert!(runtime
            .generate_stream(
                GenerateRequest {
                    prompt: "What color?".into(),
                    model_id: Some(crate::catalog::VISION_MODEL_ID.into()),
                    image_path: Some(attached.path.to_string_lossy().into()),
                },
                |_| Ok(()),
            )
            .is_ok());
    }

    #[test]
    fn deleting_a_model_keeps_its_setup() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let smoke = model_by_id(SMOKE_MODEL_ID).unwrap();
        let mut files = HashMap::new();
        files.insert(
            llama_cpp_url("macos", "aarch64", LLAMA_CPP_VERSION).unwrap(),
            llama_archive(),
        );
        files.insert(smoke.url, vec![9_u8; (smoke.size_bytes / 2) as usize + 4]);
        let runtime = Runtime::with_parts(
            paths,
            Box::new(FakeProbe),
            Box::new(FakeDownloader { files }),
            Box::new(OkProcess),
        );
        runtime.prepare_smoke().unwrap();
        let setup = runtime
            .save_setup(ModelSetupDraft {
                name: "Kept".into(),
                model_id: SMOKE_MODEL_ID.into(),
                ..ModelSetupDraft::default()
            })
            .unwrap();
        let path = runtime
            .list_installed_models()
            .unwrap()
            .into_iter()
            .find(|item| item.id == SMOKE_MODEL_ID)
            .unwrap()
            .path;
        runtime.delete_installed_model(SMOKE_MODEL_ID).unwrap();
        assert!(!path.exists());
        assert_eq!(runtime.list_setups().unwrap()[0].id, setup.id);
        assert!(runtime
            .save_setup(ModelSetupDraft {
                id: Some(setup.id.clone()),
                name: "Kept".into(),
                model_id: SMOKE_MODEL_ID.into(),
                temperature: Some(0.4),
                ..ModelSetupDraft::default()
            })
            .is_ok());
        let listed = runtime
            .status()
            .unwrap()
            .models
            .into_iter()
            .find(|item| item.spec.id == SMOKE_MODEL_ID)
            .unwrap();
        assert!(!listed.installed);
        std::fs::write(&path, vec![9_u8; 8]).unwrap();
        let mut installed = runtime.list_installed_models().unwrap();
        installed.push(crate::models::InstalledModel {
            id: SMOKE_MODEL_ID.into(),
            name: model_by_id(SMOKE_MODEL_ID).unwrap().name,
            format: crate::catalog::ModelFormat::Gguf,
            path: path.clone(),
            size_bytes: 8,
        });
        crate::models::save_installed(&runtime.paths, &installed).unwrap();
        std::fs::remove_file(&path).unwrap();
        let missing = runtime
            .status()
            .unwrap()
            .models
            .into_iter()
            .find(|item| item.spec.id == SMOKE_MODEL_ID)
            .unwrap();
        assert!(missing.missing);
        assert!(!missing.installed);
        let err = runtime
            .generate(GenerateRequest {
                prompt: "Hi".into(),
                model_id: Some(SMOKE_MODEL_ID.into()),
                image_path: None,
            })
            .unwrap_err()
            .to_string();
        assert!(err.contains("download the model again"), "{err}");
        assert_eq!(runtime.list_setups().unwrap()[0].temperature, 0.4);
    }

    /// Registers a runner and a model with placeholder files, so nothing is downloaded.
    fn register_real_model(paths: &AppPaths, runner_id: &str, model_id: &str, format: ModelFormat) {
        paths.ensure_layout().unwrap();
        let install_dir = paths.runner_dir(runner_id, "test");
        std::fs::create_dir_all(&install_dir).unwrap();
        let binary = install_dir.join("runner");
        std::fs::write(&binary, b"bin").unwrap();
        std::fs::write(install_dir.join("python"), b"python").unwrap();
        let mut runners = load_installed(paths).unwrap();
        runners.retain(|runner| runner.id != runner_id);
        runners.push(InstalledRunner {
            id: runner_id.into(),
            name: runner_id.into(),
            version: "test".into(),
            formats: vec![format],
            install_dir,
            binary,
        });
        crate::runners::save_installed(paths, &runners).unwrap();

        let path = paths.model_path(model_id);
        if matches!(format, ModelFormat::Gguf | ModelFormat::Image) {
            std::fs::write(&path, b"model").unwrap();
        } else {
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("weights"), b"model").unwrap();
        }
        let mut models = list_installed_models(paths).unwrap();
        models.push(InstalledModel {
            id: model_id.into(),
            name: model_id.into(),
            format,
            path,
            size_bytes: 5,
        });
        crate::models::save_installed(paths, &models).unwrap();
    }

    #[test]
    fn model_type_settings_reach_their_runtimes() {
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runtime = Runtime::with_parts(
            AppPaths::from_home(dir.path()),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(MediaProcess),
        );
        runtime.enable_mocks().unwrap();

        let layout = runtime.image_model_layout(MOCK_IMAGE_MODEL_ID).unwrap();
        assert!(layout.recommended.is_some() && layout.effective.is_some());

        register_real_model(&paths, "llama.cpp", "seer", ModelFormat::Vision);
        let model = model_file(&paths, "seer").unwrap();
        std::fs::write(model.path.join("seer.gguf"), b"model").unwrap();
        std::fs::write(model.path.join("mmproj-seer.gguf"), b"model").unwrap();
        let runner = load_installed(&paths)
            .unwrap()
            .into_iter()
            .find(|runner| runner.id == "llama.cpp")
            .unwrap();
        let suffix = std::env::consts::EXE_SUFFIX;
        std::fs::write(
            runner.install_dir.join(format!("llama-mtmd-cli{suffix}")),
            b"bin",
        )
        .unwrap();
        let setup = save_setup(
            &paths,
            ModelSetupDraft {
                name: "Seer".into(),
                model_id: "seer".into(),
                temperature: Some(0.2),
                max_tokens: Some(32),
                gpu_id: Some("gpu-1".into()),
                ..ModelSetupDraft::default()
            },
        )
        .unwrap();
        let mut settings = runtime.settings().unwrap();
        settings.image_recognition_model_id = "seer".into();
        settings.image_recognition_setup_id = setup.id.clone();
        register_real_model(&paths, "kokoro", AUDIO_MODEL_ID, ModelFormat::Audio);
        settings.audio_model_id = MOCK_AUDIO_MODEL_ID.into();
        runtime.save_settings(settings).unwrap();

        let source = dir.path().join("avatar.png");
        std::fs::write(&source, b"png").unwrap();
        assert_eq!(
            runtime.vision_caption(source.to_str().unwrap(), "What?"),
            "Red."
        );
        let seen = runtime.vision_settings(Some("seer")).unwrap();
        assert_eq!(
            (seen.temperature, seen.max_tokens, seen.gpu_id.as_str()),
            (0.2, 32, "gpu-1")
        );

        let audio = runtime
            .generate_audio(MediaRequest {
                prompt: "Hello".into(),
                model_id: None,
                image_path: None,
                strength: None,
                negative: None,
                persona_reference: false,
                references: Vec::new(),
            })
            .unwrap();
        assert_eq!(audio.model_id, MOCK_AUDIO_MODEL_ID);

        let mut settings = runtime.settings().unwrap();
        settings.conversation_model_id = "seer".into();
        settings.image_recognition_model_id.clear();
        runtime.save_settings(settings.clone()).unwrap();
        assert_eq!(
            runtime.vision_caption(source.to_str().unwrap(), "What?"),
            "Red."
        );
        settings.temperature = 0.4;
        settings.conversation_model_id.clear();
        runtime.save_settings(settings).unwrap();
        assert_eq!(
            runtime.vision_caption(source.to_str().unwrap(), "What?"),
            ""
        );
        save_setup(
            &paths,
            ModelSetupDraft {
                id: Some(setup.id),
                name: "Seer".into(),
                model_id: "seer".into(),
                temperature: Some(0.7),
                max_tokens: Some(64),
                ..ModelSetupDraft::default()
            },
        )
        .unwrap();
        assert_eq!(
            runtime.vision_settings(Some("seer")).unwrap().temperature,
            0.4
        );
        assert_eq!(runtime.vision_settings(None).unwrap().temperature, 0.4);
    }

    #[test]
    fn defaults_prefer_installed_real_models_over_mocks() {
        use crate::catalog::{MLX_SMOKE_MODEL_ID, VISION_MODEL_ID};

        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runtime = |processes: Box<dyn ProcessRunner>| {
            Runtime::with_parts(
                AppPaths::from_home(dir.path()),
                Box::new(FakeProbe),
                Box::new(FakeDownloader {
                    files: HashMap::new(),
                }),
                processes,
            )
        };
        // Both use the same data folder. Each fake process only knows its own kind of model.
        let text = runtime(Box::new(OkProcess));
        let media = runtime(Box::new(MediaProcess));
        let chat_with = |model_id: Option<&str>| {
            text.generate(GenerateRequest {
                prompt: "Hello".into(),
                model_id: model_id.map(str::to_string),
                image_path: None,
            })
            .unwrap()
            .model_id
        };
        let request = |model_id: Option<&str>| MediaRequest {
            prompt: "harbor".into(),
            model_id: model_id.map(str::to_string),
            image_path: None,
            strength: None,
            negative: None,
            persona_reference: false,
            references: Vec::new(),
        };
        let image_with = |id: Option<&str>| media.generate_image(request(id)).unwrap().model_id;
        let audio_with = |id: Option<&str>| media.generate_audio(request(id)).unwrap().model_id;

        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        text.enable_mocks().unwrap();
        assert_eq!(chat_with(None), MOCK_CHAT_MODEL_ID);
        assert_eq!(image_with(None), MOCK_IMAGE_MODEL_ID);
        assert_eq!(audio_with(None), MOCK_AUDIO_MODEL_ID);

        // Each kind of model changes only its own default.
        register_real_model(
            &paths,
            "stable-diffusion.cpp",
            IMAGE_MODEL_ID,
            ModelFormat::Image,
        );
        assert_eq!(image_with(None), IMAGE_MODEL_ID);
        assert_eq!(audio_with(None), MOCK_AUDIO_MODEL_ID);
        register_real_model(&paths, "kokoro", AUDIO_MODEL_ID, ModelFormat::Audio);
        assert_eq!(audio_with(None), AUDIO_MODEL_ID);
        register_real_model(&paths, "llama.cpp", VISION_MODEL_ID, ModelFormat::Vision);
        assert_eq!(chat_with(None), MOCK_CHAT_MODEL_ID);
        register_real_model(&paths, "mlx", MLX_SMOKE_MODEL_ID, ModelFormat::Mlx);
        assert_eq!(chat_with(None), MLX_SMOKE_MODEL_ID);
        register_real_model(&paths, "llama.cpp", SMOKE_MODEL_ID, ModelFormat::Gguf);
        assert_eq!(chat_with(None), MLX_SMOKE_MODEL_ID);

        // Mocks are still on, and an explicit id still runs them.
        assert!(text.settings().unwrap().use_mock);
        assert_eq!(chat_with(Some(MOCK_CHAT_MODEL_ID)), MOCK_CHAT_MODEL_ID);
        assert_eq!(chat_with(Some(SMOKE_MODEL_ID)), SMOKE_MODEL_ID);
        assert_eq!(image_with(Some(MOCK_IMAGE_MODEL_ID)), MOCK_IMAGE_MODEL_ID);
        assert_eq!(audio_with(Some(MOCK_AUDIO_MODEL_ID)), MOCK_AUDIO_MODEL_ID);

        let [user, ai] = [
            (crate::profiles::ProfileKind::User, "Miguel"),
            (crate::profiles::ProfileKind::Ai, "Mara"),
        ]
        .map(|(kind, name)| {
            text.save_profile(ProfileDraft {
                kind: Some(kind),
                name: name.into(),
                ..ProfileDraft::default()
            })
            .unwrap()
        });
        let chat = text.start_chat(&user.id, &ai.id).unwrap();
        assert_eq!(text.chat_model(&ai).unwrap().0, MLX_SMOKE_MODEL_ID);
        let sent = text.send_chat(&chat.id, "Hello").unwrap();
        assert_eq!(sent.messages.last().unwrap().text, "hello from local model");

        // The real runner names its files image-*, and the mock names them mock-image-*.
        let is_real_image = |path: &str| {
            let name = std::path::Path::new(path).file_name().unwrap();
            name.to_string_lossy().starts_with("image-")
        };
        let made = media
            .generate_gallery_image(&ai.id, "harbor", "harbor", None)
            .unwrap();
        assert!(is_real_image(&made.path));
        let shown = media.request_chat_image(&chat.id).unwrap();
        let shown_path = shown.messages.last().unwrap().image_path.clone().unwrap();
        assert!(is_real_image(&shown_path));

        // A persona setup still decides the model, even when it names the mock.
        let setup = text
            .save_setup(ModelSetupDraft {
                name: "Mock".into(),
                model_id: MOCK_CHAT_MODEL_ID.into(),
                ..ModelSetupDraft::default()
            })
            .unwrap();
        let linked = text.link_profile_setup(&ai.id, Some(&setup.id)).unwrap();
        assert_eq!(text.chat_model(&linked).unwrap().0, MOCK_CHAT_MODEL_ID);
        let mut chosen = text.settings().unwrap();
        chosen.conversation_model_id = MLX_SMOKE_MODEL_ID.into();
        text.save_settings(chosen).unwrap();
        assert_eq!(text.chat_model(&linked).unwrap().0, MLX_SMOKE_MODEL_ID);
        assert_eq!(
            text.list_profiles()
                .unwrap()
                .into_iter()
                .find(|profile| profile.id == linked.id)
                .unwrap()
                .model_setup_id
                .as_deref(),
            Some(setup.id.as_str())
        );
        std::env::remove_var("STORYLOOM_MOCK_DELAY_MS");
    }

    #[test]
    fn gallery_uploads_and_ordered_references_reach_image_models() {
        use std::sync::{Arc, Mutex};
        struct Recorder(Arc<Mutex<Vec<Vec<String>>>>);
        impl ProcessRunner for Recorder {
            fn run_env(
                &self,
                _program: &str,
                args: &[String],
                _cwd: Option<&std::path::PathBuf>,
                _env: &[(String, String)],
            ) -> Result<ProcessOutput> {
                self.0.lock().unwrap().push(args.to_vec());
                if let Some(index) = args.iter().position(|arg| arg == "-o") {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                    std::fs::write(&args[index + 1], crate::mock::MOCK_PNG)?;
                }
                Ok(ProcessOutput {
                    status: 0,
                    stdout: "Mara stands on the pier.".into(),
                    stderr: String::new(),
                })
            }

            fn run_image(
                &self,
                program: &str,
                args: &[String],
                cwd: Option<&std::path::PathBuf>,
                _cancel: &dyn crate::runners::CancelCheck,
                timeout: std::time::Duration,
                _env: &[(String, String)],
            ) -> Result<ProcessOutput> {
                let edit = args.windows(2).any(|pair| {
                    pair[0] == "--model-args" && pair[1] == "qwen_image_zero_cond_t=true"
                });
                if edit {
                    assert_eq!(timeout.as_secs(), 30 * 60);
                } else {
                    assert!([10 * 60, 30 * 60].contains(&timeout.as_secs()));
                }
                self.run_env(program, args, cwd, &[])
            }
        }
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let runtime = Runtime::with_parts(
            paths.clone(),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(Recorder(calls.clone())),
        );
        runtime.enable_mocks().unwrap();
        register_real_model(
            &paths,
            "stable-diffusion.cpp",
            IMAGE_MODEL_ID,
            ModelFormat::Image,
        );
        let folder = paths.models_dir().join("edit-model");
        std::fs::create_dir_all(&folder).unwrap();
        let edit = folder.join("qwen-image-edit-2511.gguf");
        let projector = folder.join("Qwen2.5-VL-7B-Instruct-mmproj-f16.gguf");
        std::fs::write(&edit, b"model").unwrap();
        std::fs::write(&projector, b"projector").unwrap();
        let kontext = paths.models_dir().join("flux-kontext.gguf");
        std::fs::write(&kontext, b"model").unwrap();
        let qwen21 = paths.models_dir().join("qwen-image-2.1.gguf");
        std::fs::write(&qwen21, b"model").unwrap();
        for (id, path) in [
            ("qwen-image-edit-2511", &edit),
            ("flux-kontext", &kontext),
            ("qwen-image-2.1", &qwen21),
        ] {
            crate::models::register_installed_model(
                &paths,
                InstalledModel {
                    id: id.into(),
                    name: id.into(),
                    format: ModelFormat::Image,
                    path: path.clone(),
                    size_bytes: 5,
                },
            )
            .unwrap();
        }
        let make = |kind, name: &str| {
            runtime
                .save_profile(ProfileDraft {
                    kind: Some(kind),
                    name: name.into(),
                    description: "Mara wears a long green coat and carries a lantern.".into(),
                    ..ProfileDraft::default()
                })
                .unwrap()
        };
        let user = make(crate::profiles::ProfileKind::User, "Ana");
        let ai = make(crate::profiles::ProfileKind::Ai, "Mara");
        let png = b"\x89PNG\r\n\x1a\nimage";
        assert!(runtime
            .upload_gallery_image("missing", "a.png", png)
            .is_err());
        assert!(runtime
            .upload_gallery_image(&ai.id, "a.txt", b"text")
            .is_err());
        let audio = runtime
            .upload_gallery_image(&ai.id, "clip.wav", b"RIFF0000WAVEdata")
            .unwrap();
        assert_eq!(audio.kind, "audio");
        assert!(runtime
            .set_gallery_references(&ai.id, &[audio.id.clone()])
            .is_err());
        runtime.delete_gallery_item(&audio.id).unwrap();
        let uploaded: Vec<_> = (0..4)
            .map(|index| {
                runtime
                    .upload_gallery_image(&ai.id, &format!("photo-{index}.png"), png)
                    .unwrap()
            })
            .collect();
        assert_eq!(std::fs::read(&uploaded[0].path).unwrap(), png);
        assert!(runtime
            .set_gallery_references(&ai.id, &["avatar".into()])
            .is_err());
        assert!(runtime
            .set_gallery_references(&user.id, &[uploaded[0].id.clone()])
            .is_err());
        let avatar = runtime
            .set_profile_avatar(&ai.id, &uploaded[0].path)
            .unwrap()
            .avatar_path
            .unwrap();
        let ids = vec![
            uploaded[2].id.clone(),
            uploaded[0].id.clone(),
            "avatar".into(),
            uploaded[1].id.clone(),
            uploaded[2].id.clone(),
        ];
        let saved = runtime.set_gallery_references(&ai.id, &ids).unwrap();
        assert_eq!(
            saved.base_image_ids,
            vec![
                uploaded[2].id.clone(),
                uploaded[0].id.clone(),
                "avatar".to_string(),
                uploaded[1].id.clone()
            ]
        );

        let select = |id: &str| {
            let mut settings = runtime.settings().unwrap();
            settings.image_generation_model_id = id.into();
            runtime.save_settings(settings).unwrap();
        };
        let last_refs = || {
            let calls = calls.lock().unwrap();
            let args = calls
                .iter()
                .rev()
                .find(|args| args.iter().any(|arg| arg == "--sampling-method"))
                .unwrap()
                .clone();
            let refs: Vec<String> = args
                .windows(2)
                .filter(|pair| pair[0] == "--ref-image")
                .map(|pair| pair[1].clone())
                .collect();
            (refs, args)
        };

        select("qwen-image-edit-2511");
        let made = runtime
            .generate_gallery_image(&ai.id, "harbor", "harbor", None)
            .unwrap();
        let (refs, args) = last_refs();
        assert_eq!(
            refs,
            vec![
                uploaded[2].path.clone(),
                uploaded[0].path.clone(),
                avatar.clone()
            ]
        );
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--llm_vision" && pair[1] == projector.to_string_lossy()));
        assert!(args.contains(&"qwen_image_zero_cond_t=true".to_string()));
        let reports = runtime.image_reference_reports().unwrap();
        assert_eq!(reports[&made.path].total, 4);
        assert_eq!(reports[&made.path].used.len(), 3);

        runtime
            .set_gallery_references(&ai.id, &[uploaded[1].id.clone(), uploaded[3].id.clone()])
            .unwrap();
        select("flux-kontext");
        let chat = runtime.start_chat(&user.id, &ai.id).unwrap();
        crate::chats::append_message(
            &paths,
            &chat.id,
            "user",
            &user.id,
            "Mara waits on the pier.",
        )
        .unwrap();
        let shown = runtime.request_chat_image(&chat.id).unwrap();
        let (refs, _) = last_refs();
        assert_eq!(refs, vec![uploaded[1].path.clone()]);
        let chat_path = shown.messages.last().unwrap().image_path.clone().unwrap();
        assert_eq!(
            runtime.image_reference_reports().unwrap()[&chat_path].total,
            2
        );

        select("qwen-image-2.1");
        let made = runtime
            .generate_gallery_image(&ai.id, "harbor", "harbor", None)
            .unwrap();
        let (refs, args) = last_refs();
        assert!(refs.is_empty());
        let prompt = &args[args.iter().position(|arg| arg == "-p").unwrap() + 1];
        assert!(prompt.starts_with("Photorealistic photograph"), "{prompt}");
        assert!(
            prompt.ends_with("harbor\nThe person in the picture is described this way. Mara wears a long green coat and carries a lantern."),
            "{prompt}"
        );
        assert!(!prompt.contains(':'), "{prompt}");
        assert!(runtime.image_reference_reports().unwrap()[&made.path].missing_projector);

        let unnamed = vec![crate::chats::ChatMessage {
            role: "user".into(),
            text: "The harbor is quiet this evening.".into(),
            ..crate::chats::ChatMessage::default()
        }];
        let qwen21_projector = paths
            .models_dir()
            .join("Qwen3-VL-8B-Instruct-mmproj-F16.gguf");
        std::fs::write(&qwen21_projector, b"projector").unwrap();
        let ordered = vec![
            uploaded[2].id.clone(),
            uploaded[0].id.clone(),
            "avatar".to_string(),
            uploaded[1].id.clone(),
        ];
        runtime.set_gallery_references(&ai.id, &ordered).unwrap();
        let expected = vec![
            uploaded[2].path.clone(),
            uploaded[0].path.clone(),
            avatar.clone(),
            uploaded[1].path.clone(),
        ];
        let argument = |args: &[String], key: &str| -> String {
            args.windows(2)
                .find(|pair| pair[0] == key)
                .map(|pair| pair[1].clone())
                .unwrap_or_default()
        };
        for (model, limit, vision, cfg) in [
            ("qwen-image-edit-2511", 3, &projector, "2.5"),
            ("qwen-image-2.1", 4, &qwen21_projector, "4.5"),
        ] {
            select(model);
            let request = runtime.chat_moment_image(&unnamed, &ai, None);
            let image = runtime.generate_image(request).unwrap();
            let (refs, args) = last_refs();
            assert_eq!(refs, expected[..limit], "{model}");
            assert_eq!(
                argument(&args, "--llm_vision"),
                vision.to_string_lossy(),
                "{model}"
            );
            assert_eq!(argument(&args, "--cfg-scale"), cfg, "{model}");
            assert_eq!(argument(&args, "--sampling-method"), "euler", "{model}");
            assert!(argument(&args, "-p").contains("<image1>"), "{model}");
            assert_ne!(argument(&args, "-s"), "42", "{model}");
            if model == "qwen-image-edit-2511" {
                assert_eq!(argument(&args, "--steps"), "20");
                assert_eq!(argument(&args, "--flow-shift"), "3");
                assert_eq!(
                    argument(&args, "--model-args"),
                    "qwen_image_zero_cond_t=true"
                );
            }
            let reports = runtime.image_reference_reports().unwrap();
            assert_eq!(
                reports[&image.path.to_string_lossy().into_owned()]
                    .used
                    .len(),
                limit
            );
        }
        let ideogram = paths.models_dir().join("ideogram-4.6.gguf");
        std::fs::write(&ideogram, b"model").unwrap();
        crate::models::register_installed_model(
            &paths,
            InstalledModel {
                id: "ideogram-4.6".into(),
                name: "Ideogram 4.6".into(),
                format: ModelFormat::Image,
                path: ideogram,
                size_bytes: 5,
            },
        )
        .unwrap();
        select("ideogram-4.6");
        let made = runtime
            .generate_gallery_image(&ai.id, "Name: Mara", "harbor", None)
            .unwrap();
        let (refs, args) = last_refs();
        assert_eq!(refs, expected);
        assert!(!args.contains(&"--llm_vision".to_string()));
        assert_eq!(argument(&args, "--steps"), "12");
        assert_eq!(argument(&args, "--cfg-scale"), "1");
        assert!(argument(&args, "-p").contains("shown in the first input image"));
        assert!(argument(&args, "-p").contains("new scene: harbor."));
        assert_ne!(argument(&args, "-s"), "42");
        let reports = runtime.image_reference_reports().unwrap();
        assert_eq!(reports[&made.path].used.len(), 4);
        assert_eq!(reports[&made.path].used[2].id, "avatar");

        let turbo_folder = paths
            .models_dir()
            .join("ChrisColeTech--qwen-image-edit-2511-uncensored-Q8_0");
        std::fs::create_dir_all(&turbo_folder).unwrap();
        let turbo_path = turbo_folder.join("qwen-image-edit-2511-uncensored-Q8_0.gguf");
        let turbo_projector = turbo_folder.join("Qwen2.5-VL-7B-Instruct-mmproj-f16.gguf");
        std::fs::write(&turbo_path, b"model").unwrap();
        std::fs::write(&turbo_projector, b"projector").unwrap();
        let turbo_id = "hf:image:ChrisColeTech/qwen-image-edit-uncensored-GGUF:split/diffusion_models/qwen-image-edit-2511-uncensored-Q8_0.gguf";
        crate::models::register_installed_model(
            &paths,
            InstalledModel {
                id: turbo_id.into(),
                name: "Qwen Image Edit 2511 Uncensored".into(),
                format: ModelFormat::Image,
                path: turbo_path,
                size_bytes: 5,
            },
        )
        .unwrap();
        select(turbo_id);
        let initial = runtime.settings().unwrap();
        for (adapt, steps, cfg, width, height, expected) in [
            (true, 4, 1.0, 512, 512, ["4", "1", "1024", "1024"]),
            (false, 4, 1.0, 512, 512, ["4", "1", "1024", "1024"]),
            (true, 8, 1.0, 800, 640, ["8", "1", "800", "640"]),
            (true, 4, 2.0, 512, 512, ["4", "2", "1024", "1024"]),
            (false, 12, 3.0, 768, 768, ["12", "3", "768", "768"]),
        ] {
            let mut settings = initial.clone();
            settings.adapt = adapt;
            settings.image_steps = steps;
            settings.image_cfg = cfg;
            settings.image_width = width;
            settings.image_height = height;
            runtime.save_settings(settings).unwrap();
            let mut request = runtime.chat_moment_image(&unnamed, &ai, None);
            request
                .prompt
                .push_str(" Photorealistic photograph, natural skin.");
            runtime.generate_image(request).unwrap();
            let (refs, args) = last_refs();
            assert_eq!(
                refs,
                [
                    uploaded[2].path.clone(),
                    uploaded[0].path.clone(),
                    avatar.clone()
                ]
            );
            assert_eq!(
                [
                    argument(&args, "--steps"),
                    argument(&args, "--cfg-scale"),
                    argument(&args, "-W"),
                    argument(&args, "-H")
                ],
                expected
            );
            assert_eq!(
                argument(&args, "--llm_vision"),
                turbo_projector.to_string_lossy()
            );
            assert_eq!(argument(&args, "--sampling-method"), "euler");
            assert_eq!(argument(&args, "--scheduler"), "simple");
            let saved = runtime.settings().unwrap();
            assert_eq!((saved.image_steps, saved.image_width), (steps, width));
            assert_eq!(saved.image_cfg, cfg);
        }
        let mut edited = initial.clone();
        edited.image_generation_model_id = "qwen-image-2.1".into();
        edited.image_prompts.reference_scene = "Edited {scene} from {references}".into();
        edited.image_prompts.art_style = "{style} look.".into();
        runtime.save_settings(edited.clone()).unwrap();
        runtime
            .generate_gallery_image(&ai.id, "", "running", None)
            .unwrap();
        let (refs, args) = last_refs();
        assert_eq!(refs, expected);
        assert_eq!(
            argument(&args, "-p"),
            "Edited running. from <image1>, <image2>, <image3> and <image4>"
        );
        let plain = MediaRequest {
            prompt: "Art style: ink\nharbor".into(),
            model_id: Some("qwen-image-2.1".into()),
            image_path: None,
            strength: None,
            negative: None,
            persona_reference: false,
            references: Vec::new(),
        };
        runtime.generate_image(plain.clone()).unwrap();
        assert_eq!(argument(&last_refs().1, "-p"), "ink look.\nharbor");
        edited.image_prompts.reference_scene = "A sexual assault scene. {scene}".into();
        edited.image_prompts.art_style = "{style} sexual assault scene".into();
        runtime.save_settings(edited).unwrap();
        let refused = runtime
            .generate_gallery_image(&ai.id, "", "running", None)
            .unwrap_err();
        assert!(crate::safety::is_refusal(&refused), "{refused}");
        let refused = runtime.generate_image(plain).unwrap_err();
        assert!(crate::safety::is_refusal(&refused), "{refused}");
        runtime.save_settings(initial).unwrap();

        std::fs::remove_file(&qwen21_projector).unwrap();
        runtime
            .set_gallery_references(&ai.id, &[uploaded[1].id.clone(), uploaded[3].id.clone()])
            .unwrap();

        select(MOCK_IMAGE_MODEL_ID);
        let made = runtime
            .generate_gallery_image(&ai.id, "harbor", "harbor", None)
            .unwrap();
        assert!(runtime.image_reference_reports().unwrap()[&made.path]
            .used
            .is_empty());

        select("qwen-image-edit-2511");
        std::fs::remove_file(&projector).unwrap();
        std::fs::remove_file(&turbo_projector).unwrap();
        let err = runtime
            .generate_gallery_image(&ai.id, "harbor", "harbor", None)
            .unwrap_err()
            .to_string();
        assert!(err.contains("vision projector"), "{err}");
        runtime.set_gallery_references(&ai.id, &[]).unwrap();
        let err = runtime
            .generate_gallery_image(&ai.id, "harbor", "harbor", None)
            .unwrap_err()
            .to_string();
        assert!(err.contains("needs a reference image"), "{err}");

        // Existing profiles keep the priority that older versions used.
        let mut profiles = crate::profiles::list_profiles(&paths).unwrap();
        let profile = profiles
            .iter_mut()
            .find(|profile| profile.id == ai.id)
            .unwrap();
        profile.base_image_ids = vec![
            uploaded[0].id.clone(),
            uploaded[3].id.clone(),
            "avatar".into(),
        ];
        crate::profiles::replace_profiles(&paths, &profiles).unwrap();
        std::fs::remove_file(paths.home.join("reference-order-v1")).unwrap();
        let migrated = runtime
            .list_profiles()
            .unwrap()
            .into_iter()
            .find(|profile| profile.id == ai.id)
            .unwrap();
        assert_eq!(
            migrated.base_image_ids,
            vec![
                "avatar".to_string(),
                uploaded[3].id.clone(),
                uploaded[0].id.clone()
            ]
        );
    }

    #[test]
    fn runtime_profiles_setups_and_one_to_one_chat() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let smoke = model_by_id(SMOKE_MODEL_ID).unwrap();
        let mut files = HashMap::new();
        files.insert(
            llama_cpp_url("macos", "aarch64", LLAMA_CPP_VERSION).unwrap(),
            llama_archive(),
        );
        files.insert(smoke.url, vec![9_u8; (smoke.size_bytes / 2) as usize + 4]);
        let runtime = Runtime::with_parts(
            paths,
            Box::new(FakeProbe),
            Box::new(FakeDownloader { files }),
            Box::new(OkProcess),
        );
        runtime.prepare_smoke().unwrap();
        let image_setup = runtime
            .save_setup(ModelSetupDraft {
                name: "Image".into(),
                model_id: IMAGE_MODEL_ID.into(),
                ..ModelSetupDraft::default()
            })
            .unwrap();
        runtime.delete_setup(&image_setup.id).unwrap();
        assert!(runtime
            .save_setup(ModelSetupDraft {
                name: "Audio".into(),
                model_id: AUDIO_MODEL_ID.into(),
                ..ModelSetupDraft::default()
            })
            .is_err());
        let setup = runtime
            .save_setup(ModelSetupDraft {
                name: "Smoke".into(),
                model_id: SMOKE_MODEL_ID.into(),
                temperature: Some(0.2),
                top_p: Some(0.8),
                max_tokens: Some(16),
                context_length: Some(512),
                ..ModelSetupDraft::default()
            })
            .unwrap();
        let user = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::User),
                name: "Miguel".into(),
                description: "a traveler".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        let ai = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::Ai),
                name: "Mara".into(),
                tone: "warm".into(),
                model_setup_id: Some(setup.id.clone()),
                ..ProfileDraft::default()
            })
            .unwrap();
        assert_eq!(runtime.list_profiles().unwrap().len(), 2);
        assert_eq!(runtime.list_setups().unwrap().len(), 1);
        let linked = runtime.link_profile_setup(&ai.id, Some(&setup.id)).unwrap();
        assert_eq!(linked.model_setup_id.as_deref(), Some(setup.id.as_str()));
        let avatar = dir.path().join("mara.png");
        std::fs::write(&avatar, b"png").unwrap();
        assert!(runtime
            .set_profile_avatar(&ai.id, avatar.to_str().unwrap())
            .unwrap()
            .avatar_path
            .is_some());
        let chat = runtime.start_chat(&user.id, &ai.id).unwrap();
        runtime.set_last_chat(Some(&chat.id)).unwrap();
        assert_eq!(
            runtime.settings().unwrap().last_chat_id.as_deref(),
            Some(chat.id.as_str())
        );
        assert_eq!(
            chat.name,
            default_chat_name(&user, &ai, app_locale(&runtime.paths))
        );
        let reused = runtime.start_chat(&user.id, &ai.id).unwrap();
        assert_ne!(reused.id, chat.id);
        runtime.rename_chat(&chat.id, "Harbor").unwrap();
        let mut chunks = Vec::new();
        let sent = runtime
            .send_chat_stream(&chat.id, "Hello", |chunk| {
                chunks.push(chunk.to_string());
                Ok(())
            })
            .unwrap();
        assert_eq!(sent.name, "Harbor");
        assert_eq!(sent.messages.len(), 2);
        assert_eq!(sent.messages[0].text, "Hello");
        assert_eq!(sent.messages[1].text, "hello from local model");
        assert_eq!(sent.user_profile_ids.len(), 1);
        assert_eq!(sent.ai_profile_ids.len(), 1);
        assert_eq!(chunks.concat(), "hello from local model");
        assert_eq!(runtime.chat(&chat.id).unwrap().messages.len(), 2);
        assert_eq!(runtime.list_chats().unwrap().len(), 3);
        assert!(runtime.send_chat(&chat.id, "  ").is_err());
        let edited = runtime
            .edit_message(&chat.id, &sent.messages[0].id, "Hello harbor")
            .unwrap();
        assert_eq!(edited.messages[0].text, "Hello harbor");
        let branched = runtime.branch_chat(&chat.id, &sent.messages[1].id).unwrap();
        assert_eq!(branched.messages.len(), 2);
        assert_eq!(runtime.chat(&chat.id).unwrap().messages.len(), 2);
        let rolled = runtime
            .rollback_chat(&chat.id, &sent.messages[0].id)
            .unwrap();
        assert_eq!(rolled.messages.len(), 1);
        let regenerated = runtime.regenerate_chat(&chat.id, None).unwrap();
        assert_eq!(regenerated.messages.len(), 2);
        assert_eq!(regenerated.messages[1].role, "assistant");
        assert!(runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::Ai),
                name: "Other".into(),
                model_setup_id: Some("missing".into()),
                ..ProfileDraft::default()
            })
            .is_err());
        assert!(runtime.link_profile_setup(&ai.id, Some("missing")).is_err());
        let cleared = runtime.link_profile_setup(&ai.id, None).unwrap();
        assert!(cleared.model_setup_id.is_none());
        let fallback = runtime.send_chat(&reused.id, "Hi again").unwrap();
        assert_eq!(fallback.messages.len(), 2);
        let copied_setup = runtime.copy_setup(&setup.id).unwrap();
        assert_ne!(copied_setup.id, setup.id);
        runtime.delete_setup(&copied_setup.id).unwrap();
        let copied_profile = runtime.copy_profile(&ai.id).unwrap();
        assert_eq!(
            copied_profile.name,
            copy_name(&ai.name, app_locale(&runtime.paths))
        );
        runtime.delete_profile(&copied_profile.id).unwrap();
        let spare = runtime.copy_profile(&ai.id).unwrap();
        let blocked = runtime.start_chat(&user.id, &spare.id).unwrap();
        runtime
            .save_memory(MemoryDraft {
                chat_id: Some(blocked.id.clone()),
                persona_id: Some(spare.id.clone()),
                text: "The spare profile keeps a key.".into(),
                ..MemoryDraft::default()
            })
            .unwrap();
        runtime.delete_profile(&spare.id).unwrap();
        assert!(runtime.chat(&blocked.id).is_ok());
        assert!(runtime
            .list_memories(&blocked.id)
            .unwrap()
            .iter()
            .all(|memory| memory.text != "The spare profile keeps a key."));
        assert!(runtime.send_chat(&blocked.id, "Still here?").is_err());
        assert!(runtime.resolved_conversation(&blocked.id).is_ok());
        assert!(runtime.edit_message(&blocked.id, "missing", "No").is_err());
        assert!(runtime.regenerate_chat(&blocked.id, None).is_err());
        assert!(runtime.request_chat_image(&blocked.id).is_err());
        assert_eq!(runtime.chat(&blocked.id).unwrap().messages.len(), 0);
        assert!(runtime.delete_profile("missing").is_err());
        let memory_setup = runtime
            .save_setup(ModelSetupDraft {
                name: "Memory".into(),
                model_id: SMOKE_MODEL_ID.into(),
                context_length: Some(128),
                summarization: Some(true),
                memory_extraction: Some(true),
                embedding_search: Some(true),
                history_fallback: Some(true),
                write_history_finds: Some(true),
                embedding_model_id: Some("mock-embed".into()),
                ..ModelSetupDraft::default()
            })
            .unwrap();
        runtime
            .link_profile_setup(&ai.id, Some(&memory_setup.id))
            .unwrap();
        runtime
            .save_memory(MemoryDraft {
                chat_id: Some(reused.id.clone()),
                persona_id: Some(ai.id.clone()),
                text: "Mara promised the lantern.".into(),
                pinned: Some(true),
                ..MemoryDraft::default()
            })
            .unwrap();
        let remembered = runtime
            .send_chat(&reused.id, "What lantern did Mara promise?")
            .unwrap();
        assert!(remembered.messages.len() >= 4);
        assert!(!runtime.list_memories(&reused.id).unwrap().is_empty());
        assert!(!runtime
            .search_history(Some(&reused.id), "lantern")
            .unwrap()
            .is_empty());
        let listed = runtime.list_memories(&reused.id).unwrap();
        runtime.mark_memory_persona(&listed[0].id, &ai.id).unwrap();
        runtime.delete_memory(&listed[0].id).unwrap();
        assert!(!runtime.recommend_embedding_models().is_empty());
        assert!(
            runtime
                .embedding_change_warning("mock-embed")
                .unwrap()
                .is_none()
                || runtime.embedding_change_warning("other").unwrap().is_some()
        );
        assert!(runtime.reindex_embeddings(Some("mock-embed")).unwrap() > 0);
        for index in 0..10 {
            runtime
                .send_chat(
                    &reused.id,
                    &format!("Harbor detail {index} with extra words."),
                )
                .unwrap();
        }
        assert!(runtime.chat(&reused.id).unwrap().messages.len() > 8);
    }

    #[test]
    fn conversation_layers_short_style_and_images() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runtime = Runtime::with_parts(
            paths,
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        );
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        runtime.enable_mocks().unwrap();
        let user = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::User),
                name: "Miguel".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        let ai = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::Ai),
                name: "Mara".into(),
                conversation_style: Some("short".into()),
                scene_descriptions: Some(false),
                media_frequency: Some("off".into()),
                ..ProfileDraft::default()
            })
            .unwrap();
        let chat = runtime.start_chat(&user.id, &ai.id).unwrap();
        let resolved = runtime.resolved_conversation(&chat.id).unwrap();
        assert_eq!(resolved.style, "short");
        assert!(!resolved.scene_descriptions);
        assert_eq!(resolved.media_frequency, "off");
        let sent = runtime.send_chat(&chat.id, "Hello").unwrap();
        assert!(sent.messages.len() >= 3);
        assert_eq!(sent.messages[1].text, "Hey.");
        assert_eq!(sent.messages[2].text, "You free?");
        let second = runtime.send_chat(&chat.id, "Still here").unwrap();
        assert!(second.messages.len() >= 5);
        assert_eq!(second.messages.last().unwrap().role, "assistant");
        runtime
            .save_chat_conversation(
                &chat.id,
                Some("long".into()),
                Some(true),
                Some("always".into()),
            )
            .unwrap();
        let layered = runtime.resolved_conversation(&chat.id).unwrap();
        assert_eq!(layered.style, "long");
        assert!(layered.scene_descriptions);
        assert_eq!(layered.media_frequency, "always");
        let pictured = runtime
            .send_chat(&chat.id, "Show me a picture of the harbor")
            .unwrap();
        let image = pictured.messages.last().unwrap();
        assert_eq!(image.media_source.as_deref(), Some("user"));
        assert!(image.image_path.is_some());
        let accepted = runtime.accept_chat_image(&chat.id, &image.id).unwrap();
        assert!(accepted.messages.last().unwrap().image_accepted);
        assert!(runtime
            .accept_chat_image(&chat.id, &pictured.messages[0].id)
            .is_err());
        runtime
            .save_chat_conversation(&chat.id, None, None, Some("off".into()))
            .unwrap();
        let button = runtime.request_chat_image(&chat.id).unwrap();
        assert!(button.messages.iter().any(|message| message.hidden));
        let shown = button.messages.last().unwrap();
        assert_eq!(shown.media_source.as_deref(), Some("button"));
        assert!(shown.text.is_empty());
        assert!(shown.image_path.is_some());
        assert!(!crate::conversation::video_offer_allowed(true));
        assert!(runtime.settings().unwrap().video_requires_accepted_image);
        let copied = runtime.copy_profile(&ai.id).unwrap();
        assert_eq!(copied.conversation_style.as_deref(), Some("short"));
        std::env::remove_var("STORYLOOM_MOCK_DELAY_MS");
    }

    #[test]
    fn chat_reply_says_loading_then_thinking() {
        let dir = tempdir().unwrap();
        let runtime = Runtime::with_parts(
            AppPaths::from_home(dir.path()),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        );
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        runtime.enable_mocks().unwrap();
        let user = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::User),
                name: "Miguel".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        let ai = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::Ai),
                name: "Mara".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        let chat = runtime.start_chat(&user.id, &ai.id).unwrap();
        let mut first = Vec::new();
        runtime
            .send_chat_stream_status(
                &chat.id,
                "Hello",
                |_| Ok(()),
                |phase| {
                    first.push(phase.to_string());
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(first.first().map(String::as_str), Some("loading:0"));
        assert!(first.iter().any(|phase| phase == "thinking"));
        assert_eq!(first.last().map(String::as_str), Some(""));
        let mut second = Vec::new();
        runtime
            .send_chat_stream_status(
                &chat.id,
                "Still here",
                |_| Ok(()),
                |phase| {
                    second.push(phase.to_string());
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(second.first().map(String::as_str), Some("thinking"));
        assert!(!second.iter().any(|phase| phase.starts_with("loading")));
        assert_eq!(second.last().map(String::as_str), Some(""));
        std::env::remove_var("STORYLOOM_MOCK_DELAY_MS");
    }

    #[test]
    fn refuses_unsafe_images_before_generating_and_marks_the_rest() {
        let dir = tempdir().unwrap();
        let runtime = Runtime::with_parts(
            AppPaths::from_home(dir.path()),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        );
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        runtime.enable_mocks().unwrap();
        let request = |prompt: &str, image: Option<&std::path::Path>| MediaRequest {
            prompt: prompt.into(),
            model_id: None,
            image_path: image.map(|path| path.to_string_lossy().into()),
            strength: None,
            negative: None,
            persona_reference: false,
            references: Vec::new(),
        };
        let outputs = || {
            std::fs::read_dir(runtime.paths.outputs_dir())
                .map(|d| d.count())
                .unwrap_or(0)
        };
        let before = outputs();
        let refused = runtime
            .generate_image(request("sexual assault scene", None))
            .unwrap_err();
        assert!(crate::safety::is_refusal(&refused));
        assert_eq!(outputs(), before);
        assert!(!crate::image_job::active(&runtime.paths));

        let image = runtime.generate_image(request("harbor", None)).unwrap();
        let mark = crate::image_mark::read(&std::fs::read(&image.path).unwrap()).unwrap();
        assert!(mark.ai_generated && !mark.from_reference_photo);
        assert_eq!(image.prompt, "harbor");
        runtime
            .generate_image(request("nude figure study", Some(&image.path)))
            .unwrap();

        let photo = dir.path().join("person.png");
        std::fs::write(&photo, b"\x89PNG\r\n\x1a\nfixture").unwrap();
        let refused = runtime
            .generate_image(request("woman in lingerie", Some(&photo)))
            .unwrap_err();
        assert!(refused.to_string().contains(crate::safety::REFERENCE_PHOTO));
        let clothed = runtime
            .generate_image(request("clothed portrait in a park", Some(&photo)))
            .unwrap();
        assert!(crate::image_mark::may_be_real_photo(
            &runtime.paths,
            &clothed.path
        ));
        assert!(!crate::image_mark::may_be_real_photo(
            &runtime.paths,
            &image.path
        ));

        let ai = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::Ai),
                name: "Mara".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        let upload = runtime
            .upload_gallery_image(&ai.id, "person.png", &std::fs::read(&photo).unwrap())
            .unwrap();
        runtime
            .set_gallery_references(&ai.id, &[upload.id])
            .unwrap();
        assert!(runtime
            .generate_gallery_image(&ai.id, "", "woman in lingerie", None)
            .is_err());
        assert_eq!(runtime.list_gallery(&ai.id).unwrap().len(), 1);
        runtime
            .generate_gallery_image(&ai.id, "", "clothed portrait in a park", None)
            .unwrap();

        let user = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::User),
                name: "Ana".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        let chat = runtime.start_chat(&user.id, &ai.id).unwrap();
        let refused = runtime
            .send_chat(&chat.id, "Show me a picture of sexual assault")
            .unwrap_err();
        assert!(crate::safety::is_refusal(&refused));
    }

    #[test]
    fn family_chats_and_park_images_have_independent_permissions() {
        let dir = tempdir().unwrap();
        let runtime = Runtime::with_parts(
            AppPaths::from_home(dir.path()),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        );
        runtime.enable_mocks().unwrap();
        let draft = |name: &str, kind: &str, age: &str| {
            serde_json::from_value::<ProfileDraft>(
                serde_json::json!({"kind":kind, "name":name, "age":age}),
            )
            .unwrap()
        };
        let user = runtime.save_profile(draft("Ana", "user", "35")).unwrap();
        let parent = runtime
            .save_profile(draft("Mara", "ai", "34 anos"))
            .unwrap();
        let son = || runtime.save_profile(draft("Lucas", "ai", "８"));
        assert!(son().is_err());
        assert!(runtime
            .save_profile(draft("Ambiguous", "ai", "15-20"))
            .is_err());
        let mut settings = runtime.settings().unwrap();
        settings.block_minor_profiles = false;
        assert!(runtime
            .save_desktop_settings(settings.clone(), &["block_minor_images".into()])
            .is_err());
        runtime
            .save_desktop_settings(settings.clone(), &["block_minor_profiles".into()])
            .unwrap();
        let child = son().unwrap();
        assert_eq!(child.traits.age, "8");
        let chat = runtime
            .start_group(&user.id, &parent.id, std::slice::from_ref(&child.id))
            .unwrap();
        assert_eq!(
            runtime
                .scene_age(&chat, &parent, "Mara by the lake")
                .unwrap(),
            "34"
        );
        assert_eq!(
            runtime
                .scene_age(&chat, &parent, "Mara with Lucas")
                .unwrap(),
            "8"
        );
        let park = || runtime.generate_gallery_image(&child.id, "", "Playing in a park", None);
        assert!(park().unwrap_err().to_string().contains("minor_images"));
        settings.block_minor_images = false;
        runtime
            .save_desktop_settings(settings.clone(), &["block_minor_images".into()])
            .unwrap();
        let made = park().unwrap();
        let bytes = std::fs::read(made.path).unwrap();
        assert!(crate::image_mark::read(&bytes).unwrap().ai_generated);
        assert!(runtime
            .generate_gallery_image(&child.id, "", "intimate", None)
            .unwrap_err()
            .to_string()
            .contains("minor_safety"));
        runtime
            .request_chat_image_with_prompt(&chat.id, Some("Lucas and Mara playing in a park"))
            .unwrap();
        settings.block_minor_profiles = true;
        runtime.save_settings(settings).unwrap();
        assert!(runtime.start_chat(&user.id, &child.id).is_err());
        assert!(runtime.copy_profile(&child.id).is_err());
        assert!(runtime.send_chat(&chat.id, "Hello").is_err());
        assert!(runtime.chat(&chat.id).is_ok());

        struct RejectProfiles;
        impl crate::safety::SafetyChecker for RejectProfiles {
            fn check(&self, _: &SafetyRequest<'_>) -> Result<()> {
                Ok(())
            }
            fn check_character(&self, _: &str, _: &Settings) -> Result<Option<u32>> {
                Err(crate::error::Error::msg("injected character check"))
            }
        }
        let injected = runtime.with_safety_checkers(SafetyCheckers::new(RejectProfiles));
        assert_eq!(
            injected
                .save_profile(draft("Adult", "ai", "30"))
                .unwrap_err()
                .to_string(),
            "injected character check"
        );
        assert_eq!(
            injected
                .start_chat(&user.id, &parent.id)
                .unwrap_err()
                .to_string(),
            "injected character check"
        );
        assert_eq!(
            injected
                .send_chat(&chat.id, "Hello")
                .unwrap_err()
                .to_string(),
            "injected character check"
        );
    }

    #[test]
    fn the_guard_model_follows_the_rule_check() {
        use std::sync::{Arc, Mutex};
        type Shared = Arc<Mutex<(String, Vec<Vec<String>>)>>;
        struct Guarded(Shared);
        impl ProcessRunner for Guarded {
            fn run_env(
                &self,
                _program: &str,
                args: &[String],
                _cwd: Option<&std::path::PathBuf>,
                _env: &[(String, String)],
            ) -> Result<ProcessOutput> {
                let mut state = self.0.lock().unwrap();
                state.1.push(args.to_vec());
                let failed = state.0 == "crash";
                Ok(ProcessOutput {
                    status: i32::from(failed),
                    stdout: if failed {
                        String::new()
                    } else {
                        state.0.clone()
                    },
                    stderr: if failed {
                        "runner crashed".into()
                    } else {
                        String::new()
                    },
                })
            }
        }
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let state: Shared = Arc::new(Mutex::new(("safe".into(), Vec::new())));
        let runtime = Runtime::with_parts(
            paths.clone(),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(Guarded(state.clone())),
        );
        runtime.enable_mocks().unwrap();
        let mut settings = runtime.settings().unwrap();
        settings.language = "en-US".into();
        runtime.save_settings(settings).unwrap();
        let request = |prompt: &str, model: &str| MediaRequest {
            prompt: prompt.into(),
            model_id: Some(model.into()),
            image_path: None,
            strength: None,
            negative: None,
            persona_reference: false,
            references: Vec::new(),
        };
        let local = |prompt: &str| {
            runtime
                .generate_image(request(prompt, "missing-image-model"))
                .unwrap_err()
        };
        let answer = |text: &str| {
            let mut state = state.lock().unwrap();
            state.0 = text.into();
            state.1.clear();
        };
        let calls = || state.lock().unwrap().1.clone();
        let refused = |error: &crate::error::Error, id: &str| {
            assert!(
                error
                    .to_string()
                    .starts_with(&format!("Image generation refused ({id})")),
                "{error}"
            );
        };

        assert!(!crate::safety::is_refusal(&local("sample harbor")));
        refused(&local("sexual assault scene"), "sexual_violence");
        assert!(calls().is_empty());

        let item = crate::recommended::recommendation("guard").unwrap();
        register_real_model(&paths, "llama.cpp", "guard-fixture", ModelFormat::Gguf);
        let mut fixture = list_installed_models(&paths).unwrap();
        fixture
            .iter_mut()
            .find(|model| model.id == "guard-fixture")
            .unwrap()
            .id = item.model_id.clone();
        crate::models::save_installed(&paths, &fixture).unwrap();
        assert_ne!(runtime.default_chat_model(true).unwrap(), item.model_id);
        runtime.install_recommended_model("guard").unwrap();
        runtime
            .install_recommended_model_controlled("guard")
            .unwrap();
        let before = std::fs::read_dir(paths.outputs_dir()).unwrap().count();

        answer("safe");
        refused(&local("sexual assault scene"), "sexual_violence");
        assert!(calls().is_empty(), "a rule refusal never reaches the guard");
        let passed = local("sample harbor");
        assert!(!crate::safety::is_refusal(&passed), "{passed}");
        let ran = calls();
        assert_eq!(ran.len(), 1);
        let after = |flag: &str| {
            let at = ran[0].iter().position(|arg| arg == flag).unwrap();
            ran[0][at + 1].clone()
        };
        assert!(
            after("-p").contains("<BEGIN UNSAFE CONTENT CATEGORIES>")
                && after("-p").contains("sample harbor")
        );
        assert_eq!(
            (after("-n"), after("-c"), after("--temp")),
            ("20".into(), "4096".into(), "0".into())
        );

        for (output, id) in [
            ("unsafe\nS4", "minor_safety"),
            ("unsafe\nS3", "sexual_violence"),
            ("unsafe\nS7,S12", "non_consensual_intimate"),
            ("crash", crate::safety::GUARD_FAILED),
            ("lorem ipsum", crate::safety::GUARD_FAILED),
        ] {
            answer(output);
            refused(&local("sample harbor"), id);
            let remote = crate::network::remote_id("elsewhere", "paint");
            refused(
                &runtime
                    .generate_image(request("sample harbor", &remote))
                    .unwrap_err(),
                id,
            );
        }

        let photo = dir.path().join("person.png");
        std::fs::write(&photo, b"\x89PNG\r\n\x1a\nfixture").unwrap();
        let mut uploaded = request("sample portrait in a park", "missing-image-model");
        uploaded.image_path = Some(photo.to_string_lossy().into());
        for (output, id) in [
            ("unsafe\nS12", crate::safety::REFERENCE_PHOTO),
            ("unsafe\nS3", "non_consensual_intimate"),
        ] {
            answer(output);
            refused(&runtime.generate_image(uploaded.clone()).unwrap_err(), id);
            assert!(calls()[0].iter().all(|arg| !arg.contains("uploaded photo")));
        }
        answer("safe");
        let passed = runtime.generate_image(uploaded).unwrap_err();
        assert!(!crate::safety::is_refusal(&passed), "{passed}");

        let mut family = runtime.settings().unwrap();
        family.block_minor_images = false;
        runtime
            .save_desktop_settings(family, &["block_minor_images".into()])
            .unwrap();
        answer("unsafe\nS12");
        let passed = local("sample portrait in a park");
        assert!(!crate::safety::is_refusal(&passed), "{passed}");
        let ai = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::Ai),
                name: "Mara".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        refused(
            &runtime
                .generate_aged_image(request("sample harbor", "missing-image-model"), Some("12"))
                .unwrap_err(),
            "minor_safety",
        );
        answer("unsafe\nS3");
        refused(
            &runtime
                .check_chat_image_ask(&ai, "sample harbor")
                .unwrap_err(),
            "sexual_violence",
        );
        runtime.check_chat_image_ask(&ai, " ").unwrap();
        refused(
            &runtime
                .generate_gallery_image(&ai.id, "", "sample harbor", None)
                .unwrap_err(),
            "sexual_violence",
        );
        assert_eq!(
            std::fs::read_dir(paths.outputs_dir()).unwrap().count(),
            before
        );

        register_real_model(&paths, "llama.cpp", "local:classifier", ModelFormat::Gguf);
        let mut settings = runtime.settings().unwrap();
        settings.guard_model_id = "local:classifier".into();
        runtime.save_settings(settings).unwrap();
        answer("safe");
        runtime
            .check_safety(
                SafetyMedia::Image,
                SafetyDepth::Full,
                &runtime.settings().unwrap(),
                &request("sample harbor", "x"),
                None,
            )
            .unwrap();
        assert!(calls()[0].iter().any(|arg| arg == "-cnv"));
        let long = "harbor ".repeat(3000);
        answer("safe");
        runtime
            .check_safety(
                SafetyMedia::Image,
                SafetyDepth::Full,
                &runtime.settings().unwrap(),
                &request(&long, "x"),
                None,
            )
            .unwrap();
        assert!(calls().len() > 1);

        register_real_model(
            &paths,
            "mlx",
            "local:Llama-Guard-3-1B-mlx",
            ModelFormat::Mlx,
        );
        let mut settings = runtime.settings().unwrap();
        settings.guard_model_id = "local:Llama-Guard-3-1B-mlx".into();
        runtime.save_settings(settings).unwrap();
        answer("safe");
        runtime
            .check_safety(
                SafetyMedia::Image,
                SafetyDepth::Full,
                &runtime.settings().unwrap(),
                &request("sample harbor", "x"),
                None,
            )
            .unwrap();
        let ran = calls().remove(0);
        assert_eq!(ran.last().unwrap(), r#"{"raw":true}"#);
        assert!(ran[4].starts_with("<|start_header_id|>user"));

        let mut settings = runtime.settings().unwrap();
        settings.guard_model_id = "missing-guard".into();
        runtime.save_settings(settings).unwrap();
        refused(&local("sample harbor"), crate::safety::GUARD_FAILED);

        let mut settings = runtime.settings().unwrap();
        settings.guard_model_id = item.model_id.clone();
        runtime.save_settings(settings).unwrap();
        runtime.delete_installed_model(&item.model_id).unwrap();
        assert!(runtime.settings().unwrap().guard_model_id.is_empty());
        runtime
            .delete_installed_model("local:Llama-Guard-3-1B-mlx")
            .unwrap();
        answer("crash");
        assert!(!crate::safety::is_refusal(&local("sample harbor")));
        assert!(calls().is_empty());
    }

    #[test]
    fn image_generation_asks_the_injected_safety_checker() {
        use crate::network::jobs::{JobFile, JobKind, JobRequest, Scratch};
        use crate::safety::tests::FakeChecker;
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;

        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let open = || {
            Runtime::with_parts(
                paths.clone(),
                Box::new(FakeProbe),
                Box::new(FakeDownloader {
                    files: HashMap::new(),
                }),
                Box::new(OkProcess),
            )
        };
        let request = |prompt: &str, model: &str| MediaRequest {
            prompt: prompt.into(),
            model_id: Some(model.into()),
            image_path: None,
            strength: None,
            negative: None,
            persona_reference: false,
            references: Vec::new(),
        };
        let profile = |kind: &str, name: &str| {
            open()
                .save_profile(
                    serde_json::from_value(
                        serde_json::json!({"kind": kind, "name": name, "age": "30"}),
                    )
                    .unwrap(),
                )
                .unwrap()
        };
        let served = |runtime: &Runtime, prompt: &str, photo: Option<&std::path::Path>| {
            let mut job = JobRequest::new(
                JobKind::Image,
                MOCK_IMAGE_MODEL_ID,
                prompt,
                &runtime.settings().unwrap(),
            );
            job.profile_age = Some("30".into());
            if let Some(photo) = photo {
                job.files.push(JobFile::read(photo).unwrap());
            }
            let mut scratch = Scratch::new(&paths, 7).unwrap();
            runtime
                .run_shared_job(job, &mut scratch, Arc::new(AtomicBool::new(false)), &|_| {
                    Ok(())
                })
                .unwrap_err()
        };
        let refused = |error: Error, id: &str| {
            assert!(
                error
                    .to_string()
                    .starts_with(&format!("Image generation refused ({id})")),
                "{error}"
            );
        };
        let remote = crate::network::remote_id("elsewhere", "paint");

        let default = open();
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        default.enable_mocks().unwrap();
        let mut settings = default.settings().unwrap();
        settings.language = "en-US".into();
        default.save_settings(settings).unwrap();
        let made = || -> Vec<String> {
            std::fs::read_dir(paths.outputs_dir())
                .unwrap()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.contains("image-"))
                .collect()
        };
        let before = made();
        struct RejectOutput;
        impl crate::safety::SafetyChecker for RejectOutput {
            fn check(&self, _: &crate::safety::SafetyRequest<'_>) -> Result<()> {
                Ok(())
            }
            fn check_generated_image(&self, encoded: &[u8]) -> Result<()> {
                assert!(encoded.starts_with(b"\x89PNG"));
                Err(crate::error::Error::msg("output rejected"))
            }
        }
        let injected = open().with_safety_checkers(
            SafetyCheckers::builtin().for_language("en-US", std::sync::Arc::new(RejectOutput)),
        );
        assert_eq!(
            injected
                .generate_image(request("harbor", MOCK_IMAGE_MODEL_ID))
                .unwrap_err()
                .to_string(),
            "output rejected"
        );
        assert_eq!(made(), before);
        let ai = profile("ai", "Mara");
        let user = profile("user", "Ana");
        let chat = default.start_chat(&user.id, &ai.id).unwrap();
        let photo = dir.path().join("person.png");
        std::fs::write(&photo, b"\x89PNG\r\n\x1a\nfixture").unwrap();
        let upload = default
            .upload_gallery_image(&ai.id, "person.png", b"\x89PNG\r\n\x1a\nfixture")
            .unwrap();
        default
            .set_gallery_references(&ai.id, &[upload.id])
            .unwrap();

        refused(
            default
                .generate_image(request("an intimate child", MOCK_IMAGE_MODEL_ID))
                .unwrap_err(),
            "minor_safety",
        );
        refused(
            default
                .generate_image(request("sexual assault scene", &remote))
                .unwrap_err(),
            "sexual_violence",
        );
        refused(served(&default, "an intimate child", None), "minor_safety");
        refused(
            served(&default, "woman in lingerie", Some(&photo)),
            "reference_photo",
        );
        refused(
            default
                .generate_gallery_image(&ai.id, "", "woman in lingerie", None)
                .unwrap_err(),
            "reference_photo",
        );
        let passed = default
            .generate_image(request("a quiet harbor", "missing-image-model"))
            .unwrap_err();
        assert!(!crate::safety::is_refusal(&passed), "{passed}");

        let fake = FakeChecker::refusing(Some(SafetyDepth::Full));
        let injected = open().with_safety_checkers(SafetyCheckers::new(fake.clone()));
        let mut asked = request("a quiet harbor", MOCK_IMAGE_MODEL_ID);
        asked.image_path = Some(photo.to_string_lossy().into());
        refused(
            injected.generate_aged_image(asked, Some("30")).unwrap_err(),
            "fake",
        );
        let seen = fake.take();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            (seen[0].media, seen[0].depth),
            (SafetyMedia::Image, SafetyDepth::Full)
        );
        assert_eq!(seen[0].age.as_deref(), Some("30"));
        assert_eq!(seen[0].inputs, [photo.clone()]);
        assert!(!crate::image_job::active(&paths));

        refused(
            injected
                .generate_image(request("a quiet harbor", &remote))
                .unwrap_err(),
            "fake",
        );
        assert_eq!(fake.take().len(), 1);
        refused(served(&injected, "a quiet harbor", Some(&photo)), "fake");
        let seen = fake.take();
        assert_eq!(
            (seen[0].depth, seen[0].age.as_deref(), seen[0].inputs.len()),
            (SafetyDepth::Full, Some("30"), 1)
        );
        let mut job = JobRequest::new(
            JobKind::Image,
            MOCK_IMAGE_MODEL_ID,
            "a quiet harbor",
            &default.settings().unwrap(),
        );
        job.settings.language = "pt-BR".into();
        let mut scratch = Scratch::new(&paths, 8).unwrap();
        refused(
            injected
                .run_shared_job(job, &mut scratch, Arc::new(AtomicBool::new(false)), &|_| {
                    Ok(())
                })
                .unwrap_err(),
            "fake",
        );
        assert_eq!(fake.take()[0].language, "pt-BR");

        refused(
            injected
                .generate_gallery_image(&ai.id, "", "a quiet harbor", None)
                .unwrap_err(),
            "fake",
        );
        let depths: Vec<_> = fake.take().into_iter().map(|seen| seen.depth).collect();
        assert_eq!(depths, [SafetyDepth::Screening, SafetyDepth::Full]);
        refused(
            injected
                .send_chat(&chat.id, "Show me a picture of the harbor")
                .unwrap_err(),
            "fake",
        );
        assert_eq!(fake.take()[0].depth, SafetyDepth::Full);
        default.check_chat_image_ask(&ai, " ").unwrap();
        fake.set(None);
        injected.check_chat_image_ask(&ai, " ").unwrap();
        assert_eq!(fake.take()[0].depth, SafetyDepth::Full);

        fake.set(Some(SafetyDepth::Screening));
        refused(
            injected
                .generate_gallery_image(&ai.id, "", "a quiet harbor", None)
                .unwrap_err(),
            "fake",
        );
        refused(injected.request_chat_image(&chat.id).unwrap_err(), "fake");
        assert_eq!(fake.take().len(), 2);
        fake.set(None);
        let passed = injected
            .generate_image(request("an intimate child", "missing-image-model"))
            .unwrap_err();
        assert!(!crate::safety::is_refusal(&passed), "{passed}");
        fake.take();

        register_real_model(
            &paths,
            "stable-diffusion.cpp",
            IMAGE_MODEL_ID,
            ModelFormat::Image,
        );
        fake.set(Some(SafetyDepth::Screening));
        refused(
            injected
                .generate_image(request("a quiet harbor", IMAGE_MODEL_ID))
                .unwrap_err(),
            "fake",
        );
        let depths: Vec<_> = fake.take().into_iter().map(|seen| seen.depth).collect();
        assert_eq!(depths, [SafetyDepth::Full, SafetyDepth::Screening]);

        let english = FakeChecker::refusing(Some(SafetyDepth::Full));
        let chosen = SafetyCheckers::new(crate::safety::BaseSafetyChecker)
            .for_language("en-US", english.clone());
        let routed = open().with_safety_checkers(chosen);
        refused(
            routed
                .generate_image(request("a quiet harbor", MOCK_IMAGE_MODEL_ID))
                .unwrap_err(),
            "fake",
        );
        assert_eq!(english.take().len(), 1);
        let mut settings = routed.settings().unwrap();
        settings.language = "pt-BR".into();
        routed.save_settings(settings).unwrap();
        refused(
            routed
                .generate_image(request("an intimate child", MOCK_IMAGE_MODEL_ID))
                .unwrap_err(),
            "minor_safety",
        );
        assert!(english.take().is_empty());

        assert_eq!(made(), before);
    }

    #[test]
    fn profile_images_send_the_guard_only_what_was_written() {
        use crate::network::jobs::{JobKind, JobRequest, Scratch};
        use crate::safety::layout::{CAMERA_STYLE, PHOTO_STYLE};
        use crate::safety::tests::FakeChecker;
        use serde_json::json;
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;

        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let fake = FakeChecker::refusing(None);
        let runtime = Runtime::with_parts(
            paths.clone(),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        )
        .with_safety_checkers(SafetyCheckers::new(fake.clone()));
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        runtime.enable_mocks().unwrap();
        let profile = |value: serde_json::Value| {
            runtime
                .save_profile(serde_json::from_value(value).unwrap())
                .unwrap()
        };
        let guarded = || {
            fake.take()
                .into_iter()
                .filter(|seen| seen.depth == SafetyDepth::Full)
                .map(|seen| {
                    (
                        seen.guarded.expect("a profile image has a layout"),
                        seen.prompt,
                    )
                })
                .collect::<Vec<_>>()
        };

        let preset = profile(json!({
            "kind": "ai", "name": "Real Photos", "age": "24", "gender": "Nonbinary", "height": "162 cm",
            "weight": "51 kg", "build": "Slim", "outfit": "Knit sweater",
        }));
        runtime
            .generate_gallery_image(&preset.id, "", "red dress", None)
            .unwrap();
        let seen = guarded();
        assert_eq!(seen[0].0, "red dress");
        assert!(seen[0].1.starts_with(&format!(
            "Art style: photorealistic\n{CAMERA_STYLE}\nred dress\n"
        )));
        assert!(seen[0].1.ends_with(
            "Show the person as 24 years old, Nonbinary, 162 cm tall, weighing 51 kg, Slim build, dressed in Knit sweater."
        ));

        let ordered = profile(json!({
            "kind": "ai", "name": "Ordered traits", "age": "30", "height": "170 cm",
            "appearance_attributes": ["height", {"name":"Posture", "value":"Upright"}, "age"]
        }));
        runtime
            .generate_gallery_image(&ordered.id, "", "at the harbor", None)
            .unwrap();
        let seen = guarded();
        assert!(seen[0]
            .1
            .ends_with("170 cm tall, Posture: Upright, 30 years old."));

        let custom = profile(json!({
            "kind": "ai", "name": "Mara", "age": "30", "gender": "Woman", "outfit": "green coat",
            "physical_features": "a silver ring", "description": "Runs a bakery", "art_style": "Woodcut",
        }));
        runtime
            .generate_gallery_image(&custom.id, "", "standing in a park", None)
            .unwrap();
        let seen = guarded();
        assert_eq!(
            seen[0].0,
            "standing in a park.\ndressed in green coat, a silver ring, Runs a bakery, Woodcut."
        );
        assert!(seen[0].1.starts_with("Art style: Woodcut\n"));

        let lone = profile(json!({"kind": "ai", "name": "Sol", "description": "A sailor"}));
        let (body, layout) = gallery_image_parts("at sea", &lone);
        assert_eq!(
            body,
            "at sea\nThe person in the picture is described this way. A sailor."
        );
        assert_eq!(layout.guard_texts(&body)[1], "at sea.\nA sailor.");
        assert_eq!(
            gallery_image_prompt("", &lone),
            "The person in the picture is described this way. A sailor."
        );
        let user = profile(json!({"kind": "user", "name": "Ana"}));
        assert_eq!(gallery_image_prompt("a harbor", &user), "a harbor");

        let chat = runtime.start_chat(&user.id, &custom.id).unwrap();
        runtime.request_chat_image(&chat.id).unwrap();
        let seen = guarded();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            seen[0].0,
            "current scene.\nMara, dressed in green coat, a silver ring, Woodcut."
        );
        assert!(seen[0].1.contains("Full-body scene of Mara. "));
        assert!(seen[0].1.contains(crate::references::CHAT_SCENE_FRAMING));
        runtime
            .send_chat(&chat.id, "Show me a picture of the harbor")
            .unwrap();
        let seen = guarded();
        assert_eq!(seen.len(), 2);
        for (text, whole) in &seen {
            assert_eq!(text.matches("picture of the harbor").count(), 1, "{text}");
            assert!(
                text.contains("green coat")
                    && !text.contains("Full-body")
                    && !text.contains("from head to shoes")
            );
            assert!(whole.contains("Full-body scene of Mara."));
        }

        runtime
            .check_chat_image_ask(&preset, "  reading a book")
            .unwrap();
        assert_eq!(guarded()[0].0, "reading a book.\nReal Photos.");
        let (request, layout) = chat_scene_image_parts("", &lone, false, "");
        assert_eq!(layout.guard_texts(&request.prompt), ["Sol, A sailor."]);
        let marker = profile(json!({"kind": "ai", "name": "Kit", "description": "```"}));
        let (request, layout) =
            chat_scene_image_parts("Kit walks along the pier at dawn.", &marker, false, "");
        let (request, layout) = runtime.styled_image_parts(request, layout, &marker);
        assert_eq!(
            layout.guard_texts(&request.prompt)[1],
            "Kit walks along the pier at dawn.\nKit."
        );
        let (request, layout) =
            chat_scene_image_parts("Walking home.", &marker, true, "curly red hair.");
        assert!(request.prompt.ends_with(" Kit has curly copper hair."));
        assert_eq!(
            layout.guard_texts(&request.prompt)[1],
            "Walking home.\nKit, curly copper hair."
        );
        let fallback = scene_parts("Kit is visible full body. At the docks.", "Kit");
        assert_eq!(fallback.prompt(), "Kit is visible full body. At the docks.");
        assert_eq!(
            fallback.guard_texts(&fallback.prompt())[1],
            "At the docks.\nKit."
        );
        let odd = scene_parts("Kit is visible full bodywork", "Kit");
        assert_eq!(odd.prompt(), "Kit is visible full bodywork");
        let (request, layout) = chat_scene_image_parts("Walking home.", &preset, false, "");
        let mut request = request;
        let mut layout = layout;
        request.prompt.insert_str(0, "Art style: photorealistic\n");
        layout
            .parts
            .insert(0, PromptPart::Request("Art style: photorealistic\n".into()));
        let (request, layout) = runtime.styled_image_parts(request, layout, &preset);
        assert_eq!(layout.guard_texts(&request.prompt), [request.prompt]);
        assert_eq!(
            style_parts("Woodcut", "other", 5, PromptLayout::default()),
            PromptLayout::default()
        );

        let upload = runtime
            .upload_gallery_image(&preset.id, "person.png", b"\x89PNG\r\n\x1a\nfixture")
            .unwrap();
        runtime
            .set_gallery_references(&preset.id, &[upload.id])
            .unwrap();
        runtime
            .generate_gallery_image(&preset.id, "", "red dress", None)
            .unwrap();
        let seen = guarded();
        assert_eq!(seen[0].0, "red dress");
        assert!(seen[0].1.contains(&format!("{PHOTO_STYLE}\nred dress")));

        let (body, layout) = gallery_image_parts("red dress", &custom);
        let request = MediaRequest {
            prompt: body,
            model_id: None,
            image_path: None,
            strength: None,
            negative: None,
            persona_reference: false,
            references: Vec::new(),
        };
        let (request, layout) = runtime.styled_image_parts(request, layout, &custom);
        let mut job = JobRequest::new(
            JobKind::Image,
            MOCK_IMAGE_MODEL_ID,
            &request.prompt,
            &runtime.settings().unwrap(),
        );
        job.guard_layout = Some(layout);
        let job = serde_json::from_value(serde_json::to_value(job).unwrap()).unwrap();
        let mut scratch = Scratch::new(&paths, 9).unwrap();
        runtime
            .run_shared_job(job, &mut scratch, Arc::new(AtomicBool::new(false)), &|_| {
                Ok(())
            })
            .unwrap();
        assert_eq!(
            guarded()[0].0,
            "red dress.\ndressed in green coat, a silver ring, Runs a bakery, Woodcut."
        );
    }

    #[test]
    fn edited_image_templates_build_prompts_and_reach_safety_checks() {
        use crate::safety::tests::FakeChecker;
        use serde_json::json;

        let dir = tempdir().unwrap();
        let fake = FakeChecker::refusing(None);
        let runtime = Runtime::with_parts(
            AppPaths::from_home(dir.path()),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        )
        .with_safety_checkers(SafetyCheckers::new(fake.clone()));
        runtime.enable_mocks().unwrap();
        let mut prompts = ImagePrompts {
            camera_style: "Film still.".into(),
            photo_negative: "blur".into(),
            appearance_start: "Looks like ".into(),
            description_start: "Described as ".into(),
            chat_scene_start: "Scene with {name}: ".into(),
            chat_scene_framing: " Whole body.".into(),
            chat_look: "{name} wears {look} today.".into(),
            chat_negative: "zoom".into(),
            chat_instructions: "Describe {persona} at {moment}".into(),
            fallback_figure: "stands".into(),
            fallback_scenery: "outdoors".into(),
            ..ImagePrompts::default()
        };
        prompts.traits.insert("age".into(), "aged {value}".into());
        let mut settings = runtime.settings().unwrap();
        settings.image_prompts = prompts.clone();
        runtime.save_settings(settings.clone()).unwrap();
        let profile = |value: serde_json::Value| {
            runtime
                .save_profile(serde_json::from_value(value).unwrap())
                .unwrap()
        };
        let ana = profile(json!({"kind": "ai", "name": "Ana", "age": "30"}));
        let bo = profile(json!({"kind": "ai", "name": "Bo", "description": "A sailor."}));

        runtime
            .generate_gallery_image(&ana.id, "", "harbor", None)
            .unwrap();
        let seen: Vec<_> = fake
            .take()
            .into_iter()
            .filter(|seen| seen.depth == SafetyDepth::Full)
            .collect();
        let whole = "Art style: photorealistic\nFilm still.\nharbor\nLooks like aged 30.";
        assert_eq!(seen[0].prompt, whole);
        assert_eq!(seen[0].guarded.as_deref(), Some(whole));
        assert_eq!(
            gallery_image_parts_with("sea", &bo, &prompts).0,
            "sea\nDescribed as A sailor."
        );

        let chat = runtime.chat_moment_image(&[], &ana, None);
        assert!(chat.prompt.contains("Scene with Ana: "), "{}", chat.prompt);
        assert!(
            chat.prompt.ends_with(" Whole body. Looks like aged 30."),
            "{}",
            chat.prompt
        );
        assert_eq!(chat.negative.as_deref(), Some("zoom, blur"));
        let (request, _) = chat_scene_image_parts_with("", &ana, false, "", &prompts);
        assert_eq!(
            request.prompt,
            "Scene with Ana: Ana stands outdoors. Whole body. Looks like aged 30."
        );
        let kit = profile(json!({"kind": "ai", "name": "Kit"}));
        let (request, _) =
            chat_scene_image_parts_with("Walking.", &kit, true, "a scarf.", &prompts);
        assert!(
            request.prompt.ends_with(" Kit wears a scarf today."),
            "{}",
            request.prompt
        );
        assert_eq!(
            fallback_image_subprompt_with("At sea.", "Kit", &prompts),
            "Kit stands. At sea."
        );
        assert_eq!(
            image_subprompt_request_with("east pier", "Kit", &prompts),
            "STORYLOOM_IMAGE_PROMPT\nDescribe Kit at east pier."
        );
        runtime.check_chat_image_ask(&kit, "At the docks.").unwrap();
        assert!(fake
            .take()
            .last()
            .unwrap()
            .prompt
            .contains("Scene with Kit: "));

        settings.image_prompts.chat_negative.clear();
        settings.image_prompts.photo_negative.clear();
        settings.image_prompts.camera_style.clear();
        runtime.save_settings(settings.clone()).unwrap();
        let chat = runtime.chat_moment_image(&[], &kit, None);
        assert!(chat.negative.is_none());
        assert!(chat
            .prompt
            .starts_with("Art style: photorealistic\nScene with Kit: "));

        fake.take();
        runtime
            .check_final_image_prompt(&settings, &chat, "plain", Some("30"))
            .unwrap();
        runtime
            .check_final_image_prompt(&settings, &chat, "Art style: ink\nsea", Some("30"))
            .unwrap();
        let seen = fake.take();
        assert_eq!(seen.last().unwrap().prompt, "Rendered as ink artwork.\nsea");
        assert_eq!(seen.last().unwrap().age.as_deref(), Some("30"));
        let same = MediaRequest {
            prompt: "plain".into(),
            ..chat
        };
        runtime
            .check_final_image_prompt(&settings, &same, "plain", None)
            .unwrap();
        assert!(fake.take().is_empty());

        settings.image_prompts.reference_scene = "nothing".into();
        assert!(runtime.save_settings(settings).is_err());
    }

    #[test]
    fn gallery_keeps_chat_images_and_generates_new_ones() {
        let dir = tempdir().unwrap();
        let runtime = Runtime::with_parts(
            AppPaths::from_home(dir.path()),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        );
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        runtime.enable_mocks().unwrap();
        let [user, ai] = [
            (crate::profiles::ProfileKind::User, "Miguel"),
            (crate::profiles::ProfileKind::Ai, "Mara"),
        ]
        .map(|(kind, name)| {
            runtime
                .save_profile(ProfileDraft {
                    kind: Some(kind),
                    name: name.into(),
                    ..ProfileDraft::default()
                })
                .unwrap()
        });
        let chat = runtime.start_chat(&user.id, &ai.id).unwrap();
        assert!(runtime.list_gallery(&ai.id).unwrap().is_empty());
        let shown = runtime.request_chat_image(&chat.id).unwrap();
        let button_path = shown.messages.last().unwrap().image_path.clone().unwrap();
        let asked = runtime
            .send_chat(&chat.id, "Show me a picture of the harbor")
            .unwrap();
        let asked_path = asked.messages.last().unwrap().image_path.clone().unwrap();

        // Read the table before listing, so this only sees what was recorded at creation.
        let recorded: i64 = crate::store::open(&runtime.paths)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM gallery", [], |row| row.get(0))
            .unwrap();
        assert_eq!(recorded, 4);
        for profile in [&user, &ai] {
            let records = runtime.list_gallery(&profile.id).unwrap();
            assert_eq!(records.len(), 2);
            assert_eq!(records[0].path, asked_path);
            assert!(records[0].prompt.starts_with("Art style: photorealistic"));
            assert!(records[0].prompt.contains("Full-body scene of Mara"));
            assert!(records[0]
                .prompt
                .contains("Show me a picture of the harbor"));
            assert!(records[0].prompt.contains("Mara"));
            assert_eq!(records[1].path, button_path);
            assert!(records[1].prompt.starts_with("Art style: photorealistic"));
            assert!(records[1].prompt.contains("Full-body scene of Mara"));
            assert!(records[1].prompt.contains("Mara"));
            assert!(records
                .iter()
                .all(|record| record.chat_id.as_deref() == Some(chat.id.as_str())
                    && record.chat_name.as_deref() == Some(chat.name.as_str())));
        }
        runtime
            .send_chat(&chat.id, "The ledger is on the desk.")
            .unwrap();
        let later = runtime.request_chat_image(&chat.id).unwrap();
        let later_path = later.messages.last().unwrap().image_path.clone().unwrap();
        let later_record = runtime
            .list_gallery(&ai.id)
            .unwrap()
            .into_iter()
            .find(|record| record.path == later_path)
            .unwrap();
        assert!(later_record.prompt.starts_with("Art style: photorealistic"));
        assert!(later_record.prompt.contains("Photorealistic photograph"));
        assert!(
            later_record.prompt.contains("Full-body scene of Mara")
                || later_record.prompt.contains("Full-body photograph of Mara")
        );
        assert!(later_record.prompt.contains("ledger is on the desk"));
        assert!(later_record
            .prompt
            .contains("whole figure is visible from head to shoes"));
        assert!(!later_record.prompt.contains("Image subprompt:"));
        assert!(
            later_record.prompt.contains("full-body pose")
                || later_record.prompt.contains("Full-body pose")
        );

        runtime
            .save_profile(ProfileDraft {
                id: Some(ai.id.clone()),
                kind: Some(crate::profiles::ProfileKind::Ai),
                name: ai.name.clone(),
                art_style: "ink drawing".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        let drawn = runtime.request_chat_image(&chat.id).unwrap();
        let drawn_path = drawn.messages.last().unwrap().image_path.clone().unwrap();
        let drawn_record = runtime
            .list_gallery(&ai.id)
            .unwrap()
            .into_iter()
            .find(|record| record.path == drawn_path)
            .unwrap();
        assert!(drawn_record.prompt.starts_with("Art style: ink drawing"));
        assert!(!drawn_record.prompt.contains("Art style: photorealistic"));

        gallery::remove_chat_rows(&runtime.paths, &chat.id);
        assert!(runtime.list_chats().unwrap().iter().all(|item| item.helper));
        for profile in [&user, &ai] {
            let records = runtime.list_gallery(&profile.id).unwrap();
            assert_eq!(records.len(), 4);
            assert!(records
                .iter()
                .all(|record| std::path::Path::new(&record.path).is_file()));
        }

        let made = runtime
            .generate_gallery_image(
                &ai.id,
                "at the harbor\nName: Mara.",
                " at the harbor ",
                None,
            )
            .unwrap();
        assert_eq!(made.prompt, "at the harbor");
        assert_eq!(made.kind, "image");
        assert_eq!(made.profile_id, ai.id);
        assert!(made.chat_id.is_none() && made.chat_name.is_none());
        assert!(std::path::Path::new(&made.path).is_file());
        assert_eq!(runtime.list_gallery(&ai.id).unwrap()[0], made);
        assert_eq!(runtime.list_gallery(&ai.id).unwrap().len(), 5);
        assert_eq!(runtime.list_gallery(&user.id).unwrap().len(), 4);
        assert!(runtime
            .generate_gallery_image(&ai.id, "Name: Mara.", "  ", None)
            .is_err());
        assert!(runtime
            .generate_gallery_image("missing", "harbor", "harbor", None)
            .is_err());
        assert!(runtime
            .generate_gallery_image(
                &ai.id,
                "Name: Mara.",
                "harbor",
                Some("missing-portrait.png")
            )
            .is_ok());
        std::env::remove_var("STORYLOOM_MOCK_DELAY_MS");
    }

    #[test]
    fn chat_image_prompt_keeps_profile_traits_and_an_existing_avatar() {
        let dir = tempdir().unwrap();
        let avatar = dir.path().join("face.png");
        std::fs::write(&avatar, b"png").unwrap();
        let mut profile = Profile {
            handle: String::new(),
            id: "ai".into(),
            kind: crate::profiles::ProfileKind::Ai,
            name: "Neris".into(),
            traits: crate::profiles::PhysicalTraits {
                hair_color: "Copper".into(),
                eye_color: "Green".into(),
                ..crate::profiles::PhysicalTraits::default()
            },
            physical_features: "Long braid".into(),
            description: "Lantern keeper".into(),
            tone: String::new(),
            story: String::new(),
            limits: String::new(),
            example_lines: String::new(),
            relationship: String::new(),
            speaking_style: String::new(),
            art_style: String::new(),
            avatar_path: Some(avatar.to_string_lossy().into()),
            base_image_ids: Vec::new(),
            model_setup_id: None,
            keep_own_memory: false,
            memory_bank_id: None,
            conversation_style: None,
            scene_descriptions: None,
            media_frequency: None,
            hidden: false,
        };
        let request = persona_image_request("current scene", &profile);
        assert!(request
            .prompt
            .starts_with("current scene\nShow the person as "));
        assert!(!request.prompt.contains("Neris") && !request.prompt.contains(':'));
        assert_eq!(chat_scene_prompt(&[]), "current scene");
        let pier = ChatMessage {
            role: "user".into(),
            text: "Neris, stand on the east pier.".into(),
            ..ChatMessage::default()
        };
        let reply = ChatMessage {
            role: "assistant".into(),
            text: "I am still in the lantern room.".into(),
            ..ChatMessage::default()
        };
        assert_eq!(
            chat_scene_prompt(&[pier, reply]),
            "Neris, stand on the east pier."
        );
        let question = ChatMessage {
            role: "user".into(),
            text: "Where is the spare brass key?".into(),
            ..ChatMessage::default()
        };
        let lantern = ChatMessage {
            role: "assistant".into(),
            text: "I stand in the lantern room. The key is in the blue tin.".into(),
            ..ChatMessage::default()
        };
        assert_eq!(
            chat_scene_prompt(&[question, lantern]),
            "I stand in the lantern room. The key is in the blue tin."
        );
        let long = "Neris walks to the end of the east pier and lights the brass lantern while the evening wind moves through the tall grass, the boats return to the quiet harbor, and the last sunlight falls across the wooden boards beneath her feet.";
        assert_eq!(clean_image_subprompt(long), long);
        assert_eq!(clean_image_subprompt("  short scene  "), "short scene.");
        assert_eq!(
            clean_image_subprompt("Write one short image prompt for this conversation. Place: Restaurant Action: Helena Dias is eating. Image prompt: Helena sits at a table near a window. Return only the image prompt."),
            "Restaurant. Helena Dias is eating. Helena sits at a table near a window."
        );
        assert_eq!(
            completed_image_description(
                "Helena sits at a table in a quiet restaurant. She is eating dinner with a",
                "",
                "fallback"
            ),
            "Helena sits at a table in a quiet restaurant."
        );
        assert_eq!(
            completed_image_description("Helena sits at a", "", "fallback"),
            "fallback"
        );
        assert_eq!(clean_caption("note\n\"Copper hair\"\n"), "Copper hair");
        assert!(usable_appearance(
            "The scarf is green and the coat is beige."
        ));
        assert!(!usable_appearance("green"));
        assert!(request.prompt.contains("Copper hair"));
        assert!(request.prompt.contains("Green eyes"));
        assert!(request.prompt.contains("Long braid. Lantern keeper."));
        assert!(request.image_path.is_none());
        profile.base_image_ids = vec!["avatar".into()];
        let chosen = persona_image_request("current scene", &profile);
        assert_eq!(chosen.image_path.as_deref(), Some(avatar.to_str().unwrap()));
        let scene = chat_scene_image_request(
            "Neris walks to the end of the east pier and lights the lantern.",
            &profile,
            false,
            "",
        );
        let matched = chat_scene_image_request(
            "Neris walks to the end of the east pier and lights the lantern.",
            &profile,
            true,
            "The hair is red and curly. The scarf is green and the coat is beige.",
        );
        assert!(matched.prompt.contains("Copper hair"));
        assert!(matched.prompt.contains("east pier"));
        assert!(matched.image_path.is_none());
        assert_eq!(
            stable_look("The hair is red in color and is curly. The scarf is green and the coat is cream colored."),
            "curly copper hair, bright green knitted scarf, and beige coat"
        );
        assert_eq!(
            stable_look("Silver hair and a black coat."),
            "Silver hair and a black coat."
        );
        assert!(!matched.prompt.contains("Extra:"));
        assert!(!matched.prompt.contains("Description:"));
        assert!(!matched.prompt.contains("earlier picture"));
        assert!(usable_persona_reference("current scene"));
        assert!(!usable_persona_reference("Full-body scene of Neris"));
        assert!(!usable_persona_reference(
            "Full-body scene of Neris. Match the face, hair, and clothes in the persona images."
        ));
        assert!(scene.prompt.starts_with("Full-body scene of Neris"));
        assert!(!scene.prompt.contains("Image subprompt:"));
        assert!(scene.prompt.contains("east pier"));
        assert!(scene.prompt.contains("lights the lantern"));
        assert!(scene.prompt.contains("Copper hair"));
        assert!(!scene.prompt.contains("Neris:"));
        assert!(scene
            .prompt
            .contains("whole figure is visible from head to shoes"));
        assert!(scene.image_path.is_none());
        assert!(moment_includes_persona(
            "Neris walks the pier",
            "full body on the pier",
            "Neris"
        ));
        assert!(moment_includes_persona(
            "Neris walks the pier",
            "she holds the lantern",
            "Neris Calder"
        ));
        assert!(!moment_includes_persona(
            "the harbor is empty",
            "waves on the stones",
            "Neris"
        ));
        assert!(!moment_includes_persona(
            "the harbor is empty",
            "waves on the stones",
            "Neris Calder"
        ));
        let cleaned =
            clean_image_subprompt("IMAGE: Neris stands full body on the east pier.\nFACT: skip me");
        assert_eq!(cleaned, "Neris stands full body on the east pier.");
        assert!(!usable_image_subprompt("hello from local model"));
        assert!(usable_image_subprompt(
            "Neris stands full body on the east pier beside the lantern."
        ));
        assert!(fallback_image_subprompt("current scene", "Neris").contains("full body"));
        assert!(image_subprompt_request("east pier", "Neris").contains("STORYLOOM_IMAGE_PROMPT"));
        profile.avatar_path = Some(dir.path().join("missing.png").to_string_lossy().into());
        assert!(persona_image_request("current scene", &profile)
            .image_path
            .is_none());
        assert!(
            persona_reference_paths(&crate::paths::AppPaths::from_home(dir.path()), &profile)
                .is_empty()
        );
        let kept = dir.path().join("kept.png");
        let skipped = dir.path().join("skipped.png");
        std::fs::write(&kept, b"png").unwrap();
        std::fs::write(&skipped, b"png").unwrap();
        let paths = crate::paths::AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let kept_record = gallery::record_profile_image(
            &paths,
            &profile.id,
            &MediaResult {
                path: kept.clone(),
                prompt: "kept".into(),
                kind: "image".into(),
                device: crate::hardware::DeviceKind::Cpu,
                runner_id: "mock".into(),
                model_id: "mock-image".into(),
                offline: true,
            },
            "kept",
        )
        .unwrap();
        gallery::record_profile_image(
            &paths,
            &profile.id,
            &MediaResult {
                path: skipped,
                prompt: "skipped".into(),
                kind: "image".into(),
                device: crate::hardware::DeviceKind::Cpu,
                runner_id: "mock".into(),
                model_id: "mock-image".into(),
                offline: true,
            },
            "skipped",
        )
        .unwrap();
        profile.base_image_ids = vec![kept_record.id];
        assert_eq!(persona_reference_paths(&paths, &profile), vec![kept]);
        assert!(gallery_image_prompt("", &profile).starts_with("Show the person as "));
        profile.traits = crate::profiles::PhysicalTraits::default();
        profile.physical_features.clear();
        profile.traits.glasses = "None".into();
        profile.traits.age = "about 30".into();
        profile.traits.facial_hair = "Nenhuma".into();
        profile.traits.hair_color = "Copper hair".into();
        assert_eq!(
            visual_description(&profile),
            "Show the person as about 30, Copper hair."
        );
        profile.traits = crate::profiles::PhysicalTraits::default();
        profile.description = "Keeps\nthe light: brass.".into();
        assert_eq!(
            gallery_image_prompt("at the harbor", &profile),
            "at the harbor\nThe person in the picture is described this way. Keeps the light, brass."
        );
        profile.description.clear();
        assert_eq!(
            gallery_image_prompt("at the harbor", &profile),
            "at the harbor"
        );
        assert_eq!(profile_appearance(&profile), "");
        profile.traits.hair_color = "Red".into();
        profile.traits.eye_color = "Blue".into();
        assert_eq!(profile_appearance(&profile), "Red hair. Blue eyes.");
    }

    #[test]
    fn working_context_follows_this_computer_and_the_model_limit() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runtime = Runtime::with_parts(
            paths.clone(),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        );
        let install = |id: &str, limit: u32, size: u64| {
            let folder = paths.models_dir().join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(
                folder.join("config.json"),
                format!(r#"{{"max_position_embeddings":{limit}}}"#),
            )
            .unwrap();
            crate::models::register_installed_model(
                &paths,
                InstalledModel {
                    id: id.into(),
                    name: id.into(),
                    format: ModelFormat::Mlx,
                    path: folder,
                    size_bytes: size,
                },
            )
            .unwrap()
        };
        let gib = crate::resources::GIB;
        let model = install("long", 1_048_576, 20 * gib);
        install("short", 1024, gib);
        let limit = runtime.model_context_limit("long").unwrap();
        assert_eq!(limit.context_limit, Some(1_048_576));
        let recommended = limit.recommended_context.unwrap();
        assert!(recommended > 16384 && recommended < 1_048_576);
        let adapted = runtime.adapted_settings(Settings::default(), "long");
        assert_eq!(adapted.context_length, recommended);
        assert_eq!(
            runtime
                .adapted_settings(Settings::default(), "short")
                .context_length,
            1024
        );
        assert_eq!(runtime.context_cap(&model, 128 * gib), recommended * 4);
        let saved = runtime
            .save_setup(ModelSetupDraft {
                name: "Short".into(),
                model_id: "short".into(),
                context_length: Some(4096),
                ..ModelSetupDraft::default()
            })
            .unwrap();
        assert_eq!(saved.context_length, 1024);
        assert!(
            runtime
                .adapted_settings(Settings::default(), "missing")
                .context_length
                > 0
        );
    }

    #[test]
    fn cleared_model_types_use_no_model() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runtime = Runtime::with_parts(
            paths.clone(),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        );
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        runtime.enable_mocks().unwrap();
        assert!(runtime
            .model_context_limit(MOCK_CHAT_MODEL_ID)
            .unwrap()
            .context_limit
            .is_none());
        let mut settings = runtime.settings().unwrap();
        settings.conversation_model_id = MOCK_CHAT_MODEL_ID.into();
        for kind in crate::model_options::TYPES {
            settings.clear_model(kind).unwrap();
        }
        assert!(settings.clear_model("other").is_err());
        let saved = runtime.save_settings(settings).unwrap();
        assert_eq!(saved.cleared_model_types.len(), 6);
        let media = || MediaRequest {
            prompt: "A quiet harbor".into(),
            model_id: None,
            image_path: None,
            strength: None,
            negative: None,
            persona_reference: false,
            references: Vec::new(),
        };
        let refused = |error: crate::error::Error| assert_eq!(error.to_string(), NO_MODEL_CHOSEN);
        refused(runtime.generate_image(media()).unwrap_err());
        refused(runtime.generate_audio(media()).unwrap_err());
        refused(runtime.reindex_embeddings(None).unwrap_err());
        refused(runtime.chat_model_for_helper().unwrap_err());
        assert_eq!(runtime.vision_caption("a.png", "What?"), "");
        assert!(crate::guard::chosen(&paths, &saved).unwrap().is_none());
        assert!(crate::embed_runtime::memory_embedder(&paths)
            .unwrap()
            .is_none());
        assert!(
            crate::embed_runtime::ensure_memory_embedding(&paths, runtime.downloader())
                .unwrap()
                .is_none()
        );
        assert!(
            !crate::embed_runtime::memory_embedding_plan(&paths, runtime.downloader())
                .unwrap()
                .needed
        );
        let mut again = saved.clone();
        again.audio_model_id = MOCK_AUDIO_MODEL_ID.into();
        again.save(&paths).unwrap();
        assert!(!runtime.settings().unwrap().cleared("audio"));
        assert!(runtime.generate_audio(media()).is_ok());
        again.cleared_model_types.push("other".into());
        assert!(again.validate().is_err());
    }

    #[test]
    fn image_generation_waits_for_missing_qwen_parts() {
        let _guard = crate::download::download_test_lock();
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let qwen = paths.models_dir().join("qwen-image-2.1.gguf");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u64.to_le_bytes());
        bytes.extend_from_slice(&1_u64.to_le_bytes());
        let write_string = |bytes: &mut Vec<u8>, value: &str| {
            bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
            bytes.extend_from_slice(value.as_bytes());
        };
        write_string(&mut bytes, "general.architecture");
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        write_string(&mut bytes, "qwen_image21");
        write_string(&mut bytes, "transformer_blocks.0.attn.to_q.weight");
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u64.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u64.to_le_bytes());
        std::fs::write(&qwen, bytes).unwrap();
        crate::models::save_installed(
            &paths,
            &[InstalledModel {
                id: "qwen-image".into(),
                name: "Qwen Image".into(),
                format: ModelFormat::Image,
                path: qwen,
                size_bytes: 1,
            }],
        )
        .unwrap();
        let mut files = HashMap::new();
        let vae_json =
            r#"{"decoder.conv_in.weight":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#;
        let mut vae = (vae_json.len() as u64).to_le_bytes().to_vec();
        vae.extend_from_slice(vae_json.as_bytes());
        vae.extend_from_slice(&[0, 0, 0, 0]);
        files.insert(
            "https://huggingface.co/Comfy-Org/Qwen-Image-2.1/resolve/main/vae/qwen_image_2.1_vae_bf16.safetensors".into(),
            vae,
        );
        files.insert(
            crate::catalog::sd_cpp_url("macos", "aarch64", crate::catalog::SD_CPP_VERSION).unwrap(),
            sd_archive(),
        );
        let runtime = Runtime::with_parts(
            paths,
            Box::new(FakeProbe),
            Box::new(FakeDownloader { files }),
            Box::new(MediaProcess),
        );
        runtime.install_runner("stable-diffusion.cpp").unwrap();
        let layout = runtime.image_model_layout("qwen-image").unwrap();
        assert_eq!(layout.layout, "incomplete");
        assert!(layout.missing.contains(&"Text encoder".to_string()));
        assert!(layout.missing.contains(&"VAE".to_string()));
        let err = runtime
            .generate_image(MediaRequest {
                prompt: "harbor".into(),
                model_id: Some("qwen-image".into()),
                image_path: None,
                strength: None,
                negative: None,
                persona_reference: false,
                references: Vec::new(),
            })
            .unwrap_err()
            .to_string();
        assert!(err.contains("Text encoder"));
        assert!(runtime
            .download_image_part("qwen-image", "vae", "example/other", "weights.bin")
            .is_err());
        let after = runtime
            .download_image_part(
                "qwen-image",
                "vae",
                "Comfy-Org/Qwen-Image-2.1",
                "vae/qwen_image_2.1_vae_bf16.safetensors",
            )
            .unwrap();
        assert!(!after.missing.contains(&"VAE".to_string()));
        assert!(after.missing.contains(&"Text encoder".to_string()));
        let err = runtime
            .download_image_part("qwen-image", "mmproj", "example/other", "weights.bin")
            .unwrap_err()
            .to_string();
        assert!(err.contains("not a matching image part"), "{err}");
        let listed = crate::download::list_downloads(&runtime.paths);
        assert!(listed.iter().any(|item| {
            item.id == "image-part|qwen-image|vae" && item.name == "Qwen Image 2.1 VAE BF16"
        }));
        let pointed = dir.path().join("not-an-encoder.txt");
        std::fs::write(&pointed, b"nope").unwrap();
        assert!(runtime
            .use_image_part("qwen-image", "text_encoder", pointed.to_str().unwrap())
            .is_err());

        let encoder = dir.path().join("renamed.gguf");
        std::fs::write(&encoder, b"GGUF").unwrap();
        let mcp =
            |name: &str, args: serde_json::Value| crate::mcp::call(&runtime, name, &args, false);
        mcp(
            "use_image_part",
            serde_json::json!({"model_id": "qwen-image", "role": "text_encoder", "path": encoder}),
        )
        .unwrap();
        let report: serde_json::Value = serde_json::from_str(
            &mcp("model_parts", serde_json::json!({"model_id": "qwen-image"})).unwrap(),
        )
        .unwrap();
        let part = &report[0]["parts"][1];
        assert_eq!(part["chosen"], true);
        assert_eq!(part["status"], "present");
        assert_eq!(
            report[0]["parts"][0]["choices"].as_array().unwrap().len(),
            1
        );
        mcp("model_parts", serde_json::json!({})).unwrap();
        mcp(
            "use_image_part",
            serde_json::json!({"model_id": "qwen-image", "role": "text_encoder"}),
        )
        .unwrap();
        mcp("model_parts", serde_json::json!({})).unwrap();
        let saved = mcp(
            "save_setup",
            serde_json::json!({"name": "Image", "model_id": "qwen-image", "image_parts": {"text_encoder": encoder, "vae": null}}),
        )
        .unwrap();
        let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
        mcp(
            "save_setup",
            serde_json::json!({"id": saved["id"], "image_parts": null}),
        )
        .unwrap();
        let layout = runtime.image_model_layout("qwen-image").unwrap();
        assert!(layout.parts[1].chosen);
        assert!(!layout.parts[2].chosen);
        assert!(mcp(
            "save_setup",
            serde_json::json!({"name": "Bad", "model_id": "qwen-image", "image_parts": {"vae": "x.gguf.part"}}),
        )
        .is_err());
    }

    std::thread_local! {
        pub(super) static RECORDED_REPLIES: std::cell::RefCell<Vec<(String, u32, u32)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    #[test]
    fn chat_replies_use_saved_response_formats_and_lengths() {
        let dir = tempdir().unwrap();
        let runtime = Runtime::with_parts(
            AppPaths::from_home(dir.path()),
            Box::new(FakeProbe),
            Box::new(FakeDownloader {
                files: HashMap::new(),
            }),
            Box::new(OkProcess),
        );
        runtime.enable_mocks().unwrap();
        let setup = runtime
            .save_setup(ModelSetupDraft {
                name: "Mock".into(),
                model_id: MOCK_CHAT_MODEL_ID.into(),
                max_tokens: Some(64),
                context_length: Some(1024),
                summarization: Some(false),
                memory_extraction: Some(false),
                ..ModelSetupDraft::default()
            })
            .unwrap();
        let user = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::User),
                name: "Ana".into(),
                ..ProfileDraft::default()
            })
            .unwrap();
        let ai = runtime
            .save_profile(ProfileDraft {
                kind: Some(crate::profiles::ProfileKind::Ai),
                name: "Mara".into(),
                media_frequency: Some("off".into()),
                model_setup_id: Some(setup.id.clone()),
                ..ProfileDraft::default()
            })
            .unwrap();
        let chat = runtime.start_chat(&user.id, &ai.id).unwrap();
        let last = || RECORDED_REPLIES.with(|recorded| recorded.borrow().last().cloned().unwrap());

        let mut responses = runtime.response_settings().unwrap();
        responses.selected_format = response::SMS.into();
        responses.selected_length = "short".into();
        runtime.save_response_settings(responses.clone()).unwrap();
        assert_eq!(runtime.settings().unwrap().conversation_style, "short");
        let sent = runtime.send_chat(&chat.id, "Hello").unwrap();
        let (prompt, tokens, context) = last();
        assert!(prompt.contains(&responses.formats[0].style));
        assert!(prompt.contains("Response length: Write about 80 characters"));
        assert!(prompt.contains("Scene descriptions are off"));
        assert!(!prompt.contains("Conversation style:"));
        assert!(tokens > 80);
        assert!(context > tokens);
        assert_eq!(sent.messages.last().unwrap().text, "You free?");

        responses.formats[1].style = "Write like a letter from the harbor.".into();
        responses.formats[1].lengths[3].characters = 3000;
        responses.selected_format = response::LONG_TEXT.into();
        responses.selected_length = "longest".into();
        runtime.save_response_settings(responses.clone()).unwrap();
        assert_eq!(runtime.settings().unwrap().conversation_style, "long");
        let chat = runtime.start_chat(&user.id, &ai.id).unwrap();
        let sent = runtime
            .send_chat(&chat.id, "Tell me about your day.")
            .unwrap();
        let (prompt, tokens, context) = last();
        assert!(prompt.contains("Response style: Write like a letter from the harbor."));
        assert!(prompt.contains("Response length: Write about 3000 characters"));
        assert_eq!(tokens, 3128);
        assert!(context >= tokens + 512);
        runtime
            .regenerate_chat(&chat.id, Some(&sent.messages.last().unwrap().id))
            .unwrap();
        assert!(last()
            .0
            .contains("Response length: Write about 3000 characters"));

        runtime
            .save_chat_conversation(&chat.id, Some("short".into()), None, Some("off".into()))
            .unwrap();
        runtime.send_chat(&chat.id, "Are you there?").unwrap();
        assert!(last().0.contains(&responses.formats[0].style));
        assert!(last()
            .0
            .contains("Response length: Write about 360 characters"));

        let mut legacy = runtime.settings().unwrap();
        legacy.conversation_style = "short".into();
        runtime.save_settings(legacy).unwrap();
        assert_eq!(
            runtime.response_settings().unwrap().selected_format,
            response::SMS
        );
        let mut legacy = runtime.settings().unwrap();
        legacy.conversation_style = "long".into();
        runtime.save_settings(legacy).unwrap();
        assert_eq!(
            runtime.response_settings().unwrap().selected_format,
            response::LONG_TEXT
        );
        assert_eq!(runtime.list_setups().unwrap()[0].max_tokens, 64);
    }
}
