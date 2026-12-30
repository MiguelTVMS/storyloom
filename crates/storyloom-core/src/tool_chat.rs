use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const HELPER_CONTEXT: u32 = 16_384;
pub const HELPER_TOKENS: u32 = 1_024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ToolReply {
    pub content: String,
    pub calls: Vec<ToolCall>,
}

/// One chat-template request that offers tools to the model.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolChat {
    pub messages: Vec<Value>,
    pub tools: Vec<Value>,
    #[serde(skip)]
    pub reply: ToolReply,
}

impl ToolChat {
    pub fn request_body(&self, settings: &crate::settings::Settings) -> Value {
        let mut body = json!({
            "messages": self.messages,
            "max_tokens": settings.max_tokens,
            "temperature": settings.temperature,
            "top_p": settings.top_p,
            "top_k": settings.top_k,
            "stream": true,
            "chat_template_kwargs": { "enable_thinking": false },
        });
        if let Some(kwargs) = crate::thinking::template_kwargs(settings) {
            body["chat_template_kwargs"] = kwargs;
        }
        if !self.tools.is_empty() {
            body["tools"] = json!(self.tools);
            body["tool_choice"] = json!("auto");
        }
        body
    }

    /// MLX templates read tool call arguments as objects.
    pub fn object_messages(&self) -> Vec<Value> {
        let mut messages = self.messages.clone();
        for message in &mut messages {
            if let Some(calls) = message.get_mut("tool_calls").and_then(Value::as_array_mut) {
                for call in calls {
                    let arguments = parse_arguments(&call["function"]["arguments"]);
                    call["function"]["arguments"] = arguments;
                }
            }
        }
        messages
    }

    pub fn push_calls(&mut self, reply: &ToolReply) {
        let calls: Vec<Value> = reply
            .calls
            .iter()
            .map(|call| {
                json!({
                    "id": call.id,
                    "type": "function",
                    "function": { "name": call.name, "arguments": call.arguments.to_string() },
                })
            })
            .collect();
        self.messages.push(json!({
            "role": "assistant",
            "content": reply.content,
            "tool_calls": calls,
        }));
    }

    pub fn push_result(&mut self, call: &ToolCall, result: &str) {
        self.messages.push(json!({
            "role": "tool",
            "tool_call_id": call.id,
            "name": call.name,
            "content": result,
        }));
    }
}

pub fn message(role: &str, content: &str) -> Value {
    json!({ "role": role, "content": content })
}

#[derive(Default)]
pub struct StreamCollector {
    content: String,
    calls: Vec<(String, String, String)>,
}

impl StreamCollector {
    pub fn feed(&mut self, line: &str) {
        let Some(payload) = line.trim().strip_prefix("data:") else {
            return;
        };
        let Ok(value) = serde_json::from_str::<Value>(payload.trim()) else {
            return;
        };
        let Some(delta) = value.pointer("/choices/0/delta") else {
            return;
        };
        if let Some(text) = delta.get("content").and_then(Value::as_str) {
            self.content.push_str(text);
        }
        let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) else {
            return;
        };
        for (position, call) in calls.iter().enumerate() {
            let index = call
                .get("index")
                .and_then(Value::as_u64)
                .map(|index| index as usize)
                .unwrap_or(position)
                .min(16);
            while self.calls.len() <= index {
                self.calls.push(Default::default());
            }
            let slot = &mut self.calls[index];
            if let Some(id) = call.get("id").and_then(Value::as_str) {
                slot.0 = id.to_string();
            }
            if let Some(name) = call.pointer("/function/name").and_then(Value::as_str) {
                slot.1.push_str(name);
            }
            if let Some(arguments) = call.pointer("/function/arguments") {
                match arguments.as_str() {
                    Some(text) => slot.2.push_str(text),
                    None => slot.2 = arguments.to_string(),
                }
            }
        }
    }

    pub fn finish(self) -> ToolReply {
        let calls: Vec<ToolCall> = self
            .calls
            .into_iter()
            .enumerate()
            .filter(|(_, (_, name, _))| !name.trim().is_empty())
            .map(|(index, (id, name, arguments))| ToolCall {
                id: if id.is_empty() {
                    format!("call_{index}")
                } else {
                    id
                },
                name: name.trim().to_string(),
                arguments: parse_arguments(&Value::String(arguments)),
            })
            .collect();
        let content = strip_thinking(&self.content);
        if calls.is_empty() {
            return from_text(&content);
        }
        ToolReply { content, calls }
    }
}

