use crate::chats::{build_prompt, ChatMessage};
use crate::error::Result;
use crate::memory::Memory;
use crate::paths::AppPaths;
use crate::profiles::{new_id, Profile};
use crate::search::{self, fts_query};
use crate::setups::ModelSetup;
use crate::store::{self, Summary};

pub const DEFAULT_MEMORY_BUDGET: u32 = 192;
pub const CHEAP_MEMORY_INSTRUCTION: &str = "Local memory is cheap to read and write. Use a relevant attached memory. If a detail is missing, the harness can search history.";

pub fn estimate_tokens(text: &str) -> u32 {
    ((text.len() as u32) + 3) / 4
}

pub fn memory_budget(context_length: u32) -> u32 {
    DEFAULT_MEMORY_BUDGET.min(context_length / 8).max(32)
}

pub fn is_small_model(model_id: &str, context_length: u32) -> bool {
    let id = model_id.to_ascii_lowercase();
    id.contains("135m") || id.contains("small") || (context_length > 0 && context_length < 1024)
}

pub fn assemble_prompt(
    paths: &AppPaths,
    user: &Profile,
    ai: &Profile,
    messages: &[ChatMessage],
    setup: Option<&ModelSetup>,
    query: &str,
) -> Result<AssembledPrompt> {
    let context_length = setup.map(|item| item.context_length).unwrap_or(2048);
    let summarization = setup.map(|item| item.summarization).unwrap_or(false);
    let embedding_search = setup.map(|item| item.embedding_search).unwrap_or(false);
    let history_fallback = setup.map(|item| item.history_fallback).unwrap_or(false);
    let budget = memory_budget(context_length);
    let memories = retrieve_memories(
        paths,
        user,
        ai,
        messages,
        query,
        budget,
        embedding_search,
        setup.and_then(|item| item.embedding_model_id.as_deref()),
    )?;
    let visible = if summarization {
        fold_visible(paths, messages, context_length, budget)?
    } else {
        FoldedHistory {
            summaries: Vec::new(),
            tail: messages.to_vec(),
        }
    };
    let mut prompt = build_prompt(user, ai, &visible.tail);
    if !visible.summaries.is_empty() {
        let mut block = String::from("Earlier story:\n");
        for summary in &visible.summaries {
            block.push_str(summary);
            block.push('\n');
        }
        prompt = insert_before_conversation(&prompt, &block);
    }
    let bank_summaries = budget_bank_summaries(
        crate::banks::summaries_for_profile(paths, &ai.id).unwrap_or_default(),
        &memories,
        budget,
    );
    if !memories.is_empty() || !bank_summaries.is_empty() {
        let mut block = String::from("Memory:\n");
        for memory in &memories {
            block.push_str("- ");
            if crate::memory::is_past(memory) {
                block.push_str("Past: ");
            }
            block.push_str(&memory.text);
            block.push('\n');
        }
        for summary in &bank_summaries {
            block.push_str("- ");
            block.push_str(&summary.text);
            block.push('\n');
        }
        block.push_str(CHEAP_MEMORY_INSTRUCTION);
        block.push('\n');
        prompt = insert_before_conversation(&prompt, &block);
    }
    let tools = history_fallback && tools_useful(query, &memories);
    if tools {
        prompt = insert_before_conversation(
            &prompt,
            "STORYLOOM_HISTORY_TOOLS\nIf memory lacks the detail, call TOOL grep: <query>, TOOL describe: <summary-id>, or TOOL expand: <summary-id>.\n",
        );
    }
    Ok(AssembledPrompt {
        prompt,
        memories,
        tools_offered: tools,
        summaries: visible.summaries,
    })
}

#[derive(Debug, Clone)]
pub struct AssembledPrompt {
    pub prompt: String,
    pub memories: Vec<Memory>,
    pub tools_offered: bool,
    pub summaries: Vec<String>,
}

struct FoldedHistory {
    summaries: Vec<String>,
    tail: Vec<ChatMessage>,
}

pub fn with_history_stretch(prompt: &str, stretch: &str) -> String {
    insert_before_conversation(prompt, &format!("Found in history:\n{stretch}\n"))
}

fn insert_before_conversation(prompt: &str, block: &str) -> String {
    if let Some(index) = prompt.find("Conversation:\n") {
        let mut out = String::new();
        out.push_str(&prompt[..index]);
        out.push_str(block);
        out.push_str(&prompt[index..]);
        out
    } else {
        format!("{block}{prompt}")
    }
}

