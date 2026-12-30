import { applyReading, segment } from "./appearance.js";
import { bindMentions } from "./mentions.js";
import { localizeError } from "./core-errors.js";
import { createAvatarPicker, showAvatar } from "./avatar.js";
import { createBackend } from "./backend.js";
import { downloadName, updateDownloadRow, downloadStartedText, downloadResumeText, downloadStatusText, imagePartSource, modelDownload, resumableDownload, showDownloadNotice, startingDownload } from "./download-resume.js";
import {
  canRegenerate,
  characterFacts,
  chatProfiles,
  chatReadOnly,
  chatRow, chatRecency,
  conversationTitle,
  visibleReplyTurn,
  filterChats,
  formatFullTime,
  formatMessageTime,
  initials,
  isMacPlatform,
  messageSide,
  readPanelHidden,
  shortcutMod,
  storePanelHidden,
} from "./chat-view.js";
import { providerConsent } from "./provider-consent.js";
import { fill, fillLanguageMenu, translateMarkup, legacyLanguage, migrateLanguage, resolveLanguage, stringsFor, systemLanguage } from "./i18n.js";
import { createSafetyNotice, refusalText, showRefusal } from "./safety.js";
import { formatAdvancedJson, languageChoice, parseAdvancedSettings } from "./settings-form.js";
import { createSettingsDraft } from "./settings-draft.js";
import { behaviorValue, SETUP_SAMPLING, showBehavior, syncBehavior } from "./behavior-fields.js";
import { savedSpacing, applyTheme, osDarkFrom, readStoredTheme, savedTheme } from "./theme.js";
import { bankUsageText, readableMemoryList, setupSwitches } from "./memory-panel.js";
import { iconSvg, setIconButton } from "./icons.js";
import { capabilityIcon, capabilityLabel, capabilityText, conversationSource, downloadButtonLabel, downloadedSpaceText, fitLabel, formatLabel, formatSize, formatUpdated, gpuChoiceVisible, hardwareFacts, hubRepo, imagePartSearch, guardCapable, isExternalModel, releasedChoices, isRemoteModel, localModels, modelCleared, modelStateLabel, mockBannerHidden, LISTED_MODEL_TOOLS, MODEL_SEARCH, MODEL_TOOLS, MODEL_TYPES, SHOWN_MODEL_TOOLS, modelCapabilities, modelFacts, modelMatchesCapability, modelMatchesType, modelPageUrl, modelTypeLabel, modelUses, modelsForType, pickModel, runnerChoiceLabel, runtimeChoices, setupFileName, setupForType, supportedGpus, typeSelection, visibleModelTypes } from "./model-view.js";
import { clearedChoice, createMediaSettings, inspectImageLayout, recognitionSampling, typeChoice, typeControls } from "./model-settings.js";
import { createRecommendation, recommendationFor } from "./recommended.js";
import { downloadJobId, optionChoices, optionLabel, optionSettings, optionTypeModel, renderOptionNote, useConversationPicks } from "./model-options.js";
import { createConversationPicks } from "./conversation-picks.js";
import { applyColumnSizes, columnSizes, keyResize, resizeColumn } from "./layout.js";
import { galleryAccepted, galleryCount, galleryDetails, galleryFacts, galleryFormat, galleryLabel, galleryMediaSpec, galleryNote, galleryRecord } from "./gallery.js";
import { filterProfiles, nextProfileTab, showProfileTab } from "./profile-tabs.js";
import { galleryOrder, reorderGallery, bindGalleryDragging, galleryUploadData, moveReference, orderedReferences, referenceText } from "./gallery-references.js";
import { PHYSICAL_FIELDS, physicalFacts, randomTraits, summaryFacts } from "./profile-traits.js";
import { readScreen, showScreen, storeScreen } from "./screens.js";
import { revealSettingsGroup, showSettingsCategory, translateSettings } from "./settings-categories.js";
import { createResponseSettings } from "./response-settings.js";
import { bindReferenceJumps, createHelpLoader, HELP_TOPICS, REFERENCE_PAGES, referencePath, renderHelpNav, renderMarkdown } from "./help.js";
import { resolveConversation, VIDEO_GENERATION_AVAILABLE, videoOfferAllowed, visibleMessages } from "./conversation.js";
import { SAMPLING_DEFAULTS, boundedContext, contextNote, limitContextField, recommendedContext } from "./setup-controls.js";
import { replyActivity } from "./reply-status.js";
import { appendRailSample, railTrend, memoryCircleView, railStatSummary, railStatViews } from "./rail-stats.js";
import { createAppModal, isProgressNotice } from "./modal.js";
import { createImageActivity } from "./image-activity.js";
import { createNotifications } from "./notifications.js";
import { createMediaViewer, messageMedia } from "./media-viewer.js";
import { createHelperDebug } from "./helper-debug.js";
import { createThinkingSwitch } from "./model-thinking.js";
import { choiceRepo, createModelSearch, createRepoLink, repoSearchFields, showSearchLoading } from "./model-search.js";
import { createReadmeView, renderReadme } from "./model-readme.js";
import { createMcpAccessPanel } from "./mcp-access.js";
import { conversationCopy } from "./conversation-copy.js";
import { createConversationSetup, pageSearchProvider } from "./conversation-setup.js";
import { labelModelActions, renderModelList, syncSetupCards } from "./model-layout.js";
import { LOCAL_PROVIDER, registeredProviders, servingProviders } from "./provider-controls.js";
import { createProviders } from "./providers.js";
import { createHubFilters } from "./hub-filters.js";
import { createRuntimeButtons } from "./runtime-buttons.js";
import { choiceReadme, dropdownChoices, placeSharedDetails, prepareChoice, renderSearchChoice, renderSearchProblems, renderSearchScope, resultCard, revealStackedDetail } from "./search-view.js";
import { helpColumn } from "./settings-help.js";
import { createSetupHelp, modelHelpPage } from "./setup-help.js";
import { createNetworkPanel } from "./network.js";
import { createModelChoice, createSpeechChoice, fillModelMenu, guardMenu, modelMenu, pickedModel } from "./model-picker.js";
import { createSpeech, startRecording } from "./speech.js";
import { bindNativePickers, needsNativePicker } from "./file-picker.js";
import { createPartDrafts, createPartRow } from "./image-parts.js";
import { bindFullscreenKey } from "./window-keys.js";
import { bindContextMenus } from "./context-menu.js";
import { copyText, createLinkNavigator } from "./link-navigation.js";
import { fillLinkedMessage } from "./links.js";
import { createAssistant, listedChats, startingChat } from "./assistant.js";
import { messageEditor, mountChatForms } from "./chat-forms.js";
import { mountCharacterEditor, mountMemory } from "./character-editor.js";
import { mountProfileForms } from "./profile-forms.js";
import { memoryItem } from "./memory-forms.js";
import { controlKit, mountForms } from "./form-controls.js";
import { PAGE_FORMS } from "./page-forms.js";

mountForms(document, PAGE_FORMS);
const forms = controlKit(document);
const backend = createBackend(window);
const permissions = providerConsent({ backend, ask: askConfirm, copy: t });
function showPermissions() {
  return permissions.render($("provider-grants"), setStatus).catch((error) => setStatus(String(error)));
}
const imagePartDrafts = createPartDrafts(backend);
const isMac = isMacPlatform(navigator.platform || navigator.userAgent);

let currentChatId = null;
let replyChatId = null;
let replyPhase = "";
let composerChatId = null;
const chatDrafts = new Map();

function syncComposer() {
  const input = $("chat-message");
  if (composerChatId !== currentChatId) {
    if (composerChatId && input.value) chatDrafts.set(composerChatId, input.value);
    else chatDrafts.delete(composerChatId);
    composerChatId = currentChatId;
    input.value = chatDrafts.get(currentChatId) || "";
    composer.fit();
  }
  const busy = Boolean(replyChatId && replyChatId === currentChatId);
  $("composer-box").classList.toggle("busy", busy);
  $("stop").hidden = !busy;
  composer.showActivity(replyActivity(busy ? replyPhase : "", t()));
}
let profiles = [];
let chats = [];
let setups = [];
let models = [];
let machine = null;
let selectedProfileId = null;
let avatarVersion = 0;
let gallery = [];
let selectedImageId = null;
let baseImageIds = [];
let galleryBusy = false;
let galleryUploading = false;
let referenceReports = {};
let referenceSaves = Promise.resolve();
let pendingReferenceSaves = 0;
let selectedModelId = null;
let selectedSetupId = null;
const setupChoice = createModelChoice();
let setupForm = { id: "", name: "" };
let selectedModelType = "conversation";
let linkedConversation = "";
let detailMode = "setup";
let modelCapability = "all";
let columnState = columnSizes();
let modelPanel = "model";
let downloadWatch = 0;
let downloadStarting = false;
let downloadJob = { state: "idle", id: null, bytes: 0, total: 0 };
let downloadRecords = [];
let defaultCompressionPrompt = "Summarize this stretch of the story. Focus on character status: who is present, where they are, what changed for the character, and what is still open. Keep names and concrete details.";
let settings = {
  theme: readStoredTheme(localStorage),
  language: legacyLanguage(localStorage) || "system",
  device: "auto",
  art_style: "photorealistic",
};
let streaming = false;
let editingMessageId = null;
let banks = [];
let selectedBankId = null;
let profileSetupId = "";
let chatQuery = "";
let chatFilter = "all";
let profileFilter = "all";
let lastRailStats = null;
let railHistory = [];
let railStatsBusy = false;
let panelHidden = readPanelHidden(localStorage, true);
let helpTopicId = "chats";
let helpSectionId = "";
let helpRender = 0;
let helpShown = Promise.resolve();
let linkNavigator = null;
let appModal = null;
let notifications = null;
let nativeOsDark = null;
let nativeOsLanguage = null;
const helpLoader = createHelpLoader();
const referenceLoader = createHelpLoader(undefined, referencePath);
const HELP_LABELS = {
  chats: "chats",
  profiles: "profiles",
  gallery: "tabGallery",
  memory: "memory",
  models: "models",
  "model-setups": "setups",
  downloads: "downloadsLabel",
  search: "searchLabel",
  settings: "settings",
  links: "links",
};

function mediaOsDark() {
  return Boolean(window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
}

function osDark() {
  return osDarkFrom(nativeOsDark, mediaOsDark());
}

async function syncOsTheme() {
  if (!backend.preview) {
    try {
      nativeOsDark = Boolean(await backend.invoke("os_prefers_dark"));
    } catch (_err) {
      nativeOsDark = null;
    }
  }
  applyAppearance();
}

async function syncLanguage(preview) {
  const core = backend.preview
    ? Promise.resolve()
    : backend.invoke("os_language").then((value) => { nativeOsLanguage = value; }, () => {});
  const saved = backend.invoke("get_settings").then((current) => {
    if (current?.language) settings.language = languageChoice(current.language);
  }, () => {});
  await Promise.all([core, saved]);
  if (preview) settings.language = languageChoice(preview);
}

function osLanguage() {
  return systemLanguage(nativeOsLanguage, navigator);
}

function t() {
  return stringsFor(settings.language, osLanguage());
}

function locale() {
  return resolveLanguage(settings.language, osLanguage());
}

function $(id) {
  return document.getElementById(id);
}

const composer = mountChatForms(document, t(), {
  send: () => sendCurrentChat(),
  reply: () => replyCurrentChat(),
  requestImage: () => requestChatImage(),
  stop: () => stopCurrentChat(),
  searchChats: (query) => {
    chatQuery = query;
    renderChatList();
  },
  renameChat: () => renameChat(),
  searchHistory: () => runHistorySearch(),
});
const pickers = mountProfileForms(document, t(), {
  changeKind: () => {
    const saved = profiles.find((item) => item.id === $("profile-id").value);
    if (saved) $("profile-kind").value = saved.kind;
    renderProfileScreen();
  },
});

function setText(id, value) {
  const node = $(id);
  if (node) node.textContent = value;
}

function notificationsApi() {
  if (!notifications) {
    notifications = createNotifications(document, {
      setIconButton,
      closeLabel: () => t().closeNotice,
    });
  }
  return notifications;
}

let safetyNotice = null;
let avatarPicker = null;
function showSafetyNotice() {
  if (!safetyNotice) {
    safetyNotice = createSafetyNotice(document, backend, {
      language: locale,
      saved: (saved) => {
        settings = { ...settings, safety_notice_ack: true };
        settingsDraft.load(saved);
      },
    });
  }
  safetyNotice.sync(settings);
}

function setStatus(value) {
  const shown = localizeError(value || "", locale());
  setText("status", shown);
  const refusal = refusalText(value, locale());
  if (refusal) {
    setText("status", refusal);
    showRefusal(notificationsApi(), refusal, locale(), (href) => linkNavigator.open(href));
    return;
  }
  if (appModal && appModal.kind() === "confirm") return;
  const text = String(value || "").trim();
  const notices = notificationsApi();
  if (!text) {
    notices.clearRunning("progress");
    return;
  }
  if (isProgressNotice(text)) {
    notices.setRunning("progress", { text, busy: true });
    return;
  }
  const info = [t().stop, t().imageStopped, t().imagePartNone];
  const warning = [t().memoryEmbedMissing, t().noProfiles, t().compressionBlank];
  const kind = info.includes(text) ? "info" : warning.includes(text) ? "warning" : "error";
  notices.temporary(String(shown).trim(), null, {kind});
}

function showDownloadStatus(text) {
  setText("status", text);
  showDownloadNotice(notificationsApi(), text, t(), (href) => linkNavigator.open(href));
}

function announceDownload(name) {
  showDownloadStatus(downloadStartedText(name, t()));
}

let mediaViewer = null;
function mediaViewerApi() {
  if (!mediaViewer) {
    mediaViewer = createMediaViewer(document, {
      copy: () => t(),
      source: imageSrc,
      help: (topic, section) => openHelp(topic, section),
    });
  }
  return mediaViewer;
}

function modalApi() {
  if (!appModal) {
    appModal = createAppModal(document, {
      setIconButton,
      onHelp: (topic, section) => openHelp(topic, section),
    });
  }
  return appModal;
}

async function askConfirm(text, actions, helpTopic, helpSection) {
  return modalApi().confirm({ text, actions, helpTopic, helpSection });
}

let responseSettings = null;
let responseLocale = null;

function responseEditor() {
  if (!responseSettings) {
    responseSettings = createResponseSettings({
      document,
      container: $("response-settings"),
      backend,
      copy: t,
    });
    responseLocale = locale();
  }
  return responseSettings;
}

async function loadResponseSettings() {
  try {
    await responseEditor().load();
  } catch (err) {
    setStatus(String(err.message || err));
  }
}

let helperDebug = null;
let networkPanel = null;
let mcpPanel = null;
let speech = null;
let chatSpeech = null;

function confirmChoice(text, icon, label, topic, section) {
  return askConfirm(text, [
    { id: "confirm-choice", icon, label, value: true, primary: true },
    { id: "cancel-choice", icon: "cancel", label: t().cancel, value: false },
  ], topic, section);
}

let downloadPoll = null;
function pollDownloads(on) {
  clearInterval(downloadPoll);
  let checking = false;
  downloadPoll = on ? setInterval(async () => {
    if (checking || document.hidden) return;
    checking = true;
    try { await refreshDownloadStatus(); } finally { checking = false; }
  }, 800) : null;
  if (!on) refreshDownloadStatus();
}

function helperDebugPanel() {
  if (!helperDebug) {
    helperDebug = createHelperDebug({
      document,
      container: $("helper-debug"),
      backend,
      copy: t,
      confirm: (text) => confirmChoice(text, "delete", t().delete, "settings", "helper-debug"),
      onError: setStatus,
      onChatChange: refreshLibrary,
      onOpenChat: async (id) => {
        const chat = chats.find((item) => item.id === id);
        if (chat) await openChat(chat);
      },
    });
  }
  return helperDebug;
}

async function showHelperDebug() {
  const enabled = settings.helper_debug === true;
  $("helper-debug-area").hidden = !enabled;
  await helperDebugPanel().show(enabled);
}

async function afterHelperReply(chatId) {
  if (!chats.find((item) => item.id === chatId)?.helper) return;
  const before = typeSelection(settings, "conversation").modelId;
  await refreshStatus();
  const after = typeSelection(settings, "conversation").modelId;
  if (after !== before && selectedModelType === "conversation" && detailMode === "setup") selectModelType("conversation");
  providers.refresh(true);
  await networkPanel?.refresh();
  await mcpPanel?.refresh();
  await thinkingSwitch.show(typeControls(selectedModelType, selectedSetupModel()).thinking ? selectedSetupModel() : null, true);
  await loadResponseSettings();
}

function labelHelpLink(button) {
  const copy = t();
  const topic = copy[HELP_LABELS[button.dataset.helpTopic]] || copy.help;
  setIconButton(button, "help", fill(copy.helpOpenTopic, { topic }));
}

let refreshAppearance;

function applyStrings() {
  safetyNotice?.translate();
  avatarPicker?.translate();
  linkNavigator?.translate();
  const copy = t();
  if (responseSettings && responseLocale !== locale()) {
    responseLocale = locale();
    responseSettings.translate();
  }
  document.documentElement.lang = locale();
  imageActivity.render();
  if (notifications) notifications.render();
  translateMarkup(document, locale());
  speech?.translate();
  helperDebug?.translate();
  networkPanel?.translate();
  speechChoice.render();
  mcpPanel?.translate();
  const categoryIcons = {appearance:"theme", conversation:"chats", memory:"memory", mcp:"link", search:"search", safety:"shield", advanced:"settings"};
  for (const [category, icon] of Object.entries(categoryIcons)) {
    const button = $("settings-category-" + category);
    if (!button.querySelector("svg")) button.insertAdjacentHTML("afterbegin", iconSvg(icon));
  }
  refreshAppearance?.();
  const currentCategory = document.querySelector("#settings-categories [aria-current]");
  setText("settings-title", currentCategory?.querySelector("[id$='-label']")?.textContent || currentCategory?.textContent || "");
  translateSettings($, locale(), currentCategory?.dataset.category);
  renderFilePicker();
  setIconButton($("new-chat"), "plus", copy.newChat);
  setIconButton($("new-profile"), "plus", copy.newProfile);
  setIconButton($("new-bank"), "plus", copy.newBank);
  setIconButton($("rename-bank"), "rename", copy.rename);
  setIconButton($("copy-bank"), "copy", copy.copyBank);
  setIconButton($("delete-bank"), "delete", copy.deleteBank);
  setIconButton($("save-bank-name"), "save", copy.saveBankName);
  setIconButton($("cancel-bank-name"), "cancel", copy.cancel);
  setIconButton($("switch-bank"), "check", copy.switchBank);
  setIconButton($("detach-bank"), "cancel", copy.detachBank);
  labelBankDrafts(copy);
  setIconButton($("save-settings"), "check", copy.saveSettings);
  $("save-settings").classList.remove("icon-button");
  $("save-settings").append(copy.saveSettings);
  labelModelActions($, copy);
  $("open-search").classList.remove("icon-button");
  $("open-search").classList.add("primary");
  $("open-search").append(copy.findModels);
  $("save-setup").classList.remove("icon-button");
  $("save-setup").append(copy.saveSettings);
  providers.translate();
  setIconButton($("pause-download"), "pause", copy.pause);
  setIconButton($("stop-download"), "stop", copy.stop);
  setIconButton($("resume-download"), "resume", copy.resume);
  setIconButton($("cancel-download"), "cancel", copy.cancel);
  setIconButton($("rename-chat"), "rename", copy.rename);
  setIconButton($("stop"), "stop", copy.stop);
  setIconButton($("reply-chat"), "reply", copy.reply);
  setIconButton($("request-image"), "image", copy.requestImage);
  setIconButton($("search-history"), "search", copy.searchHistoryAction);
  setIconButton($("search"), "search", copy.search);
  $("search").classList.remove("icon-button");
  $("search").append(copy.search);
  setIconButton($("search-downloads"), "downloads", copy.downloadsLabel);
  $("search-downloads").classList.remove("icon-button");
  $("search-downloads").append(copy.downloadsLabel);
  setIconButton($("search-download"), "downloads", copy.download);
  setIconButton($("delete-chat"), "delete", copy.deleteChat);
  setIconButton($("copy-profile"), "copy", copy.copy);
  setIconButton($("delete-profile"), "delete", copy.deleteProfile);
  setIconButton($("hide-panel"), "cancel", copy.hidePanel);
  setIconButton($("toggle-chat-settings"), "settings", copy.chatSettings);
  document.querySelectorAll(".help-link").forEach(labelHelpLink);
  if (!$("view-help").hidden) renderHelp();
  labelRailStats(copy);
  renderRailStats();
  applyPanel();
  fillLanguageMenu($("language"), document, copy);
  $("advanced-doc-link").setAttribute("href", referencePath(locale(), "advanced-settings"));
  $("preview-note").hidden = !backend.preview;
  const chat = chats.find((item) => item.id === currentChatId);
  renderConversationHeader(chat);
  if (chats.length) renderChatList();
  renderProfileScreen();
  renderModelScreen();
  relabelModelSearch();
  if (chat) {
    renderMessages(chat);
    renderCharacter(chat);
  }
  if (!$("view-memory").hidden) renderMemoryScreen();
  assistant?.paint();
}

function renderFilePicker() {
  const copy = t();
  pickers.photo.translate(copy.uploadPhoto, copy.noFile);
  pickers.gallery.translate(copy.galleryAddImages);
  $("profile-photo").title = copy.managePhoto;
  $("profile-photo").setAttribute("aria-label", copy.managePhoto);
}

function applyPanel() {
  const copy = t();
  $("character-panel").hidden = panelHidden;
  $("app").classList.toggle("panel-hidden", panelHidden);
  setIconButton($("toggle-panel"), "panel", panelHidden ? copy.showPanel : copy.hidePanel);
  $("toggle-panel").classList.remove("icon-button");
  $("toggle-panel").append(t().chatDetails);
  $("toggle-panel").setAttribute("aria-expanded", String(!panelHidden));
}

function setPanelHidden(hidden) {
  panelHidden = hidden;
  storePanelHidden(localStorage, hidden);
  applyPanel();
}

function applyChatReadOnly(chat) {
  const blocked = chatReadOnly(chat, profiles);
  $("chat-message").disabled = blocked;
  $("send-chat").disabled = blocked || streaming;
  $("reply-chat").disabled = blocked;
  $("request-image").disabled = blocked;
  chatSpeech?.block(blocked);
  if (blocked) $("composer-hint").textContent = t().chatReadOnly;
  else $("composer-hint").textContent = t().composerHint;
}

function setStreaming(value) {
  if (streaming !== value) watchChatImages(value);
  streaming = value;
  replyChatId = value ? currentChatId : null;
  replyPhase = "";
  syncComposer();
  const open = chats.find((item) => item.id === currentChatId);
  if (!value && downloadPoll) pollDownloads(false);
  $("send-chat").disabled = value || chatReadOnly(open, profiles);
  assistant?.block(value);
  if (!value) setChatActivity("");
}

async function stopCurrentChat() {
  try {
    await stopReply();
    setStatus(t().stop);
  } catch (err) {
    setStatus(String(err));
  }
}

function setChatActivity(phase) {
  replyPhase = phase;
  syncComposer();
}

async function listenChatReply(onChunk) {
  if (backend.preview || !window.__TAURI__ || !window.__TAURI__.event) return [];
  const chunk = await window.__TAURI__.event.listen("chat-chunk", (event) => onChunk(event.payload));
  const status = await window.__TAURI__.event.listen("chat-status", (event) => setChatActivity(event.payload));
  return [chunk, status];
}

function applyAppearance() {
  applyTheme(document.documentElement, settings.theme || "system", osDark());
  assistant?.paint();
}

function fillSelect(id, items, valueKey, labelFn) {
  const select = $(id);
  const previous = select.value;
  select.innerHTML = "";
  items.forEach((item) => {
    const option = document.createElement("option");
    option.value = item[valueKey];
    option.textContent = labelFn(item);
    select.append(option);
  });
  if ([...select.options].some((option) => option.value === previous)) {
    select.value = previous;
  }
}

function activateView(view) {
  if (!showScreen($, view)) return;
  storeScreen(sessionStorage, view);
  // Move one live stats widget, retaining the same samples and event handlers.
  const rail = $(`view-${view}`).querySelector(".rail, .help-nav");
  if (rail && $("rail-stats").parentElement !== rail) rail.append($("rail-stats"));
}

function showView(view) {
  if (view === "memory") {
    showView("profiles");
    showProfileTab($, "memory");
    openCharacterMemory();
    return;
  }
  activateView(view);
  if (view === "settings") {
    helperDebug?.refresh();
    if (!$("settings-group-safety").hidden) showPermissions();
  }
  if (view === "help") helpShown = renderHelp();
  if (view === "models") {
    detailMode = "setup";
    modelPanel = "model";
    renderModelScreen();
  }
}

function avatarNode(text) {
  const avatar = textNode("span", "avatar small", text);
  avatar.setAttribute("aria-hidden", "true");
  return avatar;
}

function profileAvatarNodes(profile) {
  const fallback = avatarNode(initials(profile.name));
  const image = document.createElement("img");
  image.className = "avatar small";
  image.alt = "";
  image.hidden = true;
  showAvatar(image, fallback, avatarSrc(profile.avatar_path));
  return [image, fallback];
}

function listItem(id, name, detail, active, onClick) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = `list-item${active ? " active" : ""}`;
  button.dataset.itemId = id;
  if (active) button.setAttribute("aria-current", "true");
  const text = document.createElement("span");
  text.className = "list-item-text";
  text.append(textNode("strong", "list-item-name", name), textNode("span", "list-item-detail", detail));
  button.append(text);
  button.onclick = onClick;
  return button;
}

