# Debugging

Two tools make a running app inspectable without clicking around: a run script
with filtered logs, and an opt-in loopback HTTP channel an agent (or you) can
query and drive.

## Run with filtered logs

```sh
scripts/run-debug.sh              # debug build
scripts/run-debug.sh --release    # release build
scripts/run-debug.sh --all        # show every stderr line, not just [amuseic]
```

The script builds the app, then runs it with `AMUSEIC_DEBUG_PORT` set and
`stderr` teed to `target/amuseic-debug-<timestamp>.log`. The terminal shows
only `[amuseic]` lines; the full log keeps ffmpeg, Qt, and playback noise.

Log lines look like `[amuseic][INFO][library-sync] song traversal attempt 1`.
Useful scopes: `library-sync`, `page`, `router`, `auth`, `debug`.

## Panic log

The app appends every Rust panic to `panic.log` in its data directory, with the
time, thread, message, and backtrace. Apps launched from Finder have no
`stderr`, so this file is the only record of a panic there.

- macOS: `~/Library/Application Support/amuseic/panic.log`
- Windows: `%APPDATA%\amuseic\panic.log`
- Linux: `~/.config/amuseic/panic.log`

Debug builds abort on the first panic so bugs surface at once. Release builds
unwind, so a panic in a background task ends that task and the app keeps running.

## Control channel

With `AMUSEIC_DEBUG_PORT` set (the script defaults it to `4789`), the app binds
`127.0.0.1` only and accepts one JSON request per connection. Without the
variable nothing listens. `scripts/amuseic-debug` wraps it:

```sh
scripts/amuseic-debug state
scripts/amuseic-debug navigate /library/songs
scripts/amuseic-debug search "scaredy cat" --scope library
scripts/amuseic-debug find "scaredy cat"
scripts/amuseic-debug library
scripts/amuseic-debug songs --offset 0 --limit 100
scripts/amuseic-debug log 100
scripts/amuseic-debug screenshot myview
scripts/amuseic-debug click 120 340
scripts/amuseic-debug click --text "Songs"
scripts/amuseic-debug type "scaredy cat"
scripts/amuseic-debug key Return
```

Endpoints, if you prefer raw `curl`:

| Route | Effect |
| --- | --- |
| `GET /state` | route path/kind/title, loading, error, shelf and track counts, `library_sync_state`, snapshot size/generation |
| `POST /navigate {"path": "..."}` | routes the app through the same `Router.navigate` the UI uses |
| `POST /search {"term": "...", "scope": "library"}` | navigates to a search route |
| `GET /songs?offset=&limit=` | fetches one Songs window and reports count and elapsed time |
| `GET /library` | in-memory snapshot facts plus the on-disk snapshot path and age |
| `GET /library/find?q=` | filters the current snapshot with the same fuzzy matching library search uses |
| `GET /log?n=` | recent log lines from the in-process ring buffer |
| `GET /screenshot?name=` | grabs the main window to `amuseic-<name>.png` in the temp dir (default name `screenshot`) and returns its path, width, and height |
| `POST /click {"x": 120, "y": 340}` or `{"text": "Songs"}` | clicks window coordinates, or finds the first visible item matching text/objectName and clicks its center |
| `POST /type {"text": "hello"}` | sends a key press/release per character to the focused item |
| `POST /key {"key": "Return"}` | sends one key sequence, e.g. `Escape`, `Ctrl+F`, `Down` |

`/navigate` and `/search` return `503` until the QML bridge registers its Qt
thread, which happens during startup. The input and screenshot routes return
`503` in the same window, and run on the GUI thread. `/type` and `/key` need a
focused item, so click a field first or press `Ctrl+F` for search; without one
they return `409`. Requests that carry an `Origin` header are refused with
`403`, so a browser page cannot drive the channel.

## Headless mode

`scripts/run-debug.sh --headless` launches the app offscreen, so no window
appears and it can run on a machine with no display. It exports
`QT_QPA_PLATFORM=offscreen:configfile=scripts/headless-screen.json`, which
gives Qt a 1600x1000 virtual screen; you can launch the binary directly with
that same value. Everything the control channel exposes still works: state,
navigation, clicks, typing, and screenshots. Offscreen uses Qt's software
renderer, so text, layout and controls render but artwork images, icons and
QQuickRhiItem/shader content (the ambient artwork background) come out blank.
Native macOS window chrome and the menu bar are skipped as well. `/type` and
`/key` need a focused item (click a field, or press `Ctrl+F` for search), and
requests carrying an `Origin` header are refused.

## Diagnosing a library that will not populate

1. `scripts/amuseic-debug state` — if `library_sync_state` stays `building`
   and `snapshot` is `null`, the traversal is running or retrying.
2. `scripts/amuseic-debug log 100` — look for `song traversal attempt`,
   `song traversal finished`, or the error each attempt hit.
3. `scripts/amuseic-debug library` — a completed traversal leaves
   `library-songs-*.json` in the app support directory; check its `age_secs`.
4. `scripts/amuseic-debug find "scaredy cat"` — if the snapshot has the song,
   search must show it; if not, the snapshot is stale or incomplete.
