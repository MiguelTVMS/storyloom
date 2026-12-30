//! Shared locale catalogs from `ui/locales`, embedded at build time.

use std::borrow::Cow;
use std::fmt;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/i18n.rs"));
include!(concat!(env!("OUT_DIR"), "/help.rs"));

#[path = "i18n_errors.rs"]
mod errors;
pub use errors::localize_error;

type Pages<'a> = &'a [(&'a str, &'a str)];

/// Each topic in `index`, taking the `fallback` page for a topic that is missing or empty there.
fn pages_with_fallback<'a>(
    topics: &[&'a str],
    tables: &[Pages<'a>],
    index: usize,
    fallback: usize,
) -> Vec<(&'a str, &'a str)> {
    let find = |table: usize, topic: &str| {
        tables
            .get(table)?
            .iter()
            .find(|(id, page)| *id == topic && filled(page))
            .map(|(_, page)| *page)
    };
    topics
        .iter()
        .filter_map(|topic| {
            find(index, topic)
                .or_else(|| find(fallback, topic))
                .map(|page| (*topic, page))
        })
        .collect()
}

/// The Help pages of a locale from `ui/help`, with English for any page it lacks.
pub fn help_pages(locale: Locale) -> Pages<'static> {
    static RESOLVED: OnceLock<Vec<Vec<(&'static str, &'static str)>>> = OnceLock::new();
    let resolved = RESOLVED.get_or_init(|| {
        (0..HELP.len())
            .map(|index| pages_with_fallback(HELP_TOPICS, &HELP, index, SHIPPED.default))
            .collect()
    });
    &resolved[locale.0]
}

pub(crate) struct Catalog<'a> {
    default: usize,
    locales: &'a [LocaleInfo<'a>],
}

pub(crate) struct LocaleInfo<'a> {
    id: &'a str,
    name: &'a str,
    aliases: &'a [&'a str],
    messages: Node<'a>,
}

// The build script only emits the variants present in the registered catalogs.
#[allow(dead_code)]
pub(crate) enum Node<'a> {
    Text(&'a str),
    List(&'a [Node<'a>]),
    Group(&'a [(&'a str, Node<'a>)]),
    Plural {
        count: &'a str,
        forms: &'a [(&'a str, &'a str)],
    },
}

/// One of the locales listed in `ui/locales/locales.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Locale(usize);

impl Default for Locale {
    fn default() -> Self {
        SHIPPED.default_locale()
    }
}

impl Locale {
    pub fn all() -> impl ExactSizeIterator<Item = Locale> {
        (0..SHIPPED.locales.len()).map(Locale)
    }

    pub fn id(self) -> &'static str {
        SHIPPED.info(self).id
    }

    pub fn name(self) -> &'static str {
        SHIPPED.info(self).name
    }

    pub fn aliases(self) -> &'static [&'static str] {
        SHIPPED.info(self).aliases
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// Matches a locale id or one of its aliases.
pub fn parse(value: &str) -> Option<Locale> {
    SHIPPED.parse(value)
}

/// Matches a language tag by id, alias, or primary language.
pub fn recognize(value: &str) -> Option<Locale> {
    SHIPPED.os_locale(value)
}

/// The ids of every shipped locale, in manifest order.
pub fn ids() -> Vec<&'static str> {
    Locale::all().map(Locale::id).collect()
}

/// A manual choice wins, then the OS language, then the default locale.
pub fn resolve(stored: &str, os_language: &str) -> Locale {
    SHIPPED.resolve(stored, os_language)
}

/// Looks up `namespace.path.to.key`, falling back to English and then to the key.
/// A plural entry gives its `other` form.
pub fn text(locale: Locale, key: &str) -> &str {
    SHIPPED.text(locale, key)
}

/// Fills the `{placeholder}`s of a catalog message in one pass.
pub fn format(locale: Locale, key: &str, args: &[(&str, Arg<'_>)]) -> String {
    SHIPPED.format(locale, key, args)
}

/// A value inserted into a `{placeholder}`.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg<'a> {
    Text(Cow<'a, str>),
    Number(f64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(value: &'a str) -> Self {
        Arg::Text(Cow::Borrowed(value))
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(value: &'a String) -> Self {
        Arg::Text(Cow::Borrowed(value))
    }
}

impl From<String> for Arg<'_> {
    fn from(value: String) -> Self {
        Arg::Text(Cow::Owned(value))
    }
}

macro_rules! number_args {
    ($($kind:ty),*) => {$(
        impl From<$kind> for Arg<'_> {
            fn from(value: $kind) -> Self {
                Arg::Number(value as f64)
            }
        }
    )*};
}

number_args!(i32, i64, u32, u64, usize, f64);

impl Arg<'_> {
    fn count(&self) -> Option<f64> {
        let value = match self {
            Arg::Number(value) => *value,
            Arg::Text(text) if is_decimal(text) => text.parse().ok()?,
            Arg::Text(_) => return None,
        };
        value.is_finite().then_some(value)
    }

    fn plain(&self) -> Cow<'_, str> {
        match self {
            Arg::Text(text) => Cow::Borrowed(text),
            Arg::Number(value) if *value == 0.0 => Cow::Borrowed("0"),
            Arg::Number(value) => Cow::Owned(value.to_string()),
        }
    }
}

