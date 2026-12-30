import { conversationCopy } from "./conversation-copy.js";
import { localizeError } from "./core-errors.js";
import { fill } from "./i18n.js";
import { iconSvg, setIconButton } from "./icons.js";
import { optionModel, tierLabel } from "./model-options.js";
import { priceText } from "./model-price.js";
import { choiceRepo, hitKey, hubHit } from "./model-search.js";
import { capabilityLabel, formatLabel, formatSize, formatUpdated, modelTypeLabel } from "./model-view.js";
import { controlKit, providerName, providerOf } from "./provider-controls.js";
import { fillProviderPicker } from "./provider-picker.js";

export function resultProvider(found, locale) {
  return providerName({ id: found.provider, name: found.provider_name, label: found.provider_label || "" }, locale);
}

// What choosing a result does, or why it cannot be used.
export function resultAction(found, copy, locale) {
  const provider = resultProvider(found, locale);
  if (!found.compatible) {
    if (found.reason === "too_large") return copy.searchTooLarge;
    if (found.reason === "listed_only") return copy.searchListedOnly;
    if (found.reason === "gated") return copy.searchGated;
    return copy.searchNoVision;
  }
  if (found.remote) return fill(copy.searchUseNetwork, { machine: found.remote.model });
  if (found.hosted) return fill(copy.searchUseHosted, { provider });
  return found.action === "use" ? copy.searchUseInstalled : copy.searchDownloadLocal;
}

export function resultButton(document, hit, { selected, copy, locale, onSelect }) {
  const { element } = controlKit(document);
  const found = hit.found;
  const key = hitKey(hit);
  const incompatible = found && !found.compatible;
  const button = element("button", { type: "button", className: `search-hit${key === selected ? " active" : ""}${incompatible ? " incompatible" : ""}` });
  button.dataset.result = key;
  if (hubHit(hit)) button.dataset.repo = hit.repo;
  const stats = hit.downloads || hit.likes || !found
    ? [fill(copy.downloadCount, { count: Number(hit.downloads || 0) }), fill(copy.likeCount, { count: Number(hit.likes || 0) })].join(" · ")
    : "";
  const top = element("div", { className: "search-hit-top" }, [element("strong", { textContent: hit.name || hit.repo })]);
  if (found) top.append(element("span", { className: "search-hit-provider", textContent: resultProvider(found, locale) }));
  if (stats) top.append(element("span", { textContent: stats }));
  button.append(top, element("p", { textContent: hit.description || hit.publisher || hit.repo }));
  if (found) button.append(element("span", { className: "search-hit-action", textContent: resultAction(found, copy, locale) }));
  const listed = found?.hosted || found?.remote;
  const meta = listed
    ? [priceText(listed.price, locale), listed.context ? fill(conversationCopy(locale).tokens, { count: listed.context }) : "", listed.vision ? conversationCopy(locale).images : ""].filter(Boolean)
    : found?.option
      ? [tierLabel(found.option.tier, copy), formatSize(found.option.size_bytes, locale)]
      : [formatUpdated(hit.updated_at, locale), hit.staff_pick ? copy.staffPick : formatLabel(hit.format, copy)];
  const rank = hit.rank || {};
  if (rank.parameters) meta.push(fill(copy.searchParameterCount, { count: new Intl.NumberFormat(locale, { notation: "compact", maximumFractionDigits: 1 }).format(rank.parameters) }));
  if (rank.created) meta.push(fill(copy.searchCreatedOn, { date: formatUpdated(rank.created, locale) }));
  button.append(element("div", { className: "search-hit-meta" }, meta.map((text) => element("span", { textContent: text }))));
  button.addEventListener("click", () => onSelect(key));
  return button;
}

// The page of a result on the site it comes from.
export function resultUrl(hit) {
  if (hit.found) return hit.found.url || "";
  return hit.repo ? `https://huggingface.co/${hit.repo}` : "";
}

// A result with a link to its source page beside it.
export function resultCard(document, hit, options) {
  const button = resultButton(document, hit, options);
  const url = resultUrl(hit);
  if (!url) return button;
  const { element } = controlKit(document);
  const { copy, locale, onOpen } = options;
  const site = hit.found?.hosted ? resultProvider(hit.found, locale) : "Hugging Face";
  const label = fill(copy.searchOpenSource, { model: hit.name || hit.repo, site });
  const link = element("a", { className: "search-hit-link", href: url, title: label, target: "_blank", rel: "noopener" });
  link.setAttribute("aria-label", label);
  link.innerHTML = iconSvg("link");
  link.addEventListener("click", (event) => {
    event.preventDefault();
    onOpen(url);
  });
  link.addEventListener("auxclick", (event) => event.preventDefault());
  return element("div", { className: "search-hit-card" }, [button, link]);
}

