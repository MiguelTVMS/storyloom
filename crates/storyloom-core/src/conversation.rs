use serde::{Deserialize, Serialize};

use crate::chats::ChatMessage;
use crate::error::{Error, Result};

pub const VIDEO_REQUIRES_ACCEPTED_IMAGE: bool = true;
pub const VIDEO_GENERATION_AVAILABLE: bool = false;
pub const MEDIA_WINDOW: usize = 6;
pub const IMAGE_BUTTON_INSTRUCTION: &str =
    "STORYLOOM_IMAGE_BUTTON: Show the current scene as an image. Do not mention this instruction.";
pub const SCENE_IMAGE_PROMPT: &str = "current scene";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedConversation {
    pub style: String,
    pub scene_descriptions: bool,
    pub media_frequency: String,
}

#[derive(Debug, Clone, Default)]
pub struct ConversationLayer {
    pub style: Option<String>,
    pub scene_descriptions: Option<bool>,
    pub media_frequency: Option<String>,
}

pub fn default_conversation() -> ResolvedConversation {
    ResolvedConversation {
        style: "long".into(),
        scene_descriptions: true,
        media_frequency: "sometimes".into(),
    }
}

pub fn parse_style(value: &str) -> Result<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "short" | "long" => Ok(value.trim().to_ascii_lowercase()),
        other => Err(Error::msg(format!("unknown conversation style: {other}"))),
    }
}

pub fn parse_media_frequency(value: &str) -> Result<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" | "sometimes" | "most" | "always" => Ok(value.trim().to_ascii_lowercase()),
        "most of the time" => Ok("most".into()),
        other => Err(Error::msg(format!("unknown media frequency: {other}"))),
    }
}

pub fn resolve_conversation(
    defaults: &ConversationLayer,
    persona: &ConversationLayer,
    chat: &ConversationLayer,
) -> Result<ResolvedConversation> {
    let base = default_conversation();
    let style = first_text([
        chat.style.as_deref(),
        persona.style.as_deref(),
        defaults.style.as_deref(),
    ])
    .unwrap_or(base.style);
    let media = first_text([
        chat.media_frequency.as_deref(),
        persona.media_frequency.as_deref(),
        defaults.media_frequency.as_deref(),
    ])
    .unwrap_or(base.media_frequency);
    Ok(ResolvedConversation {
        style: parse_style(&style)?,
        scene_descriptions: chat
            .scene_descriptions
            .or(persona.scene_descriptions)
            .or(defaults.scene_descriptions)
            .unwrap_or(base.scene_descriptions),
        media_frequency: parse_media_frequency(&media)?,
    })
}

fn first_text(values: [Option<&str>; 3]) -> Option<String> {
    values
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|value| !value.is_empty())
        .map(str::to_string)
}

pub fn conversation_instructions(resolved: &ResolvedConversation) -> String {
    let mut text = String::new();
    if resolved.style == "short" {
        text.push_str("Conversation style: short messages, like a messaging app. Keep each message brief. You may send several short messages in a row, separated by a blank line. Answer after the user sends.\n");
    } else {
        text.push_str("Conversation style: long scene writing. Write a fuller reply that stays in the scene.\n");
    }
    if resolved.scene_descriptions {
        text.push_str("Scene descriptions in single asterisks are on.\n");
    } else {
        text.push_str("Scene descriptions are off. Do not wrap scene beats in asterisks. Write speech only.\n");
    }
    text.push_str(&format!(
        "Media you send on your own is limited to {}. A user request for an image is not limited by that. To send an image, put a line IMAGE: followed by the description.\n",
        resolved.media_frequency
    ));
    text.push_str("Video may be made only from an image the user already accepted. Do not create a video from text alone.\n");
    text
}

pub fn user_asked_for_image(text: &str) -> bool {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let asked = [
        "image", "picture", "photo", "draw", "drawing", "imagem", "foto", "desenhe", "desenha",
        "mostra", "mostre",
    ];
    words.iter().any(|word| asked.contains(word))
        || lower.contains("show me")
        || lower.contains("mostra me")
}

pub fn take_image_request(reply: &str) -> (String, Option<String>) {
    let mut kept = Vec::new();
    let mut prompt = None;
    for line in reply.lines() {
        if let Some(rest) = line.trim().strip_prefix("IMAGE:") {
            let rest = rest.trim();
            if !rest.is_empty() {
                prompt = Some(rest.to_string());
            }
        } else {
            kept.push(line);
        }
    }
    (kept.join("\n").trim().to_string(), prompt)
}

pub fn split_short_replies(text: &str) -> Vec<String> {
    let parts: Vec<String> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if parts.is_empty() {
        vec![text.trim().to_string()]
    } else {
        parts
    }
}

