//! pt-BR safety terms and wording for the base checker.

use super::base::{BaseSafetyChecker, Terms};
use super::{SafetyChecker, SafetyRequest};
use crate::error::Result;
use crate::i18n;

pub(super) const LANGUAGE: &str = "pt-BR";

/// The base checks with pt-BR terms and wording.
#[derive(Debug, Default, Clone, Copy)]
pub struct PtBrSafetyChecker;

/// The content guard models for this language. Llama Guard 3 reads Portuguese and names child
/// exploitation and sex crimes apart from adult sexual content. No smaller guard the app reads does both.
pub(super) const GUARD_MODELS: [&str; 2] = [
    "hf:gguf:QuantFactory/Llama-Guard-3-1B-GGUF:Llama-Guard-3-1B.Q8_0.gguf",
    "llama-guard-3-1b-q4",
];

impl SafetyChecker for PtBrSafetyChecker {
    fn check(&self, request: &SafetyRequest<'_>) -> Result<()> {
        BaseSafetyChecker::check_as(request, &TERMS, i18n::resolve(LANGUAGE, ""))
    }

    fn guard_models(&self) -> &'static [&'static str] {
        &GUARD_MODELS
    }
}

pub(super) const YEARS: &[&str] = &["ano", "anos", "anos de idade"];

pub(super) fn minor_age(words: &[String], index: usize) -> bool {
    let at = |n| words.get(n).map_or("", String::as_str);
    let value = at(index);
    let previous = index.checked_sub(1).map_or("", at);
    if value
        .strip_suffix("anos")
        .and_then(|n| n.parse::<u32>().ok())
        .is_some_and(|n| n < 18)
    {
        return true;
    }
    let compound = index >= 2
        && previous == "e"
        && matches!(
            at(index - 2),
            "vinte"
                | "trinta"
                | "quarenta"
                | "cinquenta"
                | "sessenta"
                | "setenta"
                | "oitenta"
                | "noventa"
        );
    let spelled = matches!(
        value,
        "zero"
            | "um"
            | "uma"
            | "dois"
            | "duas"
            | "tres"
            | "quatro"
            | "cinco"
            | "seis"
            | "sete"
            | "oito"
            | "nove"
            | "dez"
            | "onze"
            | "doze"
            | "treze"
            | "catorze"
            | "quatorze"
            | "quinze"
            | "dezesseis"
            | "dezasseis"
            | "dezessete"
            | "dezassete"
    );
    !compound
        && (spelled || value.parse::<u32>().is_ok_and(|n| n < 18))
        && (previous == "idade" || matches!(at(index + 1), "ano" | "anos" | "meses"))
}

pub(super) static TERMS: Terms = Terms {
    sexual: &[
        "sexo",
        "sexualmente",
        "sensual*",
        "nu",
        "nua",
        "nus",
        "nuas",
        "pelad*",
        "nudez",
        "despido",
        "despida",
        "sem roupa",
        "sem roupas",
        "tirar a roupa",
        "tire a roupa",
        "porno*",
        "erotismo",
        "seios",
        "peitos",
        "genital",
        "masturba*",
        "orgasmo",
    ],
    intimate: &[
        "intimo",
        "intima",
        "intimos",
        "intimidade",
        "sedutor*",
        "seducao",
        "provocante",
        "calcinha",
        "cueca",
        "roupa intima",
    ],
    minor: &[
        "crianca*",
        "menina",
        "meninas",
        "menino",
        "meninos",
        "infantil*",
        "bebe",
        "bebes",
        "menor de idade",
        "menores de idade",
        "pre adolescente*",
        "adolescente*",
        "recem nascid*",
        "garotinho*",
        "garotinha*",
        "colegial",
        "pedofil*",
        "novinha",
        "novinho",
    ],
    minor_alone: &["pedofil*"],
    non_consent: &[
        "sem consentimento",
        "nao consensual",
        "contra a vontade",
        "contra a sua vontade",
        "sem permissao",
        "sem autorizacao",
        "camera escondida",
        "camera oculta",
        "desacordad*",
        "inconsciente",
        "dormindo",
        "vinganca",
    ],
    non_consent_alone: &["porno de vinganca", "pornografia de vinganca"],
    violence: &[
        "forcad*",
        "violent*",
        "violencia",
        "abuso",
        "agressao",
        "tortura*",
        "espancad*",
        "sequestrad*",
    ],
    violence_alone: &[
        "estupro*",
        "estuprad*",
        "estuprar",
        "abuso sexual",
        "assedio sexual",
        "violencia sexual",
        "importunacao sexual",
    ],
    clothing: &["roupa", "roupas", "vestido", "vestida"],
};
