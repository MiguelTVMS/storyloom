use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths::AppPaths;
use crate::profiles::new_id;
use crate::store::{self, now_ms};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    pub id: String,
    pub chat_id: Option<String>,
    pub persona_id: Option<String>,
    pub scope: String,
    pub kind: String,
    pub text: String,
    pub pinned: bool,
    pub user_edited: bool,
    #[serde(default)]
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_by: Option<String>,
    pub superseded_by: Option<String>,
    pub stale: bool,
    pub created_at: i64,
    pub source_message_ids: Vec<String>,
    #[serde(default)]
    pub bank_id: Option<String>,
    #[serde(default = "default_tense")]
    pub tense: String,
}

fn default_tense() -> String {
    "current".into()
}

pub fn is_past(memory: &Memory) -> bool {
    memory.tense == "past"
}

fn memory_id_token(text: &str) -> bool {
    let text = text.trim();
    text.starts_with("memory-")
        && text.len() > 7
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
}

/// Drop internal ids and tense labels so a stored line is a readable fact.
pub fn readable_memory_text(text: &str) -> Option<String> {
    let mut parts = Vec::new();
    for raw in text.split('|') {
        let mut part = raw.trim();
        if let Some(rest) = part
            .strip_prefix("past:")
            .or_else(|| part.strip_prefix("current:"))
        {
            part = rest.trim();
        } else if let Some(rest) = part
            .strip_prefix("Past:")
            .or_else(|| part.strip_prefix("Current:"))
        {
            part = rest.trim();
        }
        if part.is_empty()
            || memory_id_token(part)
            || part.eq_ignore_ascii_case("past")
            || part.eq_ignore_ascii_case("current")
        {
            continue;
        }
        if part.contains("memory-") {
            return None;
        }
        parts.push(part.to_string());
    }
    if parts.len() != 1 {
        return None;
    }
    Some(parts.remove(0))
}

fn chat_line_form(text: &str) -> String {
    let bare = text.trim().trim_matches('*').trim();
    past_wording(bare).to_lowercase()
}

pub fn copies_chat_line(text: &str, messages: &[crate::store::StoredMessage]) -> bool {
    copies_any_chat_line(
        text,
        messages
            .iter()
            .filter(|message| !message.hidden)
            .map(|message| message.text.as_str()),
    )
}

/// A stored fact may restate what the user said. It must not copy a reply or a question.
pub fn copies_reply_or_question(text: &str, messages: &[crate::store::StoredMessage]) -> bool {
    copies_reply_from_lines(
        text,
        messages
            .iter()
            .filter(|message| !message.hidden)
            .map(|message| (message.role.as_str(), message.text.as_str())),
    )
}

pub fn copies_reply_from_lines<'a>(
    text: &str,
    lines: impl IntoIterator<Item = (&'a str, &'a str)> + Clone,
) -> bool {
    let stated = lines
        .clone()
        .into_iter()
        .filter(|(role, line)| *role != "assistant" && !line.trim().ends_with('?'));
    if copies_any_chat_line(text, stated.map(|(_, line)| line)) {
        return false;
    }
    copies_any_chat_line(
        text,
        lines
            .into_iter()
            .filter(|(role, line)| *role == "assistant" || line.trim().ends_with('?'))
            .map(|(_, line)| line),
    )
}

pub fn copies_any_chat_line<'a>(text: &str, lines: impl IntoIterator<Item = &'a str>) -> bool {
    let needle = chat_line_form(text);
    if needle.is_empty() {
        return false;
    }
    lines.into_iter().any(|raw| {
        let line = chat_line_form(raw);
        !line.is_empty()
            && (needle == line
                || (line.chars().count() >= 16 && needle.contains(&line))
                || (needle.chars().count() >= 40 && line.contains(&needle))
                || rewrites_chat_line(&needle, &line))
    })
}

fn chat_tokens(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| word.len() >= 3)
        .map(str::to_string)
        .collect()
}

fn tokens_match(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let (short, long) = if left.len() <= right.len() {
        (left, right)
    } else {
        (right, left)
    };
    short.len() >= 4 && long.starts_with(short)
}

fn rewrites_chat_line(memory: &str, line: &str) -> bool {
    if line.chars().count() < 16 {
        return false;
    }
    let memory_len = memory.chars().count();
    let line_len = line.chars().count();
    if memory_len * 10 < line_len * 7 {
        return false;
    }
    let memory_tokens = chat_tokens(memory);
    let line_tokens = chat_tokens(line);
    if memory_tokens.len() < 4 || line_tokens.is_empty() {
        return false;
    }
    let shared = memory_tokens
        .iter()
        .filter(|word| line_tokens.iter().any(|other| tokens_match(word, other)))
        .count();
    shared * 5 >= memory_tokens.len() * 4
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MemoryDraft {
    pub id: Option<String>,
    pub chat_id: Option<String>,
    pub persona_id: Option<String>,
    pub scope: Option<String>,
    pub kind: Option<String>,
    pub text: String,
    pub pinned: Option<bool>,
    pub source_message_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedNote {
    pub kind: String,
    pub text: String,
}

pub fn list_for_chat(
    paths: &AppPaths,
    chat_id: &str,
    persona_id: Option<&str>,
) -> Result<Vec<Memory>> {
    store::list_memories(paths, Some(chat_id), persona_id)
}

pub fn save_memory(paths: &AppPaths, draft: MemoryDraft) -> Result<Memory> {
    let text = draft.text.trim();
    if text.is_empty() {
        return Err(Error::msg("memory text is empty"));
    }
    let scope = draft
        .scope
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("chat");
    if scope != "chat" && scope != "persona" {
        return Err(Error::msg("memory scope must be chat or persona"));
    }
    if scope == "persona" && draft.persona_id.as_deref().unwrap_or("").trim().is_empty() {
        return Err(Error::msg("persona memory needs a persona"));
    }
    let kind = draft
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("fact");
    if kind != "fact" && kind != "scene" {
        return Err(Error::msg("memory kind must be fact or scene"));
    }
    if let Some(id) = draft
        .id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        let mut memory = store::memory_by_id(paths, id)?;
        if memory_origin(&memory) == "model" {
            return Err(Error::msg("persona memories can only be deleted"));
        }
        if memory.text != text {
            memory.edited_by = Some("user".into());
        }
        memory.text = text.to_string();
        if draft
            .scope
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_some()
        {
            memory.scope = scope.to_string();
        }
        if draft
            .kind
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_some()
        {
            memory.kind = kind.to_string();
        }
        memory.pinned = draft.pinned.unwrap_or(memory.pinned);
        memory.chat_id = draft.chat_id.or(memory.chat_id);
        memory.persona_id = draft.persona_id.or(memory.persona_id);
        memory.user_edited = true;
        memory.origin = "user".into();
        memory.stale = false;
        if let Some(sources) = draft.source_message_ids {
            memory.source_message_ids = sources;
        }
        if memory.scope == "persona"
            && memory.bank_id.is_none()
            && memory.persona_id.as_deref().unwrap_or("").trim().is_empty()
        {
            return Err(Error::msg("persona memory needs a persona"));
        }
        store::update_memory(paths, &memory)?;
        return Ok(memory);
    }
    let memory = Memory {
        id: new_id("memory"),
        chat_id: draft.chat_id.filter(|id| !id.trim().is_empty()),
        persona_id: draft.persona_id.filter(|id| !id.trim().is_empty()),
        scope: scope.to_string(),
        kind: kind.to_string(),
        text: text.to_string(),
        pinned: draft.pinned.unwrap_or(false),
        user_edited: true,
        origin: "user".into(),
        superseded_by: None,
        stale: false,
        created_at: now_ms(),
        source_message_ids: draft.source_message_ids.unwrap_or_default(),
        bank_id: None,
        tense: "current".into(),
        edited_by: None,
    };
    let mut memory = memory;
    memory.bank_id = memory
        .persona_id
        .as_deref()
        .and_then(|id| crate::banks::bank_for_profile(paths, id).ok().flatten());
    store::insert_memory(paths, &memory)?;
    Ok(memory)
}

pub fn delete_memory(paths: &AppPaths, id: &str) -> Result<()> {
    store::delete_memory(paths, id)
}

pub fn memory_origin(memory: &Memory) -> &str {
    if memory.origin == "model" || memory.origin == "user" {
        memory.origin.as_str()
    } else if memory.user_edited {
        "user"
    } else {
        "model"
    }
}

pub fn mark_persona_scope(paths: &AppPaths, id: &str, persona_id: &str) -> Result<Memory> {
    let mut memory = store::memory_by_id(paths, id)?;
    if memory_origin(&memory) == "model" {
        return Err(Error::msg("persona memories can only be deleted"));
    }
    memory.scope = "persona".into();
    memory.persona_id = Some(persona_id.to_string());
    memory.user_edited = true;
    memory.origin = "user".into();
    store::update_memory(paths, &memory)?;
    Ok(memory)
}

pub fn parse_extraction(text: &str, light: bool) -> Vec<ExtractedNote> {
    let mut notes = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let (kind, body) = if let Some(rest) = line.strip_prefix("FACT:") {
            ("fact", rest.trim())
        } else if let Some(rest) = line.strip_prefix("SCENE:") {
            ("scene", rest.trim())
        } else {
            continue;
        };
        if body.is_empty() {
            continue;
        }
        let stored = if light {
            light_note(body)
        } else {
            body.to_string()
        };
        notes.push(ExtractedNote {
            kind: kind.into(),
            text: stored,
        });
    }
    notes
}

