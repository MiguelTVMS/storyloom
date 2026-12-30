use crate::error::Result;
use crate::memory::Memory;
use crate::paths::AppPaths;
use crate::store::{self, StoredMessage};

pub fn fts_query(raw: &str) -> String {
    raw.split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| format!("\"{}\"", token.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn content_words(raw: &str) -> String {
    raw.split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| !token.is_empty() && !is_common_word(token))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn is_common_word(token: &str) -> bool {
    matches!(
        token.to_lowercase().as_str(),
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
            | "do"
            | "does"
            | "did"
            | "can"
            | "could"
            | "would"
            | "should"
            | "will"
            | "shall"
            | "may"
            | "might"
            | "must"
            | "i"
            | "you"
            | "he"
            | "she"
            | "it"
            | "we"
            | "they"
            | "me"
            | "him"
            | "her"
            | "us"
            | "them"
            | "my"
            | "your"
            | "his"
            | "its"
            | "our"
            | "their"
            | "this"
            | "that"
            | "these"
            | "those"
            | "there"
            | "here"
            | "where"
            | "what"
            | "who"
            | "whom"
            | "which"
            | "when"
            | "why"
            | "how"
            | "not"
            | "no"
            | "yes"
            | "so"
            | "than"
            | "then"
            | "too"
            | "very"
            | "just"
            | "about"
            | "into"
            | "over"
            | "after"
            | "before"
            | "o"
            | "os"
            | "um"
            | "uma"
            | "uns"
            | "umas"
            | "de"
            | "da"
            | "dos"
            | "das"
            | "em"
            | "na"
            | "nas"
            | "e"
            | "ou"
            | "que"
            | "se"
            | "por"
            | "para"
            | "com"
            | "sem"
            | "ao"
            | "aos"
            | "à"
            | "às"
            | "pelo"
            | "pela"
            | "pelos"
            | "pelas"
            | "é"
            | "são"
            | "foi"
            | "era"
            | "está"
            | "estão"
            | "ser"
            | "estar"
            | "meu"
            | "minha"
            | "seu"
            | "sua"
            | "isso"
            | "isto"
            | "aquilo"
            | "onde"
            | "quem"
            | "qual"
            | "quais"
            | "como"
            | "quando"
            | "porque"
            | "não"
            | "sim"
            | "mais"
            | "menos"
            | "já"
            | "também"
            | "muito"
            | "pouco"
            | "ele"
            | "ela"
            | "eles"
            | "elas"
            | "eu"
            | "você"
            | "nós"
            | "te"
            | "lhe"
    )
}

pub fn search_history(
    paths: &AppPaths,
    chat_id: Option<&str>,
    query: &str,
) -> Result<Vec<StoredMessage>> {
    let fts = fts_query(query);
    let hits = store::search_messages_fts(paths, chat_id, &fts)?;
    let mut messages = Vec::new();
    for (message_id, hit_chat, _) in hits {
        if chat_id.is_none() && hit_chat == crate::helper::HELPER_CHAT_ID {
            continue;
        }
        let stored = store::all_messages(paths, &hit_chat)?;
        if let Some(message) = stored.into_iter().find(|item| item.id == message_id) {
            messages.push(message);
        }
    }
    Ok(messages)
}

pub fn search_memories(paths: &AppPaths, query: &str) -> Result<Vec<Memory>> {
    let words = content_words(query);
    let fts = words
        .split_whitespace()
        .map(|token| format!("\"{}\"", token.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" OR ");
    let ids = store::search_memories_fts(paths, &fts)?;
    let all = store::list_memories(paths, None, None)?;
    Ok(ids
        .into_iter()
        .filter_map(|id| all.iter().find(|memory| memory.id == id).cloned())
        .filter(|memory| memory.bank_id.as_deref() != Some(crate::helper::HELPER_BANK_ID))
        .collect())
}

pub fn merge_ids(keyword: &[String], vector: &[String]) -> Vec<String> {
    let mut merged = Vec::new();
    for id in keyword.iter().chain(vector.iter()) {
        if !merged.iter().any(|seen| seen == id) {
            merged.push(id.clone());
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::{Chat, ChatMessage};
    use crate::memory::{save_memory, MemoryDraft};
    use crate::store::{append_message, save_new_chat};
    use tempfile::tempdir;

    #[test]
    fn builds_safe_queries_and_finds_unaccented_portuguese() {
        assert_eq!(fts_query("coração?"), "\"coração\"");
        assert_eq!(content_words("where is the lamp?"), "lamp");
        assert_eq!(content_words("onde está a lâmpada?"), "lâmpada");
        assert!(content_words("where is the").is_empty());
        assert_eq!(fts_query("  "), "");
        assert!(fts_query("Miguel: \"harbor\"").contains("\"harbor\""));
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["u".into()],
                ai_profile_ids: vec!["a".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        append_message(
            &paths,
            "chat-1",
            &ChatMessage {
                id: "msg-1".into(),
                role: "user".into(),
                speaker_id: "u".into(),
                text: "O coração do porto está quieto.".into(),
                created_at: 1,
                ..ChatMessage::default()
            },
        )
        .unwrap();
        let hits = search_history(&paths, Some("chat-1"), "coracao").unwrap();
        assert_eq!(hits.len(), 1);
        assert!(search_history(&paths, Some("chat-1"), "???")
            .unwrap()
            .is_empty());
        save_memory(
            &paths,
            MemoryDraft {
                chat_id: Some("chat-1".into()),
                text: "Mara guarda uma lanterna no cais.".into(),
                ..MemoryDraft::default()
            },
        )
        .unwrap();
        let memories = search_memories(&paths, "lanterna").unwrap();
        assert_eq!(memories.len(), 1);
        assert!(search_memories(&paths, "").unwrap().is_empty());
        assert_eq!(
            merge_ids(&["a".into(), "b".into()], &["b".into(), "c".into()]),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(search_history(&paths, None, "coracao").unwrap().len(), 1);
    }
}
