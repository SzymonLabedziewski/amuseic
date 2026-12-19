use crate::bridge::state::{log_error, log_info};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_DISCORD_CLIENT_ID: &str = "1576925873909665802";
const LASTFM_API_ROOT: &str = "https://ws.audioscrobbler.com/2.0/";
const LISTENBRAINZ_API_ROOT: &str = "https://api.listenbrainz.org/1";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationConfig {
    #[serde(default)]
    pub discord_rpc_enabled: bool,
    #[serde(default)]
    pub discord_client_id: String,
    #[serde(default = "default_details_fmt")]
    pub discord_details_format: String,
    #[serde(default = "default_state_fmt")]
    pub discord_state_format: String,
    #[serde(default = "default_large_text_fmt")]
    pub discord_large_text_format: String,
    #[serde(default = "default_true")]
    pub discord_show_timestamps: bool,
    #[serde(default = "default_true")]
    pub discord_show_artwork: bool,
    #[serde(default)]
    pub discord_show_when_paused: bool,
    #[serde(default = "default_true")]
    pub discord_show_button: bool,
    #[serde(default = "default_activity_type")]
    pub discord_activity_type: u8,

    #[serde(default)]
    pub lastfm_enabled: bool,
    #[serde(default)]
    pub lastfm_api_key: String,
    #[serde(default)]
    pub lastfm_api_secret: String,
    #[serde(default)]
    pub lastfm_session_key: String,
    #[serde(default)]
    pub lastfm_username: String,
    #[serde(default = "default_scrobble_percent")]
    pub lastfm_scrobble_percent: u32,
    #[serde(default)]
    pub listenbrainz_enabled: bool,
    #[serde(default)]
    pub listenbrainz_token: String,
    #[serde(default)]
    pub listenbrainz_username: String,
    #[serde(default = "default_scrobble_percent")]
    pub listenbrainz_scrobble_percent: u32,
    #[serde(default, alias = "temariServerUrl")]
    pub wrapper_url: String,
}

fn default_details_fmt() -> String {
    "{title}".to_owned()
}
fn default_state_fmt() -> String {
    "{artist}".to_owned()
}
fn default_large_text_fmt() -> String {
    "{album}".to_owned()
}
fn default_true() -> bool {
    true
}
fn default_activity_type() -> u8 {
    2 // Listening
}
fn default_scrobble_percent() -> u32 {
    50
}

