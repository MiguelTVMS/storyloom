use std::env;

use storyloom_core::hardware::DeviceChoice;
use storyloom_core::i18n;
use storyloom_core::{logging, paths::AppPaths};
use storyloom_core::{GenerateRequest, Runtime, SMOKE_MODEL_ID};

fn main() {
    storyloom_core::scheduler::enable();
    let args: Vec<_> = env::args().skip(1).collect();
    let paths = AppPaths::resolve().ok();
    let command = match args.first().map(String::as_str) {
        None | Some("--help" | "help") => "help",
        Some(
            name @ ("status" | "detect" | "device" | "appearance" | "language" | "runners"
            | "models" | "generate" | "image" | "audio" | "attach" | "transcribe"
            | "profiles" | "setups" | "chats" | "memories" | "stop" | "mock" | "smoke"),
        ) => name,
        Some(_) => "unknown_command",
    };
    let log = paths
        .as_ref()
        .map(|paths| logging::Operation::start(paths, "cli", command, Some(&args)));
    let result = run(&args);
    if let Some(log) = log {
        log.finish(&result);
    }
    if let Err(err) = result {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    match args.first().map(String::as_str) {
        None | Some("help") | Some("--help") => {
            print_help();
            Ok(())
        }
        Some("status") => write_json(&runtime.status().map_err(|err| err.to_string())?),
        Some("detect") => print_json(&runtime.hardware()),
        Some("device") => {
            let choice = args
                .get(1)
                .ok_or_else(|| "usage: storyloom device auto|cpu|gpu".to_string())?;
            let parsed = DeviceChoice::parse(choice).map_err(|err| err.to_string())?;
            write_json(&runtime.set_device(parsed).map_err(|err| err.to_string())?)
        }
        Some("appearance") => {
            let choice = args.get(1).ok_or_else(|| {
                "usage: storyloom appearance auto|light|dark|system|ocean|porcelain".to_string()
            })?;
            let settings = runtime.set_theme(choice).map_err(|err| err.to_string())?;
            print_json(&serde_json::json!({
                "theme": settings.theme,
                "resolved": storyloom_core::resolve_theme(&settings.theme, storyloom_core::os_prefers_dark()),
            }))
        }
        Some("language") => {
            let choice = args
                .get(1)
                .ok_or_else(|| format!("usage: storyloom language {}", language_choices()))?;
            let settings = runtime
                .set_language(choice)
                .map_err(|err| err.to_string())?;
            print_json(&serde_json::json!({
                "language": settings.language,
                "resolved": storyloom_core::resolve_language(&settings.language, &storyloom_core::os_language()),
            }))
        }
        Some("runners") => match args.get(1).map(String::as_str) {
            Some("install") => {
                let id = args
                    .get(2)
                    .ok_or_else(|| "usage: storyloom runners install <id>".to_string())?;
                print_json(&runtime.install_runner(id).map_err(|err| err.to_string())?)
            }
            _ => print_json(&runtime.status().map_err(|err| err.to_string())?.runners),
        },
        Some("models") => match args.get(1).map(String::as_str) {
            Some("download") => {
                if let Some(repo) = flag_value(args, "--repo") {
                    eprintln!("{HF_NOTICE}");
                    print_json(
                        &runtime
                            .download_hub_model(&repo, flag_value(args, "--file").as_deref())
                            .map_err(|err| err.to_string())?,
                    )
                } else {
                    let id = args
                        .get(2)
                        .cloned()
                        .unwrap_or_else(|| SMOKE_MODEL_ID.to_string());
                    print_json(&runtime.download_model(&id).map_err(|err| err.to_string())?)
                }
            }
            Some("search") => {
                let query = search_query(args);
                if query.trim().is_empty() {
                    return Err("usage: storyloom models search <query> [--format gguf|mlx]".into());
                }
                eprintln!("{HF_NOTICE}");
                let format = match flag_value(args, "--format").as_deref() {
                    Some("gguf") => Some(storyloom_core::ModelFormat::Gguf),
                    Some("mlx") => Some(storyloom_core::ModelFormat::Mlx),
                    Some(other) => return Err(format!("unknown format: {other}")),
                    None => None,
                };
                print_json(
                    &runtime
                        .search_models(storyloom_core::hub::SearchRequest {
                            query,
                            format,
                            ..storyloom_core::hub::SearchRequest::default()
                        })
                        .map_err(|err| err.to_string())?,
                )
            }
            Some("installed") => print_json(
                &runtime
                    .list_installed_models()
                    .map_err(|err| err.to_string())?,
            ),
            _ => print_json(&runtime.status().map_err(|err| err.to_string())?.models),
        },
        Some("generate") => {
            let prompt = flag_value(args, "--prompt").unwrap_or_else(|| "Hello".into());
            let request = GenerateRequest {
                prompt,
                model_id: flag_value(args, "--model"),
                image_path: flag_value(args, "--image"),
            };
            if args.iter().any(|arg| arg == "--stream") {
                let result = runtime
                    .generate_stream(request, |chunk| {
                        let line = serde_json::json!({ "chunk": chunk });
                        println!("{line}");
                        Ok(())
                    })
                    .map_err(|err| err.to_string())?;
                print_json(&serde_json::json!({ "done": result }))
            } else {
                print_json(&runtime.generate(request).map_err(|err| err.to_string())?)
            }
        }
        Some("image") => {
            let prompt = flag_value(args, "--prompt")
                .unwrap_or_else(|| "a small red apple on a wooden table, photo".into());
            print_json(
                &runtime
                    .generate_image(storyloom_core::MediaRequest {
                        prompt,
                        model_id: flag_value(args, "--model"),
                        image_path: flag_value(args, "--image"),
                        strength: None,
                        negative: None,
                        persona_reference: false,
                        references: Vec::new(),
                    })
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("audio") => {
            let prompt = flag_value(args, "--text")
                .or_else(|| flag_value(args, "--prompt"))
                .unwrap_or_else(|| "Hello from local audio generation.".into());
            print_json(
                &runtime
                    .generate_audio(storyloom_core::MediaRequest {
                        prompt,
                        image_path: None,
                        model_id: flag_value(args, "--model"),
                        strength: None,
                        negative: None,
                        persona_reference: false,
                        references: Vec::new(),
                    })
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("attach") => {
            let path = flag_value(args, "--file")
                .ok_or_else(|| "usage: storyloom attach --file <path>".to_string())?;
            print_json(&runtime.attach_file(&path).map_err(|err| err.to_string())?)
        }
        Some("transcribe") => {
            let path = flag_value(args, "--file")
                .ok_or_else(|| "usage: storyloom transcribe --file <path>".to_string())?;
            print_json(&runtime.transcribe(&path).map_err(|err| err.to_string())?)
        }
        Some("profiles") => profiles_command(&runtime, args),
        Some("setups") => setups_command(&runtime, args),
        Some("chats") => chats_command(&runtime, args),
        Some("memories") => memories_command(&runtime, args),
        Some("stop") => {
            runtime.request_stop().map_err(|err| err.to_string())?;
            print_json(&serde_json::json!({ "stopped": true }))
        }
        Some("mock") => write_json(&runtime.enable_mocks().map_err(|err| err.to_string())?),
        Some("smoke") => print_json(&runtime.prepare_smoke().map_err(|err| err.to_string())?),
        Some(other) => Err(format!("unknown command: {other}")),
    }
}

const HF_NOTICE: &str = "Hugging Face search and download fetch model files from the network. Local chat stays on this machine after the model is present.";

fn profiles_command(runtime: &Runtime, args: &[String]) -> Result<(), String> {
    match args.get(1).map(String::as_str) {
        Some("save") => {
            let kind = match flag_value(args, "--kind").as_deref() {
                Some("user") => Some(storyloom_core::ProfileKind::User),
                Some("ai") => Some(storyloom_core::ProfileKind::Ai),
                Some(other) => return Err(format!("unknown profile kind: {other}")),
                None => None,
            };
            let name = flag_value(args, "--name").ok_or_else(|| {
                "usage: storyloom profiles save --kind user|ai --name <name>".to_string()
            })?;
            let profile = runtime
                .save_profile(storyloom_core::ProfileDraft {
                    id: flag_value(args, "--id"),
                    kind,
                    name,
                    physical_features: flag_value(args, "--features").unwrap_or_default(),
                    description: flag_value(args, "--description").unwrap_or_default(),
                    tone: flag_value(args, "--tone").unwrap_or_default(),
                    story: flag_value(args, "--story").unwrap_or_default(),
                    limits: flag_value(args, "--limits").unwrap_or_default(),
                    example_lines: flag_value(args, "--examples").unwrap_or_default(),
                    relationship: flag_value(args, "--relationship").unwrap_or_default(),
                    speaking_style: flag_value(args, "--style").unwrap_or_default(),
                    art_style: flag_value(args, "--art-style").unwrap_or_default(),
                    avatar_path: None,
                    model_setup_id: flag_value(args, "--setup"),
                    keep_own_memory: args.iter().any(|arg| arg == "--keep-memory"),
                    ..storyloom_core::ProfileDraft::default()
                })
                .map_err(|err| err.to_string())?;
            let profile = if let Some(avatar) = flag_value(args, "--avatar") {
                runtime
                    .set_profile_avatar(&profile.id, &avatar)
                    .map_err(|err| err.to_string())?
            } else {
                profile
            };
            print_json(&profile)
        }
        Some("copy") => {
            let id = flag_value(args, "--id")
                .ok_or_else(|| "usage: storyloom profiles copy --id <id>".to_string())?;
            print_json(&runtime.copy_profile(&id).map_err(|err| err.to_string())?)
        }
        Some("link") => {
            let id = flag_value(args, "--id").ok_or_else(|| {
                "usage: storyloom profiles link --id <ai-profile> [--setup <id>]".to_string()
            })?;
            print_json(
                &runtime
                    .link_profile_setup(&id, flag_value(args, "--setup").as_deref())
                    .map_err(|err| err.to_string())?,
            )
        }
        None | Some("list") => print_json(&runtime.list_profiles().map_err(|err| err.to_string())?),
        Some(other) => Err(format!("unknown profiles command: {other}")),
    }
}

fn setups_command(runtime: &Runtime, args: &[String]) -> Result<(), String> {
    match args.get(1).map(String::as_str) {
        Some("save") => {
            let name = flag_value(args, "--name").ok_or_else(|| {
                "usage: storyloom setups save --name <name> --model <id>".to_string()
            })?;
            let model_id = flag_value(args, "--model").ok_or_else(|| {
                "usage: storyloom setups save --name <name> --model <id>".to_string()
            })?;
            print_json(
                &runtime
                    .save_setup(storyloom_core::ModelSetupDraft {
                        id: flag_value(args, "--id"),
                        name,
                        model_id,
                        temperature: parse_flag(args, "--temperature")?,
                        top_p: parse_flag(args, "--top-p")?,
                        top_k: parse_flag(args, "--top-k")?,
                        max_tokens: parse_flag(args, "--max-tokens")?,
                        context_length: parse_flag(args, "--context")?,
                        summarization: flag_bool(args, "--summarization"),
                        memory_extraction: flag_bool(args, "--memory-extraction"),
                        embedding_search: flag_bool(args, "--embedding-search"),
                        history_fallback: flag_bool(args, "--history-fallback"),
                        compression_prompt: flag_value(args, "--compression-prompt"),
                        memory_model_id: flag_value(args, "--memory-model"),
                        embedding_model_id: flag_value(args, "--embedding-model"),
                        write_history_finds: flag_bool(args, "--write-history-finds"),
                        gpu_id: flag_value(args, "--gpu"),
                    })
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("copy") => {
            let id = flag_value(args, "--id")
                .ok_or_else(|| "usage: storyloom setups copy --id <id>".to_string())?;
            print_json(&runtime.copy_setup(&id).map_err(|err| err.to_string())?)
        }
        Some("delete") => {
            let id = flag_value(args, "--id")
                .ok_or_else(|| "usage: storyloom setups delete --id <id>".to_string())?;
            runtime.delete_setup(&id).map_err(|err| err.to_string())?;
            print_json(&serde_json::json!({ "deleted": id }))
        }
        None | Some("list") => print_json(&runtime.list_setups().map_err(|err| err.to_string())?),
        Some(other) => Err(format!("unknown setups command: {other}")),
    }
}

fn chats_command(runtime: &Runtime, args: &[String]) -> Result<(), String> {
    match args.get(1).map(String::as_str) {
        Some("start") => {
            let user = flag_value(args, "--user")
                .ok_or_else(|| "usage: storyloom chats start --user <id> --ai <id>".to_string())?;
            let ai = flag_value(args, "--ai")
                .ok_or_else(|| "usage: storyloom chats start --user <id> --ai <id>".to_string())?;
            print_json(
                &runtime
                    .start_chat(&user, &ai)
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("show") => {
            let id = flag_value(args, "--id")
                .ok_or_else(|| "usage: storyloom chats show --id <id>".to_string())?;
            print_json(&runtime.chat(&id).map_err(|err| err.to_string())?)
        }
        Some("rename") => {
            let id = flag_value(args, "--id").ok_or_else(|| {
                "usage: storyloom chats rename --id <id> --name <name>".to_string()
            })?;
            let name = flag_value(args, "--name").ok_or_else(|| {
                "usage: storyloom chats rename --id <id> --name <name>".to_string()
            })?;
            print_json(
                &runtime
                    .rename_chat(&id, &name)
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("send") => {
            let id = flag_value(args, "--id").ok_or_else(|| {
                "usage: storyloom chats send --id <id> --text <message>".to_string()
            })?;
            let text = flag_value(args, "--text").ok_or_else(|| {
                "usage: storyloom chats send --id <id> --text <message>".to_string()
            })?;
            if args.iter().any(|arg| arg == "--stream") {
                let chat = runtime
                    .send_chat_stream(&id, &text, |chunk| {
                        let line = serde_json::json!({ "chunk": chunk });
                        println!("{line}");
                        Ok(())
                    })
                    .map_err(|err| err.to_string())?;
                print_json(&serde_json::json!({ "done": chat }))
            } else {
                print_json(
                    &runtime
                        .send_chat(&id, &text)
                        .map_err(|err| err.to_string())?,
                )
            }
        }
        Some("edit") => {
            let id = flag_value(args, "--id").ok_or_else(|| {
                "usage: storyloom chats edit --id <id> --message <id> --text <message>".to_string()
            })?;
            let message_id = flag_value(args, "--message").ok_or_else(|| {
                "usage: storyloom chats edit --id <id> --message <id> --text <message>".to_string()
            })?;
            let text = flag_value(args, "--text").ok_or_else(|| {
                "usage: storyloom chats edit --id <id> --message <id> --text <message>".to_string()
            })?;
            print_json(
                &runtime
                    .edit_message(&id, &message_id, &text)
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("rollback") => {
            let id = flag_value(args, "--id").ok_or_else(|| {
                "usage: storyloom chats rollback --id <id> --message <id>".to_string()
            })?;
            let message_id = flag_value(args, "--message").ok_or_else(|| {
                "usage: storyloom chats rollback --id <id> --message <id>".to_string()
            })?;
            print_json(
                &runtime
                    .rollback_chat(&id, &message_id)
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("branch") => {
            let id = flag_value(args, "--id").ok_or_else(|| {
                "usage: storyloom chats branch --id <id> --message <id>".to_string()
            })?;
            let message_id = flag_value(args, "--message").ok_or_else(|| {
                "usage: storyloom chats branch --id <id> --message <id>".to_string()
            })?;
            print_json(
                &runtime
                    .branch_chat(&id, &message_id)
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("regenerate") => {
            let id = flag_value(args, "--id").ok_or_else(|| {
                "usage: storyloom chats regenerate --id <id> [--message <id>] [--stream]"
                    .to_string()
            })?;
            let message_id = flag_value(args, "--message");
            if args.iter().any(|arg| arg == "--stream") {
                let chat = runtime
                    .regenerate_chat_stream(&id, message_id.as_deref(), |chunk| {
                        let line = serde_json::json!({ "chunk": chunk });
                        println!("{line}");
                        Ok(())
                    })
                    .map_err(|err| err.to_string())?;
                print_json(&serde_json::json!({ "done": chat }))
            } else {
                print_json(
                    &runtime
                        .regenerate_chat(&id, message_id.as_deref())
                        .map_err(|err| err.to_string())?,
                )
            }
        }
        Some("search") => {
            let query = flag_value(args, "--query").ok_or_else(|| {
                "usage: storyloom chats search --query <text> [--id <chat>]".to_string()
            })?;
            print_json(
                &runtime
                    .search_history(flag_value(args, "--id").as_deref(), &query)
                    .map_err(|err| err.to_string())?,
            )
        }
        None | Some("list") => print_json(&runtime.list_chats().map_err(|err| err.to_string())?),
        Some(other) => Err(format!("unknown chats command: {other}")),
    }
}

fn memories_command(runtime: &Runtime, args: &[String]) -> Result<(), String> {
    match args.get(1).map(String::as_str) {
        Some("save") => {
            let text = flag_value(args, "--text").ok_or_else(|| {
                "usage: storyloom memories save --chat <id> --text <text>".to_string()
            })?;
            print_json(
                &runtime
                    .save_memory(storyloom_core::MemoryDraft {
                        id: flag_value(args, "--id"),
                        chat_id: flag_value(args, "--chat"),
                        persona_id: flag_value(args, "--persona"),
                        scope: flag_value(args, "--scope"),
                        kind: flag_value(args, "--kind"),
                        text,
                        pinned: if args.iter().any(|arg| arg == "--pinned") {
                            Some(true)
                        } else {
                            None
                        },
                        source_message_ids: None,
                    })
                    .map_err(|err| err.to_string())?,
            )
        }
        Some("delete") => {
            let id = flag_value(args, "--id")
                .ok_or_else(|| "usage: storyloom memories delete --id <id>".to_string())?;
            runtime.delete_memory(&id).map_err(|err| err.to_string())?;
            print_json(&serde_json::json!({ "deleted": id }))
        }
        Some("persona") => {
            let id = flag_value(args, "--id").ok_or_else(|| {
                "usage: storyloom memories persona --id <id> --persona <id>".to_string()
            })?;
            let persona = flag_value(args, "--persona").ok_or_else(|| {
                "usage: storyloom memories persona --id <id> --persona <id>".to_string()
            })?;
            print_json(
                &runtime
                    .mark_memory_persona(&id, &persona)
                    .map_err(|err| err.to_string())?,
            )
        }
        None | Some("list") => {
            let chat = flag_value(args, "--chat")
                .ok_or_else(|| "usage: storyloom memories list --chat <id>".to_string())?;
            print_json(
                &runtime
                    .list_memories(&chat)
                    .map_err(|err| err.to_string())?,
            )
        }
        Some(other) => Err(format!("unknown memories command: {other}")),
    }
}

fn flag_bool(args: &[String], flag: &str) -> Option<bool> {
    if args.iter().any(|arg| arg == flag) {
        Some(true)
    } else if args.iter().any(|arg| {
        arg == &format!("{flag}=false") || arg == &format!("--no-{}", flag.trim_start_matches("--"))
    }) {
        Some(false)
    } else {
        None
    }
}

fn parse_flag<T: std::str::FromStr>(args: &[String], flag: &str) -> Result<Option<T>, String> {
    match flag_value(args, flag) {
        Some(value) => value
            .parse()
            .map(Some)
            .map_err(|_| format!("{flag} must be a number")),
        None => Ok(None),
    }
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].clone())
}

fn search_query(args: &[String]) -> String {
    let mut parts = Vec::new();
    let mut skip_next = false;
    for arg in args.iter().skip(2) {
        if skip_next {
            skip_next = false;
            continue;
        }
        if arg == "--format" {
            skip_next = true;
            continue;
        }
        if arg.starts_with("--") {
            continue;
        }
        parts.push(arg.as_str());
    }
    parts.join(" ")
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    write_json(value)?;
    if let Ok(paths) = AppPaths::resolve() {
        logging::event(
            &paths,
            "cli",
            "output",
            logging::LogLevel::Info,
            "success",
            Some(value),
        );
    }
    Ok(())
}

fn write_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|err| err.to_string())?;
    println!("{text}");
    Ok(())
}

fn language_choices() -> String {
    ["auto", "system"]
        .into_iter()
        .chain(i18n::ids())
        .collect::<Vec<_>>()
        .join("|")
}

fn print_help() {
    println!(
        "storyloom status
storyloom detect
storyloom device auto|cpu|gpu
storyloom appearance auto|light|dark|system|ocean|porcelain
storyloom language {languages}
storyloom runners
storyloom runners install llama.cpp|mlx|stable-diffusion.cpp|kokoro|mflux|mock
storyloom models
storyloom models installed
storyloom models search <query> [--format gguf|mlx]
storyloom models download [id]
storyloom models download --repo <owner/name> [--file <gguf>]
storyloom generate --prompt <text> [--model <id>] [--image <path>] [--stream]
storyloom image --prompt <text> [--model <id>]
storyloom audio --text <text> [--model <id>]
storyloom attach --file <path>
storyloom transcribe --file <path>
storyloom profiles
storyloom profiles save --kind user|ai --name <name> [--id <id>] [--features <text>] [--description <text>] [--tone <text>] [--story <text>] [--limits <text>] [--examples <text>] [--relationship <text>] [--style <text>] [--setup <id>] [--avatar <path>] [--keep-memory]
storyloom profiles copy --id <id>
storyloom profiles link --id <ai-profile> [--setup <id>]
storyloom setups
storyloom setups save --name <name> --model <id> [--id <id>] [--temperature <n>] [--top-p <n>] [--max-tokens <n>] [--context <n>] [--summarization] [--memory-extraction] [--embedding-search] [--history-fallback] [--compression-prompt <text>]
storyloom setups copy --id <id>
storyloom setups delete --id <id>
storyloom memories list --chat <id>
storyloom memories save --chat <id> --text <text> [--kind fact|scene] [--scope chat|persona] [--persona <id>] [--pinned]
storyloom memories delete --id <id>
storyloom chats
storyloom chats start --user <id> --ai <id>
storyloom chats show --id <id>
storyloom chats rename --id <id> --name <name>
storyloom chats send --id <id> --text <message> [--stream]
storyloom chats search --query <text> [--id <chat>]
storyloom chats edit --id <id> --message <id> --text <message>
storyloom chats regenerate --id <id> [--message <id>] [--stream]
storyloom chats branch --id <id> --message <id>
storyloom chats rollback --id <id> --message <id>
storyloom stop
storyloom mock
storyloom smoke",
        languages = language_choices()
    );
}
