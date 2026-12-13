//! Opt-in loopback HTTP channel for driving and inspecting a running app.
//!
//! Enabled only when `AMUSEIC_DEBUG_PORT` names a port. It binds `127.0.0.1`,
//! speaks one-request-per-connection HTTP/1.1, and answers JSON, so an agent
//! can navigate, read page/library state, and synthesise input. The
//! `/screenshot`, `/click`, `/type`, and `/key` routes queue work onto the GUI
//! thread, which makes the app drivable headless (`QT_QPA_PLATFORM=offscreen`).
//! Nothing here runs unless the environment variable is set.

use amuseic_core::library_search::{LibraryQuery, track_search_text};
use amuseic_core::models::TrackItem;
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char, c_int};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::pin::Pin;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use super::state;

unsafe extern "C" {
    fn amuseic_debug_grab(path: *const c_char, out_w: *mut c_int, out_h: *mut c_int) -> c_int;
    fn amuseic_debug_click(x: f64, y: f64) -> c_int;
    fn amuseic_debug_find(
        needle: *const c_char,
        out_x: *mut f64,
        out_y: *mut f64,
        out_desc: *mut *mut c_char,
    ) -> c_int;
    fn amuseic_debug_type(text: *const c_char) -> c_int;
    fn amuseic_debug_key(sequence: *const c_char) -> c_int;
    fn amuseic_free_buffer(buf: *mut c_char);
}

/// Latest page state, written on the GUI thread and read by the debug thread.
#[derive(Clone, Default)]
pub(super) struct PageSnapshot {
    pub path: String,
    pub route_kind: String,
    pub title: String,
    pub subtitle: String,
    pub loading: bool,
    pub error_message: String,
    pub shelves: usize,
    pub tracks: usize,
}

static PAGE: Mutex<PageSnapshot> = Mutex::new(PageSnapshot {
    path: String::new(),
    route_kind: String::new(),
    title: String::new(),
    subtitle: String::new(),
    loading: false,
    error_message: String::new(),
    shelves: 0,
    tracks: 0,
});

/// Mutates the page mirror; called from the GUI thread after route loads.
pub(super) fn update_page(update: impl FnOnce(&mut PageSnapshot)) {
    update(&mut PAGE.lock().unwrap_or_else(|e| e.into_inner()));
}

fn page() -> PageSnapshot {
    PAGE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

static NAV_THREAD: OnceLock<cxx_qt::CxxQtThread<super::qobject::AppBridge>> = OnceLock::new();

/// Registers the AppBridge Qt thread used to deliver `debug_navigate`.
pub(super) fn set_navigation_thread(thread: cxx_qt::CxxQtThread<super::qobject::AppBridge>) {
    let _ = NAV_THREAD.set(thread);
}

/// Runs `f` on the GUI thread and waits for its result.
///
/// Returns `None` when the Qt thread is not registered, the queue call fails,
/// or the GUI thread does not answer within ten seconds.
fn on_gui<T: Send + 'static>(
    f: impl FnOnce(Pin<&mut super::qobject::AppBridge>) -> T + Send + 'static,
) -> Option<T> {
    let thread = NAV_THREAD.get()?;
    let (tx, rx) = std::sync::mpsc::channel();
    thread
        .queue(move |qobj| {
            let _ = tx.send(f(qobj));
        })
        .ok()?;
    rx.recv_timeout(Duration::from_secs(10)).ok()
}

fn navigate(path: String) -> bool {
    on_gui(move |mut qobj| {
        qobj.as_mut()
            .debug_navigate(cxx_qt_lib::QString::from(&path));
    })
    .is_some()
}

