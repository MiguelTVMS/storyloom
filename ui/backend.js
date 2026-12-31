import { languageChoice } from "./settings-form.js";
import { RECOMMENDED_DEFAULTS, recommendationFor } from "./recommended.js";
import { downloadJobId, optionModel, previewOptionModels, sizeConversationPicks } from "./model-options.js";
import { PROTECTIONS, SAFETY_DEFAULTS } from "./safety.js";
import { previewMcpAccess } from "./mcp-access.js";
import { previewNetwork, previewRemoteModels } from "./network.js";
import { isExternalModel } from "./model-view.js";
import { previewSearch } from "./preview-search.js";
import { previewProviderLimit, previewProviderModels, previewProviders, previewSharingStarted } from "./conversation-providers.js";
import { previewHelperDebug } from "./helper-debug.js";
import {
  IMAGE_BUTTON_INSTRUCTION,
  modelMediaAllowed,
  pendingUserImageAsk,
  recentModelMedia,
  resolveConversation,
  SCENE_IMAGE_PROMPT,
  splitShortReplies,
  takeImageRequest,
} from "./conversation.js";
import { chatProfiles, chatReadOnly, visibleReplyTurn } from "./chat-view.js";
import { PHYSICAL_FIELDS } from "./profile-traits.js";
import { resolvedArtStyle, withArtStyle } from "./gallery.js";
import { orderedReferences } from "./gallery-references.js";

export const MOCK_REPLY =
  "*The harbor goes quiet.* The harbor stays quiet. I am a mock local model, so this reply appears one piece at a time.";
export const MOCK_REGEN_REPLY =
  "The tide turns. This is another mock reply, so regenerate can show a new line.";
export const MOCK_SHORT_REPLY = "Hey.\n\nYou free?";

const PREVIEW_USER = {
  id: "user-miguel",
  kind: "user",
  name: "Miguel",
  physical_features: "",
  description: "A traveler stopping at the harbor.",
  tone: "",
  story: "",
  limits: "",
  example_lines: "",
  relationship: "",
  speaking_style: "",
  art_style: "",
  avatar_path: null,
  model_setup_id: null,
  memory_bank_id: null,
};

const PREVIEW_AI = {
  id: "ai-mara", handle: "mara",
  kind: "ai",
  name: "Mara",
  physical_features: "Dark hair",
  description: "A local AI profile used to show the chat layout.",
  tone: "Warm",
  story: "",
  limits: "",
  example_lines: "",
  relationship: "Harbor companion",
  speaking_style: "Short sentences",
  art_style: "",
  avatar_path: null,
  model_setup_id: "setup-smoke",
  keep_own_memory: false,
  memory_bank_id: "bank-mara",
  conversation_style: null,
  scene_descriptions: null,
  media_frequency: null,
};

function previewSpeechPlan(state) {
  const local = state.settings.speech_engine === "local";
  return {
    engine: local ? "local" : "os",
    os_available: true,
    local_installed: Boolean(state.speechInstalled),
    needs_download: local && !state.speechInstalled,
    model_name: "Cohere Transcribe 2.0 Nano",
    size_bytes: 473022432,
  };
}

function previewDownload() {
  return { id: null, state: "idle", bytes: 0, total: 0, error: null, timer: null, reject: null, resolve: null };
}

function previewDownloadRecord(download) {
  if (!download.id || download.state === "idle") return null;
  return {
    id: download.id,
    name: download.id === "smollm2-135m-instruct-q4" ? "SmolLM2 135M Instruct Q4_K_M" : download.id,
    state: download.state,
    bytes: download.bytes,
    total: download.total,
    error: download.error,
    resume: download.resume || null,
    finished_at: download.state === "complete" ? (download.finished_at || Date.now()) : null,
  };
}

function previewDownloadVisible(record, now) {
  if (!record || record.state !== "complete") return Boolean(record);
  return Number(record.finished_at || 0) > 0 && now - record.finished_at < 8000;
}

function rememberPreviewDownload(state) {
  const record = previewDownloadRecord(state.download);
  if (!record) return;
  state.downloads = [record, ...(state.downloads || []).filter((item) => item.id !== record.id)].slice(0, 20);
}

function previewState() {
  return {
    download: previewDownload(),
    downloads: [],
    settings: {
      device: "auto",
      temperature: 0.7,
      top_p: 0.9,
      max_tokens: 64,
      context_length: 2048,
      image_steps: 4,
      image_cfg: 1,
      image_width: 512,
      image_height: 512,
      image_seed: 42,
      audio_voice: "af_heart",
      audio_speed: 1,
      theme: "system",
      language: "system",
      last_chat_id: "chat-harbor",
      window_width: 1280,
      window_height: 800,
      window_x: null,
      window_y: null,
      window_maximized: false,
      window_state: null,
      disclaimer_ack: false,
      use_mock: true,
      conversation_style: "long",
      scene_descriptions: true,
      media_frequency: "sometimes",
      video_requires_accepted_image: true,
      adapt: true,
      art_style: "photorealistic",
      top_k: 40,
      memory_limit_gb: 0,
      speculative_decoding: false,
      speculative_draft_model: "",
      autofit_min_context: 2048,
      omlx_prompt_cache_gib: 0,
      guardrails: "balanced",
      guardrail_memory_gb: 0,
      runtime_gguf: "llama.cpp",
      runtime_mlx: "mlx",
      runtime_image: "stable-diffusion.cpp",
      runtime_audio: "kokoro",
      runtime_vision: "llama.cpp",
      chat_rail: 280,
      chat_panel: 300,
      profile_rail: 280,
      profile_panel: 300,
      model_rail: 280,
      model_panel: 300,
      settings_rail: 280,
      settings_panel: 320,
      search_results: 420,
      help_nav: 260,
      memory_rail: 280,
      memory_instructions: "After each reply, keep lasting facts the user stated. Use one short present-tense line for each fact.\nDo not copy the reply or an internal id. Do not store a passing action, a scene beat, or a reply-like line.\nUse the profile name and the user's name. Do not call the character by the model name.\nIf a lasting fact or the place changed, write the new fact and mark the earlier fact past.\nIf a fact already exists, update that line.\nOn cleanup, merge duplicates, keep lasting facts, keep an earlier lasting fact as past, and drop passing actions, scene beats, and repeated reply lines.",
      conversation_model_id: "",
      conversation_setup_id: "",
      conversation_chosen: false,
      image_recognition_model_id: "",
      image_recognition_setup_id: "",
      image_generation_model_id: "",
      image_generation_setup_id: "",
      embedding_model_id: "",
      embedding_setup_id: "",
      audio_model_id: "",
      cleared_model_types: [],
      web_search_enabled: true,
      duckduckgo_search_enabled: true,
      brave_search_enabled: false,
      brave_api_key: "",
      helper_debug: false,
      logging_enabled: true,
      log_level: "info",
      log_disable_privacy: false,
      log_max_mib: 16,
      speech_engine: "auto",
      speech_language: "auto",
      ...RECOMMENDED_DEFAULTS,
      ...structuredClone(SAFETY_DEFAULTS),
    },
    profiles: clone([PREVIEW_USER, PREVIEW_AI]),
    banks: [
      { id: "bank-mara", name: "Mara", created_at: 2 },
    ],
    bankSummaries: [
      { id: "summary-1", bank_id: "bank-mara", text: "Mara keeps the harbor lantern lit.", created_at: 1 },
    ],
    setups: [
      {
        id: "setup-smoke",
        name: "Harbor",
        model_id: "smollm2-135m-instruct-q4",
        temperature: 0.7,
        top_p: 0.9,
        max_tokens: 64,
        context_length: 2048,
        summarization: false,
        memory_extraction: false,
        embedding_search: false,
        history_fallback: false,
        compression_prompt: "Summarize this stretch of the story. Focus on character status: who is present, where they are, what changed for the character, and what is still open. Keep names and concrete details.",
      },
    ],
    memories: [
      {
        id: "mem-1",
        chat_id: "chat-harbor",
        persona_id: "ai-mara",
        scope: "chat",
        kind: "fact",
        text: "Mara keeps a lantern on the harbor wall.",
        pinned: true,
        user_edited: true,
        origin: "user",
        superseded_by: null,
        stale: false,
        created_at: 1,
        source_message_ids: ["msg-1"],
        bank_id: "bank-mara",
      },
      {
        id: "mem-2",
        chat_id: "chat-harbor",
        persona_id: "ai-mara",
        scope: "chat",
        kind: "fact",
        text: "Mara used to keep the lantern in the boat.",
        pinned: false,
        user_edited: false,
        origin: "model",
        superseded_by: "mem-1",
        stale: false,
        created_at: 0,
        source_message_ids: ["msg-1"],
        bank_id: "bank-mara",
      },
    ],
    chats: [
      {
        id: "helper-chat",
        name: "Setup",
        helper: true,
        user_profile_ids: ["helper-user"],
        ai_profile_ids: ["helper-persona"],
        conversation_style: null,
        scene_descriptions: null,
        media_frequency: null,
        messages: [],
      },
      {
        id: "chat-harbor",
        name: "Miguel and Mara",
        user_profile_ids: ["user-miguel"],
        ai_profile_ids: ["ai-mara"],
        conversation_style: null,
        scene_descriptions: null,
        media_frequency: null,
        messages: [
          {
            id: "msg-1",
            role: "assistant",
            speaker_id: "ai-mara",
            text: "The harbor lights are on. Where should we start?",
            created_at: Date.now() - 12 * 60000,
          },
          {
            id: "msg-2",
            role: "user",
            speaker_id: "user-miguel",
            text: "Stay by the water and tell me what you see.",
            created_at: Date.now() - 9 * 60000,
          },
          {
            id: "msg-3",
            role: "assistant",
            speaker_id: "ai-mara",
            text: "A quiet boat is crossing the dark water.",
            created_at: Date.now() - 8 * 60000,
          },
        ],
      },
    ],
  };
}

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function previewImageSettings(s) {
  const recommended = { steps: 20, cfg: 6, width: 512, height: 512 };
  const sampling = s.image_steps === 4 && s.image_cfg === 1 ? recommended : { steps: s.image_steps, cfg: s.image_cfg };
  const size = s.image_width === 512 && s.image_height === 512 ? recommended : { width: s.image_width, height: s.image_height };
  return { recommended, effective: { steps: sampling.steps, cfg: sampling.cfg, width: size.width, height: size.height } };
}