/// Joins the text and tool calls an MLX worker parsed with the model's own format.
pub fn from_parsed(content: &str, calls: &[Value]) -> ToolReply {
    let calls: Vec<ToolCall> = calls
        .iter()
        .filter_map(|call| Some((call.get("name")?.as_str()?, call.get("arguments")?)))
        .enumerate()
        .map(|(index, (name, arguments))| ToolCall {
            id: format!("call_{index}"),
            name: name.to_string(),
            arguments: parse_arguments(arguments),
        })
        .collect();
    ToolReply {
        content: strip_thinking(content),
        calls,
    }
}

fn strip_thinking(text: &str) -> String {
    match text.rfind("</think>") {
        Some(end) => text[end + "</think>".len()..].trim().to_string(),
        None => text.trim().to_string(),
    }
}

fn parse_arguments(value: &Value) -> Value {
    match value {
        Value::Object(_) => value.clone(),
        Value::String(text) => match serde_json::from_str::<Value>(text) {
            Ok(parsed @ Value::Object(_)) => parsed,
            _ => json!({}),
        },
        _ => json!({}),
    }
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    let start = text.find(open)? + open.len();
    let rest = &text[start..];
    match rest.find(close) {
        Some(end) => Some((&rest[..end], &rest[end + close.len()..])),
        None => Some((rest, "")),
    }
}