impl Default for IntegrationConfig {
    fn default() -> Self {
        Self {
            discord_rpc_enabled: false,
            discord_client_id: String::new(),
            discord_details_format: default_details_fmt(),
            discord_state_format: default_state_fmt(),
            discord_large_text_format: default_large_text_fmt(),
            discord_show_timestamps: true,
            discord_show_artwork: true,
            discord_show_when_paused: false,
            discord_show_button: true,
            discord_activity_type: 2,
            lastfm_enabled: false,
            lastfm_api_key: String::new(),
            lastfm_api_secret: String::new(),
            lastfm_session_key: String::new(),
            lastfm_username: String::new(),
            lastfm_scrobble_percent: 50,
            listenbrainz_enabled: false,
            listenbrainz_token: String::new(),
            listenbrainz_username: String::new(),
            listenbrainz_scrobble_percent: 50,
            wrapper_url: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrackSnapshot {
    pub has_track: bool,
    pub is_playing: bool,
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_url: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub storefront: String,
}

#[derive(Default)]
struct DiscordState {
    connected_client_id: String,
    last_track_id: String,
    last_is_playing: bool,
    last_sent_start_epoch: i64,
    last_config_hash: u64,
    last_connect_fail_epoch: u64,
    #[cfg(unix)]
    stream: Option<std::os::unix::net::UnixStream>,
    #[cfg(windows)]
    pipe: Option<std::fs::File>,
}

#[derive(Default)]
struct ScrobbleTrackState {
    track_key: String,
    started_unix: u64,
    now_playing_sent: bool,
    scrobbled: bool,
    last_position_ms: u64,
    threshold_ms: u64,
    listened_ms: u64,
}

/// Result of one scrobble observation: what to send, and any track left unscrobbled.
#[derive(Debug, PartialEq, Eq)]
struct ScrobbleAction {
    now_playing: bool,
    scrobble: bool,
    started_unix: u64,
    /// Total time listened to the current track, used by the scrobble log.
    listened_ms: u64,
    /// Set when the track changed and the previous one never scrobbled: (track_key, listened_ms, threshold_ms).
    left_unscrobbled: Option<(String, u64, u64)>,
    /// True when the track key changed this call.
    track_started: bool,
}

fn scrobble_threshold_ms(duration_ms: u64, scrobble_percent: u32) -> u64 {
    let pct = scrobble_percent.clamp(25, 95) as u64;
    if duration_ms >= 30_000 {
        ((duration_ms * pct) / 100).min(240_000)
    } else {
        u64::MAX
    }
}

/// Pure scrobble decision for one observation: updates track state and says what to send.
fn scrobble_decide(
    st: &mut ScrobbleTrackState,
    track: &TrackSnapshot,
    scrobble_percent: u32,
    now_unix: u64,
) -> ScrobbleAction {
    let track_key = format!("{}::{}::{}", track.track_id, track.title, track.artist);
    let threshold_ms = scrobble_threshold_ms(track.duration_ms, scrobble_percent);

    let mut left_unscrobbled = None;
    let mut track_started = false;
    // Repeat-one keeps the same track id, so a jump back to the start counts as a new play.
    let replayed = track.position_ms < 5_000 && st.last_position_ms >= track.position_ms + 10_000;
    if st.track_key != track_key || replayed {
        if !st.track_key.is_empty() && !st.scrobbled {
            left_unscrobbled = Some((st.track_key.clone(), st.listened_ms, st.threshold_ms));
        }
        st.track_key = track_key;
        st.started_unix = now_unix;
        st.now_playing_sent = false;
        st.scrobbled = false;
        st.listened_ms = 0;
        track_started = true;
    } else if track.is_playing {
        let delta = track.position_ms.saturating_sub(st.last_position_ms);
        if delta <= 5_000 {
            st.listened_ms = st.listened_ms.saturating_add(delta);
        }
    }

    let now_playing = track.is_playing && !st.now_playing_sent;
    if now_playing {
        st.now_playing_sent = true;
    }

    let scrobble = track.is_playing && !st.scrobbled && st.listened_ms >= threshold_ms;
    if scrobble {
        st.scrobbled = true;
    }

    st.last_position_ms = track.position_ms;
    st.threshold_ms = threshold_ms;

    ScrobbleAction {
        now_playing,
        scrobble,
        started_unix: st.started_unix,
        listened_ms: st.listened_ms,
        left_unscrobbled,
        track_started,
    }
}

pub struct IntegrationManager {
    config: Mutex<IntegrationConfig>,
    last_track: Mutex<TrackSnapshot>,
    discord: Mutex<DiscordState>,
    lastfm_track: Mutex<ScrobbleTrackState>,
    listenbrainz_track: Mutex<ScrobbleTrackState>,
    http: reqwest::Client,
}

static MANAGER: OnceLock<Arc<IntegrationManager>> = OnceLock::new();

pub fn shared_integrations() -> &'static Arc<IntegrationManager> {
    MANAGER.get_or_init(|| {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("AMuseic/0.1")
            .build()
            .unwrap_or_default();
        Arc::new(IntegrationManager {
            config: Mutex::new(IntegrationConfig::default()),
            last_track: Mutex::new(TrackSnapshot::default()),
            discord: Mutex::new(DiscordState::default()),
            lastfm_track: Mutex::new(ScrobbleTrackState::default()),
            listenbrainz_track: Mutex::new(ScrobbleTrackState::default()),
            http,
        })
    })
}

/// Apple Music button for a catalog track. Library uploads (`i.` IDs) have no
/// catalog page, so they get no button.
fn discord_button_url(track: &TrackSnapshot) -> Option<String> {
    let id = track.track_id.trim();
    if id.is_empty() || id.starts_with("i.") {
        return None;
    }
    let sf = if track.storefront.is_empty() {
        "us"
    } else {
        track.storefront.as_str()
    };
    Some(format!("https://music.apple.com/{sf}/song/{id}"))
}

/// Artwork URL Discord accepts as `large_image`. Discord rejects the whole
/// activity when the URL is over 300 characters, so longer URLs are dropped.
fn discord_artwork_url(url: &str) -> Option<&str> {
    (url.starts_with("http") && url.len() <= 300).then_some(url)
}

/// Returns the error payload when a Discord IPC reply body is an `ERROR` event.
fn discord_reply_error(body: &[u8]) -> Option<String> {
    let reply: Value = serde_json::from_slice(body).ok()?;
    if reply.get("evt").and_then(Value::as_str) != Some("ERROR") {
        return None;
    }
    let data = reply.get("data").cloned().unwrap_or(Value::Null);
    Some(data.to_string())
}

/// Reads the single reply frame Discord sends after a command and logs any error.
fn drain_reply<R: Read>(reader: &mut R) {
    let mut hdr = [0u8; 8];
    if reader.read_exact(&mut hdr).is_err() {
        return;
    }
    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if len == 0 || len >= 65_536 {
        return;
    }
    let mut body = vec![0u8; len];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    if let Some(err) = discord_reply_error(&body) {
        eprintln!("[amuseic-discord] Discord rejected activity: {err}");
    }
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Copies a position tick into the last snapshot. Returns false and changes nothing when the tick
/// belongs to another track, e.g. the next track's first tick arriving before its snapshot.
fn apply_position_tick(
    last: &mut TrackSnapshot,
    track_id: &str,
    position_ms: u64,
    duration_ms: u64,
) -> bool {
    if last.track_id != track_id {
        return false;
    }
    last.position_ms = position_ms;
    if duration_ms > 0 {
        last.duration_ms = duration_ms;
    }
    true
}

fn lastfm_ready(cfg: &IntegrationConfig, track: &TrackSnapshot) -> bool {
    cfg.lastfm_enabled
        && !cfg.lastfm_api_key.trim().is_empty()
        && !cfg.lastfm_api_secret.trim().is_empty()
        && !cfg.lastfm_session_key.trim().is_empty()
        && track.has_track
        && !track.title.trim().is_empty()
        && !track.artist.trim().is_empty()
}

fn listenbrainz_ready(cfg: &IntegrationConfig, track: &TrackSnapshot) -> bool {
    cfg.listenbrainz_enabled
        && !cfg.listenbrainz_token.trim().is_empty()
        && track.has_track
        && !track.title.trim().is_empty()
        && !track.artist.trim().is_empty()
}

fn format_template(tpl: &str, track: &TrackSnapshot) -> String {
    let out = tpl
        .replace("{title}", track.title.trim())
        .replace("{artist}", track.artist.trim())
        .replace("{album}", track.album.trim());
    let cleaned = out.trim();
    // Avoid dangling separators when album/artist is empty
    let cleaned = cleaned
        .trim_end_matches(" —")
        .trim_end_matches(" -")
        .trim_start_matches("— ")
        .trim_start_matches("- ")
        .trim();
    if cleaned.chars().count() > 128 {
        cleaned.chars().take(125).collect::<String>() + "..."
    } else {
        cleaned.to_owned()
    }
}

fn config_fingerprint(cfg: &IntegrationConfig) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    cfg.discord_rpc_enabled.hash(&mut h);
    cfg.discord_client_id.hash(&mut h);
    cfg.discord_details_format.hash(&mut h);
    cfg.discord_state_format.hash(&mut h);
    cfg.discord_large_text_format.hash(&mut h);
    cfg.discord_show_timestamps.hash(&mut h);
    cfg.discord_show_artwork.hash(&mut h);
    cfg.discord_show_when_paused.hash(&mut h);
    cfg.discord_show_button.hash(&mut h);
    cfg.discord_activity_type.hash(&mut h);
    h.finish()
}

impl DiscordState {
    fn disconnect(&mut self) {
        #[cfg(unix)]
        {
            self.stream = None;
        }
        #[cfg(windows)]
        {
            self.pipe = None;
        }
        self.connected_client_id.clear();
    }

    fn is_connected(&self, client_id: &str) -> bool {
        if self.connected_client_id != client_id {
            return false;
        }
        #[cfg(unix)]
        {
            self.stream.is_some()
        }
        #[cfg(windows)]
        {
            self.pipe.is_some()
        }
        #[cfg(not(any(unix, windows)))]
        {
            false
        }
    }

    fn write_frame(&mut self, opcode: u32, payload: &Value) -> std::io::Result<()> {
        let body = serde_json::to_vec(payload)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut buf = Vec::with_capacity(8 + body.len());
        buf.extend_from_slice(&opcode.to_le_bytes());
        buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
        buf.extend_from_slice(&body);

        #[cfg(unix)]
        if let Some(s) = self.stream.as_mut() {
            s.write_all(&buf)?;
            s.flush()?;
            drain_reply(s);
            return Ok(());
        }

        #[cfg(windows)]
        if let Some(p) = self.pipe.as_mut() {
            p.write_all(&buf)?;
            p.flush()?;
            drain_reply(p);
            return Ok(());
        }

        Err(std::io::Error::new(
            std::io::ErrorKind::NotConnected,
            "Discord IPC not connected",
        ))
    }

    fn connect(&mut self, client_id: &str) -> Result<(), String> {
        self.disconnect();

        #[cfg(unix)]
        {
            let mut dirs = Vec::new();
            for var in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
                if let Ok(v) = std::env::var(var)
                    && !v.trim().is_empty()
                {
                    dirs.push(v);
                }
            }
            dirs.push("/tmp".to_owned());

            let mut found = None;
            'outer: for dir in &dirs {
                let base = dir.trim_end_matches('/');
                for sub in [
                    "",
                    "/app/com.discordapp.Discord",
                    "/snap.discord",
                    "/app/com.discordapp.DiscordCanary",
                ] {
                    for idx in 0..10 {
                        let path = format!("{base}{sub}/discord-ipc-{idx}");
                        if let Ok(stream) = std::os::unix::net::UnixStream::connect(&path) {
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
                            let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));
                            found = Some(stream);
                            break 'outer;
                        }
                    }
                }
            }