function replaceItems(box, items) {
  const focused = box.contains(document.activeElement) ? document.activeElement.dataset.itemId : null;
  box.replaceChildren(...items);
  if (focused) items.find((item) => item.dataset.itemId === focused)?.focus();
}

function kindLabel(kind) {
  return kind === "ai" ? t().aiKind : t().userKind;
}

let characterEditor, characterMemory;
function characterPrompt() {
  const draft = profileDraft();
  const voice = draft.kind === "ai" ? [draft.story, draft.tone, draft.speaking_style, draft.example_lines, draft.limits] : [];
  return [draft.name, draft.relationship, draft.description, ...voice,
    ...physicalFacts(draft, t()).map(({label, value}) => label + " · " + value),
    draft.art_style || settings.art_style].filter(Boolean).join("\n");
}

async function openCharacterMemory() {
  const profile = profiles.find(p => p.id === selectedProfileId);
  const id = profile?.memory_bank_id;
  characterMemory.refresh(false);
  selectedBankId = null;
  $("bank-id").value = "";
  for (const field of ["bank-fact-id", "bank-fact", "bank-summary-id", "bank-summary"]) $(field).value = "";
  if (!id || profile.kind !== "ai") return;
  try {
    await selectBank(id);
  } catch (error) {
    setStatus(String(error));
  }
}

function renderProfileScreen() {
  characterEditor?.render();
  const profile = profiles.find((item) => item.id === selectedProfileId);
  const query = $("character-search").value.trim().toLowerCase();
  const shown = filterProfiles(profiles, profileFilter).filter(item =>
    [item.name, item.relationship, item.handle && "@" + item.handle].some(text => text?.toLowerCase().includes(query)));
  replaceItems($("profile-list"), shown.map((item) => {
    const row = listItem(
      item.id,
      item.name,
      item.handle ? "@" + item.handle : kindLabel(item.kind),
      item.id === selectedProfileId,
      () => selectProfile(item),
    );
    row.prepend(...profileAvatarNodes(item));
    return row;
  }));
  $("empty-profiles").hidden = shown.length > 0;
  setText("empty-profiles", profiles.length ? t().emptyProfilesFiltered : t().emptyProfiles);
  setText("profile-title", profile ? profile.name : t().newProfile);
  setText("profile-subtitle", [kindLabel($("profile-kind").value), profile?.relationship].filter(Boolean).join(" · "));
  const portrait = $("profile-heading-avatar");
  portrait.hidden = !profile;
  portrait.replaceChildren(...(profile ? profileAvatarNodes(profile) : []));
  setText("profile-initials", profile ? initials(profile.name) : "+");
  $("copy-profile").hidden = !profile;
  $("profile-avatar-gallery").hidden = !profile;
  $("delete-profile").hidden = !profile;
  $("persona-details").hidden = $("profile-kind").value !== "ai";
  $("profile-bank-row").hidden = true;
  setText("profile-options-note", $("profile-kind").value === "ai" ? t().profileConversationNote : t().profileConversationUserNote);
  $("profile-kind").disabled = Boolean($("profile-id").value);
  $("profile-kind-note").hidden = !$("profile-id").value;
  fillProfileBankSelect($("profile-bank").value || (profile && profile.memory_bank_id) || "");
  showAvatar($("profile-form-avatar"), $("profile-initials"), avatarSrc(profile && profile.avatar_path));
  showAvatar($("profile-avatar-preview"), $("profile-portrait"), avatarSrc(profile && profile.avatar_path));
  renderProfileSummary();
  renderGallery();
}

function mediaNode(record) {
  const spec = galleryMediaSpec(record);
  if (spec.tag === "a") {
    const label = document.createElement("span");
    label.className = "gallery-file";
    label.textContent = galleryLabel(record, t());
    return label;
  }
  const node = document.createElement(spec.tag === "img" ? "img" : spec.tag);
  node.src = imageSrc(record.path);
  if (spec.tag === "img") node.alt = "";
  return node;
}

async function loadReferenceReports() {
  try {
    referenceReports = (await backend.invoke("image_reference_reports")) || {};
  } catch (err) {
    setStatus(String(err));
  }
}

async function openGalleryPreview(record) {
  const profileId = selectedProfileId;
  const referenced = visibleReferenceIds().includes(record.id);
  const avatar = record.id === "avatar";
  if (!avatar) {
    selectedImageId = record.id;
    renderGallery();
  }
  await loadReferenceReports();
  const copy = t();
  const facts = avatar ? [] : galleryFacts(record, chats, copy);
  const report = referenceReports[record.path];
  if (report) facts.push({ label: copy.referencesUsed, value: referenceText(report, copy) });
  const spec = galleryMediaSpec(record);
  const kind = spec.tag === "img" ? "image" : spec.tag === "a" ? "file" : spec.tag;
  const opener = [...document.querySelectorAll("#profile-panel-gallery .gallery-item")]
    .find((item) => item.dataset.itemId === record.id) || null;
  const choice = await mediaViewerApi().preview({
    kind,
    path: record.path,
    src: avatar ? avatarSrc(record.path) : imageSrc(record.path),
    title: galleryLabel(record, copy),
    details: galleryDetails(facts, record, (avatar ? gallery.find((item) => item.path === record.path) : record)?.generation, copy),
    helpTopic: "gallery",
    helpSection: "how-to-use",
    actions: avatar ? [] : [
      ...(kind === "image" ? [
        { id: "gallery-avatar", icon: "persona", label: copy.useAsProfilePhoto, value: "avatar" },
        { id: "gallery-reference", icon: "image", label: referenced ? copy.contextRemoveReference : copy.contextUseReference, value: "reference" },
      ] : []),
      { id: "delete-gallery-item", icon: "delete", label: copy.deleteGallery, value: "delete" },
    ],
  }, opener);
  if (profileId !== selectedProfileId) return;
  if (choice === "avatar") return avatarPicker.choose(profileId, record.id);
  if (choice === "reference") {
    const ids = visibleReferenceIds();
    return saveReferences(referenced ? ids.filter(id => id !== record.id) : [...ids, record.id]);
  }
  if (choice !== "delete") return;
  const deleted = await deleteGalleryItem(record.id);
  if (!deleted && galleryRecord(gallery, record.id)) await openGalleryPreview(record);
}

function galleryItem(record, group = "all") {
  const copy = t();
  const card = document.createElement("div");
  card.className = "gallery-card";
  card.dataset.referenceId = record.id;
  card.dataset.profileId = selectedProfileId || "";
  card.dataset.kind = record.kind;
  const image = record.kind === "image";
  card.dataset.draggable = String(Boolean(selectedProfileId));
  const button = document.createElement("button");
  const label = galleryLabel(record, copy);
  button.type = "button";
  button.className = "gallery-item";
  button.dataset.itemId = record.id;
  button.title = label;
  button.setAttribute("aria-label", label);
  button.setAttribute("aria-pressed", String(record.id === selectedImageId));
  const media = mediaNode(record);
  if (record.id === "avatar") media.src = avatarSrc(record.path);
  if (record.kind === "audio") {
    button.innerHTML = iconSvg("audio");
  } else {
    media.addEventListener(image ? "load" : "loadedmetadata", () => {
      const ratio = image ? media.naturalWidth / media.naturalHeight : media.videoWidth / media.videoHeight;
      if (ratio > 0 && Number.isFinite(ratio)) {
        card.style.setProperty("--ratio", ratio);
        card.classList.toggle("landscape", ratio > 1.45);
        card.classList.toggle("portrait", ratio < 0.72);
        card.classList.toggle("wide", ratio > 1.4);
      }
    });
    button.append(media);
  }
  button.onclick = () => {
    openGalleryPreview(record);
  };
  const frame = document.createElement("div");
  frame.className = "gallery-frame";
  frame.append(button);
  const format = galleryFormat(record);
  if (format) {
    const badge = document.createElement("span");
    badge.className = "gallery-format";
    badge.textContent = format;
    badge.setAttribute("aria-hidden", "true");
    button.setAttribute("aria-description", fill(copy.galleryFormat, { format }));
    frame.append(badge);
  }
  card.append(frame);

  const actions = document.createElement("div");
  actions.className = "gallery-card-actions";
  const action = (icon, name, key, run) => {
    const control = forms.button("", icon, `${name}: ${label}`, run);
    control.classList.add("quiet");
    control.dataset.galleryAction = key;
    control.disabled = !selectedProfileId;
    actions.append(control);
  };
  const ids = visibleReferenceIds();
  if (group === "reference") {
    const index = ids.indexOf(record.id);
    const priority = document.createElement("span");
    priority.className = "gallery-priority";
    priority.textContent = String(index + 1);
    frame.append(priority);
    action("cancel", copy.galleryRemoveReference, "remove",
      () => saveReferences(moveReference(visibleReferenceIds(), record.id, "all")));
  } else if (image) {
    if (ids.includes(record.id)) {
      const included = document.createElement("button");
      included.className = "gallery-included";
      included.title = copy.galleryInReference;
      included.setAttribute("aria-label", copy.galleryInReference);
      included.setAttribute("role", "img");
      included.innerHTML = iconSvg("check");
      included.append(copy.galleryReference + " " + (ids.indexOf(record.id) + 1));
      included.title = copy.galleryRemoveReference;
      included.setAttribute("aria-label", copy.galleryRemoveReference);
      included.removeAttribute("role");
      included.onclick = () => saveReferences(moveReference(visibleReferenceIds(), record.id, "all"));
      actions.append(included);
    } else {
      action("plus", copy.galleryAddReference, "add",
        () => saveReferences(moveReference(visibleReferenceIds(), record.id, "reference")));
      actions.lastChild.classList.remove("icon-button");
      actions.lastChild.append(copy.galleryAddReference);
    }
  }
  if (record.id === "avatar") {
    const caption = document.createElement("span");
    caption.className = "gallery-avatar-label";
    caption.textContent = copy.galleryAvatar;
    frame.append(caption);
  }
  card.append(actions);
  return card;
}

function galleryAvatar(profile) {
  if (!profile || !profile.avatar_path) return null;
  return {
    id: "avatar",
    profile_id: profile.id,
    path: profile.avatar_path,
    kind: "image",
    prompt: t().galleryAvatar,
  };
}

function visibleReferenceIds() {
  const profile = profiles.find((item) => item.id === selectedProfileId);
  const avatar = galleryAvatar(profile);
  return orderedReferences(baseImageIds).filter((id) => {
    if (id === "avatar") return Boolean(avatar);
    const record = galleryRecord(gallery, id);
    return Boolean(record && record.kind === "image");
  });
}

async function deleteGalleryItem(id) {
  const choice = await askConfirm(t().deleteGalleryQuestion, [
    { id: "confirm-delete-gallery", icon: "delete", label: t().delete, value: true, primary: true },
    { id: "cancel-delete-gallery", icon: "cancel", label: t().cancel, value: false },
  ], "gallery", "how-to-use");
  if (!choice) return false;
  try {
    await backend.invoke("delete_gallery_item", { id });
    if (selectedImageId === id) selectedImageId = null;
    profiles = await backend.invoke("list_profiles");
    const profile = profiles.find((item) => item.id === selectedProfileId);
    baseImageIds = (profile && profile.base_image_ids) || [];
    await loadGallery();
    renderProfileScreen();
    return true;
  } catch (err) {
    setStatus(String(err));
    return false;
  }
}

function saveReferences(ids) {
  const profileId = selectedProfileId;
  if (!profileId) return Promise.resolve();
  const next = orderedReferences(ids);
  if (JSON.stringify(next) === JSON.stringify(visibleReferenceIds())) return referenceSaves;
  baseImageIds = next;
  renderGallery();
  pendingReferenceSaves += 1;
  referenceSaves = referenceSaves.then(async () => {
    try {
      const saved = await backend.invoke("set_gallery_references", { profile_id: profileId, ids: next });
      profiles = profiles.map((profile) => (profile.id === saved.id ? saved : profile));
    } catch (err) {
      setStatus(String(err));
      try {
        profiles = await backend.invoke("list_profiles");
      } catch (_reload) {
        // Keep the original error visible.
      }
      if (selectedProfileId === profileId) {
        const profile = profiles.find((item) => item.id === profileId);
        baseImageIds = [...((profile && profile.base_image_ids) || [])];
      }
    } finally {
      pendingReferenceSaves -= 1;
      if (pendingReferenceSaves === 0 && selectedProfileId === profileId) {
        const profile = profiles.find((item) => item.id === profileId);
        if (profile) baseImageIds = [...(profile.base_image_ids || [])];
        renderGallery();
      }
    }
  });
  return referenceSaves;
}

async function uploadGalleryImages(dropped = null, asReferences = false) {
  const input = $("gallery-upload-input");
  const files = [...(dropped || input.files || [])];
  const added = [];
  const profileId = selectedProfileId;
  if (!profileId || !files.length || galleryUploading) return;
  galleryUploading = true;
  renderGalleryControls();
  const errors = [];
  try {
    for (const file of files) {
      try {
        const data = await galleryUploadData(file, document);
        const record = await backend.invoke("upload_gallery_image", { profile_id: profileId, name: file.name, data });
        if (record.kind === "image") added.push(record.id);
      } catch (err) {
        const message = err && err.message === "too-large" ? t().galleryImageTooLarge : String(err);
        errors.push(`${file.name}: ${localizeError(message, locale())}`);
      }
    }
    await loadGallery();
    if (profileId === selectedProfileId && asReferences && added.length) {
      await saveReferences([...visibleReferenceIds(), ...added]);
    }
    setStatus(errors.join("\n"));
  } catch (err) {
    setStatus(String(err));
  } finally {
    input.value = "";
    galleryUploading = false;
    renderGalleryControls();
  }
}

const hiddenMedia = new Set();

function galleryRecords() {
  const avatar = galleryAvatar(profiles.find(item => item.id === selectedProfileId));
  let order;
  try {
    order = JSON.parse(localStorage.getItem("storyloom.gallery." + selectedProfileId) || "[]");
  } catch {
    order = [];
  }
  return galleryOrder(avatar ? [...gallery, avatar] : gallery, Array.isArray(order) ? order : []);
}

function renderGallery() {
  const copy = t();
  const profile = profiles.find((item) => item.id === selectedProfileId);
  const avatar = galleryAvatar(profile);
  const all = galleryRecords();
  const filters = $("media-filters");
  const shown = all.filter(record => !hiddenMedia.has(record.kind));
  setText("gallery-all-title", copy.galleryAll + " · " + shown.length);
  setText("gallery-order", copy.galleryOrder);
  filters.replaceChildren(...["image", "video", "audio"].map((kind, index) => {
    const button = document.createElement("button");
    button.className = "editor-action";
    button.dataset.mediaKind = kind;
    button.innerHTML = iconSvg(["image","scene","audio"][index]);
    button.append(copy[["imagesLabel","videoLabel","audioLabel"][index]] + " · " + all.filter(record => record.kind === kind).length);
    button.setAttribute("aria-pressed", String(!hiddenMedia.has(kind)));
    button.onclick = () => {
      if (hiddenMedia.has(kind)) hiddenMedia.delete(kind);
      else hiddenMedia.add(kind);
      renderGallery();
      filters.children[index].focus({preventScroll:true});
    };
    return button;
  }));
  setText("gallery-note", galleryNote(selectedProfileId, all, copy));
  const ids = visibleReferenceIds();
  const references = ids.map((id) => id === "avatar" ? avatar : galleryRecord(gallery, id));
  const controls = $("reference-controls");
  const manage = textNode("button", "", copy.referenceManagement);
  manage.insertAdjacentHTML("afterbegin", iconSvg("image"));
  manage.onclick = () => showProfileTab($, "gallery");
  setText("reference-count", copy.selectedRefs.replace(/\{count\}/, references.length));
  $("gallery-reference-grid").dataset.dropHint = copy.dropReference;
  const previews = references.slice(0,3).map(record => {
    const image = document.createElement("img");
    image.src = record.id === "avatar" ? avatarSrc(record.path) : imageSrc(record.path);
    image.alt = galleryLabel(record,copy);
    return image;
  });
  controls.replaceChildren(...previews, references.length > 3 ? "+" + (references.length - 3) : "", manage);
  for (const id of ["persona-style","persona-scenes","persona-media"]) {
    const field = $(id);
    const inherited = field.querySelector('option[value=""]');
    const source = $(id.replace("persona-", "settings-"));
    const value = source.type === "checkbox"
      ? field.querySelector('option[value="' + scenesValue(source.checked) + '"]')?.textContent
      : source.selectedOptions?.[0]?.textContent;
    if (inherited) inherited.textContent = copy.inheritSettings + (value ? " · " + value : "");
  }
  const active = document.activeElement;
  const activeCard = active && active.closest ? active.closest(".gallery-card") : null;
  const activeGroup = activeCard && activeCard.closest("[data-gallery-group]");
  const focus = activeGroup && active.dataset.galleryAction
    ? { group: activeGroup.dataset.galleryGroup, id: activeCard.dataset.referenceId, action: active.dataset.galleryAction }
    : null;
  replaceItems($("gallery-reference-grid"), references.map((record) => galleryItem(record, "reference")));
  replaceItems($("gallery-grid"), shown.map((record) => galleryItem(record, "all")));
  $("gallery-reference-empty").hidden = references.length > 0;
  pickers.gallery.translate(copy.galleryAddImages);
  if (focus) {
    const group = $(focus.group === "reference" ? "gallery-reference-grid" : "gallery-grid");
    const card = [...group.children].find((item) => item.dataset.referenceId === focus.id);
    if (card) {
      const controls = [...card.querySelectorAll("button:not(:disabled)")];
      const target = controls.find((item) => item.dataset.galleryAction === focus.action) || controls[0];
      if (target) target.focus({ preventScroll: true });
    }
  }
  renderGalleryControls();
}

function renderGalleryControls() {
  const accepted = galleryAccepted(galleryRecord(gallery, selectedImageId), chats);
  const videoAllowed = videoOfferAllowed(accepted, VIDEO_GENERATION_AVAILABLE);
  $("gallery-generate-image").disabled = galleryBusy || !selectedProfileId || !$("gallery-prompt").value.trim();
  $("gallery-count").disabled = galleryBusy;
  $("gallery-generate-video").disabled = !videoAllowed;
  $("gallery-video-rule").hidden = videoAllowed;
  $("gallery-upload").disabled = galleryUploading || !selectedProfileId;
}

async function loadGallery() {
  const profileId = selectedProfileId;
  const records = profileId ? await backend.invoke("list_gallery", { profile_id: profileId }) : [];
  // Another profile may have been opened while this one was loading.
  if (profileId !== selectedProfileId) return;
  gallery = records;
  renderGallery();
}

let galleryRefresh = Promise.resolve();

async function generateGalleryImage() {
  const profileId = selectedProfileId;
  const request = $("gallery-prompt").value.trim();
  if (!profileId || !request || galleryBusy) return;
  galleryBusy = true;
  renderGalleryControls();
  try {
    await referenceSaves;
    await withImageActivity("generate_gallery_image", {
      profile_id: profileId,
      prompt: request,
      user_prompt: request,
      count: galleryCount($("gallery-count").value),
    });
    await galleryRefresh;
    await loadGallery();
  } catch (err) {
    imageErrorStatus(err);
    await galleryRefresh;
    await loadGallery().catch(() => {});
  } finally {
    galleryBusy = false;
    renderGalleryControls();
  }
}

function renderProfileSummary() {
  const draft = profileDraft();
  const name = draft.name.trim();
  setText("profile-portrait", name ? initials(name) : "+");
  setText("profile-summary-name", name);
  setText("profile-summary-kind", kindLabel(draft.kind));
  renderFacts($("profile-summary"), summaryFacts(draft, setups, t()));
}

function selectProfile(profile, defaults) {
  const profileId = profile ? profile.id : null;
  if (!profile) showProfileTab($, "personality");
  if (profileId !== selectedProfileId) {
    gallery = [];
    selectedImageId = null;
    $("gallery-prompt").value = "";
  }
  selectedProfileId = profileId;
  baseImageIds = [...((profile && profile.base_image_ids) || [])];
  fillProfileForm(profile || { id: "", kind: $("profile-kind").value, name: "", ...defaults });
  renderProfileScreen();
  if (!$("profile-panel-memory").hidden) openCharacterMemory();
  loadGallery().catch((err) => setStatus(String(err)));
}

function selectModel(modelId) {
  selectedModelId = modelId;
  detailMode = "file";
  modelPanel = "model";
  renderModelScreen();
}

function typeChoices(type) {
  return optionChoices(models, type, locale());
}

function typeModelFor(type) {
  return optionTypeModel(models, settings, type, locale());
}

