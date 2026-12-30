//! Picks a short plain-text summary from a model README.

const SOFT_LIMIT: usize = 150;
const HARD_LIMIT: usize = 280;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Body,
    Quote,
    Html,
    List,
}

struct Block {
    kind: Kind,
    section: usize,
    quote: usize,
    text: String,
    links: usize,
    linked: usize,
}

struct Plain {
    text: String,
    links: usize,
    linked: usize,
}

pub(crate) fn model_summary(readme: &str) -> Option<String> {
    let blocks = blocks(&visible_readme(readme));
    let usable: Vec<&Block> = blocks
        .iter()
        .filter(|block| is_summary(block))
        .filter(|block| {
            block.kind != Kind::Quote
                || !blocks.iter().any(|other| {
                    other.kind == Kind::Quote && other.quote == block.quote && is_notice(other)
                })
        })
        .collect();
    let chosen = pick(&usable)?;
    Some(shorten(&chosen.text))
}

fn pick<'a>(usable: &[&'a Block]) -> Option<&'a Block> {
    let main = usable
        .iter()
        .find(|block| matches!(block.kind, Kind::Body | Kind::Quote));
    if let Some(first) = main {
        if first.kind == Kind::Quote {
            // A side note yields to the prose in the same section.
            if let Some(body) = usable
                .iter()
                .find(|block| block.kind == Kind::Body && block.section == first.section)
            {
                return Some(*body);
            }
        }
        return Some(*first);
    }
    [Kind::Html, Kind::List]
        .into_iter()
        .find_map(|kind| usable.iter().find(|block| block.kind == kind).copied())
}

fn without_front_matter(readme: &str) -> &str {
    let readme = readme.trim_start_matches('\u{feff}').trim_start();
    let Some(rest) = readme.strip_prefix("---") else {
        return readme;
    };
    let mut offset = 0;
    for (index, line) in rest.split_inclusive('\n').enumerate() {
        offset += line.len();
        if index == 0 && !line.trim().is_empty() {
            return readme;
        }
        if index > 0 && line.trim() == "---" {
            return &rest[offset..];
        }
    }
    readme
}

/// Drops front matter, code blocks, comments and the parts of HTML that are not prose.
fn visible_readme(readme: &str) -> String {
    let mut text = String::new();
    let mut fence: Option<&str> = None;
    for line in without_front_matter(readme).lines() {
        let marker = ["```", "~~~"].into_iter().find(|m| {
            line.trim_start()
                .strip_prefix(m)
                .is_some_and(|rest| !rest.contains(m))
        });
        match (fence, marker) {
            (Some(open), Some(close)) if open == close => {
                fence = None;
                text.push('\n');
            }
            (Some(_), _) => {}
            (None, Some(open)) => fence = Some(open),
            (None, None) => {
                text.push_str(line);
                text.push('\n');
            }
        }
    }

    let lower = text.to_ascii_lowercase();
    let mut out = String::new();
    let mut at = 0;
    while let Some(found) = text[at..].find('<') {
        let start = at + found;
        out.push_str(&text[at..start]);
        let rest = &lower[start..];
        if rest.starts_with("<!--") {
            at = rest.find("-->").map_or(text.len(), |end| start + end + 3);
            continue;
        }
        let hidden = [
            "style", "script", "table", "svg", "pre", "video", "audio", "h1", "h2", "h3", "h4",
            "h5", "h6",
        ]
        .into_iter()
        .find(|tag| opens_tag(rest, tag));
        if let Some(tag) = hidden {
            let close = format!("</{tag}>");
            if let Some(end) = rest.find(&close) {
                at = start + end + close.len();
                out.push_str(if tag.len() == 2 { "\n#\n" } else { "\n\n" });
                continue;
            }
        }
        match tag_end(&text[start..]) {
            Some(end) => {
                let tag = text[start..start + end].replace('\n', " ");
                out.push_str(&tag);
                at = start + end;
            }
            None => {
                out.push('<');
                at = start + 1;
            }
        }
    }
    out.push_str(&text[at..]);
    out
}

