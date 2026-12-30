# Storyloom

Storyloom is a local-first desktop app for **AI roleplay, character chat, and interactive storytelling** on macOS, Windows, and Linux. Create characters, bring them together in group chats, and branch a conversation to explore a different ending.

Run local language models with llama.cpp or MLX, generate images and audio, and give characters memories across conversations. Storyloom supports optional external providers and the Model Context Protocol (MCP). You choose your models. No model weights are bundled.

[Run the desktop app](#app) · [Use the CLI](#cli) · [English help](ui/help/en-US/) · [Brazilian Portuguese help](ui/help/pt-BR/) · [Responsible use](#responsible-use)

## Features

- Tauri shell, Rust core, and a small web UI
- User and AI profiles, named model configurations, and one-to-one and group chats stored on this machine
- SQLite chat history, keyword search, optional summaries and memories, and a memory panel
- A gallery on each profile with the images from its chats and new images made from the profile. Gallery records do not depend on the chat
- Runner manager for llama.cpp (GGUF, vision, and speech), MLX-LM and MLX-VLM, stable-diffusion.cpp, MLX-Audio, and optional mflux
- Windows llama.cpp and stable-diffusion.cpp installs use CUDA on NVIDIA GPUs and Vulkan on other GPUs
- Local image generation, local audio generation, image attachments for vision models, and OS speech-to-text for attached audio on macOS and Windows
- Automatic CPU/GPU detection with a manual override
- Chat layout with Ocean dark tokens and Porcelain light tokens, following the OS appearance with a manual override
- Everyday settings stay small. Generation limits adapt to this machine and the selected model. Temperature, sampling, and other advanced values live in the local JSON files
- Format recommendation for the current machine
- Offline generation after a model is present
- Local storage for chats and profiles. Review external model permissions in Settings → Safety.
- Optional conversation models from an API provider or from Claude Code, Codex, and Grok Build, set up in three steps under Models › Conversation
- No telemetry
- Help on the far-left rail under Settings, in English and Brazilian Portuguese, with question-mark links on the less obvious screens

See the [development guide](AGENTS.md) and [help and translation rules](docs/help-rule.md) before contributing.

A model can read the same Markdown help through the local MCP:

```bash
node ui/help-mcp.js
```

The Setup chat opens from the Assistant icon on the far-left rail, in a floating panel or its own window. It uses an internal MCP inside the app to read Help and manage the same app state the screens manage. `find_link` returns the `storyloom://` links that open a part of the app. That MCP stays inside the app unless you turn on Settings > MCP access. External tools on the same computer can then use those controls over Streamable HTTP at `http://127.0.0.1:47652/mcp` with the access token shown there. Web search uses DuckDuckGo by default and can also use Brave Search with a key. Settings > Web search turns it off or chooses the providers.

## Responsible use

Storyloom ships without AI model weights. Users choose third-party models, runners and services and are responsible for the rights and consent needed for their inputs and for how they use and share outputs. Configured online providers, including content guards, can receive and retain requests.

Built-in image checks target sexual or intimate content involving minors, non-consensual intimate imagery, sexual violence and intimate uses of possible real-person reference photos. These rules cannot be disabled in settings. They inspect requests and can miss harmful content. Separate settings block minor character profiles and images of minors by default. Allowing family stories or ordinary child images leaves the sexual and intimate content restrictions in place. The optional guard blocks uncertain classifications by default. Disabling any of these three protections in Settings → Safety requires confirmation on Save and leaves built-in checks and explicit refusals in force.

A fork or a modified copy of the app can remove these local checks. Removing them does not make illegal use lawful. See [LIABILITY.md](LIABILITY.md) for the full notice, which is not legal advice.

## Documentation

- [LIABILITY.md](LIABILITY.md) covers responsible use, third-party forks and the limits of the disclaimer.
- [docs/advanced-settings.md](docs/advanced-settings.md) — advanced JSON settings
- [docs/local-ci.md](docs/local-ci.md) — local test, coverage, and build commands

## CLI

```bash
cargo run -p storyloom-cli -- status
cargo run -p storyloom-cli -- appearance auto
cargo run -p storyloom-cli -- language auto
cargo run -p storyloom-cli -- runners install llama.cpp
cargo run -p storyloom-cli -- runners install mlx
cargo run -p storyloom-cli -- runners install stable-diffusion.cpp
cargo run -p storyloom-cli -- runners install kokoro
cargo run -p storyloom-cli -- mock
cargo run -p storyloom-cli -- models
cargo run -p storyloom-cli -- models installed
cargo run -p storyloom-cli -- models search "smollm 135m" --format gguf
cargo run -p storyloom-cli -- models search "smollm 135m" --format mlx
cargo run -p storyloom-cli -- models download
cargo run -p storyloom-cli -- models download smollm-135m-instruct-mlx-4bit
cargo run -p storyloom-cli -- models download --repo bartowski/SmolLM2-135M-Instruct-GGUF --file SmolLM2-135M-Instruct-Q4_K_M.gguf
cargo run -p storyloom-cli -- models download --repo mlx-community/SmolLM-135M-Instruct-4bit
cargo run -p storyloom-cli -- generate --prompt "Hello"
cargo run -p storyloom-cli -- generate --stream --prompt "Hello"
cargo run -p storyloom-cli -- models download sd-turbo-q4
cargo run -p storyloom-cli -- models download kokoro-82m-4bit
cargo run -p storyloom-cli -- models download smolvlm-256m-instruct-q8
cargo run -p storyloom-cli -- image --prompt "a small red apple on a wooden table, photo"
cargo run -p storyloom-cli -- audio --text "Hello from local audio generation."
cargo run -p storyloom-cli -- attach --file ./photo.png
cargo run -p storyloom-cli -- generate --model smolvlm-256m-instruct-q8 --image ./photo.png --prompt "What is in this image?"
cargo run -p storyloom-cli -- transcribe --file ./clip.wav
cargo run -p storyloom-cli -- generate --model smollm-135m-instruct-mlx-4bit --prompt "Hello"
cargo run -p storyloom-cli -- profiles save --kind user --name Miguel
cargo run -p storyloom-cli -- profiles save --kind ai --name Mara --tone warm
cargo run -p storyloom-cli -- setups save --name Smoke --model smollm2-135m-instruct-q4 --temperature 0.4 --top-p 0.9
cargo run -p storyloom-cli -- setups copy --id <setup-id>
cargo run -p storyloom-cli -- chats start --user <user-id> --ai <ai-id>
cargo run -p storyloom-cli -- chats send --id <chat-id> --text "Hello"
cargo run -p storyloom-cli -- chats search --id <chat-id> --query "harbor"
cargo run -p storyloom-cli -- memories list --chat <chat-id>
cargo run -p storyloom-cli -- chats edit --id <chat-id> --message <message-id> --text "Hello again"
cargo run -p storyloom-cli -- chats regenerate --id <chat-id>
cargo run -p storyloom-cli -- chats branch --id <chat-id> --message <message-id>
cargo run -p storyloom-cli -- chats rollback --id <chat-id> --message <message-id>
cargo run -p storyloom-cli -- stop
cargo run -p storyloom-cli -- smoke
```

Local files live under the OS data directory, or under `STORYLOOM_HOME` when that variable is set. The folder is named `storyloom`. Storyloom reuses existing `drph` or `drpai` folders and databases in place. It also honors `DRPH_HOME` when `STORYLOOM_HOME` is unset.

## App

```bash
cargo run -p storyloom-app
```

Development live reload watches `ui/` and updates the open desktop window after a save. The same files are served for a browser check of layout, style, and copy. The browser page is a preview shell. Chat and the Rust commands stay in the desktop window. This path needs the Tauri CLI. Release builds and `cargo run -p storyloom-app` keep using the files embedded at compile time.

```bash
cargo install tauri-cli --locked --version '^2'
cargo tauri dev
```

The CLI serves `ui/` at `http://127.0.0.1:1430`.

Cloud or UI checks can use mock local models. They stream text and write a placeholder image and audio file. Real runners stay in place for a machine that can run them. When no model is chosen, an installed real model is used before a mock, even with mocks turned on. Use an empty `STORYLOOM_HOME` to check the mocks on a machine that has real models.

```bash
STORYLOOM_MOCK=1 cargo run -p storyloom-app
STORYLOOM_MOCK=1 cargo tauri dev
```

## Tests and coverage

Local CI uses the same commands a developer runs on Mac, Windows, or Ubuntu. Details are in [docs/local-ci.md](docs/local-ci.md).

```bash
cargo test --workspace
cargo llvm-cov --workspace --fail-under-lines 90 --summary-only
npm test --prefix ui
cargo build --workspace
cargo build -p storyloom-app
```

```bash
node scripts/local-ci.mjs
```
