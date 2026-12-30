use serde::{Deserialize, Serialize};

use crate::context;
use crate::error::{Error, Result};
use crate::i18n::{self, keys::core::names, Arg, Locale};
use crate::paths::AppPaths;
use crate::profiles::{new_id, profile_by_id, Profile, ProfileKind};
use crate::settings::app_locale;
use crate::store::{self, now_ms};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: String,
    pub speaker_id: String,
    pub text: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub image_path: Option<String>,
    #[serde(default)]
    pub media_source: Option<String>,
    #[serde(default)]
    pub image_accepted: bool,
}

impl Default for ChatMessage {
    fn default() -> Self {
        Self {
            id: String::new(),
            role: String::new(),
            speaker_id: String::new(),
            text: String::new(),
            created_at: 0,
            hidden: false,
            image_path: None,
            media_source: None,
            image_accepted: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chat {
    pub id: String,
    pub name: String,
    pub user_profile_ids: Vec<String>,
    pub ai_profile_ids: Vec<String>,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub conversation_style: Option<String>,
    #[serde(default)]
    pub scene_descriptions: Option<bool>,
    #[serde(default)]
    pub media_frequency: Option<String>,
    #[serde(default)]
    pub helper: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            user_profile_ids: Vec::new(),
            ai_profile_ids: Vec::new(),
            messages: Vec::new(),
            conversation_style: None,
            scene_descriptions: None,
            media_frequency: None,
            helper: false,
        }
    }
}

pub fn list_chats(paths: &AppPaths) -> Result<Vec<Chat>> {
    store::list_chats(paths)
}

pub fn chat_by_id(paths: &AppPaths, id: &str) -> Result<Chat> {
    store::chat_by_id(paths, id)
}

pub fn start_chat(paths: &AppPaths, user_id: &str, ai_id: &str) -> Result<Chat> {
    start_group(paths, user_id, ai_id, &[])
}

pub fn start_group(
    paths: &AppPaths,
    user_id: &str,
    ai_id: &str,
    others: &[String],
) -> Result<Chat> {
    start_checked(
        paths,
        user_id,
        ai_id,
        others,
        &crate::safety::SafetyCheckers::builtin(),
    )
}

pub(crate) fn start_checked(
    paths: &AppPaths,
    user_id: &str,
    ai_id: &str,
    others: &[String],
    safety: &crate::safety::SafetyCheckers,
) -> Result<Chat> {
    if others.len() > 2 {
        return Err(Error::msg("A chat supports up to three characters"));
    }
    let user = profile_by_id(paths, user_id)?;
    let ai = profile_by_id(paths, ai_id)?;
    if user.kind != ProfileKind::User {
        return Err(Error::msg("starting a chat needs a user profile"));
    }
    if ai.kind != ProfileKind::Ai {
        return Err(Error::msg("starting a chat needs an AI profile"));
    }
    if user.hidden || ai.hidden {
        return Err(Error::msg(
            "the helper profile cannot start a roleplay chat",
        ));
    }
    let settings = crate::settings::Settings::load(paths)?;
    let checker = safety.for_settings(&settings);
    for profile in [&user, &ai] {
        checker.check_character(&profile.traits.age, &settings)?;
    }
    let mut members = vec![ai.id.clone()];
    let mut names = vec![ai.name.clone()];
    for id in others {
        let member = profile_by_id(paths, id)?;
        if member.kind != ProfileKind::Ai || member.hidden || members.contains(id) {
            return Err(Error::msg("Choose distinct AI characters"));
        }
        checker.check_character(&member.traits.age, &settings)?;
        members.push(member.id);
        names.push(member.name);
    }
    let chat = Chat {
        id: new_id("chat"),
        name: if others.is_empty() {
            default_chat_name(&user, &ai, app_locale(paths))
        } else {
            names.join(", ")
        },
        user_profile_ids: vec![user.id],
        ai_profile_ids: members,
        messages: Vec::new(),
        conversation_style: None,
        scene_descriptions: None,
        media_frequency: None,
        helper: false,
    };
    store::save_new_chat(paths, &chat)?;
    Ok(chat)
}

// A direct mention wins. Otherwise rotate after the last visible speaker.
pub fn next_character(paths: &AppPaths, chat: &Chat) -> Result<String> {
    let ids = &chat.ai_profile_ids;
    let first = ids
        .first()
        .ok_or_else(|| Error::msg("chat has no AI profile"))?;
    if ids.len() == 1 {
        return Ok(first.clone());
    }
    let mut visible = chat.messages.iter().rev().filter(|m| !m.hidden);
    if let Some(message) = visible.clone().next().filter(|m| m.role == "user") {
        for word in message.text.split_whitespace() {
            if let Some(raw) = word.strip_prefix('@') {
                let handle = raw
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .next()
                    .unwrap_or("");
                for id in ids {
                    if !handle.is_empty()
                        && profile_by_id(paths, id)?
                            .handle
                            .eq_ignore_ascii_case(handle)
                    {
                        return Ok(id.clone());
                    }
                }
            }
        }
    }
    let index = visible.find_map(|m| ids.iter().position(|id| id == &m.speaker_id));
    Ok(ids[index.map_or(0, |i| (i + 1) % ids.len())].clone())
}

pub fn delete_chat(paths: &AppPaths, id: &str, delete_memories: bool) -> Result<()> {
    if chat_by_id(paths, id)?.helper {
        return Err(Error::msg("the helper chat cannot be deleted"));
    }
    store::delete_chat(paths, id, delete_memories)
}

pub fn rename_chat(paths: &AppPaths, id: &str, name: &str) -> Result<Chat> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::msg("chat name is empty"));
    }
    store::rename_chat(paths, id, name)
}

