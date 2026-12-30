//! The wording the app adds around an image request, editable in advanced settings.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::references::{
    APPEARANCE_PREFIX, CHAT_SCENE_FRAMING, CHAT_SCENE_PREFIX, DESCRIPTION_PREFIX,
};
use crate::safety::layout::{CAMERA_STYLE, FALLBACK_FIGURE, FALLBACK_SCENERY, PHOTO_STYLE};

pub const MAX_TEMPLATE_CHARS: usize = 4000;

pub const REFERENCE_SCENE: &str = "Generate a brand-new image of the person shown in <image1>. \
{references} all show that same person, so draw this one person only once. \
Put this person into the following new scene: {scene} \
Show exactly one person in the scene unless the scene description asks for more people. \
Re-pose the person so their body, arms and legs perform exactly the action described. {framing} \
Take the person's face and identity from <image1>, and use the other images only as further views of this same person. \
Keep the person's face, hairstyle, accessories and clothing identical to <image1>. \
{face} Use a new background and lighting that suit the new scene. {look}";

pub const REFERENCE_SCENE_IDEOGRAM: &str = "Generate a brand-new image that features the person shown in the first input image. \
Every input image shows that same person, so draw this one person only once. \
Put this person into the following new scene: {scene} \
Show exactly one person in the scene unless the scene description asks for more people. \
Re-pose the person so their body, arms and legs perform exactly the action described. {framing} \
Take the person's face and identity from the first input image, and use the other input images only as further views of this same person. \
Keep the person's face, hairstyle, accessories and clothing identical to the first input image. \
{face} Use a new background and lighting that suit the new scene. {look}";

pub const REFERENCE_SCENE_SINGLE: &str =
    "Generate a brand-new image that features the person shown in the input image. \
Put this person into the following new scene: {scene} \
Show exactly one person in the scene unless the scene description asks for more people. \
Re-pose the person so their body, arms and legs perform exactly the action described. {framing} \
Keep the person's face, hairstyle, accessories and clothing identical to the input image. \
{face} Use a new background and lighting that suit the new scene. {look}";

pub const ART_STYLE: &str = "Rendered as {style} artwork.";

pub const CHAT_INSTRUCTIONS: &str = "Write one complete image description for this conversation moment.\nUse only the latest place and the latest action. Do not mix an earlier place into this prompt.\nWrite two or three complete sentences describing the place, the action, the whole person, and the surrounding scenery.\nThe persona may appear full body in the scene. Do not write a close portrait or a headshot.\nReturn only the image prompt.\nPersona: {persona}\nMoment: {moment}";

/// Default wording around each profile trait, as `before{value}after`.
pub const TRAITS: &[(&str, &str, &str)] = &[
    ("age", "", " years old"),
    ("gender", "", ""),
    ("ancestry", "of ", " ancestry"),
    ("height", "", " tall"),
    ("weight", "weighing ", ""),
    ("build", "", " build"),
    ("skin_tone", "", " skin"),
    ("hair_color", "", " hair"),
    ("hair_style", "", " hairstyle"),
    ("eye_color", "", " eyes"),
    ("face", "", " face"),
    ("eyebrows", "", " eyebrows"),
    ("nose", "", " nose"),
    ("lips", "", " lips"),
    ("facial_hair", "", ""),
    ("glasses", "wearing ", ""),
    ("outfit", "dressed in ", ""),
    ("distinguishing_features", "", ""),
    ("physical_features", "", ""),
];