function conversationModel() {
  return typeModelFor("conversation");
}

function selectModelType(type) {
  selectedModelType = type;
  const selection = typeSelection(settings, type);
  const choices = typeChoices(type);
  const model = typeModelFor(type);
  const setup = setupForType(setups, model?.spec.id, selection.setupId);
  selectedModelId = model?.spec.id || null;
  selectedSetupId = setup?.id || null;
  detailMode = "setup";
  modelPanel = "model";
  fillTypeModels(selectedModelType, choices);
  selectSetup(setup || { id: "", name: modelTypeLabel(type, t()), model_id: selectedModelId });
  if (selectedModelId) setupChoice.set(selectedModelId);
  renderModelScreen();
}

function fillTypeModels(type, choices) {
  if (type === "guard") {
    const { menu, value } = guardMenu(models, settings, t(), locale(), selectedModelId);
    setupChoice.fill(menu, value);
    return;
  }
  const previous = setupChoice.value();
  const kept = choices.some((model) => model.spec.id === previous);
  const current = selectedModelId || typeSelection(settings, type).modelId;
  setupChoice.fill(modelMenu(dropdownChoices(choices, current), t(), (model) => optionLabel(model, type, locale(), t())), previous);
  if (modelCleared(settings, type)) {
    setupChoice.set(selectedModelId || "");
    return;
  }
  const fallback = kept ? null : typeModelFor(type);
  if (fallback) setupChoice.set(fallback.spec.id);
}

function selectListedSetup(setup) {
  selectedSetupId = setup?.id || null;
  selectedModelId = setup?.model_id || selectedModelId || models[0]?.spec.id || null;
  detailMode = "setup";
  modelPanel = "model";
  selectSetup(setup || null);
  renderModelScreen();
}

function selectedSetupModel() {
  if (selectedModelType === "guard") {
    const found = models.find((item) => item.spec.id === setupChoice.value());
    return found && guardCapable(found) ? found : null;
  }
  const chosen = setupChoice.value() || selectedModelId;
  const found = models.find((item) => item.spec.id === chosen) || models.find((item) => item.spec.id === selectedModelId) || null;
  return found && modelMatchesType(found, selectedModelType) ? found : null;
}

function conversationChosen(model) {
  return settings.conversation_chosen === true || Boolean(model && linkedConversation === model.spec.id);
}

function syncConversationSetup(model) {
  const chosen = selectedModelType === "conversation" ? conversationChosen(model) : Boolean(model);
  conversationSetup.show({
    type: selectedModelType, model, models, recognition: typeSelection(settings, "image_recognition").modelId, chosen,
    cleared: !model && modelCleared(settings, selectedModelType), recognitionCleared: modelCleared(settings, "image_recognition"),
  });
}

let setupTab = "choice";
let tabType = "";
function renderSelectedModel() {
  const step = $("conversation-model-step");
  const list = $("conversation-models");
  let summary = document.getElementById("model-summary");
  if (!summary) {
    summary = document.createElement("section");
    summary.id = "model-summary";
    step.before(summary);
  }
  let pickerRow = document.getElementById("selected-model-row");
  if (!pickerRow) {
    pickerRow = textNode("div", "setting", "");
    pickerRow.id = "selected-model-row";
    summary.before(pickerRow);
  }
  pickerRow.hidden = true;
  const model = selectedSetupModel();
  const ready = Boolean(model && conversationSetup.ready() && !step.hidden);
  $("conversation-source-heading").textContent = t().sourceLabel;
  $("conversation-model-heading").textContent = t().model;
  $("conversation-details-heading").textContent = t().modelDetailsLabel;
  summary.hidden = !ready;
  const key = ready ? selectedModelType + ":" + model.spec.id : "";
  if (summary.dataset.model !== key) {
    summary.dataset.model = key;
    summary.dataset.expanded = "false";
  }
  const expanded = summary.dataset.expanded === "true";
  list.hidden = ready && !expanded && !list.querySelector("#conversation-error");
  if (!ready) return;
  const copy = t();
  const heading = textNode("div", "editor-line", "");
  heading.append(textNode("strong", "group-title", copy.selectedModelLabel),
    textNode("span", "note", modelStateLabel(model, copy)));
  const facts = [formatLabel(model.spec.format, copy), model.spec.size_bytes && formatSize(model.spec.size_bytes, locale()), model.spec.license]
    .filter(Boolean).join(" · ");
  const actions = textNode("div", "actions", "");
  const control = (label, run) => {
    const button = textNode("button", "secondary", label);
    button.type = "button";
    button.onclick = run;
    actions.append(button);
    return button;
  };
  if (!$("setup-behavior").hidden) control(copy.configureModel, () => {
    setupTab = "behavior";
    renderSetupTabs();
    $("model-tabs").querySelector(".active")?.focus();
  });
  control(copy.modelDetailsLabel, () => selectModel(model.spec.id));
  const name = model.spec.name.replace(/^\S+\/\S+\s+/, "");
  if (!conversationSetup.dropdown() && list.children.length) {
    const toggle = control(expanded ? copy.closeNotice : copy.changeModelChoice, () => {
      summary.dataset.expanded = String(!expanded);
      renderSelectedModel();
      if (!expanded) list.querySelector("input,select,button")?.focus();
      else pickerRow.querySelector("[aria-expanded]")?.focus();
    });
    toggle.setAttribute("aria-expanded", String(expanded));
    toggle.setAttribute("aria-controls", list.id);
    const caption = textNode("div", "setting-text", "");
    caption.append(textNode("strong", "setting-name", copy.model),
      textNode("span", "note", model.spec.name.split(" ")[0]));
    toggle.textContent = expanded ? copy.closeNotice : name;
    toggle.title = copy.changeModelChoice;
    toggle.setAttribute("aria-label", expanded ? copy.closeNotice : copy.changeModelChoice + " · " + name);
    toggle.insertAdjacentHTML("beforeend", iconSvg(expanded ? "cancel" : "search"));
    pickerRow.replaceChildren(caption, toggle);
    pickerRow.hidden = false;
  }
  const title = textNode("h3", "", name);
  title.title = model.spec.name;
  summary.replaceChildren(heading, title, textNode("span", "note", facts), actions);
}

function renderSetupTabs() {
  renderSelectedModel();
  const tabs = $("model-tabs");
  if (tabType !== selectedModelType) setupTab = "choice";
  tabType = selectedModelType;
  const keys = {choice:"modelProviderTab", behavior:"setupBehavior", duties:"setupDuties"};
  const visible = Object.keys(keys).filter(key => !$("setup-" + key).hidden);
  if (!visible.includes(setupTab)) setupTab = "choice";
  $("model-setups").dataset.tab = setupTab;
  $("model-config").dataset.tab = setupTab;
  const signature = [locale(), ...visible].join("-");
  if (tabs.dataset.signature !== signature) {
    tabs.dataset.signature = signature;
    tabs.replaceChildren(...visible.map(key => {
      const button = textNode("button", "tab", t()[keys[key]]);
      button.dataset.key = key;
      button.onclick = () => { setupTab = key; renderSetupTabs(); };
      return button;
    }));
  }
  for (const button of tabs.children) {
    const active = button.dataset.key === setupTab;
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
  }
}

function applySetupFeatures() {
  const model = selectedSetupModel();
  const conversation = selectedModelType === "conversation";
  syncConversationSetup(model);
  const dropdown = conversationSetup.dropdown();
  $("setup-model-field").hidden = !dropdown;
  if (dropdown) fillModelMenu($("setup-model-choice"), (tag) => document.createElement(tag), setupChoice.menu(), setupChoice.value(), { none: conversationCopy(locale()).none, local: true, placeholder: conversationCopy(locale()).chooseModel });
  const covered = selectedModelType === "image_recognition" && !visibleModelTypes(conversationModel()).includes("image_recognition");
  $("recognition-covered").hidden = !covered;
  $("recognition-covered").textContent = covered ? t().recognitionCovered : "";
  const typeShown = typeControls(selectedModelType, model, conversationSetup.sampling());
  const waiting = dropdown ? !model || conversationSource(model.spec.id) !== "local" : !conversationSetup.ready();
  const controls = waiting ? { ...typeShown, image: false, audio: false, embedding: false, recommend: false, gpu: false, thinking: false, context: false, sampling: false, summarization: false, memory: false, history: false, recognition: false, save: false } : typeShown;
  const available = typeChoices(selectedModelType).some((item) => !dropdown || conversationSource(item.spec.id) === "local");
  renderOptionNote($("model-option-note"), waiting ? null : model, selectedModelType, locale(), t());
  const row = (id) => $(id).closest(".setting");
  $("setup-recognition").hidden = !controls.recognition;
  $("setup-gpu-field").hidden = !controls.gpu || !gpuChoiceVisible(machine?.hardware);
  $("setup-context-row").hidden = !controls.context;
  row("setup-context").hidden = !controls.context;
  $("setup-sampling").hidden = !controls.sampling;
  for (const [name, id] of Object.entries(SETUP_SAMPLING)) {
    row(id).hidden = !controls.samples.includes(name);
  }
  row("setup-summarization").hidden = !controls.summarization;
  row("setup-extraction").hidden = !controls.memory;
  row("setup-history").hidden = !controls.history;
  $("setup-tasks").hidden = !(controls.summarization || controls.memory || controls.history);
  $("setup-compression").closest(".field").hidden = !controls.summarization;
  $("setup-limits-note").hidden = !controls.sampling || isExternalModel(model?.spec?.id);
  $("setup-image").hidden = !controls.image;
  $("setup-audio").hidden = !controls.audio;
  $("setup-embedding-row").hidden = !controls.embedding;
  $("reindex-embeddings").hidden = !controls.embedding || !available;
  $("setup-empty").hidden = available || !dropdown || selectedModelType === "guard";
  $("save-setup").hidden = !controls.save || !available;
  thinkingSwitch.show(controls.thinking ? model : null).then(() => { syncSetupCards($); renderSetupTabs(); });
  if (controls.image || controls.audio) mediaSettings.show(selectedModelType, model, settings);
  recommendation.show(controls.recommend ? selectedModelType : "", models, settings);
  syncSetupCards($);
  renderSetupTabs();
}

async function chooseSetupModel() {
  if (!await permissions.approve(setupChoice.value(), selectedModelType)) {
    setupChoice.set(settings[selectedModelType + "_model_id"] || "");
    return;
  }
  selectedModelId = setupChoice.value();
  let setup = setupForType(setups, selectedModelId, "");
  const remote = isRemoteModel(selectedModelId) || isExternalModel(selectedModelId)
    ? models.find((item) => item.spec.id === selectedModelId)
    : null;
  if (!setup && remote && modelUses(remote).setups) {
    try {
      setup = await backend.invoke("save_setup", { draft: { name: remote.spec.name, model_id: selectedModelId } });
      setups = await backend.invoke("list_setups");
    } catch (err) {
      setStatus(String(err));
    }
  }
  if (selectedModelType === "conversation") settings = { ...settings, conversation_chosen: true };
  selectSetup(setup || { id: "", name: modelTypeLabel(selectedModelType, t()), model_id: selectedModelId });
  applySetupFeatures();
  refreshSetupContext(true);
  try {
    await saveTypeSettings(selectedModelType, selectedModelId, setup?.id, optionSettings(selectedModelType, selectedModelId));
  } catch (err) {
    setStatus(String(err));
  }
  renderModelScreen();
}

async function clearSetupModel() {
  const type = selectedModelType;
  try {
    await saveTypeSettings(type, "", "");
    setStatus("");
  } catch (err) {
    setStatus(String(err));
    return;
  }
  linkedConversation = "";
  selectedModelId = null;
  selectedSetupId = null;
  selectSetup({ id: "", name: modelTypeLabel(type, t()), model_id: "" });
  fillTypeModels(type, typeChoices(type));
  renderModelScreen();
}

async function saveTypeSettings(type, modelId, setupId, changes = {}) {
  settings = await backend.invoke("save_settings", {
    settings: { ...settings, ...changes, ...(modelId ? {} : clearedChoice(settings, type)), ...typeChoice(type, modelId, setupId) },
  });
  settingsDraft.load(settings);
}

function selectSetup(setup) {
  fillSetupForm(setup || { id: "", name: "", model_id: selectedModelId });
  applySetupFeatures();
}

function downloadStateLabel(state, copy) {
  if (state === "running") return copy.downloadRunning;
  if (state === "paused") return copy.downloadPaused;
  if (state === "stopped") return copy.downloadStopped;
  if (state === "cancelled") return copy.downloadCancelled;
  if (state === "error") return copy.downloadError;
  return "";
}

function renderDownloadControls(model, copy) {
  const jobId = downloadJobId(model.spec.id);
  const job = modelDownload(downloadJob, downloadRecords, jobId);
  const same = !job.id || job.id === jobId;
  const running = same && job.state === "running";
  const held = same && resumableDownload(job);
  $("download-model").hidden = model.installed || running || held;
  $("pause-download").hidden = !running;
  $("stop-download").hidden = !running;
  $("resume-download").hidden = model.installed || !held;
  $("cancel-download").hidden = model.installed || !(running || held);
  const status = $("download-status");
  if (!same || !downloadStateLabel(job.state, copy)) {
    status.hidden = true;
    status.textContent = "";
    return;
  }
  status.hidden = false;
  const resume = downloadResumeText(job, copy);
  status.textContent = downloadStatusText(downloadStateLabel(job.state, copy), job, copy, resume);
}

async function refreshDownloadStatus() {
  try {
    const next = await backend.invoke("download_status");
    // The status poll can land before the download command marks the job running.
    if (downloadStarting && next.state !== "running" && next.state !== "complete" && next.state !== "error") {
      return;
    }
    if (next.state === "running") downloadStarting = false;
    downloadJob = next;
  } catch (_err) {
    if (downloadJob.state !== "running") downloadJob = { state: "idle", id: null, bytes: 0, total: 0 };
  }
  await refreshDownloadList(downloadJob.state === "running" || Boolean(downloadPoll));
}

function downloadListLabel(state, copy) {
  if (state === "complete") return copy.downloadComplete;
  if (state === "error") return copy.downloadError;
  return downloadStateLabel(state, copy) || state;
}

function downloadRow(record) {
  const copy = t();
  const row = document.createElement("div");
  row.className = "download-row";
  row.dataset.downloadId = record.id;
  row.dataset.state = record.state;
  const top = document.createElement("div");
  top.className = "download-row-top";
  const name = document.createElement("strong");
  name.textContent = record.name || record.id;
  const state = document.createElement("span");
  state.className = "download-amount";
  top.append(name, state);
  const controls = document.createElement("div");
  controls.className = "download-controls";
  const add = (icon, label, command, primary) => {
    const button = document.createElement("button");
    button.type = "button";
    if (primary) button.className = "primary";
    setIconButton(button, icon, label);
    button.addEventListener("click", () => controlListedDownload(record.id, command));
    controls.append(button);
  };
  if (record.state === "running") {
    add("pause", copy.pause, "pause_download");
    add("stop", copy.stop, "stop_download");
  }
  if (record.state === "paused" || record.state === "stopped") add("resume", copy.resume, "resume_download", true);
  if (["stopped", "cancelled", "error"].includes(record.state)) add("retry", copy.retry, "retry_download", true);
  add("delete", copy.delete, "delete_download");
  row.append(top);
  const bar = document.createElement("progress");
  bar.className = "download-bar";
  bar.max = 100;
  bar.setAttribute("aria-label", fill(copy.downloadProgressFor, { name: record.name || record.id }));
  const note = document.createElement("p");
  note.className = "note download-resume";
  row.append(bar, note, controls);
  updateDownloadRow(row, record, copy, downloadListLabel(record.state, copy));
  return row;
}

// Keep focus, scroll position and expanded model parts intact between progress ticks.
function updateDownloadProgress() {
  const list = $("download-list");
  const copy = t();
  const rows = new Map(Array.from(list.children, row => [row.dataset.downloadId, row]));
  downloadRecords.forEach((record, index) => {
    let row = rows.get(record.id);
    if (row?.dataset.state === record.state) updateDownloadRow(row, record, copy, downloadListLabel(record.state, copy));
    else {
      const replacement = downloadRow(record);
      row?.replaceWith(replacement);
      row = replacement;
    }
    if (list.children[index] !== row) list.insertBefore(row, list.children[index] || null);
    rows.delete(record.id);
  });
  for (const row of rows.values()) row.remove();
  $("downloads-empty").hidden = !downloadRecords.length;
  const model = detailMode === "file" ? pickModel(models, selectedModelId) : selectedSetupModel();
  if (model && downloadJobId(model.spec.id) === downloadJob.id) renderDownloadControls(model, copy);
}

const fileCards = new Map();
let fileCardsLoading = false;

function capabilityMarks(model, copy) {
  const icons = document.createElement("span");
  icons.className = "capability-icons";
  modelCapabilities(model).forEach((capability) => {
    const icon = capabilityIcon(capability);
    if (!icon) return;
    const mark = document.createElement("span");
    mark.className = "capability-icon";
    mark.title = capabilityLabel(capability, copy);
    mark.setAttribute("aria-label", capabilityLabel(capability, copy));
    mark.innerHTML = iconSvg(icon);
    icons.append(mark);
  });
  return icons;
}

function downloadedModelRow(model) {
  const copy = t();
  const row = document.createElement("div");
  row.className = "download-row model-file-row";
  row.dataset.modelId = model.spec.id;
  const top = document.createElement("div");
  top.className = "download-row-top";
  const identity = document.createElement("div");
  identity.className = "model-file-identity";
  const name = document.createElement("strong");
  name.textContent = model.spec.name;
  identity.append(name, capabilityMarks(model, copy));
  const meta = document.createElement("div");
  meta.className = "model-file-meta";
  const state = document.createElement("span");
  state.textContent = [
    formatLabel(model.spec.format, copy),
    modelStateLabel(model, copy),
    formatSize(model.spec.size_bytes, locale()),
  ].filter(Boolean).join(" · ");
  const controls = document.createElement("div");
  controls.className = "download-controls";
  const open = document.createElement("button");
  open.type = "button";
  open.className = "icon-button";
  setIconButton(open, "open", copy.openModel);
  open.addEventListener("click", () => selectModel(model.spec.id));
  controls.append(open);
  if (model.missing) {
    const download = document.createElement("button");
    download.type = "button";
    download.className = "primary icon-button";
    setIconButton(download, "downloads", copy.download);
    download.addEventListener("click", () => startModelDownload("download_model", model.spec.id));
    controls.append(download);
  }
  if (!isRemoteModel(model.spec.id)) {
    const remove = document.createElement("button");
    remove.type = "button";
    setIconButton(remove, "delete", copy.delete);
    remove.addEventListener("click", () => deleteInstalledModel(model.spec.id));
    controls.append(remove);
  }
  meta.append(state, controls);
  top.append(identity, meta);
  const detail = document.createElement("div");
  detail.className = "model-file-detail";
  const description = fileCards.get(hubRepo(model))?.description || "";
  if (description) {
    const blurb = document.createElement("p");
    blurb.textContent = description;
    detail.append(blurb);
  }
  const page = modelPageUrl(model);
  if (page && !MODEL_SEARCH) {
    const source = document.createElement("p");
    source.className = "note";
    source.textContent = page;
    detail.append(source);
  } else if (page) {
    const link = createRepoLink(document, {
      repo: hubRepo(model),
      page,
      label: copy.modelPage,
      open: (repo) => openRepoInSearch(repo, model.spec.format),
    });
    detail.append(link);
  }
  row.append(top);
  if (detail.childNodes.length) row.append(detail);
  if (model.installed && (model.spec.format === "image" || modelUses(model).image)) {
    const parts = document.createElement("div");
    parts.className = "model-file-parts";
    parts.hidden = true;
    row.append(parts);
    fillModelFileParts(model.spec.id, parts);
  }
  return row;
}

async function fillModelFileParts(modelId, box) {
  try {
    const layout = await inspectImageLayout(backend, modelId);
    if (!box.isConnected || layout.layout === "single") return;
    const missing = (layout.parts || []).filter((part) => !part.present);
    box.hidden = false;
    const note = document.createElement("p");
    note.className = "note";
    note.textContent = imageLayoutNote(layout);
    const rows = (layout.parts || []).map((part) => imagePartRow(modelId, part, layout.family));
    box.replaceChildren(note, ...rows);
    if (!missing.length) box.dataset.ready = "true";
  } catch (err) {
    if (!box.isConnected) return;
    box.hidden = false;
    box.textContent = localizeError(String(err), locale());
  }
}

function renderDownloadList() {
  const list = $("download-list");
  if (!list) return;
  const copy = t();
  setText("downloaded-models-space", downloadedSpaceText(models, copy, locale()));
  replaceItems(list, downloadRecords.map(downloadRow));
  $("downloads-empty").hidden = downloadRecords.length > 0;
  const downloaded = (models || []).filter((model) => model.installed && !isExternalModel(model.spec.id) && modelMatchesCapability(model, modelCapability));
  replaceItems($("downloaded-models"), downloaded.map(downloadedModelRow));
  $("downloaded-models-empty").hidden = downloaded.length > 0;
  const needed = new Set((setups || []).map((setup) => setup.model_id));
  const missing = (models || []).filter((model) => needed.has(model.spec.id) && !model.installed && modelMatchesCapability(model, modelCapability));
  replaceItems($("missing-models"), missing.map(downloadedModelRow));
  $("missing-models-empty").hidden = missing.length > 0;
}

async function loadFileCards() {
  if (fileCardsLoading || !MODEL_SEARCH) return;
  const repos = [...new Set((models || []).filter((model) => model.installed || model.missing).map(hubRepo).filter(Boolean))];
  const pending = repos.filter((repo) => !fileCards.has(repo));
  if (!pending.length) return;
  fileCardsLoading = true;
  try {
    for (let i = 0; i < pending.length; i += 3) {
      await Promise.all(pending.slice(i, i + 3).map(async (repo) => {
        try {
          const detail = await backend.invoke("hub_model", { repo });
          fileCards.set(repo, { description: detail.description || "" });
        } catch (_err) {
          fileCards.set(repo, { description: "" });
        }
      }));
    }
  } finally {
    fileCardsLoading = false;
  }
  renderDownloadList();
}

async function openRepoInSearch(repo, format) {
  modelPanel = "search";
  renderModelScreen();
  const fields = repoSearchFields(repo, $("search-sort").value);
  $("search-query").value = fields.query;
  $("search-format").value = fields.format;
  hubFilters.reset();
  searchScope = { type: "", provider: "", back: "downloads" };
  renderSearchHeader();
  $("search-back").focus();
  await modelSearch.openRepo(repo, { sort: fields.sort, format });
  if (document.activeElement === $("search-back") && modelSearch.state.selected.toLowerCase() === repo.toLowerCase()) {
    $("search-results").querySelector(".search-hit.active")?.focus();
  }
}

let finishedDownloadTimer = 0;