fn opens_tag(rest: &str, tag: &str) -> bool {
    rest[1..]
        .strip_prefix(tag)
        .and_then(|after| after.chars().next())
        .is_some_and(|next| next == '>' || next.is_whitespace())
}

fn tag_end(text: &str) -> Option<usize> {
    let next = text[1..].chars().next()?;
    if !(next.is_ascii_alphabetic() || next == '/') {
        return None;
    }
    let end = text.find('>')?;
    let inside = &text[1..end];
    if inside.contains('<') || inside.contains("\n\n") {
        return None;
    }
    Some(end + 1)
}

fn is_rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|ch| !ch.is_whitespace()).collect();
    marks.len() >= 3
        && ['-', '*', '_', '=']
            .iter()
            .any(|mark| marks.iter().all(|ch| ch == mark))
}

fn list_item(line: &str) -> Option<&str> {
    for mark in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return Some(rest.trim_start());
        }
    }
    let digits = line.find(|ch: char| !ch.is_ascii_digit())?;
    if digits == 0 {
        return None;
    }
    let rest = line[digits..]
        .strip_prefix(". ")
        .or_else(|| line[digits..].strip_prefix(") "))?;
    Some(rest.trim_start())
}

/// `**Model creator**: ...` and similar key-value rows.
fn is_field(line: &str) -> bool {
    if let Some(rest) = line.strip_prefix("**") {
        if let Some(end) = rest.find("**") {
            let label = &rest[..end];
            let after = rest[end + 2..].trim_start();
            if label.split_whitespace().count() <= 4
                && (label.ends_with(':') || after.starts_with(':'))
            {
                return true;
            }
        }
    }
    if let Some((label, value)) = line.split_once(':') {
        let value = value.trim_start();
        let short = !label.is_empty()
            && label.split_whitespace().count() <= 4
            && !label.contains(['[', '.', ',']);
        if short && (value.is_empty() || value.starts_with('[') || value.starts_with("http")) {
            return true;
        }
    }
    false
}

struct Builder {
    blocks: Vec<Block>,
    raw: String,
    kind: Kind,
    section: usize,
    quote: usize,
}

impl Builder {
    fn flush(&mut self) {
        if self.raw.is_empty() {
            return;
        }
        let plain = clean_markdown(&std::mem::take(&mut self.raw));
        self.blocks.push(Block {
            kind: self.kind,
            section: self.section,
            quote: self.quote,
            text: plain.text,
            links: plain.links,
            linked: plain.linked,
        });
    }

    fn add(&mut self, kind: Kind, line: &str) {
        if self.kind != kind {
            self.flush();
            self.kind = kind;
        }
        if !self.raw.is_empty() {
            self.raw.push(' ');
        }
        self.raw.push_str(line);
    }
}