            let Some(stream) = found else {
                return Err("Discord not running".to_owned());
            };
            self.stream = Some(stream);
        }

        #[cfg(windows)]
        {
            let mut found = None;
            for idx in 0..10 {
                let path = format!(r"\\.\pipe\discord-ipc-{idx}");
                if let Ok(file) = std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&path)
                {
                    found = Some(file);
                    break;
                }
            }
            let Some(file) = found else {
                return Err("Discord not running".to_owned());
            };
            self.pipe = Some(file);
        }

        let handshake = json!({
            "v": 1,
            "client_id": client_id,
        });
        if let Err(e) = self.write_frame(0, &handshake) {
            self.disconnect();
            return Err(format!("Discord handshake failed: {e}"));
        }
        self.connected_client_id = client_id.to_owned();
        Ok(())
    }
}

impl IntegrationManager {
    pub fn update_config(&self, cfg: IntegrationConfig) -> (String, String, String) {
        let prev_discord_enabled = self
            .config
            .lock()
            .map(|c| c.discord_rpc_enabled)
            .unwrap_or(false);
        if let Ok(mut guard) = self.config.lock() {
            *guard = cfg.clone();
        }
        let discord_status = if !cfg.discord_rpc_enabled {
            if prev_discord_enabled {
                self.clear_discord_activity();
            }
            "Disabled".to_owned()
        } else {
            let snap = self
                .last_track
                .lock()
                .map(|t| t.clone())
                .unwrap_or_default();
            self.sync_discord_now(&cfg, &snap, true)
        };
        let lastfm_status = if !cfg.lastfm_enabled {
            "Disabled".to_owned()
        } else if cfg.lastfm_session_key.trim().is_empty() {
            "Not connected".to_owned()
        } else if !cfg.lastfm_username.trim().is_empty() {
            format!("Connected as {}", cfg.lastfm_username.trim())
        } else {
            "Connected".to_owned()
        };
        let listenbrainz_status = if !cfg.listenbrainz_enabled {
            "Disabled".to_owned()
        } else if cfg.listenbrainz_token.trim().is_empty() {
            "Token required".to_owned()
        } else if !cfg.listenbrainz_username.trim().is_empty() {
            format!("Connected as {}", cfg.listenbrainz_username.trim())
        } else {
            "Ready".to_owned()
        };
        (discord_status, lastfm_status, listenbrainz_status)
    }