fn fold_visible(
    paths: &AppPaths,
    messages: &[ChatMessage],
    context_length: u32,
    memory_budget: u32,
) -> Result<FoldedHistory> {
    let dialogue_budget = context_length.saturating_sub(memory_budget).max(64);
    let total: u32 = messages
        .iter()
        .map(|message| estimate_tokens(&message.text))
        .sum();
    if total <= dialogue_budget || messages.len() <= 4 {
        return Ok(FoldedHistory {
            summaries: Vec::new(),
            tail: messages.to_vec(),
        });
    }
    let mut tail = Vec::new();
    let mut used = 0;
    for message in messages.iter().rev() {
        let cost = estimate_tokens(&message.text).max(1);
        if !tail.is_empty() && used + cost > dialogue_budget / 2 {
            break;
        }
        used += cost;
        tail.push(message.clone());
    }
    tail.reverse();
    let tail_ids: Vec<String> = tail.iter().map(|message| message.id.clone()).collect();
    let chat_id = lookup_chat_id(paths, messages)?;
    let tail_tokens: u32 = tail
        .iter()
        .map(|message| estimate_tokens(&message.text).max(1))
        .sum();
    let summary_budget = dialogue_budget.saturating_sub(tail_tokens);
    let candidates: Vec<String> = store::list_summaries(paths, &chat_id)?
        .into_iter()
        .filter(|summary| !summary.stale && summary.parent_id.is_none())
        .filter(|summary| {
            summary
                .source_message_ids
                .iter()
                .all(|id| !tail_ids.iter().any(|tail_id| tail_id == id))
                || summary.level > 0
        })
        .map(|summary| summary.text)
        .collect();
    let summaries = fit_recent_summaries(candidates, summary_budget);
    Ok(FoldedHistory { summaries, tail })
}

fn fit_recent_summaries(summaries: Vec<String>, budget: u32) -> Vec<String> {
    if budget == 0 || summaries.is_empty() {
        return Vec::new();
    }
    let mut kept = Vec::new();
    let mut used = 0;
    for summary in summaries.into_iter().rev() {
        let cost = estimate_tokens(&summary).max(1);
        if used + cost > budget {
            if kept.is_empty() && cost > budget {
                continue;
            }
            break;
        }
        used += cost;
        kept.push(summary);
    }
    kept.reverse();
    kept
}

fn lookup_chat_id(paths: &AppPaths, messages: &[ChatMessage]) -> Result<String> {
    if let Some(first) = messages.first() {
        for chat in store::list_chats(paths)? {
            if chat.messages.iter().any(|message| message.id == first.id) {
                return Ok(chat.id);
            }
        }
    }
    Ok(String::new())
}

pub fn fold_history<F>(
    paths: &AppPaths,
    chat_id: &str,
    setup: &ModelSetup,
    mut summarize: F,
) -> Result<Vec<Summary>>
where
    F: FnMut(&str) -> Result<String>,
{
    if !setup.summarization {
        return Ok(store::list_summaries(paths, chat_id)?);
    }
    let messages = store::active_stored_messages(paths, chat_id)?;
    let total: u32 = messages
        .iter()
        .map(|message| estimate_tokens(&message.text))
        .sum();
    if total
        <= setup
            .context_length
            .saturating_sub(memory_budget(setup.context_length))
        && messages.len() <= 8
    {
        return Ok(store::list_summaries(paths, chat_id)?);
    }
    let tail = 4.min(messages.len());
    let older = &messages[..messages.len() - tail];
    let existing = store::list_summaries(paths, chat_id)?;
    for chunk in older.chunks(4) {
        // Wait for a full group while the whole conversation still fits in context,
        // so the same messages are not summarized again after every reply.
        if crate::scheduler::is_background()
            && chunk.len() < 4
            && total
                <= setup
                    .context_length
                    .saturating_sub(memory_budget(setup.context_length))
        {
            continue;
        }
        let ids: Vec<String> = chunk.iter().map(|message| message.id.clone()).collect();
        if existing.iter().any(|summary| {
            !summary.stale && summary.level == 0 && summary.source_message_ids == ids
        }) {
            continue;
        }
        let mut body = String::new();
        for message in chunk {
            body.push_str(&message.role);
            body.push_str(": ");
            body.push_str(&message.text);
            body.push('\n');
        }
        let prompt = format!(
            "STORYLOOM_SUMMARIZE\n{}\nMessages:\n{body}",
            setup.compression_prompt
        );
        let text = summarize(&prompt)?;
        let summary = Summary {
            id: new_id("summary"),
            chat_id: chat_id.to_string(),
            text: text.clone(),
            level: 0,
            parent_id: None,
            stale: false,
            created_at: store::now_ms(),
            token_estimate: estimate_tokens(&text) as i64,
            source_message_ids: ids,
            source_summary_ids: Vec::new(),
        };
        store::insert_summary(paths, &summary)?;
    }
    condense(paths, chat_id, setup, &mut summarize)?;
    store::list_summaries(paths, chat_id)
}