fn blocks(text: &str) -> Vec<Block> {
    let mut builder = Builder {
        blocks: Vec::new(),
        raw: String::new(),
        kind: Kind::Body,
        section: 0,
        quote: 0,
    };
    let mut in_quote = false;
    let mut warning = false;
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    for (index, line) in lines.iter().copied().enumerate() {
        let quoted = line.starts_with('>');
        if quoted != in_quote {
            builder.flush();
        }
        if quoted && !in_quote {
            builder.quote += 1;
            warning = false;
        }
        in_quote = quoted;
        let line = if quoted {
            line.trim_start_matches(['>', ' ', '\t'])
        } else {
            line
        };
        if quoted && line.starts_with("[!") {
            builder.flush();
            warning |= ["[!WARNING]", "[!CAUTION]", "[!DANGER]"]
                .iter()
                .any(|kind| line.to_ascii_uppercase().starts_with(kind));
            continue;
        }
        if quoted && warning {
            continue;
        }
        if line.is_empty() {
            builder.flush();
            continue;
        }
        if line.starts_with('#') || is_rule(line) {
            builder.flush();
            builder.section += 1;
            continue;
        }
        if lines
            .get(index + 1)
            .is_some_and(|next| is_rule(next) && next.starts_with('='))
        {
            builder.flush();
            continue;
        }
        if line.starts_with('|') || is_field(line) || is_link_reference(line) {
            builder.flush();
            continue;
        }
        if line.starts_with('<') {
            let lower = line.to_ascii_lowercase();
            // An inline tag inside an open HTML paragraph continues it.
            let continues = builder.kind == Kind::Html
                && !builder.raw.is_empty()
                && ["<em", "<a ", "<b>", "<strong", "<span", "<i>", "<code"]
                    .iter()
                    .any(|tag| lower.starts_with(tag));
            if !continues {
                builder.flush();
            }
            builder.add(Kind::Html, line);
            let opens_paragraph = ["<p>", "<p ", "<li", "<blockquote"]
                .iter()
                .any(|tag| lower.starts_with(tag));
            if lower.contains("</") || !opens_paragraph {
                builder.flush();
            }
            continue;
        }
        if let Some(item) = list_item(line) {
            builder.flush();
            builder.add(Kind::List, item);
            continue;
        }
        let kind = if quoted {
            Kind::Quote
        } else if matches!(builder.kind, Kind::List | Kind::Html) && !builder.raw.is_empty() {
            builder.kind
        } else {
            Kind::Body
        };
        let lower = line.to_ascii_lowercase();
        let breaks = ["<br>", "<br/>", "<br />"]
            .iter()
            .any(|br| lower.ends_with(br));
        builder.add(kind, line);
        if breaks {
            builder.flush();
        }
    }
    builder.flush();
    builder.blocks
}

fn is_link_reference(line: &str) -> bool {
    line.starts_with('[')
        && line
            .find("]:")
            .is_some_and(|end| !line[1..end].contains(']'))
}

const NOTICES: [&str; 19] = [
    "download the latest",
    "latest files",
    "latest version is",
    "original model repo",
    "highlights program",
    "discord",
    "click here",
    "read our",
    "read the guide",
    "thank you",
    "thank-you",
    "thanks to",
    "special thanks",
    "join us",
    "join our",
    "buy me a coffee",
    "support our",
    "try it here",
    "source code is available",
];

const ASIDES: [&str; 22] = [
    "notice:",
    "warning:",
    "disclaimer",
    "welcome to",
    "built with",
    "install ",
    "see ",
    "read ",
    "click ",
    "download ",
    "check out",
    "for more",
    "you can also",
    "please ",
    "run via",
    "also available",
    "available at",
    "follow ",
    "visit ",
    "note:",
    "update:",
    "new:",
];

fn is_notice(block: &Block) -> bool {
    if block.text.to_lowercase().contains("companion repo") {
        return true;
    }
    let lower = shorten(&block.text).to_lowercase();
    if NOTICES.iter().any(|notice| lower.contains(notice)) {
        return true;
    }
    if block.links == 0 {
        return false;
    }
    let length = block.text.chars().count();
    let bar = [" · ", " | ", " • ", " / ", " — "]
        .iter()
        .any(|sep| block.text.contains(sep));
    block.linked * 2 >= length || (bar && block.links >= 2)
}

fn is_summary(block: &Block) -> bool {
    let text = block.text.as_str();
    let lower = text.to_lowercase();
    let length = text.chars().count();
    // Languages written without spaces need a length check alone.
    let unspaced = text
        .chars()
        .any(|ch| ch as u32 >= 0x0E00 && ch.is_alphabetic());
    if length <= 12 || (!unspaced && text.split_whitespace().count() < 3) {
        return false;
    }
    if is_notice(block) || ASIDES.iter().any(|aside| lower.starts_with(aside)) {
        return false;
    }
    // Styled headings are often written as short HTML paragraphs.
    if block.kind == Kind::Html && sentence_ends(text).is_empty() {
        return false;
    }
    if text.contains(['{', '}']) && text.contains(':') && text.contains(';') {
        return false;
    }
    if text.contains(" · ") || text.contains(" | ") {
        return false;
    }
    if text.ends_with(':') && sentence_ends(text).is_empty() {
        return false;
    }
    text.chars().filter(|ch| ch.is_alphabetic()).count() * 2 > length
}