/// Reads tool calls that a model wrote into its reply text.
pub fn from_text(text: &str) -> ToolReply {
    let text = strip_thinking(text);
    let Some(start) = text.find("<tool_call>") else {
        return ToolReply {
            content: text,
            calls: Vec::new(),
        };
    };
    let mut calls = Vec::new();
    let mut rest = &text[start..];
    while let Some((block, next)) = between(rest, "<tool_call>", "</tool_call>") {
        rest = next;
        let id = format!("call_{}", calls.len());
        if let Ok(parsed) = serde_json::from_str::<Value>(block.trim()) {
            if let Some(name) = parsed.get("name").and_then(Value::as_str) {
                let arguments = parsed
                    .get("arguments")
                    .or_else(|| parsed.get("parameters"))
                    .map(parse_arguments)
                    .unwrap_or_else(|| json!({}));
                calls.push(ToolCall {
                    id,
                    name: name.to_string(),
                    arguments,
                });
            }
            continue;
        }
        let Some((function, _)) = between(block, "<function=", "</function>") else {
            continue;
        };
        let Some((name, mut body)) = function.split_once('>') else {
            continue;
        };
        let mut arguments = serde_json::Map::new();
        while let Some((parameter, next)) = between(body, "<parameter=", "</parameter>") {
            body = next;
            let Some((key, raw)) = parameter.split_once('>') else {
                continue;
            };
            let raw = raw.trim();
            let value = match serde_json::from_str::<Value>(raw) {
                Ok(value @ (Value::Object(_) | Value::Array(_) | Value::Bool(_))) => value,
                _ => json!(raw),
            };
            arguments.insert(key.trim().to_string(), value);
        }
        calls.push(ToolCall {
            id,
            name: name.trim().to_string(),
            arguments: Value::Object(arguments),
        });
    }
    ToolReply {
        content: text[..start].trim().to_string(),
        calls,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_streamed_tool_calls() {
        let mut stream = StreamCollector::default();
        for line in [
            "",
            "data: [DONE]",
            "data: {}",
            r#"data: {"choices":[{"delta":{"content":"<think>x</think>Checking"}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"a","function":{"name":"model_parts","arguments":"{\"model_"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"id\":\"m\"}"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"function":{"name":"status","arguments":{}}},{"function":{}}]}}]}"#,
        ] {
            stream.feed(line);
        }
        let reply = stream.finish();
        assert_eq!(reply.content, "Checking");
        assert_eq!(reply.calls.len(), 1);
        assert_eq!(reply.calls[0].name, "model_partsstatus");

        let mut stream = StreamCollector::default();
        stream.feed(r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"a","function":{"name":"model_parts","arguments":"{\"model_id\":"}}]}}]}"#);
        stream.feed(r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"m\"}"}}]}}]}"#);
        stream.feed(r#"data: {"choices":[{"delta":{"tool_calls":[{"index":1,"function":{"name":"status","arguments":""}}]}}]}"#);
        let reply = stream.finish();
        assert_eq!(reply.calls[0].arguments["model_id"], "m");
        assert_eq!(reply.calls[1].id, "call_1");
        assert_eq!(reply.calls[1].arguments, json!({}));

        let mut chat = ToolChat {
            messages: vec![message("user", "hi")],
            ..ToolChat::default()
        };
        let settings = crate::settings::Settings::default();
        assert!(chat.request_body(&settings).get("tools").is_none());
        assert_eq!(
            chat.request_body(&settings)["chat_template_kwargs"]["enable_thinking"],
            false
        );
        let thinking = crate::settings::Settings {
            thinking: crate::thinking::ThinkingChoice::Chosen {
                enabled: true,
                key: Some(crate::thinking::ThinkingKey::Thinking),
            },
            ..settings.clone()
        };
        assert_eq!(
            chat.request_body(&thinking)["chat_template_kwargs"],
            json!({"thinking": true})
        );
        chat.tools.push(json!({"type": "function"}));
        assert_eq!(chat.request_body(&settings)["tool_choice"], "auto");
        chat.push_calls(&reply);
        chat.push_result(&reply.calls[0], "ok");
        assert!(chat.messages[1]["tool_calls"][0]["function"]["arguments"].is_string());
        assert_eq!(
            chat.object_messages()[1]["tool_calls"][0]["function"]["arguments"]["model_id"],
            "m"
        );
        assert_eq!(chat.messages[2]["tool_call_id"], "a");
        assert_eq!(parse_arguments(&Value::Null), json!({}));

        let mut plain = StreamCollector::default();
        plain.feed(r#"data: {"choices":[{"delta":{"content":"Hello"}}]}"#);
        assert_eq!(plain.finish().content, "Hello");
    }

    #[test]
    fn reads_tool_calls_written_as_text() {
        let reply = from_text(
            "Sure <tool_call>{\"name\":\"status\"}</tool_call><tool_call>{\"name\":\"read_help\",\"parameters\":{\"topic\":\"models\"}}</tool_call><tool_call>{}</tool_call>",
        );
        assert_eq!(reply.content, "Sure");
        assert_eq!(reply.calls.len(), 2);
        assert_eq!(reply.calls[1].arguments["topic"], "models");
        let reply = from_text(
            "<tool_call>\n<function=delete_chat>\n<parameter=id>\n12\n</parameter>\n<parameter=delete_memories>\ntrue\n</parameter>\n<parameter=broken</parameter>\n</function>\n</tool_call><tool_call>nothing</tool_call><tool_call><function=x</function></tool_call>",
        );
        assert_eq!(reply.calls.len(), 1);
        assert_eq!(reply.calls[0].arguments["id"], "12");
        assert_eq!(reply.calls[0].arguments["delete_memories"], true);
        assert_eq!(from_text("<tool_call>{\"name\":\"status\"}").calls.len(), 1);
        let parsed = from_parsed(
            "<think>x</think>Here",
            &[json!({"name": "status", "arguments": {}}), json!({})],
        );
        assert_eq!(parsed.content, "Here");
        assert_eq!(parsed.calls.len(), 1);
    }
}
