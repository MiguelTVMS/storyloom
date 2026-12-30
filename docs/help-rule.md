# Help rule

Any change to the app updates the shipped help in the same change.

Help lives in one `ui/help/<locale>/` folder for each locale listed in `ui/locales/locales.json`. Every locale stays in step. Each topic says what the control is, what it is not, how to use it, and how to choose options.

A screen change that makes a control less obvious also adds or updates the question-mark link that opens the matching help section.

Help topics are listed in `help` in `ui/locales/locales.json`, and each build embeds those pages in the core. The local help MCP reads those same Markdown files. Its `find_link` tool lists app links. After changing `ui/link-catalog.js`, run `node scripts/link-catalog.mjs` to update `crates/storyloom-core/src/link-catalog.json`, which refers to the app catalog keys. `node ui/help-mcp.js`

The advanced settings reference lives in `ui/reference/<locale>/advanced-settings.md` for every shipped locale. Keep `docs/advanced-settings.md` aligned with the English file. Use the in-app reference to list the supported interface and speech languages.

## Translations

Every new or changed user-facing string lands in every locale listed in `ui/locales/locales.json` in the same change. English (`en-US`) is the source and the fallback.

- Strings live in `ui/locales/<locale>/<namespace>.json`. Each namespace has one file per locale, with the same keys, placeholders, and shapes. `cargo build` and `npm test --prefix ui` both fail on a missing, empty, extra, or mismatched entry.
- Write whole sentences. Put variable parts in `{placeholder}`s and fill them with `fill()` from `ui/i18n.js` or `i18n::format()` in Rust, so translators can reorder the words.
- A message that depends on a number is a plural object, such as `{"$plural": "count", "one": "{count} model", "other": "{count} models"}`. Pass the count as a number.
- Mark static text in `ui/index.html` with `data-i18n`, `data-i18n-aria`, `data-i18n-placeholder`, or `data-i18n-title`. The value is an `app` key or `namespace.key`. The desktop build fails on an unknown key. Forms described with `form` in `ui/form-controls.js` take the same keys, and the UI tests check them.
- Core messages live in `core.json`. Rust refers to them through the generated `storyloom_core::i18n::keys` constants.
- When the core gains an error that users see, add its English wording to `errors.json` under the group for that area. `ui/core-errors.js` and `crates/storyloom-core/src/i18n_errors.rs` translate it when it is shown.
- Progress notices end with `...` or `…` in every locale.

To add a language, add a manifest entry to `ui/locales/locales.json`, a full set of catalogs in `ui/locales/<locale>/`, and the matching `ui/help/` and `ui/reference/` pages. Import the catalogs in `ui/locale-catalog.js`, describe the plural forms in `crates/storyloom-core/i18n_validate.rs`, `crates/storyloom-core/src/i18n.rs`, and `ui/tests/i18n-parity.js`, add `src-tauri/locales/<locale>.lproj/InfoPlist.strings` to the macOS bundle, and register a matching `SafetyChecker` in `crates/storyloom-core/src/safety/`.