    fn clear_discord_activity(&self) {
        if let Ok(mut st) = self.discord.lock() {
            let payload = json!({
                "cmd": "SET_ACTIVITY",
                "args": {
                    "pid": std::process::id(),
                    "activity": Value::Null,
                },
                "nonce": format!("amuseic-clear-{}", unix_now_secs()),
            });
            let _ = st.write_frame(1, &payload);
            st.disconnect();
            st.last_track_id.clear();
            st.last_is_playing = false;
            st.last_sent_start_epoch = 0;
        }
    }

    fn sync_discord_now(
        &self,
        cfg: &IntegrationConfig,
        track: &TrackSnapshot,
        force: bool,
    ) -> String {
        if !cfg.discord_rpc_enabled {
            return "Disabled".to_owned();
        }

        let client_id = if cfg.discord_client_id.trim().is_empty() {
            DEFAULT_DISCORD_CLIENT_ID
        } else {
            cfg.discord_client_id.trim()
        };
        let fp = config_fingerprint(cfg);

        let Ok(mut st) = self.discord.lock() else {
            return "Discord busy".to_owned();
        };

        let should_show = track.has_track
            && !track.title.trim().is_empty()
            && (track.is_playing || cfg.discord_show_when_paused);

        if !should_show {
            if st.is_connected(client_id) && (!st.last_track_id.is_empty() || force) {
                let payload = json!({
                    "cmd": "SET_ACTIVITY",
                    "args": {
                        "pid": std::process::id(),
                        "activity": Value::Null,
                    },
                    "nonce": format!("amuseic-idle-{}", unix_now_secs()),
                });
                let _ = st.write_frame(1, &payload);
                st.last_track_id.clear();
                st.last_is_playing = false;
                st.last_sent_start_epoch = 0;
                st.last_config_hash = fp;
            }
            return if st.is_connected(client_id) {
                "Connected (Idle)".to_owned()
            } else {
                "Waiting for playback".to_owned()
            };
        }

        let now_sec = unix_now_secs() as i64;
        let pos_sec = (track.position_ms / 1000) as i64;
        let dur_sec = (track.duration_ms / 1000) as i64;
        let start_epoch = now_sec.saturating_sub(pos_sec);

        let same_track = st.last_track_id == track.track_id;
        let same_play = st.last_is_playing == track.is_playing;
        let same_cfg = st.last_config_hash == fp;
        let small_drift = (start_epoch - st.last_sent_start_epoch).abs() <= 3;

        if !force
            && st.is_connected(client_id)
            && same_track
            && same_play
            && same_cfg
            && small_drift
        {
            return "Connected".to_owned();
        }

        if !st.is_connected(client_id) {
            let now_u64 = unix_now_secs();
            if !force
                && st.last_connect_fail_epoch > 0
                && now_u64.saturating_sub(st.last_connect_fail_epoch) < 8
            {
                return "Discord not running".to_owned();
            }
            if let Err(err) = st.connect(client_id) {
                st.last_connect_fail_epoch = now_u64;
                return err;
            }
            st.last_connect_fail_epoch = 0;
        }

        let details = format_template(&cfg.discord_details_format, track);
        let state = format_template(&cfg.discord_state_format, track);
        let large_text = format_template(&cfg.discord_large_text_format, track);

        let mut activity = serde_json::Map::new();
        activity.insert("type".into(), json!(cfg.discord_activity_type));
        if !details.is_empty() {
            activity.insert("details".into(), json!(details));
        }
        if !state.is_empty() {
            activity.insert("state".into(), json!(state));
        }
        if cfg.discord_show_timestamps && track.is_playing && dur_sec > 0 {
            let end_epoch = start_epoch + dur_sec;
            activity.insert(
                "timestamps".into(),
                json!({
                    "start": start_epoch,
                    "end": end_epoch,
                }),
            );
        }
        if cfg.discord_show_artwork
            && let Some(artwork) = discord_artwork_url(&track.artwork_url)
        {
            let mut assets = serde_json::Map::new();
            assets.insert("large_image".into(), json!(artwork));
            if !large_text.is_empty() {
                assets.insert("large_text".into(), json!(large_text));
            }
            activity.insert("assets".into(), Value::Object(assets));
        }
        if cfg.discord_show_button
            && let Some(url) = discord_button_url(track)
        {
            activity.insert(
                "buttons".into(),
                json!([{
                    "label": "Listen on Apple Music",
                    "url": url,
                }]),
            );
        }

        let frame = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": Value::Object(activity),
            },
            "nonce": format!("amuseic-{}", unix_now_secs()),
        });

        if let Err(e) = st.write_frame(1, &frame) {
            st.disconnect();
            return format!("Disconnected ({e})");
        }

        st.last_track_id = track.track_id.clone();
        st.last_is_playing = track.is_playing;
        st.last_sent_start_epoch = start_epoch;
        st.last_config_hash = fp;
        "Connected".to_owned()
    }

    pub async fn on_playback_tick(
        &self,
        track: TrackSnapshot,
    ) -> (Option<String>, Option<String>, Option<String>) {
        if let Ok(mut guard) = self.last_track.lock() {
            *guard = track.clone();
        }
        let cfg = self.config.lock().map(|c| c.clone()).unwrap_or_default();

        let discord_status = if cfg.discord_rpc_enabled {
            let mgr = Arc::clone(shared_integrations());
            let cfg_c = cfg.clone();
            let track_c = track.clone();
            tokio::task::spawn_blocking(move || mgr.sync_discord_now(&cfg_c, &track_c, false))
                .await
                .ok()
        } else {
            None
        };

        let lastfm_status = if lastfm_ready(&cfg, &track) {
            self.process_lastfm_tick(&cfg, &track).await
        } else {
            None
        };

        let listenbrainz_status = if listenbrainz_ready(&cfg, &track) {
            self.process_listenbrainz_tick(&cfg, &track).await
        } else {
            None
        };

        (discord_status, lastfm_status, listenbrainz_status)
    }

    /// Called for every playback position tick so scrobbles fire mid-track; snapshots alone fire too rarely.
    pub async fn on_position_tick(
        &self,
        track_id: &str,
        position_ms: u64,
        duration_ms: u64,
    ) -> (Option<String>, Option<String>) {
        let track = {
            let Ok(mut guard) = self.last_track.lock() else {
                return (None, None);
            };
            if !apply_position_tick(&mut guard, track_id, position_ms, duration_ms) {
                return (None, None);
            }
            guard.clone()
        };
        let cfg = self.config.lock().map(|c| c.clone()).unwrap_or_default();
        let lastfm_status = if lastfm_ready(&cfg, &track) {
            self.process_lastfm_tick(&cfg, &track).await
        } else {
            None
        };
        let listenbrainz_status = if listenbrainz_ready(&cfg, &track) {
            self.process_listenbrainz_tick(&cfg, &track).await
        } else {
            None
        };
        (lastfm_status, listenbrainz_status)
    }

    fn take_scrobble_action(
        &self,
        state_lock: &Mutex<ScrobbleTrackState>,
        track: &TrackSnapshot,
        scrobble_percent: u32,
        service: &str,
    ) -> Option<ScrobbleAction> {
        let action = {
            let Ok(mut st) = state_lock.lock() else {
                return None;
            };
            let Ok(last) = self.last_track.lock() else {
                return None;
            };
            if last.track_id != track.track_id {
                return None;
            }
            scrobble_decide(&mut st, track, scrobble_percent, unix_now_secs())
        };

        if let Some((key, listened, threshold)) = &action.left_unscrobbled {
            log_info(
                service,
                &format!("Not scrobbled: {key} listened {listened} ms of {threshold} ms"),
            );
        }

        if action.track_started {
            let threshold = scrobble_threshold_ms(track.duration_ms, scrobble_percent);
            let at = if threshold == u64::MAX {
                "never (under 30s)".to_owned()
            } else {
                format!("{threshold} ms")
            };
            log_info(
                service,
                &format!(
                    "Track started: \"{}\" by {}, duration {} ms, scrobble at {}",
                    track.title.trim(),
                    track.artist.trim(),
                    track.duration_ms,
                    at
                ),
            );
        }

        Some(action)
    }

    async fn process_lastfm_tick(
        &self,
        cfg: &IntegrationConfig,
        track: &TrackSnapshot,
    ) -> Option<String> {
        let action = self.take_scrobble_action(
            &self.lastfm_track,
            track,
            cfg.lastfm_scrobble_percent,
            "lastfm",
        )?;

        let mut status_out = None;

        if action.now_playing {
            let mut params = BTreeMap::new();
            params.insert("method".to_owned(), "track.updateNowPlaying".to_owned());
            params.insert("api_key".to_owned(), cfg.lastfm_api_key.trim().to_owned());
            params.insert("sk".to_owned(), cfg.lastfm_session_key.trim().to_owned());
            params.insert("artist".to_owned(), track.artist.trim().to_owned());
            params.insert("track".to_owned(), track.title.trim().to_owned());
            if !track.album.trim().is_empty() {
                params.insert("album".to_owned(), track.album.trim().to_owned());
            }
            if track.duration_ms >= 1000 {
                params.insert(
                    "duration".to_owned(),
                    (track.duration_ms / 1000).to_string(),
                );
            }
            if let Err(e) = self
                .lastfm_signed_post(params, cfg.lastfm_api_secret.trim())
                .await
            {
                log_error("lastfm", &format!("Now playing failed: {e}"));
            }
        }

        if action.scrobble {
            let mut params = BTreeMap::new();
            params.insert("method".to_owned(), "track.scrobble".to_owned());
            params.insert("api_key".to_owned(), cfg.lastfm_api_key.trim().to_owned());
            params.insert("sk".to_owned(), cfg.lastfm_session_key.trim().to_owned());
            params.insert("artist[0]".to_owned(), track.artist.trim().to_owned());
            params.insert("track[0]".to_owned(), track.title.trim().to_owned());
            params.insert("timestamp[0]".to_owned(), action.started_unix.to_string());
            if !track.album.trim().is_empty() {
                params.insert("album[0]".to_owned(), track.album.trim().to_owned());
            }
            match self
                .lastfm_signed_post(params, cfg.lastfm_api_secret.trim())
                .await
            {
                Ok(_) => {
                    log_info(
                        "lastfm",
                        &format!(
                            "Scrobbled \"{}\" after listening {} ms",
                            track.title.trim(),
                            action.listened_ms
                        ),
                    );
                    status_out = Some(format!("Scrobbled \"{}\"", track.title.trim()));
                }
                Err(e) => {
                    log_error("lastfm", &format!("Scrobble failed: {e}"));
                    status_out = Some(format!("Scrobble error: {e}"));
                }
            }
        }

        status_out
    }

    async fn process_listenbrainz_tick(
        &self,
        cfg: &IntegrationConfig,
        track: &TrackSnapshot,
    ) -> Option<String> {
        let action = self.take_scrobble_action(
            &self.listenbrainz_track,
            track,
            cfg.listenbrainz_scrobble_percent,
            "listenbrainz",
        )?;

        let mut status_out = None;
        let token = cfg.listenbrainz_token.trim();

        if action.now_playing {
            let body = listenbrainz_payload(track, None);
            if let Err(e) = self.listenbrainz_submit(token, body).await {
                log_error("listenbrainz", &format!("Now playing failed: {e}"));
            }
        }

        if action.scrobble {
            let body = listenbrainz_payload(track, Some(action.started_unix));
            match self.listenbrainz_submit(token, body).await {
                Ok(()) => {
                    log_info(
                        "listenbrainz",
                        &format!(
                            "Scrobbled \"{}\" after listening {} ms",
                            track.title.trim(),
                            action.listened_ms
                        ),
                    );
                    status_out = Some(format!("Scrobbled \"{}\"", track.title.trim()));
                }
                Err(e) => {
                    log_error("listenbrainz", &format!("Scrobble failed: {e}"));
                    status_out = Some(format!("Scrobble error: {e}"));
                }
            }
        }

        status_out
    }

    async fn listenbrainz_submit(&self, token: &str, body: Value) -> Result<(), String> {
        let resp = self
            .http
            .post(format!("{LISTENBRAINZ_API_ROOT}/submit-listens"))
            .header("Authorization", format!("Token {token}"))
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let text = resp.text().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            let msg = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_else(|| format!("HTTP {status}"));
            return Err(msg);
        }
        Ok(())
    }

    pub async fn validate_listenbrainz_token(&self, token: &str) -> Result<String, String> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err("Enter your ListenBrainz user token first".to_owned());
        }
        let resp = self
            .http
            .get(format!("{LISTENBRAINZ_API_ROOT}/validate-token"))
            .header("Authorization", format!("Token {trimmed}"))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = resp.status();
        let text = resp.text().await.map_err(|e| e.to_string())?;
        let val: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if !status.is_success() || !val.get("valid").and_then(Value::as_bool).unwrap_or(false) {
            let msg = val
                .get("message")
                .or_else(|| val.get("error"))
                .and_then(Value::as_str)
                .unwrap_or("Invalid ListenBrainz token");
            return Err(msg.to_owned());
        }
        let user = val
            .get("user_name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "ListenBrainz response missing user_name".to_owned())?;
        Ok(user.to_owned())
    }

    pub async fn start_lastfm_auth(
        &self,
        api_key: &str,
        api_secret: &str,
    ) -> Result<(String, String), String> {
        let key = api_key.trim();
        let secret = api_secret.trim();
        if key.is_empty() || secret.is_empty() {
            return Err("Enter your Last.fm API Key and Secret first".to_owned());
        }
        let mut params = BTreeMap::new();
        params.insert("method".to_owned(), "auth.getToken".to_owned());
        params.insert("api_key".to_owned(), key.to_owned());
        let val = self.lastfm_signed_get(params, secret).await?;
        let token = val
            .get("token")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Last.fm did not return an auth token".to_owned())?
            .to_owned();
        let url = format!("https://www.last.fm/api/auth/?api_key={key}&token={token}");
        Ok((token, url))
    }

    pub async fn complete_lastfm_auth(
        &self,
        api_key: &str,
        api_secret: &str,
        token: &str,
    ) -> Result<(String, String), String> {
        let key = api_key.trim();
        let secret = api_secret.trim();
        let tok = token.trim();
        if key.is_empty() || secret.is_empty() || tok.is_empty() {
            return Err("Missing API key, secret, or pending token".to_owned());
        }
        let mut params = BTreeMap::new();
        params.insert("method".to_owned(), "auth.getSession".to_owned());
        params.insert("api_key".to_owned(), key.to_owned());
        params.insert("token".to_owned(), tok.to_owned());
        let val = self.lastfm_signed_get(params, secret).await?;
        let username = val
            .pointer("/session/name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let sk = val
            .pointer("/session/key")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Authorization not yet approved in browser".to_owned())?
            .to_owned();
        Ok((username, sk))
    }

    async fn lastfm_signed_get(
        &self,
        mut params: BTreeMap<String, String>,
        secret: &str,
    ) -> Result<Value, String> {
        let sig = lastfm_api_sig(&params, secret);
        params.insert("api_sig".to_owned(), sig);
        params.insert("format".to_owned(), "json".to_owned());
        let resp = self
            .http
            .get(LASTFM_API_ROOT)
            .query(&params)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let val: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(msg) = val.get("message").and_then(Value::as_str) {
            return Err(msg.to_owned());
        }
        Ok(val)
    }

    async fn lastfm_signed_post(
        &self,
        mut params: BTreeMap<String, String>,
        secret: &str,
    ) -> Result<Value, String> {
        let sig = lastfm_api_sig(&params, secret);
        params.insert("api_sig".to_owned(), sig);
        params.insert("format".to_owned(), "json".to_owned());
        let resp = self
            .http
            .post(LASTFM_API_ROOT)
            .form(&params)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let val: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(msg) = val.get("message").and_then(Value::as_str) {
            return Err(msg.to_owned());
        }
        Ok(val)
    }
}

