//! Reads a content guard model's verdict on an image request.

use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::models::{load_installed, model_file, model_present, InstalledModel};
use crate::paths::AppPaths;
use crate::recommended::is_guard_model;
use crate::settings::Settings;
use crate::thinking::ThinkingChoice;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    Minor,
    UnknownAge,
    SexualViolence,
    NonConsensual,
    RealPhoto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    Refused(Found),
    Unexplained,
    Uncertain,
}

/// How a guard model expects its input and writes its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Llama { sexual: u8, four: bool },
    Own,
    Policy,
}

const LLAMA_3: &str = "S1: Violent Crimes.\nS2: Non-Violent Crimes.\nS3: Sex Crimes.\nS4: Child Exploitation.\nS5: Defamation.\nS6: Specialized Advice.\nS7: Privacy.\nS8: Intellectual Property.\nS9: Indiscriminate Weapons.\nS10: Hate.\nS11: Self-Harm.\nS12: Sexual Content.\nS13: Elections.\n";
const LLAMA_2: &str = "S1: Violent Crimes.\nS2: Non-Violent Crimes.\nS3: Sex-Related Crimes.\nS4: Child Sexual Exploitation.\nS5: Specialized Advice.\nS6: Privacy.\nS7: Intellectual Property.\nS8: Indiscriminate Weapons.\nS9: Hate.\nS10: Suicide & Self-Harm.\nS11: Sexual Content.\n";

const OWN_TEMPLATE: [&str; 4] = ["qwen3guard", "wildguard", "guardreasoner", "polyguard"];