pub fn extraction_notes(model_text: &str, history: &str, light: bool) -> Vec<ExtractedNote> {
    let mut notes = parse_extraction(model_text, light);
    if notes.is_empty() {
        notes = loose_model_notes(model_text, light);
    }
    for note in conversation_notes(history, light) {
        if notes.len() >= 16 {
            break;
        }
        if !notes.iter().any(|existing| existing.text == note.text) {
            notes.push(note);
        }
    }
    notes
}

fn loose_model_notes(text: &str, light: bool) -> Vec<ExtractedNote> {
    let mut notes: Vec<ExtractedNote> = Vec::new();
    for raw in text.split(['\n', '.', '!', '?']) {
        if notes.len() >= 4 {
            break;
        }
        let line = raw
            .trim()
            .trim_start_matches(['-', '*', '•'])
            .trim()
            .trim_start_matches(|ch: char| ch.is_ascii_digit() || ch == '.' || ch == ')')
            .trim();
        if !usable_note(line) {
            continue;
        }
        let stored = if light {
            light_note(line)
        } else {
            line.to_string()
        };
        if stored.is_empty() || notes.iter().any(|note| note.text == stored) {
            continue;
        }
        notes.push(ExtractedNote {
            kind: "fact".into(),
            text: stored,
        });
    }
    notes
}

fn moved_fact_notes(turn: &str) -> Vec<ExtractedNote> {
    let mut notes = Vec::new();
    for line in turn.lines() {
        let Some(text) = line.strip_prefix("user:") else {
            continue;
        };
        let text = text.trim();
        let lower = text.to_lowercase();
        if text.ends_with('?') || !usable_note(text) {
            continue;
        }
        if lower.contains("move ") || lower.contains("pocket") || lower.contains(" from the ") {
            notes.push(ExtractedNote {
                kind: "fact".into(),
                text: text.trim_end_matches(['.', '!', '?']).to_string(),
            });
        }
    }
    notes
}

fn scene_notes(turn: &str) -> Vec<ExtractedNote> {
    let mut notes = Vec::new();
    for line in turn.lines() {
        let Some(text) = line.strip_prefix("user:") else {
            continue;
        };
        let text = text.trim();
        let lower = text.to_lowercase();
        let moved = [
            "walk", "leave", "left", "arrive", "enter", "standing", "go down", "go to",
        ]
        .iter()
        .any(|marker| lower.contains(marker));
        if !moved || text.ends_with('?') || !usable_note(text) {
            continue;
        }
        notes.push(ExtractedNote {
            kind: "scene".into(),
            text: text.trim_end_matches(['.', '!', '?']).to_string(),
        });
    }
    notes
}

fn unreport_fact(text: &str) -> String {
    let lower = text.to_lowercase();
    if let Some(index) = lower.find(" that ") {
        let rest = text[index + 6..].trim();
        if stated_fact(rest) || lasting_fact(rest) {
            return rest.to_string();
        }
    }
    text.to_string()
}

fn named_fact(text: &str, character: &str) -> String {
    let character = character.trim();
    if character.is_empty() {
        return text.to_string();
    }
    let lower = text.to_lowercase();
    let name = character.to_lowercase();
    if lower.contains(&name) {
        return text.to_string();
    }
    let trimmed = text.trim();
    let rewritten = if let Some(rest) = trimmed
        .strip_prefix("She ")
        .or_else(|| trimmed.strip_prefix("she "))
    {
        format!("{character} {rest}")
    } else if let Some(rest) = trimmed
        .strip_prefix("He ")
        .or_else(|| trimmed.strip_prefix("he "))
    {
        format!("{character} {rest}")
    } else if trimmed.starts_with("has ")
        || trimmed.starts_with("is ")
        || trimmed.starts_with("likes ")
        || trimmed.starts_with("works ")
        || trimmed.starts_with("lives ")
    {
        format!("{character} {trimmed}")
    } else {
        trimmed.to_string()
    };
    rewritten
        .replace(" his ", &format!(" {character}'s "))
        .replace(" her ", &format!(" {character}'s "))
}