fn listenbrainz_payload(track: &TrackSnapshot, listened_at: Option<u64>) -> Value {
    let mut additional_info = json!({
        "media_player": "AMuseic",
        "submission_client": "AMuseic",
        "submission_client_version": env!("CARGO_PKG_VERSION"),
    });
    if track.duration_ms > 0
        && let Some(obj) = additional_info.as_object_mut()
    {
        obj.insert("duration_ms".to_owned(), json!(track.duration_ms));
    }

    let mut metadata = json!({
        "artist_name": track.artist.trim(),
        "track_name": track.title.trim(),
        "additional_info": additional_info,
    });
    if !track.album.trim().is_empty()
        && let Some(obj) = metadata.as_object_mut()
    {
        obj.insert("release_name".to_owned(), json!(track.album.trim()));
    }

    let mut item = json!({ "track_metadata": metadata });
    let listen_type = match listened_at {
        Some(ts) => {
            if let Some(obj) = item.as_object_mut() {
                obj.insert("listened_at".to_owned(), json!(ts));
            }
            "single"
        }
        None => "playing_now",
    };

    json!({
        "listen_type": listen_type,
        "payload": [item],
    })
}

fn lastfm_api_sig(params: &BTreeMap<String, String>, secret: &str) -> String {
    let mut raw = String::new();
    for (k, v) in params {
        if k == "format" || k == "callback" {
            continue;
        }
        raw.push_str(k);
        raw.push_str(v);
    }
    raw.push_str(secret);
    md5_hex(raw.as_bytes())
}

