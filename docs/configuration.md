# Configuration and local data

## Settings file

AMuseic saves interface and playback preferences as JSON:

| Platform | Settings location |
|---|---|
| macOS | `~/Library/Application Support/amuseic/settings.json` |
| Windows | `%APPDATA%\amuseic\settings.json` (fallback: `%USERPROFILE%\.config\amuseic\settings.json`) |
| Linux (with `XDG_CONFIG_HOME` set) | `$XDG_CONFIG_HOME/amuseic/settings.json` |
| Linux (default) | `~/.config/amuseic/settings.json` |

Settings include appearance (active theme, per-theme `@config` options, and
custom QML slot opt-in), lyrics (renderer, external sources, translation and
romanization providers), audio quality, Dolby passthrough, Sing Mode model and
backend, equalizer, transitions, language, accessibility preferences, cache
limits and integration settings (Discord, Last.fm, ListenBrainz, Wrapper). They are updated
automatically by the app. You normally do not need to edit this file by hand.
Back it up before manual changes.

## Custom themes directory

User-installed and GitHub-downloaded themes are stored in a `themes` directory
alongside `settings.json` (accessible directly via **Open Themes Folder** in
Settings → Appearance):

| Platform | Themes directory |
|---|---|
| macOS | `~/Library/Application Support/amuseic/themes` |
| Windows | `%APPDATA%\amuseic\themes` (fallback: `%USERPROFILE%\.config\amuseic\themes`) |
| Linux (with `XDG_CONFIG_HOME` set) | `$XDG_CONFIG_HOME/amuseic/themes` |
| Linux (default) | `~/.config/amuseic/themes` |

See [Custom Themes](features/theming.md) for theme structure and authoring
details.

## Credentials

AMuseic uses the platform keychain when available. Its encrypted fallback
credential file is stored at:

- **Windows**: `%APPDATA%\amuseic\credentials.enc` (fallback: `%USERPROFILE%\.config\amuseic\credentials.enc`)
- **Linux**: `$XDG_CONFIG_HOME/amuseic/credentials.enc` or `~/.config/amuseic/credentials.enc`
- **macOS**: `~/.config/amuseic/credentials.enc`

Do not copy, publish or attach this file to a bug report.

## Cache

Artwork and animated artwork use the app's cache and can be cleared from
Settings → Advanced. Animated artwork is served through a local loopback HTTP
cache (1 GB on-disk cache with a 7-day TTL, streamed from disk) stored at:

| Platform | Animated artwork cache directory |
|---|---|
| macOS | `~/Library/Caches/amuseic/animated_artwork` |
| Windows | `%LOCALAPPDATA%\amuseic\animated_artwork` |
| Linux | `$XDG_CACHE_HOME/amuseic/animated_artwork` (or `~/.cache/amuseic/animated_artwork`) |

External lyrics and translations are cached for a configurable duration.
Encrypted temporary song caching and offline downloaded tracks (with a 30-day
lease) are also managed in Settings → Advanced. The Sing Mode model is stored in
the app's cache and can be removed from Settings → Playback or Settings →
Advanced.

## Wrapper integration

Connect AMuseic to the Android Apple Music Client Wrapper in Settings →
Integrations. Enter the wrapper base URL (the default service listens on
`http://127.0.0.1:12340`); AMuseic requests its `/key` endpoint. Leave the field
blank to use `AMUSEIC_WRAPPER_URL`. Existing `AMUSEIC_TEMARI_SERVER` and
`TEMARI_SERVER` environment settings remain supported as fallbacks.

## Build-tool and runtime overrides

These variables are for building or development, not ordinary listening:

| Variable | Purpose |
|---|---|
| `QMAKE` | Select the Qt 6 `qmake` executable used by the build helper. |
| `QSB_PATH` | Select the Qt Shader Baker (`qsb`) executable used by the app build. |
| `QT_DIR` | Point the build helper at a Qt installation prefix (e.g. `C:\Qt\6.12.0\msvc2022_64` or `$HOME/Qt/6.12.0/gcc_64`). |
| `ORT_LIB_LOCATION` | Directory containing `libonnxruntime*.dylib` when building for Intel macOS (`x86_64-apple-darwin`). |
| `ORT_PREFER_DYNAMIC_LINK` | Set to `1` to dynamically link ONNX Runtime (used with `ORT_LIB_LOCATION` on Intel macOS). |
| `RC_PATH` / `WINDRES` | Override the Windows resource compiler used when embedding the app icon and manifest. |
| `AMUSEIC_SING_MODEL` | Register a local Sing Mode model when starting the app. The `--sing-model PATH` and `--sing-model=PATH` arguments are also recognized. |
| `AMUSEIC_MOCK_AUTH` | Enable the app's mock-auth state for development/testing. |
| `AMUSEIC_NO_KEYCHAIN` | Disable keychain use and use credential fallback storage. |
| `AMUSEIC_USE_KEYCHAIN` | Explicitly opt in to keychain use. |
| `QV4_GC_TIMELIMIT` | Override the Qt QML V4 garbage collector time limit (ms). |

Avoid changing keychain variables unless you understand where credentials will
be stored. A local model path must refer to a model file or a compiled
`.mlmodelc` directory supported by the selected backend.