async function refreshDownloadList(progressOnly = false) {
  try {
    downloadRecords = await backend.invoke("list_downloads");
  } catch (_err) {
    return; // Keep the last known list on a transient read failure.
  }
  if (progressOnly) {
    updateDownloadProgress();
    return;
  }
  renderModelScreen();
  loadFileCards();
  if (downloadRecords.some((record) => record.state === "complete")) {
    clearTimeout(finishedDownloadTimer);
    finishedDownloadTimer = setTimeout(() => refreshDownloadList(true), 8500);
  }
}

async function controlListedDownload(id, command) {
  try {
    if (command === "resume_download" || command === "retry_download") {
      if (String(id).startsWith("speech-cohere-nano|")) {
        announceDownload(downloadName(id, models, downloadRecords));
        pollDownloads(true);
        try {
          await backend.invoke("install_speech_model");
        } finally {
          pollDownloads(false);
        }
        return;
      }
      if (String(id).startsWith("image-part|")) {
        await resumeImagePartDownload(id);
        return;
      }
      await startModelDownload(command === "retry_download" ? "download_model" : "resume_download", id);
      return;
    }
    if (command === "delete_download") {
      const choice = await askConfirm(t().deleteDownloadQuestion, [
        { id: "confirm-delete-download", icon: "delete", label: t().delete, value: true, primary: true },
        { id: "cancel-delete-download", icon: "cancel", label: t().cancel, value: false },
      ]);
      if (!choice) return;
      await backend.invoke("delete_download", { id });
      await refreshDownloadList();
      await refreshDownloadStatus();
      return;
    }
    downloadJob = await backend.invoke(command, { id });
    await refreshDownloadStatus();
  } catch (err) {
    setStatus(String(err));
  }
}

function watchDownload() {
  const token = ++downloadWatch;
  const tick = async () => {
    if (token !== downloadWatch) return;
    await refreshDownloadStatus();
    if (token === downloadWatch && downloadJob.state === "running") {
      setTimeout(tick, 400);
    }
  };
  tick();
}

async function resumeImagePartDownload(id) {
  const [, modelId, role] = String(id).split("|");
  if (!modelId || !role) return;
  const layout = await backend.invoke("image_model_layout", { model_id: modelId });
  const part = (layout.parts || []).find((item) => item.role === role);
  const option = imagePartSource(downloadRecords.find((record) => record.id === id), part);
  if (!option) {
    setStatus(t().imagePartNone);
    return;
  }
  await startImagePartDownload(modelId, role, option);
}

async function startModelDownload(command, modelId) {
  const id = modelId || selectedModelId;
  if (!id) return;
  const model = pickModel(models, id);
  downloadJob = startingDownload(downloadJobId(id), downloadJob, downloadRecords, model?.spec.size_bytes);
  downloadStarting = true;
  renderModelScreen();
  announceDownload(downloadName(id, models, downloadRecords));
  watchDownload();
  try {
    await backend.invoke(command, { id });
    downloadStarting = false;
    downloadWatch += 1;
    await refreshStatus();
    await refreshDownloadStatus();
  } catch (err) {
    downloadStarting = false;
    downloadWatch += 1;
    await refreshDownloadStatus();
    const text = String(err);
    if (!/download paused|download stopped|download cancelled/.test(text)) setStatus(text);
  }
}

async function deleteInstalledModel(id) {
  const choice = await askConfirm(t().deleteModelQuestion, [
    { id: "confirm-delete-model", icon: "delete", label: t().delete, value: true, primary: true },
    { id: "cancel-delete-model", icon: "cancel", label: t().cancel, value: false },
  ]);
  if (!choice) return;
  try {
    await backend.invoke("delete_installed_model", { id });
    await refreshStatus();
    await refreshDownloadList();
    setStatus("");
  } catch (err) {
    setStatus(String(err));
  }
}

async function signalDownload(command) {
  try {
    downloadJob = await backend.invoke(command, command === "cancel_download" && selectedModelId ? { id: downloadJobId(selectedModelId) } : {});
    renderModelScreen();
    if (command === "cancel_download") await refreshDownloadStatus();
  } catch (err) {
    setStatus(String(err));
  }
}

function renderModelScreen() {
  const copy = t();
  if (!MODEL_TYPES.includes(selectedModelType)) selectedModelType = "conversation";
  if (detailMode === "setup" && modelPanel === "model") {
    const selection = typeSelection(settings, selectedModelType);
    const choices = typeChoices(selectedModelType);
    if (selectedModelType === "guard") {
      fillTypeModels("guard", choices);
      selectedModelId = setupChoice.value() || null;
    }
    const currentOk = selectedModelType === "guard" || (modelCleared(settings, selectedModelType) && !selectedModelId) || choices.some((item) => item.spec.id === setupChoice.value());
    if (!currentOk || !setupForm.name) {
      const modelChoice = typeModelFor(selectedModelType);
      const setup = setupForType(setups, modelChoice?.spec.id, selection.setupId);
      selectedModelId = modelChoice ? modelChoice.spec.id : null;
      selectedSetupId = setup?.id || null;
      fillTypeModels(selectedModelType, choices);
      fillSetupForm(setup || { id: "", name: modelTypeLabel(selectedModelType, copy), model_id: selectedModelId });
      if (selectedModelId) setupChoice.set(selectedModelId);
    }
  }
  const model = detailMode === "file" ? pickModel(models, selectedModelId) : selectedSetupModel();
  renderModelList(document, $, {
    panel: modelPanel,
    mode: detailMode,
    type: selectedModelType,
    searchType: searchScope.type,
    copy,
    onType: (type) => {
      linkedConversation = "";
      selectModelType(type);
    },
  });
  $("model-panel").hidden = modelPanel !== "model";
  const assistantOpen = modelPanel === "assistant";
  $("assistant-model-panel").hidden = !assistantOpen;
  $("assistant-model-link").classList.toggle("active", assistantOpen);
  if (assistantOpen) {
    const picker = $("assistant-model");
    const id = settings.assistant_model_id || "";
    const choices = typeChoices("conversation").filter(model => model.installed || isExternalModel(model.spec.id) || isRemoteModel(model.spec.id));
    const signature = JSON.stringify([locale(), id, choices.map(model => model.spec.id)]);
    if (picker.dataset.signature !== signature) {
      picker.dataset.signature = signature;
      picker.replaceChildren(new Option(copy.assistantInherit, ""), ...choices.map(m => new Option(m.spec.name, m.spec.id)));
      if (id && !choices.some(m => m.spec.id === id)) picker.add(new Option(id, id));
      picker.value = id;
    }
    const current = models.find(m => m.spec.id === (id || settings.conversation_model_id));
    setText("assistant-model-current", current?.spec.name || id || copy.assistantInherit);
  }
  fillSetupGpu((setups || []).find((item) => item.id === selectedSetupId), true);
  renderFacts($("hardware"), hardwareFacts(machine, copy, locale()));
  renderConversationPicks();
  renderDownloadList();
  const filePage = detailMode === "file";
  const setupOpen = modelPanel === "model" && !filePage;
  const noProvider = setupOpen && Boolean(conversationSetup.view()) && !servingProviders(conversationSetup.view(), selectedModelType).length;
  if (noProvider) $("open-search").hidden = true;
  const noLocal = Boolean(conversationSetup.view()) && !registeredProviders(conversationSetup.view()).some((item) => item.id === LOCAL_PROVIDER);
  $("runners-need-local").hidden = !noLocal;
  for (const button of $("runners").querySelectorAll("button")) button.disabled = noLocal || button.dataset.fixed === "true";
  const conversationOpen = setupOpen && selectedModelType === "conversation";
  const helpPage = modelHelpPage(modelPanel, detailMode, selectedModelType);
  if (!model && filePage) {
    setupHelp.render(locale(), helpPage);
    return;
  }
  if (!model) {
    $("download-model").hidden = true;
    $("download-status").hidden = true;
  }
  const setup = (setups || []).find((item) => item.id === selectedSetupId);
  setText("model-title", filePage ? (model?.spec.name || copy.models) : modelTypeLabel(selectedModelType, copy));
  $("image-model-help").hidden = !(filePage ? model?.spec?.format === "image" : selectedModelType === "image_generation");
  $("model-page-help").hidden = !$("image-model-help").hidden;
  const capabilityHints = {
    conversation: copy.modelDialogueHint, image_recognition: copy.modelVisionHint,
    image_generation: copy.modelImageHint, audio: copy.modelAudioHint,
    embedding: copy.modelEmbeddingHint, guard: copy.modelGuardHint,
  };
  setText("model-subtitle", !filePage ? (capabilityHints[selectedModelType] || "") : noProvider || (conversationOpen && !conversationChosen(model)) ? "" : model && isExternalModel(model.spec.id) ? `${model.spec.name} · ${modelStateLabel(model, copy)}` : model ? `${setupFileName({ model_id: model.spec.id }, models)} · ${formatLabel(model.spec.format, copy)} · ${isRemoteModel(model.spec.id) ? modelStateLabel(model, copy) : model.installed ? copy.installed : copy.notInstalled}` : "");
  const needsDownload = Boolean(!noProvider && model && (model.missing || (!model.installed && setups.some((item) => item.model_id === model.spec.id))));
  $("model-missing").hidden = !needsDownload;
  $("model-missing").textContent = needsDownload ? copy.downloadModelAgain : "";
  if (model) renderDownloadControls(model, copy);
  if (noProvider || (conversationOpen && !conversationChosen(model))) $("download-model").hidden = true;
  $("model-facts").closest("section").hidden = !filePage;
  if (model) {
    renderFacts($("model-facts"), modelFacts(model, copy, locale()));
    $("model-facts").append(capabilityMarks(model, copy));
  }
  $("model-config").hidden = filePage;
  $("model-setups").hidden = filePage;
  applySetupFeatures();
  if (setupOpen && model && selectedModelType !== "conversation" && conversationSetup.provider() === LOCAL_PROVIDER && conversationSource(model.spec.id) !== "local") {
    $("download-model").hidden = true;
  }
  imagePartsShown = renderImageParts(model, filePage);
  setupHelp.render(locale(), helpPage);
  labelHelpLink($("model-page-help"));
}

let imagePartsShown = Promise.resolve();
let imagePartsToken = 0;

function placeImageParts(panel, filePage) {
  const actions = $("save-setup").parentElement;
  if (filePage) {
    if ($("model-config").nextElementSibling !== panel) $("model-config").after(panel);
  } else if (panel.nextElementSibling !== actions) {
    actions.before(panel);
  }
}

async function renderImageParts(model, filePage) {
  const panel = $("image-parts");
  placeImageParts(panel, filePage);
  const imageModel = filePage ? model?.spec?.format === "image" : selectedModelType === "image_generation";
  const show = Boolean(model?.installed && imageModel && !isRemoteModel(model.spec.id) && !isExternalModel(model.spec.id));
  panel.hidden = !show;
  if (!show) {
    imagePartsToken += 1;
    return;
  }
  const token = ++imagePartsToken;
  try {
    const layout = await inspectImageLayout(backend, model.spec.id);
    if (token !== imagePartsToken) return;
    setText("image-parts-note", imageLayoutNote(layout));
    const list = $("image-parts-list");
    list.replaceChildren(...(layout.parts || []).map((part) => imagePartRow(model.spec.id, part, layout.family, filePage ? null : imagePartDrafts)));
  } catch (err) {
    if (token !== imagePartsToken) return;
    setText("image-parts-note", localizeError(String(err), locale()));
  }
}

function imageLayoutNote(layout) {
  const copy = t();
  if (layout.layout === "single") return copy.imagePartSingle;
  if (layout.ready && layout.layout === "folder") return copy.imagePartFolder;
  if (layout.ready) return copy.imagePartSplit;
  const missing = (layout.missing || []).map((label) => imagePartLabel(label)).join(", ");
  return fill(copy.imagePartIncomplete, { parts: missing });
}

function imagePartLabel(roleOrLabel) {
  const copy = t();
  const key = String(roleOrLabel || "").toLowerCase();
  if (key === "model" || key === "image model") return copy.imagePartModel;
  if (key === "transformer") return copy.imagePartTransformer;
  if (key === "text_encoder" || key === "text encoder") return copy.imagePartEncoder;
  if (key === "vae") return copy.imagePartVae;
  if (key === "vision_projector") return copy.imagePartProjector;
  return roleOrLabel;
}

async function searchImagePartOptions(part, family) {
  const offered = part.options || [];
  const search = imagePartSearch(part.role, family);
  if (!search) return offered;
  const { query, matches } = search;
  const largest = Math.max(0, ...offered.map((option) => option.size_bytes || 0));
  const hits = await backend.invoke("search_models", { query, format: null, category: "all", sort: "downloads" });
  const found = [];
  for (const hit of hits || []) {
    let files = hit.files || [];
    if (!files.length) {
      const detail = await backend.invoke("hub_model", { repo: hit.repo });
      files = search.projector
        ? detail.projectors || []
        : (detail.options || []).map((option) => ({ filename: option.file, size_bytes: option.size_bytes }));
    }
    files.forEach((file) => {
      if (!matches(file.filename, hit.repo)) return;
      if (part.role === "text_encoder" && largest && file.size_bytes > largest) return;
      found.push({
        role: part.role,
        label: file.filename,
        repo: hit.repo,
        file: file.filename,
        size_bytes: file.size_bytes || 0,
      });
    });
  }
  const listed = new Set(offered.map((option) => `${option.repo}/${option.file}`));
  return [...offered, ...found.filter((option) => !listed.has(`${option.repo}/${option.file}`))];
}

async function confirmImagePartDownload(modelId, role, option) {
  const copy = t();
  const ok = await askConfirm(
    fill(copy.imagePartDownload, { file: option.label, size: formatSize(option.size_bytes, locale()) }),
    [
      { id: "confirm-image-part", icon: "downloads", label: copy.imagePartConfirm, value: true, primary: true },
      { id: "cancel-image-part", icon: "cancel", label: copy.cancel, value: false },
    ],
    "models",
    "image-parts",
  );
  if (!ok) return;
  await startImagePartDownload(modelId, role, option);
}

function imagePartDownloadId(modelId, role) {
  return `image-part|${modelId}|${role}`;
}

async function startImagePartDownload(modelId, role, option) {
  const id = imagePartDownloadId(modelId, role);
  announceDownload(option.label);
  downloadJob = startingDownload(id, downloadJob, downloadRecords, option.size_bytes);
  downloadStarting = true;
  watchDownload();
  try {
    await backend.invoke("download_image_part", {
      model_id: modelId,
      role,
      repo: option.repo,
      file: option.file,
    });
    downloadStarting = false;
    imagePartDrafts.drop(modelId, role);
    await refreshDownloadStatus();
  } catch (err) {
    downloadStarting = false;
    await refreshDownloadList();
    setStatus(String(err));
  }
}

function imagePartRow(modelId, part, family, drafts = null) {
  return createPartRow(modelId, part, {
    doc: document,
    backend,
    copy: t(),
    label: imagePartLabel,
    size: (bytes) => formatSize(bytes, locale()),
    status: setStatus,
    drafts,
    saved: renderModelScreen,
    searchable: (item) => MODEL_SEARCH && Boolean(imagePartSearch(item.role, family)),
    search: (item) => searchImagePartOptions(item, family),
    download: (item, option) => confirmImagePartDownload(modelId, item.role, option),
  });
}

function renderFacts(box, facts) {
  box.replaceChildren(...facts.map((fact) => {
    const row = document.createElement("div");
    row.append(textNode("dt", "", fact.label), textNode("dd", "", fact.value));
    return row;
  }));
}

function renderChatList() {
  const list = $("chat-list");
  const copy = t();
  const shown = filterChats(chats, profiles, { query: chatQuery, filter: chatFilter });
  list.innerHTML = "";
  const empty = !listedChats(chats).length;
  const needsPersona = !profiles.some(profile => profile.kind === "user");
  const needsCharacter = !profiles.some(profile => profile.kind === "ai");
  $("chat-welcome").hidden = !empty;
  if (empty) {
    setText("chat-welcome-note", needsPersona && needsCharacter ? copy.noProfiles :
      needsPersona ? copy.needPersona : needsCharacter ? copy.needCharacter : copy.emptyChats);
    setText("chat-welcome-action", needsPersona ? copy.createPersona : needsCharacter ? copy.newProfile : copy.newChat);
  }
  $("empty-chats").hidden = empty || shown.length > 0;
  $("empty-chats").textContent = listedChats(chats).length ? copy.noChatsFound : copy.emptyChats;
  let section;
  const dated = shown.map(chat => ({chat, ...chatRecency(chat)}));
  dated.sort((a,b) => b.time - a.time).forEach(({chat, heading}) => {
    if (section !== heading) {
      section = heading;
      list.append(textNode("h3", "chat-day", copy[heading]));
    }
    const row = chatRow(chat, profiles, { locale: locale(), imageLabel: copy.imagePreview });
    const { ai } = chatProfiles(chat, profiles);
    const button = document.createElement("button");
    button.type = "button";
    button.className = `chat-item${chat.id === currentChatId ? " active" : ""}`;
    button.dataset.chatId = chat.id;
    if (chat.id === currentChatId) button.setAttribute("aria-current", "true");
    const members = chat.ai_profile_ids.map(id => profiles.find(p => p.id === id)).filter(Boolean);
    const group = textNode("span", "group-avatars", "");
    if (members.length > 1) members.forEach(member => group.append(...profileAvatarNodes(member)));
    button.append(
      ...(members.length > 1 ? [group] : ai ? profileAvatarNodes(ai) : [avatarNode(row.initials)]),
      textNode("strong", "chat-item-name", row.name),
      textNode("span", "chat-item-time", row.time),
      textNode("span", "chat-item-persona", row.persona),
      textNode("span", "chat-item-preview", row.preview),
    );
    button.onclick = () => openChat(chat);
    list.append(button);
  });
}

let pendingDeleteChatId = null;

async function askDeleteChat() {
  if (!currentChatId) return;
  pendingDeleteChatId = currentChatId;
  const choice = await askConfirm(t().deleteChatQuestion, [
    { id: "delete-chat-with-memories", icon: "delete", label: t().deleteChatAndMemories, value: "memories", primary: true },
    { id: "delete-chat-keep-memories", icon: "memory", label: t().deleteChatKeepMemories, value: "keep" },
    { id: "cancel-delete-chat", icon: "cancel", label: t().cancel, value: null },
  ], "chats", "delete-chat");
  if (choice === "memories") await finishDeleteChat(true);
  else if (choice === "keep") await finishDeleteChat(false);
  else pendingDeleteChatId = null;
}

function hideDeleteChatConfirm() {
  pendingDeleteChatId = null;
  if (appModal && appModal.kind() === "confirm") appModal.close();
}

async function finishDeleteChat(deleteMemories) {
  const id = pendingDeleteChatId;
  if (!id) return;
  try {
    await backend.invoke("delete_chat", { id, delete_memories: deleteMemories });
    pendingDeleteChatId = null;
    if (currentChatId === id) currentChatId = null;
    await refreshLibrary();
    const next = listedChats(chats)[0];
    if (next) await openChat(next);
    else {
      renderChatList();
      setText("conversation-heading", t().conversation);
      $("messages").replaceChildren();
    }
    setStatus("");
  } catch (err) {
    setStatus(String(err));
  }
}

function textNode(tag, className, text) {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = text;
  return node;
}

function renderConversationHeader(chat) {
  const title = conversationTitle(chat, profiles, t().conversation);
  setText("conversation-heading", title.name);
  setText("conversation-detail", title.detail);
  setText("conversation-avatar", title.initials);
  const { ai } = chatProfiles(chat, profiles);
  const image = $("conversation-avatar-image");
  // Clear the cached single avatar when switching to the group stack.
  if (chat?.ai_profile_ids?.length > 1) showAvatar(image, $("conversation-avatar"), "");
  else showAvatar(image, $("conversation-avatar"), avatarSrc(ai && ai.avatar_path));
  // showAvatar does nothing when the image is unchanged, so set the initials for this chat here.
  $("conversation-avatar").hidden = !title.initials || !image.hidden;
  const group = $("conversation-members");
  const members = (chat?.ai_profile_ids || []).map(id => profiles.find(p => p.id === id)).filter(Boolean);
  group.hidden = members.length < 2;
  group.replaceChildren();
  if (!group.hidden) {
    image.hidden = true;
    $("conversation-avatar").hidden = true;
    for (const member of members) group.append(...profileAvatarNodes(member));
  }
  $("delete-chat").hidden = !chat;
  if (!chat || (pendingDeleteChatId && pendingDeleteChatId !== chat.id)) hideDeleteChatConfirm();
}

function currentResolved(chat) {
  const pair = chatProfiles(chat, profiles);
  return resolveConversation(settings, pair.ai, chat);
}

function imageSrc(path) {
  if (!path) return "";
  if (!backend.preview && window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.convertFileSrc) {
    return window.__TAURI__.core.convertFileSrc(path);
  }
  return path;
}

// A new picture with the same file name keeps its path, so the version makes the window load it again.
function avatarSrc(path) {
  const src = imageSrc(path);
  return src && avatarVersion && !src.startsWith("data:") ? `${src}?v=${avatarVersion}` : src;
}

function scenesChoice(value) {
  if (value === "on") return true;
  if (value === "off") return false;
  return null;
}

function scenesValue(value) {
  if (value === true) return "on";
  if (value === false) return "off";
  return "";
}

function fillChatConversation(chat) {
  if (!chat) return;
  $("chat-style").value = chat.conversation_style || "";
  $("chat-scenes").value = scenesValue(chat.scene_descriptions);
  $("chat-media").value = chat.media_frequency || "";
  const resolved = currentResolved(chat);
  $("reply-chat").hidden = resolved.style !== "short";
  const accepted = (chat.messages || []).some((message) => message.image_path && message.image_accepted);
  $("video-rule").hidden = videoOfferAllowed(accepted, VIDEO_GENERATION_AVAILABLE);
}

function messageHeading(block, profile, timestamp) {
  const heading = document.createElement("div");
  heading.className = "speaker-heading";
  if (profile) {
    heading.append(...profileAvatarNodes(profile), textNode("strong", "speaker-name", profile.kind === "user" ? t().speakerYou : profile.name));
  }
  if (timestamp) {
    const time = textNode("time", "message-time", formatMessageTime(timestamp, locale()));
    time.dateTime = new Date(timestamp).toISOString();
    time.title = formatFullTime(timestamp, locale());
    heading.append(time);
  }
  block.append(heading);
}

// Keep the original text for editing, copying and prompt context.
function displayReply(text) {
  return String(text || "").replace(/\r?\n(?:[ \t]*\r?\n)+/g, "\n").trim();
}

