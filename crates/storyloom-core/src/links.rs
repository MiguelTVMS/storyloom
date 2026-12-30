use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::Runtime;
use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::i18n::{self, keys::core::links as words, Locale};

const LIMIT: usize = 20;
const KINDS: &[&str] = &[
    "screens", "settings", "profiles", "gallery", "chats", "memory", "models", "help",
];

/// What the helper is told about in-app links.
pub const INSTRUCTIONS: &str = "In-app links open and highlight a part of the app when the user clicks them. \
When you mention a screen, setting, profile, model, model part, chat, gallery item, memory bank, or Help section, include its link as [label](storyloom://...). \
Look up the right link with find_link. Format: storyloom://screen; storyloom://settings/<page>/<setting>; storyloom://profiles/<profile-id>/<section>/<field>; \
storyloom://gallery/<profile-id>/<item-id>; storyloom://chats/<chat-id>/<section>/<field>; storyloom://memory/<bank-id>/<section>/<item-id>; \
storyloom://models/<model-id>; storyloom://models/<model-id>/parts/<part>; storyloom://models/setups/<type>/<setting>; \
storyloom://models/<downloads|runners|hardware>/<item>; storyloom://help/<topic>/<section>. \
Write ids exactly as returned and percent-encode characters such as / and :. Example: [Theme](storyloom://settings/appearance/theme).\n";

#[derive(Deserialize)]
struct Catalog {
    format: Vec<String>,
    links: Vec<Static>,
}

#[derive(Deserialize)]
struct Static {
    kind: String,
    /// App catalog keys for each part of the label, written by `scripts/link-catalog.mjs`.
    label: Vec<String>,
    link: String,
}

impl Static {
    fn label(&self, locale: Locale) -> String {
        let parts: Vec<String> = self
            .label
            .iter()
            .map(|name| i18n::text(locale, &format!("app.{name}")).to_owned())
            .collect();
        parts.join(" › ")
    }
}

/// The app's wording for a response setting, keeping a custom format's own name.
fn response_label(locale: Locale, format_id: &str, name: &str, part: &str, raw: &str) -> String {
    let find = |format: &str| {
        let target = link(&["settings", "responses", &key(&format!("{format}_{part}"))]);
        catalog()
            .links
            .iter()
            .find(|item| item.link == target)
            .map(|item| item.label(locale))
    };
    if let Some(label) = find(format_id) {
        return label;
    }
    let shown =
        find("sms").and_then(|label| label.rsplit_once(" › ").map(|(_, rest)| rest.to_owned()));
    format!("{name} › {}", shown.as_deref().unwrap_or(raw))
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("link-catalog.json")).expect("link catalog is valid")
    })
}

pub fn link(parts: &[&str]) -> String {
    let encoded: Vec<String> = parts.iter().map(|part| encode(part)).collect();
    format!("storyloom://{}", encoded.join("/"))
}

fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|ch| match ch {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            '_' | '-' | '/' | ':' | '›' | '.' => ' ',
            other => other,
        })
        .collect()
}

fn key(value: &str) -> String {
    value.trim().to_lowercase().replace('-', "_")
}

fn short(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(60)
        .collect()
}

struct Entry {
    kind: &'static str,
    label: String,
    alias: String,
    link: String,
}

struct Links {
    locale: Locale,
    entries: Vec<Entry>,
}