pub fn append_message(
    paths: &AppPaths,
    chat_id: &str,
    role: &str,
    speaker_id: &str,
    text: &str,
) -> Result<Chat> {
    append_rich_message(
        paths,
        chat_id,
        ChatMessage {
            role: role.to_string(),
            speaker_id: speaker_id.to_string(),
            text: text.to_string(),
            ..ChatMessage::default()
        },
    )
}

pub fn append_rich_message(
    paths: &AppPaths,
    chat_id: &str,
    mut message: ChatMessage,
) -> Result<Chat> {
    message.text = message.text.trim().to_string();
    if message.text.is_empty()
        && message
            .image_path
            .as_deref()
            .unwrap_or("")
            .trim()
            .is_empty()
    {
        return Err(Error::msg("message is empty"));
    }
    if message.id.trim().is_empty() {
        message.id = new_id("msg");
    }
    if message.created_at == 0 {
        message.created_at = now_ms();
    }
    store::append_message(paths, chat_id, &message)
}

pub fn save_chat_conversation(
    paths: &AppPaths,
    chat_id: &str,
    conversation_style: Option<String>,
    scene_descriptions: Option<bool>,
    media_frequency: Option<String>,
) -> Result<Chat> {
    let conversation_style = normalize_optional_style(conversation_style)?;
    let media_frequency = normalize_optional_media(media_frequency)?;
    store::update_chat_conversation(
        paths,
        chat_id,
        conversation_style.as_deref(),
        scene_descriptions,
        media_frequency.as_deref(),
    )
}

pub fn accept_chat_image(paths: &AppPaths, chat_id: &str, message_id: &str) -> Result<Chat> {
    store::accept_chat_image(paths, chat_id, message_id)
}

fn normalize_optional_style(value: Option<String>) -> Result<Option<String>> {
    match value {
        Some(text) if !text.trim().is_empty() => Ok(Some(crate::conversation::parse_style(&text)?)),
        _ => Ok(None),
    }
}

fn normalize_optional_media(value: Option<String>) -> Result<Option<String>> {
    match value {
        Some(text) if !text.trim().is_empty() => {
            Ok(Some(crate::conversation::parse_media_frequency(&text)?))
        }
        _ => Ok(None),
    }
}

pub fn edit_message(paths: &AppPaths, chat_id: &str, message_id: &str, text: &str) -> Result<Chat> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::msg("message is empty"));
    }
    let chat = store::edit_message(paths, chat_id, message_id, text)?;
    context::rebuild_derived(paths, chat_id, &[message_id.to_string()])?;
    store::chat_by_id(paths, &chat.id)
}

pub fn rollback_chat(paths: &AppPaths, chat_id: &str, message_id: &str) -> Result<Chat> {
    let seq = store::message_seq(paths, chat_id, message_id)?;
    let dropped: Vec<String> = store::active_stored_messages(paths, chat_id)?
        .into_iter()
        .filter(|message| message.seq > seq)
        .map(|message| message.id)
        .collect();
    store::deactivate_after(paths, chat_id, seq, "rollback")?;
    context::rebuild_derived(paths, chat_id, &dropped)?;
    store::chat_by_id(paths, chat_id)
}

