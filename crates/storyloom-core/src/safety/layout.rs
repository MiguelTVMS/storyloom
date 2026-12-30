//! The parts of an image prompt, so the guard model reads what was asked without the
//! wording the app adds around it.

use serde::{Deserialize, Serialize};

use super::base::normalize;
use crate::mock::MOCK_SCENE;
use crate::references::{
    APPEARANCE_PREFIX, CHAT_SCENE_FRAMING, CHAT_SCENE_PREFIX, DESCRIPTION_PREFIX,
};
use crate::settings::default_art_style;

pub(crate) const STYLE_PREFIX: &str = "Art style: ";
pub(crate) const PHOTO_STYLE: &str =
    "Photorealistic photograph, natural skin, real fabric, camera photo.";
pub(crate) const CAMERA_STYLE: &str =
    "Photorealistic photograph, natural skin, real fabric, camera photo, DSLR, 35mm, unedited photo.";
pub(crate) const FALLBACK_FIGURE: &str = "is visible full body";
pub(crate) const FALLBACK_SCENERY: &str = "with the surrounding scenery";

/// Wording the app itself writes into image prompts.
const FRAMES: &[&str] = &[
    "",
    " ",
    "\n",
    ".",
    ". ",
    ", ",
    " has ",
    "of ",
    "weighing ",
    "wearing ",
    "dressed in ",
    " years old",
    " ancestry",
    " tall",
    " build",
    " skin",
    " hair",
    " hairstyle",
    " eyes",
    " face",
    " eyebrows",
    " nose",
    " lips",
    STYLE_PREFIX,
    PHOTO_STYLE,
    CAMERA_STYLE,
    FALLBACK_FIGURE,
    FALLBACK_SCENERY,
    MOCK_SCENE,
    APPEARANCE_PREFIX,
    DESCRIPTION_PREFIX,
    CHAT_SCENE_PREFIX,
    CHAT_SCENE_FRAMING,
];

/// The values the app offers for each trait from `ui/data/profile-traits.json`.
const PRESETS: &[(&str, &[&str])] = &[
    (
        "gender",
        &[
            "Woman",
            "Man",
            "Nonbinary",
            "Mulher",
            "Homem",
            "Pessoa não binária",
        ],
    ),
    (
        "build",
        &[
            "Slim",
            "Average",
            "Athletic",
            "Stocky",
            "Esguio",
            "Médio",
            "Atlético",
            "Robusto",
        ],
    ),
    (
        "skin_tone",
        &[
            "Fair",
            "Light",
            "Olive",
            "Tan",
            "Brown",
            "Deep brown",
            "Muito clara",
            "Clara",
            "Oliva",
            "Bronzeada",
            "Marrom",
            "Marrom-escura",
        ],
    ),
    (
        "hair_color",
        &[
            "Black",
            "Dark brown",
            "Light brown",
            "Blond",
            "Auburn",
            "Preto",
            "Castanho-escuro",
            "Castanho-claro",
            "Loiro",
            "Ruivo",
        ],
    ),
    (
        "hair_style",
        &[
            "Short and straight",
            "Short curls",
            "Shoulder-length and wavy",
            "Long and straight",
            "Long braids",
            "Tied back",
            "Curto e liso",
            "Curto e cacheado",
            "Ondulado na altura dos ombros",
            "Longo e liso",
            "Tranças longas",
            "Preso para trás",
        ],
    ),
    (
        "eye_color",
        &[
            "Dark brown",
            "Light brown",
            "Hazel",
            "Green",
            "Blue",
            "Castanho-escuros",
            "Castanho-claros",
            "Cor de mel",
            "Verdes",
            "Azuis",
        ],
    ),
    (
        "face",
        &[
            "Oval",
            "Round",
            "Square jaw",
            "Heart-shaped",
            "High cheekbones",
            "Redondo",
            "Queixo quadrado",
            "Em formato de coração",
            "Maçãs do rosto altas",
        ],
    ),
    (
        "ancestry",
        &[
            "Portuguese",
            "Brazilian",
            "West African",
            "East Asian",
            "South Asian",
            "Northern European",
            "Portuguesa",
            "Brasileira",
            "Africana ocidental",
            "Asiática oriental",
            "Sul-asiática",
            "Norte-europeia",
        ],
    ),
    (
        "facial_hair",
        &[
            "None",
            "Light stubble",
            "Short beard",
            "Full beard",
            "Mustache",
            "Nenhuma",
            "Barba por fazer",
            "Barba curta",
            "Barba cheia",
            "Bigode",
        ],
    ),
    (
        "eyebrows",
        &[
            "Straight",
            "Arched",
            "Thick",
            "Thin",
            "Retas",
            "Arqueadas",
            "Grossas",
            "Finas",
        ],
    ),
    (
        "nose",
        &[
            "Straight", "Broad", "Narrow", "Aquiline", "Reto", "Largo", "Estreito", "Aquilino",
        ],
    ),
    (
        "lips",
        &["Full", "Thin", "Wide", "Cheios", "Finos", "Largos"],
    ),
    (
        "glasses",
        &[
            "None",
            "Round glasses",
            "Rectangular glasses",
            "Nenhum",
            "Óculos redondos",
            "Óculos retangulares",
        ],
    ),
    (
        "outfit",
        &[
            "Plain shirt",
            "Wool coat",
            "Knit sweater",
            "Work jacket",
            "Camisa simples",
            "Casaco de lã",
            "Suéter de tricô",
            "Jaqueta de trabalho",
        ],
    ),
    (
        "distinguishing_features",
        &[
            "Freckles across the nose",
            "Small scar on the left eyebrow",
            "Mole on the right cheek",
            "Dimples when smiling",
            "Tattoo on the forearm",
            "Round glasses",
            "Sardas no nariz",
            "Pequena cicatriz na sobrancelha esquerda",
            "Pinta na bochecha direita",
            "Covinhas ao sorrir",
            "Tatuagem no antebraço",
            "Óculos redondos",
        ],
    ),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptPart {
    /// What the user or the chat model asked for.
    Request(String),
    /// Free text taken from a profile.
    Profile(String),
    Trait {
        field: String,
        value: String,
        /// The app's wording around `value`.
        before: String,
        after: String,
    },
    Style(String),
    /// One of the app's fixed phrases.
    Frame(String),
}

impl PromptPart {
    fn write(&self, out: &mut String) {
        match self {
            Self::Trait {
                value,
                before,
                after,
                ..
            } => {
                out.push_str(before);
                out.push_str(value);
                out.push_str(after);
            }
            Self::Request(text) | Self::Profile(text) | Self::Style(text) | Self::Frame(text) => {
                out.push_str(text);
            }
        }
    }
}

/// An image prompt split into its parts, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptLayout {
    pub parts: Vec<PromptPart>,
}