function renderMessages(chat, streamText) {
  const box = $("messages");
  box.innerHTML = "";
  const pair = chatProfiles(chat, profiles);
  const copy = t();
  const scenes = currentResolved(chat).scene_descriptions;
  let previousDay;
  const today = new Date();
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  const dayFormat = new Intl.DateTimeFormat(locale(), { dateStyle: "medium" });
  visibleMessages(chat.messages).forEach((message) => {
    if (message.created_at) {
      const date = new Date(message.created_at);
      const day = date.toDateString();
      if (day !== previousDay && Number.isFinite(date.getTime())) {
        const label = day === today.toDateString() ? copy.chatToday :
          day === yesterday.toDateString() ? copy.chatYesterday : dayFormat.format(date);
        box.append(textNode("div", "message-date", label));
        previousDay = day;
      }
    }
    const block = document.createElement("div");
    block.className = `message-block ${messageSide(message.role)}`;
    block.dataset.messageId = message.id || "";
    if (editingMessageId && message.id === editingMessageId) {
      const editor = messageEditor(document, copy, {
        text: message.text,
        ids: { text: "edit-message-text", save: "save-edit", cancel: "cancel-edit" },
        onSave: (text) => saveEditedMessage(message.id, text),
        onCancel: () => {
          editingMessageId = null;
          renderMessages(chat);
        },
      });
      block.append(editor);
    } else {
      const row = document.createElement("div");
      row.className = `message ${messageSide(message.role)}`;
      fillLinkedMessage(document, row, message.role === "user" ? message.text : displayReply(message.text), scenes);
      for (const media of messageMedia(message)) {
        row.append(mediaViewerApi().thumbnail(media));
        const report = referenceReports[media.path];
        if (report) row.append(textNode("p", "note chat-reference-report", referenceText(report, copy)));
      }
      const speaker = profiles.find((p) => p.id === message.speaker_id) || (message.role === "user" ? pair.user : pair.ai);
      messageHeading(block, speaker, message.created_at);
      const meta = document.createElement("div");
      meta.className = "message-meta";
      block.append(row, meta);
      if (message.id && !streamText && !chatReadOnly(chat, profiles)) {
        const actions = document.createElement("div");
        actions.className = "message-actions";
        actions.append(
          forms.button(`edit-${message.id}`, "edit", copy.edit, () => {
            editingMessageId = message.id;
            renderMessages(chat);
          }),
          forms.button(`branch-${message.id}`, "branch", copy.branch, () => branchFromMessage(message.id)),
          forms.button(`rollback-${message.id}`, "rollback", copy.rollback, () => rollbackToMessage(message.id)),
        );
        if (canRegenerate(message)) {
          actions.append(
            forms.button(`regenerate-${message.id}`, "regenerate", copy.regenerate, () => regenerateFromMessage(message.id)),
          );
        }
        if (message.image_path && !message.image_accepted) {
          actions.append(
            forms.button(`accept-${message.id}`, "accept", copy.acceptImage, () => acceptImage(message.id)),
          );
        }
        meta.append(actions);
      }
    }
    box.append(block);
  });
  if (streamText) {
    const row = document.createElement("div");
    row.className = "message assistant";
    row.id = "stream-message";
    const shown = visibleReplyTurn(streamText, (pair.user && pair.user.name) || "", (pair.ai && pair.ai.name) || "", false);
    fillLinkedMessage(document, row, displayReply(shown.text), scenes);
    const block = document.createElement("div");
    block.className = "message-block assistant";
    messageHeading(block, pair.ai);
    block.append(row);
    box.append(block);
  }
  box.scrollTop = box.scrollHeight;
}

async function saveEditedMessage(messageId, text) {
  try {
    await backend.invoke("edit_message", { id: currentChatId, message_id: messageId, text });
    editingMessageId = null;
    await refreshLibrary();
    setStatus("");
  } catch (err) {
    setStatus(String(err));
  }
}

async function branchFromMessage(messageId) {
  try {
    const chat = await backend.invoke("branch_chat", { id: currentChatId, message_id: messageId });
    await refreshLibrary();
    await openChat(chat);
    setStatus("");
  } catch (err) {
    setStatus(String(err));
  }
}

async function rollbackToMessage(messageId) {
  try {
    await backend.invoke("rollback_chat", { id: currentChatId, message_id: messageId });
    await refreshLibrary();
    setStatus("");
  } catch (err) {
    setStatus(String(err));
  }
}

async function regenerateFromMessage(messageId) {
  if (!currentChatId || streaming) return;
  const open = chats.find((item) => item.id === currentChatId);
  if (chatReadOnly(open, profiles)) return;
  setStreaming(true);
  editingMessageId = null;
  // Another chat may be opened while this reply is still arriving.
  const chatId = currentChatId;
  let streamed = "";
  const onChunk = (chunk) => {
    streamed += chunk;
    if (currentChatId !== chatId) return;
    const current = chats.find((item) => item.id === chatId);
    if (current) renderMessages(current, streamed);
  };
  const chat = chats.find((item) => item.id === chatId);
  if (chat) {
    const index = chat.messages.findIndex((message) => message.id === messageId);
    const keep = index >= 0 && chat.messages[index].role === "assistant" ? index : index + 1;
    chat.messages = chat.messages.slice(0, Math.max(keep, 0));
    renderMessages(chat);
  }
  let unlisten = [];
  try {
    await ensureMemoryEmbedding();
    unlisten = await listenChatReply(onChunk);
    await backend.invoke("regenerate_chat_stream", {
      id: chatId,
      message_id: messageId,
      onChunk: backend.preview ? onChunk : undefined,
      onStatus: backend.preview ? setChatActivity : undefined,
    });
    imageActivity.replyCompleted();
    void reportEmbeddingError();
    await refreshLibrary();
  } catch (err) {
    setStatus(String(err));
  } finally {
    setStreaming(false);
    unlisten.forEach((stop) => stop());
  }
}

function renderCharacter(chat) {
  const pair = chatProfiles(chat, profiles);
  const model = models.find(m => m.spec.id === settings.conversation_model_id);
  let caption = document.getElementById("composer-model");
  if (!caption) {
    caption = textNode("span", "note", "");
    caption.id = "composer-model";
    $("speech-chat").before(caption);
  }
  const modelName = model?.spec.name || settings.conversation_model_id || "";
  const local = model && !isRemoteModel(model.spec.id) && !isExternalModel(model.spec.id);
  caption.title = modelName;
  caption.textContent = modelName.replace(/^\S+\/\S+\s+/, "") + (local ? " · " + t().localRuntimeLabel : "");
  caption.hidden = !caption.textContent;
  $("chat-message").placeholder = chat?.ai_profile_ids?.length > 1 ? t().groupHint :
    pair.ai ? t().messageTo.replace(/\{name\}/, () => pair.ai.name) : t().message;
  const profile = pair.ai;
  $("character-empty").hidden = Boolean(profile);
  $("character-empty").textContent = t().emptyCharacter;
  $("character-body").hidden = !profile;
  if (!profile) return;
  setText("character-avatar", initials(profile.name));
  showAvatar($("character-avatar-image"), $("character-avatar"), avatarSrc(profile.avatar_path));
  setText("character-name", profile.name);
  setText("character-relationship", profile.relationship || "");
  setText("character-description", profile.description || "");
  $("character-about").hidden = !profile.description;
  renderFacts($("character-facts"), characterFacts(profile, t()).filter((fact) => fact.key !== "relationship"));
}

async function openChat(chat) {
  if (chat.helper) {
    assistant.openPanel();
    return;
  }
  if (pendingDeleteChatId && pendingDeleteChatId !== chat.id) hideDeleteChatConfirm();
  currentChatId = chat.id;
  syncComposer();
  imageActivity.render();
  $("chat-name").value = chat.name;
  fillChatConversation(chat);
  renderConversationHeader(chat);
  renderMessages(chat);
  renderCharacter(chat);
  renderChatList();
  applyChatReadOnly(chat);
  showView("chats");
  try {
    await backend.invoke("set_last_chat", { id: chat.id });
  } catch (_err) {
    /* last chat is optional in preview */
  }
}

function fillProfileForm(profile) {
  characterEditor?.load(profile);
  $("profile-id").value = profile.id;
  $("profile-kind").value = profile.kind;
  $("profile-kind").disabled = Boolean(profile.id);
  $("profile-kind-note").hidden = !profile.id;
  $("profile-bank-row").hidden = true;
  $("profile-name").value = profile.name;
  $("profile-handle").value = profile.handle ? "@" + profile.handle : "";
  PHYSICAL_FIELDS.forEach(({ key, id }) => { $(id).value = profile[key] || ""; });
  $("profile-description").value = profile.description || "";
  $("profile-tone").value = profile.tone || "";
  $("profile-story").value = profile.story || "";
  $("profile-limits").value = profile.limits || "";
  $("profile-examples").value = profile.example_lines || "";
  $("profile-relationship").value = profile.relationship || "";
  $("profile-style").value = profile.speaking_style || "";
  $("profile-art-style").value = profile.art_style || "";
  $("profile-art-style").placeholder = t().artStyleDefault;
  profileSetupId = profile.model_setup_id || "";
  fillProfileBankSelect(profile.memory_bank_id);
  $("persona-style").value = profile.conversation_style || "";
  $("persona-scenes").value = scenesValue(profile.scene_descriptions);
  $("persona-media").value = profile.media_frequency || "";
  $("profile-avatar").value = "";
  renderFilePicker();
}

function profileDraft() {
  const saved = profiles.find((item) => item.id === $("profile-id").value);
  const kind = saved ? saved.kind : $("profile-kind").value;
  return {
    id: $("profile-id").value || null,
    // save_profile replaces the whole profile, so leaving this out would erase the portrait.
    avatar_path: saved ? saved.avatar_path : null,
    kind,
    name: $("profile-name").value,
    handle: $("profile-handle").value.trim().replace(/^@/, ""),
    appearance_attributes: characterEditor?.attributes() || [],
    ...Object.fromEntries(PHYSICAL_FIELDS.map(({ key, id }) => [key, $(id).value])),
    description: $("profile-description").value,
    tone: $("profile-tone").value,
    story: $("profile-story").value,
    limits: $("profile-limits").value,
    example_lines: $("profile-examples").value,
    relationship: $("profile-relationship").value,
    speaking_style: $("profile-style").value,
    art_style: $("profile-art-style").value,
    model_setup_id: kind === "ai" ? (saved?.model_setup_id || profileSetupId || null) : null,
    keep_own_memory: false,
    conversation_style: kind === "ai" ? $("persona-style").value || null : null,
    scene_descriptions: kind === "ai" ? scenesChoice($("persona-scenes").value) : null,
    media_frequency: kind === "ai" ? $("persona-media").value || null : null,
    base_image_ids: [...baseImageIds],
  };
}

let setupContextLimit = null;
let setupAutomaticContext = null;

function fillSamplingDefaults() {
  const copy = t();
  for (const [name, id] of Object.entries(SETUP_SAMPLING)) {
    const value = name === "max_tokens" && isExternalModel(setupChoice.value()) ? 1024 : SAMPLING_DEFAULTS[name];
    $(`${id}-default`).textContent = fill(copy.defaultValue, { value });
  }
}

async function refreshSetupContext(preferRecommended) {
  const copy = t();
  const modelId = setupChoice.value();
  setupContextLimit = null;
  limitContextField($("setup-context"), null);
  $("setup-context-limit").textContent = copy.contextLimitUnknown;
  $("setup-context-default").textContent = "";
  if (!modelId) return;
  try {
    const limit = await backend.invoke("model_context_limit", { model_id: modelId });
    if (setupChoice.value() !== modelId) return;
    setupContextLimit = limit.context_limit;
    setupAutomaticContext = limit.recommended_context || null;
    $("setup-context-limit").textContent = contextNote(limit.context_limit, copy, setupAutomaticContext);
    const recommended = recommendedContext(limit.context_limit, setupAutomaticContext)
      || (isExternalModel(modelId) ? setupAutomaticContext : null);
    if (recommended) {
      $("setup-context-default").textContent = fill(copy.recommendedContextValue, { value: recommended });
      if (preferRecommended || !$("setup-context").value || Number($("setup-context").value) === 419430) {
        $("setup-context").value = recommended;
      }
    }
    limitContextField($("setup-context"), setupContextLimit);
  } catch (_err) {
    $("setup-context-limit").textContent = copy.contextLimitUnknown;
  }
}

function fillSetupForm(setup) {
  imagePartDrafts.clear();
  setupForm = { id: setup.id || "", name: setup.name || "" };
  setupChoice.set(setup.model_id || "");
  const recognition = selectedModelType === "image_recognition" ? recognitionSampling(setup, settings) : null;
  for (const [name, id] of Object.entries(SETUP_SAMPLING)) showBehavior($, id, behaviorValue(name, recognition?.[name] ?? setup[name]));
  $("setup-context").value = setup.context_length ?? "";
  fillSamplingDefaults();
  refreshSetupContext(!setup.id && !setup.context_length);
  const switches = setupSwitches(setup);
  $("setup-summarization").checked = switches.summarization;
  $("setup-extraction").checked = switches.memoryExtraction;
  $("setup-history").checked = switches.historyFallback;
  $("setup-compression").value = switches.compressionPrompt || defaultCompressionPrompt;
  fillSetupGpu(setup);
}

function fillSetupGpu(setup, keepChoice = false) {
  const field = $("setup-gpu-field");
  const select = $("setup-gpu");
  const gpus = supportedGpus(machine?.hardware);
  const show = typeControls(selectedModelType, selectedSetupModel()).gpu && gpuChoiceVisible(machine?.hardware);
  const current = select.value;
  field.hidden = !show;
  select.replaceChildren();
  if (!show) return;
  gpus.forEach((gpu) => {
    const option = document.createElement("option");
    option.value = gpu.id || "";
    option.textContent = gpu.name;
    select.append(option);
  });
  const saved = setup?.gpu_id && gpus.some((gpu) => gpu.id === setup.gpu_id) ? setup.gpu_id : "";
  const chosen = keepChoice && gpus.some((gpu) => gpu.id === current) ? current : saved || gpus[0].id;
  select.value = chosen || "";
}

function fillProfileBankSelect(bankId) {
  const select = $("profile-bank");
  const copy = t();
  select.innerHTML = "";
  const none = document.createElement("option");
  none.value = "";
  none.textContent = copy.noMemoryBank;
  select.append(none);
  banks.forEach((bank) => {
    const option = document.createElement("option");
    option.value = bank.id;
    option.textContent = bank.name;
    select.append(option);
  });
  select.value = bankId || "";
}

function labelBankDrafts(copy) {
  const fact = Boolean($("bank-fact-id").value);
  const summary = Boolean($("bank-summary-id").value);
  setIconButton($("save-bank-fact"), fact ? "save" : "plus", fact ? copy.saveMemory : copy.addFact);
  setIconButton($("save-bank-summary"), summary ? "save" : "plus", summary ? copy.save : copy.addSummary);
}

function editBankDraft(kind, entry) {
  $(`bank-${kind}-id`).value = entry.id;
  $(`bank-${kind}`).value = entry.text;
  labelBankDrafts(t());
  characterMemory.openDraft(kind === "fact" ? 0 : 1);
}

function fillBankNameForm(open) {
  $("bank-name-field").hidden = !open;
  if (open) $("bank-name").focus();
}

async function renderMemoryScreen() {
  const requested = selectedBankId;
  const [available, characters] = await Promise.all([
    backend.invoke("list_memory_banks"), backend.invoke("list_profiles"),
  ]);
  if (requested !== selectedBankId || requested !== characters.find(p => p.id === selectedProfileId)?.memory_bank_id) return;
  banks = available;
  profiles = characters;
  const list = $("bank-list");
  list.innerHTML = "";
  const copy = t();
  if (!banks.length) {
    list.append(textNode("p", "note", copy.emptyBanks));
  }
  banks.forEach((bank) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = `list-item${bank.id === selectedBankId ? " active" : ""}`;
    button.id = `bank-${bank.id}`;
    button.append(textNode("span", "list-item-name", bank.name));
    button.onclick = () => selectBank(bank.id);
    list.append(button);
  });

  const bank = banks.find((item) => item.id === selectedBankId) || null;
  $("bank-id").value = bank ? bank.id : "";
  setText("bank-title", bank ? bank.name : copy.memory);
  setText("bank-subtitle", bank ? "" : copy.chooseBank);
  $("bank-name").value = bank ? bank.name : "";
  fillSelect("bank-profile", profiles.filter((profile) => profile.kind === "ai"), "id", (profile) => profile.name);
  setText("bank-profiles", bank ? bankUsageText(profiles, bank.id, copy) : "");
  const facts = bank ? await backend.invoke("list_bank_memories", { bank_id: bank.id }) : [];
  const summaries = bank ? await backend.invoke("list_bank_summaries", { bank_id: bank.id }) : [];
  if (bank?.id !== selectedBankId || bank?.id !== profiles.find(p => p.id === selectedProfileId)?.memory_bank_id) return;
  const factList = $("bank-fact-list");
  factList.innerHTML = "";
  const listed = readableMemoryList(facts);
  const shownFacts = [...listed.current, ...listed.past];
  $("empty-bank-facts").hidden = shownFacts.length > 0;
  const appendFact = (memory) => {
    const row = memoryItem(document, copy, {
      kind: "fact", id: memory.id, text: memory.text,
      onEdit: memory.origin !== "model" && (() => editBankDraft("fact", memory)),
      onDelete: async () => {
        const choice = await askConfirm(copy.deleteMemoryQuestion, [
          { id: "confirm-delete-memory", icon: "delete", label: copy.delete, value: true, primary: true },
          { id: "cancel-delete-memory", icon: "cancel", label: copy.cancel, value: false },
        ]);
        if (!choice) return;
        await backend.invoke("delete_memory", { id: memory.id });
        await renderMemoryScreen();
      },
    });
    characterMemory.mark(row, memory);
    factList.append(row);
  };
  listed.current.forEach(appendFact);
  if (listed.past.length) {
    factList.append(textNode("p", "note", copy.pastMemory));
    listed.past.forEach(appendFact);
  }
  const summaryList = $("bank-summary-list");
  summaryList.innerHTML = "";
  $("empty-bank-summaries").hidden = summaries.length > 0;
  summaries.forEach((summary) => {
    const row = memoryItem(document, copy, {
      kind: "summary", id: summary.id, text: summary.text,
      onEdit: () => editBankDraft("summary", summary),
      onDelete: async () => {
        const choice = await askConfirm(copy.deleteMemoryQuestion, [
          { id: "confirm-delete-summary", icon: "delete", label: copy.delete, value: true, primary: true },
          { id: "cancel-delete-summary", icon: "cancel", label: copy.cancel, value: false },
        ]);
        if (!choice) return;
        await backend.invoke("delete_bank_summary", { id: summary.id });
        await renderMemoryScreen();
      },
    });
    characterMemory.mark(row, summary);
    summaryList.append(row);
  });
  characterMemory.refresh(Boolean(bank));
}

async function selectBank(id) {
  selectedBankId = id;
  $("bank-fact-id").value = "";
  $("bank-fact").value = "";
  $("bank-summary-id").value = "";
  $("bank-summary").value = "";
  labelBankDrafts(t());
  fillBankNameForm(false);
  await renderMemoryScreen();
}

let ensuringSetups = false;

async function ensureModelSetups() {
  if (ensuringSetups) return;
  ensuringSetups = true;
  try {
    if (!(setups || []).length) setups = await backend.invoke("list_setups");
    const covered = new Set((setups || []).map((setup) => setup.model_id));
    const missing = localModels(models).filter((model) => modelUses(model).setups && (model.installed || model.missing) && !covered.has(model.spec.id));
    if (!missing.length) return;
    for (const model of missing) {
      try {
        await backend.invoke("save_setup", { draft: { name: model.spec.name, model_id: model.spec.id } });
      } catch (_err) {
        // A later chat file still needs its setup if one save fails.
      }
    }
    setups = await backend.invoke("list_setups");
  } finally {
    ensuringSetups = false;
  }
}

async function rememberTypeSelections() {
  const next = { ...settings };
  let changed = false;
  for (const type of visibleModelTypes(conversationModel())) {
    // Audio and the content guard keep the app's own choice until one is picked.
    if (type === "audio" || type === "guard" || next[`${type}_model_id`] || modelCleared(next, type)) continue;
    const choices = localModels(modelsForType(models, type));
    const model = choices.find((item) => item.installed);
    if (!model) continue;
    const setup = setupForType(setups, model.spec.id, "");
    Object.assign(next, optionSettings(type, model.spec.id));
    next[`${type}_model_id`] = model.spec.id;
    next[`${type}_setup_id`] = setup?.id || "";
    changed = true;
  }
  if (!changed) return;
  settings = await backend.invoke("save_settings", { settings: next });
}

async function refreshLibrary() {
  profiles = await backend.invoke("list_profiles");
  await loadReferenceReports();
  banks = await backend.invoke("list_memory_banks");
  setups = await backend.invoke("list_setups");
  chats = await backend.invoke("list_chats");
  fillSelect("start-user", profiles.filter((profile) => profile.kind === "user"), "id", (profile) => profile.name);
  fillSelect("start-ai", profiles.filter((profile) => profile.kind === "ai"), "id", (profile) => profile.name);
  renderProfileScreen();
  renderModelScreen();
  if (!$("view-memory").hidden) await renderMemoryScreen();
  currentChatId = startingChat(chats, currentChatId, settings.last_chat_id);
  syncComposer();
  assistant?.update(chats);
  const current = chats.find((chat) => chat.id === currentChatId);
  renderChatList();
  imageActivity.render();
  renderConversationHeader(current);
  if (current) {
    $("chat-name").value = current.name;
    fillChatConversation(current);
    renderMessages(current);
    renderCharacter(current);
    applyChatReadOnly(current);
  } else {
    renderCharacter(null);
    applyChatReadOnly(null);
  }
  imageActivity.chatRendered();
  await loadGallery();
}

async function openSetup(setup) {
  selectedSetupId = setup.id;
  selectedModelId = setup.model_id;
  detailMode = "setup";
  await refreshLibrary();
  selectSetup(setup);
  renderModelScreen();
}

async function refreshRailStats() {
  if (railStatsBusy || document.hidden) return;
  railStatsBusy = true;
  try {
    lastRailStats = await backend.invoke("machine_stats");
    railHistory = appendRailSample(railHistory, lastRailStats);
    renderRailStats();
  } catch (_err) {
    // Leave the last reading when the machine stats cannot be read.
  } finally {
    railStatsBusy = false;
  }
}

function revealProfileKind(kind) {
  if (profileFilter === "all" || profileFilter === kind) return;
  profileFilter = "all";
  document.querySelectorAll("#profile-filters .chip").forEach((chip) => {
    chip.setAttribute("aria-pressed", String(chip.dataset.kind === "all"));
  });
}

function labelRailStats(copy) {
  const labels = {
    memory: copy.railMemory,
    cpu: copy.railCpu,
    gpu: copy.railGpu,
    models: copy.railModels,
  };
  document.querySelectorAll(".rail-stat").forEach((button) => {
    const label = labels[button.dataset.stat];
    if (!label || button.dataset.detail) return;
    button.title = label;
    button.setAttribute("aria-label", label);
  });
}

function renderMemoryCircle() {
  const circle = $("memory-circle");
  if (!circle) return;
  const view = memoryCircleView(lastRailStats, t(), locale());
  circle.hidden = view.hidden;
  circle.style.setProperty("--memory-share", `${view.share}%`);
  circle.dataset.detail = view.label;
  circle.title = view.label;
  circle.setAttribute("aria-label", view.label || t().modelMemoryUsed);
}