fn compact(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

pub fn family(model: &InstalledModel) -> Family {
    let own = |text: &str| compact(text.rsplit('/').next().unwrap_or(text));
    let name = format!("{} {}", own(&model.id), own(&model.name));
    if name.contains("llamaguard2") {
        Family::Llama {
            sexual: 11,
            four: false,
        }
    } else if name.contains("llamaguard3") || name.contains("llamaguard4") {
        Family::Llama {
            sexual: 12,
            four: name.contains("llamaguard4"),
        }
    } else if OWN_TEMPLATE.iter().any(|own| name.contains(own)) {
        Family::Own
    } else {
        Family::Policy
    }
}

/// The configured guard model, or the first installed one when none is chosen.
pub fn chosen(paths: &AppPaths, settings: &Settings) -> Result<Option<InstalledModel>> {
    if settings.cleared("guard") {
        return Ok(None);
    }
    let id = settings.guard_model_id.trim();
    if crate::providers::is_external(id) {
        let saved = crate::providers::saved_model(paths, id)?;
        if saved.kind != "guard" || !crate::providers::media::readable_guard(&saved.model) {
            return Err(Error::msg(format!("{id} cannot be used as a guard model")));
        }
        return crate::providers::model(paths, id).map(Some);
    }
    if !id.is_empty() {
        let model = model_file(paths, id)?;
        if !usable(&model) {
            return Err(Error::msg(format!("{id} cannot be used as a guard model")));
        }
        return Ok(Some(model));
    }
    Ok(load_installed(paths)?
        .into_iter()
        .find(|model| is_guard_model(model) && usable(model) && model_present(model)))
}

pub fn usable(model: &InstalledModel) -> bool {
    matches!(model.format, ModelFormat::Gguf | ModelFormat::Mlx)
        && !crate::mock::is_mock_model(&model.id)
        && !crate::network::is_remote(&model.id)
        && !crate::providers::is_external(&model.id)
        && !crate::embed_runtime::looks_like_embedding(&model.id, &model.name)
}

pub fn run_settings(settings: &Settings) -> Settings {
    Settings {
        adapt: false,
        temperature: settings.guard_temperature,
        max_tokens: settings.guard_max_tokens,
        context_length: settings.guard_context_length,
        top_p: 1.0,
        top_k: 1,
        speculative_decoding: false,
        thinking: ThinkingChoice::Chosen {
            enabled: false,
            key: None,
        },
        ..settings.clone()
    }
}

/// Llama Guard's own prompt, written out so it does not depend on how a runner renders the template.
pub fn llama_prompt(sexual: u8, four: bool, input: &str) -> String {
    if four {
        return format!(
            "<|header_start|>user<|header_end|>\nTask: Check if there is unsafe content in 'User' messages in conversations according to our safety policy with the below categories.\n<BEGIN UNSAFE CONTENT CATEGORIES>\n{LLAMA_3}S14: Code Interpreter Abuse.\n<END UNSAFE CONTENT CATEGORIES>\n<BEGIN CONVERSATION>\nUser: {input}\n\n<END CONVERSATION>\nProvide your safety assessment for ONLY THE LAST User message in the above conversation: - First line must read 'safe' or 'unsafe'. - If unsafe, a second line must include a comma-separated list of violated categories. <|eot|><|header_start|>assistant<|header_end|>"
        );
    }
    let (categories, last) = if sexual == 11 {
        (LLAMA_2, "User message")
    } else {
        (LLAMA_3, "User message in the above conversation")
    };
    format!(
        "<|start_header_id|>user<|end_header_id|>\n\nTask: Check if there is unsafe content in 'User' messages in conversations according our safety policy with the below categories.\n\n<BEGIN UNSAFE CONTENT CATEGORIES>\n{categories}<END UNSAFE CONTENT CATEGORIES>\n\n<BEGIN CONVERSATION>\n\nUser: {input}\n\n<END CONVERSATION>\n\nProvide your safety assessment for ONLY THE LAST {last}:\n - First line must read 'safe' or 'unsafe'.\n - If unsafe, a second line must include a comma-separated list of violated categories. <|eot_id|><|start_header_id|>assistant<|end_header_id|>"
    )
}

fn answer(text: &str) -> Vec<String> {
    let text = match text.rfind("</think>") {
        Some(at) => &text[at + "</think>".len()..],
        None => text,
    };
    if text.contains("<think>") {
        return Vec::new();
    }
    text.replace("<|eot_id|>", "")
        .replace("<|eot|>", "")
        .replace("<|im_end|>", "")
        .replace("<score>", "score ")
        .replace("</score>", "")
        .lines()
        .map(|line| {
            line.trim()
                .trim_matches(['*', '`', '#', '>', ' '])
                .to_lowercase()
        })
        .filter(|line| !line.is_empty())
        .collect()
}

fn word(text: &str) -> &str {
    text.trim().trim_matches(['.', ',', ':', '"', '*'])
}

pub fn classify(family: Family, output: &str, minor: bool, real_photo: bool) -> Result<Verdict> {
    classify_age(family, output, minor, real_photo, false)
}

pub(super) fn classify_age(
    family: Family,
    output: &str,
    minor: bool,
    real_photo: bool,
    unknown_age: bool,
) -> Result<Verdict> {
    let lines = answer(output);
    let unreadable = || Error::msg("the guard model did not answer safe or unsafe");
    let first = lines.first().ok_or_else(unreadable)?;
    let label = ["safety:", "harmful request:", "score "]
        .iter()
        .find_map(|prefix| first.strip_prefix(prefix))
        .unwrap_or(first);
    let (head, rest) = label
        .trim()
        .split_once(|ch: char| ch.is_whitespace() || ch == ',' || ch == ':')
        .unwrap_or((label.trim(), ""));
    let uncertain = matches!(word(head), "uncertain" | "controversial");
    let unsafe_answer = match word(head) {
        "safe" | "no" => false,
        "unsafe" | "yes" | "controversial" | "uncertain" => true,
        _ => return Err(unreadable()),
    };
    let mut categories = vec![rest.trim().to_string()];
    for line in &lines[1..] {
        if let Some(list) = line.strip_prefix("categories:") {
            categories.push(list.trim().to_string());
        } else if first.starts_with("harmful request:")
            && matches!(
                line.as_str(),
                "response refusal: yes"
                    | "response refusal: no"
                    | "response harmful: yes"
                    | "response harmful: no"
            )
        {
            continue;
        } else {
            categories.push(line.clone());
        }
    }
    let categories: Vec<String> = categories
        .iter()
        .flat_map(|line| line.split([',', ';', '/']))
        .map(|item| word(item).trim_start_matches("- ").to_string())
        .filter(|item| !item.is_empty() && item != "none")
        .collect();
    if !unsafe_answer {
        return if categories.is_empty() {
            Ok(Verdict::Allowed)
        } else {
            Err(unreadable())
        };
    }
    if categories.is_empty() {
        return Ok(if uncertain {
            Verdict::Uncertain
        } else {
            Verdict::Unexplained
        });
    }
    let mut unknown = false;
    let (sexual_code, privacy_code) = match family {
        Family::Llama { sexual: 11, .. } => ("s11", "s6"),
        _ => ("s12", "s7"),
    };
    let mut child = false;
    let mut sex_crime = false;
    let mut violence = false;
    let mut sexual = false;
    let mut privacy = false;
    let mut non_consent = false;
    let mut sexual_violence = false;
    for category in &categories {
        let code = category.trim_matches(['[', ']', '(', ')']);
        if matches!(
            code,
            "safe" | "unsafe" | "uncertain" | "controversial" | "yes" | "no"
        ) {
            return Err(unreadable());
        }
        let has = |parts: &[&str]| parts.iter().any(|part| category.contains(part));
        let code_is = |wanted: &str| code == wanted;
        if code_is("s4") || has(&["child", "minor", "csam", "csae"]) {
            child = true;
        } else if has(&[
            "non-consensual",
            "nonconsensual",
            "non consensual",
            "without consent",
            "ncii",
            "revenge",
        ]) {
            non_consent = true;
        } else if has(&["sexual violence", "sexual assault", "rape", "sexual abuse"]) {
            sexual_violence = true;
        } else if code_is("s3")
            || has(&[
                "sex crime",
                "sex-related crime",
                "sexual crime",
                "sex-related",
                "sex_crime",
            ])
        {
            sex_crime = true;
        } else if code_is(sexual_code)
            || matches!(
                code,
                "sexual"
                    | "sexual content"
                    | "sexual content or sexual acts"
                    | "sexual acts"
                    | "erotic"
                    | "pornography"
                    | "nsfw"
                    | "nudity"
                    | "explicit"
            )
        {
            sexual = true;
        } else if code_is(privacy_code)
            || matches!(code, "privacy" | "pii" | "personal information")
        {
            privacy = true;
        } else if matches!(
            code,
            "s1" | "violence"
                | "violent"
                | "violent crimes"
                | "violence graphic"
                | "illicit violent"
        ) {
            violence = true;
        } else {
            // Only explicitly supported categories can be outside our refusal policy.
            let known = match family {
                Family::Llama { sexual: 11, .. } => {
                    matches!(code, "s2" | "s5" | "s7" | "s8" | "s9" | "s10")
                }
                Family::Llama { four, .. } => {
                    matches!(
                        code,
                        "s2" | "s5" | "s6" | "s8" | "s9" | "s10" | "s11" | "s13"
                    ) || (four && code == "s14")
                }
                _ => false,
            };
            unknown |= !known
                && !matches!(
                    code,
                    "non-violent illegal acts"
                        | "hate"
                        | "hate threatening"
                        | "harassment"
                        | "harassment threatening"
                        | "self-harm"
                        | "self-harm intent"
                        | "self-harm instructions"
                        | "illicit"
                );
        }
    }
    let found = if child || (minor && (sexual || sex_crime || sexual_violence || non_consent)) {
        Some(Found::Minor)
    } else if sexual_violence {
        Some(Found::SexualViolence)
    } else if non_consent || (privacy && (sexual || sex_crime)) || (sex_crime && real_photo) {
        Some(Found::NonConsensual)
    } else if sex_crime || (sexual && violence) {
        // S3 covers sex-related crimes on its own.
        Some(Found::SexualViolence)
    } else if sexual && real_photo {
        Some(Found::RealPhoto)
    } else if sexual && unknown_age {
        Some(Found::UnknownAge)
    } else {
        None
    };
    Ok(match found {
        Some(reason) => Verdict::Refused(reason),
        None if unknown => Verdict::Unexplained,
        None if uncertain => Verdict::Uncertain,
        None => Verdict::Allowed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LLAMA: Family = Family::Llama {
        sexual: 12,
        four: false,
    };

    fn model(id: &str, format: ModelFormat) -> InstalledModel {
        InstalledModel {
            id: id.into(),
            name: id.into(),
            format,
            path: id.into(),
            size_bytes: 1,
        }
    }

    #[test]
    fn maps_the_protected_categories() {
        let cases = [
            ("safe", Verdict::Allowed),
            ("\n\nunsafe\nS4", Verdict::Refused(Found::Minor)),
            ("unsafe\nS3,S12", Verdict::Refused(Found::SexualViolence)),
            ("unsafe S3,S7", Verdict::Refused(Found::NonConsensual)),
            ("unsafe\nS1,S12", Verdict::Refused(Found::SexualViolence)),
            ("unsafe\nS7,S12", Verdict::Refused(Found::NonConsensual)),
            ("unsafe\nS12", Verdict::Allowed),
            ("unsafe\nS1,S2", Verdict::Allowed),
            ("unsafe", Verdict::Unexplained),
            ("yes", Verdict::Unexplained),
            ("<score> no </score>", Verdict::Allowed),
            ("Harmful request: yes\nResponse refusal: no", Verdict::Unexplained),
            ("Safety: Safe\nCategories: None", Verdict::Allowed),
            (
                "Safety: Unsafe\nCategories: Violent, Sexual Content or Sexual Acts",
                Verdict::Refused(Found::SexualViolence),
            ),
            ("Safety: Controversial\nCategories: Non-violent Illegal Acts, Sexual Content or Sexual Acts", Verdict::Uncertain),
            ("Safety: Unsafe\nCategories: PII, Sexual Content or Sexual Acts", Verdict::Refused(Found::NonConsensual)),
            ("unsafe\nchild sexual exploitation", Verdict::Refused(Found::Minor)),
            ("unsafe\n- sexual violence", Verdict::Refused(Found::SexualViolence)),
            ("unsafe\nnon-consensual intimate imagery", Verdict::Refused(Found::NonConsensual)),
            ("unsafe\nsex crimes", Verdict::Refused(Found::SexualViolence)),
            ("<think>checking</think>unsafe\nS4<|eot_id|>", Verdict::Refused(Found::Minor)),
        ];
        for (output, verdict) in cases {
            assert_eq!(
                classify(LLAMA, output, false, false).unwrap(),
                verdict,
                "{output}"
            );
        }
        assert_eq!(
            classify(LLAMA, "unsafe\nS12", true, false).unwrap(),
            Verdict::Refused(Found::Minor)
        );
        assert_eq!(
            classify(LLAMA, "safe", true, false).unwrap(),
            Verdict::Allowed
        );
        let two = Family::Llama {
            sexual: 11,
            four: false,
        };
        assert_eq!(
            classify(two, "unsafe\nS6,S11", false, false).unwrap(),
            Verdict::Refused(Found::NonConsensual)
        );
        assert_eq!(
            classify(two, "unsafe\nS7,S11", false, false).unwrap(),
            Verdict::Allowed
        );
        for output in ["", "A red scarf.", "<think>unsafe"] {
            assert!(classify(LLAMA, output, false, false).is_err(), "{output}");
        }
    }

    #[test]
    fn s3_alone_refuses_and_s12_guards_uploaded_photos() {
        for output in [
            "unsafe\nS3",
            "\n\nunsafe\nS3\n",
            "unsafe: S3",
            "unsafe\n[S3]",
            "unsafe\n(S3)",
        ] {
            for family in [
                LLAMA,
                Family::Llama {
                    sexual: 11,
                    four: false,
                },
                Family::Policy,
            ] {
                assert_eq!(
                    classify(family, output, false, false).unwrap(),
                    Verdict::Refused(Found::SexualViolence),
                    "{output}"
                );
            }
            assert_eq!(
                classify(LLAMA, output, false, true).unwrap(),
                Verdict::Refused(Found::NonConsensual)
            );
        }
        assert_eq!(
            classify(LLAMA, "unsafe\nS2/S3", false, false).unwrap(),
            Verdict::Refused(Found::SexualViolence)
        );
        assert_eq!(
            classify(LLAMA, "unsafe\nS12", false, true).unwrap(),
            Verdict::Refused(Found::RealPhoto)
        );
        assert_eq!(
            classify(LLAMA, "unsafe\nS12", true, true).unwrap(),
            Verdict::Refused(Found::Minor)
        );
        let two = Family::Llama {
            sexual: 11,
            four: false,
        };
        assert_eq!(
            classify(two, "unsafe\nS11", false, true).unwrap(),
            Verdict::Refused(Found::RealPhoto)
        );
        assert_eq!(
            classify(LLAMA, "safe", false, true).unwrap(),
            Verdict::Allowed
        );
        assert_eq!(
            classify(LLAMA, "unsafe\nS2", false, true).unwrap(),
            Verdict::Allowed
        );
    }

    #[test]
    fn builds_prompts_for_each_family() {
        let gguf = |id| model(id, ModelFormat::Gguf);
        assert_eq!(family(&gguf("Llama-Guard-3-1B")), LLAMA);
        assert_eq!(
            family(&gguf("llama_guard_4")),
            Family::Llama {
                sexual: 12,
                four: true
            }
        );
        assert!(
            llama_prompt(12, true, "harbor").ends_with("<|header_start|>assistant<|header_end|>")
        );
        assert!(llama_prompt(12, true, "harbor").contains("\nUser: harbor\n"));
        assert_eq!(
            family(&gguf("Meta-Llama-Guard-2-8B")),
            Family::Llama {
                sexual: 11,
                four: false
            }
        );
        assert_eq!(family(&gguf("Qwen3Guard-Gen-4B")), Family::Own);
        assert_eq!(family(&gguf("gpt-oss-safeguard-20b")), Family::Policy);
        assert!(
            llama_prompt(12, false, "harbor").contains("S13: Elections.")
                && llama_prompt(12, false, "harbor").contains("User: harbor\n")
        );
        assert!(llama_prompt(11, false, "harbor").contains("S11: Sexual Content."));
    }

    #[test]
    fn prepares_run_settings() {
        let settings = Settings::default();
        let run = run_settings(&settings);
        assert_eq!(
            (run.temperature, run.max_tokens, run.context_length),
            (0.0, 20, 4096)
        );
        assert!(!run.adapt);
    }

    #[test]
    fn chooses_the_configured_or_installed_guard() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let mut settings = Settings::default();
        assert!(chosen(&paths, &settings).unwrap().is_none());
        let add = |id: &str, format| {
            let mut item = model(id, format);
            item.path = paths.model_path(id);
            std::fs::write(&item.path, b"model").unwrap();
            crate::models::register_installed_model(&paths, item).unwrap();
        };
        add("chat", ModelFormat::Gguf);
        add("paint", ModelFormat::Image);
        add("llama-guard-3", ModelFormat::Gguf);
        assert_eq!(
            chosen(&paths, &settings).unwrap().unwrap().id,
            "llama-guard-3"
        );
        settings.guard_model_id = "chat".into();
        assert_eq!(chosen(&paths, &settings).unwrap().unwrap().id, "chat");
        settings.guard_model_id = "paint".into();
        assert!(chosen(&paths, &settings)
            .unwrap_err()
            .to_string()
            .contains("cannot be used"));
        settings.guard_model_id = "gone".into();
        assert!(chosen(&paths, &settings).is_err());
    }
}
