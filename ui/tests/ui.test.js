import { createModelSearch, modelSearchRequest, showSearchLoading } from "../model-search.js";
import { renderedPage } from "./form-page.js";
import { createThinkingSwitch } from "../model-thinking.js";
import { createNetworkPanel, fallbackText, jobText, problemText } from "../network.js";
import { isRemoteModel, localModels, modelStateLabel } from "../model-view.js";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

import { showAvatar } from "../avatar.js";
import { createHelperDebug, withHelperDebug } from "../helper-debug.js";
import { bindNativePickers, needsNativePicker, pickedFile } from "../file-picker.js";
import { bindFullscreenKey } from "../window-keys.js";
import { appendTranscript, createSpeech, encodeWav, MAX_SECONDS, resample, startRecording } from "../speech.js";
import { galleryOrder, reorderGallery, bindGalleryDragging, galleryUploadData, moveReference, orderedReferences, referenceText } from "../gallery-references.js";
import { createImageActivity, imageProgressText } from "../image-activity.js";
import { createNotifications, isRunningNotice, TEMPORARY_MS } from "../notifications.js";
import { createMediaViewer, formatMediaTime, messageMedia } from "../media-viewer.js";
import { replyActivity, replyActivityText } from "../reply-status.js";
import { createAppModal, isProgressNotice, noticeClosesOnClear, noticeText } from "../modal.js";
import { appendRailSample, railTrend, formatRailMemory, memoryCircleView, railStatViews } from "../rail-stats.js";
import { createBackend, createPreviewBackend, MOCK_REGEN_REPLY, MOCK_REPLY, MOCK_SHORT_REPLY, tauriArgs } from "../backend.js";
import {
  modelMediaAllowed,
  resolveConversation,
  splitShortReplies,
  takeImageRequest,
  userAskedForImage,
  VIDEO_GENERATION_AVAILABLE,
  videoOfferAllowed,
  visibleMessages,
} from "../conversation.js";
import {
  canRegenerate,
  characterFacts,
  chatProfiles,
  chatReadOnly,
  chatRow,
  chatRecency,
  conversationTitle,
  fillMessage,
  filterChats,
  formatFullTime,
  formatListTime,
  formatMessageTime,
  initials,
  isMacPlatform,
  lastPreview,
  messageSide,
  readPanelHidden,
  sceneParts,
  shortcutMod,
  storePanelHidden,
  visibleReplyTurn,
} from "../chat-view.js";
import { fill, localeKeysMatch, resolveLanguage, stringsFor, STRINGS } from "../i18n.js";
import { formatAdvancedJson, formatAdvancedSettings, languageChoice, mergeUiPrefs, parseAdvancedSettings } from "../settings-form.js";
import { savedSpacing, applyTheme, osDarkFrom, readStoredTheme, resolveTheme, savedTheme } from "../theme.js";
import { bankUsageText, memoryRows, profilesUsingBank, readableMemoryList, readableMemoryText, setupSwitches } from "../memory-panel.js";
import { iconNames, iconSvg, setIconButton } from "../icons.js";
import { capabilityIcon, capabilityLabel, capabilityText, companionModel, downloadButtonLabel, downloadedBytes, downloadedSpaceText, fitLabel, formatCount, formatLabel, formatSize, formatUpdated, gpuChoiceVisible, hardwareFacts, hubRepo, imagePartSearch, mockBannerHidden, MODEL_TOOLS, MODEL_TYPES, modelCapabilities, modelFacts, modelMatchesCapability, modelMatchesType, modelPageUrl, modelReadsImages, modelTypeLabel, modelUses, modelsForType, pickModel, runnerChoiceLabel, runtimeChoices, setupChoiceLabel, setupFileName, setupForType, setupsForModel, supportedGpus, typeSelection, visibleModelTypes } from "../model-view.js";
import { applyColumnSizes, clampColumn, columnSizes, resizeColumn } from "../layout.js";
import { SAMPLING_DEFAULTS, boundedContext, contextNote, limitContextField, recommendedContext, samplingValue } from "../setup-controls.js";
import { galleryAccepted, galleryCount, galleryDetails, galleryFacts, galleryFormat, galleryLabel, galleryMediaSpec, galleryNote, galleryRecord, resolvedArtStyle, withArtStyle } from "../gallery.js";
import { filterProfiles, nextProfileTab, PROFILE_TABS, showProfileTab } from "../profile-tabs.js";
import { PHYSICAL_FIELDS, randomTraits, summaryFacts, TRAIT_CHOICES, TRAITS } from "../profile-traits.js";
import { isScreen, readScreen, SCREENS, showScreen, storeScreen } from "../screens.js";
import { createResponseSettings, formatName, lengthName } from "../response-settings.js";
import { revealSettingsGroup, SETTINGS_CATEGORIES, showSettingsCategory, translateSettings } from "../settings-categories.js";
import { EXPLAINED_SETTINGS, SETTINGS_HELP_COPY, settingsHelp } from "../settings-help.js";
import { escapeHtml, HELP_LANGUAGES, HELP_TOPICS, helpHeadings, helpLanguage, helpPath, helpTopic, renderMarkdown, slug, topicLabel } from "../help.js";
import { encodeMcp, handleHelpMcp, listHelpTopics, readHelpFile, startHelpMcp, takeMcpMessages } from "../help-mcp.js";
import { PassThrough } from "node:stream";
import { spawn } from "node:child_process";
import "./i18n-cases.js";
import "./all-suites.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

describe("theme", () => {
  test("follows the OS and honors overrides", () => {
    assert.equal(resolveTheme("system", true), "ocean");
    assert.equal(resolveTheme("system", false), "porcelain");
    assert.equal(resolveTheme("ocean", false), "ocean");
    assert.equal(resolveTheme("porcelain", true), "porcelain");
    const rootEl = { dataset: {}, style: {} };
    assert.equal(applyTheme(rootEl, "system", true), "ocean");
    assert.equal(rootEl.style.colorScheme, "dark");
    assert.equal(applyTheme(rootEl, "porcelain", true), "porcelain");
    assert.equal(readStoredTheme({ getItem: () => "ocean" }), "ocean");
    assert.equal(readStoredTheme({ getItem: () => "nope" }), "system");
    assert.equal(readStoredTheme(null), "system");
    assert.equal(savedSpacing(null), "normal");
    assert.equal(savedSpacing("invalid"), "normal");
    assert.equal(savedSpacing("normal"), "normal");
    assert.equal(savedSpacing("cozy"), "cozy");
    assert.equal(savedSpacing("spaced"), "spaced");
    assert.equal(savedTheme("system"), "system");
    assert.equal(savedTheme("porcelain"), "porcelain");
    assert.equal(savedTheme("nope"), "system");
    assert.equal(osDarkFrom(true, false), true);
    assert.equal(osDarkFrom(false, true), false);
    assert.equal(osDarkFrom(null, true), true);
    assert.equal(osDarkFrom(undefined, false), false);
  });
});

describe("i18n", () => {
  test("resolves EN-US and PT-BR and keeps keys aligned", () => {
    assert.equal(resolveLanguage("system", "pt-BR"), "pt-BR");
    assert.equal(resolveLanguage("en-US", "pt-BR"), "en-US");
    assert.equal(resolveLanguage("system", "en-GB"), "en-US");
    assert.equal(stringsFor("pt-BR", "en-US").send, "Enviar");
    assert.equal(stringsFor("pt-BR", "en-US").pastMemory, "Passado");
    assert.equal(stringsFor("en-US", "pt-BR").pastMemory, "Past");
    assert.equal(STRINGS["en-US"].ocean, "Ocean");
    assert.equal(localeKeysMatch(), true);
  });
});

describe("settings form", () => {
  test("parses advanced JSON and merges simple prefs", () => {
    const parsed = parseAdvancedSettings('{"temperature":0.4,"theme":"ocean"}');
    assert.equal(parsed.temperature, 0.4);
    assert.match(formatAdvancedSettings(parsed), /ocean/);
    assert.throws(() => parseAdvancedSettings("[]"));
    assert.throws(() => parseAdvancedSettings("{"), /invalid/);
    assert.throws(() => parseAdvancedSettings('{"max_tokens":"many"}'), /max_tokens/);
    assert.equal(parseAdvancedSettings('{"log_level":"trace"}').log_level, "trace");
    assert.throws(() => parseAdvancedSettings('{"log_level":1}'), /log_level/);
    assert.throws(() => parseAdvancedSettings('{"log_level":"verbose"}'), /log_level.*error, warn, info, debug, trace/);
    assert.throws(() => parseAdvancedSettings('{"scene_descriptions":"yes"}'), /scene_descriptions/);
    assert.equal(parseAdvancedSettings('{"last_chat_id":null}').last_chat_id, null);
    assert.equal(parseAdvancedSettings('{"window_x":null}').window_x, null);
    assert.equal(parseAdvancedSettings('{"window_maximized":true}').window_maximized, true);
    assert.throws(() => parseAdvancedSettings('{"window_x":"left"}'), /window_x/);
    assert.match(formatAdvancedJson('{"temperature":0.4}'), /\n  "temperature": 0.4\n/);
    assert.throws(() => formatAdvancedJson('{"temperature":"hot"}'), /temperature/);
    const merged = mergeUiPrefs({ theme: "system", language: "system", device: "auto" }, { theme: "porcelain" });
    assert.equal(merged.theme, "porcelain");
    assert.equal(merged.language, "system");
    assert.equal(stringsFor("en-US", "en-US").advancedDoc, "What each JSON value does");
    assert.equal(stringsFor("pt-BR", "en-US").advancedDoc, "O que cada valor JSON faz");
    assert.equal(stringsFor("pt-BR", "en-US").formatJson, "Formatar JSON");
    assert.equal(stringsFor("en-US", "en-US").inheritSetting, "Inherit");
    assert.equal(stringsFor("pt-BR", "en-US").inheritSetting, "Herdar");
    assert.doesNotMatch(renderedPage(), /Use the layer above/);
    assert.throws(() => parseAdvancedSettings('{"device":1}'), /device/);
    assert.throws(() => parseAdvancedSettings('{"temperature":"hot"}'), /temperature/);
    assert.throws(() => parseAdvancedSettings('{"max_tokens":1.5}'), /max_tokens/);
    assert.throws(() => parseAdvancedSettings('{"use_mock":"yes"}'), /use_mock/);
    assert.throws(() => parseAdvancedSettings('{"adapt":"yes"}'), /adapt/);
    assert.equal(parseAdvancedSettings('{"adapt":false}').adapt, false);
    assert.equal(stringsFor("en-US", "en-US").limitsNote.includes("adapt"), true);
    assert.equal(stringsFor("pt-BR", "en-US").limitsNote.includes("adaptam"), true);
    assert.throws(() => parseAdvancedSettings('{"last_chat_id":3}'), /last_chat_id/);
    assert.equal(parseAdvancedSettings('{"extra":true}').extra, true);
    assert.throws(() => parseAdvancedSettings('{"image_prompts":"text"}'), /image_prompts.*an object/);
    assert.throws(() => parseAdvancedSettings('{"image_prompts":[]}'), /image_prompts/);
    assert.deepEqual(parseAdvancedSettings('{"image_prompts":{"reference_face":"Face."}}').image_prompts, { reference_face: "Face." });
    const docs = readFileSync(join(root, "..", "docs", "advanced-settings.md"), "utf8");
    const bundled = readFileSync(join(root, "reference", "en-US", "advanced-settings.md"), "utf8");
    const languageDescriptions = /^(\| `(?:language|speech_language)` \| [^|]+ \| [^|]+ \|).*$/gm;
    assert.equal(docs.replace(languageDescriptions, "$1"), bundled.replace(languageDescriptions, "$1"));
    assert.doesNotMatch(docs, /\b(?:Portuguese|pt-BR)\b/i);
    assert.match(docs, /`max_tokens`/);
    assert.match(docs, /`media_frequency`/);
    assert.match(docs, /`image_prompts`/);
    assert.match(docs, /`reference_scene`/);
    assert.ok(renderedPage().includes('href="reference/en-US/advanced-settings.md"'));
    assert.match(renderedPage(), /id="format-settings"/);
    assert.ok(iconNames().includes("format"));
  });
});