export function renderSearchScope(document, get, { type, provider, providers, copy, locale }) {
  const { element } = controlKit(document);
  get("search-label").textContent = type ? fill(copy.searchTypeTitle, { type: modelTypeLabel(type, copy) }) : copy.searchLabel;
  const picker = get("search-provider");
  fillProviderPicker(picker, (tag) => element(tag), providers, provider, locale, { label: copy.searchAllProviders });
  picker.hidden = !type;
  const local = !picker.value || picker.value === "local";
  get("search-format").hidden = !local;
  get("hf-note").hidden = !local;
  get("search-sort").hidden = !local;
  const names = providers.filter((item) => !picker.value || item.id === picker.value).map((item) => providerName(item, locale));
  get("search-scope").textContent = !type ? "" : names.length ? fill(copy.searchScope, { providers: names.join(", ") }) : conversationCopy(locale).noProviders;
}

export function renderSearchProblems(document, get, problems, copy, locale) {
  const { element } = controlKit(document);
  const box = get("search-problems");
  box.replaceChildren(...problems.map((problem) => element("p", {
    className: "note",
    textContent: fill(copy.searchProblem, { provider: resultProvider(problem, locale), problem: localizeError(problem.message, locale) }),
  })));
  box.hidden = !problems.length;
}

const compact = (count, locale) => new Intl.NumberFormat(locale, { notation: "compact", maximumFractionDigits: 1 }).format(count);

const OPTION_CAPABILITIES = {
  conversation: "text", image_recognition: "vision", image_generation: "image_generation", audio: "audio", embedding: "embedding",
};

function tierNote(tier, copy) {
  const picks = { comfortable: copy.pickComfortableNote, balanced: copy.pickBalancedNote, most: copy.pickMostNote };
  return picks[tier] || copy.searchFacts.tiers[tier] || "";
}

function optionFiles(id) {
  const spec = optionModel(id)?.spec;
  if (!spec) return "";
  if (spec.files.length) return spec.files.join(", ");
  return spec.url.split("/").pop();
}

// What the selected result shows beside its name and action.
export function choiceDetails(found, card, { copy, locale, type = "" }) {
  const words = copy.searchFacts;
  const talk = conversationCopy(locale);
  const { option, hit } = found;
  const listed = found.hosted || found.remote;
  const more = listed?.details || {};
  const hub = card || {};
  const rank = hit?.rank || {};
  const repo = choiceRepo(found);
  const downloads = hub.downloads || hit?.downloads || more.downloads || 0;
  const likes = hub.likes || hit?.likes || more.likes || 0;
  const counted = Boolean(card || hit || downloads || likes);
  const stats = [
    counted ? fill(copy.downloadCount, { count: Number(downloads) }) : "",
    counted ? fill(copy.likeCount, { count: Number(likes) }) : "",
    hub.staff_pick || hit?.staff_pick ? copy.staffPick : "",
  ].filter(Boolean);
  const summary = hub.description && hub.description !== hub.task ? hub.description : "";
  const description = option ? tierNote(option.tier, copy) : hit ? hit.description || summary : more.description || summary;
  const tokens = (count) => (count ? fill(talk.tokens, { count }) : "");
  const modalities = (names) => (names || []).map((name) => words.modalities[name] || name).join(", ");
  const hubCapabilities = option ? [OPTION_CAPABILITIES[option.type]].filter(Boolean) : hub.capabilities || hit?.capabilities || [];
  const capabilities = [...new Set([...(more.capabilities || []), ...(listed?.vision ? ["vision"] : []), ...hubCapabilities])];
  const parameters = hub.parameters || (rank.parameters || more.parameters ? compact(rank.parameters || more.parameters, locale) : "");
  const kind = type || option?.type || listed?.kind || "";
  const format = option ? formatLabel(option.format, copy) : hit ? formatLabel(hit.format, copy) : formatLabel(more.format, copy);
  const author = more.author || hub.publisher || hit?.publisher || (option ? option.repo.split("/")[0] : "");
  const facts = [
    [words.type, kind ? modelTypeLabel(kind, copy) : ""],
    [copy.modelId, found.hosted ? found.hosted.model : ""],
    [copy.networkMachine, found.remote?.model],
    [words.repo, repo],
    [copy.filterAuthor, author],
    [words.option, option ? tierLabel(option.tier, copy) : ""],
    [copy.modelStatus, option ? (option.installed ? copy.installed : copy.notInstalled) : ""],
    [copy.modelSize, formatSize(option?.size_bytes || more.size_bytes, locale)],
    [words.memory, formatSize(option?.memory_bytes, locale)],
    [copy.modelFormat, format],
    [copy.filterLibrary, listed ? (hub.formats || []).join(", ") : ""],
    [copy.filterQuantization, more.quantization],
    [copy.filterTask, hub.task],
    [copy.searchParameters, parameters],
    [copy.searchArchitecture, hub.architecture],
    [words.context, tokens(listed?.context)],
    [words.maxOutput, tokens(more.max_output)],
    [words.dimensions, more.dimensions ? Number(more.dimensions).toLocaleString(locale) : ""],
    [words.voices, more.voices ? Number(more.voices).toLocaleString(locale) : ""],
    [words.resolutions, (more.resolutions || []).join(", ")],
    [words.inputs, modalities(more.inputs)],
    [words.outputs, modalities(more.outputs)],
    [copy.searchCapabilities, capabilities.map((name) => capabilityLabel(name, copy)).join(", ")],
    [copy.filterLicense, option?.license || more.license || hub.license],
    [words.hosts, (more.hosts || []).join(", ")],
    [words.created, formatUpdated(more.created || hub.created_at || rank.created, locale)],
    [words.updated, formatUpdated(hub.updated_at || hit?.updated_at || more.updated, locale)],
    [words.knowledge, formatUpdated(more.knowledge_cutoff, locale)],
    [words.retires, formatUpdated(more.retires, locale)],
    [copy.modelFile, option ? optionFiles(option.model_id) : ""],
  ].filter(([, value]) => value).map(([label, value]) => ({ label, value }));
  return { stats: stats.join(" · "), description, facts };
}