/// Starts the channel when `AMUSEIC_DEBUG_PORT` is set to a port number.
pub(crate) fn maybe_start() {
    let Some(port) = std::env::var("AMUSEIC_DEBUG_PORT")
        .ok()
        .and_then(|value| value.trim().parse::<u16>().ok())
    else {
        return;
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(err) => {
            state::log_error("debug", &format!("cannot bind 127.0.0.1:{port}: {err}"));
            return;
        }
    };
    state::log_info(
        "debug",
        &format!("control channel on http://127.0.0.1:{port}"),
    );
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            std::thread::spawn(move || {
                let _ = handle(stream);
            });
        }
    });
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(pos) = find_subslice(&buffer, b"\r\n\r\n") {
            break pos + 4;
        }
        if buffer.len() > 1 << 20 {
            return Ok(());
        }
    };

    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    if has_origin_header(&head) {
        let payload =
            serde_json::to_vec_pretty(&json!({ "error": "browser requests are refused" }))
                .unwrap_or_else(|_| b"{}".to_vec());
        let header = format!(
            "HTTP/1.1 403 Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            payload.len()
        );
        stream.write_all(header.as_bytes())?;
        stream.write_all(&payload)?;
        stream.flush()?;
        return Ok(());
    }
    let mut request_parts = head.lines().next().unwrap_or_default().split_whitespace();
    let method = request_parts.next().unwrap_or_default().to_owned();
    let target = request_parts.next().unwrap_or("/").to_owned();

    let content_length = head
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())?
        })
        .unwrap_or(0);
    let mut body = buffer[header_end..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }

    let (status, payload) = route(&method, &target, &body);
    let serialized = serde_json::to_vec_pretty(&payload).unwrap_or_else(|_| b"{}".to_vec());
    let reason = if status == 200 { "OK" } else { "Error" };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        serialized.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(&serialized)?;
    stream.flush()
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// True when the request carries an `Origin` header, which browsers add to
/// cross-origin requests; this channel is for local agents only.
fn has_origin_header(head: &str) -> bool {
    head.lines().skip(1).any(|line| {
        line.split_once(':')
            .map(|(name, _)| name.trim().eq_ignore_ascii_case("origin"))
            .unwrap_or(false)
    })
}

fn route(method: &str, target: &str, body: &[u8]) -> (u16, Value) {
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, parse_query(query)),
        None => (target, std::collections::HashMap::new()),
    };
    match (method, path) {
        ("GET", "/state") => (200, state_payload()),
        ("POST", "/navigate") => {
            match json_body(body).and_then(|v| v["path"].as_str().map(str::to_owned)) {
                Some(path) if navigate(path.clone()) => (200, json!({ "navigated": path })),
                Some(_) => (503, json!({ "error": "navigation channel not ready" })),
                None => (
                    400,
                    json!({ "error": "body must be {\"path\": \"/library/songs\"}" }),
                ),
            }
        }
        ("POST", "/search") => {
            let Some(parsed) = json_body(body) else {
                return (
                    400,
                    json!({ "error": "body must be {\"term\": \"...\", \"scope\": \"library\"}" }),
                );
            };
            let Some(term) = parsed["term"].as_str().filter(|t| !t.trim().is_empty()) else {
                return (400, json!({ "error": "term is required" }));
            };
            let scope = parsed["scope"].as_str().unwrap_or("library");
            let mut path = format!("/search?term={}", encode(term.trim()));
            if scope == "library" {
                path.push_str("&scope=library");
            }
            if navigate(path.clone()) {
                (200, json!({ "navigated": path }))
            } else {
                (503, json!({ "error": "navigation channel not ready" }))
            }
        }
        ("GET", "/songs") => songs_payload(&query),
        ("GET", "/library") => (200, library_payload()),
        ("GET", "/library/find") => find_payload(&query),
        ("GET", "/log") => log_payload(&query),
        ("GET", "/screenshot") => screenshot_payload(&query),
        ("POST", "/click") => click_payload(body),
        ("POST", "/type") => type_payload(body),
        ("POST", "/key") => key_payload(body),
        _ => (
            404,
            json!({ "error": format!("unknown route {method} {path}") }),
        ),
    }
}

fn json_body(body: &[u8]) -> Option<Value> {
    serde_json::from_slice(body).ok()
}