pub fn branch_chat(paths: &AppPaths, chat_id: &str, message_id: &str) -> Result<Chat> {
    let source = chat_by_id(paths, chat_id)?;
    if source.helper {
        return Err(Error::msg("the helper chat cannot be branched"));
    }
    let index = message_index(&source, message_id)?;
    let mut id_map = Vec::new();
    let mut messages = source.messages[..=index].to_vec();
    for message in &mut messages {
        let new_message_id = new_id("msg");
        id_map.push((message.id.clone(), new_message_id.clone()));
        message.id = new_message_id;
    }
    let chat = Chat {
        id: new_id("chat"),
        name: branch_name(&source.name, app_locale(paths)),
        user_profile_ids: source.user_profile_ids.clone(),
        ai_profile_ids: source.ai_profile_ids.clone(),
        messages,
        conversation_style: source.conversation_style.clone(),
        scene_descriptions: source.scene_descriptions,
        media_frequency: source.media_frequency.clone(),
        helper: false,
    };
    store::save_new_chat(paths, &chat)?;
    store::copy_memories_for_branch(paths, chat_id, &chat.id, &id_map)?;
    store::copy_summaries_for_branch(paths, chat_id, &chat.id, &id_map)?;
    Ok(chat)
}

pub fn prepare_regenerate(
    paths: &AppPaths,
    chat_id: &str,
    message_id: Option<&str>,
) -> Result<Chat> {
    let chat = chat_by_id(paths, chat_id)?;
    if chat.messages.is_empty() {
        return Err(Error::msg("chat has no message to regenerate"));
    }
    let index = match message_id {
        Some(id) => message_index(&chat, id)?,
        None => chat.messages.len() - 1,
    };
    let keep = if chat.messages[index].role == "assistant" {
        index
    } else {
        index + 1
    };
    if keep == 0 {
        let dropped: Vec<String> = chat
            .messages
            .iter()
            .map(|message| message.id.clone())
            .collect();
        store::deactivate_after(paths, chat_id, 0, "regenerate")?;
        context::rebuild_derived(paths, chat_id, &dropped)?;
        return store::chat_by_id(paths, chat_id);
    }
    let keep_id = chat.messages[keep - 1].id.clone();
    let seq = store::message_seq(paths, chat_id, &keep_id)?;
    let dropped: Vec<String> = store::active_stored_messages(paths, chat_id)?
        .into_iter()
        .filter(|message| message.seq > seq)
        .map(|message| message.id)
        .collect();
    store::deactivate_after(paths, chat_id, seq, "regenerate")?;
    context::rebuild_derived(paths, chat_id, &dropped)?;
    store::chat_by_id(paths, chat_id)
}

fn message_index(chat: &Chat, message_id: &str) -> Result<usize> {
    chat.messages
        .iter()
        .position(|message| message.id == message_id)
        .ok_or_else(|| Error::msg(format!("message {message_id} was not found")))
}

pub fn default_chat_name(user: &Profile, ai: &Profile, locale: Locale) -> String {
    i18n::format(
        locale,
        names::CHAT,
        &[("user", Arg::from(&user.name)), ("ai", Arg::from(&ai.name))],
    )
}

fn branch_name(name: &str, locale: Locale) -> String {
    i18n::format(locale, names::BRANCH, &[("name", Arg::from(name))])
}

