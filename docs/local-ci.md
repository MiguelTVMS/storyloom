# Local CI

These commands are the local CI for Storyloom. A developer runs them on Mac, Windows, or Ubuntu. Running them locally does not start a remote CI run. The manual macOS distribution workflow described below runs the same commands on GitHub.

The commands use mock local models. They do not need API keys, downloaded models, or network access after the toolchain is installed.

Every shipped locale needs an entry in `safety::LANGUAGES` with its checker, terms and age rules. Test permitted and refused requests under both matching and different UI languages. Test chat membership independently from image generation.

The liability notices live in Help, under Disclaimers. The first launch asks the user to acknowledge a safety notice. The app ships without model weights. The optional guard blocks uncertain results by default. Test the desktop confirmation and MCP restriction when changing this setting. Image generation checks prompts with built-in safeguards. These safeguards, including minor safety and the reference photo refusal, are built into the safety checkers in `crates/storyloom-core/src/safety/` and always stay on. See the [bilingual notice](../LIABILITY.md). It is not legal advice.

## Tools

- Use current stable Rust. The locked toolchain dependencies include crates requiring Rust 1.97.
- Node.js 22 or newer, for the UI tests.
- `cargo-llvm-cov` and the `llvm-tools-preview` component, for the coverage gate.

```bash
rustup toolchain install stable
rustup default stable
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
```

Desktop builds also need the Tauri platform libraries.

Ubuntu:

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev pkg-config
```

Mac: install the Xcode Command Line Tools.

```bash
xcode-select --install
```

Windows: install Microsoft C++ Build Tools and the WebView2 runtime. On an NVIDIA GPU the app installs the CUDA llama.cpp and stable-diffusion.cpp builds. Other Windows GPUs use the Vulkan builds.

## Commands

Run these from the repository root. The same commands work in bash, zsh, and PowerShell.

```bash
cargo test --workspace
cargo llvm-cov --workspace --fail-under-lines 90 --summary-only
npm test --prefix ui
cargo build --workspace
cargo build -p storyloom-app
```

`cargo llvm-cov --workspace --fail-under-lines 90 --summary-only` fails when workspace line coverage is 90 percent or lower. The project rule is coverage above 90 percent.

`npm test --prefix ui` fails when UI line coverage is below 90 percent. It runs `ui/tests/ui.test.js`, which loads the other suites listed in `ui/tests/all-suites.js`. Add each new `ui/tests/*.test.js` file to that list.

One local entry point runs the same commands in that order:

```bash
node scripts/local-ci.mjs
```

## What each command checks

| Command | Check |
| --- | --- |
| `cargo test --workspace` | Rust unit and CLI tests |
| `cargo llvm-cov --workspace --fail-under-lines 90 --summary-only` | Workspace line coverage above 90 percent |
| `npm test --prefix ui` | UI tests and UI line coverage of at least 90 percent |
| `cargo build --workspace` | Debug build of the core, CLI, and desktop crate |
| `cargo build -p storyloom-app` | Desktop app build for the current OS |

Every Cargo build fails when a locale in `ui/locales/locales.json` is missing a translation, has mismatched placeholders or plural forms, or lacks a Help page with the English heading ids. The error lists each problem with its locale, file, and key. The desktop build also checks `data-i18n*` attributes in `ui/index.html`, and `npm test --prefix ui` applies the same catalog rules on its own.

Mac, Windows, and Ubuntu desktop builds use `cargo build -p storyloom-app` on that OS after the platform libraries above are installed.

## macOS distribution

`.github/workflows/distribution.yml` is a manual GitHub Actions workflow. Start **macOS distribution** from the Actions tab on `main`. Pushes and pull requests do not start it.

1. The verification job checks that every Cargo package has the same version as `src-tauri/tauri.conf.json`, runs `node scripts/local-ci.mjs`, and requires Rust and UI line coverage above 90 percent.
2. Two native macOS jobs build DMG packages in parallel: Apple Silicon (`macos-aarch64`) and Intel (`macos-x86_64`).
3. Each job opens its DMG and verifies the app's signature and processor architecture.

The default output is **artifacts**, which keeps the packages for 14 days. **draft** creates a draft GitHub release. **publish** creates a draft with all packages attached and then publishes it. A release also contains `SHA256SUMS`. Versions before 1.0 are marked as prereleases. If the version's tag or release already exists, the workflow stops; update the version in `Cargo.toml`, `Cargo.lock`, and `src-tauri/tauri.conf.json` before the next release.

Only the release job has permission to write to the repository, using GitHub's automatic token. The repository must allow GitHub Actions to create releases when a draft or published release is requested.

### Signing without an Apple developer certificate

The workflow passes a Tauri configuration override that sets `bundle.macOS.signingIdentity` to `-`. This applies an ad-hoc signature, which Apple Silicon needs to launch the app, and requires no certificate or signing secret. The override also disables the hardened runtime, which is unnecessary for an ad-hoc build. The packages are not notarized. macOS may still block a downloaded app; after trying to open it, the user can choose **Open Anyway** in **System Settings > Privacy & Security**.

Models and model runners remain separate downloads.

To build the same package locally on a Mac with Tauri CLI 2.13.1:

```bash
cargo tauri build --ci --config '{"bundle":{"macOS":{"signingIdentity":"-","hardenedRuntime":false}}}' --bundles dmg -- --locked
codesign --verify --deep --strict --verbose=2 "target/release/bundle/macos/Storyloom.app"
```

The DMG is written to `target/release/bundle/dmg/`.

Windows distribution can be added later as another build matrix entry and another expected file in the release job.