fn condense<F>(paths: &AppPaths, chat_id: &str, setup: &ModelSetup, summarize: &mut F) -> Result<()>
where
    F: FnMut(&str) -> Result<String>,
{
    for _ in 0..12 {
        let roots: Vec<Summary> = store::list_summaries(paths, chat_id)?
            .into_iter()
            .filter(|summary| !summary.stale && summary.parent_id.is_none())
            .collect();
        if roots.len() < 3 {
            return Ok(());
        }
        let group = &roots[..3];
        let level = group.iter().map(|summary| summary.level).max().unwrap_or(0) + 1;
        let mut body = String::new();
        let mut source_messages = Vec::new();
        let mut source_summaries = Vec::new();
        for summary in group {
            body.push_str(&summary.text);
            body.push('\n');
            source_summaries.push(summary.id.clone());
            source_messages.extend(summary.source_message_ids.clone());
        }
        let prompt = format!(
            "STORYLOOM_CONDENSE\n{}\nSummaries:\n{body}",
            setup.compression_prompt
        );
        let text = summarize(&prompt)?;
        let parent = Summary {
            id: new_id("summary"),
            chat_id: chat_id.to_string(),
            text: text.clone(),
            level,
            parent_id: None,
            stale: false,
            created_at: store::now_ms(),
            token_estimate: estimate_tokens(&text) as i64,
            source_message_ids: source_messages,
            source_summary_ids: source_summaries,
        };
        store::insert_summary(paths, &parent)?;
    }
    Ok(())
}

fn retrieve_memories(
    paths: &AppPaths,
    _user: &Profile,
    ai: &Profile,
    messages: &[ChatMessage],
    query: &str,
    budget: u32,
    _embedding_search: bool,
    embedding_model: Option<&str>,
) -> Result<Vec<Memory>> {
    let chat_id = lookup_chat_id(paths, messages).unwrap_or_default();
    let stored = match crate::profiles::profile_by_id(paths, &ai.id) {
        Ok(_) => crate::banks::memories_for_profile(paths, &ai.id)?,
        Err(_) => {
            let persona = if ai.keep_own_memory {
                Some(ai.id.as_str())
            } else {
                None
            };
            if chat_id.is_empty() {
                store::list_memories(paths, None, persona)?
                    .into_iter()
                    .filter(|memory| {
                        memory.bank_id.as_deref() != Some(crate::helper::HELPER_BANK_ID)
                    })
                    .collect()
            } else {
                store::list_memories(paths, Some(&chat_id), persona)?
            }
        }
    };
    let earlier = asks_about_earlier(query);
    let chat_lines: Vec<(&str, &str)> = messages
        .iter()
        .filter(|message| !message.hidden)
        .map(|message| (message.role.as_str(), message.text.as_str()))
        .collect();
    let mut active: Vec<Memory> = Vec::new();
    for mut memory in stored {
        if memory.stale || memory.superseded_by.is_some() {
            continue;
        }
        if !earlier && crate::memory::is_past(&memory) {
            continue;
        }
        let Some(cleaned) = crate::memory::readable_memory_text(&memory.text) else {
            continue;
        };
        if cleaned.eq_ignore_ascii_case(query.trim())
            || crate::memory::copies_reply_from_lines(&cleaned, chat_lines.iter().copied())
        {
            continue;
        }
        if active.iter().any(|item| {
            item.text.eq_ignore_ascii_case(&cleaned)
                || crate::memory::same_claim(&item.text, &cleaned)
        }) {
            continue;
        }
        memory.text = cleaned;
        active.push(memory);
    }
    if active.is_empty() {
        return Ok(Vec::new());
    }
    let mut packed = Vec::new();
    let mut used = 0;
    if let Some(scene) = active
        .iter()
        .filter(|memory| memory.kind == "scene" && !crate::memory::is_past(memory))
        .max_by_key(|memory| memory.created_at)
    {
        used += estimate_tokens(&scene.text).max(1);
        packed.push(scene.clone());
    }
    let query_text = search::content_words(query);
    if earlier {
        for memory in active
            .iter()
            .filter(|memory| crate::memory::is_past(memory))
        {
            if packed.iter().any(|item| item.id == memory.id) {
                continue;
            }
            let cost = estimate_tokens(&memory.text).max(1);
            if used + cost > budget && !packed.is_empty() {
                break;
            }
            used += cost;
            packed.push(memory.clone());
        }
    }
    if query_text.is_empty() {
        return Ok(packed);
    }
    let keyword = search::search_memories(paths, &query_text)?;
    let mut ranked_ids: Vec<String> = Vec::new();
    for memory in &keyword {
        if active.iter().any(|item| item.id == memory.id) {
            ranked_ids.push(memory.id.clone());
        }
    }
    let _ = embedding_model;
    if let Ok(Some(embedder)) = crate::embed_runtime::memory_embedder(paths) {
        let embedder = embedder.as_ref();
        let texts: Vec<String> = active
            .iter()
            .map(|memory| search::content_words(&memory.text))
            .collect();
        if let Ok(vectors) = embedder.embed_passages(&texts) {
            for (memory, vector) in active.iter().zip(vectors) {
                let _ =
                    store::put_embedding(paths, "memory", &memory.id, embedder.model_id(), &vector);
            }
        }
        if let Ok(query_vector) = embedder.embed_query(&query_text) {
            if let Ok(hits) = store::nearest_embeddings(
                paths,
                "memory",
                embedder.model_id(),
                &query_vector,
                active.len().max(8),
            ) {
                let vector_ids: Vec<String> = hits
                    .into_iter()
                    .filter(|(id, distance)| {
                        *distance < 0.999 && active.iter().any(|memory| memory.id == *id)
                    })
                    .map(|(id, _)| id)
                    .collect();
                ranked_ids = search::merge_ids(&ranked_ids, &vector_ids);
            }
        }
    }
    for id in ranked_ids {
        if let Some(memory) = active.iter().find(|item| item.id == id) {
            if memory.kind == "scene" && !earlier {
                continue;
            }
            if packed.iter().any(|item: &Memory| {
                item.id == memory.id
                    || item.text.eq_ignore_ascii_case(&memory.text)
                    || crate::memory::same_claim(&item.text, &memory.text)
            }) {
                continue;
            }
            let cost = estimate_tokens(&memory.text).max(1);
            if used + cost > budget && !packed.is_empty() {
                break;
            }
            used += cost;
            packed.push(memory.clone());
        }
    }
    Ok(packed)
}