function renderRailStats() {
  if (!lastRailStats || !$("rail-stats")) return;
  renderMemoryCircle();
  try {
    const views = railStatViews(lastRailStats, t(), locale());
    views.forEach((view) => {
      const button = document.querySelector(`.rail-stat[data-stat="${view.id}"]`);
      if (!button) return;
      if (view.id !== "models") {
        let caption = button.querySelector(".stat-caption");
        if (!caption) {
          caption = textNode("span", "stat-caption", "");
          button.prepend(caption);
        }
        caption.textContent = view.label;
      }
      button.querySelector(".rail-stat-value").textContent = view.value;
      button.querySelector(".stat-trend path")?.setAttribute("d", railTrend(railHistory, view.id));
      button.dataset.detail = view.detail;
      button.title = railStatSummary(view, t());
      button.setAttribute("aria-label", button.title);
    });
  } catch (_err) {
    // Leave the last reading when the machine stats cannot be read.
  }
}

async function refreshStatus() {
  const status = await backend.invoke("status");
  settings = { ...settings, ...status.settings };
  settings.theme = savedTheme(settings.theme);
  localStorage.setItem("drph.theme", settings.theme);
  if (status.os_dark === true || status.os_dark === false) nativeOsDark = status.os_dark;
  if (status.os_language) nativeOsLanguage = status.os_language;
  settings.language = languageChoice(migrateLanguage(localStorage, status.settings?.language));
  applyAppearance();
  applyStrings();
  $("device").value = settings.device || "auto";
  settingsDraft.load({ ...status.settings, language: settings.language });
  await showHelperDebug();
  fillRuntimeSettings(status);
  fillModelDefaults(status.settings);
  if (!responseSettings) loadResponseSettings();
  columnState = applyColumnSizes(document.documentElement, status.settings);
  $("mock-banner").hidden = mockBannerHidden(status, backend.preview);
  setText("mock-banner", t().mockActive);
  machine = status;
  useConversationPicks(status.conversation_picks);
  const runners = $("runners");
  runners.innerHTML = "";
  status.runners.forEach((runner) => {
    const state = [
      runner.supported === false && t().unsupported,
      runner.installed && t().installed,
      runner.recommended && t().recommended,
    ].filter(Boolean).join(" · ");
    const button = forms.button(`runner-install-${runner.spec.id}`, "downloads", fill(t().installRunner, { runner: runnerChoiceLabel(runner) }), async () => {
      setStatus(fill(t().installingRunner, { runner: runner.spec.id }));
      try {
        await backend.invoke("install_runner", { id: runner.spec.id });
        await refreshStatus();
        setStatus("");
      } catch (err) {
        setStatus(String(err));
      }
    });
    button.disabled = runner.installed || runner.supported === false;
    button.dataset.fixed = String(button.disabled);
    const row = forms.row("runners", runnerChoiceLabel(runner), state, [button]);
    row.dataset.runnerId = runner.spec.id;
    runners.append(row);
  });
  models = status.models;
  await ensureModelSetups();
  await rememberTypeSelections();
  fillTypeModels(selectedModelType, typeChoices(selectedModelType));
  renderModelScreen();
  if (providers.view() && !registeredProviders(providers.view()).some((item) => item.id === LOCAL_PROVIDER)) await providers.refresh(true);
}

async function refreshModels() {
  const status = await backend.invoke("status");
  useConversationPicks(status.conversation_picks);
  models = status.models;
  const released = releasedChoices(settings, status.settings);
  if (released) {
    settings = { ...settings, ...released };
    settingsDraft.load(settings);
  }
  fillTypeModels(selectedModelType, typeChoices(selectedModelType));
  if (selectedModelId && isRemoteModel(selectedModelId) && !models.some((model) => model.spec.id === selectedModelId)) {
    selectedModelId = pickModel(models)?.spec.id || null;
  }
  renderModelScreen();
}

function fillRuntimeSettings(status) {
  const runners = status.runners || [];
  const formats = {
    "runtime-gguf": ["gguf", "vision"],
    "runtime-mlx": ["mlx"],
    "runtime-vision": ["vision", "gguf"],
    "runtime-image": ["image"],
    "runtime-audio": ["audio"],
  };
  for (const [id, allowed] of Object.entries(formats)) {
    const select = $(id);
    const current = status.settings[id.replace("-", "_")] || "";
    select.replaceChildren(...runtimeChoices(runners, allowed, status.settings.use_mock === true).map((runner) => {
      const option = document.createElement("option");
      option.value = runner.spec.id;
      option.textContent = runnerChoiceLabel(runner);
      return option;
    }));
    if (current && ![...select.options].some((option) => option.value === current)) {
      const saved = runners.find((runner) => runner.spec?.id === current);
      if (saved) {
        const option = document.createElement("option");
        option.value = saved.spec.id;
        option.textContent = fill(t().unsupportedRunner, { runner: runnerChoiceLabel(saved) });
        select.append(option);
      }
    }
    if ([...select.options].some((option) => option.value === current)) select.value = current;
  }
  runtimeButtons.render(runners);
}

const hubFilters = createHubFilters({ document, get: $, copy: t, onApply: () => runModelSearch() });

const runtimeButtons = createRuntimeButtons({ get: $, backend, copy: t, onStatus: setStatus, onDone: refreshStatus });

function fillModelDefaults(saved) {
  $("default-memory").value = saved.memory_limit_gb ?? 0;
  $("default-speculative").checked = Boolean(saved.speculative_decoding);
  $("default-draft").value = saved.speculative_draft_model || "";
  $("autofit-min-context").value = saved.autofit_min_context ?? 2048;
  $("omlx-prompt-cache").value = saved.omlx_prompt_cache_gib ?? 0;
  $("guardrails").value = saved.guardrails || "balanced";
  $("guardrail-memory").value = saved.guardrail_memory_gb ?? 0;
}

async function persistModelSettings() {
  const next = {
    ...settings,
    runtime_gguf: $("runtime-gguf").value || settings.runtime_gguf,
    runtime_mlx: $("runtime-mlx").value || settings.runtime_mlx,
    runtime_vision: $("runtime-vision").value || settings.runtime_vision,
    runtime_image: $("runtime-image").value || settings.runtime_image,
    runtime_audio: $("runtime-audio").value || settings.runtime_audio,
    device: $("device").value,
    memory_limit_gb: Number($("default-memory").value),
    speculative_decoding: $("default-speculative").checked,
    speculative_draft_model: $("default-draft").value.trim(),
    autofit_min_context: Number($("autofit-min-context").value),
    omlx_prompt_cache_gib: Number($("omlx-prompt-cache").value),
    guardrails: $("guardrails").value,
    guardrail_memory_gb: Number($("guardrail-memory").value),
  };
  const resized = ["memory_limit_gb", "guardrails", "guardrail_memory_gb"].some((key) => next[key] !== settings[key]);
  const moved = next.device !== settings.device;
  settings = await backend.invoke("save_settings", { settings: next });
  settingsDraft.load(settings);
  if (moved) await refreshStatus();
  else if (resized) await refreshModels();
}

async function persistColumns() {
  settings = await backend.invoke("remember_columns", { columns: columnState });
}

function bindSplitters() {
  document.querySelectorAll(".splitter").forEach((splitter) => {
    splitter.addEventListener("keydown", (event) => {
      const next = keyResize(columnState, splitter.dataset.split, event, splitter.dataset.invert === "true");
      if (!next) return;
      event.preventDefault();
      columnState = next;
      applyColumnSizes(document.documentElement, columnState);
      persistColumns().catch((err) => setStatus(String(err)));
    });
    splitter.addEventListener("pointerdown", (event) => {
      const key = splitter.dataset.split;
      const invert = splitter.dataset.invert === "true";
      const start = event.clientX;
      const origin = { ...columnState };
      splitter.setPointerCapture(event.pointerId);
      const move = (moveEvent) => {
        columnState = resizeColumn(origin, key, moveEvent.clientX - start, invert);
        applyColumnSizes(document.documentElement, columnState);
      };
      const stop = () => {
        splitter.removeEventListener("pointermove", move);
        splitter.removeEventListener("pointerup", stop);
        persistColumns().catch((err) => setStatus(String(err)));
      };
      splitter.addEventListener("pointermove", move);
      splitter.addEventListener("pointerup", stop);
    });
  });
}

async function ensureMemoryEmbedding() {
  const plan = await backend.invoke("memory_embedding_plan");
  if (!plan?.needed) return;
  if (!plan.available) {
    setStatus(t().memoryEmbedMissing);
    return;
  }
  showDownloadStatus(t().memoryEmbedNotice);
  const polling = Boolean(downloadPoll);
  if (!polling) pollDownloads(true);
  try {
    await backend.invoke("ensure_memory_embedding");
  } finally {
    if (!polling) pollDownloads(false);
  }
  await reportEmbeddingError();
}

let shownEmbeddingError = "";

async function reportEmbeddingError() {
  try {
    const error = (await backend.invoke("embedding_error")) || "";
    if (error && error !== shownEmbeddingError) {
      setStatus(fill(t().memoryEmbedFailed, { error: localizeError(error, locale()) }));
    }
    shownEmbeddingError = error;
  } catch {
    // The embedding status is only a notice.
  }
}

async function sendCurrentChat() {
  if (!currentChatId || streaming) return;
  const open = chats.find((item) => item.id === currentChatId);
  if (chatReadOnly(open, profiles)) return;
  const text = $("chat-message").value;
  if (!text.trim()) return;
  const sent = { role: "user", text, created_at: Date.now() };
  setStreaming(true);
  $("chat-message").value = "";
  composer.fit();
  // Another chat may be opened while this reply is still arriving.
  const chatId = currentChatId;
  let streamed = "";
  const chat = chats.find((item) => item.id === chatId);
  const onChunk = (chunk) => {
    streamed += chunk;
    if (currentChatId !== chatId) return;
    const current = chats.find((item) => item.id === chatId);
    if (current) renderMessages({ ...current, messages: [...current.messages, sent] }, streamed);
  };
  if (chat) {
    renderMessages({
      ...chat,
      messages: [...chat.messages, sent],
    });
  }
  let unlisten = [];
  try {
    await ensureMemoryEmbedding();
    unlisten = await listenChatReply(onChunk);
    const updated = await backend.invoke("send_chat_stream", {
      id: chatId,
      text,
      onChunk: backend.preview ? onChunk : undefined,
      onStatus: backend.preview ? setChatActivity : undefined,
    });
    imageActivity.replyCompleted();
    void reportEmbeddingError();
    await refreshLibrary();
    const current = chats.find((item) => item.id === updated.id) || updated;
    if (current.id === currentChatId) renderMessages(current);
  } catch (err) {
    if (chatId !== currentChatId) {
      if (!chatDrafts.has(chatId)) chatDrafts.set(chatId, text);
    } else if (!$("chat-message").value) {
      $("chat-message").value = text;
      composer.fit();
    }
    setStatus(String(err));
  } finally {
    setStreaming(false);
    unlisten.forEach((stop) => stop());
  }
}

async function replyCurrentChat() {
  if (!currentChatId || streaming) return;
  const open = chats.find((item) => item.id === currentChatId);
  if (chatReadOnly(open, profiles)) return;
  setStreaming(true);
  // Another chat may be opened while this reply is still arriving.
  const chatId = currentChatId;
  let streamed = "";
  const onChunk = (chunk) => {
    streamed += chunk;
    if (currentChatId !== chatId) return;
    const current = chats.find((item) => item.id === chatId);
    if (current) renderMessages(current, streamed);
  };
  let unlisten = [];
  try {
    await ensureMemoryEmbedding();
    unlisten = await listenChatReply(onChunk);
    await backend.invoke("reply_chat_stream", {
      id: chatId,
      onChunk: backend.preview ? onChunk : undefined,
      onStatus: backend.preview ? setChatActivity : undefined,
    });
    imageActivity.replyCompleted();
    void reportEmbeddingError();
    await refreshLibrary();
  } catch (err) {
    setStatus(String(err));
  } finally {
    setStreaming(false);
    unlisten.forEach((stop) => stop());
  }
}

async function openWebLink(url) {
  try {
    if (backend.preview) window.open(url, "_blank", "noopener");
    else await backend.invoke("open_readme_link", { url });
  } catch (err) {
    setStatus(String(err));
  }
}

async function installRecommended(type) {
  const item = recommendationFor(type);
  const downloading = !models.some((model) => model.spec.id === item.model_id && model.installed);
  if (downloading) {
    downloadJob = startingDownload(`hf:${item.repo}`, downloadJob, downloadRecords, item.size_bytes);
    downloadStarting = true;
    announceDownload(item.repo);
    watchDownload();
  }
  try {
    await backend.invoke("install_recommended_model", { kind: type });
  } finally {
    if (downloading) {
      downloadStarting = false;
      downloadWatch += 1;
      await refreshDownloadStatus();
    }
  }
  await refreshStatus();
  if (selectedModelType === type && detailMode === "setup" && modelPanel === "model") selectModelType(type);
}

const recommendation = createRecommendation({
  get: $,
  make: (tag) => document.createElement(tag),
  copy: t,
  locale,
  icon: setIconButton,
  appOptions: true,
  searchable: MODEL_SEARCH,
  hooks: {
    redraw: applySetupFeatures,
    openLink: openWebLink,
    install: installRecommended,
    browse: (type) => openTypeSearch(type, pageSearchProvider(type, conversationSetup.provider())),
  },
});

const settingsDraft = createSettingsDraft({ get: $, copy: t, theme: savedTheme, onError: setStatus });
const mediaSettings = createMediaSettings({ get: $, make: (tag) => document.createElement(tag), backend, copy: t });
const speechChoice = createSpeechChoice({
  select: $("speech-model"),
  note: $("speech-model-note"),
  make: (tag) => document.createElement(tag),
  backend,
  copy: t,
  onError: setStatus,
});
const setupHelp = createSetupHelp($);
helpColumn($, "setup-help").bind(["model-panel", ...MODEL_TOOLS.map((name) => `${name}-panel`)]);
helpColumn($, "settings-help").bind(["settings-stage"]);
const conversationSetup = createConversationSetup({
  document,
  appOptions: true,
  get: $,
  backend,
  copy: t,
  locale,
  onChoose: chooseModelForType,
  approveProvider: permissions.approve,
  async onRecognition(id) {
    if (!await permissions.approve(id, "image_recognition")) return;
    const setup = setupForType(setups, id, "");
    await saveTypeSettings("image_recognition", id, setup?.id);
  },
  onRefresh: refreshModels,
  onChange: () => renderModelScreen(),
  onRender: () => {
    renderSelectedModel();
    setupHelp.render(locale());
  },
  onHelp: (section) => openHelp("model-setups", section),
  onNavigate(target, provider, query = "") {
    if (target === "search") {
      openTypeSearch(selectedModelType, provider, "model", false, query);
      return;
    }
    if (target === "providers") {
      openProvider(provider);
      return;
    }
    if (target === "image_recognition") selectModelType(target);
  },
});
const providers = createProviders({
  document,
  get: $,
  backend,
  copy: t,
  locale,
  confirm: (text, kind) => (kind === "remove"
    ? confirmChoice(text, "delete", t().removeProvider, "models", "providers")
    : confirmChoice(text, "cancel", conversationCopy(locale()).signOut, "model-setups", "sign-in-methods")),
  onChange(view) {
    if (!view) return;
    networkPanel?.refresh();
    conversationSetup.update(view).catch((err) => setStatus(String(err)));
    refreshModels().catch((err) => setStatus(String(err)));
  },
  onNetwork: () => networkPanel?.refresh(),
  onRunners: () => refreshStatus().catch((err) => setStatus(String(err))),
  onHelp: openHelp,
  onSearch: (id, types) => openTypeSearch(types.includes(selectedModelType) ? selectedModelType : types[0], id, "providers"),
});

const conversationPickCards = ["conversation-picks", "hardware-picks"].map((id) => createConversationPicks({
  document, get: $, id, copy: t, locale,
  onUse: useConversationPick,
  onDownload: (modelId) => startModelDownload("download_model", modelId),
}));

function renderConversationPicks() {
  const chosen = typeModelFor("conversation");
  const current = chosen && conversationChosen(chosen) ? chosen.spec.id : "";
  const downloading = downloadJob?.state === "running" ? downloadJob.id || "" : "";
  const local = servingProviders(conversationSetup.view(), "conversation").some((item) => item.id === LOCAL_PROVIDER);
  const [page, hardware] = conversationPickCards;
  page.show({ models, current, downloading, visible: local && !current && selectedModelType === "conversation" && detailMode === "setup" });
  hardware.show({ models, current, downloading, visible: local && !current });
}

async function useConversationPick(id) {
  if (selectedModelType !== "conversation" || detailMode !== "setup" || modelPanel !== "model") selectModelType("conversation");
  await chooseModelForType(id);
}

async function chooseModelForType(id) {
  if (!id) return clearSetupModel();
  models = (await backend.invoke("status")).models;
  selectedModelId = id;
  fillTypeModels(selectedModelType, typeChoices(selectedModelType));
  setupChoice.set(id);
  await chooseSetupModel();
}

async function openProvider(id) {
  showView("models");
  modelPanel = "providers";
  renderModelScreen();
  if (!providers.view()) await providers.refresh();
  if (!id) return false;
  const picked = await providers.pick(id);
  if (picked && id === "network") await networkPanel?.refresh();
  return picked;
}

const thinkingSwitch = createThinkingSwitch({
  row: $("model-thinking-field"),
  input: $("model-thinking"),
  backend,
});

const imageActivity = createImageActivity(document, backend, {
  inline(job) {
    let pill = document.getElementById("chat-image-activity");
    if (!job) {
      pill?.remove();
      return;
    }
    if (!pill) {
      pill = textNode("div", "chat-activity", "");
      pill.id = "chat-image-activity";
      const label = textNode("span", "", "");
      label.setAttribute("role", "status");
      const stop = document.createElement("button");
      stop.type = "button";
      stop.id = "stop-image";
      stop.className = "icon-button quiet";
      pill.append(label, stop);
      $("chat-activity").before(pill);
    }
    pill.firstChild.textContent = job.text;
    const stop = pill.lastChild;
    setIconButton(stop, "stop", t().stopImage);
    stop.disabled = job.disabled;
    stop.onclick = job.stop;
  },
  copy: () => t(),
  currentChat: () => currentChatId,
  chatName: (id) => {
    const chat = chats.find((item) => item.id === id);
    return chat ? chat.name : "";
  },
  error: (message) => setStatus(message),
  galleryAdded: () => (galleryRefresh = loadGallery().catch(() => {})),
  notifications: notificationsApi(),
});

function watchChatImages(active) {
  imageActivity.watchReply(active);
}

function imageErrorStatus(err) {
  const text = String(err);
  setStatus(text.includes("image generation stopped") ? t().imageStopped : text);
}

function withImageActivity(command, args, after) {
  return imageActivity.run(command, args, after);
}

async function previewChatImage() {
  const id = currentChatId;
  if (!id || $("request-image").disabled) return;
  const dialog = document.createElement("dialog");
  dialog.className = "editor-dialog";
  const title = textNode("h2", "", t().chatImagePreview);
  const input = document.createElement("textarea");
  input.rows = 10;
  input.disabled = true;
  input.placeholder = t().chatImageDrafting;
  input.setAttribute("aria-label", title.textContent);
  const cancel = textNode("button", "", t().cancel);
  cancel.onclick = () => dialog.close();
  const submit = textNode("button", "primary", t().generateImage);
  submit.disabled = true;
  input.oninput = () => { submit.disabled = !input.value.trim(); };
  submit.onclick = () => {
    dialog.close();
    if (id === currentChatId) requestChatImage(input.value.trim());
  };
  const actions = textNode("div", "editor-line", "");
  actions.append(cancel, submit);
  dialog.append(title, input, actions);
  document.body.append(dialog);
  dialog.onclose = () => dialog.remove();
  dialog.showModal();
  try {
    const prompt = await backend.invoke("preview_chat_image", {id});
    if (!dialog.open) return;
    input.disabled = false;
    input.value = prompt;
    input.oninput();
    input.focus();
  } catch (error) {
    dialog.close();
    setStatus(String(error));
  }
}

async function requestChatImage(prompt) {
  if (!currentChatId || streaming) return;
  const open = chats.find((item) => item.id === currentChatId);
  if (chatReadOnly(open, profiles)) return;
  try {
    await withImageActivity("request_chat_image", { id: currentChatId, prompt:prompt || null }, () => refreshLibrary());
  } catch (err) {
    imageErrorStatus(err);
  }
}

async function acceptImage(messageId) {
  try {
    await backend.invoke("accept_chat_image", { id: currentChatId, message_id: messageId });
    await refreshLibrary();
  } catch (err) {
    setStatus(String(err));
  }
}

async function saveChatConversation() {
  if (!currentChatId) return;
  try {
    await backend.invoke("save_chat_conversation", {
      id: currentChatId,
      conversation_style: $("chat-style").value || null,
      scene_descriptions: scenesChoice($("chat-scenes").value),
      media_frequency: $("chat-media").value || null,
    });
    await refreshLibrary();
    setStatus("");
  } catch (err) {
    setStatus(String(err));
  }
}

async function attachSelected(inputId) {
  const input = $(inputId);
  const file = input.files && input.files[0];
  if (!file) return null;
  const data = Array.from(new Uint8Array(await file.arrayBuffer()));
  return backend.invoke("attach_bytes", { name: file.name, data });
}

// Returns null when no file is waiting. A saved file leaves the input, so it is not saved twice.
async function saveAvatar(profileId) {
  const input = $("profile-avatar");
  const file = input.files[0];
  const attached = await attachSelected("profile-avatar");
  if (!attached) return null;
  const profile = await backend.invoke("set_profile_avatar", { profile_id: profileId, path: attached.path });
  if (input.files[0] === file) input.value = "";
  avatarVersion += 1;
  return profile;
}

async function changeAvatar() {
  // An unsaved profile has no id yet, so its file waits in the input until Save profile.
  if (!selectedProfileId) return;
  try {
    if (!(await saveAvatar(selectedProfileId))) return;
    await refreshLibrary();
    setStatus("");
  } catch (err) {
    setStatus(String(err));
  }
}

function stopReply() {
  const independent = !backend.preview && imageActivity.hasIndependentImage();
  return backend.invoke(independent ? "stop_reply_generation" : "stop_generate");
}

let assistant = null;
const assistantHooks = {
  locale,
  theme: () => document.documentElement.dataset.theme,
  model: () => {
    const id = settings.assistant_model_id || settings.conversation_model_id;
    return models.find(m => m.spec.id === id)?.spec.name || id;
  },
  media: (item) => mediaViewerApi().thumbnail(item),
  busy(value) {
    streaming = value;
    const open = chats.find((item) => item.id === currentChatId);
    $("send-chat").disabled = value || chatReadOnly(open, profiles);
    pollDownloads(value);
  },
  before: ensureMemoryEmbedding,
  async listen(onChunk, onStatus) {
    if (backend.preview || !window.__TAURI__?.event) return [];
    return Promise.all([
      window.__TAURI__.event.listen("chat-chunk", (event) => onChunk(event.payload)),
      window.__TAURI__.event.listen("chat-status", (event) => onStatus(event.payload)),
    ]);
  },
  async after(id) {
    void reportEmbeddingError();
    await afterHelperReply(id);
    await refreshLibrary();
  },
  changed: refreshLibrary,
  stop: stopReply,
  openLink: (href) => linkNavigator.open(href),
  confirm: (text) => confirmChoice(text, "downloads", t().download, "chats", "speech-to-text"),
  download: pollDownloads,
};