fn clean_markdown(text: &str) -> Plain {
    let mut plain = Plain {
        text: String::new(),
        links: 0,
        linked: 0,
    };
    let chars: Vec<char> = text.chars().collect();
    inline(&chars, &mut plain);
    plain.text = tidy(&plain.text);
    plain
}

fn find_close(chars: &[char], open: usize, left: char, right: char) -> Option<usize> {
    let mut depth = 0;
    for (index, ch) in chars.iter().enumerate().skip(open) {
        if *ch == left {
            depth += 1;
        } else if *ch == right {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// Returns the end of the link target after `]` when there is one.
fn link_target(chars: &[char], close: usize) -> Option<usize> {
    match chars.get(close + 1) {
        Some('(') => find_close(chars, close + 1, '(', ')'),
        Some('[') => find_close(chars, close + 1, '[', ']'),
        _ => None,
    }
}

fn inline(chars: &[char], plain: &mut Plain) {
    let mut i = 0;
    let word = |index: Option<usize>| {
        index
            .and_then(|index| chars.get(index))
            .is_some_and(|ch| ch.is_alphanumeric())
    };
    while i < chars.len() {
        let ch = chars[i];
        match ch {
            '\\' if chars
                .get(i + 1)
                .is_some_and(|next| next.is_ascii_punctuation()) =>
            {
                plain.text.push(chars[i + 1]);
                i += 2;
                continue;
            }
            '`' => {
                let ticks = chars[i..].iter().take_while(|c| **c == '`').count();
                let start = i + ticks;
                let end = (start..chars.len()).find(|&at| chars[at] == '`');
                if let Some(end) = end {
                    plain.text.extend(&chars[start..end]);
                    i = end;
                    while chars.get(i) == Some(&'`') {
                        i += 1;
                    }
                    continue;
                }
            }
            '!' if chars.get(i + 1) == Some(&'[') => {
                if let Some(end) =
                    find_close(chars, i + 1, '[', ']').and_then(|close| link_target(chars, close))
                {
                    i = end + 1;
                    continue;
                }
            }
            '[' => {
                if let Some(close) = find_close(chars, i, '[', ']') {
                    let label = &chars[i + 1..close];
                    if let Some(end) = link_target(chars, close) {
                        let before = plain.text.chars().count();
                        inline(label, plain);
                        let added = plain.text.chars().count() - before;
                        if added > 0 {
                            plain.links += 1;
                            plain.linked += added;
                        }
                        i = end + 1;
                        continue;
                    }
                    if label.first() != Some(&'^') {
                        inline(label, plain);
                    }
                    i = close + 1;
                    continue;
                }
            }
            '<' => {
                let rest: String = chars[i..].iter().take_while(|c| **c != '>').collect();
                let full = format!("{rest}>");
                if chars.len() > i + rest.chars().count() && tag_end(&full).is_some() {
                    let tag = full.to_ascii_lowercase();
                    let name: String = tag[1..]
                        .trim_start_matches('/')
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric())
                        .collect();
                    if name == "a" && !tag.starts_with("</") {
                        plain.links += 1;
                    }
                    if matches!(
                        name.as_str(),
                        "br" | "p" | "div" | "li" | "tr" | "td" | "img"
                    ) {
                        plain.text.push(' ');
                    }
                    i += full.chars().count();
                    continue;
                }
                plain.text.push(ch);
            }
            '&' => {
                let window: String = chars[i..].iter().take(10).collect();
                if let Some((decoded, used)) = entity(&window) {
                    plain.text.push(decoded);
                    i += used;
                    continue;
                }
                plain.text.push(ch);
            }
            '*' | '~'
                if ch == '*'
                    || chars.get(i + 1) == Some(&'~')
                    || (i > 0 && chars[i - 1] == '~') => {}
            '_' if !(word(i.checked_sub(1)) && word(Some(i + 1))) => {}
            _ => plain.text.push(ch),
        }
        i += 1;
    }
}

fn entity(window: &str) -> Option<(char, usize)> {
    let end = window.find(';')?;
    let name = &window[1..end];
    let decoded = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "mdash" => '—',
        "ndash" => '–',
        "middot" => '·',
        "hellip" => '…',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    };
    Some((decoded, window[..=end].chars().count()))
}

fn is_url(word: &str) -> bool {
    let word = word.trim_start_matches(['(', '<']);
    word.starts_with("http://") || word.starts_with("https://") || word.starts_with("www.")
}

fn tidy(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if is_url(word) {
            if word.starts_with('(') && word.contains(')') {
                let tail = word.rsplit(')').next().unwrap_or("");
                if let Some(last) = out.last_mut() {
                    last.push_str(tail);
                }
                continue;
            }
            if let Some(paren) = out.iter().rposition(|w| w.starts_with('(')) {
                if word.contains(')')
                    && !out[paren..].iter().any(|w| w.contains(')'))
                    && out.len() - paren <= 4
                {
                    let tail = word.rsplit(')').next().unwrap_or("");
                    out.truncate(paren);
                    if let Some(last) = out.last_mut() {
                        last.push_str(tail);
                    }
                    continue;
                }
            }
            out.push(url_name(word));
            continue;
        }
        out.push(word.to_string());
    }
    out.join(" ")
}