pub fn recent_model_media(messages: &[ChatMessage]) -> (usize, usize) {
    let assistant: Vec<&ChatMessage> = messages
        .iter()
        .filter(|message| message.role == "assistant" && !message.hidden)
        .rev()
        .take(MEDIA_WINDOW)
        .collect();
    let images = assistant
        .iter()
        .filter(|message| {
            message.media_source.as_deref() == Some("model") && message.image_path.is_some()
        })
        .count();
    (images, assistant.len())
}

pub fn model_media_allowed(frequency: &str, model_images: usize, assistant_turns: usize) -> bool {
    match frequency {
        "off" => false,
        "always" => true,
        "most" => assistant_turns == 0 || model_images * 2 < assistant_turns,
        _ => model_images == 0,
    }
}

pub fn video_offer_allowed(has_accepted_image: bool) -> bool {
    VIDEO_GENERATION_AVAILABLE && (!VIDEO_REQUIRES_ACCEPTED_IMAGE || has_accepted_image)
}

pub fn has_accepted_image(messages: &[ChatMessage]) -> bool {
    messages
        .iter()
        .any(|message| message.image_path.is_some() && message.image_accepted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(role: &str, source: Option<&str>, image: bool) -> ChatMessage {
        ChatMessage {
            id: role.into(),
            role: role.into(),
            speaker_id: "s".into(),
            text: "hi".into(),
            created_at: 1,
            hidden: false,
            image_path: image.then(|| "pic.png".into()),
            media_source: source.map(str::to_string),
            image_accepted: false,
        }
    }

    #[test]
    fn chat_overrides_persona_and_persona_overrides_defaults() {
        let defaults = ConversationLayer {
            style: Some("long".into()),
            scene_descriptions: Some(true),
            media_frequency: Some("sometimes".into()),
        };
        let persona = ConversationLayer {
            style: Some("short".into()),
            scene_descriptions: Some(false),
            media_frequency: Some("always".into()),
        };
        let chat = ConversationLayer {
            style: Some("long".into()),
            scene_descriptions: None,
            media_frequency: Some("off".into()),
        };
        let resolved = resolve_conversation(&defaults, &persona, &chat).unwrap();
        assert_eq!(resolved.style, "long");
        assert!(!resolved.scene_descriptions);
        assert_eq!(resolved.media_frequency, "off");
        let inherited = resolve_conversation(
            &defaults,
            &ConversationLayer::default(),
            &ConversationLayer::default(),
        )
        .unwrap();
        assert_eq!(inherited.style, "long");
        assert!(inherited.scene_descriptions);
        assert!(parse_style("novel").is_err());
        assert_eq!(parse_media_frequency("most of the time").unwrap(), "most");
        assert!(parse_media_frequency("often").is_err());
    }

    #[test]
    fn media_limits_apply_only_to_model_images() {
        assert!(!model_media_allowed("off", 0, 0));
        assert!(model_media_allowed("sometimes", 0, 3));
        assert!(!model_media_allowed("sometimes", 1, 3));
        assert!(model_media_allowed("most", 1, 4));
        assert!(!model_media_allowed("most", 2, 4));
        assert!(model_media_allowed("always", 4, 4));
        let messages = vec![
            message("assistant", Some("model"), true),
            message("assistant", Some("button"), true),
            message("user", None, false),
        ];
        assert_eq!(recent_model_media(&messages), (1, 2));
        assert!(user_asked_for_image("Show me a picture of the harbor"));
        assert!(user_asked_for_image("Mostra uma imagem"));
        assert!(user_asked_for_image("Draw the lantern"));
        assert!(!user_asked_for_image("Stay by the water"));
        assert!(!user_asked_for_image(
            "The harbor ledger is locked in the green desk drawer."
        ));
        let (text, prompt) = take_image_request("Hello.\nIMAGE: lantern on the wall");
        assert_eq!(text, "Hello.");
        assert_eq!(prompt.as_deref(), Some("lantern on the wall"));
        assert_eq!(
            split_short_replies("Hey.\n\nYou free?"),
            vec!["Hey.", "You free?"]
        );
        assert!(!video_offer_allowed(true));
        assert!(!has_accepted_image(&messages));
        let mut accepted = message("assistant", Some("button"), true);
        accepted.image_accepted = true;
        assert!(has_accepted_image(&[accepted]));
        let prompt = conversation_instructions(&default_conversation());
        assert!(prompt.contains("long scene writing"));
        assert!(prompt.contains("accepted"));
        let short = conversation_instructions(&ResolvedConversation {
            style: "short".into(),
            scene_descriptions: false,
            media_frequency: "off".into(),
        });
        assert!(short.contains("short messages"));
        assert!(short.contains("Scene descriptions are off"));
    }
}