export function createPreviewBackend(seed) {
  const state = seed && seed.chats ? clone(seed) : previewState();
  let grants = [];
  state.stopped = false;
  if (seed && seed.fresh) state.fresh = true;
  state.delayMs = seed && seed.delayMs != null ? seed.delayMs : 40;

  function sleep(ms) {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }

  function nextId(prefix) {
    state.seq = (state.seq || 10) + 1;
    return `${prefix}-${state.seq}`;
  }

  function previewBankForChat(chatId, personaId) {
    const chat = state.chats.find((item) => item.id === chatId);
    const profileId = personaId || (chat && chat.ai_profile_ids && chat.ai_profile_ids[0]);
    const profile = state.profiles.find((item) => item.id === profileId);
    return profile && profile.memory_bank_id ? profile.memory_bank_id : null;
  }

  function copyPreviewBank(bankId) {
    const source = (state.banks || []).find((bank) => bank.id === bankId);
    if (!source) throw new Error("memory bank was not found");
    const bank = { id: nextId("bank"), name: `${source.name} copy`, created_at: Date.now() };
    state.banks.push(bank);
    (state.memories || []).filter((memory) => memory.bank_id === source.id).forEach((memory) => {
      state.memories.push({ ...clone(memory), id: nextId("memory"), bank_id: bank.id });
    });
    state.bankSummaries = state.bankSummaries || [];
    state.bankSummaries.filter((summary) => summary.bank_id === source.id).forEach((summary) => {
      state.bankSummaries.push({ ...clone(summary), id: nextId("summary"), bank_id: bank.id });
    });
    return bank;
  }

  function messageIndex(chat, messageId) {
    const index = chat.messages.findIndex((message) => message.id === messageId);
    if (index < 0) throw new Error(`message ${messageId} was not found`);
    return index;
  }

  function personaFor(chat) {
    return chatProfiles(chat, state.profiles).ai;
  }

  function resolvedFor(chat) {
    return resolveConversation(state.settings, personaFor(chat), chat);
  }

  function replyFor(chat) {
    const resolved = resolvedFor(chat);
    let reply = state.generations > 1 ? MOCK_REGEN_REPLY : MOCK_REPLY;
    if (resolved.style === "short") reply = MOCK_SHORT_REPLY;
    if (resolved.media_frequency === "always" && state.generations <= 1) {
      reply = `${reply}\nIMAGE: lantern on the harbor wall`;
    }
    return reply;
  }

  function lastUserText(messages) {
    const asked = messages.filter((message) => message.role === "user" && !message.hidden).at(-1);
    return asked ? asked.text : SCENE_IMAGE_PROMPT;
  }

  function chatScenePrompt(messages) {
    const visible = messages.filter((message) => !message.hidden && String(message.text || "").trim());
    const asked = [...visible].reverse().find((message) => message.role === "user");
    const moment = asked ? asked.text.trim() : (visible.at(-1)?.text.trim() || SCENE_IMAGE_PROMPT);
    return `Full-body scene of the persona. Full-body pose with the surrounding scenery visible. ${moment}`;
  }

  function styledChatPrompt(chat, messages) {
    const ai = state.profiles.find((profile) => profile.id === chat.ai_profile_ids[0]);
    return withArtStyle(chatScenePrompt(messages), resolvedArtStyle(ai, state.settings));
  }

  function addGalleryRecord(record) {
    const saved = { id: nextId("gallery"), kind: "image", chat_id: null, chat_name: null, ...record };
    state.gallery = [...(state.gallery || []), saved];
    return saved;
  }

  function previewGeneration(prompt, style) {
    const s = state.settings;
    const values = { steps: s.image_steps, guidance: s.image_cfg, width: s.image_width, height: s.image_height, seed: s.image_seed, art_style: style, templates: "default" };
    return {
      model_id: "mock-image", model_name: "Mock Image", runner: "mock", device: "cpu", remote: false, machine: "", prompt,
      settings: Object.entries(values).map(([key, value]) => ({ key, value: String(value) })),
    };
  }

  // Every preview image uses the same placeholder file, so the time tells two images apart.
  function recordChatImage(chat, message, prompt) {
    const createdAt = message.created_at || 0;
    [...chat.user_profile_ids, ...chat.ai_profile_ids].forEach((profileId) => {
      const removed = (state.gallery_removed || []).some((item) => item.profile_id === profileId && item.path === message.image_path);
      if (removed) return;
      const known = (state.gallery || []).some((record) =>
        record.profile_id === profileId && record.path === message.image_path && record.created_at === createdAt);
      if (known) return;
      addGalleryRecord({
        profile_id: profileId,
        path: message.image_path,
        prompt,
        chat_id: chat.id,
        chat_name: chat.name,
        created_at: createdAt,
        generation: previewGeneration(prompt, resolvedArtStyle(state.profiles.find((item) => item.id === chat.ai_profile_ids[0]), state.settings)),
      });
    });
  }

  function recordStoredChatImages() {
    state.chats.forEach((chat) => chat.messages.forEach((message, index) => {
      if (!message.image_path) return;
      const prompts = {
        button: styledChatPrompt(chat, chat.messages.slice(0, index)),
        user: styledChatPrompt(chat, chat.messages.slice(0, index)),
        model: styledChatPrompt(chat, chat.messages.slice(0, index)),
      };
      recordChatImage(chat, message, prompts[message.media_source] || "");
    }));
  }

  async function replyToChat(chat, onChunk, onStatus) {
    state.generations = (state.generations || 0) + 1;
    if (onStatus) {
      if (state.warmUntil && state.warmUntil > Date.now()) onStatus("thinking");
      else {
        onStatus("loading:0");
        onStatus("loading:42");
        onStatus("loading:100");
        onStatus("thinking");
      }
    }
    const pair = chatProfiles(chat, state.profiles);
    const userName = (pair.user && pair.user.name) || "";
    const aiName = (pair.ai && pair.ai.name) || "";
    let raw = "";
    let shown = "";
    const generated = await streamText("Hello", (chunk) => {
      if (onStatus) onStatus("");
      raw += chunk;
      const view = visibleReplyTurn(raw, userName, aiName, false);
      if (view.ended) state.stopped = true;
      if (onChunk && view.text.startsWith(shown) && view.text.length > shown.length) {
        onChunk(view.text.slice(shown.length));
      }
      shown = view.text;
    }, replyFor(chat));
    const finished = visibleReplyTurn(generated.text, userName, aiName, true);
    if (onChunk && finished.text.startsWith(shown) && finished.text.length > shown.length) {
      onChunk(finished.text.slice(shown.length));
    }
    const resolved = resolvedFor(chat);
    const parsed = takeImageRequest(finished.text);
    const asked = pendingUserImageAsk(chat.messages);
    const recent = recentModelMedia(chat.messages);
    const allowModel = modelMediaAllowed(resolved.media_frequency, recent.images, recent.turns);
    let imagePath = null;
    let mediaSource = null;
    if (asked) {
      imagePath = "mock-image.png";
      mediaSource = "user";
    } else if (parsed.prompt && allowModel) {
      imagePath = "mock-image.png";
      mediaSource = "model";
    }
    const text = parsed.text;
    if (!text && !imagePath) return clone(chat);
    const imagePrompt = imagePath ? styledChatPrompt(chat, chat.messages) : null;
    const parts = resolved.style === "short" && text ? splitShortReplies(text) : [text];
    parts.forEach((part, index) => {
      const last = index === parts.length - 1;
      chat.messages.push({
        id: nextId("msg"),
        created_at: Date.now(),
        role: "assistant",
        speaker_id: pair.ai?.id || chat.ai_profile_ids[0],
        text: part,
        hidden: false,
        image_path: last ? imagePath : null,
        media_source: last ? mediaSource : null,
        image_accepted: false,
      });
    });
    if (imagePath) recordChatImage(chat, chat.messages.at(-1), imagePrompt);
    state.warmUntil = Date.now() + 5 * 60 * 1000;
    if (onStatus) onStatus("");
    return clone(chat);
  }

  async function streamText(prompt, onChunk, reply = MOCK_REPLY) {
    if (!String(prompt || "").trim()) throw new Error("prompt is empty");
    state.stopped = false;
    let text = "";
    const chunks = String(reply).includes("\n")
      ? String(reply).split(/(\n)/).filter((part) => part !== "")
      : String(reply).split(" ").map((word, index) => (index === 0 ? word : ` ${word}`));
    for (let index = 0; index < chunks.length; index += 1) {
      if (state.stopped) {
        return { text, stopped: true, runner_id: "mock", model_id: "mock-chat", offline: true };
      }
      const chunk = chunks[index];
      text += chunk;
      if (onChunk) onChunk(chunk);
      if (state.delayMs) await sleep(state.delayMs);
    }
    return { text, stopped: false, runner_id: "mock", model_id: "mock-chat", offline: true };
  }

  function chatById(id) {
    const chat = state.chats.find((item) => item.id === id);
    if (!chat) throw new Error(`chat ${id} was not found`);
    return chat;
  }

  function requireWritableChat(chat) {
    if (chatReadOnly(chat, state.profiles)) {
      throw new Error("this chat is read-only because a profile was deleted");
    }
  }

  const backend = {
    preview: true,
    async invoke(cmd, args = {}) {
      switch (cmd) {
        case "machine_stats":
          return {
            free_memory_bytes: 8 * 1024 ** 3,
            total_memory_bytes: 16 * 1024 ** 3,
            app_memory_bytes: 420 * 1024 ** 2,
            app_cpu_percent: 6,
            cpu_percent: 12,
            cpu_user_percent: 8,
            cpu_system_percent: 4,
            gpu_percent: 5,
            gpu_name: "Preview GPU",
            loaded_models: 0,
            loaded_model_ids: [],
            model_memory_bytes: 0,
          };
        case "status":
          return {
            hardware: {
              cpu_brand: "Preview CPU",
              cpu_cores: 8,
              ram_bytes: 17179869184,
              gpu: { name: "Preview GPU", id: "0" },
              gpus: [{ name: "Preview GPU", id: "0" }],
            },
            device: "cpu",
            recommendation: { formats: ["gguf"], reason: "Preview layout" },
            conversation_picks: sizeConversationPicks({ ram_bytes: 17179869184, gpu: "Preview GPU", gpu_bytes: null, budget_bytes: 14602888800 }),
            settings: clone(state.settings),
            os_dark: false,
            mock: true,
            runners: [
              {
                spec: { id: "mock", name: "Mock", formats: ["gguf", "image", "audio"] },
                installed: true,
                recommended: false,
              },
              {
                spec: { id: "llama.cpp", name: "llama.cpp", formats: ["gguf", "vision", "audio"] },
                installed: Boolean(state.previewRunner),
                update_available: state.previewRunner === 1,
                recommended: true,
              },
            ],
            models: [
              {
                spec: { id: "mock-chat", name: "Mock Chat", format: "gguf" },
                installed: true,
              },
              {
                spec: { id: "mock-image", name: "Mock Image", format: "image" },
                installed: true,
              },
              {
                spec: { id: "mock-audio", name: "Mock Audio", format: "audio" },
                installed: true,
              },
              {
                spec: { id: "smollm2-135m-instruct-q4", name: "SmolLM2 135M Instruct", format: "gguf" },
                installed: false,
              },
              { spec: { id: "mock-vision", name: "Mock Vision", format: "vision" }, installed: true },
              { spec: { id: "mock-embed", name: "Mock Embedding", format: "embedding" }, installed: true },
              ...previewOptionModels([...(state.optionModels || []), ...(state.recommendedModels || []).map((model) => model.spec.id)]),
              ...previewRemoteModels(state),
              ...previewProviderModels(state),
            ],
            data_dir: "preview",
          };
        case "get_response_settings":
          state.responseSettings ||= {
            formats: [
              {
                id: "sms",
                name: "SMS style text",
                style: "Write like a short phone message: brief, direct, no scene description.",
                built_in: true,
                split_messages: true,
                lengths: [80, 160, 280, 360].map((characters, index) => ({
                  length: ["short", "normal", "long", "longest"][index],
                  characters,
                })),
              },
              {
                id: "long-text",
                name: "Long text style",
                style: "Write a fuller reply with dialogue and a little scene detail.",
                built_in: true,
                split_messages: false,
                lengths: [400, 900, 1600, 2200].map((characters, index) => ({
                  length: ["short", "normal", "long", "longest"][index],
                  characters,
                })),
              },
            ],
            selected_format: state.settings.conversation_style === "short" ? "sms" : "long-text",
            selected_length: "normal",
          };
          return clone(state.responseSettings);
        case "save_response_settings":
          state.responseSettings = clone(args.response);
          state.settings.conversation_style = state.responseSettings.formats.find(
            (format) => format.id === state.responseSettings.selected_format,
          ).split_messages ? "short" : "long";
          return clone(state.responseSettings);
        case "get_settings":
          return clone(state.settings);
        case "save_settings":
          if (PROTECTIONS.some(({ key }) => state.settings[key] && args.settings?.[key] === false && !args.confirmedProtections?.includes(key))) {
            throw new Error("Confirm this change in Settings > Safety");
          }
          if (args.settings && Object.prototype.hasOwnProperty.call(args.settings, "memory_instructions")
            && !String(args.settings.memory_instructions || "").trim()) {
            throw new Error("memory instructions cannot be blank");
          }
          if (
            state.responseSettings &&
            args.settings?.conversation_style &&
            args.settings.conversation_style !== state.settings.conversation_style
          ) {
            state.responseSettings.selected_format =
              args.settings.conversation_style === "short" ? "sms" : "long-text";
          }
          {
            const before = state.settings.embedding_model_id || "";
            const after = args.settings?.embedding_model_id ?? before;
            const hosted = (id) => /^(api|cli):/.test(id);
            const kept = ["embedding_query_prefix", "embedding_passage_prefix"].every((key) => (args.settings?.[key] ?? state.settings[key]) === state.settings[key]);
            state.settings = { ...state.settings, ...args.settings };
            if (after !== before && (hosted(after) || (hosted(before) && kept))) {
              const e5 = !hosted(after) || after.toLowerCase().includes("e5");
              state.settings.embedding_query_prefix = e5 ? "query: " : "";
              state.settings.embedding_passage_prefix = e5 ? "passage: " : "";
            }
          }
          state.settings.language = languageChoice(state.settings.language);
          state.settings.cleared_model_types = (state.settings.cleared_model_types || []).filter((type) => !state.settings[`${type}_model_id`]);
          return clone(state.settings);
        case "set_device":
          state.settings.device = args.choice;
          return clone(state.settings);
        case "set_last_chat":
          state.settings.last_chat_id = args.id || null;
          return clone(state.settings);
        case "remember_window":
          state.settings.window_width = args.width;
          state.settings.window_height = args.height;
          return clone(state.settings);
        case "remember_columns":
          state.settings = { ...state.settings, ...args.columns };
          return clone(state.settings);
        case "list_profiles":
          return clone(state.profiles);
        case "save_profile": {
          const draft = args.draft;
          const existing = draft.id && state.profiles.find((profile) => profile.id === draft.id);
          if (existing && draft.kind && draft.kind !== existing.kind) throw new Error("profile kind cannot change");
          let handle = (draft.handle || existing?.handle || draft.name.replace(/[^a-z0-9_]/gi, "").slice(0,22) || "character").toLowerCase();
          if (!draft.handle && !existing?.handle) {
            const base = handle;
            let n = 2;
            while (state.profiles.some(p => p.handle === handle)) handle = base + n++;
          }
          if (draft.kind === "ai" && (!/^[a-z0-9_]{1,32}$/.test(handle) || state.profiles.some(p => p !== existing && p.handle === handle))) throw new Error("Choose a unique character handle");
          const profile = {
            handle: draft.kind === "ai" ? handle : "",
            id: existing ? existing.id : `profile-${state.profiles.length + 1}`,
            kind: draft.kind,
            name: draft.name,
            appearance_attributes: structuredClone(draft.appearance_attributes || []),
            ...Object.fromEntries(PHYSICAL_FIELDS.map(({ key }) => [key, draft[key] || ""])),
            description: draft.description || "",
            tone: draft.tone || "",
            story: draft.story || "",
            limits: draft.limits || "",
            example_lines: draft.example_lines || "",
            relationship: draft.relationship || "",
            speaking_style: draft.speaking_style || "",
            art_style: String(draft.art_style || "").trim(),
            avatar_path: existing ? existing.avatar_path : null,
            base_image_ids: [...new Set((draft.base_image_ids || []).map((id) => String(id).trim()).filter(Boolean))],
            model_setup_id: draft.model_setup_id || null,
            keep_own_memory: draft.kind === "ai" ? Boolean(draft.keep_own_memory) : false,
            memory_bank_id: existing && existing.kind === "ai" ? existing.memory_bank_id || null : null,
            conversation_style: draft.kind === "ai" ? draft.conversation_style || null : null,
            scene_descriptions: draft.kind === "ai" && (draft.scene_descriptions === true || draft.scene_descriptions === false)
              ? draft.scene_descriptions
              : null,
            media_frequency: draft.kind === "ai" ? draft.media_frequency || null : null,
          };
          if (existing) Object.assign(existing, profile);
          else {
            if (profile.kind === "ai") {
              const bank = { id: nextId("bank"), name: profile.name, created_at: Date.now() };
              state.banks = state.banks || [];
              state.banks.push(bank);
              profile.memory_bank_id = bank.id;
            }
            state.profiles.push(profile);
          }
          return clone(profile);
        }
        case "set_profile_avatar": {
          const profile = state.profiles.find((item) => item.id === args.profile_id);
          if (!profile) throw new Error("profile was not found");
          profile.avatar_path = args.path;
          return clone(profile);
        }
        case "set_profile_avatar_from_gallery": {
          const profile = state.profiles.find((item) => item.id === args.profile_id);
          if (!profile) throw new Error("profile was not found");
          recordStoredChatImages();
          const record = (state.gallery || []).find((item) =>
            item.id === args.gallery_id && item.profile_id === profile.id && item.kind === "image");
          if (!record) throw new Error(`image ${args.gallery_id} is not in this profile's gallery`);
          profile.avatar_path = record.path;
          profile.base_image_ids = orderedReferences((profile.base_image_ids || [])
            .map((id) => (id === record.id ? "avatar" : id)));
          return clone(profile);
        }
        case "copy_profile": {
          const source = state.profiles.find((item) => item.id === args.id);
          if (!source) throw new Error("profile was not found");
          const profile = { ...clone(source), id: nextId("profile"), name: `${source.name} copy` };
          if (profile.kind === "ai") profile.handle = profile.id.replace(/-/g,"_");
          if (source.memory_bank_id) {
            const copied = copyPreviewBank(source.memory_bank_id);
            profile.memory_bank_id = copied.id;
          }
          state.profiles.push(profile);
          return clone(profile);
        }
        case "delete_profile": {
          const profile = state.profiles.find((item) => item.id === args.id);
          if (!profile) throw new Error("profile was not found");
          if (profile.memory_bank_id) {
            const shared = state.profiles.some((item) => item.id !== args.id && item.memory_bank_id === profile.memory_bank_id);
            if (!shared) {
              state.banks = (state.banks || []).filter((bank) => bank.id !== profile.memory_bank_id);
              state.memories = (state.memories || []).filter((memory) => memory.bank_id !== profile.memory_bank_id);
            }
          }
          state.memories = (state.memories || []).filter((memory) => memory.persona_id !== args.id);
          state.profiles = state.profiles.filter((item) => item.id !== args.id);
          return { deleted: args.id };
        }
        case "list_setups":
          return clone(state.setups);
        case "copy_setup": {
          const source = state.setups.find((item) => item.id === args.id);
          if (!source) throw new Error("model setup was not found");
          const setup = { ...clone(source), id: nextId("setup"), name: `${source.name} copy` };
          state.setups.push(setup);
          return clone(setup);
        }
        case "delete_setup": {
          const before = state.setups.length;
          state.setups = state.setups.filter((item) => item.id !== args.id);
          if (state.setups.length === before) throw new Error("model setup was not found");
          state.profiles.forEach((profile) => {
            if (profile.model_setup_id === args.id) profile.model_setup_id = null;
          });
          return { deleted: args.id };
        }
        case "list_memory_banks":
          return clone(state.banks || []);
        case "create_memory_bank": {
          const name = String(args.name || "").trim();
          if (!name) throw new Error("memory bank name is empty");
          const bank = { id: nextId("bank"), name, created_at: Date.now() };
          state.banks = state.banks || [];
          state.banks.push(bank);
          return clone(bank);
        }
        case "rename_memory_bank": {
          const bank = (state.banks || []).find((item) => item.id === args.id);
          if (!bank) throw new Error("memory bank was not found");
          const name = String(args.name || "").trim();
          if (!name) throw new Error("memory bank name is empty");
          bank.name = name;
          return clone(bank);
        }
        case "delete_memory_bank": {
          const before = (state.banks || []).length;
          state.banks = (state.banks || []).filter((item) => item.id !== args.id);
          if ((state.banks || []).length === before) throw new Error("memory bank was not found");
          state.memories = (state.memories || []).filter((memory) => memory.bank_id !== args.id);
          state.bankSummaries = (state.bankSummaries || []).filter((summary) => summary.bank_id !== args.id);
          state.profiles.forEach((profile) => {
            if (profile.memory_bank_id === args.id) profile.memory_bank_id = null;
          });
          return { deleted: args.id };
        }
        case "copy_memory_bank":
          return clone(copyPreviewBank(args.id));
        case "set_profile_bank": {
          const profile = state.profiles.find((item) => item.id === args.profile_id);
          if (!profile) throw new Error("profile was not found");
          const bankId = args.bank_id ? String(args.bank_id) : "";
          if (bankId && profile.kind !== "ai") throw new Error("only AI profiles can use a memory bank");
          if (bankId && !(state.banks || []).some((bank) => bank.id === bankId)) throw new Error("memory bank was not found");
          profile.memory_bank_id = bankId || null;
          return clone(profile);
        }
        case "list_bank_memories":
          return clone((state.memories || []).filter((memory) => memory.bank_id === args.bank_id));
        case "save_bank_memory": {
          const draft = args.draft || {};
          if (!String(draft.text || "").trim()) throw new Error("memory text is empty");
          if (!(state.banks || []).some((bank) => bank.id === args.bank_id)) throw new Error("memory bank was not found");
          const existing = draft.id && (state.memories || []).find((item) => item.id === draft.id);
          if (existing && (existing.origin === "model" || existing.user_edited === false)) {
            throw new Error("persona memories can only be deleted");
          }
          const memory = {
            id: existing ? existing.id : nextId("memory"),
            edited_by: existing && existing.text !== draft.text.trim() ? "user" : existing?.edited_by,
            chat_id: existing ? existing.chat_id : null,
            persona_id: existing ? existing.persona_id : null,
            scope: "persona",
            kind: draft.kind || (existing ? existing.kind : "fact"),
            text: String(draft.text).trim(),
            pinned: Boolean(existing && existing.pinned),
            user_edited: true,
            origin: "user",
            superseded_by: existing ? existing.superseded_by : null,
            stale: false,
            created_at: existing ? existing.created_at : Date.now(),
            source_message_ids: existing ? existing.source_message_ids : [],
            bank_id: args.bank_id,
          };
          state.memories = state.memories || [];
          if (existing) Object.assign(existing, memory);
          else state.memories.push(memory);
          return clone(memory);
        }
        case "list_bank_summaries":
          return clone((state.bankSummaries || []).filter((summary) => summary.bank_id === args.bank_id));
        case "save_bank_summary": {
          const text = String(args.text || "").trim();
          if (!text) throw new Error("summary text is empty");
          if (!(state.banks || []).some((bank) => bank.id === args.bank_id)) throw new Error("memory bank was not found");
          state.bankSummaries = state.bankSummaries || [];
          if (args.id) {
            const summary = state.bankSummaries.find((item) => item.id === args.id && item.bank_id === args.bank_id);
            if (!summary) throw new Error("summary was not found");
            if (summary.text !== text) summary.edited_by = "user";
            summary.text = text;
            return clone(summary);
          }
          const summary = { id: nextId("summary"), bank_id: args.bank_id, text, created_at: Date.now() };
          state.bankSummaries.push(summary);
          return clone(summary);
        }
        case "delete_bank_summary": {
          const before = (state.bankSummaries || []).length;
          state.bankSummaries = (state.bankSummaries || []).filter((item) => item.id !== args.id);
          if ((state.bankSummaries || []).length === before) throw new Error("summary was not found");
          return { deleted: args.id };
        }
        case "list_memories": {
          const chat = state.chats.find((item) => item.id === args.chat_id);
          const persona = chat && chat.ai_profile_ids && chat.ai_profile_ids[0];
          const profile = state.profiles.find((item) => item.id === persona);
          if (profile && profile.memory_bank_id) {
            return clone((state.memories || []).filter((memory) => memory.bank_id === profile.memory_bank_id));
          }
          return clone((state.memories || []).filter((memory) => memory.chat_id === args.chat_id || memory.scope === "persona"));
        }
        case "save_memory": {
          const draft = args.draft || {};
          if (!String(draft.text || "").trim()) throw new Error("memory text is empty");
          const existing = draft.id && (state.memories || []).find((item) => item.id === draft.id);
          if (existing && (existing.origin === "model" || existing.user_edited === false)) {
            throw new Error("persona memories can only be deleted");
          }
          const memory = {
            id: existing ? existing.id : nextId("memory"),
            chat_id: draft.chat_id || (existing ? existing.chat_id : null),
            persona_id: draft.persona_id || (existing ? existing.persona_id : null),
            scope: draft.scope || (existing ? existing.scope : "chat"),
            kind: draft.kind || (existing ? existing.kind : "fact"),
            text: String(draft.text).trim(),
            pinned: draft.pinned == null ? Boolean(existing && existing.pinned) : Boolean(draft.pinned),
            user_edited: true,
            origin: "user",
            superseded_by: existing ? existing.superseded_by : null,
            stale: false,
            created_at: existing ? existing.created_at : Date.now(),
            source_message_ids: draft.source_message_ids || (existing ? existing.source_message_ids : []),
            bank_id: existing ? existing.bank_id || null : previewBankForChat(draft.chat_id, draft.persona_id),
          };
          state.memories = state.memories || [];
          if (existing) Object.assign(existing, memory);
          else state.memories.push(memory);
          return clone(memory);
        }
        case "delete_memory": {
          const before = (state.memories || []).length;
          state.memories = (state.memories || []).filter((item) => item.id !== args.id);
          if ((state.memories || []).length === before) throw new Error("memory was not found");
          return { deleted: args.id };
        }
        case "mark_memory_persona": {
          const memory = (state.memories || []).find((item) => item.id === args.id);
          if (!memory) throw new Error("memory was not found");
          if (memory.origin === "model" || memory.user_edited === false) {
            throw new Error("persona memories can only be deleted");
          }
          memory.scope = "persona";
          memory.persona_id = args.persona_id;
          return clone(memory);
        }
        case "search_history": {
          const query = String(args.query || "").toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
          const chats = args.chat_id ? state.chats.filter((chat) => chat.id === args.chat_id) : state.chats;
          const hits = [];
          chats.forEach((chat) => {
            (chat.messages || []).forEach((message) => {
              const text = String(message.text || "").toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
              if (query && text.includes(query)) hits.push({ ...message, chat_id: chat.id });
            });
          });
          return hits;
        }
        case "recommend_embedding_models":
          return [{ id: "multilingual-e5-small", repo: "intfloat/multilingual-e5-small", reason: "Small multilingual model" }];
        case "embedding_change_warning":
          return state.embedding_model && state.embedding_model !== args.model_id
            ? `Changing the embedding model from ${state.embedding_model} to ${args.model_id} invalidates the index.`
            : null;
        case "memory_embedding_plan":
          return { needed: false, available: true, name: "multilingual-e5-small", repo: "intfloat/multilingual-e5-small" };
        case "ensure_memory_embedding":
          return { ok: true };
        case "embedding_error":
          return null;
        case "reindex_embeddings":
          state.embedding_model = args.model_id || "mock-embed";
          return 1;
        case "default_compression_prompt":
          return "Summarize this stretch of the story. Focus on character status: who is present, where they are, what changed for the character, and what is still open. Keep names and concrete details.";
        case "save_setup": {
          const draft = args.draft;
          if (draft.compression_prompt != null && !String(draft.compression_prompt).trim()) {
            throw new Error("compression prompt cannot be blank");
          }
          const setup = {
            id: draft.id || `setup-${state.setups.length + 1}`,
            name: draft.name,
            model_id: draft.model_id,
            temperature: draft.temperature ?? 0.7,
            top_p: draft.top_p ?? 0.9,
            top_k: draft.top_k ?? 40,
            max_tokens: draft.max_tokens ?? (isExternalModel(draft.model_id) ? 1024 : 64),
            context_length: draft.context_length ?? (isExternalModel(draft.model_id) ? previewProviderLimit(state, draft.model_id).recommended_context : 2048),
            summarization: Boolean(draft.summarization),
            memory_extraction: Boolean(draft.memory_extraction),
            embedding_search: Boolean(draft.embedding_search),
            history_fallback: Boolean(draft.history_fallback),
            compression_prompt: String(draft.compression_prompt || "").trim()
              || "Summarize this stretch of the story. Focus on character status: who is present, where they are, what changed for the character, and what is still open. Keep names and concrete details.",
            embedding_model_id: draft.embedding_model_id || null,
            write_history_finds: Boolean(draft.write_history_finds),
            gpu_id: draft.gpu_id || "",
          };
          const index = state.setups.findIndex((item) => item.id === setup.id);
          if (index >= 0) state.setups[index] = setup;
          else state.setups.push(setup);
          return clone(setup);
        }
        case "list_chats":
          return clone(state.chats);
        case "start_chat": {
          const user = state.profiles.find((profile) => profile.id === args.user_id);
          const ai = state.profiles.find((profile) => profile.id === args.ai_id);
          if (!user || user.kind !== "user") throw new Error("starting a chat needs a user profile");
          if (!ai || ai.kind !== "ai") throw new Error("starting a chat needs an AI profile");
          const ids = [ai.id, ...(args.others || [])];
          const members = ids.map(id => state.profiles.find(p => p.id === id));
          if (ids.length > 3 || new Set(ids).size !== ids.length || members.some(p => p?.kind !== "ai" || p.hidden)) throw new Error("Choose up to three distinct characters");
          const chat = {
            id: nextId("chat"),
            name: ids.length > 1 ? members.map(p => p.name).join(", ") : `${user.name} and ${ai.name}`,
            user_profile_ids: [user.id],
            ai_profile_ids: ids,
            conversation_style: null,
            scene_descriptions: null,
            media_frequency: null,
            messages: [],
          };
          state.chats.push(chat);
          state.settings.last_chat_id = chat.id;
          return clone(chat);
        }
        case "rename_chat": {
          const chat = chatById(args.id);
          if (!String(args.name || "").trim()) throw new Error("chat name is empty");
          chat.name = String(args.name).trim();
          return clone(chat);
        }
        case "delete_chat": {
          const index = state.chats.findIndex((chat) => chat.id === args.id);
          if (index < 0) throw new Error("chat was not found");
          if (state.chats[index].helper) throw new Error("the helper chat cannot be deleted");
          state.chats.splice(index, 1);
          if (args.delete_memories) {
            state.memories = (state.memories || []).filter((memory) => memory.chat_id !== args.id);
          }
          if (state.settings.last_chat_id === args.id) state.settings.last_chat_id = null;
          return null;
        }
        case "send_chat_stream": {
          const chat = chatById(args.id);
          requireWritableChat(chat);
          const text = String(args.text || "").trim();
          if (!text) throw new Error("message is empty");
          chat.messages.push({
            id: nextId("msg"),
            created_at: Date.now(),
            role: "user",
            speaker_id: chat.user_profile_ids[0],
            text,
            hidden: false,
          });
          return replyToChat(chat, args.onChunk, args.onStatus);
        }
        case "reply_chat_stream": {
          const chat = chatById(args.id);
          requireWritableChat(chat);
          return replyToChat(chat, args.onChunk, args.onStatus);
        }
        case "save_chat_conversation": {
          const chat = chatById(args.id);
          requireWritableChat(chat);
          chat.conversation_style = args.conversation_style || null;
          chat.scene_descriptions = args.scene_descriptions === true || args.scene_descriptions === false
            ? args.scene_descriptions
            : null;
          chat.media_frequency = args.media_frequency || null;
          return clone(chat);
        }
        case "resolved_conversation": {
          return resolvedFor(chatById(args.id));
        }
        case "preview_chat_image":
          return chatScenePrompt(chatById(args.id).messages);
        case "request_chat_image": {
          const chat = chatById(args.id);
          requireWritableChat(chat);
          chat.messages.push({
            id: nextId("msg"),
            created_at: Date.now(),
            role: "user",
            speaker_id: chat.user_profile_ids[0],
            text: IMAGE_BUTTON_INSTRUCTION,
            hidden: true,
          });
          chat.messages.push({
            id: nextId("msg"),
            created_at: Date.now(),
            role: "assistant",
            speaker_id: chat.ai_profile_ids[0],
            text: "",
            hidden: false,
            image_path: "mock-image.png",
            media_source: "button",
            image_accepted: false,
          });
          recordChatImage(chat, chat.messages.at(-1), args.prompt || styledChatPrompt(chat, chat.messages));
          return clone(chat);
        }
        case "list_gallery":
          recordStoredChatImages();
          return clone((state.gallery || [])
            .filter((record) => record.profile_id === args.profile_id)
            .reverse()
            .sort((a, b) => b.created_at - a.created_at));
        case "upload_gallery_image": {
          if (!state.profiles.some((profile) => profile.id === args.profile_id)) throw new Error("profile was not found");
          const data = args.data || [];
          if (!data.length) throw new Error("Unsupported gallery media format");
          if (data.length > 30 * 1024 * 1024) throw new Error("gallery image is larger than 30 MB");
          const bytes = Uint8Array.from(data);
          let binary = "";
          for (let index = 0; index < bytes.length; index += 8192) {
            binary += String.fromCharCode(...bytes.subarray(index, index + 8192));
          }
          const media = { wav:"audio/wav", mp3:"audio/mpeg", m4a:"audio/mp4", flac:"audio/flac", ogg:"audio/ogg", mp4:"video/mp4", webm:"video/webm" };
          const mime = media[String(args.name || "").toLowerCase().split(".").pop()];
          const type = mime || (bytes[0] === 0xff && bytes[1] === 0xd8 ? "image/jpeg"
            : bytes[0] === 0x47 && bytes[1] === 0x49 ? "image/gif"
              : bytes[0] === 0x42 && bytes[1] === 0x4d ? "image/bmp" : "image/png");
          return clone(addGalleryRecord({
            profile_id: args.profile_id,
            kind: type.split("/")[0],
            path: `data:${type};base64,${btoa(binary)}`,
            prompt: args.name || "",
            created_at: Date.now(),
          }));
        }
        case "set_gallery_references": {
          const profile = state.profiles.find((item) => item.id === args.profile_id);
          if (!profile) throw new Error("profile was not found");
          const ids = orderedReferences(args.ids || []);
          for (const id of ids) {
            const valid = id === "avatar"
              ? Boolean(profile.avatar_path)
              : (state.gallery || []).some((record) => record.id === id && record.profile_id === profile.id && record.kind === "image");
            if (!valid) throw new Error(`reference image ${id} is not in this profile's gallery`);
          }
          profile.base_image_ids = ids;
          return clone(profile);
        }
        case "image_reference_reports":
          return clone(state.reference_reports || {});
        case "delete_gallery_item": {
          const record = (state.gallery || []).find((item) => item.id === args.id);
          if (!record) throw new Error(`gallery item ${args.id} was not found`);
          state.gallery = state.gallery.filter((item) => item.id !== args.id);
          state.gallery_removed = [...(state.gallery_removed || []), { profile_id: record.profile_id, path: record.path }];
          const remaining = state.gallery.some((item) => item.path === record.path);
          state.profiles = state.profiles.map((profile) => {
            const cleared = !remaining && profile.avatar_path === record.path;
            const base_image_ids = (profile.base_image_ids || []).filter((id) => id !== record.id && !(cleared && id === "avatar"));
            const avatar_path = cleared ? null : profile.avatar_path;
            return { ...profile, base_image_ids, avatar_path };
          });
          if (!remaining) {
            state.chats = state.chats.map((chat) => ({
              ...chat,
              messages: chat.messages.map((message) => message.image_path === record.path
                ? { ...message, image_path: null }
                : message),
            }));
          }
          return null;
        }
        case "generate_gallery_image": {
          if (!state.profiles.some((profile) => profile.id === args.profile_id)) throw new Error("profile was not found");
          const prompt = String(args.user_prompt || "").trim();
          if (!prompt) throw new Error("prompt is empty");
          const profile = state.profiles.find((item) => item.id === args.profile_id);
          const style = resolvedArtStyle(profile, state.settings);
          const sent = withArtStyle(prompt, style);
          const count = args.count ?? 1;
          if (!Number.isInteger(count) || count < 1 || count > 8) throw new Error("choose between 1 and 8 images");
          const made = Array.from({ length: count }, () => clone(addGalleryRecord({
            profile_id: args.profile_id,
            path: "mock-image.png",
            prompt,
            created_at: Date.now(),
            generation: previewGeneration(sent, style),
          })));
          return count > 1 ? made : made[0];
        }
        case "accept_chat_image": {
          const chat = chatById(args.id);
          requireWritableChat(chat);
          const message = chat.messages.find((item) => item.id === args.message_id);
          if (!message || !message.image_path) throw new Error("that message has no image to accept");
          message.image_accepted = true;
          return clone(chat);
        }
        case "edit_message": {
          const chat = chatById(args.id);
          requireWritableChat(chat);
          const text = String(args.text || "").trim();
          if (!text) throw new Error("message is empty");
          const message = chat.messages.find((item) => item.id === args.message_id);
          if (!message) throw new Error(`message ${args.message_id} was not found`);
          message.text = text;
          return clone(chat);
        }
        case "rollback_chat": {
          const chat = chatById(args.id);
          requireWritableChat(chat);
          chat.messages = chat.messages.slice(0, messageIndex(chat, args.message_id) + 1);
          return clone(chat);
        }
        case "branch_chat": {
          const source = chatById(args.id);
          requireWritableChat(source);
          if (source.helper) throw new Error("the helper chat cannot be branched");
          const index = messageIndex(source, args.message_id);
          const chat = {
            id: nextId("chat"),
            name: `${source.name} branch`,
            user_profile_ids: [...source.user_profile_ids],
            ai_profile_ids: [...source.ai_profile_ids],
            conversation_style: source.conversation_style || null,
            scene_descriptions: source.scene_descriptions ?? null,
            media_frequency: source.media_frequency || null,
            messages: source.messages.slice(0, index + 1).map((message) => ({
              ...message,
              id: nextId("msg"),
            })),
          };
          state.chats.push(chat);
          state.settings.last_chat_id = chat.id;
          return clone(chat);
        }
        case "regenerate_chat_stream": {
          const chat = chatById(args.id);
          requireWritableChat(chat);
          if (!chat.messages.length) throw new Error("chat has no message to regenerate");
          const index = args.message_id
            ? messageIndex(chat, args.message_id)
            : chat.messages.length - 1;
          const keep = chat.messages[index].role === "assistant" ? index : index + 1;
          chat.messages = chat.messages.slice(0, keep);
          return replyToChat(chat, args.onChunk, args.onStatus);
        }
        case "stop_generate":
          state.stopped = true;
          return { stopped: true };
        case "enable_mocks":
          state.settings.use_mock = true;
          return clone(state.settings);
        case "install_runner":
          if (args.id === "mock") return { id: "mock", name: "Mock" };
          if (args.id === "llama.cpp") {
            state.previewRunner = (state.previewRunner || 0) + 1;
            return { id: "llama.cpp", name: "llama.cpp" };
          }
          throw new Error("Preview mode does not download models");
        case "download_status":
          return {
            id: state.download.id,
            state: state.download.state,
            bytes: state.download.bytes,
            total: state.download.total,
            error: state.download.error,
            resume: state.download.resume || null,
          };
        case "list_downloads": {
          rememberPreviewDownload(state);
          const now = Date.now();
          state.downloads = (state.downloads || []).filter((item) => previewDownloadVisible(item, now));
          return clone(state.downloads);
        }
        case "delete_download": {
          if (!args.id) throw new Error("no download to delete");
          if (state.download.id === args.id) {
            if (state.download.timer) clearInterval(state.download.timer);
            state.download.timer = null;
            if (state.download.reject) {
              state.download.reject(new Error("download cancelled"));
              state.download.reject = null;
              state.download.resolve = null;
            }
            state.download = previewDownload();
          }
          const before = (state.downloads || []).length;
          state.downloads = (state.downloads || []).filter((item) => item.id !== args.id);
          if (state.downloads.length === before && state.download.id !== args.id) {
            throw new Error("no download to delete");
          }
          return null;
        }
        case "delete_installed_model": {
          if (!args.id || args.id === "missing") throw new Error("model missing is not installed");
          state.deletedModels = [...(state.deletedModels || []), args.id];
          return null;
        }
        case "pause_download":
        case "stop_download":
          if (state.download.state !== "running") throw new Error("no download is running");
          if (args.id && args.id !== state.download.id) throw new Error("that download is not running");
          state.download.state = cmd === "pause_download" ? "paused" : "stopped";
          if (state.download.timer) clearInterval(state.download.timer);
          state.download.timer = null;
          if (state.download.reject) {
            state.download.reject(new Error(state.download.state === "paused" ? "download paused" : "download stopped"));
            state.download.reject = null;
            state.download.resolve = null;
          }
          return {
            id: state.download.id,
            state: state.download.state,
            bytes: state.download.bytes,
            total: state.download.total,
            error: state.download.state === "paused" ? "download paused" : "download stopped",
          };
        case "cancel_download":
          if (!state.download.id || !["running", "paused", "stopped"].includes(state.download.state)) {
            throw new Error("no download to cancel");
          }
          if (args.id && args.id !== state.download.id) throw new Error("that download is not active");
          if (state.download.timer) clearInterval(state.download.timer);
          state.download.timer = null;
          if (state.download.reject) {
            state.download.reject(new Error("download cancelled"));
            state.download.reject = null;
            state.download.resolve = null;
          }
          state.download.state = "cancelled";
          state.download.bytes = 0;
          state.download.resume = null;
          state.download.error = "download cancelled";
          return {
            id: state.download.id,
            state: "cancelled",
            bytes: 0,
            total: state.download.total,
            error: "download cancelled",
          };
        case "resume_download":
        case "download_model":
          if (String(args.id || "").startsWith("mock-")) {
            return { id: args.id, name: args.id };
          }
          const option = optionModel(args.id);
          if (!option && args.id !== "smollm2-135m-instruct-q4") {
            throw new Error("Preview mode does not download models");
          }
          if (state.download.state === "running") throw new Error("a download is already running");
          const jobId = downloadJobId(args.id);
          const kept = state.download.id === jobId && ["paused", "stopped", "error"].includes(state.download.state)
            ? state.download.bytes
            : 0;
          state.download.bytes = kept;
          state.download.resume = kept ? { from_bytes: kept } : null;
          state.download.id = jobId;
          state.download.state = "running";
          state.download.total = 1000;
          state.download.error = null;
          return new Promise((resolve, reject) => {
            state.download.resolve = resolve;
            state.download.reject = reject;
            state.download.timer = setInterval(() => {
              state.download.bytes = Math.min(state.download.total, state.download.bytes + 200);
              if (state.download.bytes < state.download.total) return;
              clearInterval(state.download.timer);
              state.download.timer = null;
              state.download.state = "complete";
              state.download.finished_at = Date.now();
              if (option) state.optionModels = [...(state.optionModels || []), args.id];
              const done = state.download.resolve;
              state.download.resolve = null;
              state.download.reject = null;
              if (done) done({ id: args.id, name: args.id });
            }, 20);
          });
        case "install_recommended_model": {
          const item = recommendationFor(args.kind);
          if (!item) throw new Error(`no recommended model for ${args.kind}`);
          state.recommendedModels ||= [];
          const spec = { id: item.model_id, name: item.name, format: item.format, size_bytes: item.size_bytes, filename: item.file || item.name };
          if (!state.recommendedModels.some((model) => model.spec.id === spec.id)) {
            state.recommendedModels.push({ spec, installed: true });
          }
          const applied = { ...item.settings, [`${item.kind}_model_id`]: item.model_id };
          state.settings = { ...state.settings, ...applied, cleared_model_types: (state.settings.cleared_model_types || []).filter((type) => type !== item.kind) };
          return { model: clone(spec), settings: clone(state.settings), applied };
        }
        case "download_hub_model":
          throw new Error("Preview mode does not download models");
        case "recommend_models":
        case "search_models": {
          const hits = [
            {
              repo: "example/tiny-gguf",
              name: "tiny-gguf",
              publisher: "example",
              description: "A tiny local preview model.",
              format: "gguf",
              downloads: 9,
              likes: 2,
              updated_at: "2024-09-19T12:54:25.000Z",
              staff_pick: true,
              capabilities: ["tools"],
              files: [{ filename: "tiny-Q4_K_M.gguf", size_bytes: 20 }],
            },
            {
              repo: "example/tiny-image",
              name: "tiny-image",
              publisher: "example",
              description: "A tiny image generation model.",
              format: "image",
              downloads: 4,
              likes: 8,
              updated_at: "2024-09-19T12:54:25.000Z",
              staff_pick: false,
              capabilities: ["image_generation"],
              files: [{ filename: "tiny-image-Q4_0.gguf", size_bytes: 40 }],
            },
            {
              repo: "example/tiny-embed",
              name: "tiny-embed",
              publisher: "example",
              description: "A tiny embedding model.",
              format: "gguf",
              downloads: 3,
              likes: 1,
              updated_at: "2024-09-19T12:54:25.000Z",
              staff_pick: false,
              capabilities: ["embedding"],
              files: [{ filename: "tiny-embed-Q8_0.gguf", size_bytes: 16 }],
            },
          ];
          const category = args.category || "all";
          if (category === "guard") {
            const guard = recommendationFor("guard");
            const [publisher, name] = guard.repo.split("/");
            return [{ ...hits[0], repo: guard.repo, name, publisher, description: guard.name, staff_pick: false, capabilities: [], files: [{ filename: guard.file, size_bytes: guard.size_bytes }] }];
          }
          return hits.filter((hit) => {
            if (category === "all") return true;
            if (category === "text" || category === "chat") return !(hit.capabilities || []).includes("image_generation") && !(hit.capabilities || []).includes("embedding");
            if (category === "tools") return (hit.capabilities || []).includes("tools");
            return (hit.capabilities || []).includes(category);
          });
        }
        case "open_readme_link":
          return args.url || "";
        case "hub_model": {
          const known = ["embedding", "guard"].map(recommendationFor).find((item) => item.repo === args.repo);
          if (known) {
            const [publisher, name] = known.repo.split("/");
            const file = known.file || known.name;
            return {
              repo: known.repo, name, publisher, description: known.name, downloads: 5, likes: 1, formats: [known.format],
              capabilities: [known.kind === "embedding" ? "embedding" : "text"],
              options: [{ file: known.file, label: file, format: known.format, size_bytes: known.size_bytes, recommended: true, fit: "fits" }],
              readme: known.name,
            };
          }
          return {
            repo: args.repo || "example/tiny-gguf",
            name: "tiny-gguf",
            publisher: "example",
            description: "A tiny local preview model.",
            downloads: 9,
            likes: 2,
            updated_at: "2024-09-19T12:54:25.000Z",
            staff_pick: true,
            formats: ["GGUF"],
            parameters: "7.6B",
            architecture: "qwen2",
            capabilities: ["tools"],
            options: [
              { file: "tiny-Q4_K_M.gguf", label: "tiny-Q4_K_M.gguf", quant: "q4_k_m", format: "gguf", size_bytes: 20, recommended: true, fit: "fits" },
              { file: "tiny-Q8_0.gguf", label: "tiny-Q8_0.gguf", quant: "q8_0", format: "gguf", size_bytes: 30, recommended: false, fit: "fits" },
            ],
            readme: "A tiny local preview model.",
          };
        }
        case "model_thinking":
        case "set_model_thinking": {
          const supported = String(args.model_id || "").endsWith("mock-chat");
          state.thinking ||= {};
          if (cmd === "set_model_thinking") {
            if (!supported) throw new Error("this model cannot turn thinking on or off");
            state.thinking[args.model_id] = Boolean(args.enabled);
          }
          return { model_id: args.model_id, supported, enabled: Boolean(state.thinking[args.model_id]) };
        }
        case "model_context_limit":
          if (isExternalModel(args.model_id)) return previewProviderLimit(state, args.model_id);
          return {
            model_id: args.model_id,
            context_limit: 2048,
            recommended_context: 2048,
          };
        case "generate_stream":
          return streamText(args.prompt, args.onChunk);
        case "generate_image":
          return {
            path: "mock-image.png",
            prompt: args.prompt,
            kind: "image",
            runner_id: "mock",
            model_id: "mock-image",
            offline: true,
          };
        case "image_model_layout":
          return {
            model_id: args.model_id || "",
            layout: "single",
            family: "single",
            ready: true,
            missing: [],
            parts: [{ role: "model", label: "Image model", present: true, path: "mock-image.png", options: [] }],
            note: "This image model is one complete file.",
            ...previewImageSettings(state.settings),
          };
        case "check_image_part": {
          const path = String(args.path || "").trim();
          const status = /\.part(ial)?$/i.test(path) ? "incomplete" : /\.(gguf|safetensors|sft|ckpt)$/i.test(path) ? "present" : "unsupported";
          return { path, status };
        }
        case "pick_image_part":
          return null;
        case "use_image_parts":
        case "use_image_part":
        case "download_image_part":
          return {
            model_id: args.model_id || "",
            layout: "split",
            family: "qwen_image21",
            ready: true,
            missing: [],
            parts: [],
            note: "This image model is a split set. The transformer, text encoder, and VAE are present.",
          };
        case "generate_audio":
          return {
            path: "mock-audio.wav",
            prompt: args.prompt,
            kind: "audio",
            runner_id: "mock",
            model_id: "mock-audio",
            offline: true,
          };
        case "transcribe":
        case "transcribe_recording":
          return { text: "Mock transcript from attached audio." };
        case "install_speech_model":
          state.speechInstalled = true;
          return previewSpeechPlan(state);
        case "speech_plan":
          return previewSpeechPlan(state);
        case "mcp_access_action":
          return previewMcpAccess(state, args.request);
        case "search_type_models":
          return previewSearch(state, args.request, (command, values) => backend.invoke(command, values));
        case "provider_consent": {
          const { action, grant, id, purpose } = args.request;
          const provider = id?.split(":")[1];
          if (action === "review") return grants.some(g => g.provider === provider && g.purpose === purpose) ? [] : [{ provider, purpose, name: provider }];
          if (action === "allow") grants.push(grant);
          if (action === "revoke") grants = grants.filter(g => g.provider !== grant.provider || g.purpose !== grant.purpose);
          return clone(grants);
        }
        case "provider_action":
          return previewProviders(state, args.request);
        case "network_action":
          if (args.request.action === "enable" && args.request.enabled) previewSharingStarted(state);
          return previewNetwork(state, args.request);
        case "helper_debug":
          return previewHelperDebug(state, args.request);
        case "attach_bytes":
          return { path: args.name, name: args.name, size_bytes: (args.data || []).length };
        default:
          throw new Error(`unknown command: ${cmd}`);
      }
    },
  };
  return backend;
}