fn state_payload() -> Value {
    let page = page();
    let client = state::shared_client();
    let snapshot = state::shared_runtime().block_on(client.library_song_snapshot_status());
    json!({
        "page": {
            "path": page.path,
            "route_kind": page.route_kind,
            "title": page.title,
            "subtitle": page.subtitle,
            "loading": page.loading,
            "error": page.error_message,
            "shelves": page.shelves,
            "tracks": page.tracks,
        },
        "library_sync_state": state::library_sync_state(),
        "has_user_token": state::shared_runtime().block_on(client.has_user_token()),
        "snapshot": snapshot.map(|(songs, generation, ttl)| json!({
            "songs": songs,
            "generation": generation,
            "ttl_secs": ttl,
        })),
    })
}

fn songs_payload(query: &std::collections::HashMap<String, String>) -> (u16, Value) {
    let offset = query
        .get("offset")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let limit = query
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let client = state::shared_client();
    let (_, lang) = state::current_locale();
    let started = std::time::Instant::now();
    match state::shared_runtime().block_on(amuseic_api::endpoints::fetch_library_songs_window(
        client, &lang, None, offset, limit,
    )) {
        Ok((tracks, raw_count)) => (
            200,
            json!({
                "count": tracks.len(),
                "raw_count": raw_count,
                "elapsed_ms": started.elapsed().as_millis() as u64,
                "first": tracks.first().map(|t| t.title.clone()),
                "last": tracks.last().map(|t| t.title.clone()),
            }),
        ),
        Err(err) => (502, json!({ "error": err.to_string() })),
    }
}

fn library_payload() -> Value {
    let client = state::shared_client();
    let (_, lang) = state::current_locale();
    let snapshot = state::shared_runtime().block_on(client.library_song_snapshot_status());
    let disk = crate::library_cache::snapshot_disk_info(&lang, None);
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    json!({
        "lang": lang,
        "memory": snapshot.map(|(songs, generation, ttl)| json!({
            "songs": songs,
            "generation": generation,
            "ttl_secs": ttl,
        })),
        "disk": disk.map(|(path, saved_at_unix, bytes)| json!({
            "path": path.display().to_string(),
            "saved_at_unix": saved_at_unix,
            "age_secs": now_unix.saturating_sub(saved_at_unix),
            "bytes": bytes,
        })),
        "library_sync_state": state::library_sync_state(),
    })
}

fn find_payload(query: &std::collections::HashMap<String, String>) -> (u16, Value) {
    let Some(term) = query.get("q").map(|s| s.trim()).filter(|s| !s.is_empty()) else {
        return (400, json!({ "error": "q is required" }));
    };
    let client = state::shared_client();
    let (_, lang) = state::current_locale();
    let Some(tracks) =
        state::shared_runtime().block_on(client.cached_library_song_snapshot(&lang, None))
    else {
        return (
            409,
            json!({ "error": "no library song snapshot installed", "found": 0 }),
        );
    };
    let matches: Vec<Value> = LibraryQuery::new(term)
        .rank(&tracks, track_search_text)
        .iter()
        .take(50)
        .map(track_json)
        .collect();
    (200, json!({ "found": matches.len(), "tracks": matches }))
}

fn track_json(track: &TrackItem) -> Value {
    json!({
        "id": track.id,
        "title": track.title,
        "artist": track.artist_name,
        "album": track.album_name,
    })
}

fn log_payload(query: &std::collections::HashMap<String, String>) -> (u16, Value) {
    let limit = query
        .get("n")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(200)
        .min(2000);
    (
        200,
        json!({ "lines": amuseic_core::logging::recent(limit) }),
    )
}