describe("chat view", () => {
  test("builds previews, sides, and character facts", () => {
    const chat = {
      user_profile_ids: ["u1"],
      ai_profile_ids: ["a1"],
      messages: [{ role: "assistant", text: "Hello harbor" }],
    };
    const profiles = [
      { id: "u1", name: "Miguel", kind: "user" },
      { id: "a1", name: "Mara", kind: "ai", tone: "Warm", speaking_style: "Short sentences", relationship: "Harbor companion", physical_features: "Dark hair" },
    ];
    assert.equal(chatReadOnly(chat, profiles), false);
    assert.equal(chatReadOnly(chat, profiles.filter((profile) => profile.id !== "a1")), true);
    assert.equal(chatReadOnly({ helper: true, user_profile_ids: ["missing"], ai_profile_ids: ["gone"] }, []), false);
    assert.equal(lastPreview(chat), "Hello harbor");
    assert.equal(lastPreview({ messages: [] }), "");
    assert.equal(visibleReplyTurn("The lamp holds.\nMiguel: I answer.", "Miguel", "Mara").text, "The lamp holds.");
    assert.equal(visibleReplyTurn("Miguel: I answer for you.", "Miguel", "Mara").text, "");
    assert.equal(visibleReplyTurn("The lamp holds.\nMig", "Miguel", "Mara", false).text, "The lamp holds.");
    assert.equal(messageSide("user"), "user");
    assert.equal(messageSide("assistant"), "assistant");
    assert.equal(initials("Mara"), "M");
    assert.equal(initials(""), "?");
    const pair = chatProfiles(chat, profiles);
    assert.equal(pair.ai.name, "Mara");
    assert.equal(characterFacts(pair.ai, stringsFor("en-US", "en-US")).length, 4);
    assert.equal(characterFacts(null, {}).length, 0);
    assert.equal(isMacPlatform("MacIntel"), true);
    assert.equal(shortcutMod({ metaKey: true, ctrlKey: false }, true), true);
    assert.equal(shortcutMod({ metaKey: false, ctrlKey: true }, false), true);
    assert.equal(canRegenerate({ role: "assistant" }), true);
    assert.equal(canRegenerate(null), false);
  });

  test("marks closed scene spans and leaves multiplication alone", () => {
    assert.deepEqual(sceneParts("Stay close. *the harbor goes quiet* Then we talk."), [
      { kind: "speech", text: "Stay close. " },
      { kind: "scene", text: "the harbor goes quiet" },
      { kind: "speech", text: " Then we talk." },
    ]);
    assert.deepEqual(sceneParts("2 * 3 and 4*5"), [{ kind: "speech", text: "2 * 3 and 4*5" }]);
    assert.deepEqual(sceneParts("Count 2 * 3 and 4*5 and a lone *"), [
      { kind: "speech", text: "Count 2 * 3 and 4*5 and a lone *" },
    ]);
    assert.deepEqual(sceneParts("2*3*4"), [{ kind: "speech", text: "2*3*4" }]);
    assert.deepEqual(sceneParts("a lone * stays"), [{ kind: "speech", text: "a lone * stays" }]);
    assert.deepEqual(sceneParts("*unclosed scene"), [{ kind: "speech", text: "*unclosed scene" }]);
    assert.deepEqual(sceneParts("**bold**"), [{ kind: "speech", text: "**bold**" }]);
    assert.deepEqual(sceneParts(""), []);
    const node = {
      children: [],
      replaceChildren() { this.children = []; },
      append(child) { this.children.push(child); },
    };
    const created = [];
    globalThis.document = {
      createElement(tag) {
        const el = { tag, className: "", textContent: "" };
        created.push(el);
        return el;
      },
      createTextNode(text) { return { text }; },
    };
    fillMessage(node, "Hi *waves*");
    assert.equal(node.children[0].text, "Hi ");
    assert.equal(node.children[1].className, "scene");
    assert.equal(node.children[1].textContent, "waves");
    fillMessage(node, "Hi *waves*", false);
    assert.equal(node.children[0].text, "Hi *waves*");
    fillMessage(node, "Say **hello** now");
    assert.equal(node.children[0].text, "Say ");
    assert.equal(node.children[1].tag, "strong");
    assert.equal(node.children[1].textContent, "hello");
    assert.equal(node.children[2].text, " now");
    fillMessage(node, "Say **hello**", false);
    assert.equal(node.children[1].tag, "strong");
    assert.equal(lastPreview({ messages: [{ hidden: true, text: "secret" }, { text: "", image_path: "mock-image.png" }] }, "Image"), "Image");
    const css = readFileSync(join(root, "styles.css"), "utf8");
    assert.match(css, /\.message \.scene/);
    assert.match(css, /font-style: italic/);
    assert.match(css, /\.message strong \{[\s\S]*color: var\(--bold\)/);
    assert.match(css, /\.message\.assistant \{[\s\S]*color: var\(--speech\)/);
    assert.match(css, /--speech: #1a2229/);
    assert.match(css, /--speech: #f1f1f5/);
    assert.match(css, /--scene: #915417/);
    assert.match(css, /--scene: #ffbf79/);
    assert.match(css, /--scene-user: #ffffff/);
    assert.match(css, /--scene-user: #f7fbff/);
    assert.match(css, /\.message \.scene \{[\s\S]*font-weight: 650/);
    assert.match(css, /--bold: #ffffff/);
  });
});

describe("chat screen", () => {
  const profiles = [
    { id: "u1", name: "Miguel", kind: "user" },
    { id: "a1", name: "Mara", kind: "ai", relationship: "Harbor companion" },
    { id: "a2", name: "João", kind: "ai" },
  ];
  const now = new Date(2026, 11, 26, 21, 30).getTime();
  const harbor = {
    id: "c1",
    name: "Night harbor",
    user_profile_ids: ["u1"],
    ai_profile_ids: ["a1"],
    messages: [
      { role: "user", text: "Hi", created_at: now - 120000 },
      { role: "assistant", text: "*waves* Hello", created_at: now - 60000 },
      { role: "user", text: "secret", hidden: true, created_at: now },
    ],
  };
  const market = {
    id: "c2",
    name: "Market",
    user_profile_ids: ["u1"],
    ai_profile_ids: ["a2"],
    messages: [
      { role: "assistant", text: "", image_path: "stall.png" },
      { role: "user", text: "Which stall?" },
    ],
  };
  const orphan = { id: "c3", name: "Old chat", messages: [] };
  const chats = [harbor, market, orphan];
  const ids = (options) => filterChats(chats, profiles, options).map((chat) => chat.id);

  test("searches by chat name, persona and preview without accents", () => {
    assert.deepEqual(ids(), ["c1", "c2", "c3"]);
    assert.deepEqual(ids({ query: " NIGHT " }), ["c1"]);
    assert.deepEqual(ids({ query: "joao" }), ["c2"]);
    assert.deepEqual(ids({ query: "companion" }), ["c1"]);
    assert.deepEqual(ids({ query: "stall?" }), ["c2"]);
    assert.deepEqual(ids({ query: "secret" }), []);
    assert.deepEqual(filterChats(null, profiles), []);
  });

  test("filters by missing reply and images", () => {
    assert.deepEqual(ids({ filter: "waiting" }), ["c2"]);
    assert.deepEqual(ids({ filter: "images" }), ["c2"]);
    assert.deepEqual(ids({ filter: "images", query: "harbor" }), []);
    assert.deepEqual(ids({ filter: "unknown" }), ["c1", "c2", "c3"]);
  });

  test("builds rows and the conversation title from stored data", () => {
    const row = chatRow(harbor, profiles, { locale: "pt-BR", now });
    assert.deepEqual(row, {
      name: "Night harbor",
      initials: "M",
      persona: "Mara · Harbor companion",
      preview: "waves Hello",
      time: "21:29",
    });
    const old = chatRow(orphan, profiles, { locale: "en-US", now });
    assert.deepEqual([old.initials, old.persona, old.preview, old.time], ["O", "", "", ""]);
    assert.equal(chatRow({ ...market, messages: market.messages.slice(0, 1) }, profiles, { imageLabel: "Image" }).preview, "Image");
    assert.deepEqual(conversationTitle(harbor, profiles, "Conversation"), {
      name: "Night harbor",
      detail: "Mara · Harbor companion",
      initials: "M",
    });
    assert.equal(conversationTitle(orphan, profiles, "Conversation").name, "Old chat");
    assert.deepEqual(conversationTitle(null, profiles, "Conversa"), { name: "Conversa", detail: "", initials: "" });
  });

  test("formats times by locale and leaves unknown times empty", () => {
    const at = (day, hour = 9) => new Date(2026, 11, day, hour, 5).getTime();
    assert.match(formatMessageTime(at(26), "en-US"), /^9:05\sAM$/);
    assert.equal(formatMessageTime(at(26, 21), "pt-BR"), "21:05");
    assert.equal(formatMessageTime(0, "en-US"), "");
    assert.equal(formatFullTime(0, "en-US"), "");
    assert.match(formatFullTime(at(26), "en-US"), /December 26, 2026/);
    assert.equal(formatListTime(at(25, 23), "en-US", now), "yesterday");
    assert.equal(formatListTime(at(25, 23), "pt-BR", now), "ontem");
    assert.equal(formatListTime(at(22), "en-US", now), "Tue");
    assert.equal(formatListTime(at(1), "en-US", now), "12/1/26");
    assert.equal(formatListTime(undefined, "en-US", now), "");
  });

  // app.js needs a real page to run, so this checks the source of the three handlers.
  test("a reply is drawn only while the chat that started it is open", () => {
    const app = readFileSync(join(root, "app.js"), "utf8");
    const handlers = {
      sendCurrentChat: ["send_chat_stream", "async function replyCurrentChat("],
      replyCurrentChat: ["reply_chat_stream", "async function requestChatImage("],
      regenerateFromMessage: ["regenerate_chat_stream", "function renderCharacter("],
    };
    for (const [name, [command, next]] of Object.entries(handlers)) {
      const body = app.slice(app.indexOf(`async function ${name}(`), app.indexOf(next));
      assert.match(body, /const chatId = currentChatId;/, name);
      assert.match(body, /streamed \+= chunk;\s+if \(currentChatId !== chatId( \|\| short)?\) return;/, name);
      assert.match(body, new RegExp(`invoke\\("${command}", \\{\\s+id: chatId,`), name);
      assert.match(body, /listenChatReply\(onChunk\)/, name);
    }
  });

  test("remembers the side panel and hides it by default when narrow", () => {
    const values = {};
    const storage = {
      getItem: (key) => values[key] ?? null,
      setItem: (key, value) => { values[key] = value; },
    };
    assert.equal(readPanelHidden(storage), false);
    assert.equal(readPanelHidden(storage, true), true);
    storePanelHidden(storage, true);
    assert.equal(readPanelHidden(storage), true);
    storePanelHidden(storage, false);
    assert.equal(readPanelHidden(storage, true), false);
    assert.equal(readPanelHidden(null), false);
  });

  test("has the search, header, composer and side panel controls", () => {
    const html = renderedPage();
    const app = readFileSync(join(root, "app.js"), "utf8");
    assert.doesNotMatch(app, /const row = chatRow[\s\S]{0,800}const row = document/);
    const ids = [...html.matchAll(/ id="([^"]+)"/g)].map((match) => match[1]);
    assert.equal(new Set(ids).size, ids.length);
    for (const id of ["chat-search", "chat-filters", "toggle-panel", "hide-panel", "toggle-chat-settings", "chat-settings", "rename-chat", "save-chat-conversation", "stop", "delete-chat", "app-modal", "delete-profile"]) {
      assert.ok(ids.includes(id), id);
    }
    const chatList = html.slice(html.indexOf('id="chat-list"'), html.indexOf('id="empty-chats"'));
    assert.doesNotMatch(chatList, /delete-chat/);
    const header = html.slice(html.indexOf('id="conversation-heading"'), html.indexOf('id="chat-settings"'));
    assert.match(header, /id="delete-chat"[^>]*aria-label="Delete chat"/);
    assert.doesNotMatch(html, /id="delete-chat-confirm"/);
    assert.match(html, /id="delete-profile"[^>]*aria-label="Delete profile"/);
    assert.ok(html.indexOf('id="delete-profile"') < html.indexOf('id="save-profile"'));
    assert.match(html, /id="stop"[^>]*hidden/);
    assert.match(html, /id="chat-activity"/);
    assert.ok(html.indexOf('id="chat-activity"') < html.indexOf('id="composer-box"'));
    assert.match(app, /\$\("stop"\)\.hidden = !busy/);
    assert.match(app, /setIconButton\(\$\("delete-chat"\), "delete", copy\.deleteChat\)/);
    assert.match(app, /deleteChatQuestion/);
    assert.equal(stringsFor("en-US", "en-US").deleteChat, "Delete chat");
    assert.equal(stringsFor("pt-BR", "en-US").deleteChat, "Excluir conversa");
    for (const match of app.matchAll(/\$\("([a-z-]+)"\)/g)) {
      if (match[1] !== "edit-message-text") assert.ok(ids.includes(match[1]), match[1]);
    }
    for (const match of html.matchAll(/data-icon="([^"]+)"/g)) assert.ok(iconNames().includes(match[1]), match[1]);
    for (const name of ["panel", "settings"]) assert.ok(iconNames().includes(name));
    assert.ok(html.indexOf('id="memory-panel"') > html.indexOf('id="character-panel"'));
    assert.equal(stringsFor("pt-BR", "en-US").searchChats, "Buscar chats");
    assert.equal(stringsFor("en-US", "en-US").hidePanel, "Hide the side panel");
  });
});

describe("preview backend", () => {
  test("streams mock chat text and can stop", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const status = await backend.invoke("status");
    assert.equal(status.mock, true);
    assert.equal(status.os_dark, false);
    assert.equal(status.models[0].spec.id, "mock-chat");
    const chunks = [];
    const chat = await backend.invoke("send_chat_stream", {
      id: "chat-harbor",
      text: "What do you see?",
      onChunk: (chunk) => chunks.push(chunk),
    });
    assert.equal(chunks.join(""), MOCK_REPLY);
    assert.equal(chat.messages.at(-1).text, MOCK_REPLY);
    const edited = await backend.invoke("edit_message", {
      id: "chat-harbor",
      message_id: chat.messages[0].id,
      text: "The harbor lights are on.",
    });
    assert.equal(edited.messages[0].text, "The harbor lights are on.");
    const branched = await backend.invoke("branch_chat", {
      id: "chat-harbor",
      message_id: chat.messages[1].id,
    });
    assert.match(branched.name, /branch/);
    assert.equal(branched.messages.length, 2);
    const original = (await backend.invoke("list_chats")).find((item) => item.id === "chat-harbor");
    assert.ok(original.messages.length > branched.messages.length);
    const rolled = await backend.invoke("rollback_chat", {
      id: "chat-harbor",
      message_id: chat.messages[2].id,
    });
    assert.equal(rolled.messages.length, 3);
    const regenerated = await backend.invoke("regenerate_chat_stream", { id: "chat-harbor" });
    assert.equal(regenerated.messages.at(-1).text, MOCK_REGEN_REPLY);
    await assert.rejects(() => backend.invoke("edit_message", { id: "chat-harbor", message_id: "missing", text: "Hi" }));
    await assert.rejects(() => backend.invoke("rollback_chat", { id: "chat-harbor", message_id: "missing" }));
    await assert.rejects(() => backend.invoke("branch_chat", { id: "chat-harbor", message_id: "missing" }));
    const empty = await backend.invoke("start_chat", { user_id: "user-miguel", ai_id: "ai-mara" });
    await assert.rejects(() => backend.invoke("regenerate_chat_stream", { id: empty.id }));
    await assert.rejects(() => backend.invoke("edit_message", { id: "chat-harbor", message_id: chat.messages[0].id, text: " " }));
    const generated = await backend.invoke("generate_stream", { prompt: "Hello" });
    assert.equal(generated.runner_id, "mock");
    const image = await backend.invoke("generate_image", { prompt: "harbor" });
    assert.equal(image.path, "mock-image.png");
    const layout = await backend.invoke("image_model_layout", { model_id: "mock-image" });
    assert.equal(layout.layout, "single");
    assert.equal(layout.ready, true);
    assert.equal((await backend.invoke("use_image_part", { model_id: "mock-image", role: "vae", path: "vae.safetensors" })).ready, true);
    assert.equal((await backend.invoke("download_image_part", { model_id: "mock-image", role: "vae", repo: "example/vae", file: "vae.safetensors" })).layout, "split");
    const audio = await backend.invoke("generate_audio", { prompt: "hello" });
    assert.equal(audio.path, "mock-audio.wav");
    await backend.invoke("enable_mocks");
    await backend.invoke("stop_generate");
    const stopped = createPreviewBackend({ delayMs: 5 });
    const pending = stopped.invoke("generate_stream", { prompt: "Hello" });
    await new Promise((resolve) => setTimeout(resolve, 8));
    await stopped.invoke("stop_generate");
    const partial = await pending;
    assert.equal(partial.stopped, true);
    assert.ok(partial.text.length < MOCK_REPLY.length);
  });

  test("covers library commands and preview errors", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const stats = await backend.invoke("machine_stats");
    assert.equal(stats.loaded_models, 0);
    assert.ok(stats.total_memory_bytes > 0);
    assert.equal((await backend.invoke("list_profiles")).length, 2);
    const saved = await backend.invoke("save_profile", {
      draft: { kind: "ai", name: "Nia", tone: "calm" },
    });
    assert.equal(saved.name, "Nia");
    await backend.invoke("set_profile_avatar", { profile_id: saved.id, path: "nia.png" });
    assert.match(await backend.invoke("default_compression_prompt"), /character status/);
    await backend.invoke("save_setup", { draft: { name: "Night", model_id: "mock-chat", top_k: 12 } });
    assert.match((await backend.invoke("list_setups")).find((setup) => setup.name === "Night").compression_prompt, /character status/);
    await assert.rejects(() => backend.invoke("save_setup", { draft: { name: "Blank", model_id: "mock-chat", compression_prompt: "  " } }), /cannot be blank/);
    assert.equal((await backend.invoke("list_setups")).find((setup) => setup.name === "Night").top_k, 12);
    assert.equal((await backend.invoke("model_context_limit", { model_id: "mock-chat" })).recommended_context, 2048);
    assert.equal((await backend.invoke("image_model_layout", { model_id: "mock-image" })).effective.steps, 20);
    const before = await backend.invoke("get_settings");
    await backend.invoke("save_settings", { settings: { ...before, image_steps: 8, image_width: 640 } });
    const custom = (await backend.invoke("image_model_layout", { model_id: "mock-image" })).effective;
    assert.equal(custom.steps, 8);
    assert.equal(custom.width, 640);
    await backend.invoke("save_settings", { settings: before });
    assert.ok((await backend.invoke("list_setups")).length >= 2);
    const copiedSetup = await backend.invoke("copy_setup", { id: "setup-smoke" });
    assert.match(copiedSetup.name, /copy/);
    await backend.invoke("delete_setup", { id: copiedSetup.id });
    const copiedProfile = await backend.invoke("copy_profile", { id: "ai-mara" });
    assert.match(copiedProfile.name, /copy/);
    await backend.invoke("delete_profile", { id: copiedProfile.id });
    assert.equal((await backend.invoke("list_profiles")).some((profile) => profile.id === copiedProfile.id), false);
    const spare = await backend.invoke("copy_profile", { id: "ai-mara" });
    const blockedChat = await backend.invoke("start_chat", { user_id: "user-miguel", ai_id: spare.id });
    await backend.invoke("save_memory", { draft: { chat_id: blockedChat.id, persona_id: spare.id, text: "The spare profile keeps a key." } });
    await backend.invoke("delete_profile", { id: spare.id });
    assert.equal((await backend.invoke("list_profiles")).some((profile) => profile.id === spare.id), false);
    assert.equal((await backend.invoke("list_chats")).some((chat) => chat.id === blockedChat.id), true);
    assert.equal((await backend.invoke("list_memories", { chat_id: blockedChat.id })).some((memory) => memory.text === "The spare profile keeps a key."), false);
    await assert.rejects(() => backend.invoke("send_chat_stream", { id: blockedChat.id, text: "Hello?" }), /read-only/);
    await assert.rejects(() => backend.invoke("edit_message", { id: blockedChat.id, message_id: "missing", text: "No" }), /read-only/);
    await assert.rejects(() => backend.invoke("regenerate_chat_stream", { id: blockedChat.id }), /read-only/);
    await assert.rejects(() => backend.invoke("request_chat_image", { id: blockedChat.id }), /read-only/);
    await assert.rejects(() => backend.invoke("delete_profile", { id: "missing" }));
    const memories = await backend.invoke("list_memories", { chat_id: "chat-harbor" });
    assert.ok(memories.some((memory) => memory.superseded_by));
    const banks = await backend.invoke("list_memory_banks");
    assert.ok(banks.some((bank) => bank.id === "bank-mara"));
    const createdBank = await backend.invoke("create_memory_bank", { name: "Harbor notes" });
    await backend.invoke("rename_memory_bank", { id: createdBank.id, name: "Harbor" });
    const copiedBank = await backend.invoke("copy_memory_bank", { id: "bank-mara" });
    const nia = await backend.invoke("save_profile", { draft: { kind: "ai", name: "Nia" } });
    await assert.rejects(() => backend.invoke("set_profile_bank", { profile_id: "user-miguel", bank_id: "bank-mara" }));
    await assert.rejects(() => backend.invoke("save_profile", { draft: { id: "user-miguel", kind: "ai", name: "Miguel" } }));
    await assert.rejects(() => backend.invoke("save_profile", { draft: { id: "ai-mara", kind: "user", name: "Mara" } }));
    assert.equal((await backend.invoke("list_profiles")).find((profile) => profile.id === "user-miguel").memory_bank_id, null);
    await backend.invoke("set_profile_bank", { profile_id: nia.id, bank_id: "bank-mara" });
    assert.equal((await backend.invoke("list_profiles")).find((profile) => profile.id === nia.id).memory_bank_id, "bank-mara");
    const shared = await backend.invoke("save_bank_memory", { bank_id: "bank-mara", draft: { text: "The spare key is under the chart." } });
    assert.ok((await backend.invoke("list_bank_memories", { bank_id: "bank-mara" })).some((memory) => memory.id === shared.id));
    const summary = await backend.invoke("save_bank_summary", { bank_id: "bank-mara", text: "They met at the harbor." });
    await backend.invoke("save_bank_summary", { bank_id: "bank-mara", id: summary.id, text: "They stayed at the harbor." });
    await backend.invoke("delete_bank_summary", { id: summary.id });
    await backend.invoke("set_profile_bank", { profile_id: nia.id, bank_id: nia.memory_bank_id });
    assert.equal((await backend.invoke("list_profiles")).find((profile) => profile.id === nia.id).memory_bank_id, nia.memory_bank_id);
    await backend.invoke("delete_memory_bank", { id: copiedBank.id });
    await backend.invoke("delete_memory_bank", { id: createdBank.id });
    await backend.invoke("save_bank_memory", { bank_id: "bank-mara", draft: { id: shared.id, text: "The spare key is under the chart table." } });
    await backend.invoke("delete_memory", { id: shared.id });
    await assert.rejects(() => backend.invoke("create_memory_bank", { name: "  " }));
    await assert.rejects(() => backend.invoke("rename_memory_bank", { id: "missing", name: "Harbor" }));
    await assert.rejects(() => backend.invoke("rename_memory_bank", { id: "bank-mara", name: "" }));
    await assert.rejects(() => backend.invoke("delete_memory_bank", { id: "missing" }));
    await assert.rejects(() => backend.invoke("copy_memory_bank", { id: "missing" }));
    await assert.rejects(() => backend.invoke("set_profile_bank", { profile_id: "missing", bank_id: "bank-mara" }));
    await assert.rejects(() => backend.invoke("set_profile_bank", { profile_id: "ai-mara", bank_id: "missing" }));
    await assert.rejects(() => backend.invoke("save_bank_memory", { bank_id: "bank-mara", draft: { text: " " } }));
    await assert.rejects(() => backend.invoke("save_bank_memory", { bank_id: "missing", draft: { text: "Fact" } }));
    await assert.rejects(() => backend.invoke("save_bank_memory", { bank_id: "bank-mara", draft: { id: "mem-2", text: "rewrite" } }));
    await assert.rejects(() => backend.invoke("save_bank_summary", { bank_id: "bank-mara", text: " " }));
    await assert.rejects(() => backend.invoke("save_bank_summary", { bank_id: "missing", text: "Summary" }));
    await assert.rejects(() => backend.invoke("save_bank_summary", { bank_id: "bank-mara", id: "missing", text: "Summary" }));
    await assert.rejects(() => backend.invoke("delete_bank_summary", { id: "missing" }));
    const savedMemory = await backend.invoke("save_memory", {
      draft: { chat_id: "chat-harbor", text: "The boat is quiet.", pinned: true, source_message_ids: ["msg-1"] },
    });
    const editedMemory = await backend.invoke("save_memory", {
      draft: { id: savedMemory.id, text: "The boat is still quiet." },
    });
    assert.equal(editedMemory.pinned, true);
    assert.deepEqual(editedMemory.source_message_ids, ["msg-1"]);
    await backend.invoke("mark_memory_persona", { id: savedMemory.id, persona_id: "ai-mara" });
    await backend.invoke("delete_memory", { id: savedMemory.id });
    assert.ok((await backend.invoke("search_history", { chat_id: "chat-harbor", query: "harbor" })).length >= 1);
    assert.equal((await backend.invoke("recommend_embedding_models")).length, 1);
    await backend.invoke("reindex_embeddings", { model_id: "mock-embed" });
    assert.match(await backend.invoke("embedding_change_warning", { model_id: "other" }), /invalidates/);
    const started = await backend.invoke("start_chat", { user_id: "user-miguel", ai_id: "ai-mara" });
    await backend.invoke("rename_chat", { id: started.id, name: "Night harbor" });
    const keptChat = await backend.invoke("start_chat", { user_id: "user-miguel", ai_id: "ai-mara" });
    await backend.invoke("save_memory", { draft: { chat_id: keptChat.id, persona_id: "ai-mara", text: "The chart is folded." } });
    await backend.invoke("delete_chat", { id: keptChat.id, delete_memories: false });
    assert.equal((await backend.invoke("list_chats")).some((chat) => chat.id === keptChat.id), false);
    assert.equal((await backend.invoke("list_memories", { chat_id: keptChat.id })).some((memory) => memory.text === "The chart is folded."), true);
    const goneChat = await backend.invoke("start_chat", { user_id: "user-miguel", ai_id: "ai-mara" });
    await backend.invoke("save_memory", { draft: { chat_id: goneChat.id, persona_id: "ai-mara", text: "The tide is in." } });
    await backend.invoke("delete_chat", { id: goneChat.id, delete_memories: true });
    assert.equal((await backend.invoke("list_memories", { chat_id: goneChat.id })).some((memory) => memory.text === "The tide is in."), false);
    await assert.rejects(() => backend.invoke("delete_chat", { id: "missing", delete_memories: false }));
    await backend.invoke("set_last_chat", { id: started.id });
    await backend.invoke("set_device", { choice: "cpu" });
    await backend.invoke("save_settings", { settings: { theme: "ocean" } });
    await assert.rejects(() => backend.invoke("save_settings", { settings: { memory_instructions: "  " } }), /cannot be blank/);
    assert.match((await backend.invoke("get_settings")).memory_instructions, /present-tense/);
    await backend.invoke("remember_window", { width: 1280, height: 800 });
    await backend.invoke("install_runner", { id: "mock" });
    await backend.invoke("download_model", { id: "mock-chat" });
    assert.equal((await backend.invoke("search_models", { query: "tiny" }))[0].staff_pick, true);
    assert.equal((await backend.invoke("search_models", { query: "tiny", category: "image_generation" }))[0].repo, "example/tiny-image");
    assert.equal((await backend.invoke("search_models", { query: "tiny", category: "embedding" }))[0].repo, "example/tiny-embed");
    assert.equal((await backend.invoke("recommend_models", { category: "tools", sort: "downloads" }))[0].repo, "example/tiny-gguf");
    await backend.invoke("remember_columns", { columns: { chat_rail: 320 } });
    assert.equal((await backend.invoke("hub_model", { repo: "example/tiny-gguf" })).options.length, 2);
    await backend.invoke("attach_bytes", { name: "note.txt", data: [1] });
    await backend.invoke("transcribe", { path: "clip.wav" });
    await assert.rejects(() => backend.invoke("download_model", { id: "big" }));
    const pending = backend.invoke("download_model", { id: "smollm2-135m-instruct-q4" });
    await new Promise((resolve) => setTimeout(resolve, 30));
    assert.equal((await backend.invoke("download_status")).state, "running");
    assert.equal((await backend.invoke("list_downloads"))[0].state, "running");
    assert.equal((await backend.invoke("pause_download", { id: "smollm2-135m-instruct-q4" })).state, "paused");
    assert.equal((await backend.invoke("list_downloads"))[0].state, "paused");
    await assert.rejects(pending, /download paused/);
    const resumed = backend.invoke("resume_download", { id: "smollm2-135m-instruct-q4" });
    await new Promise((resolve) => setTimeout(resolve, 30));
    assert.equal((await backend.invoke("stop_download")).state, "stopped");
    await assert.rejects(resumed, /download stopped/);
    const again = backend.invoke("resume_download", { id: "smollm2-135m-instruct-q4" });
    await new Promise((resolve) => setTimeout(resolve, 30));
    assert.equal((await backend.invoke("cancel_download")).state, "cancelled");
    await assert.rejects(again, /download cancelled/);
    await assert.rejects(() => backend.invoke("pause_download"));
    await assert.rejects(() => backend.invoke("cancel_download"));
    await backend.invoke("delete_download", { id: "smollm2-135m-instruct-q4" });
    assert.equal((await backend.invoke("list_downloads")).length, 0);
    await backend.invoke("delete_installed_model", { id: "mock-chat" });
    await assert.rejects(() => backend.invoke("delete_installed_model", { id: "missing" }));
    const finished = createPreviewBackend();
    await finished.invoke("download_model", { id: "smollm2-135m-instruct-q4" });
    assert.equal((await finished.invoke("download_status")).state, "complete");
    assert.equal((await finished.invoke("list_downloads"))[0].state, "complete");
    const busy = finished.invoke("download_model", { id: "smollm2-135m-instruct-q4" });
    await assert.rejects(() => finished.invoke("download_model", { id: "smollm2-135m-instruct-q4" }), /already running/);
    await finished.invoke("cancel_download");
    await assert.rejects(busy, /download cancelled/);
    await assert.rejects(() => backend.invoke("install_runner", { id: "mlx" }));
    await assert.rejects(() => backend.invoke("send_chat_stream", { id: "missing", text: "Hi" }));
    await assert.rejects(() => backend.invoke("unknown"));
    const tauri = createBackend({ __TAURI__: { core: { invoke: async (cmd) => cmd } } });
    assert.equal(tauri.preview, false);
    assert.equal(await tauri.invoke("status"), "status");
    assert.equal(createBackend({}).preview, true);
    const echo = createBackend({ __TAURI__: { core: { invoke: async (_cmd, args) => args } } });
    assert.deepEqual(await echo.invoke("edit_message", { id: "c1", message_id: "m1", text: "Hi" }), { id: "c1", messageId: "m1", text: "Hi" });
    assert.deepEqual(tauriArgs({ draft: { chat_id: "c1" } }), { draft: { chat_id: "c1" } });
    assert.equal(tauriArgs(undefined), undefined);
  });

  test("desktop logging sends private replies only after opting in", async () => {
    const records = [];
    let privateLogs = false;
    const backend = createBackend({ __TAURI__: { core: { async invoke(command, args) {
      switch (command) {
        case "get_settings":
        case "save_settings":
          return { logging_enabled: true, log_disable_privacy: privateLogs };
        case "generate":
          return { text: "private reply" };
        case "provider_action":
          return { token: "provider-token" };
        case "log_desktop_reply":
          records.push(args);
          return;
        default:
          throw new Error("private failure");
      }
    } } } });

    await backend.invoke("get_settings");
    assert.deepEqual(await backend.invoke("generate"), { text: "private reply" });
    await assert.rejects(backend.invoke("send_chat"), /private failure/);
    assert.deepEqual(records, [{ command: "send_chat", success: false, detail: null }]);

    privateLogs = true;
    await backend.invoke("save_settings");
    await backend.invoke("generate");
    await backend.invoke("provider_action");
    await assert.rejects(backend.invoke("send_chat"), /private failure/);
    assert.deepEqual(records.slice(1), [
      { command: "generate", success: true, detail: { text: "private reply" } },
      { command: "send_chat", success: false, detail: "Error: private failure" },
    ]);

    privateLogs = false;
    await backend.invoke("save_settings");
    await backend.invoke("generate");
    assert.equal(records.length, 3);
  });
});

describe("icons", () => {
  test("draws named icons and uses the label as the accessible name", () => {
    assert.ok(iconNames().includes("edit"));
    assert.ok(iconNames().includes("branch"));
    for (const name of ["pause", "resume", "retry", "stop", "cancel", "delete", "open", "downloads", "search", "vision", "tools", "image-generation", "upload", "ram", "cpu", "gpu", "models"]) {
      assert.ok(iconNames().includes(name), name);
      assert.match(iconSvg(name), /<svg/);
    }
    assert.match(iconSvg("edit"), /<svg/);
    assert.equal(iconSvg("missing"), "");
    const button = {
      classList: { added: [], add(name) { this.added.push(name); } },
      attributes: {},
      setAttribute(name, value) { this.attributes[name] = value; },
      title: "",
      innerHTML: "",
    };
    setIconButton(button, "edit", "Editar");
    assert.equal(button.title, "Editar");
    assert.equal(button.attributes["aria-label"], "Editar");
    assert.match(button.innerHTML, /svg/);
    assert.equal(setIconButton(null, "edit", "Edit"), null);
    const html = renderedPage();
    assert.match(html, /id="send-chat"[^>]*aria-label="Send"/);
    assert.match(html, /id="rename-chat"[^>]*aria-label="Rename"/);
    assert.doesNotMatch(html, /id="rename-chat"[^>]*>Rename</);
    const css = readFileSync(join(root, "styles.css"), "utf8");
    assert.match(css, /\.icon-button/);
    assert.match(css, /stroke: currentColor/);
  });
});

describe("conversation settings", () => {
  test("chat overrides persona and persona overrides defaults", async () => {
    const resolved = resolveConversation(
      { conversation_style: "long", scene_descriptions: true, media_frequency: "sometimes" },
      { conversation_style: "short", scene_descriptions: false, media_frequency: "always" },
      { conversation_style: "long", media_frequency: "off" },
    );
    assert.equal(resolved.style, "long");
    assert.equal(resolved.scene_descriptions, false);
    assert.equal(resolved.media_frequency, "off");
    assert.equal(modelMediaAllowed("off", 0, 0), false);
    assert.equal(modelMediaAllowed("sometimes", 0, 2), true);
    assert.equal(modelMediaAllowed("sometimes", 1, 2), false);
    assert.equal(modelMediaAllowed("most", 1, 4), true);
    assert.equal(modelMediaAllowed("always", 3, 3), true);
    assert.equal(userAskedForImage("Mostra uma imagem"), true);
    assert.equal(takeImageRequest("Hi\nIMAGE: lantern").prompt, "lantern");
    assert.deepEqual(splitShortReplies(MOCK_SHORT_REPLY), ["Hey.", "You free?"]);
    assert.equal(videoOfferAllowed(true, false), false);
    assert.equal(visibleMessages([{ hidden: true }, { hidden: false }]).length, 1);
    assert.equal(stringsFor("pt-BR", "en-US").styleShort, "Mensagens curtas");
    assert.equal(stringsFor("en-US", "en-US").mediaMost, "Most of the time");
    assert.equal(stringsFor("en-US", "en-US").mediaLegal, undefined);
    assert.equal(stringsFor("pt-BR", "en-US").mediaLegal, undefined);
    assert.equal(stringsFor("en-US", "en-US").disclaimer, undefined);
    assert.match(readFileSync(join(root, "help", "en-US", "disclaimers.md"), "utf8"), /some deepfakes/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "disclaimers.md"), "utf8"), /inclusive certos deepfakes/);
    assert.match(readFileSync(join(root, "help", "en-US", "disclaimers.md"), "utf8"), /includes no AI model weights/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "disclaimers.md"), "utf8"), /não inclui pesos de modelos/);
    assert.equal(localeKeysMatch(), true);
    assert.ok(iconNames().includes("image"));
    assert.ok(iconNames().includes("reply"));
    const html = renderedPage();
    assert.match(html, /id="request-image"/);
    assert.match(html, /id="reply-chat"/);
    assert.doesNotMatch(html, /id="request-image"[^>]*>Show/);
    const backend = createPreviewBackend({ delayMs: 0 });
    await backend.invoke("save_chat_conversation", {
      id: "chat-harbor",
      conversation_style: "short",
      scene_descriptions: false,
      media_frequency: "off",
    });
    const phases = [];
    const first = await backend.invoke("send_chat_stream", {
      id: "chat-harbor",
      text: "Hello",
      onStatus: (phase) => phases.push(phase),
    });
    assert.equal(phases[0], "loading:0");
    assert.ok(phases.some((phase) => /^loading:[1-9]/.test(phase)));
    assert.ok(phases.includes("thinking"));
    assert.equal(phases.at(-1), "");
    assert.equal(first.messages.at(-2).text, "Hey.");
    assert.equal(first.messages.at(-1).text, "You free?");
    const again = [];
    const replied = await backend.invoke("send_chat_stream", {
      id: "chat-harbor",
      text: "Still here",
      onStatus: (phase) => again.push(phase),
    });
    assert.equal(again[0], "thinking");
    assert.equal(replied.messages.at(-1).role, "assistant");
    const pictured = await backend.invoke("request_chat_image", { id: "chat-harbor" });
    assert.equal(pictured.messages.at(-2).hidden, true);
    assert.equal(pictured.messages.at(-1).image_path, "mock-image.png");
    assert.equal(pictured.messages.at(-1).text, "");
    const accepted = await backend.invoke("accept_chat_image", {
      id: "chat-harbor",
      message_id: pictured.messages.at(-1).id,
    });
    assert.equal(accepted.messages.at(-1).image_accepted, true);
    await backend.invoke("save_settings", { settings: { media_frequency: "off" } });
    const asked = await backend.invoke("send_chat_stream", {
      id: "chat-harbor",
      text: "Show me a picture",
    });
    assert.equal(asked.messages.at(-1).media_source, "user");
    assert.ok(asked.messages.length >= 1);
    const resolvedChat = await backend.invoke("resolved_conversation", { id: "chat-harbor" });
    assert.equal(resolvedChat.style, "short");
  });
});

describe("memory panel", () => {
  test("keeps superseded memories visible and reads setup switches", async () => {
    const rows = memoryRows([
      { id: "m1", text: "Lantern", superseded_by: "m2", source_message_ids: ["msg-1"] },
      { id: "m2", text: "Wall lantern", pinned: true, scope: "persona" },
    ]);
    assert.equal(rows[0].superseded, true);
    assert.equal(memoryRows([{ id: "m3", text: "They were in the lantern room.", tense: "past" }])[0].tense, "past");
    assert.match(renderedPage(), /id="search-history"/);
    assert.equal(setupSwitches(null).summarization, false);
    assert.equal(setupSwitches({ summarization: true, compression_prompt: "Keep status." }).compressionPrompt, "Keep status.");
    assert.equal(memoryRows(null).length, 0);
    assert.equal(readableMemoryText("memory-1798401128263-51 | The spare key is in the tin."), "The spare key is in the tin.");
    assert.equal(readableMemoryText("past: How were you today? | current: I see you, Miguel."), "");
    const readable = readableMemoryList([
      { id: "m-past", text: "I see you, Miguel. How can I help you today?", tense: "past" },
      { id: "m-now", text: "memory-1 | I see you, Miguel. How can I help you today?", tense: "current" },
      { id: "m-fact", text: "The spare key is in the tin.", tense: "current" },
      { id: "m-junk", text: "memory-2 | memory-3", tense: "current" },
      { id: "m-old", text: "They were in the lantern room.", tense: "past", superseded_by: "m-fact" },
    ]);
    assert.deepEqual(readable.current.map((memory) => memory.text), [
      "I see you, Miguel. How can I help you today?",
      "The spare key is in the tin.",
    ]);
    assert.equal(readable.past.length, 0);
    const origins = memoryRows([
      { id: "u1", text: "User note", origin: "user" },
      { id: "p1", text: "Model note", user_edited: false },
    ]).map((memory) => memory.origin);
    assert.deepEqual(origins, ["user", "model"]);
    const tabHtml = renderedPage();
    assert.match(tabHtml, /id="view-memory"/);
    assert.match(tabHtml, /id="nav-memory"[^>]*data-view="memory"/);
    assert.doesNotMatch(tabHtml, /id="memory-tab-user"/);
    assert.doesNotMatch(tabHtml, /id="profile-keep-memory"/);
    assert.equal(profilesUsingBank([{ memory_bank_id: "bank-mara", name: "Mara" }], "bank-mara")[0].name, "Mara");
    assert.equal(bankUsageText([], "bank-mara", stringsFor("en-US", "en-US")), "No profile uses this bank.");
    assert.match(bankUsageText([{ memory_bank_id: "bank-mara", name: "Mara" }], "bank-mara", stringsFor("en-US", "en-US")), /Mara/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /\.nav \.nav-item/);
    assert.equal(stringsFor("pt-BR", "en-US").sceneOff, "Desligadas");
    const backend = createPreviewBackend({ delayMs: 0 });
    const listed = await backend.invoke("list_memories", { chat_id: "chat-harbor" });
    assert.deepEqual(memoryRows(listed).map((memory) => memory.origin).sort(), ["model", "user"]);
    await assert.rejects(() => backend.invoke("save_memory", {
      draft: { id: "mem-2", text: "rewrite" },
    }));
    await backend.invoke("delete_memory", { id: "mem-2" });
    const saved = await backend.invoke("save_memory", {
      draft: { chat_id: "chat-harbor", text: "Miguel prefers the wall." },
    });
    assert.equal(saved.origin, "user");
  });
});

describe("independent screens", () => {
  const html = renderedPage();
  const app = readFileSync(join(root, "app.js"), "utf8");
  const start = (name) => html.indexOf(`<section id="view-${name}"`);
  const markup = Object.fromEntries(SCREENS.map((name, index) => [
    name,
    html.slice(start(name), index + 1 < SCREENS.length ? start(SCREENS[index + 1]) : html.indexOf('id="status"')),
  ]));

  function fakePage() {
    const nodes = {};
    return (id) => {
      nodes[id] ??= {
        hidden: false,
        classes: new Set(),
        attributes: {},
        classList: { toggle: (name, on) => (on ? nodes[id].classes.add(name) : nodes[id].classes.delete(name)) },
        setAttribute: (name, value) => { nodes[id].attributes[name] = value; },
        removeAttribute: (name) => { delete nodes[id].attributes[name]; },
      };
      return nodes[id];
    };
  }

  test("each rail icon opens its screen and hides the other screens", () => {
    const find = fakePage();
    for (const name of [...SCREENS, "chats"]) {
      assert.equal(showScreen(find, name), true);
      assert.deepEqual(SCREENS.filter((screen) => !find(`view-${screen}`).hidden), [name]);
      assert.deepEqual(SCREENS.filter((screen) => find(`nav-${screen}`).classes.has("active")), [name]);
      assert.deepEqual(SCREENS.filter((screen) => find(`nav-${screen}`).attributes["aria-current"]), [name]);
    }
    assert.equal(showScreen(find, "toString"), false);
    assert.equal(find("view-chats").hidden, false);
    for (const name of SCREENS) assert.match(html, new RegExp(`id="nav-${name}"[^>]*data-view="${name}"`));
    assert.match(app, /addEventListener\("click", \(\) => showView\(button\.dataset\.view\)\)/);
  });

  test("a reload keeps the open screen and a fresh start opens Chats", () => {
    const values = {};
    const storage = { getItem: (key) => values[key] ?? null, setItem: (key, value) => { values[key] = value; } };
    assert.equal(readScreen(storage), "chats");
    storeScreen(storage, "models");
    assert.equal(readScreen(storage), "models");
    storeScreen(storage, "nope");
    assert.equal(readScreen(storage), "models");
    assert.equal(readScreen({ getItem: () => "nope" }), "chats");
    assert.equal(readScreen(null), "chats");
    assert.equal(isScreen("settings"), true);
  });

  test("the chat list and the character panel exist only on Chats", () => {
    for (const id of ["chat-rail", "chat-list", "character-panel", "memory-panel"]) {
      assert.ok(markup.chats.includes(`id="${id}"`), id);
      assert.equal(html.split(`id="${id}"`).length, 2, id);
    }
    const order = (name, ids) => ids.map((id) => markup[name].indexOf(`id="${id}"`));
    const columns = {
      chats: ["chat-rail", "messages", "character-panel"],
      profiles: ["profile-filters", "profile-list", "profile-main", "profile-details"],
      memory: ["bank-list", "memory-main", "bank-fact-list", "bank-summary-list"],
      models: ["models", "model-panel", "downloads-panel", "search-panel", "runners-panel", "hardware-panel", "setup-help"],
      settings: ["theme", "settings-style", "advanced-json", "save-settings", "settings-help"],
      help: ["help-nav", "help-topics", "help-article"],
    };
    for (const [name, ids] of Object.entries(columns)) {
      const found = order(name, ids);
      assert.ok(found.every((at) => at >= 0), name);
      assert.deepEqual(found, [...found].sort((a, b) => a - b), name);
    }
    assert.doesNotMatch(markup.models, /<aside(?![^>]*id="(?:model-rail|setup-help)")/);
    assert.doesNotMatch(markup.settings, /<aside(?![^>]*id="settings-help")/);
    assert.doesNotMatch(markup.settings, /id="help-view"/);
    assert.doesNotMatch(markup.settings, /settings-category-help/);
    assert.match(html, /id="nav-settings"[\s\S]*id="nav-help"/);
    for (const tool of MODEL_TOOLS) assert.ok(markup.models.includes(`id="open-${tool}"`), tool);
  });

  test("switching profile tabs shows the matching fields", () => {
    const find = fakePage();
    const tabs = Object.keys(PROFILE_TABS);
    const at = (id) => markup.profiles.indexOf(`id="${id}"`);
    const panel = (tab) => {
      const from = at(`profile-panel-${tab}`);
      const next = tabs.map((other) => at(`profile-panel-${other}`)).filter((other) => other > from);
      return markup.profiles.slice(from, Math.min(...next, at("profile-details")));
    };
    const fields = (text) => [...text.matchAll(/<(?:input|select|textarea) id="([^"]+)"/g)].map((match) => match[1]);
    assert.deepEqual(tabs, ["personality", "physical", "writing", "gallery", "memory", "options"]);
    for (const tab of [...tabs, "physical"]) {
      assert.equal(showProfileTab(find, tab), true);
      const open = tabs.filter((name) => !find(`profile-panel-${name}`).hidden);
      assert.deepEqual(open, [tab]);
      assert.deepEqual(open.flatMap((name) => fields(panel(name))), PROFILE_TABS[tab]);
      assert.deepEqual(tabs.filter((name) => find(`profile-tab-${name}`).attributes["aria-selected"] === "true"), [tab]);
      assert.deepEqual(tabs.filter((name) => find(`profile-tab-${name}`).tabIndex === 0), [tab]);
    }
    assert.equal(showProfileTab(find, "toString"), false);
    assert.equal(find("profile-panel-physical").hidden, false);
    assert.deepEqual(PROFILE_TABS.physical, [
      "profile-age", "profile-gender", "profile-height", "profile-weight", "profile-build", "profile-skin-tone",
      "profile-hair-color", "profile-hair-style", "profile-eye-color", "profile-face",
      "profile-ancestry", "profile-facial-hair", "profile-eyebrows", "profile-nose", "profile-lips", "profile-glasses", "profile-outfit",
      "profile-distinguishing", "profile-features",
    ]);
    for (const id of PROFILE_TABS.physical) assert.ok(at(`${id}-label`) > 0, id);
    assert.deepEqual([...PROFILE_TABS.personality].sort(), ["profile-description", "profile-limits", "profile-relationship", "profile-story", "profile-tone"]);
    assert.deepEqual([...PROFILE_TABS.writing].sort(), ["profile-examples", "profile-style"]);
    assert.deepEqual(PROFILE_TABS.gallery, ["gallery-upload-input", "gallery-prompt", "gallery-count"]);
    assert.deepEqual(PROFILE_TABS.options, ["profile-bank", "persona-style", "persona-scenes", "persona-media", "profile-art-style"]);
    assert.match(markup.profiles, /id="profile-tab-options"[^>]*aria-controls="profile-panel-options"[^>]*>Conversation</);
    assert.match(renderedPage(), /id="profile-tab-options"[^>]*data-i18n="tabConversation"/);
    assert.equal(stringsFor("en-US", "en-US").tabConversation, "Generation");
    assert.equal(stringsFor("pt-BR").tabConversation, "Geração");
    assert.ok(panel("options").includes('data-help-section="conversation-tab"'));
    for (const locale of ["en-US", "pt-BR"]) {
      assert.match(readFileSync(join(root, "help", locale, "profiles.md"), "utf8"), /\{#conversation-tab\}/);
    }
    for (const id of ["gallery-grid", "gallery-note", "gallery-base-note", "gallery-reference-grid", "gallery-upload", "gallery-upload-input", "gallery-generate-image", "gallery-generate-video", "gallery-video-rule"]) {
      assert.ok(panel("gallery").includes(`id="${id}"`), id);
    }
    for (const id of ["profile-name", "profile-kind"]) assert.ok(at(id) > 0 && at(id) < at("profile-tabs"), id);
    assert.match(app, /addEventListener\("click", \(\) => showProfileTab\(\$, tab\.dataset\.tab\)\)/);
  });

  test("profile controls have their own tab and the right column only shows text", () => {
    const at = (id) => markup.profiles.indexOf(`id="${id}"`);
    const personaOnly = ["persona-style", "persona-scenes", "persona-media"];
    assert.ok(at("profile-panel-options") > at("profile-panel-gallery") && at("profile-options") > at("profile-panel-options"));
    assert.match(app, /setText\("profile-options-note", .*t\(\)\.profileConversationNote : t\(\)\.profileConversationUserNote\)/);
    for (const id of ["profile-photo", "profile-form-avatar", "profile-avatar"]) {
      assert.ok(at(id) > at("profile-main") && at(id) < at("profile-name"), id);
    }
    assert.match(markup.profiles, /id="profile-photo"[^>]*aria-controls="profile-photo-manage"/);
    assert.match(markup.profiles, /id="profile-avatar-button"[^>]*aria-label="Upload photo"/);
    assert.doesNotMatch(markup.profiles.slice(at("profile-options"), at("persona-details")), /profile-avatar/);
    assert.ok(at("profile-bank") > at("profile-options") && at("profile-bank") < at("persona-details"));
    assert.match(markup.profiles, /id="profile-kind"/);
    assert.match(markup.profiles, /id="profile-filters"/);
    assert.match(markup.profiles, /data-kind="user"/);
    assert.match(markup.profiles, /data-kind="ai"/);
    assert.deepEqual(filterProfiles([{ kind: "user" }, { kind: "ai" }], "user").map((item) => item.kind), ["user"]);
    assert.deepEqual(filterProfiles([{ kind: "user" }, { kind: "ai" }], "ai").map((item) => item.kind), ["ai"]);
    assert.equal(filterProfiles([{ kind: "user" }, { kind: "ai" }], "all").length, 2);
    assert.equal(filterProfiles(null, "user").length, 0);
    assert.match(app, /profileFilter = chip\.dataset\.kind/);
    assert.match(app, /filterProfiles\(profiles, profileFilter\)/);
    assert.match(renderedPage(), /id="profile-filter-user"[^>]*data-i18n="userKind"/);
    assert.match(readFileSync(join(root, "help", "en-US", "profiles.md"), "utf8"), /All, Your persona or AI character/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "profiles.md"), "utf8"), /Todos, Sua persona ou Personagem de IA/);
    assert.match(app, /profile-kind"\)\.disabled/);
    assert.match(app, /profile-bank-row"\)\.hidden/);
    for (const id of personaOnly) assert.ok(at(id) > at("persona-details") && at(id) < at("profile-details"), id);
    assert.match(app, /set_profile_bank/);
    assert.match(app, /\$\("profile-bank"\)/);
    assert.doesNotMatch(markup.profiles.slice(at("profile-details")), /<(?:input|select|textarea|button)\b/);
    for (const id of ["profile-portrait", "profile-summary-name", "profile-summary-kind", "profile-summary"]) {
      assert.ok(at(id) > at("profile-details"), id);
    }
    const draft = app.slice(app.indexOf("function profileDraft()"), app.indexOf("function fillSetupForm("));
    for (const id of personaOnly) assert.ok(draft.includes(`$("${id}")`), id);
    assert.match(draft, /PHYSICAL_FIELDS\.map/);
    assert.match(app, /invoke\("save_profile", \{ draft: profileDraft\(\) \}\)/);
  });

  // app.js needs a real page to run, so this checks the source of the handlers.
  test("choosing an avatar and saving a profile both store the avatar", () => {
    const between = (from, to) => {
      const start = app.indexOf(from);
      assert.ok(start >= 0, from);
      return app.slice(start, app.indexOf(to, start));
    };
    const store = between("async function saveAvatar(", "\n}\n");
    assert.match(store, /attachSelected\("profile-avatar"\)/);
    assert.match(store, /invoke\("set_profile_avatar", \{ profile_id: profileId, path: attached\.path \}\)/);

    assert.match(app, /\$\("profile-avatar"\)\.addEventListener\("change", \(\) => changeAvatar\(\)\)/);
    const change = between("async function changeAvatar(", "\n}\n");
    assert.match(change, /if \(!selectedProfileId\) return;[\s\S]*saveAvatar\(selectedProfileId\)[\s\S]*refreshLibrary\(\)/);
    assert.match(change, /catch \(err\) \{\s*setStatus\(String\(err\)\)/);

    const save = between('$("save-profile").addEventListener', "\n  });\n");
    assert.match(save, /invoke\("save_profile"[\s\S]*saveAvatar\(profile\.id\)[\s\S]*selectProfile\(profile\)[\s\S]*refreshLibrary\(\)/);
    assert.match(between("function profileDraft()", "\n}\n"), /avatar_path: saved \? saved\.avatar_path : null/);
  });

  test("an avatar replaces the initials only after its image loads", () => {
    const fakeImage = (cached = false) => ({
      hidden: true,
      attributes: {},
      complete: cached,
      naturalWidth: cached ? 64 : 0,
      getAttribute(name) { return this.attributes[name] ?? null; },
      removeAttribute(name) { delete this.attributes[name]; },
      set src(value) { this.attributes.src = value; },
    });
    const image = fakeImage();
    const fallback = { hidden: false };
    const shown = () => [image.hidden, fallback.hidden];

    showAvatar(image, fallback, "");
    assert.deepEqual(shown(), [true, false]);
    showAvatar(image, fallback, "mara.png");
    assert.equal(image.getAttribute("src"), "mara.png");
    assert.deepEqual(shown(), [true, false]);
    image.onload();
    assert.deepEqual(shown(), [false, true]);
    showAvatar(image, fallback, "mara.png");
    assert.deepEqual(shown(), [false, true]);
    showAvatar(image, fallback, "missing.png");
    assert.deepEqual(shown(), [true, false]);
    image.onerror();
    assert.deepEqual(shown(), [true, false]);
    image.onload();
    showAvatar(image, fallback, "");
    assert.equal(image.getAttribute("src"), null);
    assert.deepEqual(shown(), [true, false]);

    const cached = fakeImage(true);
    showAvatar(cached, fallback, "mara.png");
    assert.deepEqual([cached.hidden, fallback.hidden], [false, true]);
  });

  // app.js needs a real page to run, so this checks that each place passes avatar_path on.
  test("the character panel, profile list, chat list and conversation header use the saved avatar", () => {
    const body = (name) => {
      const from = app.indexOf(`function ${name}(`);
      assert.ok(from >= 0, name);
      const end = app.slice(from).search(/\r?\n\}\r?\n/);
      return app.slice(from, end < 0 ? app.length : from + end);
    };
    assert.match(markup.chats, /<div id="character-avatar" class="avatar"[^>]*>[^<]*<\/div>\s*<img id="character-avatar-image" class="avatar" alt="" hidden[^>]*\/>/);
    const character = body("renderCharacter");
    assert.match(character, /setText\("character-avatar", initials\(profile\.name\)\)/);
    assert.match(character, /showAvatar\(\$\("character-avatar-image"\), \$\("character-avatar"\), avatarSrc\(profile\.avatar_path\)\)/);
    assert.match(body("renderProfileScreen"), /row\.prepend\(\.\.\.profileAvatarNodes\(item\)\)/);
    const row = body("profileAvatarNodes");
    assert.match(row, /avatarNode\(initials\(profile\.name\)\)/);
    assert.match(row, /showAvatar\(image, fallback, avatarSrc\(profile\.avatar_path\)\)/);
    const chatList = body("renderChatList");
    assert.match(chatList, /const \{ ai \} = chatProfiles\(chat, profiles\)/);
    assert.match(chatList, /\.\.\.\(members\.length > 1 \? \[group\] : ai \? profileAvatarNodes\(ai\) : \[avatarNode\(row\.initials\)\]\)/);
    assert.match(markup.chats, /<div id="conversation-avatar" class="avatar small"[^>]*><\/div>\s*<img id="conversation-avatar-image" class="avatar small" alt="" hidden[^>]*\/>/);
    const header = body("renderConversationHeader");
    assert.match(header, /const \{ ai \} = chatProfiles\(chat, profiles\)/);
    assert.match(header, /setText\("conversation-avatar", title\.initials\)/);
    assert.match(header, /showAvatar\(image, \$\("conversation-avatar"\), avatarSrc\(ai && ai\.avatar_path\)\)/);
    assert.match(header, /\$\("conversation-avatar"\)\.hidden = !title\.initials \|\| !image\.hidden/);
  });

  test("empty native chats use their creation date until a message arrives", () => {
    const now = new Date(2026, 8, 12, 12).getTime();
    const chat = { id: `chat-${now}-3`, messages: [] };
    assert.deepEqual(chatRecency(chat, now), { time: now, heading: "chatToday" });
    assert.equal(chatRecency(chat, now + 86400000).heading, "chatYesterday");
    assert.equal(chatRecency({ ...chat, id: "legacy" }, now).heading, "chatEarlier");
    chat.messages.push({ created_at: now + 1000, role: "user", text: "Hello" });
    assert.equal(chatRecency(chat, now).time, now + 1000);
  });

  test("only the new profile button fills random traits", () => {
    assert.equal(app.split("randomTraits(").length, 2);
    assert.match(app, /\$\("new-profile"\)\.addEventListener\("click", \(\) => \{\s*selectProfile\(null, randomTraits\(locale\(\)\)\);/);
  });

  test("arrow keys move between profile tabs", () => {
    assert.equal(nextProfileTab("physical", "ArrowRight"), "writing");
    assert.equal(nextProfileTab("writing", "ArrowRight"), "gallery");
    assert.equal(nextProfileTab("gallery", "ArrowRight"), "memory");
    assert.equal(nextProfileTab("options", "ArrowRight"), "personality");
    assert.equal(nextProfileTab("physical", "ArrowLeft"), "personality");
    assert.equal(nextProfileTab("personality", "Home"), "personality");
    assert.equal(nextProfileTab("physical", "End"), "options");
    assert.equal(nextProfileTab("physical", "a"), null);
    assert.equal(nextProfileTab("nope", "End"), null);
  });

  test("profile tab labels exist in both languages", () => {
    const labels = (language) => [stringsFor(language, language)].flatMap((copy) => [copy.tabPhysical, copy.tabPersonality, copy.tabWriting, copy.tabGallery]);
    assert.deepEqual(labels("en-US"), ["Appearance", "Character", "Voice", "Gallery"]);
    assert.deepEqual(labels("pt-BR"), ["Aparência", "Personagem", "Voz", "Galeria"]);
  });

  test("switching settings categories shows the matching groups", () => {
    const find = fakePage();
    const groups = Object.keys(SETTINGS_CATEGORIES);
    const shown = () => groups.filter((name) => !find(`settings-group-${name}`).hidden);
    const current = () => Object.keys(SETTINGS_CATEGORIES).filter((name) => find(`settings-category-${name}`).attributes["aria-current"]);
    Object.keys(SETTINGS_CATEGORIES).forEach((name) => { find(`settings-category-${name}`).textContent = `Label ${name}`; });
    assert.doesNotMatch(markup.settings, /settings-category-all/);
    assert.match(markup.settings, /id="settings-category-search" class="rail-link active"[^>]*aria-current="true"/);
    for (const [name, expected] of Object.entries(SETTINGS_CATEGORIES)) {
      if (name === "responses") continue;
      assert.deepEqual(expected, name === "conversation" ? ["conversation", "responses"] : [name]);
      assert.equal(showSettingsCategory(find, name), true);
      assert.deepEqual(shown(), expected);
      assert.deepEqual(current(), [name]);
      assert.equal(find("settings-title").textContent, `Label ${name}`);
      assert.deepEqual(Object.keys(SETTINGS_CATEGORIES).filter((other) => find(`settings-category-${other}`).classes.has("active")), [name]);
      assert.match(markup.settings, new RegExp(`id="settings-category-${name}"[^>]*data-category="${name}"`));
    }
    assert.equal(showSettingsCategory(find, "toString"), false);
    assert.equal(showSettingsCategory(find, "all"), false);
    assert.deepEqual(shown(), ["advanced"]);

    const at = (id) => markup.settings.indexOf(`id="${id}"`);
    const fields = {
      search: ["web-search-switch", "duckduckgo-search-switch", "brave-search-switch", "brave-api-key"],
      appearance: ["theme", "ui-spacing", "toast-position", "language"],
      conversation: ["settings-style", "settings-scenes", "settings-media", "settings-art-style"],
      responses: ["response-settings", "response-settings-error"],
      model: ["default-context", "default-temperature", "default-tokens"],
      memory: ["memory-instructions"],
      network: ["network-switch", "network-panel"],
      mcp: ["mcp-switch", "mcp-details", "mcp-url", "mcp-header", "mcp-client", "mcp-setup"],
      safety: ["block-minor-profiles", "block-minor-images", "block-uncertain"],
      advanced: ["advanced-json", "advanced-error", "format-settings"],
    };
    groups.forEach((name, index) => {
      const end = index + 1 < groups.length ? at(`settings-group-${groups[index + 1]}`) : markup.settings.indexOf("<footer");
      for (const id of fields[name]) assert.ok(at(id) > at(`settings-group-${name}`) && at(id) < end, id);
    });
    assert.ok(at("save-settings") > markup.settings.indexOf("<footer"));
    assert.doesNotMatch(markup.settings, /id="disclaimer"/);
    assert.doesNotMatch(markup.settings, /id="settings-media-legal"/);
    assert.match(app, /showSettingsCategory\(\$, button\.dataset\.category\)/);
    assert.doesNotMatch(app, /applyHelpMode/);
    assert.equal(EXPLAINED_SETTINGS.memory.section, "memory-instructions");
    assert.match(markup.settings, /id="memory-instructions-heading" class="visually-hidden"/);
    assert.deepEqual([stringsFor("en-US").categoryMemoryInstructions, stringsFor("pt-BR").categoryMemoryInstructions], ["Memory instructions", "Instruções de memória"]);
    assert.deepEqual([stringsFor("en-US").categorySafety, stringsFor("pt-BR").categorySafety], ["Safety", "Segurança"]);
    assert.deepEqual([stringsFor("en-US").categoryAdvanced, stringsFor("pt-BR").categoryAdvanced], ["Advanced", "Avançado"]);
  });

  test("each settings page explains its settings in both languages", async () => {
    const find = fakePage();
    assert.deepEqual(Object.keys(EXPLAINED_SETTINGS), Object.keys(SETTINGS_CATEGORIES));
    translateSettings(find, "en-US");
    assert.equal(find("settings-group-search").hidden, false);
    assert.equal(find("settings-group-advanced").hidden, true);
    for (const language of HELP_LANGUAGES) {
      const helpIds = helpHeadings(readFileSync(join(root, "help", language, "settings.md"), "utf8")).map((heading) => heading.id);
      const text = SETTINGS_HELP_COPY[language];
      translateSettings(find, language, "appearance");
      assert.equal(find("settings-group-appearance").hidden, false);
      assert.equal(find("settings-help-heading").textContent, text.title);
      assert.equal(find("settings-help-splitter").attributes["aria-label"], text.resize);
      for (const name of Object.keys(EXPLAINED_SETTINGS)) {
        showSettingsCategory(find, name);
        const { section, intro, entries } = settingsHelp(language, name === "responses" ? "conversation" : name);
        assert.ok(helpIds.includes(section), section);
        assert.equal(find("settings-page-help").attributes["data-help-section"], section);
        assert.equal(find("settings-help-link").attributes["data-help-section"], entries[0].section);
        assert.ok(entries.length > 1, name);
        const list = find("settings-help-list").innerHTML;
        assert.ok(list.includes(escapeHtml(intro)), name);
        for (const entry of entries) {
          assert.ok(entry.label && entry.text, `${language} ${name}`);
          assert.ok(helpIds.includes(entry.section), entry.section);
          assert.ok(list.includes(escapeHtml(entry.label)) && list.includes(escapeHtml(entry.text)), entry.label);
        }
      }
      for (const [name, controls] of Object.entries({ search: 4, appearance: 2, conversation: 4, model: 5, memory: 1 })) {
        assert.equal(settingsHelp(language, name).entries.length, controls + 1, name);
      }
    }
    assert.equal(EXPLAINED_SETTINGS.network, undefined);
    assert.notEqual(settingsHelp("pt-BR", "appearance").entries[0].text, settingsHelp("en-US", "appearance").entries[0].text);
    revealSettingsGroup(find, "responses");
    assert.equal(find("settings-help-link").attributes["data-help-section"], "conversation");
    assert.match(app, /translateSettings\(\$, locale\(\), currentCategory\?\.dataset\.category\)/);
    assert.match(markup.settings, /data-split="settings_panel" data-invert="true"/);
    assert.match(markup.settings, /id="settings-help-link" class="icon-button quiet help-link"/);
    assert.equal(columnSizes().settings_panel, 320);
    assert.equal(parseAdvancedSettings('{"settings_panel": 400}').settings_panel, 400);
    const backend = createPreviewBackend({ delayMs: 0 });
    const saved = await backend.invoke("remember_columns", { columns: { ...columnSizes(), settings_panel: 410 } });
    assert.equal(saved.settings_panel, 410);
  });

  test("a failed settings save opens the group that shows the error", () => {
    const find = fakePage();
    showSettingsCategory(find, "appearance");
    assert.equal(revealSettingsGroup(find, "advanced"), true);
    assert.equal(find("settings-group-advanced").hidden, false);
    assert.equal(find("settings-group-appearance").hidden, true);
    assert.equal(find("settings-category-advanced").attributes["aria-current"], "true");
    revealSettingsGroup(find, "advanced");
    assert.equal(find("settings-category-advanced").attributes["aria-current"], "true");
    assert.equal(revealSettingsGroup(find, "all"), false);
    assert.match(readFileSync(join(root, "settings-draft.js"), "utf8"), /art_style: get\("settings-art-style"\)\.value\.trim\(\) \|\| "photorealistic"/);
    assert.match(app, /art_style: \$\("profile-art-style"\)\.value/);
    const save = app.slice(app.indexOf('$("save-settings").addEventListener'), app.indexOf('$("enable-mocks").addEventListener'));
    assert.match(save, /revealSettingsGroup\(\$, String\(err\.message \|\| err\) === t\(\)\.memoryInstructionsBlank \? "memory" : "advanced"\)/);
  });

  test("file pickers keep their input and use translated text", () => {
    const allInputs = [...html.matchAll(/<input id="([^"]+)"([^>]*type="file"[^>]*)>/g)];
    assert.deepEqual(allInputs.map((match) => match[1]), ["profile-avatar", "gallery-upload-input"]);
    assert.match(html, /id="gallery-upload"[^>]*aria-label="Add media"/);
    for (const [, id, attributes] of allInputs) {
      assert.match(attributes, / hidden /);
      assert.ok(app.includes(`"${id}"`), id);
    }
    assert.match(html, /<button id="profile-avatar-button"[^>]*aria-describedby="profile-avatar-name"/);
    assert.match(html, /id="profile-avatar-name"[^>]*>No file chosen</);
    assert.equal(stringsFor("pt-BR").noFile, "Nenhum arquivo escolhido");
    assert.equal(stringsFor("en-US").managePhoto, "Manage photo");
    assert.equal(stringsFor("pt-BR").uploadPhoto, "Enviar foto");
    assert.match(app, /profile-photo-manage/);
    assert.match(app, /showAvatar\(\$\("profile-form-avatar"\)/);
  });

  test("the language menu shows a choice for every saved value", () => {
    assert.equal(languageChoice("auto"), "system");
    assert.equal(languageChoice("system"), "system");
    assert.equal(languageChoice(undefined), "system");
    assert.equal(languageChoice("pt-BR"), "pt-BR");
    assert.equal(languageChoice("en-US"), "en-US");
  });
});

describe("profile traits", () => {
  const copy = stringsFor("en-US", "en-US");
  const keys = TRAITS.map((trait) => trait.key);

  test("random defaults are plausible adults in both languages", () => {
    const shape = (language) => Object.entries(TRAIT_CHOICES[language]).map(([key, list]) => [key, list.length]);
    assert.deepEqual(shape("en-US"), shape("pt-BR"));
    for (const language of ["en-US", "pt-BR"]) {
      for (const roll of [0, 0.25, 0.5, 0.75, 0.999999]) {
        const traits = randomTraits(language, () => roll);
        assert.deepEqual(Object.keys(traits).sort(), [...keys].sort());
        for (const [key, list] of Object.entries(TRAIT_CHOICES[language])) assert.ok(list.includes(traits[key]), key);
        assert.ok(Number(traits.age) >= 21 && Number(traits.age) <= 65);
        const [height, weight] = [parseInt(traits.height, 10), parseInt(traits.weight, 10)];
        assert.ok(height >= 150 && height <= 195);
        const bodyMass = weight / (height / 100) ** 2;
        assert.ok(bodyMass > 18 && bodyMass < 31);
      }
    }
    assert.deepEqual(Object.keys(randomTraits("en-US")).sort(), [...keys].sort());
    assert.ok(TRAIT_CHOICES["en-US"].gender.includes(randomTraits("unknown").gender));
  });

  test("labels every physical field in both languages", () => {
    for (const language of ["en-US", "pt-BR"]) {
      for (const { label } of PHYSICAL_FIELDS) assert.ok(stringsFor(language)[label], label);
    }
    assert.equal(copy.features, "Extra");
    assert.equal(stringsFor("pt-BR").features, "Informações extras");
    assert.deepEqual([copy.profileSummary, stringsFor("pt-BR").profileSummary], ["Summary", "Resumo"]);
  });

  test("the summary lists filled values and skips empty ones", () => {
    const profile = {
      kind: "ai",
      age: "34",
      hair_color: " Black ",
      face: "  ",
      physical_features: "Silver ring",
      model_setup_id: "s1",
      conversation_style: "short",
      scene_descriptions: false,
      media_frequency: "most",
    };
    const setups = [{ id: "s1", name: "Harbor" }];
    const rows = (value, strings = copy) => summaryFacts(value, setups, strings).map((fact) => [fact.label, fact.value]);
    const physical = [["Age", "34"], ["Hair color", "Black"], ["Extra", "Silver ring"]];
    assert.deepEqual(rows(profile), [
      ...physical,
      ["Model setup", "Harbor"],
      ["Conversation style", "Short messages"],
      ["Scene descriptions", "Off"],
      ["Media sending", "Most of the time"],
    ]);
    assert.deepEqual(rows({ ...profile, kind: "user" }), physical);
    const written = {
      description: " Keeps the lighthouse. ",
      tone: "Warm",
      story: "Arrived at dusk.",
      limits: "No spoilers",
      speaking_style: "Short sentences",
      example_lines: "Hello there.",
    };
    const writtenRows = [
      ["Description", "Keeps the lighthouse."],
      ["Tone", "Warm"],
      ["Backstory and motivation", "Arrived at dusk."],
      ["Behavior and boundaries", "No spoilers"],
      ["Speaking style", "Short sentences"],
      ["Example lines", "Hello there."],
    ];
    assert.deepEqual(rows({ ...profile, ...written, kind: "user" }), [...physical, ...writtenRows]);
    assert.deepEqual(rows({ ...profile, ...written }), [
      ...physical,
      ...writtenRows,
      ["Model setup", "Harbor"],
      ["Conversation style", "Short messages"],
      ["Scene descriptions", "Off"],
      ["Media sending", "Most of the time"],
    ]);
    assert.deepEqual(rows({ kind: "ai", model_setup_id: "gone", conversation_style: null, scene_descriptions: null }), []);
    assert.deepEqual(rows({ kind: "ai", scene_descriptions: true }, stringsFor("pt-BR")), [["Descrições de cena", "Ligadas"]]);
    assert.deepEqual(summaryFacts(null, null, copy), []);
  });

  test("the character panel shows the filled traits and Extra", () => {
    const facts = characterFacts({ tone: "Warm", eye_color: "Green", physical_features: "Dark hair" }, copy);
    assert.deepEqual(facts.map((fact) => [fact.label, fact.value]), [["Tone", "Warm"], ["Eye color", "Green"], ["Extra", "Dark hair"]]);
  });

  test("the preview backend saves and copies every trait", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const traits = randomTraits("en-US");
    const pick = (profile) => Object.fromEntries(keys.map((key) => [key, profile[key]]));
    const saved = await backend.invoke("save_profile", { draft: { kind: "ai", name: "Nia", ...traits, physical_features: "Ring" } });
    assert.deepEqual(pick(saved), pick(traits));
    assert.equal(saved.physical_features, "Ring");
    assert.deepEqual(pick(await backend.invoke("copy_profile", { id: saved.id })), pick(traits));
  });
});

describe("profile gallery", () => {
  const copy = stringsFor("en-US", "en-US");
  const chatImage = { id: "g1", path: "boat.png", kind: "image", prompt: "a boat at dusk", chat_id: "c1", chat_name: "Harbor" };
  const ownImage = { id: "g2", path: "portrait.png", kind: "image", prompt: "", chat_id: null, chat_name: null };
  const chats = [{ id: "c1", name: "Night harbor", messages: [{ image_path: "boat.png", image_accepted: true }] }];

  test("shows the prompt and the chat name only while the chat exists", () => {
    const rows = (record, list) => galleryFacts(record, list, copy).map((fact) => [fact.label, fact.value]);
    assert.deepEqual(rows(chatImage, chats), [["Prompt", "a boat at dusk"], ["Chat name", "Night harbor"]]);
    assert.deepEqual(rows(chatImage, []), [["Prompt", "a boat at dusk"]]);
    assert.deepEqual(rows(ownImage, chats), [["Prompt", copy.galleryNoPrompt]]);
    assert.deepEqual(rows(null, chats), []);
    assert.equal(galleryRecord([chatImage, ownImage], "g2"), ownImage);
    assert.equal(galleryRecord([chatImage], "gone"), null);
    assert.equal(galleryRecord(null, "g1"), null);
    assert.equal(galleryLabel(chatImage, copy), "a boat at dusk");
    assert.equal(galleryLabel(ownImage, copy), "Image");
    assert.equal(galleryLabel({ kind: "video", prompt: "" }, stringsFor("pt-BR")), "Vídeo");
    assert.equal(galleryLabel({ kind: "audio", prompt: "" }, copy), "Audio");
    assert.equal(galleryLabel({ kind: "file", prompt: "" }, stringsFor("pt-BR")), "Arquivo");
    assert.deepEqual(galleryMediaSpec({ kind: "image" }), { tag: "img", controls: false });
    assert.deepEqual(galleryMediaSpec({ kind: "video" }), { tag: "video", controls: true });
    assert.deepEqual(galleryMediaSpec({ kind: "audio" }), { tag: "audio", controls: true });
    assert.deepEqual(galleryMediaSpec({ kind: "file" }), { tag: "a", controls: false });
  });

  test("lists the model and every setting that generated an image", async () => {
    const facts = galleryFacts(chatImage, chats, copy);
    const none = galleryDetails(facts, chatImage, undefined, copy);
    assert.deepEqual(none.map((section) => section.title), ["", "Generation"]);
    assert.equal(none[1].note, copy.imageDetailsNone);
    assert.equal(galleryDetails([], chatImage, null, copy).length, 1);
    const generation = {
      model_id: "painter", model_name: "Painter", runner: "sd.cpp 1", device: "gpu", remote: true, machine: "Studio",
      prompt: "final", settings: [
        { key: "template.age", value: "" }, { key: "sampler", value: "euler" }, { key: "art_style", value: "ink" },
        { key: "steps", value: "8" }, { key: "seed", value: "-1" }, { key: "adapt", value: "true" },
        { key: "templates", value: "edited" }, { key: "clip_skip", value: "2" }, { key: "eta" },
      ],
    };
    const rows = (section) => section.facts.map((fact) => [fact.label, fact.value]);
    const [, made, settings] = galleryDetails(facts, chatImage, generation, copy);
    assert.deepEqual(rows(made), [
      ["Model", "Painter"], ["Generated on", "Studio"], ["Model ID", "painter"], ["Runner", "sd.cpp 1"],
      ["Device", "GPU"], ["Prompt sent to the model", "final"],
    ]);
    assert.deepEqual(rows(settings).slice(0, 2), [["Steps", "8"], ["Seed", "Random"]]);
    assert.deepEqual(rows(settings).at(-1), ["Prompt template: age", "(empty)"]);
    assert.ok(rows(settings).some(([label, value]) => label === "clip_skip" && value === "2"));
    const local = galleryDetails([], chatImage, { model_id: "m", device: "tpu", prompt: chatImage.prompt }, copy);
    assert.deepEqual(local.map(rows), [[["Model", "m"], ["Generated on", "This computer"], ["Device", "tpu"]]]);
    const other = galleryDetails([], chatImage, { model_id: "m", remote: true, device: "cpu", settings: [{ key: "adapt", value: "false" }, { key: "templates", value: "default" }] }, stringsFor("pt-BR"));
    assert.equal(other[0].facts[1].value, "Outro computador");
    assert.deepEqual(other[1].facts.map((fact) => fact.value), ["Desativado", "Padrão"]);
    const backend = createPreviewBackend();
    const profile = await backend.invoke("save_profile", { draft: { kind: "ai", name: "Mara" } });
    const image = await backend.invoke("generate_gallery_image", { profile_id: profile.id, user_prompt: "a boat" });
    assert.equal(image.generation.model_name, "Mock Image");
  });

  test("shows the media format of each gallery item", () => {
    const format = (path) => galleryFormat({ path });
    assert.equal(format("/home/outputs/image-1.png"), "PNG");
    assert.equal(format("C:\\Users\\me\\gallery-2.jpg"), "JPEG");
    assert.equal(format("clip.webp"), "WEBP");
    assert.equal(format("voice.wav"), "WAV");
    assert.equal(format("data:image/png;base64,AAAA"), "PNG");
    assert.equal(format("data:image/x-webp,AAAA"), "WEBP");
    assert.equal(format("data:image/svg+xml;base64,AAAA"), "SVG");
    assert.equal(format("/home/folder.v2/plain"), "");
    assert.equal(galleryFormat({}), "");
    assert.equal(galleryFormat(null), "");
    assert.equal(copy.galleryFormat, "Format: {format}");
    assert.equal(stringsFor("pt-BR").galleryFormat, "Formato: {format}");
    const app = readFileSync(join(root, "app.js"), "utf8");
    assert.match(app, /galleryFormat\(record\)/);
    assert.match(app, /badge\.className = "gallery-format"/);
    assert.match(readFileSync(join(root, "help", "en-US", "gallery.md"), "utf8"), /format of the stored file, such as PNG/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "gallery.md"), "utf8"), /formato do arquivo salvo, como PNG/);
  });

  test("explains an empty gallery and an unsaved profile in both languages", () => {
    assert.equal(galleryNote(null, [], copy), "Save this profile to use its gallery.");
    assert.equal(galleryNote("p1", [], copy), "No images for this profile yet.");
    assert.equal(galleryNote("p1", null, stringsFor("pt-BR")), "Ainda não há imagens deste perfil.");
    assert.equal(galleryNote("p1", [chatImage], copy), "");
  });

  test("resolves the art style for generated images", () => {
    assert.equal(resolvedArtStyle({ art_style: "" }, { art_style: "photorealistic" }), "photorealistic");
    assert.equal(resolvedArtStyle({ art_style: "ink drawing" }, { art_style: "photorealistic" }), "ink drawing");
    assert.equal(resolvedArtStyle({}, {}), "photorealistic");
    assert.equal(withArtStyle("on the pier", "photorealistic"), "Art style: photorealistic\nPhotorealistic photograph, natural skin, real fabric, camera photo, DSLR, 35mm, unedited photo.\non the pier");
    assert.equal(withArtStyle("Art style: photorealistic\nPhotorealistic photograph, natural skin, real fabric, camera photo, DSLR, 35mm, unedited photo.\non the pier", "photorealistic"), "Art style: photorealistic\nPhotorealistic photograph, natural skin, real fabric, camera photo, DSLR, 35mm, unedited photo.\non the pier");
    assert.equal(withArtStyle("on the pier", "ink drawing"), "Art style: ink drawing\non the pier");
  });

  // app.js needs a real page to run, so this checks the source of the handler.
  test("generates from the saved reference photos", () => {
    const app = readFileSync(join(root, "app.js"), "utf8");
    const start = app.indexOf("async function generateGalleryImage(");
    const end = app.slice(start).search(/\r?\n\}\r?\n/);
    const body = app.slice(start, end < 0 ? app.length : start + end);
    assert.match(body, /await referenceSaves;/);
    assert.match(body, /\sprompt: request,/);
    assert.doesNotMatch(body, /image_path:/);
    assert.doesNotMatch(body, /setStatus/);
    assert.match(app, /set_gallery_references/);
  });

  test("video stays unavailable even for an accepted image", () => {
    assert.equal(galleryAccepted(chatImage, chats), true);
    assert.equal(galleryAccepted(chatImage, []), false);
    assert.equal(galleryAccepted(ownImage, chats), false);
    assert.equal(galleryAccepted(null, chats), false);
    assert.equal(videoOfferAllowed(galleryAccepted(chatImage, chats), true), true);
    assert.equal(VIDEO_GENERATION_AVAILABLE, false);
    assert.equal(videoOfferAllowed(galleryAccepted(chatImage, chats), VIDEO_GENERATION_AVAILABLE), false);
    const html = renderedPage();
    assert.match(html, /id="gallery-generate-video"[^>]*aria-describedby="gallery-video-rule"[^>]*disabled/);
    assert.match(renderedPage(), /id="gallery-video-rule"[^>]*data-i18n="videoRule"/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /delete_gallery_item/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /deleteGalleryQuestion/);
    assert.doesNotMatch(readFileSync(join(root, "app.js"), "utf8"), /gallery-base-check/);
    assert.match(copy.galleryBaseNote, /Drag images from All media into Reference/);
    assert.match(stringsFor("pt-BR").galleryBaseNote, /Arraste imagens de Todas as mídias para Referência/);
    assert.match(readFileSync(join(root, "help/en-US/gallery.md"), "utf8"), /from All media into Reference/);
    assert.match(readFileSync(join(root, "help/pt-BR/gallery.md"), "utf8"), /de Todas as mídias para Referência/);
    assert.match(readFileSync(join(root, "help/en-US/gallery.md"), "utf8"), /asks for confirmation/);
    assert.match(readFileSync(join(root, "help/pt-BR/gallery.md"), "utf8"), /pede confirmação/);
    assert.match(readFileSync(join(root, "help/en-US/gallery.md"), "utf8"), /modal in the center of the screen/);
    assert.match(readFileSync(join(root, "help/pt-BR/gallery.md"), "utf8"), /modal no centro da tela/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /memoryEmbedNotice/);
    assert.match(readFileSync(join(root, "help/en-US/memory.md"), "utf8"), /multilingual-e5-small/);
    assert.match(readFileSync(join(root, "help/pt-BR/memory.md"), "utf8"), /multilingual-e5-small/);
    assert.match(readFileSync(join(root, "help/en-US/search.md"), "utf8"), /multilingual-e5-small/);
    assert.match(readFileSync(join(root, "help/pt-BR/search.md"), "utf8"), /multilingual-e5-small/);
    assert.equal(copy.memoryEmbedNotice, "Memory search will download multilingual-e5-small.");
    assert.equal(stringsFor("pt-BR").memoryEmbedNotice, "A busca de memória vai baixar multilingual-e5-small.");
    assert.doesNotMatch(renderedPage(), /id="gallery-selected"/);
    assert.match(renderedPage(), /id="chat-media-viewer"/);
    assert.doesNotMatch(renderedPage(), /id="app-modal-media"/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /openGalleryPreview/);
    assert.doesNotMatch(readFileSync(join(root, "app.js"), "utf8"), /delete-gallery-\$\{record\.id\}/);
  });

  test("the preview backend records chat images on both profiles and generates new ones", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const list = (profileId) => backend.invoke("list_gallery", { profile_id: profileId });
    assert.deepEqual(await list("ai-mara"), []);
    await backend.invoke("request_chat_image", { id: "chat-harbor" });
    for (const id of ["user-miguel", "ai-mara"]) {
      const records = await list(id);
      assert.equal(records[0].chat_name, "Miguel and Mara");
      assert.match(records[0].prompt, /Art style: photorealistic/);
      assert.match(records[0].prompt, /Photorealistic photograph/);
      assert.match(records[0].prompt, /Full-body scene/);
      assert.match(records[0].prompt, /Full-body pose/);
      assert.match(records[0].prompt, /Full-body scene/);
      assert.match(records[0].prompt, /quiet boat|Stay by the water|harbor lights/);
    }
    const made = await backend.invoke("generate_gallery_image", { profile_id: "ai-mara", prompt: "on the pier\nName: Mara", user_prompt: " on the pier ", image_path: "boat.png" });
    assert.deepEqual([made.prompt, made.path, made.kind, made.chat_id], ["on the pier", "mock-image.png", "image", null]);
    assert.equal((await list("ai-mara"))[0].prompt, "on the pier");
    assert.match((await list("ai-mara"))[1].prompt, /Full-body scene/);
    assert.equal((await list("user-miguel")).length, 1);
    await assert.rejects(() => backend.invoke("generate_gallery_image", { profile_id: "ai-mara", prompt: "x", user_prompt: " " }));
    await assert.rejects(() => backend.invoke("generate_gallery_image", { profile_id: "gone", prompt: "x", user_prompt: "x" }));
    await assert.rejects(() => backend.invoke("generate_gallery_image", { profile_id: "ai-mara", prompt: "x", user_prompt: "x", count: 9 }));
    const several = await backend.invoke("generate_gallery_image", { profile_id: "ai-mara", prompt: "x", user_prompt: "x", count: 3 });
    assert.equal(several.length, 3);
    for (const record of several) await backend.invoke("delete_gallery_item", { id: record.id });
    assert.deepEqual([galleryCount("3"), galleryCount("0"), galleryCount("20"), galleryCount("x")], [3, 1, 8, 1]);
    const shared = (await list("ai-mara")).find((record) => record.chat_name);
    await backend.invoke("delete_gallery_item", { id: shared.id });
    assert.equal((await list("ai-mara")).some((record) => record.id === shared.id), false);
    assert.equal((await list("user-miguel")).length, 1);
    const pictured = async () => (await backend.invoke("list_chats")).find((chat) => chat.id === "chat-harbor");
    assert.equal((await pictured()).messages.some((message) => message.image_path), true);
    const last = (await list("user-miguel"))[0];
    await backend.invoke("delete_gallery_item", { id: last.id });
    assert.deepEqual(await list("user-miguel"), []);
    assert.equal((await pictured()).messages.some((message) => message.image_path), true);
    const leftover = (await list("ai-mara")).find((record) => record.path === last.path);
    await backend.invoke("delete_gallery_item", { id: leftover.id });
    assert.equal((await pictured()).messages.some((message) => message.image_path), false);
    await assert.rejects(() => backend.invoke("delete_gallery_item", { id: "gone" }));
  });

  test("the preview backend records replies, finds older images and keeps records without a chat", async () => {
    const chat = {
      id: "c1",
      name: "Harbor",
      user_profile_ids: ["u1"],
      ai_profile_ids: ["a1"],
      messages: [
        { id: "m1", role: "user", text: "Show me the boat", created_at: 1 },
        { id: "m2", role: "assistant", text: "", image_path: "boat.png", media_source: "user", created_at: 2 },
        { id: "m3", role: "assistant", text: "Look.", image_path: "lantern.png", media_source: "model", created_at: 3 },
      ],
    };
    const seed = {
      delayMs: 0,
      settings: {},
      profiles: [
        { id: "u1", kind: "user", name: "Miguel" },
        { id: "a1", kind: "ai", name: "Mara" },
      ],
      chats: [chat],
    };
    const older = createPreviewBackend(seed);
    const prompts = async (backend) => (await backend.invoke("list_gallery", { profile_id: "a1" })).map((record) => record.prompt);
    const stored = await prompts(older);
    assert.equal(stored.length, 2);
    assert.match(stored[0], /Full-body scene/);
    assert.match(stored[0], /Look\.|Show me the boat/);
    assert.match(stored[1], /Show me the boat/);
    await older.invoke("send_chat_stream", { id: "c1", text: "Draw the pier" });
    const after = await prompts(older);
    assert.equal(after.length, 3);
    assert.match(after[0], /Draw the pier/);
    assert.match(after[0], /Full-body scene/);
    const gone = createPreviewBackend({ ...seed, chats: [], gallery: [{ ...chatImage, profile_id: "a1", created_at: 1 }] });
    assert.deepEqual(await prompts(gone), ["a boat at dusk"]);
  });
});

describe("rail stats", () => {
  test("keeps a minute of samples and breaks graph lines at missing readings", () => {
    let history = [];
    for (let cpu_percent = 0; cpu_percent < 25; cpu_percent++) {
      history = appendRailSample(history, { cpu_percent });
    }
    assert.equal(history.length, 20);
    assert.equal(history[0].cpu, 5);
    assert.equal(railTrend(history, "gpu"), "");
    history = appendRailSample([], { free_memory_bytes: 8, total_memory_bytes: 16 });
    assert.equal(railTrend(history, "memory"), "M58 9h0");
    assert.equal(railTrend([{cpu: -1}, {cpu: 100}, {}, {cpu: 120}], "cpu"), "M49 17h0L52 1M58 1h0");
  });

  test("formats compact rail readings and hover details", () => {
    const copy = stringsFor("en-US", "en-US");
    assert.equal(formatRailMemory(0, "en-US"), "—");
    assert.match(formatRailMemory(31 * 1024 ** 3, "en-US"), /31 GB/);
    const views = railStatViews({
      free_memory_bytes: 8 * 1024 ** 3,
      total_memory_bytes: 16 * 1024 ** 3,
      cpu_percent: 12.4,
      cpu_user_percent: 8,
      cpu_system_percent: 4.2,
      gpu_percent: 5,
      gpu_name: "Preview GPU",
      loaded_models: 1,
      loaded_model_ids: ["qwen"],
    }, copy, "en-US");
    assert.equal(memoryCircleView({ loaded_models: 0, model_memory_bytes: 0 }, copy, "en-US").hidden, true);
    const circle = memoryCircleView({
      loaded_models: 1,
      model_memory_bytes: 2 * 1024 ** 3,
      free_memory_bytes: 6 * 1024 ** 3,
      total_memory_bytes: 16 * 1024 ** 3,
    }, copy, "en-US");
    assert.equal(circle.hidden, false);
    assert.equal(circle.share, 12.5);
    assert.match(circle.label, /Models use/);
    assert.match(circle.label, /Available RAM/);
    const sample = { total_memory_bytes: 8 * 1024 ** 3, app_cpu_percent: 8, app_memory_bytes: 512 * 1024 ** 2, cpu_percent: 74 };
    const app = railStatViews(sample, STRINGS["en-US"], "en-US");
    assert.equal(app[0].value, "512 MB");
    assert.equal(app[1].value, "8%");
    assert.equal(appendRailSample([], sample)[0].memory, 6.25);
    assert.equal(railStatViews({...sample, app_cpu_percent:null}, STRINGS["en-US"], "en-US")[1].value, "—");
    assert.equal(views[0].value, "8 GB");
    assert.match(views[0].detail, /Free memory/);
    assert.equal(views[1].value, "12%");
    assert.match(views[1].detail, /CPU usage/);
    assert.equal(views[2].value, "5%");
    assert.match(views[2].detail, /Preview GPU/);
    assert.equal(views[3].value, "1");
    assert.match(views[3].detail, /qwen/);
    const empty = railStatViews({}, stringsFor("pt-BR", "pt-BR"), "pt-BR");
    assert.equal(empty[0].value, "—");
    assert.equal(empty[2].detail, stringsFor("pt-BR", "pt-BR").railGpuUnavailable);
    assert.equal(empty[3].detail, stringsFor("pt-BR", "pt-BR").railModelsNone);
    const html = renderedPage();
    const css = readFileSync(join(root, "styles.css"), "utf8");
    assert.match(html, /id="rail-stats"/);
    assert.ok(html.indexOf('id="rail-stats"') > html.indexOf('id="nav-help"'));
    assert.match(html, /id="memory-circle"/);
    assert.ok(html.indexOf('id="memory-circle"') < html.indexOf('data-stat="memory"'));
    assert.doesNotMatch(html, /id="memory-bar"/);
    assert.match(css, /\.memory-circle \{[\s\S]*conic-gradient/);
    assert.match(html, /data-stat="memory"/);
    assert.match(html, /data-stat="cpu"/);
    assert.match(html, /data-stat="gpu"/);
    assert.match(html, /data-stat="models"/);
    assert.match(html, /data-icon="ram"/);
    assert.match(html, /data-icon="cpu"/);
    assert.match(html, /data-icon="gpu"/);
    assert.match(html, /data-stat="models"[^>]*aria-label="Models"/);
    assert.doesNotMatch(html, /rail-stat-label/);
    assert.doesNotMatch(html, /id="rail-memory-label"/);
    assert.match(html, /id="rail-memory-value"/);
    assert.match(css, /\.rail-stats \{[\s\S]*margin-top: auto;/);
    assert.match(css, /\.rail-stats \{[\s\S]*grid-template-columns: repeat\(4, minmax\(0, 1fr\)\);/);
    assert.match(css, /\.rail-stat:hover::after/);
    assert.match(html, /aria-label="Memory"/);
    assert.match(html, /aria-label="CPU"/);
    assert.match(html, /aria-label="GPU"/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /machine_stats/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /railStatSummary\(view, t\(\)\);\n\s*button\.setAttribute\("aria-label", button\.title\)/);
    assert.match(readFileSync(join(root, "help", "en-US", "chats.md"), "utf8"), /app CPU and RAM include subprocesses/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "chats.md"), "utf8"), /incluem subprocessos/);
    assert.doesNotMatch(html, /id="chat-media-legal"/);
  });
});

describe("reply status", () => {
  test("names loading and thinking and hides the rest", () => {
    const copy = stringsFor("en-US", "en-US");
    assert.equal(replyActivityText("loading", copy), "Loading the model");
    assert.equal(replyActivityText("loading:42", copy), "Loading the model 42%");
    assert.equal(replyActivityText("loading:140", copy), "Loading the model 100%");
    assert.equal(replyActivity("loading:7", copy).phase, "loading");
    assert.equal(replyActivityText("thinking", copy), "Thinking");
    assert.equal(replyActivityText("waiting", stringsFor("en-US", "en-US")), "Waiting for other model work");
    assert.equal(replyActivityText("waiting-memory", stringsFor("en-US", "en-US")), "Waiting for available memory");
    assert.equal(replyActivity("waiting", copy).phase, "waiting");
    assert.equal(replyActivityText("waiting", stringsFor("pt-BR", "pt-BR")), "Aguardando outros trabalhos do modelo");
    assert.equal(replyActivityText("waiting-memory", stringsFor("pt-BR", "pt-BR")), "Aguardando memória disponível");
    assert.equal(replyActivityText("", copy), "");
    assert.equal(replyActivityText("thinking", stringsFor("pt-BR", "pt-BR")), "Pensando");
    assert.equal(replyActivityText("loading:9", stringsFor("pt-BR", "pt-BR")), "Carregando o modelo 9%");
  });
});

describe("setup controls", () => {
  test("recommends a context for this computer and keeps sampling defaults", () => {
    assert.equal(recommendedContext(1048576, 16384), 16384);
    assert.equal(recommendedContext(1048576), 8192);
    assert.equal(recommendedContext(0), null);
    assert.equal(recommendedContext(4096, 110592), 4096);
    assert.equal(boundedContext(9000, 4096), 4096);
    assert.equal(boundedContext(9000, null), 9000);
    const field = { value: "9000", max: "", removeAttribute() { this.max = ""; } };
    limitContextField(field, 4096);
    assert.deepEqual([field.value, field.max], [4096, "4096"]);
    limitContextField(field, null);
    assert.deepEqual([field.value, field.max], [4096, ""]);
    assert.equal(samplingValue("", SAMPLING_DEFAULTS.temperature), 0.7);
    assert.equal(samplingValue("0.2", SAMPLING_DEFAULTS.temperature), 0.2);
    assert.match(contextNote(2048, stringsFor("en-US", "en-US")), /2048/);
    assert.equal(contextNote(null, stringsFor("en-US", "en-US")), stringsFor("en-US", "en-US").contextLimitUnknown);
    const html = renderedPage();
    assert.match(html, /id="setup-temperature-slider"/);
    assert.match(html, /id="setup-top-k"/);
    assert.match(html, /id="setup-gpu-field"[^>]*hidden/);
    assert.match(html, /id="setup-gpu"/);
    assert.doesNotMatch(html, /setup-test|model-test|setup-list|setup-default-name/);
    assert.equal(columnSizes().model_panel, 300);
    const css = readFileSync(join(root, "styles.css"), "utf8");
    assert.match(css, /\.models-screen \{ grid-template-columns: [^}]*--model-panel/);
    assert.doesNotMatch(css, /#model-panel\.setup-open \.panel-view/);
    assert.match(css, /#setup-context, #default-context, #type-guard-context-length \{ width: 160px; min-width: min\(160px, 100%\); max-width: 100%; \}/);
    assert.match(css, /input\[type="range"\]::-webkit-slider-runnable-track \{[\s\S]*background: var\(--muted\);/);
    assert.match(css, /input\[type="range"\]::-webkit-slider-thumb \{[\s\S]*background: var\(--panel\);/);
    assert.match(css, /input\[type="range"\]::-moz-range-track \{[\s\S]*background: var\(--muted\);/);
    assert.match(css, /input\[type="range"\]::-moz-range-thumb \{[\s\S]*background: var\(--panel\);/);
    assert.match(css, /\[data-theme="ocean"\]/);
    assert.match(css, /\[data-theme="porcelain"\]/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /os_prefers_dark/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /os-theme/);
    assert.doesNotMatch(readFileSync(join(root, "app.js"), "utf8"), /storedTheme !== "system"/);
    assert.match(readFileSync(join(root, "help", "en-US", "settings.md"), "utf8"), /System follows the computer/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "settings.md"), "utf8"), /Sistema acompanha o tema/);
    assert.doesNotMatch(readFileSync(join(root, "app.js"), "utf8"), /setup-test|model-test|generateReply/);
    for (const section of ["context-limit", "recommended-context", "temperature", "top-p", "top-k", "max-tokens", "summarization", "memory-extraction", "compression-prompt", "gpu", "image-steps", "image-guidance", "image-size", "image-seed", "audio-settings", "embedding-settings"]) {
      assert.match(html, new RegExp(`data-help-topic="model-setups" data-help-section="${section}"`));
      assert.match(readFileSync(join(root, "help", "en-US", "model-setups.md"), "utf8"), new RegExp(`\\{#${section}\\}`));
      assert.match(readFileSync(join(root, "help", "pt-BR", "model-setups.md"), "utf8"), new RegExp(`\\{#${section}\\}`));
    }
    assert.match(readFileSync(join(root, "conversation-setup.js"), "utf8"), /conversation-none-help", "no-model"/);
    assert.match(readFileSync(join(root, "help", "en-US", "model-setups.md"), "utf8"), /\{#no-model\}/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "model-setups.md"), "utf8"), /\{#no-model\}/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /helpSection: "delete-chat"| "chats", "delete-chat"/);
    assert.match(readFileSync(join(root, "help", "en-US", "chats.md"), "utf8"), /\{#reply-status\}/);
    assert.match(readFileSync(join(root, "help", "en-US", "chats.md"), "utf8"), /\{#stop\}/);
    assert.match(readFileSync(join(root, "help", "en-US", "profiles.md"), "utf8"), /\{#delete-profile\}/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "profiles.md"), "utf8"), /\{#delete-profile\}/);
    assert.match(readFileSync(join(root, "help", "en-US", "settings.md"), "utf8"), /\{#messages\}/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "settings.md"), "utf8"), /\{#messages\}/);
    assert.match(readFileSync(join(root, "help", "en-US", "settings.md"), "utf8"), /\{#single-instance\}/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "settings.md"), "utf8"), /\{#single-instance\}/);
    assert.doesNotMatch(readFileSync(join(root, "help", "en-US", "profiles.md"), "utf8"), /no delete control/);
    assert.doesNotMatch(readFileSync(join(root, "help", "pt-BR", "profiles.md"), "utf8"), /não tem controle de exclusão/);
  });
});

describe("model screen", () => {
  const copy = stringsFor("en-US", "en-US");
  const model = (id, format, installed = false, extra = {}) => ({
    spec: { id, name: id, format, filename: `${id}.bin`, url: "https://example.test", size_bytes: 105454432, ...extra },
    installed,
    path: null,
  });
  const models = [model("far", "gguf"), model("near", "mlx", true), model("draw", "image"), model("talk", "audio"), model("see", "vision")];

  test("picks the selected model, then an installed one, then the first", () => {
    assert.equal(pickModel(models, "draw").spec.id, "draw");
    assert.equal(pickModel(models, "gone").spec.id, "near");
    assert.equal(pickModel(models.slice(0, 1)).spec.id, "far");
    assert.equal(pickModel([]), null);
    assert.equal(pickModel(null), null);
  });

  test("describes a model and skips values it does not have", () => {
    const facts = Object.fromEntries(modelFacts(models[0], copy, "en-US").map((fact) => [fact.label, fact.value]));
    assert.deepEqual(facts, {
      Format: "GGUF", Status: "Not installed", Size: "105 MB", ID: "far", File: "far.bin", Source: "https://example.test", "Can do": "Text",
    });
    const bare = modelFacts({ spec: { id: "m", format: "mlx" }, installed: true, path: "/models/m" }, copy, "en-US");
    assert.deepEqual(bare.map((fact) => fact.value), ["MLX", "Installed", "m", "/models/m", "Text"]);
    const missing = modelFacts({ spec: { id: "gone", format: "gguf" }, missing: true }, copy, "en-US");
    assert.equal(missing.find((fact) => fact.label === copy.modelStatus).value, copy.downloadModelAgain);
    assert.deepEqual(modelFacts(null, copy), []);
    assert.equal(formatSize(1500, "pt-BR"), "1,5 KB");
    assert.equal(hubRepo({ spec: { id: "hf:gguf:org/model:file.gguf" } }), "org/model");
    assert.equal(hubRepo({ spec: { id: "hf:mlx:org/model" } }), "org/model");
    assert.equal(hubRepo({ spec: { id: "local:mlx:org/model" } }), "org/model");
    assert.equal(hubRepo({ spec: { url: "https://huggingface.co/org/model/resolve/main/file.gguf" } }), "org/model");
    assert.equal(hubRepo({ spec: { id: "mock-chat" } }), "");
    assert.equal(modelPageUrl({ spec: { id: "hf:mlx:org/model" } }), "https://huggingface.co/org/model");
    assert.equal(modelPageUrl({ spec: { id: "mock-chat" } }), "");
    assert.equal(downloadedBytes([{ installed: true, spec: { size_bytes: 1000 } }, { installed: false, spec: { size_bytes: 50 } }]), 1000);
    assert.equal(downloadedBytes(null), 0);
    assert.equal(downloadedSpaceText([], copy, "en-US"), "Downloaded models use 0 B");
    assert.match(downloadedSpaceText([{ installed: true, spec: { size_bytes: 1500 } }], copy, "en-US"), /1\.5 KB/);
    assert.equal(formatCount(1200, "en-US"), "1,200");
    assert.match(formatUpdated("2024-09-19T12:54:25.000Z", "en-US"), /2024/);
    assert.equal(formatUpdated("", "en-US"), "");
    assert.equal(fitLabel("fits", copy), copy.fitFits);
    assert.equal(fitLabel("tight", copy), copy.fitTight);
    assert.equal(fitLabel("too_large", copy), copy.fitTooLarge);
    assert.equal(fitLabel("missing", copy), copy.fitUnknown);
    assert.equal(capabilityLabel("vision", copy), copy.capabilityVision);
    assert.equal(capabilityLabel("tools", copy), copy.capabilityTools);
    assert.equal(capabilityLabel("reasoning", copy), copy.capabilityReasoning);
    assert.equal(capabilityLabel("audio", copy), copy.audioModel);
    assert.equal(capabilityLabel("text", copy), copy.capabilityText);
    assert.equal(capabilityLabel("image_generation", copy), copy.capabilityImageGeneration);
    assert.deepEqual(modelCapabilities({ spec: { id: "qwen", name: "Qwen4", format: "mlx" } }), ["text"]);
    assert.deepEqual(modelCapabilities({ spec: { id: "tool-chat", name: "Tool chat", format: "gguf" } }), ["text", "tools"]);
    assert.deepEqual(modelCapabilities({ spec: { id: "sd", name: "SD", format: "image" } }), ["image_generation"]);
    assert.deepEqual(modelCapabilities({ spec: { id: "bge-small", name: "bge-small", format: "gguf" } }), ["embedding"]);
    assert.deepEqual(MODEL_TYPES, ["conversation", "image_recognition", "image_generation", "audio", "embedding", "guard"]);
    assert.equal(modelMatchesType({ spec: { id: "qwen", name: "Qwen", format: "gguf" } }, "conversation"), true);
    assert.equal(companionModel({ spec: { id: "hf:gguf:x:Qwen-PLE-Q4.gguf", name: "PLE", format: "gguf" } }), true);
    assert.equal(modelMatchesType({ spec: { id: "hf:gguf:x:Qwen-PLE-Q4.gguf", name: "PLE", format: "gguf" } }, "conversation"), false);
    assert.equal(modelReadsImages({ spec: { id: "vl", name: "SmolVLM", format: "vision" } }), true);
    assert.deepEqual(visibleModelTypes({ spec: { id: "qwen", name: "Qwen", format: "gguf" } }), ["conversation", "image_recognition", "image_generation", "audio", "embedding", "guard"]);
    assert.deepEqual(visibleModelTypes({ spec: { id: "vl", name: "SmolVLM", format: "vision" } }), ["conversation", "image_generation", "audio", "embedding", "guard"]);
    assert.equal(modelsForType([{ spec: { id: "sd", name: "SD", format: "image" } }], "image_generation").length, 1);
    assert.equal(modelTypeLabel("conversation", copy), copy.modelTypeConversation);
    assert.equal(modelTypeLabel("image_recognition", copy), copy.modelTypeImageRecognition);
    assert.equal(modelTypeLabel("image_generation", copy), copy.capabilityImageGeneration);
    assert.equal(modelTypeLabel("embedding", copy), copy.capabilityEmbedding);
    assert.equal(modelTypeLabel("audio", copy), copy.modelTypeAudio);
    assert.equal(modelTypeLabel("speech", copy), "speech");
    assert.equal(modelMatchesType({ spec: { format: "audio" } }, "speech"), false);
    assert.equal(modelsForType(null, "embedding").length, 0);
    assert.equal(typeSelection(null, "conversation").modelId, "");
    assert.equal(setupForType(null, "qwen", ""), null);
    assert.equal(typeSelection({ conversation_model_id: "qwen", conversation_setup_id: "s1" }, "conversation").setupId, "s1");
    assert.equal(setupForType([{ id: "s2", model_id: "qwen" }, { id: "s1", model_id: "other" }], "qwen", "s1").id, "s2");
    assert.equal(setupForType([{ id: "s1", model_id: "qwen" }], "qwen", "s1").id, "s1");
    assert.equal(modelMatchesCapability({ spec: { format: "vision", name: "vl" } }, "image"), true);
    assert.equal(modelMatchesCapability({ spec: { format: "audio" } }, "text"), false);
    assert.match(capabilityText({ spec: { id: "qwen", name: "Qwen", format: "mlx" } }, copy), /Text/);
    assert.match(capabilityText({ spec: { id: "vl", name: "SmolVLM", format: "vision" } }, copy), /Image/);
    assert.equal(capabilityLabel("image", copy), copy.capabilityImage);
    assert.equal(capabilityIcon("text"), "text");
    assert.equal(capabilityIcon("image"), "vision");
    assert.equal(capabilityIcon("tools"), "tools");
    assert.equal(capabilityIcon("image_generation"), "image-generation");
    assert.equal(capabilityIcon("embedding"), "search");
    assert.equal(capabilityIcon("audio"), "audio");
    assert.equal(clampColumn(12), 180);
    assert.equal(clampColumn("nope"), 180);
    assert.equal(resizeColumn(columnSizes(), "chat_panel", 20, true).chat_panel, 280);
    assert.equal(modelMatchesCapability({ spec: { format: "gguf" } }, "all"), true);
    assert.equal(modelCapabilities(null).length, 0);
    assert.equal(capabilityText({ spec: { format: "audio" } }, copy), copy.audioModel);
    assert.equal(columnSizes({ chat_rail: 900 }).chat_rail, 720);
    assert.equal(columnSizes().help_nav, 260);
    assert.equal(columnSizes().model_panel, 300);
    assert.equal(resizeColumn(columnSizes(), "chat_rail", 20, false).chat_rail, 300);
    const rootStyle = { style: { values: {}, setProperty(name, value) { this.values[name] = value; } } };
    assert.equal(applyColumnSizes(rootStyle, { chat_rail: 310 }).chat_rail, 310);
    assert.match(downloadButtonLabel({ size_bytes: 4_700_000_000 }, copy, "en-US"), /Download/);
    assert.equal(downloadButtonLabel(null, copy, "en-US"), copy.download);
    assert.equal(formatUpdated("not-a-date", "en-US"), "");
    assert.equal(formatSize(0), "");
    assert.deepEqual(["image", "audio", "vision", undefined].map((format) => formatLabel(format, copy)), ["Image model", "Audio model", "Vision model", ""]);
  });

  test("describes the hardware and skips values it does not have", () => {
    const status = {
      hardware: { cpu_brand: "Apple M5 Max", cpu_cores: 18, ram_bytes: 137438953472, gpu: { name: "Apple M5 Max", cores: 40, metal: true } },
      desktop_reserve_bytes: 12 * 1024 ** 3,
      model_budget_bytes: 108.8 * 1024 ** 3,
      local_runner_limit: 2,
      device: "gpu",
      recommendation: { formats: ["mlx", "image"], reason: "Metal" },
      settings: { use_mock: false },
      data_dir: "/data",
      mock: false,
    };
    assert.deepEqual(Object.fromEntries(hardwareFacts(status, copy, "en-US").map((fact) => [fact.label, fact.value])), {
      Processor: "Apple M5 Max",
      Cores: "18",
      RAM: "128 GB",
      "Desktop memory reserve": "12 GiB",
      "Model memory ceiling": "108.8 GiB",
      "Concurrent local jobs": "2",
      GPU: "Apple M5 Max · 40 cores · Metal",
      Device: "GPU",
      "Recommended formats": "MLX, Image model",
      Reason: "Metal",
      "Data folder": "/data",
      "Mock models": "Not in use",
    });
    const bare = hardwareFacts({ hardware: { gpu: null }, recommendation: { formats: [] }, settings: { use_mock: true } }, copy, "en-US");
    assert.deepEqual(bare, [{ label: "Mock models", value: "In use" }]);
    assert.deepEqual(hardwareFacts(null, copy), []);
    const windows = hardwareFacts({
      hardware: {
        cpu_brand: "Ryzen",
        cpu_cores: 32,
        ram_bytes: 64 * 1024 ** 3,
        gpu: { name: "NVIDIA GeForce RTX 5090", memory_bytes: 32607 * 1024 * 1024 },
        gpus: [{ name: "NVIDIA GeForce RTX 5090", id: "0", memory_bytes: 32607 * 1024 * 1024 }],
      },
      device: "gpu",
      recommendation: { formats: ["gguf"], reason: "CUDA" },
      settings: { use_mock: false },
      data_dir: "data",
      mock: false,
    }, copy, "en-US");
    assert.equal(windows.find((fact) => fact.label === "GPU").value, "NVIDIA GeForce RTX 5090 · 31.8 GB");
    assert.equal(gpuChoiceVisible({ gpus: [{ name: "A", id: "0" }] }), false);
    assert.equal(gpuChoiceVisible({ gpus: [{ name: "A", id: "0" }, { name: "B", id: "1" }] }), true);
    assert.equal(supportedGpus({ gpu: { name: "Only" } }).length, 1);
    const both = hardwareFacts({
      hardware: { gpus: [{ name: "GPU A", id: "0" }, { name: "GPU B", id: "1" }] },
      recommendation: { formats: [] },
      settings: {},
    }, copy, "en-US");
    assert.deepEqual(both.filter((fact) => fact.label.startsWith("GPU")).map((fact) => fact.label), ["GPU 1", "GPU 2"]);
    assert.equal(runnerChoiceLabel({ spec: { name: "llama.cpp" }, backend: "cuda" }), "llama.cpp (CUDA)");
    assert.equal(runnerChoiceLabel({ spec: { name: "Mock" }, backend: "mock" }), "Mock");
    assert.deepEqual(runtimeChoices([
      { spec: { id: "llama.cpp", formats: ["gguf"] }, supported: true, backend: "cuda" },
      { spec: { id: "mlx", formats: ["mlx"] }, supported: false, backend: "mlx" },
      { spec: { id: "mock", formats: ["gguf", "audio"] }, supported: true, backend: "mock" },
    ], ["gguf", "vision"]).map((runner) => runner.spec.id), ["llama.cpp"]);
    assert.deepEqual(runtimeChoices([
      { spec: { id: "mock", formats: ["audio"] }, supported: true, backend: "mock" },
      { spec: { id: "kokoro", formats: ["audio"] }, supported: false, backend: "mlx" },
    ], ["audio"], true).map((runner) => runner.spec.id), ["mock"]);
  });

  test("offers only the actions a model format supports", () => {
    assert.equal(modelUses(models[0]).text, true);
    assert.equal(modelUses(models[0]).tools, false);
    assert.equal(modelUses(models[0]).vision, false);
    assert.equal(modelUses(models[2]).image, true);
    assert.equal(modelUses(models[2]).text, false);
    assert.equal(modelUses(models[3]).audio, true);
    assert.equal(modelUses(models[4]).vision, true);
    assert.equal(modelUses({ spec: { id: "bge-small", name: "bge-small", format: "gguf" } }).embedding, true);
    assert.equal(modelUses({ spec: { id: "bge-small", name: "bge-small", format: "gguf" } }).summarization, false);
    assert.equal(modelUses(null).text, false);
  });

  test("lists a model's setups and keeps setups of missing models reachable", () => {
    const setups = [{ id: "s1", model_id: "far" }, { id: "s2", model_id: "near" }, { id: "s3", model_id: "removed" }];
    assert.deepEqual(setupsForModel(setups, models, "far").map((setup) => setup.id), ["s1", "s3"]);
    assert.deepEqual(setupsForModel(setups, models, "near").map((setup) => setup.id), ["s2", "s3"]);
    assert.deepEqual(setupsForModel(null, null, "far"), []);
    assert.equal(setupFileName({ model_id: "far" }, models), "far");
    assert.equal(setupChoiceLabel({ name: "Harbor", model_id: "far" }, models), "Harbor · far");
  });

  test("the mock banner stays hidden when a real chat model is installed", async () => {
    const mock = model("mock-chat", "gguf", true);
    const status = (listed, on = true) => ({ models: listed, mock: on, settings: { use_mock: on } });
    assert.equal(mockBannerHidden(status([mock]), false), false);
    for (const format of ["gguf", "mlx"]) {
      assert.equal(mockBannerHidden(status([mock, model("real", format, true)]), false), true);
      assert.equal(mockBannerHidden(status([mock, model("real", format, false)]), false), false);
    }
    // These models never answer a chat by default.
    const others = ["image", "audio", "vision"].map((format) => model(format, format, true));
    assert.equal(mockBannerHidden(status([mock, ...others]), false), false);
    assert.equal(mockBannerHidden(status([mock], false), false), true);
    assert.equal(mockBannerHidden(status([mock], false), true), false);
    assert.equal(mockBannerHidden(await createPreviewBackend().invoke("status"), true), false);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /\$\("mock-banner"\)\.hidden = mockBannerHidden\(status, backend\.preview\)/);
  });
});

describe("desktop window security", () => {
  test("loads images and video from the asset protocol and opens no folder in the config", () => {
    const config = JSON.parse(readFileSync(join(root, "..", "src-tauri", "tauri.conf.json"), "utf8"));
    const { csp, assetProtocol } = config.app.security;
    const policy = Object.fromEntries(csp.split(";").map((part) => part.trim().split(" ")).map(([name, ...sources]) => [name, sources.join(" ")]));
    assert.deepEqual(policy, {
      "default-src": "'self'",
      "img-src": "'self' data: asset: http://asset.localhost https:",
      "media-src": "'self' asset: http://asset.localhost",
      "style-src": "'self' 'unsafe-inline'",
      "script-src": "'self'",
    });
    assert.deepEqual(assetProtocol, { enable: true, scope: [] });
    const app = readFileSync(join(root, "app.js"), "utf8");
    assert.doesNotMatch(app, /\.src = \w+\.\w*path/);
  });
});

describe("layout files", () => {
  test("keeps the app name out of sight on every screen", () => {
    const html = renderedPage();
    const app = readFileSync(join(root, "app.js"), "utf8");
    const css = readFileSync(join(root, "styles.css"), "utf8");
    assert.match(html, /<title>Storyloom<\/title>/);
    assert.match(html, /<h1 id="title" class="visually-hidden"[^>]*>/);
    assert.match(html, /class="wordmark".*storyloom\.svg.*Storyloom/);
    assert.doesNotMatch(app, /\$\("title"\)/);
    assert.match(css, /\.visually-hidden \{[^}]*clip-path: inset\(50%\)/);
  });

  test("chat screen has the three columns and both themes", () => {
    const html = renderedPage();
    const css = readFileSync(join(root, "styles.css"), "utf8");
    assert.match(html, /id="chat-rail"/);
    assert.match(html, /id="character-panel"/);
    assert.match(html, /id="messages"/);
    assert.match(html, /id="send-chat"/);
    assert.match(html, /id="memory-panel"/);
    assert.match(html, /id="setup-summarization"/);
    assert.match(html, /id="advanced-json"/);
    assert.match(html, /id="settings-limits-note"/);
    assert.match(html, /id="setup-limits-note"/);
    assert.match(html, /id="setup-temperature-slider"/);
    assert.doesNotMatch(html, /id="chat-media-legal"/);
    assert.doesNotMatch(html, /id="profile-media-legal"/);
    assert.doesNotMatch(html, /id="models-media-legal"/);
    assert.match(html, /id="pause-download"[^>]*aria-label="Pause"/);
    assert.match(html, /id="stop-download"[^>]*aria-label="Stop"/);
    assert.match(html, /id="resume-download"[^>]*aria-label="Resume"/);
    assert.match(html, /id="cancel-download"[^>]*aria-label="Cancel"/);
    assert.match(html, /id="download-status"/);
    assert.match(html, /id="open-downloads"/);
    assert.match(html, /id="downloads-panel"/);
    assert.match(html, /id="download-list"/);
    assert.match(html, /id="downloaded-models"/);
    assert.match(html, /id="model-missing"/);
    assert.match(html, /id="search-provider"/);
    assert.doesNotMatch(html, /id="search-category"/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /search-query"\)\.addEventListener\("keydown"/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /row\("setup-history"\)\.hidden = !controls\.history/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /reindex-embeddings"\)\.hidden = !controls\.embedding/);
    assert.match(html, /id="search-sort"/);
    assert.match(html, /id="search-downloads"[^>]*aria-label="Model files"/);
    assert.match(html, /id="missing-models"/);
    assert.match(html, />Model files</);
    assert.match(html, /id="search"[^>]*aria-label="Search"/);
    assert.match(html, /id="search-download"[^>]*aria-label="Download"/);
    assert.match(html, /id="search-detail"/);
    assert.match(html, /<span id="search-option-label"[^>]*>Download option<\/span>\s*<select id="search-option" aria-labelledby="search-option-label">/);
    assert.match(css, /\.search-detail-actions \.setting \{[^}]*background: transparent;[^}]*border: 0;/);
    assert.match(css, /^input, select \{[^}]*height: var\(--control\);/m);
    assert.match(css, /^:focus-visible \{[^}]*outline: 2px solid var\(--accent\);/m);
    const searchPanel = html.slice(html.indexOf('id="search-panel"'), html.indexOf('id="runners-panel"'));
    assert.deepEqual([...searchPanel.matchAll(/<select id="([^"]+)"/g)].map((match) => match[1]), ["search-provider", "search-format", "search-sort", "search-option"]);
    assert.equal(searchPanel.match(/class="setting"/g).length, 1);
    assert.match(html, /id="search-readme"/);
    assert.match(html, /id="pause-download"/);
    assert.doesNotMatch(html, /id="settings-media-legal"/);
    assert.doesNotMatch(html, /id="character-media-legal"/);
    assert.doesNotMatch(html, /id="disclaimer"/);
    assert.doesNotMatch(html, /mediaLegal/);
    assert.match(css, /data-theme="ocean"/);
    assert.match(css, /data-theme="porcelain"/);
    assert.match(css, /\.chats-screen \{ grid-template-columns: var\(--chat-rail, 280px\) 6px minmax\(0, 1fr\) 6px var\(--chat-panel, 300px\); \}/);
    assert.match(html, /data-split="chat_rail"/);
    assert.doesNotMatch(html, /id="recommendations-panel"/);
    assert.doesNotMatch(html, /id="open-recommendations"/);
    assert.match(html, /id="providers-panel"[\s\S]*id="local-runtime"/);
    assert.match(html, /id="settings-group-model"/);
    assert.match(html, /id="providers-panel"[\s\S]*id="local-defaults"/);
    assert.match(html, /id="model-filters"/);
    assert.match(html, /id="downloads-panel"[\s\S]*id="model-filters"/);
    assert.doesNotMatch(html.slice(html.indexOf('id="model-rail"'), html.indexOf('id="model-panel"')), /id="model-filters"/);
    assert.match(html, /id="downloaded-models-space"/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /model-file-row/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /modelSearch\.openRepo\(repo/);
    assert.match(html, /class="model-list rail-links"/);
    assert.doesNotMatch(html, /id="memory-bar"/);
    assert.match(html, /id="memory-circle"/);
    assert.match(html, /id="models" class="model-types"/);
    assert.doesNotMatch(html, /id="(new-setup|setup-name|setup-id|setup-model|copy-setup|delete-setup|model-config-note)"/);
    assert.doesNotMatch(html, /id="profile-setup"/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /model_setup_id: kind === "ai" \? \(saved\?\.model_setup_id \|\| profileSetupId \|\| null\)/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /visibleModelTypes/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /selectModelType/);
    assert.match(readFileSync(join(root, "help", "en-US", "models.md"), "utf8"), /Conversation/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "models.md"), "utf8"), /Conversa/);
    assert.match(html, /id="image-parts"/);
    assert.match(html, /id="image-model-help"[^>]*data-help-section="image-parts"/);
    assert.match(html, /data-help-section="image-parts"/);
    assert.match(readFileSync(join(root, "help", "en-US", "models.md"), "utf8"), /## Image model parts \{#image-parts\}/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "models.md"), "utf8"), /## Partes do modelo de imagem \{#image-parts\}/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /image_model_layout/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /download_image_part/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /fillModelFileParts/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /model-file-parts/);
    assert.match(readFileSync(join(root, "help", "en-US", "downloads.md"), "utf8"), /lists its parts under that row/);
    assert.match(readFileSync(join(root, "help", "pt-BR", "downloads.md"), "utf8"), /lista as partes abaixo dessa linha/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /imagePartDownload/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /capability-icons/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /mark\.title = capabilityLabel/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /mark\.setAttribute\("aria-label", capabilityLabel/);
    assert.match(css, /html, body \{[\s\S]*overflow: hidden;/);
    assert.match(css, /\.app \{[\s\S]*overflow: hidden;/);
    assert.match(css, /\.model-list \{[\s\S]*overflow: auto;/);
    assert.match(css, /\.capability-icon:hover::after/);
    assert.doesNotMatch(css.slice(css.indexOf(".search-readme"), css.indexOf(".search-readme") + 180), /overflow:\s*auto/);
    assert.match(css, /input\[type="checkbox"\]/);
  });
});

describe("help", () => {
  const html = renderedPage();
  const app = readFileSync(join(root, "app.js"), "utf8");
  const css = readFileSync(join(root, "styles.css"), "utf8");

  test("renders Markdown and keeps stable section ids", () => {
    const source = [
      "# Chats {#chats}",
      "",
      "## What it is {#what-it-is}",
      "",
      "A **chat** uses `setups` and [Help](#what-it-is).",
      "",
      "- One",
      "- Two",
      "",
      "1. First",
      "2. Second",
      "",
      "```",
      "<tag>",
      "```",
      "",
      "[bad](https://example.com)",
      "",
      "Plain *note*.",
    ].join("\n");
    const htmlOut = renderMarkdown(source);
    assert.match(htmlOut, /<h1 id="chats">Chats<\/h1>/);
    assert.match(htmlOut, /<h2 id="what-it-is">What it is<\/h2>/);
    assert.match(htmlOut, /<strong>chat<\/strong>/);
    assert.match(htmlOut, /<code>setups<\/code>/);
    assert.match(htmlOut, /href="#what-it-is"/);
    assert.match(htmlOut, /<ul>/);
    assert.match(htmlOut, /<ol>/);
    assert.match(htmlOut, /&lt;tag&gt;/);
    assert.doesNotMatch(htmlOut, /https:\/\/example.com/);
    assert.match(htmlOut, /<em>note<\/em>/);
    assert.equal(slug("O que é"), "o-que-e");
    assert.equal(helpLanguage("pt-BR"), "pt-BR");
    assert.equal(helpLanguage("en-US"), "en-US");
    assert.equal(helpTopic("missing").id, "chats");
    assert.equal(helpPath("pt-BR", "gallery"), "help/pt-BR/gallery.md");
    assert.equal(topicLabel("# Title {#id}", "fallback"), "Title");
    assert.equal(topicLabel("no heading", "fallback"), "fallback");
    assert.equal(helpHeadings("## How to use {#how-to-use}")[0].id, "how-to-use");
    assert.equal(renderMarkdown(""), "");
  });

  test("ships the same help topics in English and Portuguese", () => {
    const required = ["what-it-is", "what-it-is-not", "how-to-use", "how-to-choose"];
    assert.deepEqual(HELP_LANGUAGES, ["en-US", "pt-BR"]);
    for (const language of HELP_LANGUAGES) {
      for (const topic of HELP_TOPICS) {
        const markdown = readFileSync(join(root, "help", language, topic.file), "utf8");
        const ids = helpHeadings(markdown).map((heading) => heading.id);
        for (const id of required) assert.ok(ids.includes(id), `${language}/${topic.file} ${id}`);
      }
    }
    for (const topic of HELP_TOPICS) {
      const english = helpHeadings(readFileSync(join(root, "help", "en-US", topic.file), "utf8")).map((heading) => heading.id);
      const portuguese = helpHeadings(readFileSync(join(root, "help", "pt-BR", topic.file), "utf8")).map((heading) => heading.id);
      assert.deepEqual(portuguese, english, topic.id);
    }
    assert.match(readFileSync(join(root, "..", "docs", "help-rule.md"), "utf8"), /same change/);
    assert.match(readFileSync(join(root, "..", "AGENTS.md"), "utf8"), /same change/);
    assert.match(readFileSync(join(root, "..", "README.md"), "utf8"), /node ui\/help-mcp\.js/);
  });

  test("puts Help in the navigation bar and links complex screens", () => {
    assert.match(html, /id="nav-help"[^>]*data-view="help"/);
    assert.match(html, /id="nav-settings"[\s\S]*id="nav-help"/);
    assert.doesNotMatch(html, /id="settings-category-help"/);
    assert.match(html, /id="view-help"/);
    assert.match(html, /data-icon="help"/);
    assert.match(html, /id="help-view"/);
    assert.match(html, /id="help-nav"/);
    assert.match(html, /id="help-article"/);
    assert.match(html, /data-split="help_nav"/);
    assert.match(app, /showView\("help"\)/);
    for (const topic of ["chats", "profiles", "memory", "gallery", "models", "model-setups", "downloads", "search", "settings"]) {
      assert.match(html, new RegExp(`data-help-topic="${topic}"`));
    }
    assert.ok(HELP_TOPICS.some((topic) => topic.id === "disclaimers"));
    assert.match(app, /HELP_TOPICS/);
    assert.match(html, /class="icon-button quiet help-link"[^>]*aria-label="Open help"/);
    assert.match(app, /openHelp\(/);
    assert.match(app, /renderMarkdown/);
    assert.match(app, /helpLoader\.load\(locale\(\)/);
    assert.match(css, /\.help-view \{[\s\S]*overflow: hidden;/);
    assert.match(css, /\.help-nav, \.help-article \{[\s\S]*overflow: auto;/);
    assert.doesNotMatch(css.slice(css.indexOf(".help-article pre"), css.indexOf(".help-article pre") + 160), /overflow:\s*auto/);
    assert.equal(stringsFor("en-US").help, "Help");
    assert.equal(stringsFor("pt-BR").help, "Ajuda");
    assert.ok(iconNames().includes("help"));
  });

  test("lets a local MCP read the same Markdown help", async () => {
    const listed = listHelpTopics("en-US");
    assert.equal(listed.length, HELP_TOPICS.length);
    assert.equal(listed[0].title, "Chats");
    assert.equal(listed.at(-1).title, "Disclaimers");
    assert.equal(listHelpTopics("pt-BR").at(-1).title, "Avisos legais");
    const page = readHelpFile("pt-BR", "settings");
    assert.match(page.markdown, /\{#what-it-is\}/);
    assert.equal(handleHelpMcp(null), null);
    assert.equal(handleHelpMcp({ method: "notifications/initialized" }), null);
    assert.equal(handleHelpMcp({ jsonrpc: "2.0", id: 1, method: "initialize" }).result.serverInfo.name, "storyloom-help");
    assert.deepEqual(handleHelpMcp({ jsonrpc: "2.0", id: 2, method: "ping" }).result, {});
    assert.equal(handleHelpMcp({ jsonrpc: "2.0", id: 3, method: "tools/list" }).result.tools.length, 3);
    const read = handleHelpMcp({ jsonrpc: "2.0", id: 4, method: "tools/call", params: { name: "read_help", arguments: { topic: "chats", language: "en-US" } } });
    assert.match(read.result.content[0].text, /What it is/);
    const list = handleHelpMcp({ jsonrpc: "2.0", id: 5, method: "tools/call", params: { name: "list_help", arguments: { language: "pt-BR" } } });
    assert.match(list.result.content[0].text, /Conversas/);
    assert.equal(handleHelpMcp({ jsonrpc: "2.0", id: 6, method: "tools/call", params: { name: "read_help", arguments: { topic: "nope" } } }).result.isError, true);
    assert.equal(handleHelpMcp({ jsonrpc: "2.0", id: 7, method: "tools/call", params: { name: "other" } }).result.isError, true);
    assert.equal(handleHelpMcp({ jsonrpc: "2.0", id: 8, method: "tools/call", params: { name: "read_help", arguments: { topic: "chats" } } }, join(root, "missing-help")).result.isError, true);
    assert.equal(handleHelpMcp({ jsonrpc: "2.0", id: 9, method: "nope" }).error.code, -32601);
    assert.equal(handleHelpMcp({ method: "nope" }), null);

    const framed = encodeMcp({ jsonrpc: "2.0", id: 1, method: "ping" });
    const taken = takeMcpMessages(Buffer.from(`noise\r\n\r\n${framed}partial`));
    assert.equal(taken.messages[0].method, "ping");
    assert.equal(takeMcpMessages(Buffer.from("Content-Length: 20\r\n\r\n{")).messages.length, 0);

    const input = new PassThrough();
    const output = new PassThrough();
    const chunks = [];
    output.on("data", (chunk) => chunks.push(chunk));
    startHelpMcp(input, output);
    input.write(encodeMcp({ jsonrpc: "2.0", id: 10, method: "tools/list" }));
    input.write(encodeMcp({ method: "notifications/initialized" }));
    await new Promise((resolve) => setImmediate(resolve));
    const reply = takeMcpMessages(Buffer.concat(chunks));
    assert.equal(reply.messages[0].id, 10);

    const child = spawn(process.execPath, [join(root, "help-mcp.js")], { stdio: ["pipe", "pipe", "inherit"] });
    const received = [];
    child.stdout.on("data", (chunk) => received.push(chunk));
    child.stdin.write(encodeMcp({ jsonrpc: "2.0", id: 11, method: "initialize", params: {} }));
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("mcp timeout")), 4000);
      child.stdout.on("data", () => {
        const parsed = takeMcpMessages(Buffer.concat(received));
        if (parsed.messages.length) {
          clearTimeout(timer);
          resolve();
        }
      });
    });
    child.kill();
    assert.equal(takeMcpMessages(Buffer.concat(received)).messages[0].result.serverInfo.name, "storyloom-help");
  });
});

describe("app modal", () => {
  function fakeModalDom() {
    const nodes = new Map();
    const make = (id) => {
      const listeners = {};
      const node = {
        id,
        hidden: true,
        open: false,
        dataset: {},
        textContent: "",
        children: [],
        className: "",
        setAttribute() {},
        removeAttribute() { this.open = false; },
        replaceChildren() { this.children = []; },
        append(child) { this.children.push(child); },
        addEventListener(type, fn) { listeners[type] = fn; },
        dispatch(type, event = { preventDefault() {} }) { listeners[type]?.(event); },
        show() { this.open = true; this.hidden = false; },
        showModal() { this.open = true; this.hidden = false; },
        close() { this.open = false; this.hidden = true; },
      };
      nodes.set(id, node);
      return node;
    };
    ["app-modal", "app-modal-text", "app-modal-media", "app-modal-facts", "app-modal-actions", "app-modal-help"].forEach(make);
    return {
      nodes,
      getElementById: (id) => nodes.get(id),
      createElement: () => make(`btn-${nodes.size}`),
    };
  }

  test("classifies notices and closes progress when the work finishes", async () => {
    assert.equal(noticeText("  Hi  "), "Hi");
    assert.equal(isProgressNotice("Download model..."), true);
    assert.equal(isProgressNotice("Saved"), false);
    assert.equal(noticeClosesOnClear("notice"), true);
    assert.equal(noticeClosesOnClear("confirm"), false);
    const doc = fakeModalDom();
    let opened = "";
    const modal = createAppModal(doc, {
      setIconButton(button, _icon, label) { button.label = label; },
      onHelp(topic, section) { opened = `${topic}/${section}`; },
    });
    modal.notice("Saved", { closeNotice: "Close", cancel: "Cancel" });
    assert.equal(modal.kind(), "notice");
    assert.equal(doc.nodes.get("app-modal-text").textContent, "Saved");
    doc.nodes.get("app-modal").children;
    const close = doc.nodes.get("app-modal-actions").children[0];
    close.dispatch("click");
    assert.equal(modal.kind(), "");
    modal.notice("Download model...", { cancel: "Cancel" });
    assert.equal(modal.kind(), "progress");
    modal.notice("", { cancel: "Cancel" });
    assert.equal(modal.kind(), "");
    const pending = modal.confirm({
      text: "Delete this profile?",
      helpTopic: "profiles",
      helpSection: "delete-profile",
      actions: [
        { id: "yes", icon: "delete", label: "Delete profile", value: true, primary: true },
        { id: "no", icon: "cancel", label: "Cancel", value: false },
      ],
    });
    assert.equal(modal.kind(), "confirm");
    modal.notice("Saved", { cancel: "Cancel" });
    assert.equal(modal.kind(), "confirm");
    doc.nodes.get("app-modal-help").dispatch("click");
    assert.equal(opened, "profiles/delete-profile");
    doc.nodes.get("app-modal-actions").children[0].dispatch("click");
    assert.equal(await pending, true);
    const cancelled = modal.confirm({
      text: "Delete this chat?",
      actions: [{ id: "cancel-delete-chat", icon: "cancel", label: "Cancel", value: null }],
    });
    doc.nodes.get("app-modal").dispatch("cancel");
    assert.equal(await cancelled, null);
    modal.close();
    const plain = fakeModalDom();
    plain.nodes.get("app-modal").show = undefined;
    plain.nodes.get("app-modal").showModal = undefined;
    const fallback = createAppModal(plain, { setIconButton(button, _icon, label) { button.label = label; } });
    fallback.notice("Hello", { cancel: "Cancel" });
    assert.equal(plain.nodes.get("app-modal").hidden, false);
    fallback.close();
  });
});


function fakeFeatureDom() {
  const roots = new Map();
  const listeners = new Map();
  function make(tag) {
    const events = new Map();
    const classes = new Set();
    const node = {
      tag, id: "", hidden: false, open: false, dataset: {}, textContent: "", children: [],
      style: {}, attrs: {}, isConnected: true, className: "",
      clientWidth: 500, clientHeight: 400, scrollWidth: 500, scrollHeight: 400,
      scrollLeft: 0, scrollTop: 0,
      classList: { add(...names) { names.forEach((name) => classes.add(name)); }, contains: (name) => classes.has(name) },
      setAttribute(name, value) { this.attrs[name] = value; },
      getAttribute(name) { return this.attrs[name]; },
      removeAttribute(name) { delete this.attrs[name]; if (name === "src") this.src = ""; },
      append(...children) { this.children.push(...children); },
      replaceChildren(...children) { this.children = children; },
      addEventListener(type, fn) {
        if (!events.has(type)) events.set(type, []);
        events.get(type).push(fn);
      },
      async dispatch(type, event = {}) {
        for (const fn of events.get(type) || []) await fn({ target: this, preventDefault() {}, ...event });
      },
      showModal() { this.open = true; },
      close() { this.open = false; },
      focus() { this.focused = true; },
      closest() { return this.block || null; },
      getBoundingClientRect() { return { left: 10, right: 600, top: 10, bottom: 500 }; },
    };
    if (tag === "audio" || tag === "video") {
      Object.assign(node, {
        paused: true, ended: false, duration: NaN, currentTime: 0,
        play() { this.paused = false; return Promise.resolve(); },
        pause() { this.paused = true; },
        load() { this.loaded = true; },
      });
    }
    return node;
  }
  const doc = {
    roots,
    defaultView: {
      addEventListener(type, fn) { listeners.set(type, fn); },
      removeEventListener(type) { listeners.delete(type); },
    },
    listeners,
    blocks: [],
    createElement: make,
    querySelectorAll() { return this.blocks; },
    getElementById(id) {
      const search = (node) => {
        if (node.id === id) return node;
        for (const child of node.children) {
          const found = search(child);
          if (found) return found;
        }
        return null;
      };
      for (const root of roots.values()) {
        const found = search(root);
        if (found) return found;
      }
      return null;
    },
  };
  for (const id of ["app-notifications", "chat-media-viewer"]) {
    const node = make(id === "chat-media-viewer" ? "dialog" : "div");
    node.id = id;
    node.hidden = id === "app-notifications";
    roots.set(id, node);
  }
  return doc;
}

function noticeLabel(row) {
  const label = row.children.find((node) => node.className === "app-notification-text");
  return label ? label.textContent : "";
}

function noticeTextOf(doc, kind) {
  const host = doc.getElementById("app-notifications");
  const row = host.children.find((node) => node.dataset.kind === kind);
  return row ? noticeLabel(row) : "";
}

function noticeStack(doc) {
  return doc.getElementById("app-notifications").children.map(noticeLabel);
}

function imageHarness(doc, backend, extra = {}) {
  const notifications = createNotifications(doc, {
    delayMs: extra.delayMs ?? 4000,
    setTimeout: extra.setTimeout || (() => 1),
    clearTimeout: extra.clearTimeout || (() => {}),
    setIconButton(button, _icon, label) {
      button.label = label;
      button.setAttribute("aria-label", label);
      button.title = label;
    },
  });
  const activity = createImageActivity(doc, backend, {
    copy: extra.copy || (() => STRINGS["en-US"]),
    currentChat: extra.currentChat || (() => "a"),
    chatName: extra.chatName || (() => "Helena"),
    error: extra.error || (() => {}),
    galleryAdded: extra.galleryAdded,
    inline: extra.inline,
    notifications,
  });
  return { activity, notifications };
}

describe("notifications", () => {
  test("times each severity independently and keeps errors until dismissed", () => {
    const doc = fakeFeatureDom();
    const timers = [];
    const notes = createNotifications(doc, {
      setTimeout(fn, ms) { timers.push({fn, ms}); return timers.length; },
      setIconButton() {},
    });
    for (const kind of ["success","info","warning","error"]) notes.temporary(kind, null, {kind});
    assert.deepEqual(timers.map(timer => timer.ms), [4000, 7000, 12000]);
    timers.forEach(timer => timer.fn());
    assert.deepEqual(noticeStack(doc), ["error"]);
  });

  test("shows a temporary notice and a running job at the bottom", () => {
    const html = renderedPage();
    assert.match(html, /id="app-notifications"/);
    assert.doesNotMatch(html, /id="image-activity"/);
    assert.doesNotMatch(html, /id="chat-image-activity"/);
    assert.equal(isRunningNotice("Generate..."), true);
    assert.equal(isRunningNotice("Saved"), false);
    assert.equal(TEMPORARY_MS, 4000);
    const css = readFileSync(join(root, "styles.css"), "utf8");
    assert.match(css, /\.app-notifications \{[^}]*left: var\(--space-4\);/s);
    assert.doesNotMatch(css, /\.app-notifications \{[^}]*left: 50%;/s);
    assert.match(css, /\.app-notification\.is-new \{[^}]*animation: app-notification-in/s);
    assert.doesNotMatch(css, /\.app-notification \{[^}]*animation: app-notification-in/s);
    const timers = [];
    const doc = fakeFeatureDom();
    const notes = createNotifications(doc, {
      delayMs: 20,
      setTimeout(fn, ms) {
        const timer = { fn, ms };
        timers.push(timer);
        return timer;
      },
      clearTimeout(timer) {
        const index = timers.indexOf(timer);
        if (index >= 0) timers.splice(index, 1);
      },
      setIconButton(button, _icon, label) { button.setAttribute("aria-label", label); },
    });
    notes.temporary("Saved");
    assert.deepEqual(noticeStack(doc), ["Saved"]);
    const closeSaved = doc.getElementById("app-notifications").children[0].children.find((node) => String(node.id).startsWith("close-"));
    assert.equal(closeSaved.getAttribute("aria-label"), "Close");
    notes.setRunning("progress", { text: "Download model...", busy: true });
    assert.deepEqual(noticeStack(doc), ["Saved", "Download model..."]);
    assert.equal(doc.getElementById("app-notifications").children[1].children.some((node) => String(node.id).startsWith("close-")), false);
    assert.equal(notes.runningText("progress"), "Download model...");
    notes.setRunning("progress", { text: "Download model... 2", busy: true });
    assert.deepEqual(noticeStack(doc), ["Saved", "Download model... 2"]);
    const progressRow = doc.getElementById("app-notifications").children[1];
    notes.setRunning("progress", { text: "Download model... 3", busy: true });
    assert.equal(doc.getElementById("app-notifications").children[1], progressRow);
    assert.equal(noticeLabel(progressRow), "Download model... 3");
    notes.setRunning("progress", { text: "Download model... 2", busy: true });
    notes.setRunning("image", {
      text: "Generating image",
      busy: true,
      stoppable: true,
      stopId: "stop-image",
      stopLabel: "Stop image generation",
      onStop() { notes.temporary("stopped"); },
    });
    assert.deepEqual(noticeStack(doc), ["Saved", "Download model... 2", "Generating image"]);
    const stop = doc.getElementById("stop-image");
    assert.equal(stop.getAttribute("aria-label"), "Stop image generation");
    assert.equal(doc.getElementById("app-notifications").children[2].children.some((node) => String(node.id).startsWith("close-")), false);
    stop.dispatch("click");
    assert.deepEqual(noticeStack(doc), ["Saved", "Download model... 2", "Generating image", "stopped"]);
    const closeStopped = doc.getElementById("app-notifications").children[3].children.find((node) => String(node.id).startsWith("close-"));
    closeStopped.dispatch("click");
    assert.deepEqual(noticeStack(doc), ["Saved", "Download model... 2", "Generating image"]);
    notes.setRunning("image", { text: "", stoppable: true });
    notes.clearRunning("progress");
    notes.finish("missing");
    notes.temporary("");
    notes.clearRunning("missing");
    assert.equal(notes.runningText("missing"), "");
    assert.deepEqual(noticeStack(doc), ["Saved"]);
    const savedTimer = timers.shift();
    savedTimer.fn();
    savedTimer.fn();
    assert.equal(doc.getElementById("app-notifications").hidden, true);
    assert.equal(notes.temporaryText(), "");
    notes.temporary("Hello");
    timers.shift().fn();
    assert.equal(notes.temporaryText(), "");
    const missing = createNotifications({ getElementById: () => null, createElement: () => ({}) }, {
      setTimeout() { return 1; },
      clearTimeout() {},
    });
    missing.temporary("x");
    missing.render();
    const bare = createNotifications(doc, {
      setTimeout() { return 1; },
      clearTimeout() {},
    });
    bare.setRunning("", { text: "Nope" });
    bare.setRunning("plain", { text: "Working" });
    assert.equal(noticeTextOf(doc, "running"), "Working");
    bare.setRunning("quiet", { text: "Hold", stoppable: true });
    const quiet = doc.getElementById("stop-quiet");
    quiet.dispatch("click");
    bare.clearRunning("quiet");
    bare.finish("plain", "Done");
    assert.equal(noticeTextOf(doc, "temporary"), "Done");
    assert.deepEqual(bare.stack(), ["Done"]);
    const closeDone = doc.getElementById("app-notifications").children[0].children.find((node) => String(node.id).startsWith("close-"));
    closeDone.dispatch("click");
    assert.equal(doc.getElementById("app-notifications").hidden, true);
  });

  test("gives a temporary notice a link beside its Close icon", async () => {
    const doc = fakeFeatureDom();
    const timers = [];
    const notes = createNotifications(doc, {
      setTimeout(fn, ms) { timers.push({ fn, ms }); return timers.length; },
      clearTimeout() {},
      setIconButton(button, _icon, label) { button.setAttribute("aria-label", label); },
    });
    const opened = [];
    const link = { href: "storyloom://models/downloads", label: "View download", open: (href) => opened.push(href) };
    notes.temporary("Download started: tiny", link);
    notes.render();
    const host = doc.getElementById("app-notifications");
    const row = host.children[0];
    assert.equal(row.dataset.kind, "temporary");
    assert.deepEqual(row.children.map((node) => node.tag), ["span", "a", "button"]);
    const anchor = row.children[1];
    assert.equal(anchor.getAttribute("href"), link.href);
    assert.equal(anchor.textContent, "View download");
    assert.equal(timers[0].ms, TEMPORARY_MS);
    let stopped = false;
    await anchor.dispatch("click", { stopPropagation() { stopped = true; } });
    assert.ok(stopped);
    assert.deepEqual(opened, [link.href]);
    assert.equal(host.hidden, true);
    notes.temporary("Again", link);
    host.children[0].children[2].dispatch("click");
    assert.equal(host.hidden, true);
    notes.temporary("Later", link);
    timers.at(-1).fn();
    assert.equal(host.hidden, true);
    assert.equal(opened.length, 1);
    const app = readFileSync(join(root, "app.js"), "utf8");
    assert.doesNotMatch(app, /setStatus\(`\$\{\w+\(?\)?\.download\}/);
    assert.match(app, /announceDownload\(repo\)/);
  });
});

describe("image generation status", () => {
  test("chat image progress follows its own composer when switching chats", async () => {
    const doc = fakeFeatureDom();
    let chat = "a", job, finish;
    const backend = {preview:true, invoke: () => new Promise(resolve => {finish = resolve;})};
    const { activity } = imageHarness(doc, backend, {
      currentChat: () => chat,
      inline: state => {job = state;},
    });
    const running = activity.run("request_chat_image", {id:"a"});
    assert.equal(job.text, "Preparing image");
    assert.equal(typeof job.stop, "function");
    chat = "b";
    activity.render();
    assert.equal(job, null);
    chat = "a";
    activity.render();
    assert.equal(job.text, "Preparing image");
    finish();
    await running;
    assert.equal(job, null);
  });
  test("shows chat progress until the image is rendered and stops only the image", async () => {
    const doc = fakeFeatureDom();
    const copy = STRINGS["en-US"];
    let chat = "a";
    let status = { active: false };
    let finish;
    const calls = [];
    const backend = {
      preview: true,
      invoke(command) {
        calls.push(command);
        if (command === "image_generation_status") return Promise.resolve(status);
        if (command === "request_chat_image") return new Promise((resolve) => { finish = resolve; });
        return Promise.resolve();
      },
    };
    const { activity } = imageHarness(doc, backend, {
      copy: () => copy, currentChat: () => chat, chatName: () => "Helena",
    });
    let rendered = false;
    const running = activity.run("request_chat_image", { id: "a" }, async () => {
      assert.equal(noticeTextOf(doc, "running"), "Helena: Stopping image generation");
      rendered = true;
    });
    assert.equal(noticeTextOf(doc, "running"), "Preparing image");
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "Preparing image");
    status = { active: true, source: "chat", phase: "generating" };
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "Generating image");
    status = { ...status, step: 3, total: 35 };
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "Generating image, step 3 of 35");
    chat = "b";
    activity.render();
    assert.equal(noticeTextOf(doc, "running"), "Helena: Generating image, step 3 of 35");
    const stop = doc.getElementById("stop-image");
    assert.equal(stop.getAttribute("aria-label"), "Stop image generation");
    await stop.dispatch("click");
    assert.equal(noticeTextOf(doc, "running"), "Helena: Stopping image generation");
    assert.equal(doc.getElementById("stop-image").disabled, true);
    await doc.getElementById("stop-image").dispatch("click");
    await activity.poll();
    assert.ok(calls.includes("stop_image_generation"));
    assert.ok(!calls.includes("stop_generate"));
    assert.equal(activity.hasIndependentImage(), true);
    await activity.run("generate_gallery_image", {}, async () => {});
    finish("done");
    assert.equal(await running, "done");
    assert.equal(rendered, true);
    assert.equal(noticeTextOf(doc, "running"), "");
    assert.equal(noticeTextOf(doc, "temporary"), "Image generated");
    const closeGenerated = doc.getElementById("app-notifications").children[0].children.find((node) => String(node.id).startsWith("close-"));
    assert.equal(closeGenerated.getAttribute("aria-label"), "Close");
    closeGenerated.dispatch("click");
    assert.equal(doc.getElementById("app-notifications").hidden, true);
  });

  test("updates a running notice when children is a live collection", () => {
    const doc = fakeFeatureDom();
    const notes = createNotifications(doc, {
      setIconButton(button, _icon, label) { button.setAttribute("aria-label", label); },
    });
    notes.setRunning("image", {
      text: "Generating image",
      busy: true,
      stoppable: true,
      stopId: "stop-image",
      stopLabel: "Stop image generation",
    });
    const row = doc.getElementById("app-notifications").children[0];
    const live = [...row.children];
    row.children = { length: live.length };
    live.forEach((node, index) => { row.children[index] = node; });
    notes.setRunning("image", {
      text: "Generating image 2",
      busy: true,
      stoppable: true,
      stopId: "stop-image",
      stopLabel: "Stop image generation",
    });
    assert.equal(notes.runningText("image"), "Generating image 2");
    assert.equal(row.children[1].textContent, "Generating image 2");
  });

  test("hides completed image status as soon as chat messages render", async () => {
    const doc = fakeFeatureDom();
    const pending = [];
    let status = { active: true, source: "chat", chat_id: "a", phase: "generating" };
    const { activity } = imageHarness(doc, {
      preview: true,
      invoke(command) {
        if (command === "image_generation_status") return Promise.resolve(status);
        return new Promise((resolve) => pending.push(resolve));
      },
    }, { chatName: () => "" });
    let release;
    const first = activity.run("request_chat_image", { id: "a" }, async () => {
      activity.chatRendered();
      assert.equal(noticeTextOf(doc, "running"), "");
      await new Promise((resolve) => { release = resolve; });
    });
    activity.chatRendered();
    assert.equal(noticeTextOf(doc, "running"), "Preparing image");
    pending[0]();
    await new Promise((resolve) => setImmediate(resolve));
    release();
    await first;
    assert.equal(noticeTextOf(doc, "running"), "");
    assert.equal(noticeTextOf(doc, "temporary"), "Image generated");
    const second = activity.run("request_chat_image", { id: "a" });
    assert.equal(noticeTextOf(doc, "running"), "Preparing image");
    pending[1]();
    await second;
    assert.equal(noticeTextOf(doc, "running"), "");
    assert.equal(noticeTextOf(doc, "temporary"), "Image generated");

    activity.replyCompleted();
    activity.watchReply(true);
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "Generating image");
    activity.replyCompleted();
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "Generating image");
    activity.chatRendered();
    assert.equal(noticeTextOf(doc, "running"), "");
    status = { active: false };
    await activity.poll();
    activity.watchReply(false);
    activity.replyCompleted();
    assert.equal(activity.hasIndependentImage(), false);
  });

  test("refreshes the gallery each time another image finishes", async (context) => {
    context.mock.timers.enable({ apis: ["setInterval"] });
    const doc = fakeFeatureDom();
    let status = { active: false };
    let finish;
    let added = 0;
    const backend = {
      preview: false,
      async invoke(command) {
        if (command === "image_generation_status") return status;
        return new Promise((resolve) => { finish = resolve; });
      },
    };
    const { activity } = imageHarness(doc, backend, { galleryAdded: () => { added += 1; } });
    const step = async (image_index) => {
      status = { active: true, source: "gallery", phase: "generating", image_index, image_count: 3 };
      await activity.poll();
      return added;
    };
    const job = activity.run("generate_gallery_image", { count: 3 });
    assert.equal(await step(1), 0);
    assert.equal(await step(2), 1);
    assert.equal(await step(2), 1);
    assert.equal(await step(3), 2);
    finish([]);
    await job;
    activity.watchReply(true);
    status = { active: false };
    await activity.poll();
    assert.equal(await step(1), 2);
    assert.equal(await step(2), 3);
    activity.watchReply(false);
  });

  test("keeps gallery status separate and handles reply images and errors", async (context) => {
    context.mock.timers.enable({ apis: ["setInterval"] });
    const doc = fakeFeatureDom();
    let copy = STRINGS["en-US"];
    let status = { active: false };
    let failPoll = false;
    let failStop = false;
    let finish;
    const errors = [];
    const backend = {
      preview: false,
      async invoke(command) {
        if (command === "image_generation_status") {
          if (failPoll) throw new Error("poll failed");
          return status;
        }
        if (command === "stop_image_generation") {
          if (failStop) throw new Error("stop failed");
          return;
        }
        return new Promise((resolve, reject) => { finish = { resolve, reject }; });
      },
    };
    const { activity } = imageHarness(doc, backend, {
      copy: () => copy, chatName: () => "", error: (e) => errors.push(e),
    });
    const gallery = activity.run("generate_gallery_image", {});
    assert.equal(noticeTextOf(doc, "running"), "Preparing image");
    copy = STRINGS["pt-BR"];
    activity.render();
    assert.equal(noticeTextOf(doc, "running"), "Preparando imagem");
    failStop = true;
    await doc.getElementById("stop-image").dispatch("click");
    assert.deepEqual(errors, ["Error: stop failed"]);
    assert.equal(doc.getElementById("stop-image").disabled, false);
    finish.reject(new Error("failed"));
    await assert.rejects(gallery, /failed/);
    assert.equal(noticeTextOf(doc, "running"), "");
    assert.equal(doc.getElementById("stop-image"), null);

    copy = STRINGS["en-US"];
    activity.watchReply(true);
    status = { active: true, source: "gallery", phase: "generating" };
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "");
    status = { active: true, source: "chat", chat_id: "a", phase: "preparing" };
    context.mock.timers.tick(400);
    await Promise.resolve();
    await Promise.resolve();
    assert.equal(noticeTextOf(doc, "running"), "Preparing image");
    status = { ...status, phase: "generating", step: 1, total: 4 };
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "Generating image, step 1 of 4");
    failPoll = true;
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "Generating image, step 1 of 4");
    failPoll = false;
    status = { active: false };
    await activity.poll();
    assert.equal(noticeTextOf(doc, "running"), "");
    assert.equal(noticeTextOf(doc, "temporary"), "Image generated");
    activity.watchReply(false);

    const model = activity.run("generate_image", {});
    const first = activity.poll();
    await activity.poll();
    finish.resolve();
    await model;
    const batch = activity.run("generate_gallery_image", { count: 3 });
    assert.equal(noticeTextOf(doc, "running"), "Image 1 of 3 · Preparing image");
    finish.resolve("done");
    await batch;
    assert.equal(activity.hasIndependentImage(), false);
    await first;
    assert.equal(noticeTextOf(doc, "temporary"), "Image generated");
    assert.equal(imageProgressText(null, copy), "Preparing image");
    assert.equal(imageProgressText({ phase: "waiting" }, STRINGS["en-US"]), "Waiting for other model work");
    assert.equal(imageProgressText({ phase: "waiting-memory" }, STRINGS["en-US"]), "Waiting for available memory");
    assert.equal(imageProgressText({ phase: "waiting" }, STRINGS["pt-BR"]), "Aguardando outros trabalhos do modelo");
    assert.equal(imageProgressText({ phase: "waiting-memory" }, STRINGS["pt-BR"]), "Aguardando memória disponível");
    assert.equal(imageProgressText({ phase: "generating", step: 1, total: 4 }, STRINGS["pt-BR"]),
      "Gerando imagem, etapa 1 de 4");
    assert.equal(imageProgressText({ phase: "preparing", image_index: 2, image_count: 3 }, STRINGS["en-US"]), "Image 2 of 3 · Preparing image");
    assert.equal(imageProgressText({ phase: "preparing", image_count: 3 }, STRINGS["pt-BR"]), "Imagem 1 de 3 · Preparando imagem");
  });
});

describe("chat media viewer", () => {
  test("opens images, zooms, and restores focus when closed", async () => {
    assert.deepEqual(messageMedia({}), []);
    assert.deepEqual(messageMedia({ image_path: "a.png" }), [{ kind: "image", path: "a.png" }]);
    assert.deepEqual(messageMedia({ image_path: "a.WAV?x=1", audio_path: "b.mp3", video_path: "c.mp4" }).map((m) => m.kind),
      ["audio", "audio", "video"]);
    assert.equal(messageMedia({ image_path: "clip.webm" })[0].kind, "video");
    assert.equal(formatMediaTime(NaN), "0:00");
    assert.equal(formatMediaTime(65), "1:05");

    const doc = fakeFeatureDom();
    const copy = STRINGS["en-US"];
    const viewer = createMediaViewer(doc, { copy: () => copy, source: (path) => `asset:${path}` });
    const dialog = doc.getElementById("chat-media-viewer");
    const thumb = viewer.thumbnail({ kind: "image", path: "a.png" });
    assert.equal(thumb.getAttribute("aria-label"), "Open image");
    thumb.block = { dataset: { messageId: "m1" } };
    await thumb.dispatch("click");
    assert.equal(dialog.open, true);
    const image = dialog.children[1].children[0];
    assert.equal(image.src, "asset:a.png");
    image.naturalWidth = 1000;
    image.naturalHeight = 800;
    await image.dispatch("load");
    assert.equal(image.style.width, "500px");
    await doc.getElementById("media-zoom-in").dispatch("click");
    assert.equal(image.style.width, "750px");
    await doc.getElementById("media-zoom-out").dispatch("click");
    assert.equal(image.style.width, "500px");
    for (let i = 0; i < 7; i++) await doc.getElementById("media-zoom-in").dispatch("click");
    assert.equal(doc.getElementById("media-zoom-in").disabled, true);
    dialog.children[1].scrollWidth = 0;
    dialog.children[1].scrollHeight = 0;
    await doc.getElementById("media-zoom-fit").dispatch("click");
    assert.equal(image.style.width, "500px");
    await image.dispatch("error");
    assert.equal(dialog.children[3].hidden, false);

    await dialog.dispatch("click", { target: image });
    await dialog.dispatch("click", { clientX: 20, clientY: 20 });
    assert.equal(dialog.open, true);
    await dialog.dispatch("click", { clientX: 0, clientY: 20 });
    assert.equal(dialog.open, false);
    assert.equal(thumb.focused, true);

    await thumb.dispatch("click");
    thumb.isConnected = false;
    const replacement = doc.createElement("button");
    doc.blocks = [
      { dataset: { messageId: "other" } },
      { dataset: { messageId: "m1" }, querySelector: () => replacement },
    ];
    await dialog.dispatch("cancel");
    assert.equal(replacement.focused, true);

    await thumb.dispatch("click");
    doc.blocks = [];
    await doc.getElementById("close-chat-media").dispatch("click");
    thumb.block = null;
    await thumb.dispatch("click");
    viewer.close();
  });

  for (const kind of ["audio", "video"]) {
    test(`plays, pauses, and seeks ${kind}`, async () => {
      const doc = fakeFeatureDom();
      const copy = STRINGS["pt-BR"];
      const viewer = createMediaViewer(doc, { copy: () => copy, source: (path) => path });
      const dialog = doc.getElementById("chat-media-viewer");
      const thumb = viewer.thumbnail({ kind, path: kind === "audio" ? "a.wav" : "a.mp4" });
      assert.equal(thumb.getAttribute("aria-label"), kind === "audio" ? "Abrir áudio" : "Abrir vídeo");
      await thumb.dispatch("click");
      const media = dialog.children[1].children.find((node) => node.tag === kind);
      const play = doc.getElementById("media-play");
      const pause = doc.getElementById("media-pause");
      const seek = doc.getElementById("media-seek");
      assert.equal(play.getAttribute("aria-label"), "Reproduzir");
      assert.equal(pause.getAttribute("aria-label"), "Pausar");
      assert.equal(seek.disabled, true);
      media.duration = 20;
      await media.dispatch("loadedmetadata");
      assert.equal(seek.disabled, false);
      await play.dispatch("click");
      await media.dispatch("play");
      assert.equal(media.paused, false);
      assert.equal(pause.disabled, false);
      seek.value = "12";
      await seek.dispatch("input");
      assert.equal(media.currentTime, 12);
      assert.equal(seek.getAttribute("aria-valuetext"), "0:12 / 0:20");
      await pause.dispatch("click");
      await media.dispatch("pause");
      assert.equal(media.paused, true);
      media.play = () => Promise.reject(new Error("cannot play"));
      await play.dispatch("click");
      assert.equal(dialog.children[3].hidden, false);
      media.play = () => undefined;
      await play.dispatch("click");
      await media.dispatch("error");
      viewer.open({ kind, path: "next" }, thumb);
      assert.equal(media.loaded, true);
      viewer.close();
    });
  }
});

describe("response settings", () => {
  function fixture() {
    class Node {
      constructor(tag) {
        this.tag = tag;
        this.children = [];
        this.attributes = {};
        this.listeners = {};
        this.textContent = "";
        this.value = "";
      }
      append(child) { this.children.push(child); }
      replaceChildren(...children) { this.children = children; }
      setAttribute(name, value) { this.attributes[name] = value; }
      addEventListener(name, listener) { this.listeners[name] = listener; }
      fire(name, value) {
        if (value !== undefined) this.value = value;
        this.listeners[name]();
      }
    }
    const container = new Node("div");
    const error = new Node("p");
    error.id = "response-settings-error";
    error.hidden = true;
    const find = (node, id) => {
      if (node.id === id) return node;
      for (const child of node.children) {
        const found = find(child, id);
        if (found) return found;
      }
      return null;
    };
    const document = {
      createElement: (tag) => new Node(tag),
      getElementById: (id) => (id === error.id ? error : find(container, id)),
    };
    const backend = createPreviewBackend();
    let language = "en-US";
    const editor = createResponseSettings({
      document,
      container,
      backend,
      copy: () => stringsFor(language, "en-US"),
    });
    return {
      editor,
      backend,
      get: document.getElementById,
      translate(next) {
        language = next;
        editor.translate();
      },
    };
  }

  test("edits, saves, and translates response formats and lengths", async () => {
    const f = fixture();
    f.translate("en-US");
    assert.equal(f.editor.validate(), null);
    assert.equal(await f.editor.save(), false);
    await Promise.all([f.editor.load(), f.editor.load()]);
    assert.equal(f.get("response-format").value, "long-text");
    assert.equal(f.get("response-length").value, "normal");
    assert.deepEqual(
      ["short", "normal", "long", "longest"].map((length) => f.get(`response-0-${length}`).value),
      ["80", "160", "280", "360"],
    );
    assert.deepEqual(
      ["short", "normal", "long", "longest"].map((length) => f.get(`response-1-${length}`).value),
      ["400", "900", "1600", "2200"],
    );
    assert.equal(await f.editor.save(), false);

    f.get("response-format").fire("change", "sms");
    f.get("response-length").fire("change", "long");
    f.get("response-style-0").fire("input", "Write a quick note.");
    f.get("response-0-long").fire("input", "");
    assert.equal(f.get("response-length").children[2].textContent, "Long");
    f.get("response-0-long").fire("input", "300");
    assert.match(f.get("response-length").children[2].textContent, /300 characters/);
    assert.equal(f.editor.dirty(), true);
    f.translate("pt-BR");
    assert.equal(f.get("response-style-0").value, "Write a quick note.");
    assert.equal(f.get("response-format").children[0].textContent, "Texto no estilo SMS");
    assert.equal(await f.editor.save(), true);
    assert.equal(f.editor.dirty(), false);
    const saved = await f.backend.invoke("get_response_settings");
    assert.equal(saved.selected_format, "sms");
    assert.equal(saved.selected_length, "long");
    assert.equal(saved.formats[0].style, "Write a quick note.");
    assert.equal(saved.formats[0].lengths[2].characters, 300);
    assert.equal((await f.backend.invoke("get_settings")).conversation_style, "short");
  });

  test("rejects blank styles and invalid character targets", async () => {
    const f = fixture();
    await f.editor.load();
    f.get("response-style-1").fire("input", " ");
    await assert.rejects(f.editor.save(), (err) => err.responseSettings === true);
    assert.equal(f.get("response-settings-error").hidden, false);
    f.get("response-style-1").fire("input", "Write a longer reply.");
    for (const invalid of ["", "0", "10001", "1.5", "-2"]) {
      f.get("response-1-short").fire("input", invalid);
      assert.throws(() => f.editor.validate(), /whole number/);
    }
    f.get("response-1-short").fire("input", "450");
    assert.equal(f.editor.validate(), null);
    assert.equal(f.get("response-settings-error").hidden, true);
  });

  test("keeps unsaved edits when the conversation style changes", async () => {
    const f = fixture();
    await f.editor.load();
    f.get("response-style-0").fire("input", "Short note.");
    await f.backend.invoke("save_settings", { settings: { conversation_style: "short" } });
    await f.editor.load();
    assert.equal(f.get("response-format").value, "sms");
    assert.equal(f.get("response-style-0").value, "Short note.");
    await f.editor.load();

    f.get("response-format").fire("change", "long-text");
    await f.editor.load();
    assert.equal(f.get("response-format").value, "long-text");
    await f.editor.save();
    assert.equal((await f.backend.invoke("get_settings")).conversation_style, "long");

    await f.backend.invoke("save_settings", { settings: { conversation_style: "short" } });
    await f.editor.load();
    assert.equal(f.get("response-format").value, "sms");
    await f.backend.invoke("save_settings", { settings: { conversation_style: "long" } });
    await f.editor.load();
    assert.equal(f.get("response-format").value, "long-text");
  });

  test("displays user-defined formats and fails to load cleanly", async () => {
    const f = fixture();
    const value = await f.backend.invoke("get_response_settings");
    value.formats.push({ ...structuredClone(value.formats[1]), id: "letter", name: "Letter", built_in: false });
    value.selected_format = "letter";
    await f.backend.invoke("save_response_settings", { response: value });
    await f.editor.load();
    assert.equal(f.get("response-format").value, "letter");
    assert.equal(f.get("response-format").children[2].textContent, "Letter");
    assert.equal(formatName(value.formats[2], stringsFor("en-US", "en-US")), "Letter");
    assert.equal(lengthName("custom", stringsFor("en-US", "en-US")), "custom");

    const failing = createResponseSettings({
      document: {},
      container: {},
      backend: { invoke: async () => { throw new Error("unavailable"); } },
      copy: () => stringsFor("en-US", "en-US"),
    });
    await assert.rejects(failing.load(), /unavailable/);
    assert.deepEqual(SETTINGS_CATEGORIES.responses, ["responses"]);
  });
});

describe("gallery references", () => {
  test("reorders references by dragging, including the avatar", () => {
    const order = reorderGallery(["a","b","c"], "c", "a", false);
    assert.deepEqual(order, ["c","a","b"]);
    assert.deepEqual(galleryOrder([{id:"new"},{id:"b"},{id:"c"}],order).map(r=>r.id), ["new","c","b"]);
    assert.deepEqual(orderedReferences(null), []);
    assert.deepEqual(orderedReferences(["a", "", "avatar", "a", "b"]), ["a", "avatar", "b"]);
    assert.doesNotMatch(readFileSync(join(root, "app.js"), "utf8"), /galleryMoveEarlier|galleryMoveLater|shiftReference/);
    assert.deepEqual(moveReference(["a"], "b", "reference"), ["a", "b"]);
    assert.deepEqual(moveReference(["avatar", "a", "b"], "b", "reference", "avatar"), ["b", "avatar", "a"]);
    assert.deepEqual(moveReference(["a", "b", "c"], "a", "reference", "c", true), ["b", "c", "a"]);
    assert.deepEqual(moveReference(["a", "b"], "a", "reference", "a"), ["a", "b"]);
    assert.deepEqual(moveReference(["a"], "b", "reference", "b"), ["a", "b"]);
    assert.deepEqual(moveReference(["a"], "b", "reference", "missing"), ["a", "b"]);
    assert.deepEqual(moveReference(["a", "b"], "avatar", "reference", "b", true), ["a", "b", "avatar"]);
    assert.deepEqual(moveReference(["avatar", "a"], "avatar", "all"), ["a"]);
  });

  test("reports which reference photos were used", () => {
    const copy = STRINGS["en-US"];
    assert.equal(referenceText(null, copy), "");
    assert.equal(referenceText({ used: [], total: 1 }, copy), copy.referencesNone);
    assert.equal(referenceText({ used: [], total: 1, missing_projector: true }, copy), copy.referencesMissingProjector);
    const used = [
      { id: "avatar", path: "/a.png", label: "" },
      { id: "1", path: "/b.png", label: "Harbor\nsecond line" },
      { id: "2", path: "/c.png", label: "x".repeat(100) },
      { id: "3", path: "/folder/d.png", label: "" },
    ];
    const text = referenceText({ used, total: 5 }, copy);
    assert.match(text, /first 4 of 5/);
    assert.match(text, /1\. Avatar; 2\. Harbor; 3\. x+\.\.\.; 4\. d\.png/);
    assert.equal(referenceText({ used: used.slice(0, 1), total: 1 }, STRINGS["pt-BR"]), "Referências usadas: 1. Avatar");
  });

  test("uploads images and saves reference order in the preview backend", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const png = new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])], "a.png", { type: "image/png" });
    const data = await galleryUploadData(png, {});
    const first = await backend.invoke("upload_gallery_image", { profile_id: "ai-mara", name: "a.png", data });
    const second = await backend.invoke("upload_gallery_image", { profile_id: "ai-mara", name: "b.jpg", data: [255, 216, 255] });
    const gif = await backend.invoke("upload_gallery_image", { profile_id: "ai-mara", data: [71, 73, 70] });
    const bmp = await backend.invoke("upload_gallery_image", { profile_id: "ai-mara", name: "c.bmp", data: [66, 77] });
    assert.match(first.path, /^data:image\/png/);
    assert.match(second.path, /^data:image\/jpeg/);
    assert.match(gif.path, /^data:image\/gif/);
    assert.match(bmp.path, /^data:image\/bmp/);
    await assert.rejects(backend.invoke("upload_gallery_image", { profile_id: "gone", data }));
    await assert.rejects(backend.invoke("upload_gallery_image", { profile_id: "ai-mara" }));
    const saved = await backend.invoke("set_gallery_references", { profile_id: "ai-mara", ids: [second.id, first.id] });
    assert.deepEqual(saved.base_image_ids, [second.id, first.id]);
    await assert.rejects(backend.invoke("set_gallery_references", { profile_id: "ai-mara", ids: ["avatar"] }));
    await assert.rejects(backend.invoke("set_gallery_references", { profile_id: "gone", ids: [] }));
    assert.deepEqual((await backend.invoke("set_gallery_references", { profile_id: "ai-mara" })).base_image_ids, []);
    assert.deepEqual(await backend.invoke("image_reference_reports"), {});
    const page = renderedPage();
    assert.doesNotMatch(page, /gallery-used-references/);
    assert.match(page, /id="gallery-grid"[\s\S]*id="gallery-prompt"[\s\S]*id="profile-panel-options"/);
    await assert.rejects(galleryUploadData({ size: 31 * 1024 * 1024 }, {}), /too-large/);

    const webp = new File([new Uint8Array([...Buffer.from("RIFF"), 0, 0, 0, 0, ...Buffer.from("WEBP")])], "a.webp");
    let closed = 0;
    let fail = false;
    const doc = {
      defaultView: { createImageBitmap: async () => ({ width: 2, height: 3, close() { closed += 1; } }) },
      createElement: () => ({
        getContext: () => ({ drawImage() {} }),
        toBlob: (done) => done(fail ? null : new Blob([new Uint8Array([1, 2, 3])])),
      }),
    };
    assert.deepEqual(await galleryUploadData(webp, doc), [1, 2, 3]);
    fail = true;
    await assert.rejects(galleryUploadData(webp, doc), /WebP conversion failed/);
    assert.equal(closed, 2);
  });

  test("drags gallery images between groups and cancels interrupted drags", () => {
    class Element {
      constructor(classes = "", parent = null) {
        this.classes = new Set(classes.split(" ").filter(Boolean));
        this.parentElement = parent;
        this.children = [];
        this.dataset = {};
        this.style = {};
        this.listeners = {};
        this.scrollTop = 0;
        this.scrollHeight = 100;
        this.clientHeight = 100;
        this.classList = {
          add: (name) => this.classes.add(name),
          remove: (...names) => names.forEach((name) => this.classes.delete(name)),
        };
        if (parent) parent.children.push(this);
      }
      matches(selector) {
        return selector.split(",").some((part) => {
          part = part.trim();
          if (part === "[data-gallery-group]") return Boolean(this.dataset.galleryGroup);
          return this.classes.has(part.slice(1));
        });
      }
      contains(node) {
        for (let current = node; current; current = current.parentElement) {
          if (current === this) return true;
        }
        return false;
      }
      closest(selector) {
        for (let node = this; node; node = node.parentElement) {
          if (node.matches(selector)) return node;
        }
        return null;
      }
      querySelector(selector) { return this.querySelectorAll(selector)[0] || null; }
      querySelectorAll(selector) {
        return this.children.flatMap((child) => [
          ...(child.matches(selector) ? [child] : []),
          ...child.querySelectorAll(selector),
        ]);
      }
      addEventListener(type, fn) { (this.listeners[type] ||= []).push(fn); }
      removeEventListener(type, fn) { this.listeners[type] = (this.listeners[type] || []).filter((item) => item !== fn); }
      fire(type, event = {}) {
        const e = { type, button: 0, pointerId: 1, preventDefault() { this.defaultPrevented = true; }, stopPropagation() { this.stopped = true; }, ...event };
        for (const fn of [...(this.listeners[type] || [])]) fn(e);
        return e;
      }
      append(child) { this.children.push(child); child.parentElement = this; }
      remove() { this.parentElement.children = this.parentElement.children.filter((child) => child !== this); }
      getBoundingClientRect() { return { left: 0, width: 100 }; }
    }

    const body = new Element("body");
    const scroller = new Element("scroller", body);
    const panel = new Element("panel", scroller);
    const all = new Element("group", panel);
    const reference = new Element("group", panel);
    all.dataset.galleryGroup = "all";
    reference.dataset.galleryGroup = "reference";
    const card = new Element("gallery-card", all);
    Object.assign(card.dataset, { referenceId: "a", profileId: "p", draggable: "true" });
    const image = new Element("img", card);
    image.src = "a.png";
    const actions = new Element("gallery-card-actions", card);
    const target = new Element("gallery-card", reference);
    Object.assign(target.dataset, { referenceId: "b", profileId: "p", draggable: "true" });
    const doc = new Element("document");
    doc.body = body;
    doc.createElement = (tag) => new Element(tag);
    let hit = reference;
    doc.elementFromPoint = () => hit;
    let tick = null;
    const win = {
      innerHeight: 800,
      scrolled: 0,
      setInterval(fn) { tick = fn; return 1; },
      clearInterval() { tick = null; },
      setTimeout(fn) { this.timeout = fn; },
      getComputedStyle(node) { return { overflowY: node === scroller ? "auto" : "visible" }; },
      scrollBy(x, y) { this.scrolled += y; },
    };
    doc.defaultView = win;
    panel.ownerDocument = doc;
    const drops = [];
    bindGalleryDragging(panel, (...args) => drops.push(args));

    const start = (targetNode = image) => panel.fire("pointerdown", { target: targetNode, clientX: 10, clientY: 100 });
    start(image);
    doc.fire("pointermove", { clientX: 12, clientY: 100 });
    doc.fire("pointerup", { clientX: 12, clientY: 100 });
    assert.equal(drops.length, 0);

    hit = target;
    start();
    doc.fire("pointermove", { pointerId: 2, clientX: 80, clientY: 100 });
    doc.fire("pointermove", { clientX: 80, clientY: 100 });
    assert.equal(target.classes.has("drop-after"), true);
    doc.fire("pointermove", { clientX: 20, clientY: 10 });
    assert.equal(target.classes.has("drop-before"), true);
    tick();
    assert.equal(win.scrolled, -18);
    scroller.scrollHeight = 500;
    doc.fire("pointermove", { clientX: 20, clientY: 790 });
    tick();
    assert.equal(scroller.scrollTop, 18);
    doc.fire("pointermove", { clientX: 20, clientY: 300 });
    tick();
    doc.fire("pointerup", { pointerId: 2 });
    doc.fire("pointerup", { clientX: 20, clientY: 300 });
    assert.deepEqual(drops.pop(), ["a", "reference", "b", false, "p"]);
    assert.equal(panel.fire("click").stopped, true);
    win.timeout();

    hit = all;
    start();
    doc.fire("pointermove", { clientX: 50, clientY: 300 });
    doc.fire("pointerup", { clientX: 50, clientY: 300 });
    assert.equal(drops.length, 0);

    hit = reference;
    start(target);
    doc.fire("pointermove", { clientX: 50, clientY: 300 });
    doc.fire("keydown", { key: "Enter" });
    doc.fire("keydown", { key: "Escape" });
    assert.equal(drops.length, 0);

    start(target);
    doc.fire("pointermove", { clientX: 50, clientY: 300 });
    doc.fire("pointercancel", { pointerId: 2 });
    doc.fire("pointercancel", { pointerId: 1 });

    hit = null;
    start(target);
    doc.fire("pointermove", { clientX: 50, clientY: 300 });
    doc.fire("pointerup", { clientX: 50, clientY: 300 });
    assert.equal(drops.length, 0);

    start(actions);
    panel.fire("pointerdown", { target: image, button: 2 });
    start(panel);
    doc.fire("pointerup");
    assert.equal(panel.fire("dragstart", { target: image }).defaultPrevented, true);
    assert.equal(panel.fire("dragstart", { target: {} }).defaultPrevented, undefined);
  });
});

describe("shared media preview", () => {
  test("shows details, actions, help, and files in the shared viewer", async () => {
    const doc = fakeFeatureDom();
    const copy = STRINGS["en-US"];
    const opened = [];
    const viewer = createMediaViewer(doc, {
      copy: () => copy,
      source: (path) => `asset:${path}`,
      help: (topic, section) => opened.push([topic, section]),
    });
    const dialog = doc.getElementById("chat-media-viewer");
    const first = viewer.preview({
      kind: "image",
      path: "a.png",
      title: "Harbor",
      details: [
        { title: "", facts: [{ label: "Prompt", value: "A boat" }] },
        { title: "Generation", facts: [], note: "Nothing saved" },
      ],
      actions: [{ id: "delete-gallery-item", icon: "delete", label: "Delete photo", value: "delete" }],
    });
    assert.equal(doc.getElementById("chat-media-viewer-title").textContent, "Harbor");
    assert.equal(doc.getElementById("media-details"), null);
    assert.equal(dialog.children.some((node) => node.tag === "dl"), false);
    const info = doc.getElementById("media-details-open");
    const controls = dialog.children.find((node) => node.className === "media-viewer-controls");
    assert.equal(controls.children.at(-1), info);
    assert.equal(info.getAttribute("aria-label"), "Image details");
    await info.dispatch("click");
    const details = doc.getElementById("media-details");
    assert.equal(details.open, true);
    const [bar, body] = details.children;
    assert.equal(body.children[0].children[0].children[1].textContent, "A boat");
    assert.equal(body.children[1].textContent, "Generation");
    assert.equal(body.children[2].textContent, "Nothing saved");
    await doc.getElementById("close-media-details").dispatch("click");
    assert.equal(details.open, false);
    await info.dispatch("click");
    await details.dispatch("click", { clientX: 20, clientY: 20 });
    assert.equal(details.open, true);
    await details.dispatch("click", { clientX: 1, clientY: 1 });
    assert.equal(details.open, false);
    await info.dispatch("click");
    await details.dispatch("keydown", { key: "Tab" });
    assert.equal(details.open, true);
    await details.dispatch("keydown", { key: "Escape" });
    assert.equal(details.open, false);
    await info.dispatch("click");
    await details.dispatch("cancel");
    assert.equal(details.open, false);
    assert.equal(dialog.open, true);
    assert.equal(bar.children[0].textContent, "Image details");
    await info.dispatch("click");
    await doc.getElementById("delete-gallery-item").dispatch("click");
    assert.equal(await first, "delete");
    const helped = viewer.preview({ kind: "file", path: "a.txt", details: [] });
    await doc.getElementById("media-details-open").dispatch("click");
    await doc.getElementById("media-details").children[0].children[1].children[0].dispatch("click");
    assert.equal(await helped, null);
    assert.deepEqual(opened.pop(), ["gallery", "image-details"]);

    const second = viewer.preview({ kind: "file", path: "notes.txt", helpTopic: "gallery", helpSection: "how-to-use" });
    assert.equal(dialog.children[1].children[0].href, "asset:notes.txt");
    const replaced = viewer.preview({ kind: "file", path: "other.txt", title: "Other", helpTopic: "gallery", helpSection: "how-to-use" });
    assert.equal(await second, null);
    const header = dialog.children[0].children[1];
    await header.children[0].dispatch("click");
    assert.equal(await replaced, null);
    assert.deepEqual(opened, [["gallery", "how-to-use"]]);

    const audio = viewer.preview({ kind: "audio", path: "a.wav" });
    const media = dialog.children[1].children.find((node) => node.tag === "audio");
    const back = doc.getElementById("media-seek-back");
    const forward = doc.getElementById("media-seek-forward");
    assert.equal(forward.disabled, true);
    media.duration = 8;
    await media.dispatch("loadedmetadata");
    await forward.dispatch("click");
    assert.equal(media.currentTime, 5);
    await forward.dispatch("click");
    assert.equal(media.currentTime, 8);
    assert.equal(forward.disabled, true);
    await back.dispatch("click");
    assert.equal(media.currentTime, 3);
    viewer.close();
    assert.equal(await audio, null);
  });
});

class TestNode {
  constructor(tag) {
    this.tag = tag;
    this.children = [];
    this.attributes = {};
    this.listeners = {};
    this.textContent = "";
    this.value = "";
    const classes = new Set();
    this.classList = {
      add: (name) => classes.add(name),
      toggle: (name, on) => (on ? classes.add(name) : classes.delete(name)),
      contains: (name) => classes.has(name),
    };
  }
  append(child) { this.children.push(child); }
  replaceChildren(...children) { this.children = children; }
  setAttribute(name, value) { this.attributes[name] = value; }
  addEventListener(name, listener) { this.listeners[name] = listener; }
  click() { return this.listeners.click(); }
  focus() { this.focused = true; }
  find(id) {
    if (this.id === id) return this;
    for (const child of this.children) {
      const found = child.find(id);
      if (found) return found;
    }
    return null;
  }
}

describe("helper debugging", () => {
  test("is off by default and manages the helper when on", async () => {
    const backend = createPreviewBackend();
    const settings = await backend.invoke("get_settings");
    assert.equal(settings.helper_debug, false);
    await assert.rejects(async () => backend.invoke("helper_debug", { request: { action: "read" } }));
    assert.equal(JSON.parse(withHelperDebug("{}", true)).helper_debug, true);
    await backend.invoke("save_settings", { settings: { ...settings, helper_debug: true } });
    const container = new TestNode("div");
    const errors = [];
    const opened = [];
    let changes = 0;
    let answer = true;
    const panel = createHelperDebug({
      document: { createElement: (tag) => new TestNode(tag) },
      container,
      backend,
      copy: () => stringsFor("en-US", "en-US"),
      confirm: async () => answer,
      onError: (message) => errors.push(message),
      onChatChange: async () => { changes += 1; },
      onOpenChat: (id) => opened.push(id),
    });
    await panel.refresh();
    await panel.show(true);
    const get = (id) => container.find(id);
    get("helper-debug-tone").value = "Calm";
    await get("helper-debug-save-persona").click();
    assert.equal(get("helper-debug-tone").value, "Calm");
    answer = false;
    await get("helper-debug-reset-persona").click();
    assert.equal(get("helper-debug-tone").value, "Calm");
    answer = true;
    await get("helper-debug-reset-persona").click();
    assert.equal(get("helper-debug-tone").value, "");
    get("helper-debug-name").value = "";
    await get("helper-debug-save-persona").click();
    assert.equal(errors.length, 1);
    get("helper-debug-chat-name").value = "Lab";
    await get("helper-debug-rename-chat").click();
    assert.equal(get("helper-debug-chat-name").value, "Lab");
    get("helper-debug-chat-name").value = "";
    await get("helper-debug-rename-chat").click();
    assert.equal(errors.length, 2);
    get("helper-debug-open-chat").click();
    assert.deepEqual(opened, ["helper-chat"]);
    await get("helper-debug-clear-chat").click();
    assert.equal(changes, 2);
    await get("helper-debug-add-memory").click();
    assert.equal(errors.length, 3);
    get("helper-debug-new-memory").value = "Qwen works";
    await get("helper-debug-add-memory").click();
    const id = "helper-memory-1";
    get(`helper-memory-${id}`).value = "Qwen is fine";
    await get(`helper-memory-save-${id}`).click();
    assert.equal(get(`helper-memory-${id}`).value, "Qwen is fine");
    await get(`helper-memory-delete-${id}`).click();
    assert.equal(get(`helper-memory-${id}`), null);
    await get("helper-debug-clear-memory").click();
    await panel.refresh();
    panel.translate();
    await assert.rejects(async () => backend.invoke("helper_debug", { request: { action: "other" } }));
    await panel.show(false);
    assert.equal(container.hidden, true);
    assert.equal(container.children.length, 0);
  });

  test("shows messages and a pending confirmation", async () => {
    const container = new TestNode("div");
    const panel = createHelperDebug({
      document: { createElement: (tag) => new TestNode(tag) },
      container,
      backend: {
        invoke: async () => ({
          persona: { name: "Setup" },
          chat: { id: "helper-chat", name: "Setup", messages: [{ role: "user", text: "Hi" }, { role: "assistant", text: "Hello" }] },
          memories: [],
          pending: "delete_setup",
        }),
      },
      copy: () => stringsFor("pt-BR", "pt-BR"),
      confirm: async () => true,
      onError: () => {},
      onChatChange: async () => {},
      onOpenChat: () => {},
    });
    await panel.show(true);
    assert.match(container.find("helper-debug-chat-facts").textContent, /delete_setup/);
  });
});

describe("speech to text", () => {
  test("encodes and joins transcripts", () => {
    assert.equal(resample([new Float32Array([0, 1, 0, 1])], 32000).length, 2);
    assert.equal(resample([new Float32Array([0.5])], 16000)[0], 0.5);
    const wav = encodeWav(new Float32Array([0, 2, -2]));
    assert.equal(String.fromCharCode(...wav.slice(0, 4)), "RIFF");
    assert.equal(wav.length, 50);
    assert.equal(appendTranscript("", " hi "), "hi");
    assert.equal(appendTranscript("a", "b"), "a b");
    assert.equal(appendTranscript("a\n", "b"), "a\nb");
    assert.equal(appendTranscript("a", ""), "a");
  });

  function audioEnv(rate = 16000) {
    const env = { stopped: false };
    env.navigator = { mediaDevices: { getUserMedia: async () => ({ getTracks: () => [{ stop: () => { env.stopped = true; } }] }) } };
    env.AudioContext = class {
      constructor() { this.sampleRate = rate; this.state = "suspended"; this.destination = {}; }
      createMediaStreamSource() { return { connect() {}, disconnect() {} }; }
      createScriptProcessor() { env.processor = { connect() {}, disconnect() {} }; return env.processor; }
      async resume() { this.state = "running"; }
      async close() {}
    };
    env.feed = (length) => env.processor.onaudioprocess({ inputBuffer: { getChannelData: () => new Float32Array(length) } });
    return env;
  }

  test("records microphone audio as WAV", async () => {
    await assert.rejects(startRecording({}, () => {}), /no-microphone/);
    const env = audioEnv(10);
    let limited = 0;
    const recording = await startRecording(env, () => { limited += 1; });
    env.feed(10 * MAX_SECONDS);
    env.feed(10);
    assert.equal(limited, 1);
    assert.ok((await recording.stop()).length > 44);
    assert.ok(env.stopped);
    const empty = await startRecording(audioEnv(), () => {});
    assert.equal(await empty.stop(), null);
  });

  function speechFixture(backend, overrides = {}) {
    const statuses = [];
    const downloads = [];
    const fixture = { statuses, downloads };
    fixture.speech = createSpeech({
      backend,
      copy: () => stringsFor("en-US", "en-US"),
      status: (text) => statuses.push(text),
      confirm: async () => fixture.answer !== false,
      record: async (onLimit) => {
        fixture.limit = onLimit;
        if (fixture.recordError) throw fixture.recordError;
        return { stop: async () => fixture.wav };
      },
      formatSize: (bytes) => String(bytes),
      onDownload: (on) => downloads.push(on),
      announceDownload: (name) => { fixture.announced = name; },
      ...overrides,
    });
    fixture.wav = new Uint8Array(48);
    fixture.button = new TestNode("button");
    fixture.input = new TestNode("textarea");
    fixture.other = new TestNode("button");
    fixture.bound = fixture.speech.bind(fixture.button, fixture.input, () => { fixture.typed = true; });
    fixture.speech.bind(fixture.other, new TestNode("textarea"));
    return fixture;
  }

  test("types what was spoken", async () => {
    const f = speechFixture(createPreviewBackend());
    await f.button.click();
    assert.equal(f.button.attributes["aria-pressed"], "true");
    assert.equal(f.other.disabled, true);
    await f.other.click();
    await f.button.click();
    assert.match(f.input.value, /Mock transcript/);
    assert.ok(f.typed && f.input.focused);
    f.wav = null;
    await f.button.click();
    f.limit();
    await new Promise((resolve) => setTimeout(resolve, 0));
    assert.equal(f.statuses.at(-1), stringsFor("en-US", "en-US").speechEmpty);
    f.limit();
    f.bound.block(true);
    assert.equal(f.button.disabled, true);
    f.bound.block(false);
    f.recordError = new Error("no-microphone");
    await f.button.click();
    assert.equal(f.statuses.at(-1), stringsFor("en-US", "en-US").speechNoMicrophone);
    f.recordError = "broken";
    await f.button.click();
    assert.equal(f.statuses.at(-1), "broken");
    f.speech.translate();
    f.recordError = null;
    f.wav = new Uint8Array(48);
    let where = 1;
    const moving = new TestNode("button");
    const moved = new TestNode("textarea");
    f.speech.bind(moving, moved, undefined, () => where);
    await moving.click();
    where = 2;
    await moving.click();
    assert.equal(moved.value, "");
    assert.match(f.statuses.at(-1), /Mock transcript/);
  });

  test("offers the local speech model when needed", async () => {
    const backend = createPreviewBackend();
    const settings = await backend.invoke("get_settings");
    await backend.invoke("save_settings", { settings: { ...settings, speech_engine: "local" } });
    const f = speechFixture(backend);
    f.answer = false;
    await f.button.click();
    assert.equal(f.button.attributes["aria-pressed"], "false");
    f.answer = true;
    await f.button.click();
    assert.deepEqual(f.downloads, [true, false]);
    assert.ok(f.announced);
    await f.button.click();

    let installed = false;
    const fallback = speechFixture({
      invoke: async (cmd) => {
        if (cmd === "speech_plan") return { model_name: "M", size_bytes: 1, needs_download: false };
        if (cmd === "install_speech_model") { installed = true; return {}; }
        if (cmd === "bad") throw new Error("bad audio");
        if (!installed) throw "the local speech model is not installed";
        return { text: "ok" };
      },
    });
    fallback.answer = false;
    await fallback.button.click();
    await fallback.button.click();
    assert.equal(fallback.input.value, "");
    fallback.answer = true;
    assert.equal((await fallback.speech.transcribe("transcribe", {})).text, "ok");
    await assert.rejects(fallback.speech.transcribe("bad", {}), /bad audio/);
    const silent = speechFixture({ invoke: async () => { throw "OS speech-to-text returned no text"; } });
    await assert.rejects(silent.speech.transcribe("transcribe", {}), /No speech was recognized/);
    const failing = speechFixture({
      invoke: async (cmd) => {
        if (cmd === "speech_plan") return { needs_download: false };
        throw "nope";
      },
    });
    await failing.button.click();
    await failing.button.click();
    assert.equal(failing.statuses.at(-1), "nope");
  });
});

test("notifications work with browser child collections", () => {
  const doc = fakeFeatureDom();
  const make = doc.createElement;
  doc.createElement = (tag) => {
    const node = make(tag);
    node.children.find = undefined;
    node.insertBefore = (child) => node.children.push(child);
    return node;
  };
  const notes = createNotifications(doc, { setTimeout: () => 1, clearTimeout() {}, setIconButton() {} });
  notes.setRunning("progress", { text: "Working...", busy: true });
  notes.temporary("Saved");
  assert.equal(doc.getElementById("app-notifications").children.length, 2);
});

describe("local network", () => {
  const noticesIn = (host) => createNotifications({ getElementById: () => host }, { setIconButton() {} });

  test("turns sharing on, allows a computer, and stops jobs", async () => {
    const backend = createPreviewBackend();
    const container = new TestNode("div");
    const overlay = new TestNode("div");
    const toggle = new TestNode("input");
    const errors = [];
    let changes = 0;
    let helped = 0;
    let answer = false;
    const document = {
      createElement: (tag) => new TestNode(tag),
      activeElement: { id: "network-name" },
      getElementById: (id) => container.find(id),
    };
    const panel = createNetworkPanel({
      document,
      container,
      notifications: noticesIn(overlay),
      toggle,
      backend,
      copy: () => stringsFor("en-US", "en-US"),
      confirm: async () => answer,
      onError: (message) => errors.push(message),
      onModelsChange: async () => { changes += 1; },
      onHelp: () => { helped += 1; },
    });
    const get = (id) => container.find(id) || overlay.find(id);
    const type = (id, value) => {
      get(id).value = value;
      get(id).listeners.input();
    };
    panel.translate();
    await panel.poll();
    await panel.refresh();
    assert.equal(toggle.checked, false);
    assert.equal(container.children.length, 0);
    assert.equal(overlay.hidden, true);
    await assert.rejects(async () => backend.invoke("network_action", { request: { action: "refresh" } }));

    toggle.checked = true;
    await toggle.listeners.change();
    assert.equal(get("network-name").value, "This computer");
    assert.equal(get("network-name").focused, true);
    type("network-name", "Desk");
    await get("network-save-name").click();
    assert.equal(get("network-name").value, "Desk");
    type("network-name", "");
    await get("network-save-name").click();
    assert.equal(errors.length, 1);
    type("network-name", "Desk");
    get("network-name").listeners.keydown({ key: "a" });
    get("network-name").listeners.keydown({ key: "Enter" });
    await new Promise((resolve) => setTimeout(resolve, 0));
    await get("network-refresh").click();

    await get("network-allow-studio").click();
    assert.equal(overlay.hidden, false);
    const card = get("network-pending-studio");
    assert.equal(card.children[1].textContent, "482 913");
    assert.match(card.children[3].textContent, /Job prompts and job files go to the allowed computer/);
    get("network-help-studio").click();
    assert.equal(helped, 1);
    await get("network-reject-studio").click();
    assert.equal(overlay.hidden, true);

    type("network-address", "8.8.8.8");
    await get("network-connect").click();
    assert.equal(errors.length, 2);
    type("network-address", "192.168.1.20");
    await get("network-connect").click();
    assert.equal(get("network-address").value, "");
    await get("network-confirm-studio").click();
    assert.equal(changes, 1);
    const models = (await backend.invoke("status")).models;
    const remote = models.find((model) => isRemoteModel(model.spec.id));
    assert.equal(remote.spec.name, "Mock Chat (Studio)");
    assert.equal(localModels(models).length, models.length - 3);
    const copy = stringsFor("en-US", "en-US");
    assert.equal(modelStateLabel(remote, copy), "On Studio");
    assert.ok(modelFacts(remote, copy, "en-US").some((fact) => fact.label === copy.networkMachine));

    assert.match(get("network-job-1").children[0].textContent, /Queued, position 1/);
    await get("network-stop-1").click();
    assert.equal(overlay.hidden, true);
    await panel.poll();

    toggle.checked = false;
    await toggle.listeners.change();
    assert.equal(changes, 2);
    await get("network-revoke-studio").click();
    assert.ok(get("network-revoke-studio"));
    answer = true;
    await get("network-revoke-studio").click();
    assert.equal(get("network-revoke-studio"), null);
    for (const action of ["revoke", "other"]) {
      await assert.rejects(async () => backend.invoke("network_action", { request: { action, id: "x" } }));
    }
    await backend.invoke("network_action", { request: { action: "enable", enabled: true } });
    for (const action of ["confirm", "reject", "stop", "allow"]) {
      await assert.rejects(async () => backend.invoke("network_action", { request: { action, id: "x", job: 9 } }));
    }
    await backend.invoke("network_action", { request: { action: "allow", id: "studio" } });
    await backend.invoke("network_action", { request: { action: "confirm", id: "studio" } });
    await panel.refresh();
    await get("network-list-stop-1").click();
    await backend.invoke("network_action", { request: { action: "speech" } });
    await backend.invoke("network_action", { request: { action: "enable", enabled: false } });
    await panel.refresh();
  });

  test("describes jobs and reports read errors", async () => {
    const copy = stringsFor("pt-BR", "pt-BR");
    assert.equal(fill("{a} {b}", { a: 1 }), "1 {b}");
    assert.match(jobText({ kind: "image", model: "M", machine: "PC", incoming: true, state: "running" }, copy), /para PC · Em execução/);
    assert.match(jobText({ kind: "other", model: "M", machine: "PC", state: "queued" }, copy), /posição 1/);
    assert.match(jobText({ kind: "text", model: "M", machine: "PC", state: "stopped" }, copy), /Interrompido/);
    assert.match(jobText({ kind: "text", model: "M", machine: "PC", state: "failed" }, copy), /Falhou/);
    const errors = [];
    const panel = createNetworkPanel({
      document: { createElement: (tag) => new TestNode(tag) },
      container: new TestNode("div"),
      notifications: noticesIn(new TestNode("div")),
      toggle: new TestNode("input"),
      backend: { invoke: async () => { throw "offline"; } },
      copy: () => copy,
      onError: (message) => errors.push(message),
    });
    await panel.refresh();
    assert.deepEqual(errors, ["offline"]);
  });

  test("shows discovery problems with their help", async () => {
    const copy = stringsFor("en-US", "en-US");
    const container = new TestNode("div");
    const helped = [];
    const view = {
      enabled: true, name: "A", address: "", discovered: [], allowed: [], jobs: [], pending: [],
      discovery_problems: [
        { stage: "send", detail: "No route to host", local_network_access: true },
        { stage: "receive", detail: "broken" },
      ],
    };
    const panel = createNetworkPanel({
      document: { createElement: (tag) => new TestNode(tag) },
      container,
      notifications: noticesIn(new TestNode("div")),
      toggle: new TestNode("input"),
      backend: { invoke: async () => structuredClone(view) },
      copy: () => copy,
      onError: () => {},
      onModelsChange: async () => {},
      onHelp: (section) => helped.push(section),
    });
    await panel.refresh();
    assert.match(container.find("network-problem-send").children[0].textContent, /Allow Local Network access/);
    assert.match(container.find("network-problem-receive").children[0].textContent, /could not listen .*broken/);
    container.find("network-problem-help-send").click();
    assert.deepEqual(helped, ["local-network-problems"]);
    view.enabled = false;
    await panel.refresh();
    assert.ok(container.find("network-problem-send"));
    assert.match(problemText({ stage: "other", detail: "x" }, stringsFor("pt-BR", "pt-BR")), /iniciar a descoberta/);
  });

  test("shows a confirmed request waiting for the other side", async () => {
    const overlay = new TestNode("div");
    const panel = createNetworkPanel({
      document: { createElement: (tag) => new TestNode(tag) },
      container: new TestNode("div"),
      notifications: noticesIn(overlay),
      toggle: new TestNode("input"),
      backend: { invoke: async () => ({ enabled: true, name: "A", address: "", discovered: [], allowed: [], jobs: [], pending: [{ id: "b", name: "B", code: "123456", confirmed: true }] }) },
      copy: () => stringsFor("en-US", "en-US"),
      onError: () => {},
      onModelsChange: async () => {},
    });
    await panel.refresh();
    assert.equal(overlay.find("network-confirm-b"), null);
    assert.match(overlay.find("network-pending-b").children[2].textContent, /Waiting for B/);
  });

  test("stacks network jobs with the other notices and joins image jobs to the image notice", async () => {
    assert.doesNotMatch(renderedPage(), /network-overlay/);
    assert.doesNotMatch(readFileSync(join(root, "styles.css"), "utf8"), /network-overlay/);
    assert.match(readFileSync(join(root, "app.js"), "utf8"), /notifications: notificationsApi\(\),\n\s*toggle:/);
    const doc = fakeFeatureDom();
    const host = doc.getElementById("app-notifications");
    const notes = createNotifications(doc, { setTimeout: () => 1, clearTimeout() {}, setIconButton() {} });
    const job = (id, kind, incoming = false) => ({ id, model: "M", machine: "PC", kind, incoming, state: "running" });
    const view = { enabled: true, name: "A", address: "", discovered: [], allowed: [], pending: [], jobs: [job(1, "image"), job(2, "image", true), job(3, "text")] };
    const copy = stringsFor("en-US", "en-US");
    const panel = createNetworkPanel({
      document: { createElement: (tag) => new TestNode(tag) },
      container: new TestNode("div"),
      notifications: notes,
      toggle: new TestNode("input"),
      backend: { invoke: async () => structuredClone(view) },
      copy: () => copy,
      onError: () => {},
      onModelsChange: async () => {},
    });
    notes.temporary("Saved");
    await panel.refresh();
    notes.temporary("Later");
    const shown = () => host.children.map((row) => row.id || noticeLabel(row));
    assert.deepEqual(shown(), ["Saved", "network-job-1", "network-job-2", "network-job-3", "Later"]);
    view.jobs[2].state = "queued";
    await panel.refresh();
    assert.deepEqual(shown(), ["Saved", "network-job-1", "network-job-2", "network-job-3", "Later"]);
    assert.match(noticeLabel(host.children[3]), /Queued, position 1/);

    notes.setRunning("image", { text: "Generating image" });
    const joined = `Generating image · ${jobText(view.jobs[0], copy)}`;
    assert.deepEqual(shown(), ["Saved", "network-job-2", "network-job-3", "Later", joined]);
    await panel.refresh();
    assert.equal(notes.hasHeldCard(), false);
    notes.clearRunning("image");
    assert.deepEqual(shown(), ["Saved", "network-job-2", "network-job-3", "Later"]);
    await panel.refresh();
    assert.deepEqual(shown(), ["Saved", "network-job-1", "network-job-2", "network-job-3", "Later"]);
    notes.setRunning("image", { text: "Generating image" });
    assert.equal(shown().at(-1), joined);
    view.jobs = [];
    await panel.refresh();
    assert.deepEqual(shown(), ["Saved", "Later", "Generating image"]);
  });

  test("leaves model choices to Models and reports fallbacks", async () => {
    const backend = createPreviewBackend();
    const act = (request) => backend.invoke("network_action", { request });
    await act({ action: "enable", enabled: true });
    await assert.rejects(async () => act({ action: "route", kind: "video" }));
    await assert.rejects(async () => act({ action: "route", kind: "text", id: "x" }));
    await act({ action: "allow", id: "studio" });
    await act({ action: "confirm", id: "studio" });
    const container = new TestNode("div");
    const notices = [];
    let view = null;
    const seen = [];
    const panel = createNetworkPanel({
      document: { createElement: (tag) => new TestNode(tag), getElementById: () => null },
      container,
      notifications: noticesIn(new TestNode("div")),
      toggle: new TestNode("input"),
      backend: { invoke: async (name, args) => view || backend.invoke(name, args) },
      copy: () => stringsFor("pt-BR", "pt-BR"),
      onError: () => {},
      onNotice: (text) => notices.push(text),
      onModelsChange: async () => {},
      onHelp: () => {},
      onView: (next) => seen.push(next),
    });
    await panel.refresh();
    for (const kind of ["routes", "text", "image", "speech", "audio", "embedding", "vision"]) assert.equal(container.find(`network-${kind}`), null);
    for (const language of ["en-US", "pt-BR"]) assert.doesNotMatch(readHelpFile(language, "settings").markdown, /runs-where/);
    await act({ action: "route", kind: "speech", id: "studio" });
    await panel.refresh();
    assert.equal(seen.at(-1).speech_machine, "studio");

    view = await act({ action: "read" });
    view.allowed[0].online = false;
    view.routes = [{ kind: "image", machine: "studio", available: false, choices: [] }, { kind: "video", machine: "", available: true, choices: [] }];
    view.fallback = { id: 1, kind: "image", machine: "Studio", busy: false };
    await panel.refresh();
    assert.match(notices[0], /Studio está indisponível/);
    view.fallback = { id: 2, kind: "text", machine: "Studio", busy: true };
    await panel.refresh();
    assert.match(notices[1], /Studio está ocupado/);
    await panel.refresh();
    assert.equal(notices.length, 2);
    assert.match(fallbackText({ kind: "other", machine: "PC", busy: true }, stringsFor("en-US", "en-US")), /PC is busy. This computer is handling other/);
    const revoked = await act({ action: "revoke", id: "studio" });
    assert.ok(revoked.routes.every((route) => route.machine === ""));
    await act({ action: "route", kind: "text" });
    await act({ action: "route", kind: "speech" });
  });
});

describe("model thinking", () => {
  const model = (id, format = "gguf", installed = true) => ({ spec: { id, format, name: id }, installed });
  const make = (backend) => {
    const row = new TestNode("div");
    const input = new TestNode("input");
    const errors = [];
    const control = createThinkingSwitch({ row, input, backend, onError: (message) => errors.push(message) });
    return { row, input, errors, control };
  };

  test("shows and saves thinking for supported models", async () => {
    const backend = createPreviewBackend();
    const { row, input, control } = make(backend);
    await control.save();
    await control.show(model("mock-chat"));
    assert.equal(row.hidden, false);
    assert.equal(input.checked, false);
    input.checked = true;
    assert.equal((await backend.invoke("model_thinking", { model_id: "mock-chat" })).enabled, false);
    await control.save();
    await control.save();
    assert.equal((await backend.invoke("model_thinking", { model_id: "mock-chat" })).enabled, true);
    await control.show(model("mock-chat"));
    await control.show(model("mock-chat"), true);
    assert.equal(input.checked, true);
    await control.show(model("plain"));
    assert.equal(row.hidden, true);
    await control.show(model("mock-image", "image"));
    assert.equal(row.hidden, true);
    await control.show(model("mock-chat", "gguf", false));
    assert.equal(row.hidden, true);
    await assert.rejects(async () => backend.invoke("set_model_thinking", { model_id: "plain", enabled: true }));
  });

  test("ignores stale answers and restores failed saves", async () => {
    const pending = [];
    const { row, input, errors, control } = make({
      invoke: () => new Promise((resolve, reject) => pending.push({ resolve, reject })),
    });
    const first = control.show(model("a"));
    const second = control.show(model("b"));
    pending[0].resolve({ supported: true, enabled: true });
    await first;
    assert.equal(row.hidden, true);
    pending[1].resolve({ supported: true, enabled: false });
    await second;
    input.checked = true;
    const failed = control.save();
    pending[2].reject("nope");
    await assert.rejects(failed);
    assert.equal(input.checked, true);
    assert.deepEqual(errors, []);
    const stale = control.save();
    const third = control.show(model("c"));
    const fourth = control.show(model("d"));
    pending[3].resolve({ supported: true, enabled: true });
    pending[4].reject("gone");
    pending[5].reject("gone");
    await Promise.all([stale, third, fourth]);
    assert.equal(row.hidden, true);
  });
});

test("F11 toggles full screen", async () => {
  assert.equal(parseAdvancedSettings('{"window_state":"fullscreen"}').window_state, "fullscreen");
  const doc = new EventTarget();
  const calls = [];
  const errors = [];
  let fail = false;
  const backend = { invoke: async (cmd) => { calls.push(cmd); if (fail) throw new Error("nope"); } };
  bindFullscreenKey(new EventTarget(), { preview: true }, () => assert.fail());
  bindFullscreenKey(doc, backend, (err) => errors.push(err));
  const press = async (key, repeat = false) => {
    const event = Object.assign(new Event("keydown", { cancelable: true }), { key, repeat });
    doc.dispatchEvent(event);
    await new Promise((resolve) => setTimeout(resolve, 0));
    return event.defaultPrevented;
  };
  assert.equal(await press("F10"), false);
  assert.equal(await press("F11", true), false);
  assert.equal(await press("F11"), true);
  fail = true;
  await press("F11");
  assert.deepEqual(calls, ["toggle_fullscreen", "toggle_fullscreen"]);
  assert.equal(errors.length, 1);
});

test("Windows file inputs use the native picker", async () => {
  assert.equal(needsNativePicker({ preview: false }, "Win32"), true);
  assert.equal(needsNativePicker({ preview: true }, "Win32"), false);
  assert.equal(needsNativePicker({ preview: false }, "MacIntel"), false);
  assert.equal(needsNativePicker({ preview: false }), false);
  class DataTransfer {
    constructor() { this.files = []; this.items = { add: (file) => this.files.push(file) }; }
  }
  const env = { atob, File, Event, DataTransfer };
  assert.equal(pickedFile({ name: "x" }, env).size, 0);
  const input = new EventTarget();
  Object.assign(input, { accept: "image/*", multiple: true, disabled: false });
  let changes = 0;
  input.addEventListener("change", () => { changes += 1; });
  const calls = [];
  const errors = [];
  let answer = [{ name: "a.png", mime: "image/png", data: btoa("abc") }];
  const backend = { invoke: async (cmd, args) => { calls.push([cmd, args]); if (answer instanceof Error) throw answer; return answer; } };
  bindNativePickers([input], { backend, env, onError: (err) => errors.push(err) });
  const click = async () => {
    const event = new Event("click", { cancelable: true });
    input.dispatchEvent(event);
    assert.ok(event.defaultPrevented);
    await new Promise((resolve) => setTimeout(resolve, 0));
  };
  await click();
  assert.deepEqual(calls[0], ["pick_files", { accept: "image/*", multiple: true }]);
  assert.equal(changes, 1);
  assert.equal(input.files[0].name, "a.png");
  assert.equal(await input.files[0].text(), "abc");
  input.accept = "";
  answer = [];
  await click();
  assert.equal(changes, 1);
  answer = new Error("nope");
  await click();
  assert.equal(errors.length, 1);
  input.disabled = true;
  await click();
  assert.equal(calls.length, 3);
});

test("image part search follows the model family", () => {
  for (const family of ["qwen_image21", "qwen_image", "ideogram46", "ideogram4", "z_image", "z_image_turbo", "flux2", "flux2_klein4", "flux2_klein9", "flux3"]) {
    for (const role of ["text_encoder", "vae"]) {
      const search = imagePartSearch(role, family);
      const file = role === "vae" ? `${search.query}-vae.safetensors` : `${search.query}.gguf`;
      assert.ok(search.matches(file), file);
    }
  }
  assert.ok(imagePartSearch("vae", "z_image").matches("flux1-vae.safetensors"));
  assert.ok(!imagePartSearch("text_encoder", "ideogram46").matches("mmproj-Qwen3-VL-8B.gguf"));
  assert.ok(!imagePartSearch("text_encoder", "ideogram46").matches());
  assert.equal(imagePartSearch("vae", "unknown"), null);
  assert.equal(imagePartSearch("transformer", "flux2"), null);
  const projector = imagePartSearch("vision_projector", "qwen_image21");
  assert.ok(projector.projector);
  assert.ok(projector.matches("mmproj-Qwen3VL-8B-Instruct-F16.gguf", "Qwen/Qwen3-VL-8B-Instruct-GGUF"));
  assert.ok(projector.matches("mmproj-F16.gguf", "unsloth/Qwen3-VL-8B-Instruct-GGUF"));
  assert.ok(!projector.matches("mmproj-Qwen3VL-4B-Instruct-F16.gguf"));
  assert.ok(!projector.matches("mmproj-F16.gguf"));
  assert.ok(!projector.matches());
  assert.ok(imagePartSearch("vision_projector", "qwen_image").matches("parts/Qwen2.5-VL-7B-Instruct.mmproj-f16.gguf"));
});

describe("model search", () => {
  const make = (backend) => {
    const events = [];
    const search = createModelSearch({
      backend,
      onStart: (command) => events.push(`start:${command}`),
      onResults: () => events.push("results"),
      onError: (message) => events.push(`error:${message}`),
      onSelect: () => events.push("select"),
      onDetail: () => events.push("detail"),
      onDetailError: (message) => events.push(`detail-error:${message}`),
    });
    return { search, events };
  };

  test("uses the Model Search name in both languages", () => {
    assert.equal(stringsFor("en-US").searchLabel, "Model Search");
    assert.equal(stringsFor("pt-BR").searchLabel, "Busca de modelos");
    assert.equal(topicLabel(readHelpFile("en-US", "search").markdown, ""), "Model Search");
    assert.equal(topicLabel(readHelpFile("pt-BR", "search").markdown, ""), "Busca de modelos");
    assert.match(readHelpFile("en-US", "search").markdown, /cached for one hour/);
    assert.match(readHelpFile("pt-BR", "search").markdown, /cache por uma hora/);
  });

  test("builds search and recommendation requests", () => {
    assert.deepEqual(modelSearchRequest({ query: " " }), {
      command: "recommend_models",
      args: { format: null, category: "all", sort: "recommended" },
    });
    assert.deepEqual(modelSearchRequest({ query: "qwen", format: "gguf", category: "chat", sort: "likes" }), {
      command: "search_models",
      args: { query: "qwen", format: "gguf", category: "chat", sort: "likes" },
    });
    assert.equal(modelSearchRequest({}).command, "recommend_models");
  });

  test("shows a loading indicator where results appear", () => {
    const element = (tag) => ({
      tag,
      attributes: {},
      children: [],
      setAttribute(name, value) { this.attributes[name] = value; },
      append(...nodes) { this.children.push(...nodes); },
      replaceChildren(...nodes) { this.children = nodes; },
    });
    const results = element("div");
    showSearchLoading({ createElement: element }, results, "Searching");
    const [box] = results.children;
    assert.equal(results.attributes["aria-busy"], "true");
    assert.equal(box.attributes.role, "status");
    assert.equal(box.children[0].className, "search-spinner");
    assert.equal(box.children[1].textContent, "Searching");
  });

  test("keeps results and selection when reopened", async () => {
    const { search, events } = make(createPreviewBackend());
    await search.open({ query: "" });
    await search.select("example/tiny-gguf");
    await search.open({ query: "" });
    assert.deepEqual(events, ["start:recommend_models", "results", "select", "detail"]);
    assert.equal(search.state.selected, "example/tiny-gguf");
    assert.equal(search.state.detail.repo, "example/tiny-gguf");
    assert.ok(search.state.hits.length > 0);
    const recommended = (search.state.detail.options || []).findIndex((option) => option.recommended);
    assert.equal(search.state.option, Math.max(recommended, 0));
    await search.run({ query: "tiny" });
    assert.equal(search.state.selected, "");
    assert.equal(search.state.detail, null);
  });

  test("asks for download options that suit the selected task", async () => {
    const asked = [];
    const preview = createPreviewBackend();
    const { search } = make({
      invoke: (command, args) => {
        if (command === "hub_model") asked.push(args.category);
        return preview.invoke(command, args);
      },
    });
    await search.retask("vision");
    assert.deepEqual(asked, []);
    await search.run({ query: "tiny", category: "chat" });
    await search.select("example/tiny-gguf");
    await search.retask("lora");
    await search.retask("");
    assert.deepEqual(asked, ["chat", "lora", "all"]);
    await search.openRepo("example/tiny-gguf");
    await search.retask("projector");
    await search.openRepo("example/tiny-gguf");
    assert.equal(search.state.category, "all");
    assert.deepEqual(asked.slice(3), [undefined, "projector"]);
    assert.equal(search.state.detail.repo, "example/tiny-gguf");
    for (const language of ["en-US", "pt-BR"]) {
      assert.ok(stringsFor(language).downloadOptionEmpty);
      assert.match(readHelpFile(language, "search").markdown, /\{#download-options\}/);
    }
  });

  test("ignores stale replies and reports failures", async () => {
    const pending = [];
    const { search, events } = make({
      invoke: (command, args) => new Promise((resolve, reject) => pending.push({ command, args, resolve, reject })),
    });
    const first = search.run({ query: "a" });
    const second = search.run({ query: "b" });
    assert.equal(search.state.loading, true);
    pending[1].resolve([{ repo: "b" }]);
    await second;
    pending[0].resolve([{ repo: "a" }]);
    await first;
    assert.deepEqual(search.state.hits, [{ repo: "b" }]);

    const oldDetail = search.select("one");
    const failedOld = search.select("two");
    const current = search.select("three");
    pending[4].resolve({ repo: "three" });
    await current;
    pending[2].resolve({ repo: "one" });
    pending[3].reject(new Error("late"));
    await oldDetail;
    await failedOld;
    assert.equal(search.state.detail.repo, "three");
    assert.equal(search.state.option, 0);
    assert.ok(!events.some((event) => event.includes("late")));

    const broken = search.select("four");
    pending[5].reject(new Error("missing"));
    await broken;
    assert.equal(events.at(-1), "detail-error:Error: missing");

    const failed = search.run({ query: "c" });
    pending[6].reject(new Error("offline"));
    await failed;
    assert.equal(events.at(-1), "error:Error: offline");
    assert.equal(search.state.failed, true);
    assert.equal(search.state.loading, false);
  });
});

test("runs every UI suite", () => {
  const listed = readFileSync(join(root, "tests", "all-suites.js"), "utf8");
  const suites = readdirSync(join(root, "tests")).filter((file) => file.endsWith(".test.js") && file !== "ui.test.js");
  assert.deepEqual(suites.filter((file) => !listed.includes(`import "./${file}";`)), []);
});