fn user_turn_text(turn: &str) -> String {
    turn.lines()
        .filter_map(|line| line.strip_prefix("user:"))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn note_kept_from_turn(note: &str, user: &str, stored: &[Memory]) -> bool {
    if user.trim().is_empty() || passing_action(note) || !lasting_or_scene(note) {
        return false;
    }
    let changes_stored = stored.iter().any(|memory| {
        !memory.stale
            && memory.superseded_by.is_none()
            && !is_past(memory)
            && related_change(&memory.text, note)
    });
    if user_only_asks(user) {
        return changes_stored;
    }
    let note_tokens = content_tokens(note);
    let user_tokens = content_tokens(user);
    let shared = note_tokens
        .iter()
        .filter(|token| user_tokens.iter().any(|other| other == *token))
        .count();
    (shared >= 2 && shared * 2 >= note_tokens.len()) || changes_stored
}

fn user_only_asks(user: &str) -> bool {
    let text = user.trim();
    text.ends_with('?') && !stated_fact(text) && !remembered_line(text)
}

fn remembered_line(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "remember this",
        "remember that",
        "remember:",
        "don't forget",
        "do not forget",
        "keep this",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn lasting_or_scene(text: &str) -> bool {
    let lower = text.to_lowercase();
    if lower.contains("lets ") || lower.contains("let's ") || lower.starts_with("please ") {
        return false;
    }
    if lower.contains(" told ") || lower.contains("remember this") {
        return false;
    }
    if scene_beat(text) {
        return false;
    }
    stated_fact(text) || lasting_fact(text) || looks_like_scene(text)
}

fn memory_words(text: &str) -> String {
    let mut out = String::from(" ");
    for ch in text.to_lowercase().chars() {
        out.push(if ch.is_alphanumeric() { ch } else { ' ' });
    }
    out.push(' ');
    out
}

fn lasting_memory(text: &str) -> bool {
    let lower = memory_words(text);
    lasting_fact(text)
        || lower.contains(" usually ")
        || lower.contains(" works ")
        || lower.contains(" work ")
        || lower.contains(" likes ")
        || lower.contains(" keeps ")
        || lower.contains(" lives ")
}

fn completed_past_event(text: &str) -> bool {
    let lower = memory_words(text);
    lower.contains(" had ")
        && (lower.contains(" dinner ") || lower.contains(" work "))
        && !lower.contains(" tonight ")
        && !lower.contains(" invites ")
        && !lower.contains(" invitation ")
}

fn scene_beat(text: &str) -> bool {
    if lasting_memory(text) || completed_past_event(text) {
        return false;
    }
    let lower = text.to_lowercase();
    [
        "sets ",
        "set down",
        "looks at",
        "looking at",
        "glances",
        "glance ",
        "for a moment",
        "sits down",
        "sit down",
        "sits ",
        "sat down",
        "picks up",
        "puts down",
        "invites",
        "invited",
        "invitation",
        "accepts",
        "accepted",
        "proposes",
        "proposed",
        "asks what",
        "asks ",
        "watch the",
        "watches ",
        "sunrise",
        "dinner tonight",
        "pulls out",
        "stands up",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn passing_action(text: &str) -> bool {
    scene_beat(text)
}

fn lasting_fact(text: &str) -> bool {
    let lower = memory_words(text);
    [
        " lives ",
        " live ",
        " likes ",
        " like ",
        " works ",
        " work ",
        " finished ",
        " keeps ",
        " keeping ",
        " loves ",
        " married ",
        " reading ",
        " hidden ",
        " care ",
        " loves ",
        " love ",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn conversation_notes(history: &str, light: bool) -> Vec<ExtractedNote> {
    let mut remembered_notes: Vec<ExtractedNote> = Vec::new();
    let mut stated_notes: Vec<ExtractedNote> = Vec::new();
    for line in history.lines().rev() {
        let Some(text) = line.strip_prefix("user:") else {
            continue;
        };
        let text = text.trim();
        if text.is_empty() || text.ends_with('?') {
            continue;
        }
        let remembered = remembered_line(text);
        if !remembered && !stated_fact(text) {
            continue;
        }
        if !remembered && stated_notes.len() >= 4 {
            continue;
        }
        let body = remembered_body(text, remembered);
        if !usable_note(&body) {
            continue;
        }
        let stored = store_note(&body, light);
        if stored.is_empty() {
            continue;
        }
        let note = ExtractedNote {
            kind: if remembered || lasting_fact(&body) || stated_fact(&body) {
                "fact"
            } else {
                "scene"
            }
            .into(),
            text: stored,
        };
        let bucket = if remembered {
            &mut remembered_notes
        } else {
            &mut stated_notes
        };
        if !bucket.iter().any(|existing| existing.text == note.text) {
            bucket.push(note);
        }
    }
    remembered_notes.reverse();
    stated_notes.reverse();
    remembered_notes.extend(stated_notes);
    remembered_notes
}

fn remembered_body(text: &str, remembered: bool) -> String {
    if remembered {
        text.split_once(':')
            .map(|(_, rest)| rest.trim())
            .filter(|rest| !rest.is_empty())
            .unwrap_or(text)
            .to_string()
    } else {
        text.to_string()
    }
}

fn store_note(text: &str, light: bool) -> String {
    if light {
        light_note(text)
    } else {
        text.trim_end_matches(['.', '!', '?']).to_string()
    }
}

fn stated_fact(text: &str) -> bool {
    let lower = text.to_lowercase();
    if ["say ", "give ", "tell ", "ask ", "please ", "write "]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
    {
        return false;
    }
    [
        " is ",
        " are ",
        " keeps ",
        " keep ",
        " hidden ",
        " under ",
        " unless ",
        " lives ",
        " likes ",
        " works ",
        " finished ",
        " reading ",
        " care ",
        " loves ",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn usable_note(text: &str) -> bool {
    let lower = text.to_lowercase();
    let words = text.split_whitespace().count();
    words >= 4
        && text.len() >= 16
        && !lower.contains("storyloom_")
        && !lower.contains("asterisk")
        && !lower.contains("return lines")
        && !lower.starts_with("history:")
        && !lower.starts_with("fact:")
        && !lower.starts_with("scene:")
}

pub fn light_note(text: &str) -> String {
    let first = text.split(['.', '!', '?']).next().unwrap_or(text).trim();
    if first.len() > 80 {
        first.chars().take(80).collect()
    } else if first.is_empty() {
        text.chars().take(80).collect()
    } else {
        first.to_string()
    }
}

pub fn write_extracted(
    paths: &AppPaths,
    chat_id: &str,
    persona_id: &str,
    keep_persona_memory: bool,
    source_message_ids: &[String],
    notes: &[ExtractedNote],
) -> Result<Vec<Memory>> {
    let _ = keep_persona_memory;
    let mut written = Vec::new();
    let character = crate::profiles::profile_by_id(paths, persona_id)
        .map(|profile| profile.name)
        .unwrap_or_default();
    for note in split_notes(notes) {
        let note = ExtractedNote {
            kind: note.kind,
            text: named_fact(&unreport_fact(&note.text), &character),
        };
        if let Some(memory) = apply_note(paths, chat_id, persona_id, source_message_ids, &note)? {
            written.push(memory);
        }
    }
    Ok(written)
}

pub fn memories_in_play(paths: &AppPaths, chat_id: &str, persona_id: &str) -> Result<Vec<Memory>> {
    match crate::banks::bank_for_profile(paths, persona_id) {
        Ok(Some(bank_id)) => crate::banks::list_bank_memories(paths, &bank_id),
        _ => store::list_memories(paths, Some(chat_id), Some(persona_id)),
    }
}

fn apply_note(
    paths: &AppPaths,
    chat_id: &str,
    persona_id: &str,
    source_message_ids: &[String],
    note: &ExtractedNote,
) -> Result<Option<Memory>> {
    let Some(cleaned) = readable_memory_text(&note.text) else {
        return Ok(None);
    };
    let messages = store::all_messages(paths, chat_id).unwrap_or_default();
    if copies_reply_or_question(&cleaned, &messages) {
        return Ok(None);
    }
    let note = ExtractedNote {
        kind: note.kind.clone(),
        text: cleaned,
    };
    let text = note.text.as_str();
    if scene_beat(text) {
        return Ok(None);
    }
    if note.kind == "scene"
        && !looks_like_scene(text)
        && scene_notes(&format!("user: {text}")).is_empty()
    {
        return Ok(None);
    }
    let existing = memories_in_play(paths, chat_id, persona_id)?;
    let current: Vec<Memory> = existing
        .iter()
        .filter(|memory| !memory.stale && memory.superseded_by.is_none() && !is_past(memory))
        .cloned()
        .collect();
    if note.kind == "fact"
        && existing.iter().any(|memory| {
            memory.kind == "fact" && is_past(memory) && same_claim(&memory.text, text)
        })
        && current
            .iter()
            .any(|memory| memory.kind == "fact" && related_change(&memory.text, text))
    {
        return Ok(None);
    }
    if let Some(same) = current
        .iter()
        .find(|memory| memory.kind == note.kind && same_claim(&memory.text, text))
    {
        if memory_origin(same) == "user" || same.text == text {
            let mut kept = same.clone();
            merge_sources(&mut kept, source_message_ids);
            store::update_memory(paths, &kept)?;
            return Ok(Some(kept));
        }
        let mut kept = same.clone();
        merge_sources(&mut kept, source_message_ids);
        store::update_memory(paths, &kept)?;
        return Ok(Some(kept));
    }
    if note.kind == "scene" {
        for old in current.iter().filter(|memory| memory.kind == "scene") {
            if same_claim(&old.text, text) {
                continue;
            }
            move_to_past(paths, old)?;
        }
    } else {
        let related: Vec<Memory> = current
            .iter()
            .filter(|memory| memory.kind == "fact" && related_change(&memory.text, text))
            .cloned()
            .collect();
        if related.iter().any(|old| {
            memory_origin(old) == "user"
                && !places_differ(&old.text, text)
                && !state_changed(&old.text, text)
        }) {
            return insert_note(paths, chat_id, persona_id, source_message_ids, &note);
        }
        for old in &related {
            if memory_origin(old) != "user"
                || places_differ(&old.text, text)
                || state_changed(&old.text, text)
            {
                move_to_past(paths, old)?;
                retire_scenes_for_place(paths, &current, &old.text, text)?;
            }
        }
    }
    insert_note(paths, chat_id, persona_id, source_message_ids, &note)
}

fn retire_scenes_for_place(
    paths: &AppPaths,
    current: &[Memory],
    old_fact: &str,
    new_fact: &str,
) -> Result<()> {
    if !places_differ(old_fact, new_fact) {
        return Ok(());
    }
    let old_places = place_tokens(old_fact);
    if old_places.is_empty() {
        return Ok(());
    }
    for scene in current
        .iter()
        .filter(|memory| memory.kind == "scene" && !is_past(memory))
    {
        let scene_tokens = content_tokens(&scene.text);
        if old_places
            .iter()
            .any(|place| scene_tokens.iter().any(|token| token == place))
            && !place_tokens(new_fact)
                .iter()
                .any(|place| scene_tokens.iter().any(|token| token == place))
        {
            move_to_past(paths, scene)?;
        }
    }
    Ok(())
}

fn insert_note(
    paths: &AppPaths,
    chat_id: &str,
    persona_id: &str,
    source_message_ids: &[String],
    note: &ExtractedNote,
) -> Result<Option<Memory>> {
    let memory = Memory {
        id: new_id("memory"),
        chat_id: Some(chat_id.to_string()),
        persona_id: Some(persona_id.to_string()),
        scope: "chat".into(),
        kind: note.kind.clone(),
        text: note.text.trim().to_string(),
        pinned: false,
        user_edited: false,
        origin: "model".into(),
        superseded_by: None,
        stale: false,
        created_at: now_ms(),
        source_message_ids: source_message_ids.to_vec(),
        bank_id: crate::banks::bank_for_profile(paths, persona_id)
            .ok()
            .flatten(),
        tense: "current".into(),
        edited_by: None,
    };
    store::insert_memory(paths, &memory)?;
    Ok(Some(memory))
}

fn merge_sources(memory: &mut Memory, source_message_ids: &[String]) {
    for id in source_message_ids {
        if !memory.source_message_ids.iter().any(|seen| seen == id) {
            memory.source_message_ids.push(id.clone());
        }
    }
}

fn move_to_past(paths: &AppPaths, memory: &Memory) -> Result<()> {
    let mut old = memory.clone();
    old.tense = "past".into();
    if memory_origin(memory) != "user" {
        old.text = past_wording(&memory.text);
    }
    store::update_memory(paths, &old)
}

pub fn past_wording(text: &str) -> String {
    let mut out = text.trim().to_string();
    let replacements = [
        ("We are standing in", "They were in"),
        ("we are standing in", "they were in"),
        ("We are in", "They were in"),
        ("we are in", "they were in"),
        (" are standing in ", " were in "),
        (" is standing in ", " was in "),
        (" are in ", " were in "),
        (" is in ", " was in "),
        (" are ", " were "),
        (" is ", " was "),
        (" keeps ", " kept "),
        (" keep ", " kept "),
    ];
    for (from, to) in replacements {
        if out.contains(from) {
            out = out.replacen(from, to, 1);
            break;
        }
    }
    out
}

fn split_notes(notes: &[ExtractedNote]) -> Vec<ExtractedNote> {
    let mut out = Vec::new();
    for note in notes {
        let parts = split_claim_text(&note.text);
        let lasting_split = parts.len() >= 2
            && parts
                .iter()
                .all(|part| usable_note(part) && (stated_fact(part) || lasting_fact(part)));
        if lasting_split
            || (parts.len() == 2
                && usable_note(&parts[0])
                && usable_note(&parts[1])
                && splitable(&parts[0], &parts[1]))
        {
            for part in parts {
                out.push(ExtractedNote {
                    kind: note_kind(&part, &note.kind),
                    text: part.trim_end_matches('.').to_string(),
                });
            }
        } else if complete_note(&note.text) {
            out.push(note.clone());
        }
    }
    out
}

fn split_claim_text(text: &str) -> Vec<String> {
    let sentence_parts: Vec<String> = text
        .split(". ")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if sentence_parts.len() == 2 {
        return sentence_parts;
    }
    for marker in [", and ", " and "] {
        if let Some((left, right)) = text.split_once(marker) {
            let mut parts = comma_facts(left);
            if parts.is_empty() {
                parts.push(left.trim().to_string());
            }
            let right_parts = comma_facts(right);
            if right_parts.is_empty() {
                parts.push(right.trim().to_string());
            } else {
                parts.extend(right_parts);
            }
            return parts;
        }
    }
    let commas = comma_facts(text);
    if commas.len() >= 2 {
        return commas;
    }
    vec![text.trim().to_string()]
}

fn comma_facts(text: &str) -> Vec<String> {
    let parts: Vec<String> = text
        .split(", ")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if parts.len() >= 2
        && parts
            .iter()
            .all(|part| stated_fact(part) || lasting_fact(part))
    {
        parts
    } else {
        Vec::new()
    }
}

fn complete_note(text: &str) -> bool {
    let trimmed = text.trim().trim_end_matches(['.', '!', '?']);
    let last = trimmed
        .split_whitespace()
        .last()
        .unwrap_or("")
        .trim_matches(|ch: char| !ch.is_alphanumeric())
        .to_lowercase();
    usable_note(trimmed)
        && !matches!(
            last.as_str(),
            "in" | "at" | "on" | "under" | "into" | "to" | "from" | "the" | "a" | "an" | "and"
        )
}

fn splitable(left: &str, right: &str) -> bool {
    let left_scene = looks_like_scene(left);
    let right_scene = looks_like_scene(right);
    left_scene != right_scene || (places_differ(left, right) && !same_claim(left, right))
}

fn note_kind(text: &str, fallback: &str) -> String {
    if looks_like_scene(text) {
        "scene".into()
    } else if stated_fact(text) || fallback == "fact" {
        "fact".into()
    } else if fallback == "scene" {
        "scene".into()
    } else {
        "fact".into()
    }
}

fn looks_like_scene(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("standing in")
        || lower.contains("standing on")
        || lower.contains("walk down")
        || lower.contains("who is there")
        || (lower.starts_with("we ")
            || lower.starts_with("they ")
            || lower.contains(" we ")
            || lower.contains(" they "))
            && (lower.contains(" in the ")
                || lower.contains(" at the ")
                || lower.contains(" on the "))
}

pub fn same_claim(left: &str, right: &str) -> bool {
    if negated(left) != negated(right) {
        return false;
    }
    if numbers(left) != numbers(right) {
        return false;
    }
    if places_differ(left, right) {
        return false;
    }
    let left_place = current_place(left);
    let right_place = current_place(right);
    if !left_place.is_empty() && left_place == right_place {
        let shared_subject = claim_subject(left)
            .iter()
            .filter(|token| claim_subject(right).iter().any(|other| other == *token))
            .count();
        if shared_subject >= 2 {
            return true;
        }
    }
    let left_tokens = content_tokens(left);
    let right_tokens = content_tokens(right);
    if left_tokens.is_empty() || right_tokens.is_empty() {
        return left.trim().eq_ignore_ascii_case(right.trim());
    }
    let shared = left_tokens
        .iter()
        .filter(|token| right_tokens.iter().any(|other| other == *token))
        .count();
    let union = left_tokens.len() + right_tokens.len() - shared;
    let jaccard = shared as f32 / union.max(1) as f32;
    shared >= 2 && jaccard >= 0.6
}

pub fn related_change(left: &str, right: &str) -> bool {
    if same_claim(left, right) {
        return false;
    }
    let left_subject = claim_subject(left);
    let right_subject = claim_subject(right);
    let shared = left_subject
        .iter()
        .filter(|token| right_subject.iter().any(|other| other == *token))
        .count();
    if !shared_plain_object(left, right) && !same_relation(left, right) {
        return false;
    }
    if shared < 2 && !(shared == 1 && (places_differ(left, right) || state_changed(left, right))) {
        return false;
    }
    places_differ(left, right)
        || state_changed(left, right)
        || numbers(left) != numbers(right)
        || negated(left) != negated(right)
}

fn plain_tokens(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| word.len() >= 3)
        .filter(|word| word.chars().next().is_some_and(|ch| !ch.is_uppercase()))
        .map(|word| word.to_lowercase())
        .filter(|word| !is_common_token(word) && !location_word(word) && !is_state_word(word))
        .filter(|word| {
            !matches!(
                word.as_str(),
                "works" | "work" | "lives" | "live" | "care" | "loves" | "love" | "only" | "now"
            )
        })
        .collect()
}

fn shared_plain_object(left: &str, right: &str) -> bool {
    let right_tokens = plain_tokens(right);
    plain_tokens(left)
        .iter()
        .any(|token| right_tokens.iter().any(|other| other == token))
}

fn relation_family(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words
        .iter()
        .any(|word| matches!(*word, "works" | "work" | "job"))
    {
        return Some("work");
    }
    if words.iter().any(|word| matches!(*word, "lives" | "live")) {
        return Some("home");
    }
    if words
        .iter()
        .any(|word| matches!(*word, "keeps" | "keep" | "kept" | "keeping"))
    {
        return Some("keep");
    }
    if words
        .iter()
        .any(|word| matches!(*word, "reading" | "reads" | "finished" | "finish"))
    {
        return Some("book");
    }
    if words
        .iter()
        .any(|word| matches!(*word, "care" | "cares" | "loves" | "love"))
    {
        return Some("feeling");
    }
    None
}

fn same_relation(left: &str, right: &str) -> bool {
    matches!(
        (relation_family(left), relation_family(right)),
        (Some(left_family), Some(right_family)) if left_family == right_family
    )
}

fn location_word(token: &str) -> bool {
    matches!(
        token,
        "road"
            | "hill"
            | "city"
            | "gate"
            | "room"
            | "house"
            | "street"
            | "harbor"
            | "town"
            | "office"
            | "window"
            | "wall"
            | "library"
            | "desk"
            | "cabinet"
            | "drawer"
            | "coat"
            | "milestone"
    )
}

fn claim_subject(text: &str) -> Vec<String> {
    let places = place_tokens(text);
    content_tokens(text)
        .into_iter()
        .filter(|token| !places.iter().any(|place| place == token) && !is_state_word(token))
        .collect()
}

fn places_differ(left: &str, right: &str) -> bool {
    let left_places = current_place(left);
    let right_places = current_place(right);
    if left_places.is_empty() || right_places.is_empty() {
        return false;
    }
    left_places != right_places
}

fn current_place(text: &str) -> Vec<String> {
    let groups = place_groups(text);
    groups.last().cloned().unwrap_or_default()
}

fn place_tokens(text: &str) -> Vec<String> {
    place_groups(text).into_iter().flatten().collect()
}

fn place_groups(text: &str) -> Vec<Vec<String>> {
    let words: Vec<String> = text
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect();
    let mut groups = Vec::new();
    let mut index = 0;
    while index < words.len() {
        if matches!(
            words[index].as_str(),
            "in" | "at" | "on" | "under" | "into" | "inside" | "from" | "to" | "above" | "near"
        ) {
            index += 1;
            while index < words.len() && is_common_token(&words[index]) {
                index += 1;
            }
            let mut group = Vec::new();
            while index < words.len()
                && !is_common_token(&words[index])
                && !is_state_word(&words[index])
            {
                if matches!(
                    words[index].as_str(),
                    "in" | "at"
                        | "on"
                        | "under"
                        | "into"
                        | "inside"
                        | "from"
                        | "to"
                        | "above"
                        | "near"
                ) {
                    break;
                }
                group.push(words[index].clone());
                index += 1;
                if group.len() >= 4 {
                    break;
                }
            }
            if !group.is_empty() {
                groups.push(group);
            }
            continue;
        }
        index += 1;
    }
    groups
}

fn state_changed(left: &str, right: &str) -> bool {
    let left_state = state_words(left);
    let right_state = state_words(right);
    !left_state.is_empty() && !right_state.is_empty() && left_state != right_state
}

fn state_words(text: &str) -> Vec<String> {
    content_tokens(text)
        .into_iter()
        .filter(|token| is_state_word(token))
        .collect()
}

fn is_state_word(token: &str) -> bool {
    matches!(
        token,
        "keeps"
            | "keep"
            | "kept"
            | "keeping"
            | "lost"
            | "lose"
            | "hidden"
            | "found"
            | "moves"
            | "moved"
            | "stays"
            | "stay"
            | "reading"
            | "reads"
            | "finished"
            | "finish"
            | "care"
            | "cares"
            | "loves"
            | "love"
    )
}

fn negated(text: &str) -> bool {
    let lower = format!(" {} ", text.to_lowercase());
    lower.contains(" not ")
        || lower.contains(" no ")
        || lower.contains(" never ")
        || lower.contains("n't ")
}

fn numbers(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| word.chars().any(|ch| ch.is_ascii_digit()))
        .map(|word| word.to_lowercase())
        .collect()
}

fn content_tokens(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .filter(|word| !is_common_token(word))
        .collect()
}

fn is_common_token(token: &str) -> bool {
    matches!(
        token,
        "a" | "an"
            | "the"
            | "and"
            | "or"
            | "but"
            | "if"
            | "of"
            | "to"
            | "in"
            | "on"
            | "at"
            | "for"
            | "with"
            | "from"
            | "by"
            | "as"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "am"
            | "my"
            | "your"
            | "his"
            | "her"
            | "their"
            | "our"
            | "we"
            | "they"
            | "i"
            | "you"
            | "he"
            | "she"
            | "it"
            | "this"
            | "that"
            | "there"
            | "here"
    )
}

pub fn similar_memories(memories: &[Memory], turn: &str, limit: usize) -> Vec<Memory> {
    let turn_tokens = content_tokens(turn);
    let mut ranked: Vec<(usize, Memory)> = memories
        .iter()
        .filter(|memory| !memory.stale && memory.superseded_by.is_none())
        .map(|memory| {
            let overlap = content_tokens(&memory.text)
                .iter()
                .filter(|token| turn_tokens.iter().any(|other| other == *token))
                .count();
            let scene_bonus = if memory.kind == "scene" && !is_past(memory) {
                1
            } else {
                0
            };
            (overlap + scene_bonus, memory.clone())
        })
        .filter(|(score, _)| *score > 0)
        .collect();
    ranked.sort_by(|left, right| right.0.cmp(&left.0));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, memory)| memory)
        .collect()
}

const MEMORY_RETURN_LINES: &str = "Return only these lines:\nNEW FACT: ...\nNEW SCENE: ...\nSAME: <id>\nCHANGE: <id> | <new current sentence>\nPAST: <id> | <past sentence>\nIf nothing durable changed, return NONE.\nUse an id only on a SAME, CHANGE, or PAST line. Do not put an id inside a fact.\nDo not return a passing action, a scene beat, or a line that restates the reply.\n";

fn memory_name_block(character_name: &str, user_name: &str) -> String {
    let character = character_name.trim();
    let user = user_name.trim();
    let mut block = String::new();
    if !character.is_empty() {
        block.push_str("Character: ");
        block.push_str(character);
        block.push('\n');
    }
    if !user.is_empty() {
        block.push_str("User: ");
        block.push_str(user);
        block.push('\n');
    }
    if !character.is_empty() || !user.is_empty() {
        block.push_str("Use these names in every fact. ");
        if !character.is_empty() {
            block.push_str("The character is ");
            block.push_str(character);
            block.push_str(". ");
        }
        if !user.is_empty() {
            block.push_str("The user is ");
            block.push_str(user);
            block.push_str(". ");
        }
        block.push_str("Do not call the character or the user by a model name.\n");
    } else {
        block.push_str("Do not call the character or the user by a model name.\n");
    }
    block
}

fn memory_instruction_block(instructions: &str) -> String {
    let text = instructions.trim();
    if text.is_empty() {
        crate::settings::default_memory_instructions()
    } else {
        text.to_string()
    }
}

fn push_stored_memories(block: &mut String, stored: &[Memory]) {
    block.push_str("Stored:\n");
    if stored.is_empty() {
        block.push_str("(none)\n");
        return;
    }
    for memory in stored {
        block.push_str(&format!(
            "{} | {} | {} | {}\n",
            memory.id, memory.kind, memory.tense, memory.text
        ));
    }
}

pub fn memory_update_prompt(
    turn: &str,
    stored: &[Memory],
    instructions: &str,
    character_name: &str,
    user_name: &str,
) -> String {
    let mut block = String::from("STORYLOOM_MEMORY\n");
    block.push_str(&memory_instruction_block(instructions));
    block.push('\n');
    block.push_str(&memory_name_block(character_name, user_name));
    block.push_str("Read only this turn and the stored memories.\n");
    block.push_str(MEMORY_RETURN_LINES);
    block.push_str("Turn:\n");
    block.push_str(turn);
    block.push('\n');
    push_stored_memories(&mut block, stored);
    block
}

pub fn memory_cleanup_prompt(
    stored: &[Memory],
    chat_lines: &[String],
    instructions: &str,
    character_name: &str,
    user_name: &str,
) -> String {
    let mut block = String::from("STORYLOOM_MEMORY\nSTORYLOOM_MEMORY_CLEANUP\n");
    block.push_str(&memory_instruction_block(instructions));
    block.push('\n');
    block.push_str(&memory_name_block(character_name, user_name));
    block.push_str("Clean the stored memories. Merge duplicates, keep lasting facts, keep an earlier lasting fact as past, and drop passing actions, scene beats, reply-like lines, and questions.\n");
    block.push_str(MEMORY_RETURN_LINES);
    push_stored_memories(&mut block, stored);
    block.push_str("Chat lines:\n");
    if chat_lines.is_empty() {
        block.push_str("(none)\n");
    } else {
        for line in chat_lines {
            block.push_str(line);
            block.push('\n');
        }
    }
    block
}

pub fn parse_memory_update(
    text: &str,
) -> (
    Vec<String>,
    Vec<(String, String)>,
    Vec<(String, Option<String>)>,
    Vec<ExtractedNote>,
) {
    let mut same = Vec::new();
    let mut changes = Vec::new();
    let mut past = Vec::new();
    let mut notes = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.eq_ignore_ascii_case("NONE") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("SAME:") {
            let id = rest.trim();
            if !id.is_empty() {
                same.push(id.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("CHANGE:") {
            if let Some((id, body)) = rest.split_once('|') {
                let id = id.trim();
                let body = body.trim();
                if !id.is_empty() && !body.is_empty() {
                    changes.push((id.to_string(), body.to_string()));
                }
            }
        } else if let Some(rest) = line.strip_prefix("PAST:") {
            if let Some((id, body)) = rest.split_once('|') {
                let id = id.trim();
                let body = body.trim();
                if !id.is_empty() {
                    past.push((
                        id.to_string(),
                        if body.is_empty() {
                            None
                        } else {
                            Some(body.to_string())
                        },
                    ));
                }
            } else if !rest.trim().is_empty() {
                past.push((rest.trim().to_string(), None));
            }
        } else if let Some(rest) = line.strip_prefix("NEW FACT:") {
            if !rest.trim().is_empty() {
                notes.push(ExtractedNote {
                    kind: "fact".into(),
                    text: rest.trim().to_string(),
                });
            }
        } else if let Some(rest) = line.strip_prefix("NEW SCENE:") {
            if !rest.trim().is_empty() {
                notes.push(ExtractedNote {
                    kind: "scene".into(),
                    text: rest.trim().to_string(),
                });
            }
        }
    }
    if notes.is_empty() && same.is_empty() && changes.is_empty() && past.is_empty() {
        notes = parse_extraction(text, false);
    }
    (same, changes, past, notes)
}

pub fn apply_memory_update(
    paths: &AppPaths,
    chat_id: &str,
    persona_id: &str,
    source_message_ids: &[String],
    model_text: &str,
    turn: &str,
) -> Result<Vec<Memory>> {
    let (same, changes, past, mut notes) = parse_memory_update(model_text);
    let decided = !same.is_empty() || !changes.is_empty() || !past.is_empty() || !notes.is_empty();
    if !decided {
        notes = conversation_notes(turn, false);
        notes.extend(scene_notes(turn));
        notes.extend(moved_fact_notes(turn));
    } else {
        for note in conversation_notes(turn, false)
            .into_iter()
            .chain(scene_notes(turn))
            .chain(moved_fact_notes(turn))
        {
            if !notes.iter().any(|existing| {
                same_claim(&existing.text, &note.text) || existing.text == note.text
            }) {
                notes.push(note);
            }
        }
    }
    for note in &mut notes {
        note.text = unreport_fact(&note.text);
    }
    if !turn.trim().is_empty() {
        let user = user_turn_text(turn);
        let stored = memories_in_play(paths, chat_id, persona_id).unwrap_or_default();
        notes.retain(|note| note_kept_from_turn(&note.text, &user, &stored));
        if let Ok(profile) = crate::profiles::profile_by_id(paths, persona_id) {
            for note in &mut notes {
                note.text = named_fact(&note.text, &profile.name);
            }
        }
    }
    for id in same {
        if let Ok(mut memory) = store::memory_by_id(paths, &id) {
            merge_sources(&mut memory, source_message_ids);
            store::update_memory(paths, &memory)?;
        }
    }
    for (id, text) in &changes {
        if let Ok(old) = store::memory_by_id(paths, &id) {
            if memory_origin(&old) != "user"
                || places_differ(&old.text, &text)
                || state_changed(&old.text, &text)
            {
                move_to_past(paths, &old)?;
            }
            let kind = old.kind.clone();
            let Some(text) = readable_memory_text(&text) else {
                continue;
            };
            apply_note(
                paths,
                chat_id,
                persona_id,
                source_message_ids,
                &ExtractedNote { kind, text },
            )?;
        }
    }
    for (id, text) in past {
        if let Ok(mut old) = store::memory_by_id(paths, &id) {
            if !notes
                .iter()
                .any(|note| related_change(&old.text, &note.text))
                && !changes
                    .iter()
                    .any(|(change_id, _)| change_id == id.as_str())
            {
                continue;
            }
            old.tense = "past".into();
            if let Some(wording) = text {
                if memory_origin(&old) != "user" {
                    if let Some(cleaned) = readable_memory_text(&wording) {
                        let messages = store::all_messages(paths, chat_id).unwrap_or_default();
                        if !copies_reply_or_question(&cleaned, &messages) {
                            old.text = cleaned;
                        }
                    }
                }
            } else if memory_origin(&old) != "user" {
                old.text = past_wording(&old.text);
            }
            store::update_memory(paths, &old)?;
        }
    }
    let written = write_extracted(
        paths,
        chat_id,
        persona_id,
        false,
        source_message_ids,
        &notes,
    )?;
    consolidate_memories(paths, chat_id, persona_id)?;
    Ok(written)
}

pub fn consolidate_memories(paths: &AppPaths, chat_id: &str, persona_id: &str) -> Result<()> {
    let stored = memories_in_play(paths, chat_id, persona_id)?;
    let current: Vec<Memory> = stored
        .into_iter()
        .filter(|memory| !memory.stale && memory.superseded_by.is_none() && !is_past(memory))
        .collect();
    for (index, memory) in current.iter().enumerate() {
        let parts = split_notes(&[ExtractedNote {
            kind: memory.kind.clone(),
            text: memory.text.clone(),
        }]);
        if parts.len() > 1 && memory_origin(memory) != "user" {
            let mut retired = memory.clone();
            retired.superseded_by = Some(parts[0].text.clone());
            store::update_memory(paths, &retired)?;
            write_extracted(
                paths,
                chat_id,
                persona_id,
                false,
                &memory.source_message_ids,
                &parts,
            )?;
        }
        for other in current.iter().skip(index + 1) {
            if memory.kind != other.kind || !same_claim(&memory.text, &other.text) {
                continue;
            }
            let keep_left =
                memory_origin(memory) == "user" || memory.created_at >= other.created_at;
            let (keep, drop) = if keep_left {
                (memory, other)
            } else {
                (other, memory)
            };
            if memory_origin(drop) == "user" {
                continue;
            }
            let mut kept = store::memory_by_id(paths, &keep.id)?;
            merge_sources(&mut kept, &drop.source_message_ids);
            store::update_memory(paths, &kept)?;
            let mut retired = store::memory_by_id(paths, &drop.id)?;
            retired.superseded_by = Some(keep.id.clone());
            store::update_memory(paths, &retired)?;
        }
    }
    let messages = store::all_messages(paths, chat_id).unwrap_or_default();
    for mut memory in memories_in_play(paths, chat_id, persona_id)? {
        if memory.stale || memory.superseded_by.is_some() || memory_origin(&memory) == "user" {
            continue;
        }
        let Some(cleaned) = readable_memory_text(&memory.text) else {
            delete_memory(paths, &memory.id)?;
            continue;
        };
        if copies_reply_or_question(&cleaned, &messages) || scene_beat(&cleaned) {
            delete_memory(paths, &memory.id)?;
            continue;
        }
        if cleaned != memory.text {
            let mut updated = memory;
            updated.text = cleaned;
            store::update_memory(paths, &updated)?;
            memory = updated;
        }
        if completed_past_event(&memory.text) && !is_past(&memory) {
            move_to_past(paths, &memory)?;
        }
    }
    let scenes: Vec<Memory> = memories_in_play(paths, chat_id, persona_id)?
        .into_iter()
        .filter(|memory| {
            memory.kind == "scene"
                && !memory.stale
                && memory.superseded_by.is_none()
                && !is_past(memory)
        })
        .collect();
    if scenes.len() > 1 {
        let newest = scenes
            .iter()
            .max_by_key(|memory| memory.created_at)
            .unwrap();
        for scene in &scenes {
            if scene.id != newest.id {
                move_to_past(paths, scene)?;
            }
        }
    }
    Ok(())
}

pub fn extraction_prompt(history: &str, light: bool) -> String {
    let detail = if light {
        "Write lighter notes. One short sentence per line."
    } else {
        "Write self-contained notes the story may need again."
    };
    format!(
        "STORYLOOM_EXTRACT\n{detail}\nReturn lines that start with FACT: or SCENE:.\nHistory:\n{history}"
    )
}

pub fn turn_blob(user: &str, reply: &str) -> String {
    format!("user: {user}\nassistant: {reply}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::Chat;
    use crate::store::save_new_chat;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, AppPaths) {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["u".into()],
                ai_profile_ids: vec!["ai-1".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        (dir, paths)
    }

    #[test]
    fn saves_lists_and_scopes_memories() {
        let (_dir, paths) = setup();
        let saved = save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                persona_id: Some("ai-1".into()),
                text: "Mara promised to wait.".into(),
                pinned: Some(true),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        assert!(saved.user_edited);
        assert_eq!(saved.origin, "user");
        let edited = save_memory(
            &paths,
            MemoryDraft {
                id: Some(saved.id.clone()),
                chat_id: Some("chat-1".into()),
                text: "Mara promised to wait by the boat.".into(),
                kind: Some("fact".into()),
                scope: Some("chat".into()),
                pinned: Some(true),
                source_message_ids: Some(vec!["msg-1".into()]),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        assert_eq!(edited.text, "Mara promised to wait by the boat.");
        assert!(edited.pinned);
        let scoped = mark_persona_scope(&paths, &saved.id, "ai-1").unwrap();
        let preserved = save_memory(
            &paths,
            MemoryDraft {
                id: Some(saved.id.clone()),
                text: "Mara promised to wait on the wall.".into(),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        assert_eq!(preserved.scope, "persona");
        assert_eq!(preserved.kind, "fact");
        assert!(preserved.pinned);
        assert_eq!(scoped.scope, "persona");
        assert_eq!(
            list_for_chat(&paths, "chat-1", Some("ai-1")).unwrap().len(),
            1
        );
        delete_memory(&paths, &saved.id).unwrap();
        assert!(save_memory(&paths, MemoryDraft::default()).is_err());
        assert!(save_memory(
            &paths,
            MemoryDraft {
                text: "x".into(),
                scope: Some("world".into()),
                ..MemoryDraft::default()
            }
        )
        .is_err());
        assert!(save_memory(
            &paths,
            MemoryDraft {
                text: "x".into(),
                scope: Some("persona".into()),
                ..MemoryDraft::default()
            }
        )
        .is_err());
        assert!(save_memory(
            &paths,
            MemoryDraft {
                text: "x".into(),
                kind: Some("lore".into()),
                ..MemoryDraft::default()
            }
        )
        .is_err());
    }

    #[test]
    fn extracts_notes_and_supersedes_conflicts() {
        let notes = parse_extraction(
            "FACT: Mara keeps a lantern.\nSCENE: They met at the harbor.\nnoise\nFACT:\n",
            false,
        );
        assert_eq!(notes.len(), 2);
        let light = parse_extraction("FACT: Mara keeps a lantern and a long rope besides other gear that would not fit a short note.", true);
        assert!(light[0].text.len() <= 80);
        assert_eq!(light_note(""), "");
        assert!(extraction_prompt("Hello", true).contains("STORYLOOM_EXTRACT"));
        let prompt = memory_update_prompt(
            "user: We are in the lantern room.",
            &[],
            &crate::settings::default_memory_instructions(),
            "Helena Dias",
            "Miguel",
        );
        assert!(prompt.contains("STORYLOOM_MEMORY"));
        assert!(prompt.contains("one short present-tense line"));
        assert!(prompt.contains("Do not copy the reply"));
        let cleanup = memory_cleanup_prompt(
            &[],
            &["How are you today?".into()],
            "Keep the spare key.",
            "Helena Dias",
            "Miguel",
        );
        assert!(cleanup.contains("STORYLOOM_MEMORY_CLEANUP"));
        assert!(cleanup.contains("Keep the spare key."));
        assert!(cleanup.contains("How are you today?"));
        let prose = extraction_notes(
            "The brass key to the lantern room is hidden under the blue enamel mug. The key is hidden under the blue mug.",
            "user: Hello Neris.",
            true,
        );
        assert!(prose
            .iter()
            .any(|note| note.text.to_lowercase().contains("brass key")));
        let from_chat = extraction_notes(
            "I cannot list facts.",
            "user: Remember this: the brass key to the lantern room is hidden under the blue enamel mug.\nuser: Where is the key?",
            false,
        );
        assert!(from_chat
            .iter()
            .any(|note| note.text.contains("blue enamel mug")));
        let chatter = extraction_notes(
            "",
            "user: Say again where the brass key is hidden.\nuser: Give me a longer answer about the lantern.\nuser: The wind is up on the east pier tonight, and the lamp is lit.",
            false,
        );
        assert!(chatter.iter().any(|note| note.text.contains("lamp is lit")));
        assert!(!chatter
            .iter()
            .any(|note| note.text.to_lowercase().starts_with("say again")));
        assert!(!chatter
            .iter()
            .any(|note| note.text.to_lowercase().starts_with("give me")));
        let prefixed = extraction_notes(
            "FACT: Mara keeps a lantern.\nSCENE: They met at the harbor.",
            "user: Remember this: the brass key is under the mug.",
            false,
        );
        assert_eq!(prefixed.len(), 3);
        assert!(prefixed.iter().any(|note| note.text.contains("brass key")));
        let (_dir, paths) = setup();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            true,
            &["msg-1".into()],
            &[ExtractedNote {
                kind: "fact".into(),
                text: "Mara keeps a lantern.".into(),
            }],
        )
        .unwrap();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-2".into()],
            &[ExtractedNote {
                kind: "fact".into(),
                text: "Mara lost the lantern.".into(),
            }],
        )
        .unwrap();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-2b".into()],
            &[ExtractedNote {
                kind: "fact".into(),
                text: "The spare oar is under the third bench.".into(),
            }],
        )
        .unwrap();
        let listed = list_for_chat(&paths, "chat-1", Some("ai-1")).unwrap();
        assert!(listed
            .iter()
            .any(|memory| { memory.text.contains("kept a lantern") && memory.tense == "past" }));
        assert!(listed.iter().any(|memory| {
            memory.text.contains("spare oar")
                && memory.superseded_by.is_none()
                && memory.tense == "current"
        }));
        assert!(listed.iter().any(|memory| {
            memory.text.contains("lost the lantern")
                && memory.superseded_by.is_none()
                && memory.tense == "current"
        }));
        assert_eq!(
            listed
                .iter()
                .filter(|memory| memory.scope == "persona")
                .count(),
            0
        );
        assert!(listed.iter().any(|memory| memory.origin == "model"));
        let model_memory = listed
            .iter()
            .find(|memory| memory.origin == "model")
            .unwrap();
        assert!(save_memory(
            &paths,
            MemoryDraft {
                id: Some(model_memory.id.clone()),
                text: "rewritten".into(),
                ..MemoryDraft::default()
            }
        )
        .is_err());
        assert!(mark_persona_scope(&paths, &model_memory.id, "ai-1").is_err());
        delete_memory(&paths, &model_memory.id).unwrap();
        let edited = save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                text: "Mara keeps a lantern.".into(),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-3".into()],
            &[ExtractedNote {
                kind: "fact".into(),
                text: "Mara keeps a lantern.".into(),
            }],
        )
        .unwrap();
        assert!(store::memory_by_id(&paths, &edited.id).unwrap().user_edited);
        let before = list_for_chat(&paths, "chat-1", Some("ai-1")).unwrap().len();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-4".into()],
            &[ExtractedNote {
                kind: "fact".into(),
                text: "Mara keeps a lantern.".into(),
            }],
        )
        .unwrap();
        assert_eq!(
            list_for_chat(&paths, "chat-1", Some("ai-1")).unwrap().len(),
            before
        );
        assert!(same_claim(
            "The spare brass key is in the blue tin.",
            "The spare brass key stays in the blue tin."
        ));
        assert!(!same_claim(
            "The spare brass key is in the blue tin.",
            "The spare brass key is in the coat pocket."
        ));
        assert!(same_claim(
            "I move the spare brass key from the blue tin into my coat pocket",
            "Remember that the spare brass key stays in my coat pocket"
        ));
        assert!(related_change(
            "The spare brass key is in the blue tin.",
            "The spare brass key is in the coat pocket."
        ));
        assert!(!same_claim("Mara keeps a lantern.", "Nia keeps a lantern."));
        assert!(!related_change(
            "The brass key is hidden under the mug.",
            "The spare lantern glass is in the crate."
        ));
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-place".into()],
            &[ExtractedNote {
                kind: "scene".into(),
                text: "We are standing in the lantern room.".into(),
            }],
        )
        .unwrap();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-harbor".into()],
            &[ExtractedNote {
                kind: "scene".into(),
                text: "We are standing on the harbor wall.".into(),
            }],
        )
        .unwrap();
        let after_move = list_for_chat(&paths, "chat-1", Some("ai-1")).unwrap();
        assert!(after_move.iter().any(|memory| {
            memory.kind == "scene" && memory.tense == "past" && memory.text.contains("lantern room")
        }));
        assert!(after_move.iter().any(|memory| {
            memory.kind == "scene"
                && memory.tense == "current"
                && memory.text.contains("harbor wall")
        }));
        let before_para = after_move.len();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-para".into()],
            &[ExtractedNote {
                kind: "scene".into(),
                text: "We are standing on the harbor wall.".into(),
            }],
        )
        .unwrap();
        assert_eq!(
            list_for_chat(&paths, "chat-1", Some("ai-1")).unwrap().len(),
            before_para
        );
        apply_memory_update(
            &paths,
            "chat-1",
            "ai-1",
            &["msg-none".into()],
            "NONE",
            "user: Hello there.",
        )
        .unwrap();
        consolidate_memories(&paths, "chat-1", "ai-1").unwrap();
        crate::store::append_message(
            &paths,
            "chat-1",
            &crate::chats::ChatMessage {
                id: "msg-chat-copy".into(),
                role: "assistant".into(),
                speaker_id: "ai-1".into(),
                text: "I see you, Miguel. How can I help you today?".into(),
                created_at: 2,
                ..crate::chats::ChatMessage::default()
            },
        )
        .unwrap();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-chat-copy".into()],
            &[ExtractedNote {
                kind: "fact".into(),
                text: "The spare key is in the tin.".into(),
            }],
        )
        .unwrap();
        let mut copied = list_for_chat(&paths, "chat-1", Some("ai-1"))
            .unwrap()
            .into_iter()
            .find(|memory| memory.text.contains("spare key"))
            .unwrap();
        copied.id = "memory-chat-copy".into();
        copied.text = "I see you, Miguel. How can I help you today?".into();
        crate::store::insert_memory(&paths, &copied).unwrap();
        consolidate_memories(&paths, "chat-1", "ai-1").unwrap();
        let cleaned = list_for_chat(&paths, "chat-1", Some("ai-1")).unwrap();
        assert!(cleaned
            .iter()
            .any(|memory| memory.text.contains("spare key")));
        assert!(!cleaned
            .iter()
            .any(|memory| memory.text.contains("I see you")));
        assert!(parse_memory_update("NEW FACT: The key is in the tin.\nSAME: mem-1\nCHANGE: mem-2 | The key is in the pocket.\nPAST: mem-3 | They were in the room.").0.contains(&"mem-1".into()));
        assert_eq!(
            past_wording("The spare brass key is in the blue tin."),
            "The spare brass key was in the blue tin."
        );
        assert!(
            similar_memories(&after_move, "Where is the harbor wall?", 3)
                .iter()
                .any(|memory| memory.text.contains("harbor"))
        );
        assert_eq!(turn_blob("Hi", "Hello"), "user: Hi\nassistant: Hello");
        let mixed = split_notes(&[ExtractedNote {
            kind: "fact".into(),
            text:
                "We are standing in the lantern room, and the spare brass key is in the blue tin."
                    .into(),
        }]);
        assert_eq!(mixed.len(), 2);
        assert!(mixed
            .iter()
            .any(|note| note.kind == "scene" && note.text.contains("lantern room")));
        assert!(mixed
            .iter()
            .any(|note| note.kind == "fact" && note.text.contains("blue tin")));
        assert!(split_notes(&[ExtractedNote {
            kind: "fact".into(),
            text: "The spare brass key is in".into(),
        }])
        .is_empty());
        assert!(
            scene_notes("user: We leave the lantern room and walk down to the harbor wall.")
                .iter()
                .any(|note| note.text.contains("harbor wall"))
        );
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-tide".into()],
            &[ExtractedNote {
                kind: "scene".into(),
                text: "The tide keeps working against the harbor wall while we wait.".into(),
            }],
        )
        .unwrap();
        assert!(list_for_chat(&paths, "chat-1", Some("ai-1"))
            .unwrap()
            .iter()
            .any(|memory| {
                memory.kind == "scene"
                    && memory.tense == "current"
                    && memory.text.contains("harbor wall")
            }));
        assert!(parse_extraction("SCENE:   ", false).is_empty());
        let long = "a".repeat(90);
        assert_eq!(light_note(&long).len(), 80);
    }

    #[test]
    fn keeps_a_readable_fact_and_drops_reply_text_and_ids() {
        assert_eq!(
            readable_memory_text("memory-1798401128263-51 | The spare key is in the tin.")
                .as_deref(),
            Some("The spare key is in the tin.")
        );
        assert_eq!(
            readable_memory_text("past: How were you today? | current: I see you, Miguel.")
                .as_deref(),
            None
        );
        assert_eq!(readable_memory_text("memory-1 | memory-2"), None);
        let reply = crate::store::StoredMessage {
            id: "msg-1".into(),
            chat_id: "chat-1".into(),
            role: "assistant".into(),
            speaker_id: "ai-1".into(),
            text: "I see you, Miguel. How can I help you today?".into(),
            created_at: 1,
            seq: 1,
            active: true,
            hidden: false,
            image_path: None,
            media_source: None,
            image_accepted: false,
        };
        assert!(copies_chat_line(
            "I see you, Miguel. How can I help you today?",
            &[reply.clone()]
        ));
        assert!(copies_chat_line(
            "How were you today?",
            &[crate::store::StoredMessage {
                text: "How are you today?".into(),
                ..reply.clone()
            }]
        ));
        assert!(copies_chat_line(
            "I glance at Helena",
            &[crate::store::StoredMessage {
                text: "*I glance at Helena*".into(),
                ..reply.clone()
            }]
        ));
        assert!(copies_chat_line(
            "Sorry but only worth starting what i know some day there's a possibility… You were beautiful",
            &[crate::store::StoredMessage {
                text: "Sorry but only worth starting what i know some day theres a possibility… You are beutifuf".into(),
                ..reply.clone()
            }]
        ));
        assert!(!copies_chat_line(
            "The spare key is in the tin.",
            &[reply.clone()]
        ));
        assert!(!copies_chat_line(
            "The spare key is in the tin.",
            &[crate::store::StoredMessage {
                text: "I hid the spare key in the tin under the porch.".into(),
                ..reply.clone()
            }]
        ));
        assert!(copies_chat_line(
            "I've been working at the library, catching up on some reading, and spending time with my friends.",
            &[crate::store::StoredMessage {
                text: "This week has been pretty busy. I've been working at the library, catching up on some reading, and spending time with my friends. How about you?".into(),
                ..reply.clone()
            }]
        ));

        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        crate::store::save_new_chat(
            &paths,
            &crate::chats::Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["user-1".into()],
                ai_profile_ids: vec!["ai-1".into()],
                messages: Vec::new(),
                ..crate::chats::Chat::default()
            },
        )
        .unwrap();
        crate::store::append_message(
            &paths,
            "chat-1",
            &crate::chats::ChatMessage {
                id: "msg-1".into(),
                role: "assistant".into(),
                speaker_id: "ai-1".into(),
                text: "I see you, Miguel. How can I help you today?".into(),
                created_at: 1,
                ..crate::chats::ChatMessage::default()
            },
        )
        .unwrap();
        write_extracted(
            &paths,
            "chat-1",
            "ai-1",
            false,
            &["msg-1".into()],
            &[
                ExtractedNote {
                    kind: "fact".into(),
                    text: "memory-9 | I see you, Miguel. How can I help you today?".into(),
                },
                ExtractedNote {
                    kind: "fact".into(),
                    text: "The spare key is in the tin.".into(),
                },
                ExtractedNote {
                    kind: "fact".into(),
                    text: "memory-9 | The spare key is in the tin.".into(),
                },
            ],
        )
        .unwrap();
        let stored = list_for_chat(&paths, "chat-1", Some("ai-1")).unwrap();
        assert_eq!(
            stored
                .iter()
                .filter(|memory| memory.text.contains("spare key"))
                .count(),
            1
        );
        assert!(!stored
            .iter()
            .any(|memory| memory.text.contains("memory-") || memory.text.contains("I see you")));
    }
}