fn screenshot_payload(query: &std::collections::HashMap<String, String>) -> (u16, Value) {
    let name = query
        .get("name")
        .map(String::as_str)
        .filter(|n| !n.is_empty())
        .unwrap_or("screenshot");
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return (
            400,
            json!({ "error": "name must contain only letters, digits, '-' and '_'" }),
        );
    }
    let path = std::env::temp_dir().join(format!("amuseic-{name}.png"));
    let Some(path_str) = path.to_str().map(str::to_owned) else {
        return (400, json!({ "error": "path must be valid UTF-8" }));
    };
    let Ok(c_path) = CString::new(path_str) else {
        return (400, json!({ "error": "name contains a NUL byte" }));
    };
    let result = on_gui(move |_| {
        let mut width = 0i32;
        let mut height = 0i32;
        let ok = unsafe { amuseic_debug_grab(c_path.as_ptr(), &mut width, &mut height) };
        (ok == 1).then_some((width, height))
    });
    match result {
        None => (503, json!({ "error": "gui thread not ready" })),
        Some(None) => (500, json!({ "error": "grab failed" })),
        Some(Some((width, height))) => (
            200,
            json!({
                "path": path.display().to_string(),
                "width": width,
                "height": height,
            }),
        ),
    }
}

/// Where a `/click` request points.
#[derive(Debug, PartialEq)]
enum ClickTarget {
    Point { x: f64, y: f64 },
    Text(String),
}

/// Parses a `/click` body into a point or a text query.
fn parse_click(body: &Value) -> Result<ClickTarget, String> {
    if let (Some(x), Some(y)) = (body["x"].as_f64(), body["y"].as_f64()) {
        return Ok(ClickTarget::Point { x, y });
    }
    if let Some(text) = body["text"].as_str() {
        let text = text.trim();
        if !text.is_empty() {
            return Ok(ClickTarget::Text(text.to_owned()));
        }
    }
    Err("body must be {\"x\": 120, \"y\": 340} or {\"text\": \"Songs\"}".to_owned())
}

fn click_payload(body: &[u8]) -> (u16, Value) {
    let Some(parsed) = json_body(body) else {
        return (
            400,
            json!({ "error": "body must be {\"x\": 120, \"y\": 340} or {\"text\": \"Songs\"}" }),
        );
    };
    match parse_click(&parsed) {
        Ok(ClickTarget::Point { x, y }) => click_point(x, y),
        Ok(ClickTarget::Text(text)) => click_text(text),
        Err(error) => (400, json!({ "error": error })),
    }
}

fn click_point(x: f64, y: f64) -> (u16, Value) {
    match on_gui(move |_| unsafe { amuseic_debug_click(x, y) }) {
        None => (503, json!({ "error": "gui thread not ready" })),
        Some(1) => (
            200,
            json!({ "clicked": { "x": x, "y": y }, "item": Value::Null }),
        ),
        Some(_) => (500, json!({ "error": "click failed" })),
    }
}

fn click_text(text: String) -> (u16, Value) {
    let Ok(needle) = CString::new(text.clone()) else {
        return (400, json!({ "error": "text contains a NUL byte" }));
    };
    let result = on_gui(move |_| {
        let mut x = 0f64;
        let mut y = 0f64;
        let mut desc: *mut c_char = std::ptr::null_mut();
        if unsafe { amuseic_debug_find(needle.as_ptr(), &mut x, &mut y, &mut desc) } != 1 {
            return None;
        }
        let item = if desc.is_null() {
            None
        } else {
            let owned = unsafe { CStr::from_ptr(desc) }
                .to_string_lossy()
                .into_owned();
            unsafe { amuseic_free_buffer(desc) };
            Some(owned)
        };
        let clicked = unsafe { amuseic_debug_click(x, y) } == 1;
        Some((clicked, x, y, item))
    });
    match result {
        None => (503, json!({ "error": "gui thread not ready" })),
        Some(None) => (
            404,
            json!({ "error": format!("no visible item matches \"{text}\"") }),
        ),
        Some(Some((false, _, _, _))) => (500, json!({ "error": "click failed" })),
        Some(Some((true, x, y, item))) => {
            (200, json!({ "clicked": { "x": x, "y": y }, "item": item }))
        }
    }
}