/// Names the page a bare address points to, so the sentence around it still reads.
fn url_name(word: &str) -> String {
    let address = word.trim_end_matches(['.', ',', ';', ')']);
    let tail = &word[address.len()..];
    let path = address.split("://").last().unwrap_or(address);
    let path = path
        .split(['?', '#'])
        .next()
        .unwrap_or(path)
        .trim_end_matches('/');
    let parts: Vec<&str> = path.split('/').collect();
    let name = if parts[0] == "huggingface.co" && parts.len() >= 3 {
        format!("{}/{}", parts[1], parts[2])
    } else {
        parts[parts.len() - 1].to_string()
    };
    format!("{name}{tail}")
}

const ABBREVIATIONS: [&str; 12] = [
    "e.g", "i.e", "etc", "vs", "approx", "incl", "fig", "no", "v", "dr", "mr", "st",
];

/// Byte offsets just after each sentence end.
fn sentence_ends(text: &str) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if matches!(ch, '。' | '！' | '？') {
            ends.push(index + ch.len_utf8());
            continue;
        }
        if !matches!(ch, '.' | '!' | '?') {
            continue;
        }
        let mut end = index + 1;
        while let Some((at, next)) = chars.peek().copied() {
            if matches!(next, '"' | '\'' | ')' | '”' | '’' | '.' | '!' | '?') {
                end = at + next.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        if end < text.len() && !text[end..].starts_with(' ') {
            continue;
        }
        let before = text[..index]
            .rsplit([' ', '('])
            .next()
            .unwrap_or("")
            .to_lowercase();
        if ch == '.'
            && (ABBREVIATIONS.contains(&before.as_str())
                || (before.len() == 1 && before.chars().all(char::is_alphabetic)))
        {
            continue;
        }
        ends.push(end);
    }
    ends
}

