# AGENTS.md

Guardrails and architectural rules for AI coding agents working in **AMuseic** (Rust 2024 workspace + Qt 6 / QML desktop client).

## 1. Workflow & Git Discipline

- **Preserve uncommitted work:** Check `git status` first and leave existing uncommitted changes intact.
- **One task per change:** Scope each change to the requested task. Refactors, formatting sweeps and dependency bumps go in their own change, and only when asked.
- **Keep docs in sync:** When changing user-facing behavior, settings, keyboard shortcuts, build prerequisites, or crate/rendering architecture, update the affected guide under `docs/` or `README.md`. Add a new doc file only when asked.
- **Git actions need approval:** Commit, push, open a PR, merge, or rewrite history only when the user explicitly asks.
- **Surface real errors:** Read values from user/system settings and let a missing one fail visibly. Placeholder values, hardcoded fallback defaults (e.g. `"en"` or `"us"` storefront/locale) and workarounds that mask errors hide bugs.
- **Comments explain why:** Default to no comment. In Rust, QML, JS and C++, add one only where the code alone can't carry a non-obvious invariant or workaround: one line, two at most when the second carries a distinct fact. State the constraint itself, not the history or the because-chain behind it. Keep existing comments you aren't changing, including QML `@style`/`@slot` directives. When writing or cleaning up comments, follow [`skill/deslop.md`](skill/deslop.md).
- **Verify cross-platform impact:** AMuseic targets macOS (`arm64`, `x86_64`), Linux (`x86_64`, `aarch64`), and Windows (`x64`, `arm64`). Gate OS-specific code with `#[cfg(target_os = ...)]` and keep shared paths/APIs portable.

## 2. Crate Boundaries

Workspace crates live under `crates/` (see `docs/architecture.md`):

| Crate | Owns | Must NOT bleed into |
|---|---|---|
| `amuseic-core` | Shared models, route resolution, artwork URL helpers, i18n (`assets/locales/`) | UI/Qt types or HTTP clients |
| `amuseic-api` | Apple Music HTTP client, endpoints (`src/endpoints/`), response mapping | Playback, UI state, or QML |
| `amuseic-musickit` | Account/session state, player controller, queue, preemption, offline cache/downloads | QML or rendering |
| `amuseic-playback` | Native HLS, decoding, FairPlay/Widevine/CENC/CBCS, DSP/EQ/Sound Check, Sing Mode (ONNX/CoreML), media controls, Cast/AirPlay/DLNA | `amuseic-app` UI logic |
| `amuseic-lyrics` | Lyrics parsing, sync, romanization, YouLyPlus & yourLyrics Qt renderers | `amuseic-api` or player queue |
| `amuseic-apple-auth` | Apple authentication client/transport/storage & C++ FFI | `amuseic-app` UI |
| `amuseic-auth-helper` | Separate webview executable for Apple sign-in | Main app binary |
| `amuseic-app` | `AMuseic` binary, `cxx-qt` bridge, Qt 6/QML UI, shaders, settings, Discord/Last.fm/Wrapper integrations | Domain business logic |

Put new logic in the crate that owns its domain. `amuseic-app` and QML only wire that logic to the UI.

## 3. Rust & `cxx-qt` Bridge Rules

- **Thin bridge:** `crates/amuseic-app/src/bridge.rs` holds only the `#[cxx_qt::bridge]` declarations. Put implementations in `crates/amuseic-app/src/bridge/` or delegate to the owning crate.
- **Explicit errors:** Propagate or log/surface errors. On runtime, network, file I/O and playback paths, handle the `Result`/`Option` instead of calling `.unwrap()` / `.expect()`.

## 4. QML, Styling, Localization & Build Rules

- **No hardcoded UI strings:** Every user-facing string comes from `assets/locales/`: in QML through `Strings.t(...)` or `Strings.plural(...)` (`crates/amuseic-app/qml/singletons/Strings.qml`), in Rust UI code through `amuseic-core`'s i18n.
- **Translate every new key:** When adding or rewording a string key, write a real translation into every non-English `assets/locales/*.json`. A missing key falls back to `en-GB`, so a skipped locale shows English just like a copied one. Brand names, URLs/paths and format strings (`1080p 30fps`, `@@mbps@@ Mbps`) stay as-is. Done when no non-English locale's `value` equals the en-US text except those and words the language genuinely shares (city names, "OK", "Radio").
- **Use QML singletons** (`crates/amuseic-app/qml/singletons/`):
  - `Theme` for all colors, theme tokens, radii and appearance state.
  - `Typography` for font family, scale, sizes, weights and line heights.
  - `Router` for navigation.
- **Keep QML preprocessor directives intact:** `crates/amuseic-app/build_qml_preprocess.rs` parses `// @style`, `// @style-prop`, `// @slot` and `// @slot-height` comments at build time for themes and custom slots. Keep them exactly as written when editing QML.
- **Register new files in `crates/amuseic-app/build.rs`:** `.qml` in `QML_FILES`, `.js` in `JS_FILES`, `.vert`/`.frag` shaders in `shader_files`. Unregistered files are left out of the `.qrc` bundle. Keep the content-change checks in `build.rs` so unchanged `.qsb`/`.qrc`/preprocessed files don't trigger a full `cxx-qt-build` rebuild.
- **Reuse existing components** from `crates/amuseic-app/qml/components/` and settings rows from `crates/amuseic-app/qml/overlays/settings/`. Rendering invariants:
  - `GlassBackdrop` is the shared Kawase blur pyramid; use it for every overlay blur.
  - `ArtworkImage` unloads and reloads animated media; keep that lifecycle intact.
  - `MiniPlayerWindow` and `VideoPlayer` stay lazy-loaded.

## 5. Testing & Verification

- **Where tests matter most:** Add/update unit tests at boundaries where regressions are silent: API response mapping (`amuseic-api`), lyrics parsing/sync (`amuseic-lyrics`), CBCS/CENC/HLS/playback (`amuseic-playback`), queue/preemption/offline cache (`amuseic-musickit`), and routing/i18n/models (`amuseic-core`).
- **Required checks before finishing** (use `.\build.ps1` on Windows PowerShell):

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
./build.sh test
./build.sh check   # requires Qt 6; review qmllint output directly (warnings are non-fatal)
```

Use `cargo test -p <crate>` for a targeted run, `./build.sh build` for a full build, and `./build.sh doctor` when prerequisites are missing.

## 6. Secrets & Artifacts

Never commit or paste Apple account tokens, Media User Tokens, cookies, personal library data, or downloaded/generated Sing Mode ML model files (`.onnx`, `.mlpackage`, etc.).
