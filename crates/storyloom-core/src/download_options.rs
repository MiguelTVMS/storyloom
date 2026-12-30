use crate::catalog::ModelFormat;
use crate::hub::{DownloadOption, SearchFile, SearchHit};

/// The job a download option has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Chat,
    Vision,
    Tools,
    Reasoning,
    Image,
    Embedding,
    Lora,
    Projector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Model,
    Lora,
    Projector,
    Companion,
}

/// One downloadable GGUF: a single file or every shard of a split model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub file: String,
    pub shards: Vec<String>,
    pub size_bytes: u64,
    pub role: Role,
}

fn has(hit: &SearchHit, name: &str) -> bool {
    hit.capabilities.iter().any(|item| item == name)
}

fn own_task(hit: &SearchHit) -> Task {
    if hit.format == ModelFormat::Image || has(hit, "image_generation") {
        Task::Image
    } else if hit.format == ModelFormat::Embedding || has(hit, "embedding") {
        Task::Embedding
    } else {
        Task::Chat
    }
}

pub fn task_named(category: Option<&str>) -> Option<Task> {
    match category.unwrap_or("").trim() {
        "chat" | "text" | "guard" => Some(Task::Chat),
        "vision" | "image" => Some(Task::Vision),
        "tools" => Some(Task::Tools),
        "reasoning" => Some(Task::Reasoning),
        "image_generation" => Some(Task::Image),
        "embedding" => Some(Task::Embedding),
        "lora" => Some(Task::Lora),
        "projector" | "mmproj" => Some(Task::Projector),
        _ => None,
    }
}

/// The task to offer files for, or none when this repository cannot do the selected one.
pub fn task_for(hit: &SearchHit, category: Option<&str>) -> Option<Task> {
    let own = own_task(hit);
    let Some(task) = task_named(category) else {
        return Some(own);
    };
    let able = match task {
        Task::Lora | Task::Projector => true,
        Task::Image | Task::Embedding => own == task,
        Task::Chat => own == Task::Chat,
        Task::Vision | Task::Tools | Task::Reasoning => {
            own == Task::Chat && crate::hub::category_matches(hit, category)
        }
    };
    able.then_some(task)
}

