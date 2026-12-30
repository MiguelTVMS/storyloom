const advanced = (filters) => (filters && Object.keys(filters).length ? { filters } : {});

export function modelSearchRequest({ query, format, category, sort, filters: more }) {
  const filters = {
    ...advanced(more),
    format: format || null,
    category: category || "all",
    sort: sort || "recommended",
  };
  return String(query || "").trim()
    ? { command: "search_models", args: { query, ...filters } }
    : { command: "recommend_models", args: filters };
}

export function showSearchLoading(doc, results, label) {
  const box = doc.createElement("div");
  box.className = "search-loading";
  box.setAttribute("role", "status");
  const spinner = doc.createElement("span");
  spinner.className = "search-spinner";
  spinner.setAttribute("aria-hidden", "true");
  const text = doc.createElement("span");
  text.textContent = label;
  box.append(spinner, text);
  results.setAttribute("aria-busy", "true");
  results.replaceChildren(box);
}

// Filters are cleared so they cannot hide the one repository being opened.
export function repoSearchFields(repo, sort) {
  return { query: repo, format: "", category: "all", sort: sort || "recommended" };
}

function sameRepo(left, right) {
  return String(left || "").toLowerCase() === String(right || "").toLowerCase();
}

// Search can leave out a repository, such as an audio model, so it is added when missing.
export function repoHits(hits, repo, detail, format = "") {
  const found = hits.find((hit) => sameRepo(hit.repo, repo));
  const [publisher, name] = repo.split("/");
  const card = detail || {};
  const hit = found || {
    repo,
    name: card.name || name || repo,
    publisher: card.publisher || publisher,
    description: card.description || "",
    format: card.options?.[0]?.format || format,
    downloads: card.downloads || 0,
    likes: card.likes || 0,
    updated_at: card.updated_at || "",
    staff_pick: Boolean(card.staff_pick),
    capabilities: card.capabilities || [],
    files: [],
  };
  return [hit, ...hits.filter((item) => item !== found)];
}

export function createRepoLink(doc, { repo, page, label, open }) {
  const link = doc.createElement("a");
  link.setAttribute("href", "#search-panel");
  link.dataset.repo = repo;
  link.textContent = page;
  link.title = label;
  link.setAttribute("aria-label", `${label} ${page}`);
  link.addEventListener("click", (event) => {
    event.preventDefault();
    open(repo);
  });
  link.addEventListener("auxclick", (event) => event.preventDefault());
  return link;
}

async function settle(backend, command, args) {
  try {
    return { value: await backend.invoke(command, args) };
  } catch (error) {
    return { error };
  }
}