impl Links {
    fn word(&self, key: &'static str) -> &'static str {
        i18n::text(self.locale, key)
    }

    fn add(&mut self, kind: &'static str, label: impl Into<String>, link: String) {
        let key = match kind {
            "profiles" => Some(words::aliases::PROFILES),
            "gallery" => Some(words::aliases::GALLERY),
            "chats" => Some(words::aliases::CHATS),
            "memory" => Some(words::aliases::MEMORY),
            "models" => Some(words::aliases::MODELS),
            "help" => Some(words::aliases::HELP),
            _ => None,
        };
        let alias = key.map_or_else(String::new, |key| {
            Locale::all()
                .map(|locale| i18n::text(locale, key))
                .collect::<Vec<_>>()
                .join(" ")
        });
        self.entries.push(Entry {
            kind,
            label: label.into(),
            alias,
            link,
        });
    }

    fn add_static(&mut self, item: &Static, owner: Option<(&str, &str, &str)>) {
        let kind = KINDS
            .iter()
            .copied()
            .find(|kind| *kind == item.kind)
            .unwrap_or("screens");
        let mut target = item.link.clone();
        let named = |locale: Locale| {
            let label = item.label(locale);
            match owner {
                Some((_, _, name)) => format!(
                    "{name} › {}",
                    label
                        .split_once(" › ")
                        .map_or(label.as_str(), |(_, rest)| rest)
                ),
                None => label,
            }
        };
        let label = named(self.locale);
        let alias = Locale::all()
            .filter(|locale| *locale != self.locale)
            .map(named)
            .collect::<Vec<_>>()
            .join(" ");
        if let Some((placeholder, id, _)) = owner {
            target = target.replacen(&format!("/{placeholder}"), &format!("/{}", encode(id)), 1);
        }
        self.entries.push(Entry {
            kind,
            label,
            alias,
            link: target,
        });
    }

    fn children(&mut self, placeholder: &str, id: &str, name: &str) {
        self.children_where(placeholder, id, name, |_| true);
    }

    fn children_where(&mut self, placeholder: &str, id: &str, name: &str, keep: fn(&str) -> bool) {
        let marker = format!("/{placeholder}/");
        for item in catalog()
            .links
            .iter()
            .filter(|item| item.link.contains(&marker) && !item.link.contains("ITEM_ID"))
        {
            if !keep(&item.link) {
                continue;
            }
            self.add_static(item, Some((placeholder, id, name)));
        }
    }
}

const PLACEHOLDERS: &[&str] = &["PROFILE_ID", "CHAT_ID", "BANK_ID", "MODEL_ID", "ITEM_ID"];

/// Finds the in-app links that best match a query.
pub fn find(
    runtime: &Runtime,
    query: &str,
    kind: &str,
    id: &str,
    language: &str,
    pages: &[(&str, &str)],
) -> Result<Value> {
    let kind = kind.trim().to_lowercase();
    if !kind.is_empty() && !KINDS.contains(&kind.as_str()) {
        return Err(Error::msg(format!(
            "kind must be one of {}",
            KINDS.join(", ")
        )));
    }
    let id = id.trim();
    let mut links = Links {
        locale: i18n::resolve(language, ""),
        entries: Vec::new(),
    };
    let wants = |name: &str| kind.is_empty() || kind == name;
    let overview = query.trim().is_empty() && kind.is_empty() && id.is_empty();
    let searching = !query.trim().is_empty();
    let expands = |candidate: &str| candidate == id || (id.is_empty() && searching);

    if id.is_empty() {
        for item in &catalog().links {
            let template = PLACEHOLDERS
                .iter()
                .any(|marker| item.link.contains(&format!("/{marker}")));
            let deep = item.link.matches('/').count() > 3;
            let top = !deep && matches!(item.kind.as_str(), "screens" | "settings");
            if template || response_detail(&item.link) || (overview && !top) {
                continue;
            }
            links.add_static(item, None);
        }
    }

    if wants("settings") && id.is_empty() && !overview {
        for format in runtime.response_settings()?.formats {
            let style = key(&format!("{}_style", format.id));
            let label = response_label(links.locale, &format.id, &format.name, "style", "style");
            links.add("settings", label, link(&["settings", "responses", &style]));
            for length in format.lengths {
                let name = key(&format!("{}_{}", format.id, length.length));
                let label = response_label(
                    links.locale,
                    &format.id,
                    &format.name,
                    &length.length,
                    &length.length,
                );
                links.add("settings", label, link(&["settings", "responses", &name]));
            }
        }
    }

    if wants("profiles") || wants("gallery") {
        for profile in runtime.list_profiles()? {
            if !id.is_empty() && profile.id != id {
                continue;
            }
            links.add(
                "profiles",
                format!("{} › {}", links.word(words::PROFILE), profile.name),
                link(&["profiles", &profile.id]),
            );
            if expands(&profile.id) {
                links.children("PROFILE_ID", &profile.id, &profile.name);
            }
            if wants("gallery") && !overview {
                if profile.avatar_path.is_some() {
                    links.add(
                        "gallery",
                        format!("{} › avatar", profile.name),
                        link(&["gallery", &profile.id, "avatar"]),
                    );
                }
                for item in runtime.list_gallery(&profile.id)? {
                    links.add(
                        "gallery",
                        format!("{} › {}: {}", profile.name, item.kind, short(&item.prompt)),
                        link(&["gallery", &profile.id, &item.id]),
                    );
                }
            }
        }
    }

    if wants("chats") {
        for chat in runtime.list_chats()? {
            if !id.is_empty() && chat.id != id {
                continue;
            }
            links.add(
                "chats",
                format!("{} › {}", links.word(words::CHAT), chat.name),
                link(&["chats", &chat.id]),
            );
            if expands(&chat.id) {
                links.children("CHAT_ID", &chat.id, &chat.name);
            }
            if chat.id == id {
                let visible: Vec<_> = chat
                    .messages
                    .iter()
                    .filter(|message| !message.hidden)
                    .collect();
                for message in &visible[visible.len().saturating_sub(10)..] {
                    links.add(
                        "chats",
                        format!("{} › {}", chat.name, short(&message.text)),
                        link(&["chats", &chat.id, "message", &message.id]),
                    );
                }
            }
        }
    }

    if wants("memory") {
        for bank in runtime.list_memory_banks()? {
            if !id.is_empty() && bank.id != id {
                continue;
            }
            links.add(
                "memory",
                format!("{} › {}", links.word(words::MEMORY_BANK), bank.name),
                link(&["memory", &bank.id]),
            );
            if expands(&bank.id) {
                links.children("BANK_ID", &bank.id, &bank.name);
            }
            if bank.id == id {
                for fact in runtime.list_bank_memories(&bank.id)? {
                    links.add(
                        "memory",
                        format!("{} › fact: {}", bank.name, short(&fact.text)),
                        link(&["memory", &bank.id, "facts", &fact.id]),
                    );
                }
                for summary in runtime.list_bank_summaries(&bank.id)? {
                    links.add(
                        "memory",
                        format!("{} › summary: {}", bank.name, short(&summary.text)),
                        link(&["memory", &bank.id, "summaries", &summary.id]),
                    );
                }
            }
        }
    }

    if wants("models") {
        let status = runtime.status()?;
        for model in status.models {
            let spec = model.spec;
            if !id.is_empty() && spec.id != id {
                continue;
            }
            if id.is_empty() && !model.installed && !model.missing && !searching {
                continue;
            }
            if !model.installed
                && !model.missing
                && !crate::model_options::search_enabled()
                && crate::model_options::find(&spec.id).is_none()
            {
                continue;
            }
            links.add(
                "models",
                format!("{} › {}", links.word(words::MODEL), spec.name),
                link(&["models", &spec.id]),
            );
            if overview {
                continue;
            }
            if expands(&spec.id) {
                let keep: fn(&str) -> bool = if spec.format == ModelFormat::Image {
                    |target: &str| !target.contains("/parts/")
                } else {
                    |target: &str| !target.contains("/parts")
                };
                links.children_where("MODEL_ID", &spec.id, &spec.name, keep);
            }
            if spec.format == ModelFormat::Image
                && model.installed
                && !crate::network::is_remote(&spec.id)
            {
                if let Ok(layout) = runtime.image_model_layout(&spec.id) {
                    for part in layout.parts {
                        let state = if part.present { "present" } else { "missing" };
                        links.add(
                            "models",
                            format!("{} › part {} ({state})", spec.name, part.label),
                            link(&["models", &spec.id, "parts", &part.role]),
                        );
                    }
                }
            }
        }
        if id.is_empty() && !overview {
            for runner in status.runners {
                links.add(
                    "models",
                    format!("Runner › {}", runner.spec.name),
                    link(&["models", "runners", &runner.spec.id]),
                );
            }
            for record in crate::download::list_downloads(&runtime.paths) {
                links.add(
                    "models",
                    format!("Download › {}", record.name),
                    link(&["models", "downloads", &record.id]),
                );
            }
        }
    }

    if wants("help") && id.is_empty() && !overview {
        for (topic, markdown) in pages {
            for line in markdown.lines() {
                let Some((heading, section)) = line
                    .strip_suffix('}')
                    .and_then(|rest| rest.rsplit_once(" {#"))
                else {
                    continue;
                };
                if !heading.starts_with('#') {
                    continue;
                }
                let text = heading.trim_start_matches('#').trim();
                let target = if heading.starts_with("# ") {
                    link(&["help", topic])
                } else {
                    link(&["help", topic, section])
                };
                links.add(
                    "help",
                    format!("{} › {topic} › {text}", links.word(words::HELP)),
                    target,
                );
            }
        }
    }

    let words: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
    let mut scored: Vec<(usize, usize)> = links
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| kind.is_empty() || entry.kind == kind)
        .map(|(index, entry)| {
            let hay = fold(&format!("{} {} {}", entry.label, entry.alias, entry.link));
            (
                words
                    .iter()
                    .filter(|word| hay.contains(word.as_str()))
                    .count(),
                index,
            )
        })
        .filter(|(score, _)| words.is_empty() || *score > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let best = scored.first().map_or(0, |(score, _)| *score);
    scored.retain(|(score, _)| *score == best);

    let found: Vec<Value> = scored
        .iter()
        .take(LIMIT)
        .map(|(_, index)| {
            let entry = &links.entries[*index];
            json!({ "label": entry.label, "link": entry.link })
        })
        .collect();
    let mut result = json!({ "format": catalog().format, "links": found, "total": scored.len() });
    if scored.len() > LIMIT || overview {
        result["hint"] = json!("Narrow the search with query or kind. Pass a saved id as id to list the sections and fields inside that profile, chat, memory bank, or model.");
    }
    Ok(result)
}

fn response_detail(link: &str) -> bool {
    link.contains("/settings/responses/sms_") || link.contains("/settings/responses/long_text_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_links_use_the_app_wording() {
        let portuguese = i18n::parse("pt-BR").unwrap();
        assert_eq!(
            response_label(Locale::default(), "sms", "x", "longest", "longest"),
            "SMS style text › Longest"
        );
        assert_eq!(
            response_label(portuguese, "long-text", "x", "style", "style"),
            "Texto longo › Texto do estilo"
        );
        assert_eq!(
            response_label(portuguese, "mine", "Mine", "short", "short"),
            "Mine › Curto"
        );
        assert_eq!(
            response_label(portuguese, "mine", "Mine", "odd", "odd"),
            "Mine › odd"
        );
    }
}