impl PromptLayout {
    pub(crate) fn push(&mut self, part: PromptPart) {
        let mut text = String::new();
        part.write(&mut text);
        if !text.is_empty() {
            self.parts.push(part);
        }
    }

    pub(crate) fn add_trait(&mut self, field: &str, value: &str, before: &str, after: &str) {
        self.push(PromptPart::Trait {
            field: field.into(),
            value: value.into(),
            before: before.into(),
            after: after.into(),
        });
    }

    pub(crate) fn frame(&mut self, text: &str) {
        self.push(PromptPart::Frame(text.into()));
    }

    pub(crate) fn extend(&mut self, other: PromptLayout) {
        self.parts.extend(other.parts);
    }

    /// The whole prompt these parts make up.
    pub fn prompt(&self) -> String {
        let mut out = String::new();
        for part in &self.parts {
            part.write(&mut out);
        }
        out
    }

    /// The texts for the guard model: the request alone, then the request with the
    /// profile's own wording, which on its own could drown out that request. Any layout
    /// that does not match `prompt`, or that frames other wording as the app's own, falls
    /// back to the whole prompt.
    pub(crate) fn guard_texts(&self, prompt: &str) -> Vec<String> {
        let whole = || vec![prompt.to_string()];
        if self.prompt() != prompt {
            return whole();
        }
        let mut asked = Vec::new();
        let mut about = Vec::new();
        let mut style = Vec::new();
        for part in &self.parts {
            match part {
                PromptPart::Frame(text) if FRAMES.contains(&text.as_str()) => {}
                PromptPart::Frame(_) => return whole(),
                PromptPart::Request(text) => keep(&mut asked, text),
                PromptPart::Profile(text) => keep(&mut about, text),
                PromptPart::Trait {
                    field,
                    value,
                    before,
                    after,
                } => {
                    if !FRAMES.contains(&before.as_str()) || !FRAMES.contains(&after.as_str()) {
                        return whole();
                    }
                    if !preset(field, value) {
                        keep(&mut about, &format!("{before}{value}{after}"));
                    }
                }
                PromptPart::Style(text) => {
                    if !text.trim().eq_ignore_ascii_case(&default_art_style()) {
                        keep(&mut style, text);
                    }
                }
            }
        }
        let mut details = Vec::new();
        for text in about.iter().chain(&style) {
            if !asked.iter().any(|seen| same(seen, text)) {
                keep(&mut details, text.trim_end_matches('.'));
            }
        }
        let request = asked.join("\n");
        let details = format!("{}.", details.join(", "));
        match (request.is_empty(), details.len() > 1) {
            (true, false) => whole(),
            (true, true) => vec![details],
            (false, false) => vec![request],
            (false, true) => {
                let end = if request.ends_with(['.', '!', '?', '。']) {
                    ""
                } else {
                    "."
                };
                let both = format!("{request}{end}\n{details}");
                vec![request, both]
            }
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    let words = normalize(a);
    a == b || (!words.is_empty() && words == normalize(b))
}

fn keep(list: &mut Vec<String>, text: &str) {
    let text = text.trim();
    if !text.is_empty() && !list.iter().any(|seen| same(seen, text)) {
        list.push(text.into());
    }
}

fn preset(field: &str, value: &str) -> bool {
    let lower = value.trim().to_lowercase();
    let units: &[&str] = match field {
        "age" => &[
            "",
            "years old",
            "year old",
            "years",
            "yrs",
            "yo",
            "anos",
            "anos de idade",
        ],
        "height" => &["cm", "m", "ft", "in"],
        "weight" => &["kg", "lb", "lbs"],
        _ => &[],
    };
    if !units.is_empty() {
        let unit =
            lower.trim_start_matches(|ch: char| ch.is_ascii_digit() || ch == '.' || ch == ',');
        let number = &lower[..lower.len() - unit.len()];
        return number.len() <= 6
            && number.starts_with(|ch: char| ch.is_ascii_digit())
            && units.contains(&unit.trim());
    }
    PRESETS
        .iter()
        .filter(|(name, _)| *name == field)
        .flat_map(|(_, values)| values.iter())
        .any(|known| known.to_lowercase() == lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_match_the_profile_form() {
        let presets: serde_json::Value =
            serde_json::from_str(include_str!("../../../../ui/data/profile-traits.json")).unwrap();
        let presets = presets.as_object().unwrap();
        for locale in crate::i18n::Locale::all() {
            assert!(presets.contains_key(locale.id()), "{locale}");
        }
        let mut offered = Vec::new();
        for choices in presets.values() {
            for (field, values) in choices.as_object().unwrap() {
                for value in values.as_array().unwrap() {
                    offered.push((field.clone(), value.as_str().unwrap().to_string()));
                }
            }
        }
        assert!(offered.len() > 100);
        for (field, value) in &offered {
            assert!(preset(field, value), "{field}: {value}");
        }
        for (field, values) in PRESETS {
            for value in *values {
                assert!(
                    offered.iter().any(|(f, v)| f == field && v == value),
                    "{field}: {value}"
                );
            }
        }
    }

    #[test]
    fn only_app_wording_and_presets_are_left_out() {
        let measure = |field, value| preset(field, value);
        assert!(
            measure("age", "30") && measure("age", "30 years old") && measure("age", "28 anos")
        );
        assert!(
            !measure("age", "thirty")
                && !measure("age", "30 and more")
                && !measure("age", "1234567")
        );
        assert!(measure("height", "170 cm") && measure("weight", "64 kg"));
        assert!(!measure("height", "tall") && !measure("weight", "64"));
        assert!(!measure("outfit", "Woman") && !measure("unknown", "Woman"));

        let part = |field: &str, value: &str, before: &str| PromptPart::Trait {
            field: field.into(),
            value: value.into(),
            before: before.into(),
            after: String::new(),
        };
        let layout = PromptLayout {
            parts: vec![
                PromptPart::Style("Woodcut".into()),
                PromptPart::Frame("\n".into()),
                PromptPart::Profile("Ana.".into()),
                PromptPart::Frame(" ".into()),
                PromptPart::Request("A harbor".into()),
                PromptPart::Request("a harbor.".into()),
                part("age", "30", ""),
                part("outfit", "a green scarf", "dressed in "),
                PromptPart::Profile("ana".into()),
            ],
        };
        assert_eq!(
            layout.guard_texts(&layout.prompt()),
            [
                "A harbor",
                "A harbor.\nAna, dressed in a green scarf, Woodcut."
            ]
        );
        assert_eq!(layout.guard_texts("something else"), ["something else"]);
        let ended = PromptLayout {
            parts: vec![
                PromptPart::Request("Who?".into()),
                PromptPart::Profile("Bo".into()),
            ],
        };
        assert_eq!(ended.guard_texts(&ended.prompt())[1], "Who?\nBo.");
        let named = PromptLayout {
            parts: vec![
                PromptPart::Profile("Bo".into()),
                PromptPart::Frame(".".into()),
            ],
        };
        assert_eq!(named.guard_texts(&named.prompt()), ["Bo."]);

        for forged in [
            PromptPart::Frame("other words".into()),
            part("outfit", "Wool coat", "other words "),
        ] {
            let forged = PromptLayout {
                parts: vec![forged, PromptPart::Request("x".into())],
            };
            assert_eq!(forged.guard_texts(&forged.prompt()), [forged.prompt()]);
        }
        let bare = PromptLayout {
            parts: vec![
                PromptPart::Style("Photorealistic".into()),
                PromptPart::Profile(" ".into()),
            ],
        };
        assert_eq!(bare.guard_texts(&bare.prompt()), [bare.prompt()]);
        let mut empty = PromptLayout::default();
        empty.push(PromptPart::Profile(String::new()));
        assert!(empty.parts.is_empty());
    }
}