/// A memory that repeats a line already in the chat, or the latest question,
/// is not a new fact. Attaching it can make the next reply copy that line.
pub fn repeats_transcript(text: &str, messages: &[ChatMessage], query: &str) -> bool {
    let needle = text.trim();
    if needle.is_empty() {
        return false;
    }
    if !query.trim().is_empty() && needle.eq_ignore_ascii_case(query.trim()) {
        return true;
    }
    crate::memory::copies_any_chat_line(
        needle,
        messages
            .iter()
            .filter(|message| !message.hidden)
            .map(|message| message.text.as_str()),
    )
}

pub fn asks_about_earlier(query: &str) -> bool {
    let lower = query.to_lowercase();
    [
        "earlier",
        "before",
        "previously",
        "used to",
        "formerly",
        "where were",
        "where was",
        "antes",
        "anterior",
        "onde estavam",
        "onde estava",
        "lembra quando",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn budget_bank_summaries(
    summaries: Vec<crate::banks::BankSummary>,
    memories: &[Memory],
    budget: u32,
) -> Vec<crate::banks::BankSummary> {
    let mut used: u32 = memories
        .iter()
        .map(|memory| estimate_tokens(&memory.text).max(1))
        .sum();
    let mut kept = Vec::new();
    for summary in summaries {
        if memories.iter().any(|memory| {
            summary.text.contains(&memory.text)
                || crate::memory::same_claim(&summary.text, &memory.text)
        }) {
            continue;
        }
        let cost = estimate_tokens(&summary.text).max(1);
        if used + cost > budget {
            continue;
        }
        used += cost;
        kept.push(summary);
    }
    kept
}

pub fn recover_history_detail(
    paths: &AppPaths,
    chat_id: &str,
    query: &str,
) -> Result<Option<(String, Vec<String>)>> {
    let hits = search::search_history(paths, Some(chat_id), query)?;
    let mut source_ids = Vec::new();
    let mut lines = Vec::new();
    for hit in hits.iter().take(4) {
        source_ids.push(hit.id.clone());
        lines.push(format!("{}: {}", hit.role, hit.text));
    }
    let summaries = store::list_summaries(paths, chat_id)?;
    let tokens: Vec<String> = search::content_words(query)
        .split_whitespace()
        .map(|token| token.to_lowercase())
        .collect();
    for summary in summaries.iter().filter(|summary| !summary.stale) {
        let text = summary.text.to_lowercase();
        if tokens
            .iter()
            .any(|token| token.len() > 3 && text.contains(token))
        {
            let expanded =
                run_history_tool(paths, chat_id, &HistoryTool::Expand(summary.id.clone()))?;
            if !expanded.trim().is_empty() {
                lines.push(expanded);
                source_ids.extend(summary.source_message_ids.clone());
            }
        }
    }
    if lines.is_empty() {
        return Ok(None);
    }
    source_ids.sort();
    source_ids.dedup();
    Ok(Some((lines.join("\n"), source_ids)))
}

pub fn tools_useful(query: &str, memories: &[Memory]) -> bool {
    let lower = query.to_lowercase();
    let recall = lower.contains('?')
        || lower.contains("remember")
        || lower.contains("lembra")
        || lower.contains("what")
        || lower.contains("onde")
        || lower.contains("quem");
    if !recall {
        return false;
    }
    let tokens: Vec<String> = fts_query(query)
        .split_whitespace()
        .map(|token| token.trim_matches('"').to_lowercase())
        .filter(|token| token.len() > 3)
        .collect();
    if tokens.is_empty() {
        return memories.is_empty();
    }
    !memories.iter().any(|memory| {
        let text = memory.text.to_lowercase();
        tokens.iter().any(|token| text.contains(token))
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryTool {
    Grep(String),
    Describe(String),
    Expand(String),
}

pub fn parse_tool_call(text: &str) -> Option<HistoryTool> {
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("TOOL grep:") {
            return Some(HistoryTool::Grep(rest.trim().to_string()));
        }
        if let Some(rest) = line.strip_prefix("TOOL describe:") {
            return Some(HistoryTool::Describe(rest.trim().to_string()));
        }
        if let Some(rest) = line.strip_prefix("TOOL expand:") {
            return Some(HistoryTool::Expand(rest.trim().to_string()));
        }
    }
    None
}

pub fn run_history_tool(paths: &AppPaths, chat_id: &str, tool: &HistoryTool) -> Result<String> {
    match tool {
        HistoryTool::Grep(query) => {
            let hits = search::search_history(paths, Some(chat_id), query)?;
            if hits.is_empty() {
                return Ok("No history matches.".into());
            }
            Ok(hits
                .iter()
                .map(|hit| format!("{}: {}", hit.id, hit.text))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        HistoryTool::Describe(id) => {
            let summary = store::list_summaries(paths, chat_id)?
                .into_iter()
                .find(|summary| summary.id == *id)
                .ok_or_else(|| crate::error::Error::msg(format!("summary {id} was not found")))?;
            Ok(format!(
                "{}\nSources: {}",
                summary.text,
                summary.source_message_ids.join(", ")
            ))
        }
        HistoryTool::Expand(id) => {
            let summary = store::list_summaries(paths, chat_id)?
                .into_iter()
                .find(|summary| summary.id == *id)
                .ok_or_else(|| crate::error::Error::msg(format!("summary {id} was not found")))?;
            let messages = store::all_messages(paths, chat_id)?;
            Ok(summary
                .source_message_ids
                .iter()
                .filter_map(|source| {
                    messages
                        .iter()
                        .find(|message| message.id == *source)
                        .map(|message| format!("{}: {}", message.role, message.text))
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
    }
}

pub fn maybe_write_find(
    paths: &AppPaths,
    chat_id: &str,
    persona_id: &str,
    enabled: bool,
    text: &str,
) -> Result<Option<Memory>> {
    if !enabled || text.trim().is_empty() || text == "No history matches." {
        return Ok(None);
    }
    let line = text
        .lines()
        .next()
        .unwrap_or(text)
        .split_once(": ")
        .map(|(_, rest)| rest)
        .unwrap_or_else(|| text.lines().next().unwrap_or(text))
        .trim();
    let sources: Vec<String> = text
        .lines()
        .filter_map(|line| line.split_once(": ").map(|(id, _)| id.trim().to_string()))
        .filter(|id| id.starts_with("msg-") || id.starts_with("message-"))
        .collect();
    let written = crate::memory::write_extracted(
        paths,
        chat_id,
        persona_id,
        false,
        &sources,
        &[crate::memory::ExtractedNote {
            kind: "fact".into(),
            text: line.to_string(),
        }],
    )?;
    Ok(written.into_iter().next())
}

pub fn rebuild_derived(paths: &AppPaths, chat_id: &str, changed_ids: &[String]) -> Result<()> {
    store::mark_summaries_stale(paths, chat_id, changed_ids)?;
    store::mark_memories_stale(paths, chat_id, changed_ids)?;
    store::delete_stale_summaries(paths, chat_id)?;
    store::delete_stale_memories(paths, chat_id)?;
    Ok(())
}

pub fn history_blob(messages: &[ChatMessage]) -> String {
    messages
        .iter()
        .filter(|message| !message.hidden)
        .map(|message| format!("{}: {}", message.role, message.text))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::Chat;
    use crate::memory::{save_memory, MemoryDraft};
    use crate::profiles::ProfileKind;
    use crate::setups::{default_compression_prompt, ModelSetup};
    use crate::store::{append_message, save_new_chat};
    use tempfile::tempdir;

    fn profile(kind: ProfileKind, name: &str) -> Profile {
        Profile {
            handle: String::new(),
            id: format!("{name}-id"),
            kind,
            name: name.into(),
            traits: Default::default(),
            physical_features: String::new(),
            description: "desc".into(),
            tone: String::new(),
            story: String::new(),
            limits: String::new(),
            example_lines: String::new(),
            relationship: String::new(),
            speaking_style: String::new(),
            art_style: String::new(),
            avatar_path: None,
            base_image_ids: Vec::new(),
            model_setup_id: None,
            keep_own_memory: false,
            memory_bank_id: None,
            conversation_style: None,
            scene_descriptions: None,
            media_frequency: None,
            hidden: false,
        }
    }

    fn setup_flags() -> ModelSetup {
        ModelSetup {
            id: "setup-1".into(),
            name: "Long".into(),
            model_id: "mock-chat".into(),
            temperature: 0.7,
            top_p: 0.9,
            top_k: 40,
            max_tokens: 64,
            context_length: 128,
            summarization: true,
            memory_extraction: true,
            embedding_search: true,
            history_fallback: true,
            compression_prompt: default_compression_prompt(),
            memory_model_id: None,
            embedding_model_id: Some("mock-embed".into()),
            write_history_finds: true,
            gpu_id: String::new(),
        }
    }

    #[test]
    fn estimates_and_detects_small_models() {
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(memory_budget(2048), 192);
        assert!(memory_budget(128) >= 32);
        assert!(is_small_model("smollm2-135m-instruct-q4", 2048));
        assert!(is_small_model("mock-chat", 512));
        assert!(!is_small_model("mock-chat", 2048));
        assert!(tools_useful("What did Mara promise?", &[]));
        assert!(!tools_useful("Hello", &[]));
        assert_eq!(
            parse_tool_call("TOOL grep: lantern"),
            Some(HistoryTool::Grep("lantern".into()))
        );
        assert_eq!(
            parse_tool_call("TOOL describe: sum-1"),
            Some(HistoryTool::Describe("sum-1".into()))
        );
        assert_eq!(
            parse_tool_call("TOOL expand: sum-1"),
            Some(HistoryTool::Expand("sum-1".into()))
        );
        assert!(parse_tool_call("hello").is_none());
    }

    #[test]
    fn folds_retrieves_and_runs_history_tools() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["Miguel-id".into()],
                ai_profile_ids: vec!["Mara-id".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        for index in 0..12 {
            append_message(
                &paths,
                "chat-1",
                &ChatMessage {
                    id: format!("msg-{index}"),
                    role: if index % 2 == 0 { "user".into() } else { "assistant".into() },
                    speaker_id: "s".into(),
                    text: format!("Harbor beat {index} with a lantern promise and extra words to fill tokens."),
                    created_at: index,
                    ..ChatMessage::default()
                },
            )
            .unwrap();
        }
        let setup = setup_flags();
        let summaries = fold_history(&paths, "chat-1", &setup, |prompt| {
            if prompt.contains("STORYLOOM_CONDENSE") {
                Ok("Condensed harbor status.".into())
            } else {
                Ok("Chunk summary of the harbor.".into())
            }
        })
        .unwrap();
        assert!(!summaries.is_empty());
        save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                persona_id: Some("Mara-id".into()),
                text: "Mara promised the lantern.".into(),
                pinned: Some(true),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        let chat = store::chat_by_id(&paths, "chat-1").unwrap();
        let user = profile(ProfileKind::User, "Miguel");
        let mut ai = profile(ProfileKind::Ai, "Mara");
        ai.keep_own_memory = true;
        let assembled = assemble_prompt(
            &paths,
            &user,
            &ai,
            &chat.messages,
            Some(&setup),
            "What lantern did Mara promise?",
        )
        .unwrap();
        assert!(assembled.prompt.contains("Memory:"));
        assert!(assembled.prompt.contains("Mara promised the lantern."));
        assert!(!assembled.prompt.contains("user memory"));
        assert!(!assembled.prompt.contains("persona memory"));
        assert!(!assembled.prompt.to_lowercase().contains("came from"));
        assert!(assembled.prompt.contains(CHEAP_MEMORY_INSTRUCTION));
        assert!(!assembled.memories.is_empty());
        let grep =
            run_history_tool(&paths, "chat-1", &HistoryTool::Grep("lantern".into())).unwrap();
        assert!(grep.contains("lantern"));
        let summary_id = summaries[0].id.clone();
        assert!(
            run_history_tool(&paths, "chat-1", &HistoryTool::Describe(summary_id.clone()))
                .unwrap()
                .contains("Sources:")
        );
        assert!(
            run_history_tool(&paths, "chat-1", &HistoryTool::Expand(summary_id))
                .unwrap()
                .contains("Harbor")
        );
        assert!(
            run_history_tool(&paths, "chat-1", &HistoryTool::Describe("missing".into())).is_err()
        );
        maybe_write_find(&paths, "chat-1", "Mara-id", true, &grep).unwrap();
        assert!(maybe_write_find(&paths, "chat-1", "Mara-id", false, &grep)
            .unwrap()
            .is_none());
        rebuild_derived(&paths, "chat-1", &["msg-0".into()]).unwrap();
        let simple = assemble_prompt(&paths, &user, &ai, &chat.messages, None, "Hello").unwrap();
        assert!(!simple.prompt.contains("STORYLOOM_HISTORY_TOOLS"));
        let mut off = setup.clone();
        off.summarization = false;
        assert!(!fold_history(&paths, "chat-1", &off, |_| Ok("nope".into()))
            .unwrap()
            .is_empty());
        assert!(history_blob(&chat.messages).contains("Harbor"));
        assert_eq!(
            run_history_tool(&paths, "chat-1", &HistoryTool::Grep("zzzz".into())).unwrap(),
            "No history matches."
        );
        assert!(!crate::embed::hash_embed("lantern", 4).is_empty());
    }

    #[test]
    fn keeps_compressed_summaries_inside_the_context_budget() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["Miguel-id".into()],
                ai_profile_ids: vec!["Mara-id".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        for index in 0..10 {
            append_message(
                &paths,
                "chat-1",
                &ChatMessage {
                    id: format!("msg-{index}"),
                    role: if index % 2 == 0 { "user".into() } else { "assistant".into() },
                    speaker_id: "s".into(),
                    text: format!(
                        "Recent harbor beat {index} stays in the raw tail with extra words so the chat passes the dialogue budget."
                    ),
                    created_at: index,
                    ..ChatMessage::default()
                },
            )
            .unwrap();
        }
        for (index, label) in [
            "oldest spare oar note",
            "middle wick note",
            "newest fog note",
        ]
        .into_iter()
        .enumerate()
        {
            store::insert_summary(
                &paths,
                &Summary {
                    id: format!("summary-{index}"),
                    chat_id: "chat-1".into(),
                    text: format!("{label} {}", "kept ".repeat(36)),
                    level: 1,
                    parent_id: None,
                    stale: false,
                    created_at: index as i64,
                    token_estimate: 80,
                    source_message_ids: vec![format!("old-{index}")],
                    source_summary_ids: Vec::new(),
                },
            )
            .unwrap();
        }
        let chat = store::chat_by_id(&paths, "chat-1").unwrap();
        let user = profile(ProfileKind::User, "Miguel");
        let ai = profile(ProfileKind::Ai, "Mara");
        let mut setup = setup_flags();
        setup.context_length = 220;
        setup.embedding_search = false;
        let assembled = assemble_prompt(
            &paths,
            &user,
            &ai,
            &chat.messages,
            Some(&setup),
            "What happened on the pier?",
        )
        .unwrap();
        assert!(assembled.prompt.contains("Recent harbor beat 9"));
        assert!(assembled
            .summaries
            .iter()
            .any(|text| text.contains("newest fog note")));
        assert!(!assembled
            .summaries
            .iter()
            .any(|text| text.contains("oldest spare oar note")));
        let summary_tokens: u32 = assembled
            .summaries
            .iter()
            .map(|text| estimate_tokens(text))
            .sum();
        assert!(summary_tokens <= setup.context_length);
    }

    #[test]
    fn condenses_until_few_summary_roots_remain() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["Miguel-id".into()],
                ai_profile_ids: vec!["Mara-id".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        for index in 0..20 {
            append_message(
                &paths,
                "chat-1",
                &ChatMessage {
                    id: format!("msg-{index}"),
                    role: if index % 2 == 0 {
                        "user".into()
                    } else {
                        "assistant".into()
                    },
                    speaker_id: "s".into(),
                    text: format!(
                        "Harbor beat {index} with enough words to force a summary chunk."
                    ),
                    created_at: index,
                    ..ChatMessage::default()
                },
            )
            .unwrap();
        }
        let mut setup = setup_flags();
        setup.context_length = 64;
        let summaries = fold_history(&paths, "chat-1", &setup, |prompt| {
            if prompt.contains("STORYLOOM_CONDENSE") {
                Ok("Condensed harbor status.".into())
            } else {
                Ok("Chunk summary of the harbor.".into())
            }
        })
        .unwrap();
        let roots = summaries
            .iter()
            .filter(|summary| !summary.stale && summary.parent_id.is_none())
            .count();
        assert!(summaries.len() > roots);
        assert!(roots < 3);
    }

    #[test]
    fn packs_one_copy_of_a_repeated_memory() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["Miguel-id".into()],
                ai_profile_ids: vec!["Mara-id".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        for scope in ["chat", "persona"] {
            save_memory(
                &paths,
                MemoryDraft {
                    chat_id: Some("chat-1".into()),
                    persona_id: Some("Mara-id".into()),
                    scope: Some(scope.into()),
                    text: "The spare oar is under the third bench.".into(),
                    ..MemoryDraft::default()
                },
            )
            .unwrap();
        }
        let chat = append_message(
            &paths,
            "chat-1",
            &ChatMessage {
                id: "msg-oar".into(),
                role: "user".into(),
                speaker_id: "Miguel-id".into(),
                text: "Where is the spare oar?".into(),
                created_at: 1,
                ..ChatMessage::default()
            },
        )
        .unwrap();
        let user = profile(ProfileKind::User, "Miguel");
        let mut ai = profile(ProfileKind::Ai, "Mara");
        ai.keep_own_memory = true;
        let mut setup = setup_flags();
        setup.embedding_search = false;
        let assembled = assemble_prompt(
            &paths,
            &user,
            &ai,
            &chat.messages,
            Some(&setup),
            "Where is the spare oar?",
        )
        .unwrap();
        assert_eq!(
            assembled
                .memories
                .iter()
                .filter(|memory| memory.text.contains("spare oar"))
                .count(),
            1
        );
    }

    #[test]
    fn attaches_lamp_memory_from_a_buried_question_without_a_model_query() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["Miguel-id".into()],
                ai_profile_ids: vec!["Mara-id".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                text: "The lamp is on the harbor desk.".into(),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                text: "The boat is tied at the pier.".into(),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        let paragraph = "We walked the long quay after the rain, talking about the market and the tide, and then I asked where is the lamp? before we turned back toward the boats.";
        let chat = append_message(
            &paths,
            "chat-1",
            &ChatMessage {
                id: "msg-lamp".into(),
                role: "user".into(),
                speaker_id: "Miguel-id".into(),
                text: paragraph.into(),
                created_at: 1,
                ..ChatMessage::default()
            },
        )
        .unwrap();
        let user = profile(ProfileKind::User, "Miguel");
        let ai = profile(ProfileKind::Ai, "Mara");
        let mut setup = setup_flags();
        setup.embedding_search = false;
        setup.history_fallback = true;
        let assembled =
            assemble_prompt(&paths, &user, &ai, &chat.messages, Some(&setup), paragraph).unwrap();
        assert!(assembled
            .memories
            .iter()
            .any(|memory| memory.text.contains("lamp")));
        assert!(assembled.prompt.contains("The lamp is on the harbor desk."));
        assert!(assembled.prompt.contains(paragraph));
        assert!(!assembled.prompt.contains("STORYLOOM_EXTRACT"));
        assert!(!assembled.prompt.to_lowercase().contains("user memory"));
        assert!(!assembled.prompt.to_lowercase().contains("persona memory"));
        assert_eq!(
            assembled.memories[0].text,
            "The lamp is on the harbor desk."
        );
        assert!(asks_about_earlier("Where were we earlier?"));
        assert!(!asks_about_earlier("Where is the lamp?"));
        let recovered = recover_history_detail(&paths, "chat-1", "lamp").unwrap();
        assert!(recovered.unwrap().0.contains("lamp"));
        assert!(with_history_stretch("Conversation:\n", "user: lamp").contains("Found in history:"));
    }

    #[test]
    fn skips_a_memory_that_repeats_a_line_already_in_the_chat() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["Miguel-id".into()],
                ai_profile_ids: vec!["Mara-id".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        let reply = "The lamp is on the harbor desk.";
        let question = "Where did we leave the spare oar?";
        append_message(
            &paths,
            "chat-1",
            &crate::chats::ChatMessage {
                id: "msg-reply".into(),
                role: "assistant".into(),
                speaker_id: "Mara-id".into(),
                text: reply.into(),
                created_at: 1,
                ..crate::chats::ChatMessage::default()
            },
        )
        .unwrap();
        let chat = append_message(
            &paths,
            "chat-1",
            &crate::chats::ChatMessage {
                id: "msg-question".into(),
                role: "user".into(),
                speaker_id: "Miguel-id".into(),
                text: question.into(),
                created_at: 2,
                ..crate::chats::ChatMessage::default()
            },
        )
        .unwrap();
        save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                text: reply.into(),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                text: format!("memory-old | {reply}"),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                text: question.into(),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                text: "The spare oar is under the thwart.".into(),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        let user = profile(ProfileKind::User, "Miguel");
        let ai = profile(ProfileKind::Ai, "Mara");
        let mut setup = setup_flags();
        setup.embedding_search = false;
        let assembled =
            assemble_prompt(&paths, &user, &ai, &chat.messages, Some(&setup), question).unwrap();
        assert!(assembled
            .memories
            .iter()
            .any(|memory| memory.text.contains("spare oar")));
        assert!(!assembled
            .memories
            .iter()
            .any(|memory| memory.text.contains(reply)));
        assert!(!assembled
            .memories
            .iter()
            .any(|memory| memory.text == question));
        let memory_block = assembled
            .prompt
            .split("Conversation:\n")
            .next()
            .unwrap_or(&assembled.prompt);
        assert!(!memory_block.contains(reply));
        assert!(repeats_transcript(reply, &chat.messages, question));
        assert!(repeats_transcript(question, &chat.messages, question));
        assert!(!repeats_transcript(
            "The spare oar is under the thwart.",
            &chat.messages,
            question
        ));
    }

    #[test]
    fn attaches_the_current_scene_and_keeps_past_for_earlier_questions() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["Miguel-id".into()],
                ai_profile_ids: vec!["Mara-id".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        crate::memory::write_extracted(
            &paths,
            "chat-1",
            "Mara-id",
            false,
            &["msg-1".into()],
            &[crate::memory::ExtractedNote {
                kind: "scene".into(),
                text: "We are standing in the lantern room.".into(),
            }],
        )
        .unwrap();
        crate::memory::write_extracted(
            &paths,
            "chat-1",
            "Mara-id",
            false,
            &["msg-2".into()],
            &[crate::memory::ExtractedNote {
                kind: "scene".into(),
                text: "We are standing on the harbor wall.".into(),
            }],
        )
        .unwrap();
        let chat = append_message(
            &paths,
            "chat-1",
            &ChatMessage {
                id: "msg-now".into(),
                role: "user".into(),
                speaker_id: "Miguel-id".into(),
                text: "What are we doing?".into(),
                created_at: 3,
                ..ChatMessage::default()
            },
        )
        .unwrap();
        let user = profile(ProfileKind::User, "Miguel");
        let mut ai = profile(ProfileKind::Ai, "Mara");
        ai.keep_own_memory = true;
        let mut setup = setup_flags();
        setup.embedding_search = false;
        let current = assemble_prompt(
            &paths,
            &user,
            &ai,
            &chat.messages,
            Some(&setup),
            "What are we doing?",
        )
        .unwrap();
        assert!(current.prompt.contains("harbor wall"));
        assert!(!current.prompt.contains("lantern room"));
        let earlier = assemble_prompt(
            &paths,
            &user,
            &ai,
            &chat.messages,
            Some(&setup),
            "Where were we earlier?",
        )
        .unwrap();
        assert!(earlier.prompt.contains("harbor wall"));
        assert!(earlier
            .memories
            .iter()
            .any(|memory| memory.text.contains("lantern room")));
    }
}
