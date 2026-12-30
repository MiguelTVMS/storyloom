# Storyloom development guide

This file applies to the whole repository. Keep shared instructions here so contributors can use their preferred editor and AI tools.

## Project layout

- `crates/storyloom-core/` owns application behavior, persistence, model providers, safety checks and MCP tools.
- `crates/storyloom-cli/` and `src-tauri/` expose the core through the CLI and desktop app.
- `ui/` contains the shared interface, translations and help. Follow [the form conventions](docs/forms.md) when adding controls.

## Safety and privacy

- Keep validation in the core. Register language-specific checkers through the safety registry and cover both allowed and refused cases.
- Preserve the separate default-on protections for minor profiles, images depicting minors and uncertain guard results. Keep ordinary narration independent of profile restrictions.
- Enforce external provider permissions at dispatch. New purposes or data types require explicit desktop consent. MCP cannot grant permissions, acknowledge the first-launch notice or disable the active guard.
- Keep generated images behind the post-generation check and verified AI marking. The current checker passes through. Do not claim that it classifies pixels.
- Design for a 16 GB machine. Avoid loading extra models or copying large image buffers without measuring the cost.

## Help and localization

Write repository documentation in English. Keep the in-app Help and advanced settings reference localized for every supported language.

Any app change updates the help in the same change.

- Help Markdown is in `ui/help/<locale>/` for each locale listed in `ui/locales/locales.json`.
- Keep every locale aligned, including section ids.
- Cover what the control is, what it is not, how to use it, and how to choose options.
- Question-mark buttons open Help at the matching section.
- The local MCP `node ui/help-mcp.js` reads the same files.

Every new user-facing string lands in every shipped locale in the same change.

- Add the same key to each `ui/locales/<locale>/<namespace>.json`, with matching `{placeholder}`s.
- Write whole messages and fill them with `fill()` (JS) or `i18n::format()` (Rust). Counts use `$plural` objects.
- Bind static HTML text with `data-i18n`, `data-i18n-aria`, `data-i18n-placeholder`, or `data-i18n-title`.
- See the Translations section of `docs/help-rule.md` for core messages, errors, and adding a language.

## Verification

Run the checks relevant to the change from the repository root.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
npm test --prefix ui
git diff --check
```

Regenerate the link catalog with `node scripts/link-catalog.mjs` after changing app links. See [local CI](docs/local-ci.md) for coverage and platform requirements. Use an isolated `STORYLOOM_HOME` when testing workflows that change app data.
