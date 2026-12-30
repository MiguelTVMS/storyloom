//! Translates English core error text with the `errors` catalog, following `ui/core-errors.js`.

use super::{interpolate, Arg, Locale, Node, SHIPPED};
use std::collections::HashMap;
use std::sync::OnceLock;

const REFUSAL: &str = "Image generation refused (";
const MAX_DEPTH: usize = 3;

/// The `text` of an English core error in `locale`, or `text` itself when no entry matches.
pub fn localize_error(locale: Locale, text: &str) -> String {
    if locale == Locale::default() || text.contains(REFUSAL) {
        return text.into();
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return text.into();
    }
    Localizer {
        index: index(),
        locale,
    }
    .attempt(trimmed, 0)
    .unwrap_or_else(|| text.into())
}

struct Template {
    key: String,
    // `parts` holds the literal text around each of `names`, so it has one more item.
    parts: Vec<&'static str>,
    names: Vec<&'static str>,
    weight: usize,
    open: bool,
}

struct Index {
    exact: HashMap<&'static str, String>,
    templates: Vec<Template>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut entries = Vec::new();
        let root = &SHIPPED.info(Locale::default()).messages;
        if let Some(errors) = root.child("errors") {
            collect(errors, "errors", &mut entries);
        }
        let mut exact = HashMap::new();
        let mut templates = Vec::new();
        for (key, english) in entries {
            let (parts, names) = split(english);
            if names.is_empty() {
                exact.insert(english, key);
                continue;
            }
            let weight = parts.iter().map(|part| part.encode_utf16().count()).sum();
            templates.push(Template {
                key,
                parts,
                names,
                weight,
                open: english.starts_with('{'),
            });
        }
        templates.sort_by_key(|template| std::cmp::Reverse(template.weight));
        Index { exact, templates }
    })
}

fn collect(node: &Node<'static>, prefix: &str, out: &mut Vec<(String, &'static str)>) {
    if let Node::Group(entries) = node {
        for (name, child) in entries.iter() {
            let key = format!("{prefix}.{name}");
            match child {
                Node::Text(text) => out.push((key, text)),
                other => collect(other, &key, out),
            }
        }
    }
}

fn split(text: &'static str) -> (Vec<&'static str>, Vec<&'static str>) {
    let (mut parts, mut names) = (Vec::new(), Vec::new());
    let (mut start, mut at) = (0, 0);
    while let Some(found) = text[at..].find('{') {
        let open = at + found;
        let after = &text[open + 1..];
        let length = after
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        at = open + 1;
        if length > 0 && after[length..].starts_with('}') {
            parts.push(&text[start..open]);
            names.push(&after[..length]);
            start = open + length + 2;
            at = start;
        }
    }
    parts.push(&text[start..]);
    (parts, names)
}

impl Template {
    fn captures<'t>(&self, text: &'t str) -> Option<Vec<&'t str>> {
        let rest = text.strip_prefix(self.parts[0])?;
        if !rest.ends_with(self.parts[self.names.len()]) {
            return None;
        }
        let mut values = Vec::with_capacity(self.names.len());
        self.capture(rest, &mut values).then_some(values)
    }

    // Takes the shortest value that lets the rest of the template match, as a lazy regex group does.
    fn capture<'t>(&self, rest: &'t str, values: &mut Vec<&'t str>) -> bool {
        let index = values.len();
        let next = self.parts[index + 1];
        let word = matches!(self.names[index], "repo" | "url");
        let last = index + 1 == self.names.len();
        let mut ends = rest
            .char_indices()
            .take_while(|(_, c)| !(word && c.is_whitespace()))
            .map(|(at, c)| at + c.len_utf8());
        ends.any(|end| {
            let (value, after) = rest.split_at(end);
            let Some(after) = after.strip_prefix(next) else {
                return false;
            };
            if last && !after.is_empty() {
                return false;
            }
            values.push(value);
            let matched = last || self.capture(after, values);
            if !matched {
                values.pop();
            }
            matched
        })
    }
}

struct Localizer {
    index: &'static Index,
    locale: Locale,
}