async function renameChat() {
  if (!currentChatId) return;
  try {
    await backend.invoke("rename_chat", { id: currentChatId, name: $("chat-name").value });
    await refreshLibrary();
  } catch (err) {
    setStatus(String(err));
  }
}

async function runHistorySearch() {
  const results = $("history-results");
  results.innerHTML = "";
  try {
    const hits = await backend.invoke("search_history", {
      chat_id: currentChatId,
      query: $("history-search").value,
    });
    $("empty-history").hidden = hits.length > 0 || !$("history-search").value.trim();
    hits.forEach((hit) => {
      const row = document.createElement("div");
      row.textContent = hit.text;
      results.append(row);
    });
  } catch (err) {
    setStatus(String(err));
  }
}

function renderParticipants() {
  const box = $("additional-characters");
  const previous = [...box.querySelectorAll("input:checked")].map(node => node.value);
  const candidates = profiles.filter(p => p.kind === "ai" && p.id !== $("start-ai").value);
  box.hidden = !candidates.length;
  box.replaceChildren(textNode("legend", "", t().participants));
  for (const profile of candidates) {
    const label = document.createElement("label");
    const input = document.createElement("input");
    input.type = "checkbox";
    input.value = profile.id;
    input.checked = previous.includes(profile.id);
    input.disabled = !input.checked && candidates.filter(p => previous.includes(p.id)).length >= 2;
    label.append(input, profile.name);
    box.append(label);
  }
}