fn is_decimal(text: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let body = text.strip_prefix('-').unwrap_or(text);
    match body.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(body),
    }
}

fn normalize(value: &str) -> String {
    value.trim().replace('_', "-").to_lowercase()
}

fn primary(tag: &str) -> &str {
    tag.split('-').next().unwrap_or_default()
}

fn filled(text: &str) -> bool {
    !text.trim().is_empty()
}

fn form<'a>(forms: &[(&'a str, &'a str)], category: &str) -> Option<&'a str> {
    forms
        .iter()
        .find(|(name, text)| *name == category && filled(text))
        .map(|(_, text)| *text)
}

impl<'a> Node<'a> {
    fn child(&self, key: &str) -> Option<&'a Node<'a>> {
        match self {
            Node::Group(entries) => entries
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, node)| node),
            Node::List(items) if !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()) => {
                items.get(key.parse::<usize>().ok()?)
            }
            _ => None,
        }
    }

    fn same_shape(&self, other: &Node<'a>) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// Finds the deepest entry for `path` in `source`, carrying `translated` along while the shapes agree.
fn walk<'a>(
    source: &'a Node<'a>,
    translated: Option<&'a Node<'a>>,
    path: &str,
) -> Option<(&'a Node<'a>, Option<&'a Node<'a>>)> {
    let translated = translated.filter(|node| node.same_shape(source));
    let step = |key: &str| {
        source
            .child(key)
            .map(|next| (next, translated.and_then(|node| node.child(key))))
    };
    if let Some((next, other)) = step(path) {
        return Some((next, other.filter(|node| node.same_shape(next))));
    }
    if matches!(source, Node::List(_)) {
        let (head, rest) = path.split_once('.')?;
        let (next, other) = step(head)?;
        return walk(next, other, rest);
    }
    path.match_indices('.').find_map(|(at, _)| {
        let (next, other) = step(&path[..at])?;
        walk(next, other, &path[at + 1..])
    })
}

/// Rounded to three decimals, the way `Intl.NumberFormat` rounds by default.
struct Decimal {
    negative: bool,
    whole: String,
    fraction: String,
}

fn decimal(value: f64) -> Decimal {
    let text = value.abs().to_string();
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let round_up = fraction
        .as_bytes()
        .get(3)
        .is_some_and(|digit| *digit >= b'5');
    let mut digits: Vec<u8> = whole.bytes().collect();
    digits.extend(fraction.bytes().chain(std::iter::repeat(b'0')).take(3));
    if round_up {
        let mut index = digits.len();
        loop {
            if index == 0 {
                digits.insert(0, b'1');
                break;
            }
            index -= 1;
            if digits[index] == b'9' {
                digits[index] = b'0';
            } else {
                digits[index] += 1;
                break;
            }
        }
    }
    let split = digits.len() - 3;
    Decimal {
        negative: value.is_sign_negative(),
        whole: String::from_utf8_lossy(&digits[..split]).into_owned(),
        fraction: String::from_utf8_lossy(&digits[split..])
            .trim_end_matches('0')
            .to_string(),
    }
}

fn portuguese(locale: &str) -> bool {
    primary(&normalize(locale)) == "pt"
}

/// CLDR cardinal rules matching the browser's `Intl.PluralRules` for each shipped locale.
fn plural_category(locale: &str, number: &Decimal) -> &'static str {
    let integer = number.fraction.is_empty();
    if portuguese(locale) {
        if number.whole == "0" || number.whole == "1" {
            "one"
        } else if integer && number.whole.ends_with("000000") {
            "many"
        } else {
            "other"
        }
    } else if integer && number.whole == "1" {
        "one"
    } else {
        "other"
    }
}

fn grouped(locale: &str, number: &Decimal) -> String {
    let (group, point) = if portuguese(locale) {
        ('.', ',')
    } else {
        (',', '.')
    };
    let mut out = String::new();
    if number.negative {
        out.push('-');
    }
    for (index, digit) in number.whole.chars().enumerate() {
        if index > 0 && (number.whole.len() - index) % 3 == 0 {
            out.push(group);
        }
        out.push(digit);
    }
    if !number.fraction.is_empty() {
        out.push(point);
        out.push_str(&number.fraction);
    }
    out
}