fn shorten(text: &str) -> String {
    let count = |end: usize| text[..end].chars().count();
    let ends = sentence_ends(text);
    let mut chosen = None;
    for end in ends.iter().copied() {
        if chosen.is_some() && count(end) > SOFT_LIMIT {
            break;
        }
        chosen = Some(end);
        if count(end) >= 60 {
            break;
        }
    }
    if let Some(end) = chosen {
        if count(end) <= HARD_LIMIT {
            return text[..end].to_string();
        }
    } else if text.chars().count() <= HARD_LIMIT {
        return text.to_string();
    }
    let limit = text
        .char_indices()
        .nth(SOFT_LIMIT)
        .map_or(text.len(), |(index, _)| index);
    let head = &text[..limit];
    let open = head
        .rfind('(')
        .filter(|&at| at > 40 && !head[at..].contains(')'));
    let cut = open.or_else(|| head.rfind(' ')).unwrap_or(limit);
    format!("{}…", head[..cut].trim_end_matches([',', ';', ':', ' ']))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_text(text: &str) -> String {
        clean_markdown(text).text
    }

    #[test]
    fn skips_companion_repository_notes() {
        let readme = "---\nlicense: other\n---\n\n# Omni\n\n> **Omni v0.2** · [Download the latest files](https://x.test/a) · [Companion repository](https://x.test/b)\n>\n> The original v0.1 release remains available at the repository root.\n\n[![Try the Playground](https://img.test/a.svg)](https://x.test/play)\n\n> **A special thank-you to [Lab](https://x.test).** Training models requires significant resources.\n\n> A note about the fonts used in these files today.\n\n**Quantized builds at adapter weight 1.0, for text-to-image generation and image editing.**\n\nThis repository ships weights.";
        assert_eq!(
            model_summary(readme).as_deref(),
            Some("Quantized builds at adapter weight 1.0, for text-to-image generation and image editing.")
        );
    }

    #[test]
    fn keeps_a_quoted_introduction_without_its_markers() {
        let readme = "> [!NOTE]\n> This is a GGUF quantized version of [Z-Image-Turbo](https://x.test/z).\n\n### Samples\n\nWelcome to the official repository for the project!";
        assert_eq!(
            model_summary(readme).as_deref(),
            Some("This is a GGUF quantized version of Z-Image-Turbo.")
        );
    }

    #[test]
    fn joins_wrapped_lines_and_skips_page_furniture() {
        let readme = "# Title\n<!-- hidden comment -->\n<style>.a{color:red;}</style>\n<img\n src=\"a.png\">\n<h1>Header</h1>\nRead our [Guide](https://x.test)\n\n**Model creator**: [Team](https://x.test)<br>\n\nOriginal model repository: https://x.test/m\n\n| a | b |\n[ref]: https://x.test\n\n```bash\nthis is a long line of code\n```\n\nPlace the files in the following folders:\n\n[Quick start](#a) · [Download](#b)\n\nGGUF files of [Team/Model](https://x.test),\nwith its refusals removed.";
        assert_eq!(
            model_summary(readme).as_deref(),
            Some("GGUF files of Team/Model, with its refusals removed.")
        );
    }

    #[test]
    fn falls_back_to_html_and_list_items() {
        assert_eq!(
            model_summary("<p>An open model for local chatting.</p>").as_deref(),
            Some("An open model for local chatting.")
        );
        assert_eq!(
            model_summary("<div>\n- Built for running on small\nmachines at home.").as_deref(),
            Some("Built for running on small machines at home.")
        );
        assert_eq!(
            model_summary("1. A numbered item about the model.").as_deref(),
            Some("A numbered item about the model.")
        );
        assert_eq!(model_summary("# Only a title\n---\nshort"), None);
        assert_eq!(
            model_summary("--- broken\n\nA model card without any front matter.").as_deref(),
            Some("A model card without any front matter.")
        );
    }

    #[test]
    fn ignores_code_like_and_divider_text() {
        assert_eq!(
            model_summary(
                ".aq{position:relative; margin:0}\n\nname · other words here\n\n12 34 56 78 90 aa"
            ),
            None
        );
        assert_eq!(model_summary("Heading text here\n====="), None);
        assert_eq!(
            model_summary("Model: something that describes the whole model.").as_deref(),
            Some("Model: something that describes the whole model.")
        );
        assert_eq!(
            model_summary("---\nunclosed front matter line here").as_deref(),
            Some("unclosed front matter line here")
        );
    }

    #[test]
    fn shortens_at_sentence_ends() {
        let long = format!(
            "First sentence is here. {}",
            "Second ".repeat(1) + &"word ".repeat(40) + "end."
        );
        assert_eq!(shorten(&long), "First sentence is here.");
        assert_eq!(
            shorten("Tiny one. Another bit follows."),
            "Tiny one. Another bit follows."
        );
        let huge = format!("{} end.", "word ".repeat(80));
        let cut = shorten(&huge);
        assert!(cut.ends_with('…') && cut.chars().count() <= SOFT_LIMIT + 1);
        assert!(shorten(&"x".repeat(400)).ends_with('…'));
        assert_eq!(shorten("No ending punctuation"), "No ending punctuation");
        assert_eq!(sentence_ends("See v0.2 and e.g. this. Done!"), vec![23, 29]);
        assert_eq!(sentence_ends("モデルです。").len(), 1);
    }

    #[test]
    fn renders_inline_markdown_as_plain_text() {
        assert_eq!(
            plain_text("See [LM Studio](https://lmstudio.ai) models."),
            "See LM Studio models."
        );
        assert_eq!(
            plain_text("Using <a href=\"https://example.test\">weights</a>."),
            "Using weights."
        );
        assert_eq!(
            plain_text(
                "_Italic_ **bold** ~~gone~~ `Q4_K_M*` snake_case [ref][1] [draft] x\\*y[^1]"
            ),
            "Italic bold gone Q4_K_M* snake_case ref draft x*y"
        );
        assert_eq!(
            plain_text("A&amp;B &#65;&#x42; &bogus; 1 < 2 ~3 ![i](j) `open"),
            "A&B AB &bogus; 1 < 2 ~3 open"
        );
        assert_eq!(
            plain_text("&lt;&gt;&quot;&apos;&nbsp;&mdash;&ndash;&middot;&hellip;"),
            "<>\"' —–·…"
        );
        assert_eq!(
            plain_text("Uses a refiner (available here: https://x.test/r) for cleanup."),
            "Uses a refiner for cleanup."
        );
        assert_eq!(
            plain_text("Code is at https://x.test/a. Done"),
            "Code is at a. Done"
        );
        assert_eq!(
            plain_text("Quants of https://huggingface.co/org/model/tree/main"),
            "Quants of org/model"
        );
        assert_eq!(plain_text("Install it (https://x.test/y)."), "Install it.");
        assert!(is_link_reference("[a]: b") && !is_link_reference("[a](b)"));
    }

    #[test]
    fn finds_the_description_after_notices() {
        let readme = "<p><em>LABEL</em></p>\n\n> [!WARNING]\n> This model runs code from its publisher.\n\n`Tiny [dev]` is a small model made for local chatting every day.\nFor more information, please read our [blog post](https://x.test).";
        assert_eq!(
            model_summary(readme).as_deref(),
            Some("Tiny [dev] is a small model made for local chatting every day.")
        );
        assert_eq!(
            model_summary("<table></table><video src=\"a\">\n\n<p>\n<em>An HTML paragraph</em><br>\n\n<p>\nA model written as an HTML paragraph.").as_deref(),
            Some("A model written as an HTML paragraph.")
        );
        assert_eq!(model_summary("<p>Short heading label</p>"), None);
        assert_eq!(
            model_summary(
                "[Only a linked title](https://x.test)\n\nA long line that keeps going:\n"
            ),
            None
        );
        assert_eq!(
            model_summary("2) A numbered step with a parenthesis.").as_deref(),
            Some("A numbered step with a parenthesis.")
        );
        assert_eq!(
            model_summary(
                "Intro\n\nA model card in plain words<br>\n\nSecond paragraph is ignored."
            )
            .as_deref(),
            Some("A model card in plain words")
        );
        let long = format!("{} ({} end.", "word ".repeat(20), "more ".repeat(60));
        assert_eq!(
            shorten(&long),
            format!("{}…", "word ".repeat(20).trim_end())
        );
        assert!(model_summary("这是一个用于本地聊天的中文语言模型。").is_some());
        assert!(plain_text("<span").starts_with('<') && plain_text("a < b").contains('<'));
    }
}