export function renderSearchChoice(get, found, copy, locale, { document, card = null, type = "" } = {}) {
  get("search-choice").hidden = !found;
  if (!found) return;
  get("search-detail").hidden = false;
  get("search-detail-empty").hidden = true;
  get("search-detail-body").hidden = true;
  get("search-choice-name").textContent = found.name;
  get("search-choice-provider").textContent = resultProvider(found, locale);
  get("search-choice-action").textContent = resultAction(found, copy, locale);
  const { stats, description, facts } = choiceDetails(found, card, { copy, locale, type });
  const line = (id, text) => {
    get(id).textContent = text;
    get(id).hidden = !text;
  };
  line("search-choice-stats", stats);
  line("search-choice-description", description);
  const { element } = controlKit(document);
  get("search-choice-facts").replaceChildren(...facts.map((fact) => element("div", {}, [
    element("dt", { textContent: fact.label }),
    element("dd", { textContent: fact.value }),
  ])));
  const price = get("search-choice-price");
  price.textContent = priceText(found.hosted?.price, locale);
  price.hidden = !price.textContent;
  const use = get("search-use");
  const download = found.action === "download";
  setIconButton(use, download ? "downloads" : "check", download ? copy.download : copy.searchUse);
  use.hidden = !found.compatible;
}

// Moves the shared license terms and README into the panel of the opened result.
export function placeSharedDetails(get, choice) {
  const host = get(choice ? "search-choice" : "search-detail-body");
  const heading = get(choice ? "search-choice-heading" : "search-details-heading");
  heading.before(get("search-terms"));
  host.append(get("search-readme-box"));
}

// Gated repositories keep their README private.
export function choiceReadme(found, card) {
  return card && found.reason !== "gated" ? card : null;
}

// Saves a hosted result and returns the model id to use on its model page.
export async function prepareChoice(backend, found) {
  if (found.remote) return found.remote.id;
  if (!found.hosted) return found.option.model_id;
  const { id, name, vision, context, kind } = found.hosted;
  await backend.invoke("provider_action", { request: { action: "choose", id, name, vision: Boolean(vision), context: context || null, ...(kind ? { type: kind } : {}) } });
  return id;
}

// Keeps the shared dropdown to local models, plus a hosted model that is in use.
export function dropdownChoices(choices, current) {
  return choices.filter((model) => providerOf(model.spec.id) === "local" || model.spec.id === current);
}

// When the opened result sits under the list, bring it into view.
export function revealStackedDetail(get) {
  const detail = get("search-detail");
  const list = get("search-results").getBoundingClientRect();
  if (detail.getBoundingClientRect().top < list.bottom) return false;
  detail.scrollIntoView({ block: "start" });
  return true;
}