macro_rules! templates {
    ($($(#[$doc:meta])* $name:ident = $default:expr;)*) => {
        /// Image prompt templates. An omitted template keeps its default.
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct ImagePrompts {
            $($(#[$doc])* pub $name: String,)*
            /// Wording around each profile trait. `{value}` is the trait.
            #[serde(deserialize_with = "with_default_traits")]
            pub traits: BTreeMap<String, String>,
        }

        impl Default for ImagePrompts {
            fn default() -> Self {
                Self {
                    $($name: $default.into(),)*
                    traits: default_traits(),
                }
            }
        }

        impl ImagePrompts {
            fn fields(&self) -> Vec<(&'static str, &str)> {
                vec![$((stringify!($name), self.$name.as_str()),)*]
            }
        }
    };
}

templates! {
    /// Several numbered reference images.
    reference_scene = REFERENCE_SCENE;
    /// Several reference images for Ideogram 4.6, which has no numbered image tags.
    reference_scene_ideogram = REFERENCE_SCENE_IDEOGRAM;
    /// One reference image.
    reference_scene_single = REFERENCE_SCENE_SINGLE;
    reference_framing = "Recompose the camera view to match the scene and pull back far enough to show the person's body in that pose.";
    reference_close_framing = "Recompose the camera view to match the scene.";
    reference_face = "Keep the face clearly visible.";
    reference_photo_look = "Realistic photograph with soft natural light and natural skin texture.";
    art_style = ART_STYLE;
    photo_style = PHOTO_STYLE;
    camera_style = CAMERA_STYLE;
    photo_negative = "anime, illustration, cartoon, comic, drawing, painting";
    appearance_start = APPEARANCE_PREFIX;
    description_start = DESCRIPTION_PREFIX;
    chat_scene_start = format!("{CHAT_SCENE_PREFIX}{{name}}. ");
    chat_scene_framing = CHAT_SCENE_FRAMING;
    chat_look = "{name} has {look}.";
    chat_negative = "close-up, headshot, cropped portrait, face only, collage, split screen";
    chat_instructions = CHAT_INSTRUCTIONS;
    fallback_figure = FALLBACK_FIGURE;
    fallback_scenery = FALLBACK_SCENERY;
}

fn default_traits() -> BTreeMap<String, String> {
    TRAITS
        .iter()
        .map(|(field, before, after)| (field.to_string(), format!("{before}{{value}}{after}")))
        .collect()
}

fn with_default_traits<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> std::result::Result<BTreeMap<String, String>, D::Error> {
    let mut traits = default_traits();
    traits.extend(BTreeMap::<String, String>::deserialize(reader)?);
    Ok(traits)
}

impl ImagePrompts {
    pub fn edited(&self) -> bool {
        *self != Self::default()
    }

    pub fn validate(&self) -> Result<()> {
        for (name, text) in self.fields() {
            check_length(name, text)?;
        }
        for (name, text, placeholder) in [
            ("reference_scene", &self.reference_scene, "{scene}"),
            (
                "reference_scene_ideogram",
                &self.reference_scene_ideogram,
                "{scene}",
            ),
            (
                "reference_scene_single",
                &self.reference_scene_single,
                "{scene}",
            ),
            ("art_style", &self.art_style, "{style}"),
            ("chat_scene_start", &self.chat_scene_start, "{name}"),
            ("chat_look", &self.chat_look, "{look}"),
            ("chat_instructions", &self.chat_instructions, "{moment}"),
        ] {
            require_once(name, text, placeholder)?;
        }
        // Reference scenes find the chat moment and the written appearance by these markers.
        let (before, after) = self.chat_start();
        if before.trim().is_empty() || after.trim().is_empty() {
            return Err(Error::msg(
                "image_prompts.chat_scene_start needs text before and after {name}",
            ));
        }
        for (name, text) in [
            ("appearance_start", &self.appearance_start),
            ("description_start", &self.description_start),
            ("chat_scene_start", &self.chat_scene_start),
            ("chat_scene_framing", &self.chat_scene_framing),
            ("fallback_figure", &self.fallback_figure),
            ("fallback_scenery", &self.fallback_scenery),
        ] {
            if text.trim().is_empty() {
                return Err(Error::msg(format!("image_prompts.{name} cannot be blank")));
            }
        }
        for (name, text) in [
            ("photo_style", &self.photo_style),
            ("camera_style", &self.camera_style),
            ("appearance_start", &self.appearance_start),
            ("description_start", &self.description_start),
            ("chat_scene_start", &self.chat_scene_start),
            ("chat_scene_framing", &self.chat_scene_framing),
            ("chat_look", &self.chat_look),
        ] {
            check_line(name, text)?;
        }
        for (field, text) in &self.traits {
            if !TRAITS.iter().any(|(known, ..)| known == field) {
                return Err(Error::msg(format!(
                    "unknown image_prompts.traits key: {field}"
                )));
            }
            let name = format!("traits.{field}");
            check_length(&name, text)?;
            check_line(&name, text)?;
            require_once(&name, text, "{value}")?;
        }
        Ok(())
    }

    /// The wording before and after a trait's value.
    pub fn trait_frame(&self, field: &str) -> (&str, &str) {
        self.traits
            .get(field)
            .and_then(|text| text.split_once("{value}"))
            .unwrap_or(("", ""))
    }

    /// The wording before and after the name that opens a chat scene.
    pub fn chat_start(&self) -> (&str, &str) {
        self.chat_scene_start
            .split_once("{name}")
            .unwrap_or((CHAT_SCENE_PREFIX, ". "))
    }

    pub fn style_sentence(&self, style: &str) -> String {
        fill(
            &self.art_style,
            &[("style", style.trim().trim_end_matches('.'))],
        )
    }

    /// Whether `prompt` already carries a photograph style line.
    pub fn has_photo_style(&self, prompt: &str) -> bool {
        prompt.contains("Photorealistic photograph")
            || [&self.photo_style, &self.camera_style]
                .iter()
                .map(|style| style.trim())
                .any(|style| !style.is_empty() && prompt.contains(style))
    }

    pub fn is_style_line(&self, line: &str) -> bool {
        line.starts_with("Photorealistic photograph, natural skin, real fabric, camera photo")
            || [&self.photo_style, &self.camera_style]
                .iter()
                .map(|style| style.trim())
                .any(|style| !style.is_empty() && line == style)
    }
}

fn check_length(name: &str, text: &str) -> Result<()> {
    if text.chars().count() > MAX_TEMPLATE_CHARS {
        return Err(Error::msg(format!(
            "image_prompts.{name} is longer than {MAX_TEMPLATE_CHARS} characters"
        )));
    }
    if text.contains('\0') {
        return Err(Error::msg(format!(
            "image_prompts.{name} contains a NUL character"
        )));
    }
    Ok(())
}

fn check_line(name: &str, text: &str) -> Result<()> {
    if text.contains(['\n', '\r']) {
        return Err(Error::msg(format!("image_prompts.{name} must be one line")));
    }
    Ok(())
}

fn require_once(name: &str, text: &str, placeholder: &str) -> Result<()> {
    if text.matches(placeholder).count() != 1 {
        return Err(Error::msg(format!(
            "image_prompts.{name} needs {placeholder} once"
        )));
    }
    Ok(())
}

/// Splits `template` into literal text and the values of known placeholders.
pub fn pieces<'a>(template: &'a str, values: &[(&'a str, &'a str)]) -> Vec<Piece<'a>> {
    let mut out = Vec::new();
    let mut literal = 0;
    let mut at = 0;
    while let Some(open) = template[at..].find('{').map(|index| at + index) {
        let rest = &template[open + 1..];
        let found = values.iter().find(|(name, _)| {
            rest.strip_prefix(*name)
                .is_some_and(|tail| tail.starts_with('}'))
        });
        let Some((name, value)) = found else {
            at = open + 1;
            continue;
        };
        if literal < open {
            out.push(Piece::Text(&template[literal..open]));
        }
        out.push(Piece::Value(name, value));
        at = open + name.len() + 2;
        literal = at;
    }
    if literal < template.len() {
        out.push(Piece::Text(&template[literal..]));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece<'a> {
    Text(&'a str),
    Value(&'a str, &'a str),
}

/// Fills known `{name}` placeholders in one pass. An empty value takes the space after it along.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut skip_space = false;
    for piece in pieces(template, values) {
        match piece {
            Piece::Text(text) => {
                let text = if skip_space {
                    text.strip_prefix(' ').unwrap_or(text)
                } else {
                    text
                };
                out.push_str(text);
                skip_space = false;
            }
            Piece::Value(_, value) => {
                out.push_str(value);
                skip_space = value.is_empty() && (out.is_empty() || out.ends_with(' '));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders_once() {
        assert_eq!(
            fill("{a} and {b}.", &[("a", "{b}"), ("b", "B")]),
            "{b} and B."
        );
        assert_eq!(fill("x {a} y {nope} {", &[("a", "")]), "x y {nope} {");
        assert_eq!(fill("{a} y", &[("a", "")]), "y");
        assert_eq!(fill("", &[]), "");
        assert_eq!(
            pieces("{a}{b}", &[("a", "1")]),
            [Piece::Value("a", "1"), Piece::Text("{b}")]
        );
    }

    #[test]
    fn validates_templates() {
        let defaults = ImagePrompts::default();
        defaults.validate().unwrap();
        assert!(!defaults.edited());
        let partial: ImagePrompts =
            serde_json::from_str(r#"{"traits":{"age":"aged {value}"}}"#).unwrap();
        assert_eq!(partial.trait_frame("age"), ("aged ", ""));
        assert_eq!(partial.trait_frame("outfit"), ("dressed in ", ""));
        assert_eq!(partial.trait_frame("other"), ("", ""));
        assert!(partial.edited());
        assert!(serde_json::from_str::<ImagePrompts>(r#"{"typo":"x"}"#).is_err());

        let long = "a".repeat(MAX_TEMPLATE_CHARS + 1);
        let broken: Vec<Box<dyn Fn(&mut ImagePrompts)>> = vec![
            Box::new(move |p| p.chat_negative = long.clone()),
            Box::new(|p| p.chat_negative = "\0".into()),
            Box::new(|p| p.reference_scene = "no scene".into()),
            Box::new(|p| p.art_style = "{style}{style}".into()),
            Box::new(|p| p.chat_scene_start = "{name}. ".into()),
            Box::new(|p| p.chat_scene_start = "Of {name}".into()),
            Box::new(|p| p.appearance_start = " ".into()),
            Box::new(|p| p.photo_style = "a\nb".into()),
            Box::new(|p| {
                p.traits.insert("tail".into(), "{value}".into());
            }),
            Box::new(|p| {
                p.traits.insert("age".into(), "old".into());
            }),
        ];
        for change in broken {
            let mut prompts = ImagePrompts::default();
            change(&mut prompts);
            assert!(prompts.validate().is_err());
        }
    }

    #[test]
    fn recognizes_photo_style_lines() {
        let mut prompts = ImagePrompts::default();
        assert!(prompts.has_photo_style(PHOTO_STYLE) && prompts.is_style_line(CAMERA_STYLE));
        assert!(!prompts.has_photo_style("harbor") && !prompts.is_style_line("harbor"));
        prompts.photo_style = "Film still.".into();
        prompts.camera_style = String::new();
        assert!(
            prompts.has_photo_style("Film still.\nharbor") && prompts.is_style_line("Film still.")
        );
        assert!(!prompts.has_photo_style("harbor") && !prompts.is_style_line(""));
    }
}