// Lives only in memory, so the last search survives navigation and ends with the app.
export function createModelSearch({ backend, onStart, onResults, onError, onSelect, onDetail, onDetailError }) {
  const state = { started: false, loading: false, failed: false, hits: [], detail: null, selected: "", option: 0, category: "all", type: "", choice: null, card: null, problems: [], providers: [] };
  const repoSearches = new Map();
  const cards = new Map();
  let token = 0;
  let detailToken = 0;

  function begin(command) {
    const mine = ++token;
    detailToken += 1;
    Object.assign(state, { started: true, loading: true, failed: false, hits: [], detail: null, selected: "", option: 0, choice: null, card: null, problems: [] });
    onStart(command);
    return mine;
  }

  async function run(fields) {
    const scoped = Boolean(fields.type);
    const { command, args } = scoped ? typeSearchRequest(fields) : modelSearchRequest(fields);
    state.type = fields.type || "";
    state.category = scoped ? SEARCH_CATEGORIES[fields.type] || "all" : args.category;
    const mine = begin(scoped ? (args.request.query ? "search_models" : "recommend_models") : command);
    let hits = [];
    let answer = null;
    let failure = null;
    try {
      answer = await backend.invoke(command, args);
      hits = scoped ? answer.results.map(foundHit) : answer;
    } catch (err) {
      failure = err;
    }
    if (mine !== token) return;
    state.loading = false;
    state.failed = Boolean(failure);
    if (failure) {
      onError(String(failure));
      return;
    }
    state.hits = hits;
    state.problems = scoped ? answer.problems || [] : [];
    state.providers = scoped ? answer.providers || [] : [];
    onResults();
  }

  async function open(fields) {
    if (!state.started) await run(fields);
  }

  async function openRepo(repo, { sort, format } = {}) {
    const { command, args } = modelSearchRequest(repoSearchFields(repo, sort));
    const key = `${repo.toLowerCase()}|${args.sort}`;
    const saved = repoSearches.get(key);
    if (saved && saved.hits === state.hits && sameRepo(state.selected, repo) && state.detail && state.category === "all") {
      onDetail();
      return;
    }
    state.category = args.category;
    state.type = "";
    const mine = begin(command);
    let entry = saved;
    if (!entry) {
      const [search, card] = await Promise.all([settle(backend, command, args), settle(backend, "hub_model", { repo })]);
      if (mine !== token) return;
      entry = {
        hits: repoHits(search.value || [], repo, card.value, format),
        detail: card.value || null,
        searchError: search.error,
        detailError: card.error,
      };
      if (!search.error && !card.error && !card.value?.readme_failed) repoSearches.set(key, entry);
    }
    state.loading = false;
    if (entry.searchError && entry.detailError) {
      state.failed = true;
      onError(String(entry.searchError));
      return;
    }
    state.hits = entry.hits;
    onResults();
    const reply = entry.detailError ? Promise.reject(entry.detailError) : Promise.resolve(entry.detail);
    await select(entry.hits[0].repo, reply);
  }

  async function select(repo, pending) {
    const mine = ++detailToken;
    state.selected = repo;
    state.detail = null;
    const hit = state.hits.find((item) => hitKey(item) === repo);
    state.choice = hit && !hubHit(hit) ? hit.found : null;
    state.card = null;
    onSelect();
    if (state.choice) {
      const source = choiceRepo(state.choice);
      state.card = cards.get(source) || null;
      onDetail();
      if (!source || state.card) return;
      const { value } = await settle(backend, "hub_model", { repo: source, category: "card" });
      if (!value) return;
      if (!value.readme_failed) cards.set(source, value);
      if (mine !== detailToken) return;
      state.card = value;
      onDetail();
      return;
    }
    try {
      const detail = await (pending || backend.invoke("hub_model", { repo, category: state.category }));
      if (mine !== detailToken) return;
      const recommended = (detail.options || []).findIndex((option) => option.recommended);
      state.detail = detail;
      state.option = Math.max(recommended, 0);
      onDetail();
    } catch (err) {
      if (mine === detailToken) onDetailError(String(err));
    }
  }

  // A new task changes which files of the opened model are offered.
  async function retask(category) {
    state.category = category || "all";
    if (state.selected) await select(state.selected);
  }

  return { state, run, open, openRepo, select, retask };
}

// Matches category() in crates/storyloom-core/src/model_search.rs.
export const SEARCH_CATEGORIES = {
  conversation: "chat",
  image_recognition: "vision",
  image_generation: "image_generation",
  audio: "all",
  embedding: "embedding",
  guard: "guard",
};

export function typeSearchRequest({ type, query, provider, format, sort, filters }) {
  return {
    command: "search_type_models",
    args: { request: { type, query: String(query || "").trim(), provider: provider || "", format: format || "", sort: sort || "recommended", ...advanced(filters) } },
  };
}

// A search result in the shape the result list and detail pane read.
export function foundHit(found) {
  const hit = found.hit || {
    repo: found.option?.repo || "",
    name: found.name,
    publisher: found.provider_name,
    description: found.option?.repo || found.description,
    format: found.option?.format || "",
    downloads: 0,
    likes: 0,
    updated_at: "",
    staff_pick: false,
    capabilities: [],
    files: [],
  };
  return { ...hit, key: found.id, found };
}

export function hitKey(hit) {
  return hit.key || hit.repo;
}

// Results that open the Hugging Face file chooser.
export function hubHit(hit) {
  return !hit.found || (Boolean(hit.found.hit) && hit.found.compatible);
}

// The Hugging Face repository that describes a chosen result.
export function choiceRepo(found) {
  return found.option?.repo || found.hit?.repo || found.hosted?.details?.repo || "";
}