fn interpolate(template: &str, args: &[(&str, Arg<'_>)], counted: Option<(&str, &str)>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let length = after
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        if length == 0 || after.as_bytes().get(length) != Some(&b'}') {
            out.push('{');
            rest = after;
            continue;
        }
        let name = &after[..length];
        let close = open + 1 + length + 1;
        match counted {
            Some((key, value)) if key == name => out.push_str(value),
            _ => match args.iter().find(|(key, _)| *key == name) {
                Some((_, value)) => out.push_str(&value.plain()),
                None => out.push_str(&rest[open..close]),
            },
        }
        rest = &rest[close..];
    }
    out.push_str(rest);
    out
}

impl<'a> Catalog<'a> {
    fn locale_index(&self, locale: Locale) -> usize {
        if locale.0 < self.locales.len() {
            locale.0
        } else {
            self.default
        }
    }

    fn info(&self, locale: Locale) -> &'a LocaleInfo<'a> {
        &self.locales[self.locale_index(locale)]
    }

    fn default_locale(&self) -> Locale {
        Locale(self.default)
    }

    fn parse(&self, value: &str) -> Option<Locale> {
        let wanted = normalize(value);
        if wanted.is_empty() {
            return None;
        }
        self.locales
            .iter()
            .position(|info| {
                normalize(info.id) == wanted
                    || info.aliases.iter().any(|alias| normalize(alias) == wanted)
            })
            .map(Locale)
    }

    fn os_locale(&self, value: &str) -> Option<Locale> {
        let tag = normalize(value.split(['.', '@']).next().unwrap_or_default());
        let language = primary(&tag);
        self.parse(&tag)
            .or_else(|| self.parse(language))
            .or_else(|| {
                self.locales
                    .iter()
                    .position(|info| {
                        !language.is_empty() && primary(&normalize(info.id)) == language
                    })
                    .map(Locale)
            })
    }

    fn resolve(&self, stored: &str, os_language: &str) -> Locale {
        self.parse(stored)
            .or_else(|| self.os_locale(os_language))
            .unwrap_or_else(|| self.default_locale())
    }

    fn message(&self, locale: Locale, key: &str) -> Option<Message<'a>> {
        let (namespace, path) = key.split_once('.')?;
        let source = self.info(self.default_locale()).messages.child(namespace)?;
        let translated = self.info(locale).messages.child(namespace);
        let (source, translated) = walk(source, translated, path)?;
        match (source, translated) {
            (Node::Text(_), Some(Node::Text(other))) if filled(other) => Some(Message::Text(other)),
            (Node::Text(base), _) => Some(Message::Text(base)),
            (Node::Plural { count, forms }, other) => {
                let (count, forms) = match other {
                    Some(Node::Plural { count, forms }) if form(forms, "other").is_some() => {
                        (*count, *forms)
                    }
                    _ => (*count, *forms),
                };
                Some(Message::Plural { count, forms })
            }
            _ => None,
        }
    }

    fn text<'k>(&self, locale: Locale, key: &'k str) -> &'k str
    where
        'a: 'k,
    {
        match self.message(locale, key) {
            Some(Message::Text(text)) => text,
            Some(Message::Plural { forms, .. }) => form(forms, "other").unwrap_or(key),
            None => key,
        }
    }

    fn format(&self, locale: Locale, key: &str, args: &[(&str, Arg<'_>)]) -> String {
        match self.message(locale, key) {
            Some(Message::Text(text)) => interpolate(text, args, None),
            Some(Message::Plural { count, forms }) => {
                let language = self.info(locale).id;
                let number = args
                    .iter()
                    .find(|(name, _)| *name == count)
                    .and_then(|(_, value)| value.count())
                    .map(decimal);
                let category = number
                    .as_ref()
                    .map_or("other", |number| plural_category(language, number));
                let template = form(forms, category)
                    .or_else(|| form(forms, "other"))
                    .unwrap_or(key);
                let shown = number.as_ref().map(|number| grouped(language, number));
                interpolate(template, args, shown.as_deref().map(|shown| (count, shown)))
            }
            None => interpolate(key, args, None),
        }
    }
}

enum Message<'a> {
    Text(&'a str),
    Plural {
        count: &'a str,
        forms: &'a [(&'a str, &'a str)],
    },
}

#[cfg(test)]
#[path = "../i18n_catalog.rs"]
mod i18n_catalog;

#[cfg(test)]
#[path = "i18n_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../i18n_validate.rs"]
mod i18n_validate;