// Pure-Rust RFC 1321 MD5 for Last.fm api_sig (zero external dependencies)
fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            let j = i * 4;
            *w = u32::from_le_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(32);
    for w in [a0, b0, c0, d0] {
        for byte in w.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::IntegrationConfig;

    #[test]
    fn discord_state_defaults_to_artist_without_repeating_album() {
        let track = super::TrackSnapshot {
            artist: "LCD Soundsystem".into(),
            album: "x-ray eyes - Single".into(),
            ..Default::default()
        };
        for cfg in [
            IntegrationConfig::default(),
            serde_json::from_str("{}").unwrap(),
        ] {
            let state = super::format_template(&cfg.discord_state_format, &track);
            let album = super::format_template(&cfg.discord_large_text_format, &track);
            assert_eq!(state, "LCD Soundsystem");
            assert_eq!(album, "x-ray eyes - Single");
        }
    }

    #[test]
    fn discord_artwork_skips_urls_discord_rejects() {
        let short = format!("https://example.com/{}", "a".repeat(200));
        let long = format!("https://example.com/{}", "a".repeat(300));
        assert_eq!(super::discord_artwork_url(&short), Some(short.as_str()));
        assert_eq!(super::discord_artwork_url(&long), None);
        assert_eq!(super::discord_artwork_url("ftp://x"), None);
        assert_eq!(super::discord_artwork_url(""), None);
    }

    #[test]
    fn discord_button_only_links_catalog_tracks() {
        let catalog = super::TrackSnapshot {
            track_id: "1506824657".into(),
            storefront: "pl".into(),
            ..Default::default()
        };
        assert_eq!(
            super::discord_button_url(&catalog).as_deref(),
            Some("https://music.apple.com/pl/song/1506824657")
        );

        let upload = super::TrackSnapshot {
            track_id: "i.AbC123".into(),
            ..Default::default()
        };
        assert_eq!(super::discord_button_url(&upload), None);

        let unknown = super::TrackSnapshot::default();
        assert_eq!(super::discord_button_url(&unknown), None);
    }

    #[test]
    fn discord_reply_error_is_reported_only_for_error_events() {
        let rejected =
            br#"{"cmd":"SET_ACTIVITY","evt":"ERROR","data":{"code":4000,"message":"bad"}}"#;
        assert_eq!(
            super::discord_reply_error(rejected).as_deref(),
            Some(r#"{"code":4000,"message":"bad"}"#)
        );

        let accepted = br#"{"cmd":"SET_ACTIVITY","evt":null,"data":{}}"#;
        assert_eq!(super::discord_reply_error(accepted), None);
        assert_eq!(super::discord_reply_error(b"not json"), None);
    }

    #[test]
    fn wrapper_url_is_optional_and_reads_legacy_temari_setting() {
        let configured: IntegrationConfig =
            serde_json::from_str(r#"{"wrapperUrl":"http://127.0.0.1:12340"}"#)
                .expect("deserialize wrapper URL");
        assert_eq!(configured.wrapper_url, "http://127.0.0.1:12340");

        let legacy: IntegrationConfig =
            serde_json::from_str(r#"{"temariServerUrl":"http://127.0.0.1:12340"}"#)
                .expect("deserialize legacy Temari URL");
        assert_eq!(legacy.wrapper_url, "http://127.0.0.1:12340");

        let legacy: IntegrationConfig =
            serde_json::from_str("{}").expect("deserialize legacy integration config");
        assert!(legacy.wrapper_url.is_empty());
    }

    fn snap(id: &str, pos: u64, playing: bool) -> super::TrackSnapshot {
        super::TrackSnapshot {
            has_track: true,
            is_playing: playing,
            track_id: id.into(),
            title: "Title".into(),
            artist: "Artist".into(),
            position_ms: pos,
            duration_ms: 200_000,
            ..Default::default()
        }
    }

    #[test]
    fn scrobbles_after_listening_past_threshold() {
        let mut st = super::ScrobbleTrackState::default();
        let mut pos = 0;
        while pos <= 99_000 {
            assert!(!super::scrobble_decide(&mut st, &snap("t", pos, true), 50, 1000).scrobble);
            pos += 1_000;
        }
        assert!(super::scrobble_decide(&mut st, &snap("t", 100_000, true), 50, 1000).scrobble);
        assert!(!super::scrobble_decide(&mut st, &snap("t", 101_000, true), 50, 1000).scrobble);
    }

    #[test]
    fn paused_time_and_seeks_do_not_count() {
        let mut st = super::ScrobbleTrackState::default();
        super::scrobble_decide(&mut st, &snap("t", 0, true), 50, 1000);
        super::scrobble_decide(&mut st, &snap("t", 4_000, true), 50, 1000);
        super::scrobble_decide(&mut st, &snap("t", 8_000, false), 50, 1000);
        super::scrobble_decide(&mut st, &snap("t", 150_000, true), 50, 1000);
        assert!(!super::scrobble_decide(&mut st, &snap("t", 151_000, true), 50, 1000).scrobble);

        let switched = super::scrobble_decide(&mut st, &snap("b", 0, true), 50, 1000);
        assert_eq!(
            switched.left_unscrobbled,
            Some(("t::Title::Artist".to_owned(), 5_000, 100_000))
        );
    }

    #[test]
    fn new_track_resets_state() {
        let mut st = super::ScrobbleTrackState::default();
        super::scrobble_decide(&mut st, &snap("a", 0, true), 50, 1000);
        super::scrobble_decide(&mut st, &snap("a", 4_000, true), 50, 1000);
        let switched = super::scrobble_decide(&mut st, &snap("b", 0, true), 50, 2000);
        assert!(switched.track_started);
        assert!(switched.now_playing);
        assert!(!switched.scrobble);
        assert_eq!(switched.started_unix, 2000);
    }

    #[test]
    fn position_tick_for_another_track_is_ignored() {
        let mut last = snap("a", 200_000, true);
        assert!(!super::apply_position_tick(&mut last, "b", 1_000, 150_000));
        assert_eq!((last.position_ms, last.duration_ms), (200_000, 200_000));

        assert!(super::apply_position_tick(&mut last, "a", 201_000, 0));
        assert_eq!((last.position_ms, last.duration_ms), (201_000, 200_000));
    }

    #[test]
    fn repeat_of_same_track_scrobbles_again() {
        let mut st = super::ScrobbleTrackState::default();
        let mut pos = 0;
        while pos <= 200_000 {
            super::scrobble_decide(&mut st, &snap("t", pos, true), 50, 1000);
            pos += 1_000;
        }
        let replay = super::scrobble_decide(&mut st, &snap("t", 0, true), 50, 2000);
        assert!(replay.track_started);
        assert!(replay.now_playing);
        assert_eq!(replay.started_unix, 2000);

        let mut pos = 1_000;
        while pos < 100_000 {
            assert!(!super::scrobble_decide(&mut st, &snap("t", pos, true), 50, 2000).scrobble);
            pos += 1_000;
        }
        assert!(super::scrobble_decide(&mut st, &snap("t", 100_000, true), 50, 2000).scrobble);
    }

    #[test]
    fn listenbrainz_payload_formats_now_playing_and_single() {
        let mut track = snap("t1", 10_000, true);
        track.album = "Album".into();

        let now_playing = super::listenbrainz_payload(&track, None);
        assert_eq!(now_playing["listen_type"], "playing_now");
        assert!(now_playing["payload"][0].get("listened_at").is_none());
        assert_eq!(
            now_playing["payload"][0]["track_metadata"]["track_name"],
            "Title"
        );
        assert_eq!(
            now_playing["payload"][0]["track_metadata"]["artist_name"],
            "Artist"
        );
        assert_eq!(
            now_playing["payload"][0]["track_metadata"]["release_name"],
            "Album"
        );
        assert_eq!(
            now_playing["payload"][0]["track_metadata"]["additional_info"]["duration_ms"],
            200_000
        );

        let single = super::listenbrainz_payload(&track, Some(1_700_000_000));
        assert_eq!(single["listen_type"], "single");
        assert_eq!(single["payload"][0]["listened_at"], 1_700_000_000);
    }
}