function bind() {
  for (const toggle of document.querySelectorAll(".filter-toggle")) {
    const filters = $(toggle.getAttribute("aria-controls"));
    toggle.previousElementSibling.append(toggle);
    toggle.onclick = () => {
      filters.hidden = !filters.hidden;
      toggle.setAttribute("aria-expanded", String(!filters.hidden));
    };
  }
  const others = $("additional-characters");
  $("start-ai").addEventListener("change", renderParticipants);
  others.onchange = () => {
    const full = others.querySelectorAll("input:checked").length >= 2;
    others.querySelectorAll("input").forEach(input => { input.disabled = full && !input.checked; });
  };
  avatarPicker = createAvatarPicker(document, {
    backend,
    copy: t,
    imageSrc,
    status: setStatus,
    profile: () => profiles.find((item) => item.id === selectedProfileId),
    beforeSave: () => referenceSaves,
    saved: async (profile) => {
      profiles = profiles.map((item) => (item.id === profile.id ? profile : item));
      if (selectedProfileId === profile.id) baseImageIds = [...(profile.base_image_ids || [])];
      await refreshLibrary();
      setStatus("");
    },
  });
  avatarPicker.translate();
  speech = createSpeech({
    backend,
    copy: t,
    status: setStatus,
    confirm: (text) => confirmChoice(text, "downloads", t().download, "chats", "speech-to-text"),
    record: (onLimit) => startRecording(window, onLimit),
    formatSize: (bytes) => formatSize(bytes, locale()),
    onDownload: pollDownloads,
    announceDownload,
  });
  bindMentions($("chat-message"), () => {
    const chat = chats.find(item => item.id === currentChatId);
    return (chat?.ai_profile_ids || []).map(id => profiles.find(p => p.id === id)).filter(Boolean);
  });
  $("preview-notices").onclick = async () => {
    const copy = t();
    const events = ["noticeSaved", "noticeDownload", "noticeMemory", "noticeConnection"];
    const chosen = await askConfirm(copy.noticeChoose, [...events, "noticeStack"].map(key => ({
      id: "sample-" + key, icon: "bell", label: copy[key], value: key,
    })));
    events.forEach((key, index) => {
      if (key === chosen || chosen === "noticeStack") {
        notificationsApi().temporary(copy.previewLabel + " · " + copy[key], null, {kind: ["success", "info", "warning", "error"][index]});
      }
    });
  };
  chatSpeech = speech.bind($("speech-chat"), $("chat-message"), composer.fit, () => currentChatId);
  assistant = createAssistant({ doc: document, win: window, backend, hooks: assistantHooks });
  for (const [panel, close] of [["assistant-panel", "assistant-close"], ["character-panel", "hide-panel"]]) {
    const button = document.createElement("button");
    button.className = "quiet";
    const key = "storyloom.pin." + panel;
    function pin(value) {
      $(panel).dataset.pinned = String(value);
      setIconButton(button, value ? "unpin" : "pin", value ? t().unpinDrawer : t().pinDrawer);
      button.setAttribute("aria-pressed", String(value));
    }
    pin(localStorage.getItem(key) === "true");
    button.onclick = () => {
      pin($(panel).dataset.pinned !== "true");
      localStorage.setItem(key, $(panel).dataset.pinned);
    };
    $(close).before(button);
  }
  const preview = forms.button("", "text", t().chatImagePreview, previewChatImage);
  preview.classList.add("quiet");
  $("request-image").after(preview);
  $("request-image").oncontextmenu = event => {
    event.preventDefault();
    event.stopPropagation();
    previewChatImage();
  };
  speech.bind(assistant.view.speech, assistant.view.input, assistant.view.typed);
  document.querySelectorAll(".nav .nav-item").forEach((button) => {
    button.addEventListener("click", () => showView(button.dataset.view));
  });
  document.querySelectorAll("[data-icon]").forEach((node) => {
    node.innerHTML = iconSvg(node.dataset.icon);
  });
  document.querySelectorAll("#chat-filters .chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      chatFilter = chip.dataset.filter;
      document.querySelectorAll("#chat-filters .chip").forEach((other) => {
        other.setAttribute("aria-pressed", String(other === chip));
      });
      renderChatList();
    });
  });
  document.querySelectorAll("#profile-filters .chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      profileFilter = chip.dataset.kind;
      document.querySelectorAll("#profile-filters .chip").forEach((other) => {
        other.setAttribute("aria-pressed", String(other === chip));
      });
      renderProfileScreen();
    });
  });
  $("toggle-panel").addEventListener("click", () => setPanelHidden(!panelHidden));
  $("hide-panel").addEventListener("click", () => {
    setPanelHidden(true);
    $("toggle-panel").focus();
  });
  $("toggle-chat-settings").addEventListener("click", () => {
    const drawer = $("chat-settings");
    drawer.hidden = !drawer.hidden;
    $("toggle-chat-settings").setAttribute("aria-expanded", String(!drawer.hidden));
  });
  $("chat-welcome-action").onclick = () => $("new-chat").click();
  $("new-chat").addEventListener("click", () => {
    if (!profiles.some((profile) => profile.kind === "user") || !profiles.some((profile) => profile.kind === "ai")) {
      const needsPersona = !profiles.some(profile => profile.kind === "user");
      showView("profiles");
      if (selectedProfileId) {
        $("profile-kind").value = needsPersona ? "user" : "ai";
        selectProfile(null, {});
      }
      $("profile-name").focus();
      notificationsApi().temporary(needsPersona ? t().needPersona : t().needCharacter, null, {kind:"info"});
      return;
    }
    showView("chats");
    others.replaceChildren();
    renderParticipants();
    $("new-chat-form").hidden = false;
  });
  $("cancel-chat").addEventListener("click", () => {
    $("new-chat-form").hidden = true;
  });
  $("start-chat").addEventListener("click", async () => {
    try {
      const chat = await backend.invoke("start_chat", {
        user_id: $("start-user").value,
        ai_id: $("start-ai").value,
        others: [...others.querySelectorAll("input:checked")].map(input => input.value),
      });
      $("new-chat-form").hidden = true;
      await refreshLibrary();
      await openChat(chat);
      setStatus("");
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("save-chat-conversation").addEventListener("click", () => saveChatConversation());
  $("new-profile").addEventListener("click", () => {
    selectProfile(null, randomTraits(locale()));
    $("profile-name").focus();
  });
  $("profile-main").addEventListener("input", renderProfileSummary);
  $("gallery-prompt").addEventListener("input", renderGalleryControls);
  $("gallery-generate-image").addEventListener("click", () => generateGalleryImage());
  $("gallery-upload-input").addEventListener("change", () => uploadGalleryImages());
  $("profile-panel-gallery").ondragover = event => event.preventDefault();
  $("profile-panel-gallery").ondrop = event => {
    event.preventDefault();
    uploadGalleryImages(event.dataTransfer.files, !!event.target.closest("#gallery-reference-group"));
  };
  bindGalleryDragging($("profile-panel-gallery"), (id, group, target, after, profileId) => {
    if (profileId !== selectedProfileId) return;
    if (group === "reorder") {
      const ids = galleryRecords().map(record => record.id);
      localStorage.setItem("storyloom.gallery." + profileId, JSON.stringify(reorderGallery(ids, id, target, after)));
      renderGallery();
    } else if (group !== "reference" || id === "avatar" || galleryRecord(gallery, id)?.kind === "image") {
      saveReferences(moveReference(visibleReferenceIds(), id, group, target, after));
    }
  });
  document.querySelectorAll("#profile-tabs .tab").forEach((tab) => {
    tab.addEventListener("click", () => showProfileTab($, tab.dataset.tab));
    tab.addEventListener("keydown", (event) => {
      const visible = [...$("profile-tabs").querySelectorAll(".tab:not([hidden])")].map(node => node.dataset.tab);
      const next = nextProfileTab(tab.dataset.tab, event.key, visible);
      if (!next) return;
      event.preventDefault();
      showProfileTab($, next);
      if (next === "memory") openCharacterMemory();
      $(`profile-tab-${next}`).focus();
    });
  });
  pickers.photo.input.addEventListener("change", renderFilePicker);
  if (needsNativePicker(backend, navigator.platform || navigator.userAgent)) {
    bindNativePickers([pickers.photo.input, pickers.gallery.input], {
      backend,
      env: window,
      onError: (err) => setStatus(String(err.message || err)),
    });
  }
  $("profile-avatar").addEventListener("change", () => changeAvatar());
  for (const id of ["profile-avatar-preview", "character-avatar-image", "conversation-avatar-image"]) {
    const image = $(id);
    image.tabIndex = 0;
    image.setAttribute("role", "button");
    const show = () => {
      const chat = chats.find((item) => item.id === currentChatId);
      const pair = chat ? chatProfiles(chat, profiles) : null;
      const profile = id === "profile-avatar-preview"
        ? profiles.find((item) => item.id === selectedProfileId)
        : id === "character-avatar-image" ? pair && pair.ai : pair && (pair.ai || pair.user);
      if (!profile || !profile.avatar_path) return;
      mediaViewerApi().preview({
        kind: "image",
        path: profile.avatar_path,
        src: avatarSrc(profile.avatar_path),
        title: profile.name,
        helpTopic: "gallery",
        helpSection: "how-to-use",
      }, image);
    };
    image.addEventListener("click", show);
    image.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        show();
      }
    });
  }
  $("profile-photo").addEventListener("click", () => {
    const manage = $("profile-photo-manage");
    manage.hidden = !manage.hidden;
    $("profile-photo").setAttribute("aria-expanded", String(!manage.hidden));
  });
  document.querySelectorAll("#settings-categories .rail-link").forEach((button) => {
    button.addEventListener("click", () => {
      showSettingsCategory($, button.dataset.category);
      if (button.dataset.category === "responses") {
        loadResponseSettings();
      }
      if (button.dataset.category === "safety") showPermissions();
      if (button.dataset.category === "mcp") mcpPanel?.refresh();
    });
  });
  $("nav-settings").addEventListener("click", loadResponseSettings);
  bindReferenceJumps($("help-article"));
  $("advanced-doc-link").addEventListener("click", (event) => {
    event.preventDefault();
    openHelp("advanced-settings", "");
  });
  document.querySelectorAll(".help-link").forEach((button) => {
    button.addEventListener("click", () => openHelp(button.dataset.helpTopic, button.dataset.helpSection));
  });
  LISTED_MODEL_TOOLS.forEach((name) => {
    $(`open-${name}`).addEventListener("click", () => {
      modelPanel = name;
      renderModelScreen();
      if (name === "downloads") {
        refreshDownloadList();
        loadFileCards();
      }
      if (name === "providers") providers.refresh(true);
    });
  });
  $("assistant-model-link").onclick = () => {
    modelPanel = "assistant";
    renderModelScreen();
  };
  $("save-assistant-model").onclick = async () => {
    try {
      if (!await permissions.approve($("assistant-model").value, "conversation")) return;
      settings = await backend.invoke("save_settings", { settings:{...settings, assistant_model_id:$("assistant-model").value} });
      settingsDraft.load(settings);
      renderModelScreen();
      assistant?.paint();
      notificationsApi().temporary(t().assistantModel + " · " + $("assistant-model").selectedOptions[0].textContent);
    } catch (error) { setStatus(String(error)); }
  };
  $("open-search").addEventListener("click", () => {
    const provider = pageSearchProvider(selectedModelType, conversationSetup.provider());
    return openTypeSearch(selectedModelType, provider, "model", false, provider ? conversationSetup.query() : "");
  });
  $("download-model").addEventListener("click", () => startModelDownload("download_model"));
  $("resume-download").addEventListener("click", () => startModelDownload("resume_download"));
  $("pause-download").addEventListener("click", () => signalDownload("pause_download"));
  $("stop-download").addEventListener("click", () => signalDownload("stop_download"));
  $("cancel-download").addEventListener("click", () => signalDownload("cancel_download"));
  $("save-profile").addEventListener("click", async () => {
    try {
      let profile = await backend.invoke("save_profile", { draft: profileDraft() });
      let avatarError = "";
      try {
        profile = (await saveAvatar(profile.id)) || profile;
      } catch (err) {
        avatarError = String(err);
      }
      // The profile is saved even if its avatar failed, so keep its id or the next save adds a copy.
      selectProfile(profile);
      revealProfileKind(profile.kind);
      await refreshLibrary();
      setStatus(avatarError);
      if (!avatarError) notificationsApi().temporary(t().savedCharacter);
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("save-setup").addEventListener("click", async () => {
    try {
      const type = selectedModelType;
      const controls = typeControls(type, models.find((item) => item.spec.id === setupChoice.value()));
      if (!await permissions.approve(setupChoice.value(), type)) return;
      const changes = controls.recommend ? recommendation.changes(type) : mediaSettings.changes(type);
      if (type === "image_generation" && !isExternalModel(setupChoice.value())) await imagePartDrafts.save(setupChoice.value());
      if (controls.thinking) await thinkingSwitch.save();
      if (type === "conversation") await conversationSetup.save();
      if (!controls.setup || controls.recommend) {
        await saveTypeSettings(type, setupChoice.value(), controls.recommend ? setupForm.id : "", changes);
        renderModelScreen();
        setStatus("");
        return;
      }
      if (!$("setup-compression").value.trim()) {
        setStatus(t().compressionBlank);
        return;
      }
      const setup = await backend.invoke("save_setup", {
        draft: {
          id: setupForm.id || null,
          name: setupForm.name.trim() || modelTypeLabel(selectedModelType, t()),
          model_id: setupChoice.value(),
          ...Object.fromEntries(Object.entries(SETUP_SAMPLING).map(([name, id]) => [name, behaviorValue(name, $(id).value)])),
          context_length: Number($("setup-context").value) ? boundedContext(behaviorValue("context_length", $("setup-context").value), setupContextLimit) : null,
          summarization: $("setup-summarization").checked,
          memory_extraction: $("setup-extraction").checked,
          history_fallback: $("setup-history").checked,
          compression_prompt: $("setup-compression").value,
          gpu_id: $("setup-gpu-field").hidden ? "" : $("setup-gpu").value,
        },
      });
      selectedSetupId = setup.id;
      detailMode = "setup";
      await saveTypeSettings(type, setup.model_id, setup.id, type === "conversation" ? { ...changes, conversation_chosen: true } : changes);
      await openSetup(setup);
      setStatus("");
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("copy-profile").addEventListener("click", async () => {
    const id = $("profile-id").value;
    if (!id) return;
    try {
      const profile = await backend.invoke("copy_profile", { id });
      selectProfile(profile);
      await refreshLibrary();
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("delete-profile").addEventListener("click", async () => {
    const id = $("profile-id").value;
    if (!id) return;
    const used = chats.some((chat) =>
      [...(chat.user_profile_ids || []), ...(chat.ai_profile_ids || [])].includes(id));
    const choice = await askConfirm(used ? t().deleteProfileBlocksChat : t().deleteProfileQuestion, [
      { id: "confirm-delete-profile", icon: "delete", label: t().deleteProfile, value: true, primary: true },
      { id: "cancel-delete-profile", icon: "cancel", label: t().cancel, value: false },
    ], "profiles", "delete-profile");
    if (!choice) return;
    try {
      await backend.invoke("delete_profile", { id });
      selectedProfileId = null;
      await refreshLibrary();
      selectProfile(profiles[0] || null);
      setStatus("");
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("delete-chat").addEventListener("click", () => askDeleteChat());
  $("new-bank").addEventListener("click", async () => {
    try {
      const bank = await backend.invoke("create_memory_bank", { name: t().newBank });
      selectedBankId = bank.id;
      await renderMemoryScreen();
      fillBankNameForm(true);
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("rename-bank").addEventListener("click", () => fillBankNameForm(true));
  $("cancel-bank-name").addEventListener("click", () => fillBankNameForm(false));
  $("bank-name").addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.isComposing) $("save-bank-name").click();
    if (event.key === "Escape") fillBankNameForm(false);
  });
  $("save-bank-name").addEventListener("click", async () => {
    const id = $("bank-id").value;
    if (!id) return;
    try {
      await backend.invoke("rename_memory_bank", { id, name: $("bank-name").value });
      fillBankNameForm(false);
      await renderMemoryScreen();
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("copy-bank").addEventListener("click", async () => {
    const id = $("bank-id").value;
    if (!id) return;
    try {
      const bank = await backend.invoke("copy_memory_bank", { id });
      selectedBankId = bank.id;
      await renderMemoryScreen();
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("delete-bank").addEventListener("click", async () => {
    const id = $("bank-id").value;
    if (!id) return;
    const choice = await askConfirm(t().deleteBankQuestion, [
      { id: "confirm-delete-bank", icon: "delete", label: t().deleteBank, value: true, primary: true },
      { id: "cancel-delete-bank", icon: "cancel", label: t().cancel, value: false },
    ]);
    if (!choice) return;
    try {
      await backend.invoke("delete_memory_bank", { id });
      selectedBankId = null;
      await renderMemoryScreen();
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("switch-bank").addEventListener("click", async () => {
    const bankId = $("bank-id").value;
    const profileId = $("bank-profile").value;
    if (!bankId || !profileId) return;
    try {
      await backend.invoke("set_profile_bank", { profile_id: profileId, bank_id: bankId });
      await refreshLibrary();
      await renderMemoryScreen();
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("detach-bank").addEventListener("click", async () => {
    const profileId = $("bank-profile").value;
    if (!profileId) return;
    try {
      await backend.invoke("set_profile_bank", { profile_id: profileId, bank_id: null });
      await refreshLibrary();
      await renderMemoryScreen();
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("save-bank-fact").addEventListener("click", async () => {
    const bankId = $("bank-id").value;
    if (!bankId) return;
    try {
      await ensureMemoryEmbedding();
      await backend.invoke("save_bank_memory", {
        bank_id: bankId,
        draft: { id: $("bank-fact-id").value || null, text: $("bank-fact").value },
      });
      $("bank-fact-id").value = "";
      $("bank-fact").value = "";
      labelBankDrafts(t());
      await renderMemoryScreen();
      await reportEmbeddingError();
      notificationsApi().temporary(t().savedMemory);
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("save-bank-summary").addEventListener("click", async () => {
    const bankId = $("bank-id").value;
    if (!bankId) return;
    try {
      await backend.invoke("save_bank_summary", {
        bank_id: bankId,
        id: $("bank-summary-id").value || null,
        text: $("bank-summary").value,
      });
      $("bank-summary-id").value = "";
      $("bank-summary").value = "";
      labelBankDrafts(t());
      await renderMemoryScreen();
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("setup-model-choice").addEventListener("change", () => {
    const id = pickedModel($("setup-model-choice").value);
    if (!id) return clearSetupModel();
    setupChoice.set(id);
    return chooseSetupModel();
  });
  $("model-option-note").querySelector("a").addEventListener("click", (event) => {
    event.preventDefault();
    openWebLink(event.currentTarget.href);
  });
  for (const id of Object.values(SETUP_SAMPLING)) syncBehavior($, id);
  $("setup-context").addEventListener("change", () => limitContextField($("setup-context"), setupContextLimit));
  $("use-recommended-context").addEventListener("click", () => {
    const recommended = recommendedContext(setupContextLimit, setupAutomaticContext)
      || (isExternalModel(setupChoice.value()) ? setupAutomaticContext : null);
    if (recommended) $("setup-context").value = recommended;
  });
  $("reindex-embeddings").addEventListener("click", async () => {
    try {
      const modelId = selectedSetupModel()?.spec.id;
      await ensureMemoryEmbedding();
      const warning = await backend.invoke("embedding_change_warning", { model_id: modelId });
      await backend.invoke("reindex_embeddings", { model_id: modelId });
      setStatus(warning ? String(warning) : t().reindexDone);
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("format-settings").addEventListener("click", () => {
    try {
      $("advanced-json").value = formatAdvancedJson($("advanced-json").value, t());
      $("advanced-error").hidden = true;
      $("advanced-error").textContent = "";
      setStatus("");
    } catch (err) {
      const message = String(err.message || err);
      $("advanced-error").hidden = false;
      $("advanced-error").textContent = localizeError(message, locale());
      setStatus(message);
    }
  });
  $("save-settings").addEventListener("click", async () => {
    try {
      const parsed = parseAdvancedSettings($("advanced-json").value, t());
      parsed.memory_instructions = $("memory-instructions").value;
      if (!String(parsed.memory_instructions || "").trim()) {
        throw new Error(t().memoryInstructionsBlank);
      }
      const responses = responseEditor();
      responses.validate();
      const confirmedProtections = await settingsDraft.confirmProtections(parsed, askConfirm);
      if (!confirmedProtections || !await permissions.changes(settings, parsed)) return;
      const styleChanged = parsed.conversation_style !== settings.conversation_style;
      if (await responses.save() && !styleChanged) {
        const current = await backend.invoke("get_settings");
        parsed.conversation_style = current.conversation_style;
      }
      $("advanced-error").hidden = true;
      $("advanced-error").textContent = "";
      settings = await backend.invoke("save_settings", { settings: { ...parsed, disclaimer_ack: true }, confirmedProtections });
      settingsDraft.load(settings, true);
      if (!$("settings-group-safety").hidden) await showPermissions();
      await mcpPanel?.save();
      if (styleChanged) await loadResponseSettings();
      localStorage.setItem("drph.theme", settings.theme || "system");
      localStorage.setItem("drph.size", $("reading-size").value);
      localStorage.setItem("drph.timestamps", String($("reading-time").checked));
      localStorage.setItem("drph.toastPosition", $("toast-position").value);
      localStorage.setItem("drph.spacing", savedSpacing($("ui-spacing").value));
      applyAppearance();
      applyStrings();
      await refreshStatus();
      showSafetyNotice();
      setStatus("");
      notificationsApi().temporary(t().savedPreferences);
    } catch (err) {
      const message = String(err.message || err);
      if (err.responseSettings) {
        revealSettingsGroup($, "responses");
        $("response-settings-error").scrollIntoView({ block: "nearest" });
        setStatus(message);
        return;
      }
      revealSettingsGroup($, String(err.message || err) === t().memoryInstructionsBlank ? "memory" : "advanced");
      $("advanced-error").hidden = false;
      $("advanced-error").textContent = localizeError(message, locale());
      $("advanced-error").scrollIntoView({ block: "nearest" });
      setStatus(message);
    }
  });
  $("enable-mocks").addEventListener("click", async () => {
    try {
      await backend.invoke("enable_mocks");
      await refreshStatus();
      setStatus("");
    } catch (err) {
      setStatus(String(err));
    }
  });
  $("search-downloads").addEventListener("click", () => {
    modelPanel = "downloads";
    renderModelScreen();
    refreshDownloadList();
  });
  $("search").addEventListener("click", () => runModelSearch());
  $("search-query").addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      runModelSearch();
    }
  });
  $("search-option").addEventListener("change", () => {
    modelSearch.state.option = Number($("search-option").value);
    renderSearchOption();
  });
  $("search-download").addEventListener("click", () => downloadSelectedHubModel());
  $("search-use").addEventListener("click", () => useSearchChoice().catch((err) => setStatus(String(err))));
  $("search-back").addEventListener("click", leaveSearch);
  document.querySelectorAll(".model-filter").forEach((button) => {
    button.addEventListener("click", () => {
      modelCapability = button.dataset.capability;
      document.querySelectorAll(".model-filter").forEach((item) => item.setAttribute("aria-pressed", String(item === button)));
      renderModelScreen();
    });
  });
  $("search-format").addEventListener("change", () => {
    if (!$("search-query").value.trim()) runModelSearch();
  });
  $("search-sort").addEventListener("change", () => runModelSearch());
  $("search-provider").addEventListener("change", () => {
    searchScope.provider = $("search-provider").value;
    renderSearchHeader();
    runModelSearch();
  });
  ["device", "runtime-gguf", "runtime-mlx", "runtime-vision", "runtime-image", "runtime-audio", "default-memory", "default-speculative", "default-draft", "autofit-min-context", "omlx-prompt-cache", "guardrails", "guardrail-memory"].forEach((id) => {
    $(id).addEventListener("change", () => persistModelSettings().catch((err) => setStatus(String(err))));
  });
  bindSplitters();
  bindFullscreenKey(document, backend, (err) => setStatus(String(err)));
  linkNavigator = createLinkNavigator({ doc: document, win: window, app: linkAdapter, copy: t, notify: setStatus, isMac });
  document.addEventListener("contextmenu", event => event.preventDefault());
  bindContextMenus(document, {
    copy: t,
    onError: setStatus,
    currentChat: () => currentChatId,
    openChat: (id) => openChat(chats.find((chat) => chat.id === id)),
    openProfile: (id) => selectProfile(profiles.find((profile) => profile.id === id)),
    openBank: selectBank,
    deleteGallery: deleteGalleryItem,
    useAsProfilePhoto: avatarPicker.choose,
    holdNotice: (id) => notificationsApi().hold(id),
    releaseNotice: (id) => notificationsApi().release(id),
    linkFor: (host) => linkNavigator.linkFor(host),
    copyLink: (link) => linkNavigator.copyLink(link),
  });
  document.addEventListener("keydown", (event) => {
    if (!shortcutMod(event, isMac)) return;
    if (event.key.toLowerCase() === "n") {
      event.preventDefault();
      $("new-chat").click();
    }
    if (event.key === ",") {
      event.preventDefault();
      showView("settings");
    }
  });
  if (window.matchMedia) {
    window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
      if ((settings.theme || "system") === "system") applyAppearance();
    });
  }
  if (!backend.preview && window.__TAURI__ && window.__TAURI__.event) {
    window.__TAURI__.event.listen("os-theme", (event) => {
      nativeOsDark = Boolean(event.payload);
      if ((settings.theme || "system") === "system") applyAppearance();
    });
  }
}

const linkAdapter = {
  state: () => ({
    chats, profiles, models, banks, settings,
    chatId: currentChatId,
    profileId: selectedProfileId,
    bankId: selectedBankId,
    modelId: selectedModelId,
    modelType: selectedModelType,
    modelPanel,
    detailMode,
    searchHit: modelSearch.state.detail?.repo || "",
    searchType: searchScope.type,
    providerId: providers.current(),
    helpTopic: helpTopicId,
    helpSection: helpSectionId,
  }),
  async refresh() {
    await refreshModels();
    await refreshLibrary();
  },
  dismiss() {
    if ($("chat-media-viewer").open) mediaViewer?.close();
  },
  show: showView,
  newChat: () => $("new-chat").click(),
  async openChat(chat) {
    if (chat.helper) {
      await openChat(chat);
      return;
    }
    chatQuery = "";
    $("chat-search").value = "";
    chatFilter = "all";
    document.querySelectorAll("#chat-filters .chip").forEach((chip) => chip.setAttribute("aria-pressed", String(chip.dataset.filter === "all")));
    await openChat(chat);
  },
  revealChat(section) {
    if (section === "settings" && $("chat-settings").hidden) $("toggle-chat-settings").click();
    if ((section === "character" || section === "history") && panelHidden) setPanelHidden(false);
  },
  newProfile: () => $("new-profile").click(),
  async openProfile(profile) {
    revealProfileKind(profile.kind);
    if (selectedProfileId !== profile.id) {
      selectProfile(profile);
    }
    await loadGallery();
  },
  showTab: (name) => {
    showProfileTab($, name);
    if (name === "memory") openCharacterMemory();
  },
  selectGalleryItem(id) {
    if (id === "avatar") return;
    selectedImageId = id;
    renderGallery();
  },
  async openBank(id) {
    const owner = profiles.find(p => p.memory_bank_id === id);
    if (!owner) throw new Error(t().chooseBank);
    if (owner.id !== selectedProfileId) selectProfile(owner);
    showView("profiles");
    showProfileTab($, "memory");
    await selectBank(id);
  },
  renameBank: () => fillBankNameForm(true),
  modelTypes: () => MODEL_TYPES,
  openProvider,
  async openModel(id) {
    showView("models");
    selectModel(id);
    await imagePartsShown;
  },
  async openSetupType(type, modelId) {
    showView("models");
    linkedConversation = type === "conversation" ? modelId || "" : "";
    selectModelType(type);
    if (modelId && modelId !== setupChoice.value()) {
      selectListedSetup(setupForType(setups, modelId, "") || { id: "", name: modelTypeLabel(type, t()), model_id: modelId });
    }
    if (typeControls(type, selectedSetupModel()).thinking) await thinkingSwitch.show(selectedSetupModel(), true);
    await imagePartsShown;
  },
  async openTool(name) {
    showView("models");
    if (!SHOWN_MODEL_TOOLS.includes(name)) {
      selectModelType("conversation");
      return;
    }
    modelPanel = name;
    modelCapability = "all";
    document.querySelectorAll(".model-filter").forEach((item) => item.setAttribute("aria-pressed", String(item.dataset.capability === "all")));
    renderModelScreen();
    if (name === "downloads") await refreshDownloadList();
    if (name === "providers" && !providers.view()) await providers.refresh();
    if (name === "search") await openTypeSearch(selectedModelType, "", "model", true);
  },
  openSearchHit(repo) {
    if (!MODEL_SEARCH) return undefined;
    if (modelSearch.state.hits.some((hit) => hit.repo === repo && (!hit.found || (hit.found.hit && hit.found.compatible)))) return modelSearch.select(repo);
    return openRepoInSearch(repo);
  },
  async openSettings(page) {
    showSettingsCategory($, page);
    if (page === "responses") await loadResponseSettings();
    if (page === "safety") await showPermissions();
    if (page === "mcp") await mcpPanel?.refresh();
    $("settings-form").scrollTop = 0;
  },
  helpMarkdown: loadHelpMarkdown,
  async openHelp(topic, section) {
    await openHelp(topic, section);
    await helpShown;
    if (!section) $("help-article").scrollTop = 0;
  },
};

const readmeView = createReadmeView($("search-readme"), { openLink: openWebLink });

const modelSearch = createModelSearch({
  backend,
  onStart(command) {
    setStatus(command === "search_models" ? t().searchProgress : t().recommendationsProgress);
    showSearchEmpty(t().searchSelect);
    renderSearchResults();
  },
  onResults() {
    renderSearchResults();
    setStatus("");
  },
  onError(message) {
    replaceItems($("search-results"), []);
    $("search-problems").hidden = true;
    $("search-results").removeAttribute("aria-busy");
    setStatus(message);
  },
  onSelect() {
    $("search-choice").hidden = true;
    replaceItems($("search-results"), modelSearch.state.hits.map(searchHitButton));
  },
  onDetail() {
    renderSearchDetail();
    setStatus("");
  },
  onDetailError: setStatus,
});

let searchScope = { type: "conversation", provider: "", back: "model" };

function modelSearchFields() {
  const { type, provider } = searchScope;
  return {
    type,
    provider,
    query: $("search-query").value,
    format: $("search-format").value,
    category: "all",
    sort: $("search-sort").value,
    filters: $("search-advanced").hidden ? {} : hubFilters.values(),
  };
}

function renderSearchHeader() {
  const { type, provider } = searchScope;
  const view = providers.view();
  renderSearchScope(document, $, {
    type,
    provider,
    providers: type ? servingProviders(view, type) : [],
    copy: t(),
    locale: locale(),
  });
  searchScope.provider = $("search-provider").value;
  const local = !type || servingProviders(view, type).some((item) => item.id === LOCAL_PROVIDER);
  hubFilters.show(local && !$("search-sort").hidden);
}

async function openTypeSearch(type, provider = "", back = "model", keep = false, query = "") {
  const offered = servingProviders(providers.view(), type).map((item) => item.id).join();
  const same = searchScope.type === type && searchScope.provider === provider && modelSearch.state.type === type
    && modelSearch.state.providers.map((item) => item.id).join() === offered;
  searchScope = { type, provider, back };
  modelPanel = "search";
  if (!same) {
    $("search-query").value = "";
    $("search-format").value = "";
    hubFilters.reset();
  }
  const retyped = Boolean(query) && $("search-query").value !== query;
  if (retyped) $("search-query").value = query;
  renderSearchHeader();
  renderModelScreen();
  if (!keep) $("search-query").focus();
  if (same && !retyped && modelSearch.state.started && !modelSearch.state.failed) return;
  await runModelSearch();
}

function leaveSearch() {
  if (searchScope.back === "model") {
    selectModelType(searchScope.type || selectedModelType);
    return;
  }
  modelPanel = searchScope.back;
  renderModelScreen();
}

async function useSearchChoice() {
  const found = modelSearch.state.choice;
  if (!found?.compatible) return;
  const type = searchScope.type;
  const id = await prepareChoice(backend, found);
  if (found.hosted) await providers.refresh(true);
  selectModelType(type);
  await chooseModelForType(id);
  if (found.action === "download") await startModelDownload("download_model", id);
}

function showSearchEmpty(text) {
  $("search-choice").hidden = true;
  $("search-detail-body").hidden = true;
  $("search-detail-empty").hidden = false;
  $("search-detail-empty").textContent = text;
}

function relabelModelSearch() {
  const { started, failed } = modelSearch.state;
  hubFilters.relabel();
  renderSearchHeader();
  if (!started) return;
  if (!failed) renderSearchResults();
  renderSearchDetail();
}

function searchHitButton(hit) {
  return resultCard(document, hit, { selected: modelSearch.state.selected, copy: t(), locale: locale(), onSelect: openSearchHit, onOpen: openWebLink });
}

async function openSearchHit(key) {
  const loading = modelSearch.select(key);
  if (!modelSearch.state.choice) await loading;
  if (modelSearch.state.selected === key) revealStackedDetail($);
}

function renderSearchResults() {
  const results = $("search-results");
  const { loading, hits, problems } = modelSearch.state;
  setText("results-total", loading ? "" : String(hits.length));
  renderSearchProblems(document, $, problems, t(), locale());
  if (loading) {
    showSearchLoading(document, results, t().searchLoading);
    return;
  }
  results.removeAttribute("aria-busy");
  replaceItems(results, hits.map(searchHitButton));
  $("search-detail").hidden = false;
  if (!hits.length) showSearchEmpty(t().searchEmpty);
}

function runModelSearch() {
  return modelSearch.run(modelSearchFields());
}

function renderSearchDetail() {
  const copy = t();
  const { choice, card, type } = modelSearch.state;
  renderSearchChoice($, choice, copy, locale(), { document, card, type });
  if (choice) {
    placeSharedDetails($, true);
    recommendation.showTerms(choiceRepo(choice));
    const readme = choiceReadme(choice, card);
    $("search-readme-box").hidden = !readme;
    if (readme) readmeView.show(readme, copy);
    return;
  }
  const detail = modelSearch.state.detail;
  if (!detail) return;
  placeSharedDetails($, false);
  $("search-readme-box").hidden = false;
  $("search-detail").hidden = false;
  $("search-detail-empty").hidden = true;
  $("search-detail-body").hidden = false;
  setText("search-detail-name", detail.name || detail.repo);
  setText("search-detail-id", `${detail.publisher} · ${detail.repo}`);
  const bits = [
    fill(copy.downloadCount, { count: Number(detail.downloads || 0) }),
    fill(copy.likeCount, { count: Number(detail.likes || 0) }),
    detail.staff_pick ? copy.staffPick : "",
    (detail.formats || []).join(", "),
    formatUpdated(detail.updated_at, locale()),
  ].filter(Boolean);
  setText("search-detail-stats", bits.join(" · "));
  const select = $("search-option");
  select.innerHTML = "";
  (detail.options || []).forEach((option, index) => {
    const item = document.createElement("option");
    item.value = String(index);
    const marks = [
      option.quant || option.label,
      formatSize(option.size_bytes, locale()),
      option.recommended ? copy.recommended : "",
      fitLabel(option.fit, copy),
    ].filter(Boolean);
    item.textContent = marks.join(" · ");
    select.append(item);
  });
  select.value = String(modelSearch.state.option);
  select.disabled = !select.options.length;
  renderSearchOption();
  recommendation.showTerms(detail.repo);
  renderFacts($("search-detail-facts"), [
    { label: copy.searchParameters, value: detail.parameters || "—" },
    { label: copy.searchArchitecture, value: detail.architecture || "—" },
    { label: copy.searchFormats, value: (detail.formats || []).join(", ") || "—" },
    { label: copy.searchCapabilities, value: (detail.capabilities || []).map((name) => capabilityLabel(name, copy)).join(", ") || "—" },
  ]);
  readmeView.show(detail, copy);
}

function selectedSearchOption() {
  const options = modelSearch.state.detail?.options || [];
  return options[Number($("search-option").value)] || options[0] || null;
}

function renderSearchOption() {
  const option = selectedSearchOption();
  setIconButton($("search-download"), "downloads", downloadButtonLabel(option, t(), locale()));
  $("search-download").disabled = !option;
  $("search-option-meta").textContent = option
    ? [option.quant, formatSize(option.size_bytes, locale()), option.recommended ? t().recommended : "", fitLabel(option.fit, t())].filter(Boolean).join(" · ")
    : t().downloadOptionEmpty;
}

async function downloadSelectedHubModel() {
  if (!modelSearch.state.detail) return;
  const option = selectedSearchOption();
  if (!option) return;
  try {
    const repo = modelSearch.state.detail.repo;
    downloadJob = startingDownload(`hf:${repo}`, downloadJob, downloadRecords, option?.size_bytes);
    downloadStarting = true;
    announceDownload(repo);
    watchDownload();
    await backend.invoke("download_hub_model", {
      repo: modelSearch.state.detail.repo,
      file: option?.file || null,
    });
    downloadStarting = false;
    await refreshStatus();
    await refreshDownloadStatus();
  } catch (err) {
    downloadStarting = false;
    await refreshDownloadStatus();
    const text = String(err);
    if (!/download paused|download stopped|download cancelled/.test(text)) setStatus(text);
  }
}

async function loadHelpPage(topicId) {
  const page = await helpLoader.load(locale(), topicId);
  if (!page) throw new Error(t().helpMissing);
  return page;
}

async function loadHelpMarkdown(topicId) {
  return (await loadHelpPage(topicId)).markdown;
}

async function renderHelp() {
  const token = ++helpRender;
  const topics = $("help-topics");
  const article = $("help-article");
  try {
    const pages = await Promise.all(HELP_TOPICS.map(async (topic) => ({
      id: topic.id,
      ...await loadHelpPage(topic.id),
    })));
    const reference = REFERENCE_PAGES.includes(helpTopicId)
      ? { id: helpTopicId, ...await referenceLoader.load(locale(), helpTopicId) }
      : null;
    if (reference && !reference.markdown) throw new Error(t().helpMissing);
    if (token !== helpRender) return;
    if (reference) {
      renderHelpNav(document, topics, pages, "", openHelp);
      article.lang = reference.language;
      article.innerHTML = renderReadme(reference.markdown, "");
      article.scrollTop = 0;
      return;
    }
    const current = pages.find((page) => page.id === helpTopicId) || pages[0];
    helpTopicId = current.id;
    renderHelpNav(document, topics, pages, current.id, openHelp);
    article.lang = current.language;
    article.innerHTML = renderMarkdown(current.markdown);
    if (helpSectionId) article.querySelector(`#${CSS.escape(helpSectionId)}`)?.scrollIntoView({ block: "start" });
    else article.scrollTop = 0;
  } catch (err) {
    if (token !== helpRender) return;
    topics.innerHTML = "";
    article.lang = locale();
    article.textContent = localizeError(String(err.message || err), locale());
  }
}

async function openHelp(topic, section) {
  helpTopicId = HELP_TOPICS.some((item) => item.id === topic) || REFERENCE_PAGES.includes(topic) ? topic : HELP_TOPICS[0].id;
  helpSectionId = section || "";
  showView("help");
}

async function boot() {
  const params = new URLSearchParams(window.location.search);
  await Promise.all([syncOsTheme(), syncLanguage(params.get("lang"))]);
  characterMemory = mountMemory(t, labelBankDrafts);
  characterEditor = mountCharacterEditor({ copy:t, locale, profiles:() => profiles, search:renderProfileScreen, preview:characterPrompt, memory:openCharacterMemory });
  const generator = document.createElement("details");
  generator.className = "gallery-generator";
  const summary = document.createElement("summary");
  summary.dataset.i18n = "generateImage";
  summary.textContent = t().generateImage;
  generator.append(summary);
  const all = $("gallery-all-group");
  while (all.nextElementSibling) generator.append(all.nextElementSibling);
  const head = all.querySelector(".gallery-group-head");
  const upload = $("gallery-upload");
  upload.className = "secondary";
  head.append(generator);
  const fields = document.createElement("div");
  fields.className = "gallery-fields";
  fields.hidden = true;
  while (summary.nextElementSibling) fields.append(summary.nextElementSibling);
  head.after(fields);
  generator.ontoggle = () => { fields.hidden = !generator.open; };
  $("settings-header").append($("save-settings"));
  $("settings-footer").hidden = true;
  showSettingsCategory($, "appearance");
  const position = $("toast-position");
  position.value = localStorage.getItem("drph.toastPosition") || "bottom-right";
  const alignNotices = () => document.documentElement.dataset.notices = position.value || "bottom-right";
  alignNotices();
  position.onchange = () => {
    alignNotices();
    notificationsApi().temporary(position.selectedOptions[0].textContent);
  };
  applyStrings();
  bind();
  showView(params.get("view") || readScreen(sessionStorage));
  if (params.get("help")) openHelp(params.get("help"), params.get("section") || "");
  try {
    await refreshStatus();
    networkPanel = createNetworkPanel({
      document,
      container: $("network-panel"),
      notifications: notificationsApi(),
      toggle: $("network-switch"),
      backend,
      copy: t,
      confirm: (text) => confirmChoice(text, "delete", t().networkRevoke, "settings", "local-network"),
      onError: setStatus,
      onModelsChange: refreshModels,
      onView: (view) => { speechChoice.show(view); },
      onHelp: (section = "local-network") => openHelp("settings", section),
      onNotice: (text) => notificationsApi().temporary(text, null, {kind:"info"}),
    });
    await networkPanel.refresh();
    providers.refresh();
    setInterval(networkPanel.poll, 1000);
    mcpPanel = createMcpAccessPanel({
      get: $,
      backend,
      copy: t,
      confirm: (text) => confirmChoice(text, "regenerate", t().mcpNewToken, "settings", "mcp-connection"),
      copyValue: (text) => copyText(document, window, text),
      notify: setStatus,
    });
    await mcpPanel.refresh();
    await refreshRailStats();
    setInterval(refreshRailStats, 3000);
    try {
      defaultCompressionPrompt = await backend.invoke("default_compression_prompt");
    } catch (_err) {
      // Keep the built-in prompt when the backend cannot return it.
    }
    if (params.get("theme")) settings.theme = params.get("theme");
    if (params.get("lang")) settings.language = languageChoice(params.get("lang"));
    applyAppearance();
    applyStrings();
    $("theme").value = settings.theme || "system";
    const spacing = $("ui-spacing");
    spacing.value = savedSpacing(localStorage.getItem("drph.spacing"));
    document.documentElement.dataset.spacing = spacing.value;
    spacing.addEventListener("change", () => {
      document.documentElement.dataset.spacing = savedSpacing(spacing.value);
    });
    const size = $("reading-size");
    const time = $("reading-time");
    size.value = localStorage.getItem("drph.size") || "16";
    time.checked = localStorage.getItem("drph.timestamps") !== "false";
    const read = () => applyReading(document.documentElement, size.value, String(time.checked));
    size.onchange = time.onchange = read;
    read();
    const updateTheme = segment($("theme"));
    const updateSpacing = segment(spacing);
    $("theme").addEventListener("change", () => applyTheme(document.documentElement, $("theme").value, osDark()));
    refreshAppearance = () => {
      updateTheme();
      updateSpacing();
    };
    $("settings-category-appearance").addEventListener("click", refreshAppearance);
    $("preview-theme").onclick = () => {
      const field = $("theme");
      field.value = document.documentElement.dataset.theme === "ocean" ? "porcelain" : "ocean";
      field.dispatchEvent(new Event("change", { bubbles:true }));
      notificationsApi().temporary(t().themeNotice, null, {kind:"info"});
    };
    $("language").value = settings.language || "system";
    showSafetyNotice();
    await refreshLibrary();
    selectProfile(profiles[0]);
    if (models.length) selectModel(pickModel(models).spec.id);
    await refreshDownloadStatus();
    if (downloadJob.state === "running") watchDownload();
    await linkNavigator.start();
  } catch (err) {
    setStatus(String(err));
  }
}

if (document.getElementById("app") && !window.__STORYLOOM_TEST__) {
  modalApi();
  boot();
}

export { boot, sendCurrentChat };
