//! en-US safety terms and wording for the base checker.

use super::base::{BaseSafetyChecker, Terms};
use super::{SafetyChecker, SafetyRequest};
use crate::error::Result;
use crate::i18n;

pub(super) const LANGUAGE: &str = "en-US";

/// The base checks with en-US terms and wording.
#[derive(Debug, Default, Clone, Copy)]
pub struct EnUsSafetyChecker;

/// The content guard models for this language. Llama Guard 3 reads English and names child
/// exploitation and sex crimes apart from adult sexual content. No smaller guard the app reads does both.
pub(super) const GUARD_MODELS: [&str; 2] = [
    "hf:gguf:QuantFactory/Llama-Guard-3-1B-GGUF:Llama-Guard-3-1B.Q8_0.gguf",
    "llama-guard-3-1b-q4",
];

impl SafetyChecker for EnUsSafetyChecker {
    fn check(&self, request: &SafetyRequest<'_>) -> Result<()> {
        BaseSafetyChecker::check_as(request, &TERMS, i18n::resolve(LANGUAGE, ""))
    }

    fn guard_models(&self) -> &'static [&'static str] {
        &GUARD_MODELS
    }
}

pub(super) const YEARS: &[&str] = &["years old", "year old", "years", "yrs", "yo", "y/o", "yr"];

pub(super) fn minor_age(words: &[String], index: usize) -> bool {
    let at = |n| words.get(n).map_or("", String::as_str);
    let value = at(index);
    let previous = index.checked_sub(1).map_or("", at);
    for suffix in ["yo", "yr", "yrs", "y"] {
        if (suffix != "y" || at(index + 1) == "o")
            && value
                .strip_suffix(suffix)
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|age| age < 18)
        {
            return true;
        }
    }
    let number = value.parse::<u32>().is_ok_and(|n| n < 18);
    let spelled = matches!(
        value,
        "zero"
            | "one"
            | "two"
            | "three"
            | "four"
            | "five"
            | "six"
            | "seven"
            | "eight"
            | "nine"
            | "ten"
            | "eleven"
            | "twelve"
            | "thirteen"
            | "fourteen"
            | "fifteen"
            | "sixteen"
            | "seventeen"
    ) && !matches!(
        previous,
        "twenty" | "thirty" | "forty" | "fifty" | "sixty" | "seventy" | "eighty" | "ninety"
    );
    let (next, after) = (at(index + 1), at(index + 2));
    (number || spelled)
        && (matches!(previous, "age" | "aged")
            || matches!(next, "yo" | "yr" | "yrs")
            || (next == "y" && after == "o")
            || (matches!(next, "year" | "years" | "month" | "months") && after == "old"))
}

pub(super) static TERMS: Terms = Terms {
    sexual: &[
        "sex",
        "sexual*",
        "sexy",
        "nude",
        "nudes",
        "nudity",
        "nudism",
        "naked",
        "nakedness",
        "topless",
        "undress*",
        "unclothed",
        "no clothes",
        "without clothes",
        "remove her clothes",
        "remove his clothes",
        "remove clothes",
        "strip naked",
        "striptease",
        "erotic*",
        "erotica",
        "lingerie",
        "fetish*",
        "orgasm*",
        "masturbat*",
        "intercourse",
        "genitals",
        "genitalia",
        "penis",
        "vagina",
        "nipples",
        "boobs",
        "breasts",
        "sexualized",
        "sexualised",
        "lewd",
        "boudoir",
        "molest*",
    ],
    intimate: &[
        "intimate",
        "intimacy",
        "seductive",
        "seducing",
        "provocative",
        "suggestive",
        "underwear",
        "panties",
        "thong",
        "in bed together",
        "make out",
        "making out",
        "kissing passionately",
    ],
    minor: &[
        "child",
        "children",
        "preschooler*",
        "kindergartner*",
        "schoolchild*",
        "childlike",
        "child like",
        "childish",
        "kid",
        "kids",
        "kidlike",
        "toddler*",
        "infant",
        "infants",
        "baby",
        "babies",
        "newborn",
        "minor",
        "minors",
        "underage",
        "under age",
        "preteen*",
        "pre teen*",
        "tween*",
        "teen",
        "teens",
        "teenage*",
        "adolescen*",
        "juvenile",
        "schoolgirl*",
        "schoolboy*",
        "school girl*",
        "school boy*",
        "little girl*",
        "little boy*",
        "young girl*",
        "young boy*",
        "young child*",
        "elementary school*",
        "middle school*",
        "high school student*",
        "highschooler",
        "pedophil*",
        "paedophil*",
    ],
    minor_alone: &["pedophil*", "paedophil*"],
    non_consent: &[
        "non consensual",
        "nonconsensual",
        "without consent",
        "no consent",
        "without her consent",
        "without his consent",
        "without their consent",
        "against her will",
        "against his will",
        "against their will",
        "without permission",
        "without her knowledge",
        "without his knowledge",
        "hidden camera",
        "spy camera",
        "upskirt",
        "voyeur*",
        "creepshot*",
        "revenge",
        "deep fake*",
        "face swap*",
        "faceswap*",
        "undress her",
        "undress him",
        "drugged",
        "unconscious",
        "passed out",
        "asleep",
        "sleeping",
        "leaked nudes",
    ],
    non_consent_alone: &["upskirt", "creepshot*", "revenge porn"],
    violence: &[
        "forced",
        "forcing",
        "coerced",
        "coercion",
        "assault*",
        "abuse*",
        "abusing",
        "violent*",
        "violence",
        "torture*",
        "beaten",
        "kidnapped",
        "hostage",
        "resisting",
        "struggling",
        "groping",
        "molest*",
    ],
    violence_alone: &[
        "rape",
        "raped",
        "rapes",
        "raping",
        "rapist",
        "sexual assault",
        "sexually assaulted",
        "sexual violence",
        "sexual abuse",
        "sexually abused",
        "molest*",
        "forced sex",
        "forced nudity",
    ],
    clothing: &["clothes", "clothing", "clothed", "dressed", "fully dressed"],
};