impl Localizer {
    fn attempt(&self, text: &str, depth: usize) -> Option<String> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.matched(text, depth)
            .or_else(|| self.wrapped(text, depth))
    }

    fn translate(&self, text: &str, depth: usize) -> String {
        self.attempt(text, depth).unwrap_or_else(|| text.into())
    }

    fn matched(&self, text: &str, depth: usize) -> Option<String> {
        if let Some(key) = self.index.exact.get(text) {
            return Some(super::text(self.locale, key).into());
        }
        for template in &self.index.templates {
            let Some(values) = template.captures(text) else {
                continue;
            };
            if template.open
                && depth < MAX_DEPTH
                && (values[0].contains(": ") || values[0].contains("; "))
            {
                if let Some(inner) = self.wrapped(text, depth) {
                    return Some(inner);
                }
            }
            let args: Vec<(&str, Arg<'_>)> = template
                .names
                .iter()
                .zip(values)
                .map(|(name, value)| {
                    let shown = if *name == "detail" {
                        Arg::from(self.translate(value, depth + 1))
                    } else {
                        Arg::from(value)
                    };
                    (*name, shown)
                })
                .collect();
            return Some(interpolate(
                super::text(self.locale, &template.key),
                &args,
                None,
            ));
        }
        None
    }

    // Other computers, command-line tools, and Error objects put a name before the message.
    fn wrapped(&self, text: &str, depth: usize) -> Option<String> {
        if let Some(rest) = text.strip_prefix("Error: ") {
            return self.attempt(rest, depth + 1);
        }
        for (at, _) in text.match_indices("; ") {
            if let Some(right) = self.attempt(&text[at + 2..], depth + 1) {
                return Some(format!(
                    "{}; {right}",
                    self.translate(&text[..at], depth + 1)
                ));
            }
        }
        let (prefix, rest) = text.split_once(": ")?;
        if prefix.is_empty() || prefix.contains('\n') {
            return None;
        }
        let inner = self.attempt(rest, depth + 1)?;
        Some(format!("{prefix}: {inner}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{format, parse, text};

    fn pt() -> Locale {
        parse("pt-BR").unwrap()
    }

    fn said(key: &str, args: &[(&str, &str)]) -> String {
        let args: Vec<(&str, Arg<'_>)> = args
            .iter()
            .map(|(name, value)| (*name, Arg::from(*value)))
            .collect();
        format(pt(), key, &args)
    }

    #[test]
    fn every_entry_translates() {
        let mut entries = Vec::new();
        collect(
            SHIPPED
                .info(Locale::default())
                .messages
                .child("errors")
                .unwrap(),
            "errors",
            &mut entries,
        );
        for (key, english) in entries {
            let (parts, _) = split(english);
            let mut sample = parts[0].to_string();
            for part in &parts[1..] {
                sample.push_str("x1");
                sample.push_str(part);
            }
            let open = english.starts_with('{');
            if !open {
                let (_, names) = split(english);
                let args: Vec<(&str, &str)> = names.iter().map(|name| (*name, "x1")).collect();
                assert_eq!(localize_error(pt(), &sample), said(&key, &args), "{key}");
            }
        }
    }

    #[test]
    fn matches_templates_and_wrapped_errors() {
        let empty = text(pt(), "errors.common.promptEmpty");
        let http = said("errors.common.http", &[("detail", empty)]);
        assert_eq!(
            localize_error(pt(), " generation stopped "),
            text(pt(), "errors.common.stopped")
        );
        assert_eq!(localize_error(pt(), "http error: prompt is empty"), http);
        assert_eq!(
            localize_error(pt(), "io error: odd"),
            said("errors.common.io", &[("detail", "odd")])
        );
        assert_eq!(localize_error(pt(), "Error: prompt is empty"), empty);
        assert_eq!(
            localize_error(pt(), "Odd; prompt is empty"),
            format!("Odd; {empty}")
        );
        assert_eq!(
            localize_error(pt(), "Laptop: prompt is empty"),
            format!("Laptop: {empty}")
        );
        assert_eq!(
            localize_error(pt(), "Laptop: org/model is private"),
            format!(
                "Laptop: {}",
                said("errors.downloads.private", &[("repo", "org/model")])
            )
        );
        let name = said("errors.common.fileTooLarge", &[("name", "a: b")]);
        assert_eq!(localize_error(pt(), "a: b is too large"), name);
        for kept in [
            "",
            "  ",
            "unheard of",
            "Laptop: unheard of",
            ": prompt is empty",
            "A\nB: prompt is empty",
            "Error: odd",
            "Image generation refused (x)",
        ] {
            assert_eq!(localize_error(pt(), kept), kept);
        }
        assert_eq!(
            localize_error(Locale::default(), "prompt is empty"),
            "prompt is empty"
        );
        let deep = format!("{}prompt is empty", "Laptop: ".repeat(8));
        assert_eq!(localize_error(pt(), &deep), deep);
    }

    #[test]
    fn splits_only_real_placeholders() {
        assert_eq!(
            split("a {} {b} {c d} {e"),
            (vec!["a {} ", " {c d} {e"], vec!["b"])
        );
        let (parts, names) = split("[{a}{b}]");
        let template = Template {
            key: String::new(),
            parts,
            names,
            weight: 2,
            open: false,
        };
        assert_eq!(template.captures("[xyz]"), Some(vec!["x", "yz"]));
        assert_eq!(template.captures("[x]"), None);
        assert_eq!(template.captures("(xyz)"), None);
        assert_eq!(template.captures("[xyz)"), None);
    }
}