pub fn build_prompt(user: &Profile, ai: &Profile, messages: &[ChatMessage]) -> String {
    build_prompt_for(user, ai, messages, true)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatTurn {
    pub role: String,
    pub content: String,
}

/// Instruct models answer a roleplay turn when the rules are the system message
/// and each earlier line is its own user or assistant turn.
pub fn roleplay_messages(
    prompt: &str,
    _user: &Profile,
    ai: &Profile,
    messages: &[ChatMessage],
) -> Vec<ChatTurn> {
    let system = prompt
        .split("Conversation:\n")
        .next()
        .unwrap_or(prompt)
        .trim()
        .to_string();
    let mut turns = vec![ChatTurn {
        role: "system".into(),
        content: format!(
            "{system}\nYou are {}. Write only {}'s next reply, in the first person. Answer the latest message. Write each sentence once.",
            ai.name, ai.name
        ),
    }];
    for message in messages {
        if message.hidden || message.text.trim().is_empty() {
            continue;
        }
        let role = if message.role == "user" {
            "user"
        } else {
            "assistant"
        };
        turns.push(ChatTurn {
            role: role.into(),
            content: message.text.trim().to_string(),
        });
    }
    turns
}

pub fn build_prompt_for(
    user: &Profile,
    ai: &Profile,
    messages: &[ChatMessage],
    scene_descriptions: bool,
) -> String {
    let mut prompt = String::new();
    prompt.push_str("You are roleplaying as the AI profile. Write only the next reply. Do not write the other person's lines.\n");
    if scene_descriptions {
        prompt.push_str("Text between single asterisks, such as *the harbor goes quiet*, is a description of the scene or the moment, not someone speaking. Read those spans as action or atmosphere. When you describe what is happening, write the beat the same way, in single asterisks. Keep ordinary speech outside the asterisks.\n");
    } else {
        prompt.push_str("Scene descriptions are off. Do not wrap scene beats in asterisks. Write speech only.\n");
    }
    push_profile(&mut prompt, "AI profile", ai);
    push_profile(&mut prompt, "User profile", user);
    prompt.push_str("Conversation:\n");
    for message in messages {
        let speaker = if message.role == "user" {
            user.name.as_str()
        } else {
            ai.name.as_str()
        };
        prompt.push_str(speaker);
        prompt.push_str(": ");
        prompt.push_str(message.text.trim());
        prompt.push('\n');
    }
    prompt.push_str(&ai.name);
    prompt.push(':');
    prompt
}

pub fn trim_reply(text: &str, user: &Profile, ai: &Profile) -> String {
    reply_turn(text, user, ai, true).text
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyTurn {
    pub text: String,
    pub ended: bool,
}

pub fn reply_turn(text: &str, user: &Profile, ai: &Profile, finished: bool) -> ReplyTurn {
    let labels = speaker_labels(user, ai);
    let mut reply = strip_leading_label(text.trim_start(), &ai.name);
    if starts_with_label(&reply, &user.name)
        || starts_with_label(&reply, "User")
        || starts_with_label(&reply, "You")
    {
        return ReplyTurn {
            text: String::new(),
            ended: true,
        };
    }
    if let Some(index) = speaker_cut(&reply, &labels) {
        reply.truncate(index);
        return ReplyTurn {
            text: reply.trim().to_string(),
            ended: true,
        };
    }
    if let Some(index) = repeated_cut(&reply, finished) {
        reply.truncate(index);
        return ReplyTurn {
            text: reply.trim().to_string(),
            ended: true,
        };
    }
    if !finished {
        let hold = incomplete_label_len(&reply, &labels);
        if hold > 0 {
            reply.truncate(reply.len() - hold);
        }
        return ReplyTurn {
            text: reply,
            ended: false,
        };
    }
    ReplyTurn {
        text: reply.trim().to_string(),
        ended: false,
    }
}

pub struct ReplyStream {
    user: Profile,
    ai: Profile,
    raw: String,
    shown: String,
    ended: bool,
}

impl ReplyStream {
    pub fn new(user: &Profile, ai: &Profile) -> Self {
        Self {
            user: user.clone(),
            ai: ai.clone(),
            raw: String::new(),
            shown: String::new(),
            ended: false,
        }
    }

    pub fn push(&mut self, chunk: &str) -> String {
        if self.ended {
            return String::new();
        }
        self.raw.push_str(chunk);
        self.advance(false)
    }

    pub fn finish(&mut self) -> String {
        self.advance(true)
    }

    pub fn ended(&self) -> bool {
        self.ended
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    fn advance(&mut self, finished: bool) -> String {
        let visible = visible_reply(&self.raw, finished);
        let view = reply_turn(&visible, &self.user, &self.ai, finished);
        self.ended = view.ended;
        let delta = view
            .text
            .strip_prefix(&self.shown)
            .unwrap_or("")
            .to_string();
        self.shown = view.text;
        delta
    }
}

fn visible_reply(raw: &str, finished: bool) -> String {
    let mut rest = raw;
    let mut out = String::new();
    loop {
        if let Some(start) = rest.find("<think>") {
            out.push_str(&rest[..start]);
            match rest[start..].find("</think>") {
                Some(end) => rest = &rest[start + end + "</think>".len()..],
                None => {
                    let _ = finished;
                    return out;
                }
            }
        } else {
            out.push_str(rest);
            return out;
        }
    }
}

fn speaker_labels(user: &Profile, ai: &Profile) -> Vec<String> {
    let mut labels = vec![
        user.name.trim().to_string(),
        ai.name.trim().to_string(),
        "User".into(),
        "You".into(),
    ];
    labels.retain(|label| !label.is_empty());
    labels
}

fn strip_leading_label(text: &str, name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return text.to_string();
    }
    for prefix in [format!("{name}:"), format!("{name} :")] {
        if let Some(stripped) = text.strip_prefix(&prefix) {
            return stripped.trim_start().to_string();
        }
    }
    text.to_string()
}

fn starts_with_label(text: &str, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    let rest = text.strip_prefix(name).unwrap_or("");
    if rest.len() == text.len() {
        return false;
    }
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    rest.starts_with(':')
}

fn repeated_cut(text: &str, finished: bool) -> Option<usize> {
    repeated_cut_with(text, "\n\n", finished).or_else(|| repeated_cut_with(text, "\n", finished))
}

fn repeated_cut_with(text: &str, sep: &str, finished: bool) -> Option<usize> {
    let mut blocks = Vec::new();
    let mut start = 0;
    while let Some(offset) = text[start..].find(sep) {
        let end = start + offset;
        blocks.push((start, text[start..end].trim()));
        start = end + sep.len();
    }
    let tail = text[start..].trim();
    if blocks.len() >= 2 {
        let previous = blocks[blocks.len() - 1].1;
        let before = blocks[blocks.len() - 2].1;
        if !previous.is_empty() && previous == before {
            return Some(blocks[blocks.len() - 1].0);
        }
    }
    if let Some((_, previous)) = blocks.last() {
        if !previous.is_empty()
            && !tail.is_empty()
            && tail == *previous
            && (finished || text.ends_with(sep))
        {
            return Some(start);
        }
        if !finished
            && !tail.is_empty()
            && previous.starts_with(tail)
            && tail.len() < previous.len()
        {
            return None;
        }
    }
    None
}

fn speaker_cut(text: &str, labels: &[String]) -> Option<usize> {
    let mut start = 0;
    while start <= text.len() {
        let line = &text[start..];
        if labels.iter().any(|label| starts_with_label(line, label)) {
            return Some(start);
        }
        match text[start..].find('\n') {
            Some(offset) => start += offset + 1,
            None => return None,
        }
    }
    None
}

fn incomplete_label_len(text: &str, labels: &[String]) -> usize {
    let mut hold = 0;
    let line = text.rsplit('\n').next().unwrap_or(text);
    let at_line_start = text.len() == line.len() || text.ends_with('\n') || !line.is_empty();
    if !at_line_start {
        return 0;
    }
    let candidate = if text.ends_with('\n') { "" } else { line };
    for label in labels {
        for marker in [format!("{label}:"), format!("{label} :")] {
            if marker.starts_with(candidate) && candidate.len() < marker.len() {
                let prefix = text.len() - candidate.len();
                let newline = usize::from(prefix > 0 && text.as_bytes()[prefix - 1] == b'\n');
                hold = hold.max(candidate.len() + newline);
            }
        }
        let newline_marker = format!("\n{label}:");
        for len in 1..newline_marker.len() {
            if text.ends_with(&newline_marker[..len]) {
                hold = hold.max(len);
            }
        }
    }
    hold
}

fn push_profile(prompt: &mut String, label: &str, profile: &Profile) {
    prompt.push_str(label);
    prompt.push_str(":\n");
    push_field(prompt, "Name", &profile.name);
    for (_, label, value) in profile.traits.ordered_attributes() {
        push_field(prompt, label, value);
    }
    push_field(prompt, "Usual outfit", &profile.traits.outfit);
    push_field(
        prompt,
        "Distinguishing features",
        &profile.traits.distinguishing_features,
    );
    push_field(
        prompt,
        "Extra physical features",
        &profile.physical_features,
    );
    push_field(prompt, "Description", &profile.description);
    push_field(prompt, "Tone", &profile.tone);
    push_field(prompt, "Story", &profile.story);
    push_field(prompt, "Limits", &profile.limits);
    push_field(prompt, "Example lines", &profile.example_lines);
    push_field(prompt, "Relationship", &profile.relationship);
    push_field(prompt, "Speaking style", &profile.speaking_style);
}

fn push_field(prompt: &mut String, label: &str, value: &str) {
    if value.trim().is_empty() {
        return;
    }
    prompt.push_str(label);
    prompt.push_str(": ");
    prompt.push_str(value.trim());
    prompt.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{save_profile, ProfileDraft};
    use tempfile::tempdir;

    fn save(paths: &AppPaths, kind: ProfileKind, name: &str) -> Profile {
        save_profile(
            paths,
            ProfileDraft {
                kind: Some(kind),
                name: name.into(),
                description: format!("{name} description"),
                tone: "calm".into(),
                ..ProfileDraft::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn groups_rotate_and_accept_mentions_without_changing_membership() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let user = save(&paths, ProfileKind::User, "Miguel");
        let a = save(&paths, ProfileKind::Ai, "Mara");
        let b = save(&paths, ProfileKind::Ai, "June");
        let c = save(&paths, ProfileKind::Ai, "June");
        assert_eq!(c.handle, "june2");
        let others = vec![b.id.clone(), c.id.clone()];
        let mut chat = start_group(&paths, &user.id, &a.id, &others).unwrap();
        assert_eq!(chat_by_id(&paths, &chat.id).unwrap(), chat);
        assert!(start_group(&paths, &user.id, &a.id, &[a.id.clone()]).is_err());
        assert!(start_group(&paths, &user.id, &a.id, &[user.id.clone()]).is_err());
        assert!(start_group(
            &paths,
            &user.id,
            &a.id,
            &[b.id.clone(), c.id.clone(), "fourth".into()]
        )
        .is_err());
        chat.messages.push(ChatMessage {
            role: "assistant".into(),
            speaker_id: a.id,
            ..Default::default()
        });
        assert_eq!(next_character(&paths, &chat).unwrap(), b.id);
        chat.messages.push(ChatMessage {
            role: "user".into(),
            text: "Hello @June2!".into(),
            ..Default::default()
        });
        assert_eq!(next_character(&paths, &chat).unwrap(), c.id);
    }

    #[test]
    fn starts_renames_and_reuses_profiles_across_chats() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let user = save(&paths, ProfileKind::User, "Miguel");
        let ai = save(&paths, ProfileKind::Ai, "Mara");
        let chat = start_chat(&paths, &user.id, &ai.id).unwrap();
        assert_eq!(chat.name, default_chat_name(&user, &ai, app_locale(&paths)));
        assert_eq!(
            default_chat_name(&user, &ai, Locale::default()),
            "Miguel and Mara"
        );
        assert_eq!(
            default_chat_name(&user, &ai, i18n::resolve("pt-BR", "")),
            "Miguel e Mara"
        );
        assert_eq!(chat.user_profile_ids, vec![user.id.clone()]);
        assert_eq!(chat.ai_profile_ids, vec![ai.id.clone()]);
        let second = start_chat(&paths, &user.id, &ai.id).unwrap();
        assert_ne!(second.id, chat.id);
        let renamed = rename_chat(&paths, &chat.id, "Evening walk").unwrap();
        assert_eq!(renamed.name, "Evening walk");
        assert_eq!(list_chats(&paths).unwrap().len(), 2);
        assert!(rename_chat(&paths, &chat.id, " ").is_err());
        assert!(start_chat(&paths, &ai.id, &user.id).is_err());
        assert!(chat_by_id(&paths, "missing").is_err());
        let kept = crate::memory::save_memory(
            &paths,
            crate::memory::MemoryDraft {
                chat_id: Some(chat.id.clone()),
                persona_id: Some(ai.id.clone()),
                text: "The spare key is under the chart.".into(),
                ..crate::memory::MemoryDraft::default()
            },
        )
        .unwrap();
        delete_chat(&paths, &chat.id, false).unwrap();
        assert!(chat_by_id(&paths, &chat.id).is_err());
        assert_eq!(
            crate::memory::list_for_chat(&paths, &chat.id, Some(&ai.id))
                .unwrap()
                .iter()
                .filter(|memory| memory.id == kept.id)
                .count(),
            1
        );
        let other = start_chat(&paths, &user.id, &ai.id).unwrap();
        crate::memory::save_memory(
            &paths,
            crate::memory::MemoryDraft {
                chat_id: Some(other.id.clone()),
                persona_id: Some(ai.id.clone()),
                text: "The lantern is lit.".into(),
                ..crate::memory::MemoryDraft::default()
            },
        )
        .unwrap();
        delete_chat(&paths, &other.id, true).unwrap();
        assert!(
            crate::memory::list_for_chat(&paths, &other.id, Some(&ai.id))
                .unwrap()
                .is_empty()
        );
        assert!(delete_chat(&paths, "missing", false).is_err());
    }

    #[test]
    fn builds_prompt_from_profile_fields_and_history() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let user = save(&paths, ProfileKind::User, "Miguel");
        let ai = save(&paths, ProfileKind::Ai, "Mara");
        let chat = start_chat(&paths, &user.id, &ai.id).unwrap();
        let chat = append_message(&paths, &chat.id, "user", &user.id, "Hello").unwrap();
        let prompt = build_prompt(&user, &ai, &chat.messages);
        assert!(prompt.contains("Name: Mara"));
        assert!(prompt.contains("Tone: calm"));
        let mut speaking = user.clone();
        speaking.relationship = "harbor clerk".into();
        speaking.speaking_style = "dry practical sentences".into();
        let spoken = build_prompt(&speaking, &ai, &chat.messages);
        assert!(spoken.contains("Relationship: harbor clerk"));
        assert!(spoken.contains("Speaking style: dry practical sentences"));
        assert!(prompt.contains("Miguel: Hello"));
        assert!(prompt.ends_with("Mara:"));
        let turns = roleplay_messages(&prompt, &user, &ai, &chat.messages);
        assert_eq!(turns[0].role, "system");
        assert!(turns[0].content.contains("Name: Mara"));
        assert!(turns[0].content.contains("You are Mara"));
        assert!(turns[0].content.contains("first person"));
        assert!(!turns[0].content.contains("stay in character"));
        assert!(!turns[0]
            .content
            .to_lowercase()
            .contains("stay in character"));
        assert!(!turns[0].content.contains("Miguel: Hello"));
        assert_eq!(turns[1].role, "user");
        assert_eq!(turns[1].content, "Hello");
        assert!(prompt.contains("Write only the next reply"));
        assert!(prompt.contains("not someone speaking"));
        assert!(prompt.contains("*the harbor goes quiet*"));
        let speech_only = build_prompt_for(&user, &ai, &chat.messages, false);
        assert!(speech_only.contains("Scene descriptions are off"));
        assert!(!speech_only.contains("*the harbor goes quiet*"));
        let saved = save_chat_conversation(
            &paths,
            &chat.id,
            Some("short".into()),
            Some(false),
            Some("off".into()),
        )
        .unwrap();
        assert_eq!(saved.conversation_style.as_deref(), Some("short"));
        assert_eq!(saved.scene_descriptions, Some(false));
        assert!(
            save_chat_conversation(&paths, &chat.id, Some("novel".into()), None, None).is_err()
        );
        let branched = branch_chat(
            &paths,
            &append_message(&paths, &chat.id, "assistant", &ai.id, "Hi")
                .unwrap()
                .id,
            &chat_by_id(&paths, &chat.id).unwrap().messages[1].id,
        )
        .unwrap();
        assert_eq!(branched.conversation_style.as_deref(), Some("short"));
        assert!(!prompt.contains("Relationship:"));
        assert_eq!(
            trim_reply("Hello.\nMiguel: Hello.\nMiguel:", &user, &ai),
            "Hello."
        );
        assert_eq!(trim_reply("Mara: Hi there", &user, &ai), "Hi there");
        assert_eq!(
            trim_reply(
                "The lamp holds.\nMiguel: I step closer.\nMara: Stay.",
                &user,
                &ai
            ),
            "The lamp holds."
        );
        assert_eq!(trim_reply("Miguel: I answer for you.", &user, &ai), "");
        assert_eq!(
            trim_reply(
                "*I glance at Helena*\n\n*I glance at Helena*\n\n*I glance at Helena*",
                &user,
                &ai
            ),
            "*I glance at Helena*"
        );
        let repeat = reply_turn(
            "*I glance at Helena*\n\n*I glance at Helena*",
            &user,
            &ai,
            true,
        );
        assert_eq!(repeat.text, "*I glance at Helena*");
        assert!(repeat.ended);
        let held = reply_turn("The lamp holds.\nMig", &user, &ai, false);
        assert_eq!(held.text, "The lamp holds.");
        assert!(!held.ended);
        let cut = reply_turn("The lamp holds.\nMiguel: Now", &user, &ai, false);
        assert_eq!(cut.text, "The lamp holds.");
        assert!(cut.ended);
        let mut stream = ReplyStream::new(&user, &ai);
        assert_eq!(stream.push("The lamp holds."), "The lamp holds.");
        assert_eq!(stream.push("\nMiguel: I answer."), "");
        assert!(stream.ended());
        assert_eq!(stream.push(" more"), "");
        assert_eq!(stream.finish(), "");
        let mut open = ReplyStream::new(&user, &ai);
        assert_eq!(open.push("Stay"), "Stay");
        assert_eq!(open.finish(), "");
        assert!(append_message(&paths, &chat.id, "user", &user.id, "  ").is_err());
        assert!(append_message(&paths, "missing", "user", &user.id, "Hi").is_err());
    }

    #[test]
    fn edits_branches_rolls_back_and_prepares_regenerate() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let user = save(&paths, ProfileKind::User, "Miguel");
        let ai = save(&paths, ProfileKind::Ai, "Mara");
        let chat = start_chat(&paths, &user.id, &ai.id).unwrap();
        let chat = append_message(&paths, &chat.id, "user", &user.id, "Hello").unwrap();
        let chat = append_message(&paths, &chat.id, "assistant", &ai.id, "Hi there").unwrap();
        let chat = append_message(&paths, &chat.id, "user", &user.id, "Stay").unwrap();
        let user_id = chat.messages[0].id.clone();
        let reply_id = chat.messages[1].id.clone();
        let last_id = chat.messages[2].id.clone();
        let edited = edit_message(&paths, &chat.id, &user_id, "Hello again").unwrap();
        assert_eq!(edited.messages[0].text, "Hello again");
        assert_eq!(edited.messages.len(), 3);
        assert!(edit_message(&paths, &chat.id, &user_id, " ").is_err());
        assert!(edit_message(&paths, &chat.id, "missing", "Hi").is_err());
        let branched = branch_chat(&paths, &chat.id, &reply_id).unwrap();
        assert_eq!(branched.name, branch_name(&chat.name, app_locale(&paths)));
        assert_eq!(branch_name("Harbor", Locale::default()), "Harbor branch");
        assert_eq!(
            branch_name("Porto", i18n::resolve("pt-BR", "")),
            "Porto (ramo)"
        );
        assert_eq!(branched.messages.len(), 2);
        assert_ne!(branched.id, chat.id);
        assert_ne!(branched.messages[0].id, user_id);
        assert_eq!(chat_by_id(&paths, &chat.id).unwrap().messages.len(), 3);
        let rolled = rollback_chat(&paths, &chat.id, &reply_id).unwrap();
        assert_eq!(rolled.messages.len(), 2);
        assert_eq!(rolled.messages[1].id, reply_id);
        assert!(store::all_messages(&paths, &chat.id).unwrap().len() >= 3);
        assert!(rollback_chat(&paths, &chat.id, "missing").is_err());
        let ready = prepare_regenerate(&paths, &chat.id, Some(&reply_id)).unwrap();
        assert_eq!(ready.messages.len(), 1);
        assert_eq!(ready.messages[0].id, user_id);
        let chat = append_message(&paths, &chat.id, "assistant", &ai.id, "Again").unwrap();
        let ready_user = prepare_regenerate(&paths, &chat.id, Some(&user_id)).unwrap();
        assert_eq!(ready_user.messages.len(), 1);
        assert!(prepare_regenerate(&paths, &branched.id, None).is_ok());
        assert!(prepare_regenerate(&paths, "missing", None).is_err());
        let empty = start_chat(&paths, &user.id, &ai.id).unwrap();
        assert!(prepare_regenerate(&paths, &empty.id, None).is_err());
        assert!(branch_chat(&paths, &chat.id, &last_id).is_err());
        let only = start_chat(&paths, &user.id, &ai.id).unwrap();
        let only = append_message(&paths, &only.id, "assistant", &ai.id, "Hi").unwrap();
        let cleared = prepare_regenerate(&paths, &only.id, Some(&only.messages[0].id)).unwrap();
        assert!(cleared.messages.is_empty());
        assert_eq!(visible_reply("<think>plan</think>Harbor", true), "Harbor");
        assert_eq!(visible_reply("<think>plan", false), "");
        assert_eq!(visible_reply("Harbor", true), "Harbor");
    }
}