fn tokens(name: &str) -> Vec<String> {
    name.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

/// Splits `name-00001-of-00002.gguf` into its stem, shard number, and shard count.
pub fn shard_of(name: &str) -> Option<(&str, usize, usize)> {
    let body = name.strip_suffix(".gguf")?;
    let (rest, count) = body.rsplit_once("-of-")?;
    let (stem, index) = rest.rsplit_once('-')?;
    let digits = |text: &str| text.len() == 5 && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(index) || !digits(count) {
        return None;
    }
    let (index, count): (usize, usize) = (index.parse().ok()?, count.parse().ok()?);
    (index >= 1 && index <= count && count > 1).then_some((stem, index, count))
}

fn named_role(name: &str, ignored: &[String]) -> Role {
    let lower = name.to_ascii_lowercase();
    let words: Vec<String> = tokens(&lower)
        .into_iter()
        .filter(|word| !ignored.contains(word))
        .collect();
    let any = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    let contains = |list: &[&str]| list.iter().any(|marker| lower.contains(marker));
    if contains(&["mmproj", "projector"]) {
        Role::Projector
    } else if any(&["lora", "loras", "dora", "adapter", "adapters", "peft"])
        || lower.ends_with("lora.gguf")
    {
        Role::Lora
    } else if contains(&[
        "imatrix",
        "control_vector",
        "control-vector",
        "controlvector",
        "gguf-vocab",
    ]) || any(&[
        "cvec",
        "cvector",
        "draft",
        "drafter",
        "eagle",
        "eagle3",
        "dflash",
        "dflash2",
        "engram",
        "ngram",
        "dspark",
        "medusa",
        "speculator",
        "vocab",
        "tokenizer",
        "patch",
        "ple",
    ]) || lower.contains("mtp_patch")
        || lower.contains("mtp-patch")
    {
        Role::Companion
    } else {
        Role::Model
    }
}

/// Every complete GGUF in a repository, with split models joined and each one's role.
pub fn candidates(files: &[SearchFile], repo: &str) -> Vec<Candidate> {
    let ignored: Vec<String> = tokens(repo.rsplit('/').next().unwrap_or(repo))
        .into_iter()
        .filter(|word| {
            matches!(
                word.as_str(),
                "draft"
                    | "eagle"
                    | "medusa"
                    | "patch"
                    | "tokenizer"
                    | "vocab"
                    | "dflash"
                    | "dflash2"
                    | "engram"
                    | "ngram"
            )
        })
        .collect();
    let mut found: Vec<Candidate> = Vec::new();
    for file in files.iter().filter(|file| file.filename.ends_with(".gguf")) {
        let (shards, size_bytes) = match shard_of(&file.filename) {
            Some((stem, 1, count)) => {
                let names: Vec<String> = (1..=count)
                    .map(|index| format!("{stem}-{index:05}-of-{count:05}.gguf"))
                    .collect();
                let mut size = 0_u64;
                let mut complete = true;
                for name in &names {
                    match files.iter().find(|item| &item.filename == name) {
                        Some(item) => size = size.saturating_add(item.size_bytes),
                        None => complete = false,
                    }
                }
                if !complete {
                    continue;
                }
                (names, size)
            }
            Some(_) => continue,
            None => (Vec::new(), file.size_bytes),
        };
        let role = if crate::hub::ple_table_filename(&file.filename) {
            Role::Companion
        } else {
            named_role(&file.filename, &ignored)
        };
        found.push(Candidate {
            file: file.filename.clone(),
            shards,
            size_bytes,
            role,
        });
    }
    let mtp = |name: &str| {
        tokens(name)
            .iter()
            .any(|word| word == "mtp" || word == "nextn")
    };
    let largest = found
        .iter()
        .filter(|item| item.role == Role::Model)
        .map(|item| item.size_bytes)
        .max()
        .unwrap_or(0);
    for item in &mut found {
        if item.role == Role::Model && mtp(&item.file) && item.size_bytes < largest / 8 {
            item.role = Role::Companion;
        }
    }
    found
}

fn image_companion(name: &str) -> bool {
    let words = tokens(name);
    let lower = name.to_ascii_lowercase();
    let key = words.concat();
    if ["textencoder", "conditioner"]
        .iter()
        .any(|marker| key.contains(marker))
        || (crate::image_layout::encoder_name(&lower)
            && crate::image_layout::runnable_family(name.rsplit('/').next().unwrap_or(name))
                .is_none())
    {
        return true;
    }
    words.iter().any(|word| {
        matches!(
            word.as_str(),
            "vae"
                | "ae"
                | "encoder"
                | "encoders"
                | "te"
                | "llm"
                | "upsampler"
                | "pup"
                | "clip"
                | "t5"
                | "t5xxl"
                | "umt5"
                | "umt5xxl"
                | "controlnet"
                | "upscaler"
                | "upscale"
        )
    }) || lower.contains("text_encoder")
}

/// Whether a repository holds only helper parts of an image model, or a model
/// that cannot draw a picture from a prompt in this app.
pub(crate) fn unusable_image_repo(repo: &str) -> bool {
    let name = repo.rsplit('/').next().unwrap_or(repo);
    let words = tokens(name);
    let any = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    image_companion(name)
        || any(&[
            "pe",
            "npu",
            "inpaint",
            "inpainting",
            "refiner",
            "layered",
            "control",
            "fill",
            "components",
            "companions",
            "upscalers",
            "prompt",
            "adapter",
        ])
        || (any(&["lora", "loras"]) && !any(&["merged", "merge"]))
}

/// The files of an image repository the app may run.
pub(crate) fn usable_image_files(files: &[SearchFile], repo: &str) -> Vec<Candidate> {
    let owner = repo.replace('/', "-");
    let family = crate::image_layout::runnable_family(&owner);
    candidates(files, repo)
        .into_iter()
        .filter(|item| fits_task(item, Task::Image, repo))
        .filter(|item| {
            family.is_none()
                || crate::image_layout::runnable_family(&format!(
                    "{owner}-{}",
                    item.file.replace('/', "-")
                )) == family
        })
        .collect()
}

pub fn fits_task(item: &Candidate, task: Task, repo: &str) -> bool {
    match task {
        Task::Lora => item.role == Role::Lora,
        Task::Projector => item.role == Role::Projector,
        Task::Image => {
            item.role == Role::Model
                && (!image_companion(&item.file)
                    || image_companion(repo.rsplit('/').next().unwrap_or(repo)))
        }
        Task::Embedding | Task::Chat | Task::Vision | Task::Tools | Task::Reasoning => {
            item.role == Role::Model && !tokens(&item.file).iter().any(|word| word == "reranker")
        }
    }
}

/// Quantization names from most to least specific, with a quality score in hundredths of a bit.
const QUANTS: &[(&str, u32)] = &[
    ("IQ1_S", 150),
    ("IQ1_M", 170),
    ("TQ1_0", 160),
    ("IQ2_XXS", 210),
    ("IQ2_XS", 230),
    ("IQ2_S", 250),
    ("IQ2_M", 270),
    ("Q2_K_XL", 300),
    ("Q2_K_L", 295),
    ("Q2_K_S", 260),
    ("Q2_K", 280),
    ("IQ3_XXS", 310),
    ("IQ3_XS", 330),
    ("IQ3_S", 345),
    ("IQ3_M", 365),
    ("Q3_K_XL", 390),
    ("Q3_K_S", 335),
    ("Q3_K_M", 360),
    ("Q3_K_L", 375),
    ("Q3_K", 360),
    ("IQ4_XS", 425),
    ("IQ4_NL", 435),
    ("Q4_K_XL", 470),
    ("Q4_K_S", 440),
    ("Q4_K_M", 450),
    ("Q4_K_L", 460),
    ("Q4_K", 450),
    ("Q4_0_4_4", 400),
    ("Q4_0_4_8", 400),
    ("Q4_0_8_8", 400),
    ("Q4_0", 410),
    ("Q4_1", 415),
    ("MXFP4", 420),
    ("NVFP4", 420),
    ("Q5_K_XL", 560),
    ("Q5_K_S", 520),
    ("Q5_K_M", 540),
    ("Q5_K_L", 550),
    ("Q5_K", 540),
    ("Q5_0", 505),
    ("Q5_1", 510),
    ("Q6_K_XL", 630),
    ("Q6_K_L", 620),
    ("Q6_K", 600),
    ("Q8_K_XL", 820),
    ("Q8_K", 810),
    ("Q8_0", 800),
    ("BF16", 1600),
    ("FP16", 1600),
    ("F16", 1600),
    ("FP8", 790),
    ("F32", 3200),
    ("FP32", 3200),
    ("2BIT", 280),
    ("3BIT", 360),
    ("4BIT", 450),
    ("5BIT", 540),
    ("6BIT", 600),
    ("8BIT", 800),
];

/// Finds a quantization that stands on its own in a file name.
fn find_quant(name: &str) -> Option<(&'static str, u32)> {
    let base = name.rsplit('/').next().unwrap_or(name).to_ascii_uppercase();
    let whole = name.to_ascii_uppercase();
    for text in [&base, &whole] {
        let mut best: Option<(&'static str, u32)> = None;
        for &(quant, score) in QUANTS {
            let bounded = text.match_indices(quant).any(|(at, _)| {
                let before = text[..at].chars().next_back();
                let after = text[at + quant.len()..].chars().next();
                !before.is_some_and(|ch| ch.is_ascii_alphanumeric())
                    && !after.is_some_and(|ch| ch.is_ascii_alphanumeric())
            });
            if bounded && best.is_none_or(|(known, _)| quant.len() > known.len()) {
                best = Some((quant, score));
            }
        }
        if best.is_some() {
            return best;
        }
    }
    None
}

pub fn quant_name(name: &str) -> String {
    find_quant(name)
        .map(|(quant, _)| quant.to_ascii_lowercase().replace("bit", "-bit"))
        .unwrap_or_default()
}

/// The quality beyond which a larger file adds little for this task.
fn ceiling(task: Task) -> u32 {
    match task {
        Task::Chat | Task::Vision | Task::Tools => 630,
        Task::Reasoning | Task::Image | Task::Embedding => 820,
        Task::Lora | Task::Projector => 1600,
    }
}

/// A small bonus for a file whose name matches the task.
fn affinity(name: &str, task: Task) -> u32 {
    let words = tokens(name);
    let marks: &[&str] = match task {
        Task::Chat => &["instruct", "chat", "it"],
        Task::Vision => &["vl", "vision", "instruct"],
        Task::Tools => &["tool", "tools", "function", "instruct"],
        Task::Reasoning => &["thinking", "reasoning", "r1"],
        Task::Image => &["turbo", "lightning", "distilled", "schnell", "dev"],
        Task::Embedding => &["embed", "embedding", "retrieval"],
        Task::Lora | Task::Projector => {
            return u32::from(find_quant(name).is_some_and(|(q, _)| q == "F16" || q == "FP16"))
        }
    };
    u32::from(words.iter().any(|word| marks.contains(&word.as_str())))
}

fn qualities(options: &[DownloadOption]) -> Vec<u32> {
    let known: Vec<Option<u32>> = options
        .iter()
        .map(|option| find_quant(&option.label).map(|(_, score)| score))
        .collect();
    let reference = options
        .iter()
        .zip(&known)
        .filter(|(option, _)| option.size_bytes > 0)
        .find_map(|(option, score)| score.map(|score| (option.size_bytes, score)));
    let largest = options
        .iter()
        .map(|option| option.size_bytes)
        .max()
        .unwrap_or(0);
    options
        .iter()
        .zip(&known)
        .map(|(option, score)| {
            score.unwrap_or_else(|| {
                let (size, base) = reference.unwrap_or((largest, 800));
                if size == 0 || option.size_bytes == 0 {
                    return 450;
                }
                ((base as u128 * option.size_bytes as u128) / size as u128).min(3200) as u32
            })
        })
        .collect()
}

/// The file nearest 4-bit quality, used when no file and no memory are given.
pub fn default_index(options: &[DownloadOption]) -> Option<usize> {
    let quality = qualities(options);
    (0..options.len()).min_by_key(|&index| (quality[index].abs_diff(450), index))
}

/// The best file for this task that this computer runs comfortably.
pub fn recommended_index(options: &[DownloadOption], task: Task) -> Option<usize> {
    let quality = qualities(options);
    let pool: Vec<usize> = (0..options.len())
        .filter(|&index| options[index].fit == "fits")
        .collect();
    let limit = ceiling(task);
    let within: Vec<usize> = pool
        .iter()
        .copied()
        .filter(|&index| quality[index] <= limit && quality[index] >= 400)
        .collect();
    if within.is_empty() {
        let above: Vec<usize> = pool
            .iter()
            .copied()
            .filter(|&index| quality[index] > limit)
            .collect();
        if !above.is_empty() {
            return above
                .into_iter()
                .min_by_key(|&index| (quality[index], options[index].size_bytes));
        }
    }
    let pool = if within.is_empty() { pool } else { within };
    pool.into_iter().max_by_key(|&index| {
        let option = &options[index];
        (
            quality[index],
            affinity(&option.label, task),
            std::cmp::Reverse(option.size_bytes),
            std::cmp::Reverse(index),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64) -> SearchFile {
        SearchFile {
            filename: name.into(),
            size_bytes: size,
        }
    }

    fn option(name: &str, size: u64, fit: &str) -> DownloadOption {
        DownloadOption {
            file: Some(name.into()),
            label: name.into(),
            quant: quant_name(name),
            format: ModelFormat::Gguf,
            size_bytes: size,
            recommended: false,
            fit: fit.into(),
        }
    }

    fn best(list: &[(&str, u64, &str)], task: Task) -> String {
        let options: Vec<_> = list.iter().map(|(n, s, f)| option(n, *s, f)).collect();
        options[recommended_index(&options, task).unwrap()]
            .label
            .clone()
    }

    #[test]
    fn tells_models_from_their_parts() {
        let names = [
            ("Qwen4-35B-A3B-abliterated-P3-LoRA-r2-F16.gguf", Role::Lora),
            ("gguf_lora-f16.gguf", Role::Lora),
            ("chatlora.gguf", Role::Lora),
            ("flora-Q4_K_M.gguf", Role::Model),
            ("mmproj-BF16.gguf", Role::Projector),
            ("model.imatrix.gguf", Role::Companion),
            ("mtp_patch/x.gguf", Role::Companion),
            ("style-control-vector.gguf", Role::Companion),
            ("Qwen4-PLE-Q4.gguf", Role::Companion),
            ("engram/Qwen4-engram-Q8_0.gguf", Role::Companion),
            ("ngram/Qwen4-ngram-IQ4_NL.gguf", Role::Companion),
            ("dflash2/Qwen4-Dflash2-Q8_0.gguf", Role::Companion),
        ];
        let files: Vec<_> = names.iter().map(|(name, _)| file(name, 100)).collect();
        let found = candidates(&files, "a/b");
        for ((name, role), item) in names.iter().zip(&found) {
            assert_eq!(item.role, *role, "{name}");
        }
        let found = candidates(
            &[
                file("model-Q8_0.gguf", 1000),
                file("mtp-model-Q8_0.gguf", 50),
                file("model-draft-Q8_0.gguf", 900),
            ],
            "a/b",
        );
        assert_eq!(found[1].role, Role::Companion);
        assert_eq!(found[2].role, Role::Companion);
        assert_eq!(
            candidates(&[file("draft-x.gguf", 1)], "a/draft-model")[0].role,
            Role::Model
        );
    }

    #[test]
    fn joins_complete_split_models() {
        let found = candidates(
            &[
                file("q/m-Q4_K_M-00001-of-00002.gguf", 10),
                file("q/m-Q4_K_M-00002-of-00002.gguf", 5),
                file("n-00001-of-00002.gguf", 5),
            ],
            "a/b",
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].size_bytes, 15);
        assert_eq!(found[0].shards.len(), 2);
        assert!(shard_of("a-x-of-2.gguf").is_none());
        assert!(shard_of("a-00003-of-00002.gguf").is_none());
    }

    #[test]
    fn matches_files_to_tasks() {
        let item = |name: &str| candidates(&[file(name, 1)], "a/b").remove(0);
        assert!(fits_task(&item("vae-f16.gguf"), Task::Chat, "a/b"));
        assert!(!fits_task(&item("vae-f16.gguf"), Task::Image, "a/b"));
        assert!(fits_task(&item("t5xxl-q8_0.gguf"), Task::Image, "a/t5xxl"));
        assert!(!fits_task(&item("xtext_encoders.gguf"), Task::Image, "a/b"));
        assert!(fits_task(&item("flux-Q8_0.gguf"), Task::Image, "a/b"));
        assert!(!fits_task(
            &item("bge-reranker.gguf"),
            Task::Embedding,
            "a/b"
        ));
        assert!(fits_task(&item("my-lora.gguf"), Task::Lora, "a/b"));
        assert!(fits_task(&item("mmproj.gguf"), Task::Projector, "a/b"));
        assert_eq!(task_named(Some("mmproj")), Some(Task::Projector));
        assert_eq!(task_named(Some("all")), None);
    }

    #[test]
    fn keeps_image_models_and_leaves_out_their_parts() {
        for part in [
            "Qwen2.5-VL-7B/Qwen2.5-VL-7B-Instruct.Q4_K_M.gguf",
            "Qwen3-4B-Q4_K_S.gguf",
            "llm.gguf",
            "ae-f16.gguf",
            "Sakura-TextEncoder-4bit.gguf",
            "text_encoders/model.gguf",
        ] {
            let item = candidates(&[file(part, 1)], "a/Z-Image").remove(0);
            assert!(!fits_task(&item, Task::Image, "a/Z-Image"), "{part}");
        }
        for repo in [
            "a/FLUX-3-TE-GGUF",
            "a/flux-3-pup-GGUF",
            "a/sd-inpainting",
            "a/art-lora",
        ] {
            assert!(unusable_image_repo(repo), "{repo}");
        }
        assert!(!unusable_image_repo("a/art-lora-merged"));
        assert!(!unusable_image_repo("a/Z-Image-Turbo-GGUF"));
        let files = [file("v1/model-Q4_0.gguf", 1), file("9b-Q8_0.gguf", 2)];
        let usable = usable_image_files(&files, "a/FLUX.2-klein-4B");
        assert_eq!(usable.len(), 1);
        assert_eq!(usable[0].file, "v1/model-Q4_0.gguf");
    }

    #[test]
    fn reads_quantizations() {
        assert_eq!(
            quant_name("UD-Q4_K_XL/model-UD-Q4_K_XL-00001-of-00002.gguf"),
            "q4_k_xl"
        );
        assert_eq!(quant_name("model.BF16.gguf"), "bf16");
        assert_eq!(quant_name("Qwen-4bit"), "4-bit");
        assert_eq!(quant_name("Q6_K/model.gguf"), "q6_k");
        assert_eq!(quant_name("plain.gguf"), "");
    }

    #[test]
    fn recommends_the_best_fit_for_the_task() {
        let list = [
            ("m-Q2_K.gguf", 20, "fits"),
            ("m-Q4_K_M.gguf", 40, "fits"),
            ("m-Q6_K.gguf", 60, "fits"),
            ("m-Q8_0.gguf", 80, "fits"),
            ("m-F16.gguf", 160, "fits"),
        ];
        assert_eq!(best(&list, Task::Chat), "m-Q6_K.gguf");
        assert_eq!(best(&list, Task::Image), "m-Q8_0.gguf");
        assert_eq!(best(&list, Task::Lora), "m-F16.gguf");
        assert_eq!(best(&list[..2], Task::Vision), "m-Q4_K_M.gguf");
        assert_eq!(
            best(
                &[("m-Q2_K.gguf", 2, "fits"), ("m-F16.gguf", 9, "fits")],
                Task::Tools
            ),
            "m-F16.gguf"
        );
        assert_eq!(
            best(
                &[("m-Q2_K.gguf", 2, "fits"), ("m-Q3_K_M.gguf", 3, "fits")],
                Task::Chat
            ),
            "m-Q3_K_M.gguf"
        );
        let tight = [
            option("a-Q8_0.gguf", 9, "tight"),
            option("a-Q4_0.gguf", 8, "tight"),
        ];
        assert_eq!(recommended_index(&tight, Task::Chat), None);
        let unknown = [
            option("a-Q8_0.gguf", 9, "unknown"),
            option("a-Q4_K_M.gguf", 8, "unknown"),
        ];
        assert_eq!(recommended_index(&unknown, Task::Embedding), None);
        assert_eq!(default_index(&unknown), Some(1));
        assert_eq!(
            best(
                &[("plain.gguf", 50, "fits"), ("a-Q2_K.gguf", 30, "fits")],
                Task::Chat
            ),
            "plain.gguf"
        );
        assert_eq!(
            best(
                &[("x.gguf", 0, "fits"), ("y-instruct.gguf", 0, "fits")],
                Task::Chat
            ),
            "y-instruct.gguf"
        );
        assert_eq!(
            best(
                &[
                    ("x-Q4_K_M.gguf", 5, "fits"),
                    ("y-thinking-Q4_K_M.gguf", 6, "fits")
                ],
                Task::Reasoning
            ),
            "y-thinking-Q4_K_M.gguf"
        );
        assert_eq!(
            best(
                &[("x-BF16.gguf", 5, "fits"), ("x-F16.gguf", 5, "fits")],
                Task::Projector
            ),
            "x-F16.gguf"
        );
        assert_eq!(
            best(
                &[("x.gguf", 3, "fits"), ("y.gguf", 2, "fits")],
                Task::Embedding
            ),
            "x.gguf"
        );
        assert_eq!(
            recommended_index(&[option("a.gguf", 1, "too_large")], Task::Chat),
            None
        );
    }
}