fn type_payload(body: &[u8]) -> (u16, Value) {
    let Some(parsed) = json_body(body) else {
        return (
            400,
            json!({ "error": "body must be {\"text\": \"hello\"}" }),
        );
    };
    let Some(text) = parsed["text"].as_str().filter(|t| !t.is_empty()) else {
        return (400, json!({ "error": "text is required" }));
    };
    let Ok(c_text) = CString::new(text) else {
        return (400, json!({ "error": "text contains a NUL byte" }));
    };
    match on_gui(move |_| unsafe { amuseic_debug_type(c_text.as_ptr()) }) {
        None => (503, json!({ "error": "gui thread not ready" })),
        Some(-1) => (
            409,
            json!({ "error": "no focused item; click a text field first" }),
        ),
        Some(1) => (200, json!({ "typed": text })),
        Some(_) => (500, json!({ "error": "type failed" })),
    }
}

fn key_payload(body: &[u8]) -> (u16, Value) {
    let Some(parsed) = json_body(body) else {
        return (
            400,
            json!({ "error": "body must be {\"key\": \"Return\"}" }),
        );
    };
    let Some(sequence) = parsed["key"].as_str().filter(|k| !k.is_empty()) else {
        return (400, json!({ "error": "key is required" }));
    };
    let Ok(c_sequence) = CString::new(sequence) else {
        return (400, json!({ "error": "key contains a NUL byte" }));
    };
    match on_gui(move |_| unsafe { amuseic_debug_key(c_sequence.as_ptr()) }) {
        None => (503, json!({ "error": "gui thread not ready" })),
        Some(-1) => (
            409,
            json!({ "error": "no focused item; click a text field first" }),
        ),
        Some(1) => (200, json!({ "key": sequence })),
        Some(_) => (400, json!({ "error": "unknown key sequence" })),
    }
}

fn parse_query(query: &str) -> std::collections::HashMap<String, String> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => (decode(key), decode(value)),
            None => (decode(pair), String::new()),
        })
        .collect()
}

fn decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_round_trips_spaces_and_symbols() {
        let encoded = encode("scaredy cat & co");
        let parsed = parse_query(&format!("q={encoded}"));
        assert_eq!(
            parsed.get("q").map(String::as_str),
            Some("scaredy cat & co")
        );
    }

    #[test]
    fn http_bodies_are_split_correctly() {
        let raw = b"GET /state?n=1 HTTP/1.1\r\n\r\n";
        let start = find_subslice(raw, b"\r\n\r\n").expect("header terminator");
        assert_eq!(&raw[start..start + 4], b"\r\n\r\n");
        assert_eq!(start + 4, raw.len());
    }

    #[test]
    fn click_point_body_is_parsed() {
        let target = parse_click(&json!({ "x": 120, "y": 340 })).expect("point");
        assert_eq!(target, ClickTarget::Point { x: 120.0, y: 340.0 });
    }

    #[test]
    fn click_text_body_is_parsed() {
        let target = parse_click(&json!({ "text": "Songs" })).expect("text");
        assert_eq!(target, ClickTarget::Text("Songs".to_owned()));
    }

    #[test]
    fn click_text_is_trimmed_and_empty_text_rejected() {
        let target = parse_click(&json!({ "text": "  Songs  " })).expect("text");
        assert_eq!(target, ClickTarget::Text("Songs".to_owned()));
        assert!(parse_click(&json!({ "text": "   " })).is_err());
    }

    #[test]
    fn click_body_without_target_is_rejected() {
        assert!(parse_click(&json!({ "x": 120 })).is_err());
        assert!(parse_click(&json!({})).is_err());
    }

    #[test]
    fn origin_header_is_detected() {
        assert!(has_origin_header(
            "GET /state HTTP/1.1\r\nOrigin: http://x\r\n\r\n"
        ));
        assert!(has_origin_header(
            "POST /click HTTP/1.1\r\norigin: null\r\n\r\n"
        ));
        assert!(!has_origin_header("GET /state HTTP/1.1\r\nHost: x\r\n\r\n"));
    }
}