// Tauri expects camelCase argument names unless a command opts out. Nested
// objects are read by serde and keep their snake_case fields.
export function tauriArgs(args) {
  if (!args) return args;
  return Object.fromEntries(
    Object.entries(args).map(([key, value]) => [key.replace(/_([a-z])/g, (_match, letter) => letter.toUpperCase()), value]),
  );
}

export function createTauriBackend(tauri, globalObject) {
  let includeContent = false;
  const report = (command, success, detail) => {
    void Promise.resolve().then(() => tauri.core.invoke("log_desktop_reply", { command, success, detail })).catch(() => {});
  };
  globalObject?.addEventListener?.("error", (event) => {
    report("webview", false, includeContent ? event.message : null);
  });
  globalObject?.addEventListener?.("unhandledrejection", (event) => {
    report("webview", false, includeContent ? String(event.reason) : null);
  });
  return {
    preview: false,
    async invoke(cmd, args) {
      try {
        const value = await tauri.core.invoke(cmd, tauriArgs(args));
        if (cmd === "get_settings" || cmd === "save_settings") {
          includeContent = value?.logging_enabled === true && value?.log_disable_privacy === true;
        } else if (includeContent && !CREDENTIAL_REPLIES.has(cmd)) {
          report(cmd, true, value ?? null);
        }
        return value;
      } catch (error) {
        report(cmd, false, includeContent && !CREDENTIAL_REPLIES.has(cmd) ? String(error) : null);
        throw error;
      }
    },
  };
}

const CREDENTIAL_REPLIES = new Set([
  "provider_action", "network_action", "mcp_access_action", "status", "get_settings", "save_settings",
  "remember_window", "remember_columns", "set_last_chat", "set_device", "enable_mocks",
]);

export function createBackend(globalObject) {
  if (globalObject && globalObject.__TAURI__ && globalObject.__TAURI__.core) {
    return createTauriBackend(globalObject.__TAURI__, globalObject);
  }
  const fresh = /[?&]fresh=1\b/.test(globalObject?.location?.search || "");
  return createPreviewBackend({ fresh });
}
