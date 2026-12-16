use amuseic_core::models::TrackItem;
use amuseic_playback::hls::HlsStreamEncryption;
use amuseic_playback::{
    AudioFormat, AudioQuality, OfflineSegmentMeta, OfflineSegmentSource, PlaybackError,
    RawAudioPackage, SerializableHlsEncryption,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

pub const OFFLINE_LEASE_DAYS: u64 = 30;
pub const OFFLINE_LEASE_SECS: u64 = OFFLINE_LEASE_DAYS * 24 * 60 * 60;
pub const DEFAULT_CACHE_MAX_BYTES: u64 = 512 * 1024 * 1024;
pub const MIN_CACHE_MAX_BYTES: u64 = 64 * 1024 * 1024;

const AUDIO_MAGIC: &[u8; 4] = b"AMA2";
const AUDIO_FORMAT_VERSION: u8 = 2;
const PURPOSE_TEMP_CACHE: u8 = 1;
const PURPOSE_OFFLINE_DOWNLOAD: u8 = 2;
const PURPOSE_OFFLINE_LYRICS: u8 = 3;
const PURPOSE_TEMP_INDEX: u8 = 4;
const PURPOSE_OFFLINE_INDEX: u8 = 5;
const PURPOSE_TRACK_MANIFEST: u8 = 6;
const KEYSTORE_MAGIC: &[u8; 4] = b"AMK2";
const KEYRING_SERVICE: &str = "com.amuseic.app";
const KEYRING_ACCOUNT: &str = "amuseic-audio-master-key-v2";
const CLOCK_ROLLBACK_GRACE_SECS: u64 = 3_600;
const KEYSTORE_PBKDF2_ITERS: u32 = 100_000;
const TEMP_INDEX_FILE: &str = "index.amidx";
const OFFLINE_INDEX_FILE: &str = "index.amidx";

pub fn default_amuseic_save_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("amuseic");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(appdata).join("amuseic");
        }
        if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return PathBuf::from(profile).join(".config").join("amuseic");
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join("amuseic");
        }
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join("amuseic")
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sha256_hex_prefix(input: &str, bytes_len: usize) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, input.as_bytes());
    let slice = &digest.as_ref()[..bytes_len.min(32)];
    let mut out = String::with_capacity(slice.len() * 2);
    for b in slice {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create dir {}: {e}", parent.display()))?;
    }
    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        ".{}.tmp.{}.{}.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("amuseic"),
        std::process::id(),
        unix_now_secs(),
        seq
    );
    let tmp_path = path.with_file_name(tmp_name);
    std::fs::write(&tmp_path, data)
        .map_err(|e| format!("write temp {}: {e}", tmp_path.display()))?;
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!(
            "rename {} -> {}: {err}",
            tmp_path.display(),
            path.display()
        ));
    }
    Ok(())
}

fn set_owner_only_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn use_os_keyring() -> bool {
    if std::env::var_os("AMUSEIC_NO_KEYCHAIN").is_some()
        || std::env::args().any(|a| a.starts_with("--grab=") || a == "--no-keychain")
    {
        return false;
    }
    if std::env::var_os("AMUSEIC_USE_KEYCHAIN").is_some() {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        let is_bundled = std::env::current_exe()
            .ok()
            .and_then(|p| p.to_str().map(|s| s.contains(".app/Contents/MacOS/")))
            .unwrap_or(false);
        if !is_bundled {
            return false;
        }
    }
    true
}

fn machine_binding_material() -> Vec<u8> {
    let mut material = Vec::new();
    material.extend_from_slice(KEYRING_SERVICE.as_bytes());
    material.push(b':');

    #[cfg(target_os = "linux")]
    {
        if let Ok(id) = std::fs::read_to_string("/etc/machine-id")
            .or_else(|_| std::fs::read_to_string("/var/lib/dbus/machine-id"))
        {
            material.extend_from_slice(id.trim().as_bytes());
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("ioreg")
            .args(["-rd1", "-c", "IOPlatformExpertDevice"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.contains("IOPlatformUUID") {
                    material.extend_from_slice(line.trim().as_bytes());
                    break;
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        for var in ["COMPUTERNAME", "USERDOMAIN", "PROCESSOR_IDENTIFIER"] {
            if let Ok(v) = std::env::var(var) {
                material.extend_from_slice(v.as_bytes());
                material.push(b':');
            }
        }
    }

    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "amuseic".into());
    material.extend_from_slice(user.as_bytes());
    material
}

fn derive_keystore_wrap_key(salt: &[u8], pepper: &[u8; 32]) -> [u8; 32] {
    let mut ikm = machine_binding_material();
    ikm.extend_from_slice(b":amuseic-audio-keystore-v2:");
    ikm.extend_from_slice(pepper);

    let mut key = [0u8; 32];
    let iters = NonZeroU32::new(KEYSTORE_PBKDF2_ITERS).unwrap();
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, iters, salt, &ikm, &mut key);
    key
}

fn load_or_create_master_key(save_dir: &Path, allow_keyring: bool) -> Result<[u8; 32], String> {
    if allow_keyring
        && use_os_keyring()
        && let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT)
        && let Ok(encoded) = entry.get_password()
        && let Ok(decoded) = B64.decode(encoded.trim())
        && decoded.len() == 32
    {
        let mut key = [0u8; 32];
        key.copy_from_slice(&decoded);
        return Ok(key);
    }

    let keyfile_path = save_dir.join(".audio_keystore");
    // Format: AMK2 (4) || salt (16) || pepper (32) || nonce (12) || sealed_master (32 + 16)
    if let Ok(bytes) = std::fs::read(&keyfile_path)
        && bytes.len() >= 4 + 16 + 32 + 12 + 32 + 16
        && &bytes[..4] == KEYSTORE_MAGIC
    {
        let salt = &bytes[4..20];
        let mut pepper = [0u8; 32];
        pepper.copy_from_slice(&bytes[20..52]);
        let mut nonce_bytes = [0u8; 12];
        nonce_bytes.copy_from_slice(&bytes[52..64]);
        let wrap_key = derive_keystore_wrap_key(salt, &pepper);
        if let Ok(unbound) = UnboundKey::new(&AES_256_GCM, &wrap_key) {
            let aead = LessSafeKey::new(unbound);
            let nonce = Nonce::assume_unique_for_key(nonce_bytes);
            let mut buf = bytes[64..].to_vec();
            if let Ok(plain) = aead.open_in_place(nonce, Aad::from(KEYSTORE_MAGIC), &mut buf)
                && plain.len() == 32
            {
                let mut key = [0u8; 32];
                key.copy_from_slice(plain);
                return Ok(key);
            }
        }
    }

    let rng = SystemRandom::new();
    let mut master = [0u8; 32];
    rng.fill(&mut master)
        .map_err(|_| "failed to generate random master encryption key".to_owned())?;

    if allow_keyring
        && use_os_keyring()
        && let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT)
        && entry.set_password(&B64.encode(master)).is_ok()
    {
        return Ok(master);
    }

    let mut salt = [0u8; 16];
    let mut pepper = [0u8; 32];
    let mut nonce_bytes = [0u8; 12];
    rng.fill(&mut salt)
        .map_err(|_| "failed to generate keystore salt".to_owned())?;
    rng.fill(&mut pepper)
        .map_err(|_| "failed to generate keystore pepper".to_owned())?;
    rng.fill(&mut nonce_bytes)
        .map_err(|_| "failed to generate keystore nonce".to_owned())?;
    let wrap_key = derive_keystore_wrap_key(&salt, &pepper);
    let unbound = UnboundKey::new(&AES_256_GCM, &wrap_key)
        .map_err(|_| "failed to initialize keystore cipher".to_owned())?;
    let aead = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut sealed = master.to_vec();
    aead.seal_in_place_append_tag(nonce, Aad::from(KEYSTORE_MAGIC), &mut sealed)
        .map_err(|_| "failed to seal audio keystore".to_owned())?;

    let mut out = Vec::with_capacity(4 + 16 + 32 + 12 + sealed.len());
    out.extend_from_slice(KEYSTORE_MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&pepper);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&sealed);
    atomic_write(&keyfile_path, &out)?;
    set_owner_only_permissions(&keyfile_path);

    Ok(master)
}

fn derive_file_key(master_key: &[u8; 32], purpose: u8, track_key: &str, salt: &[u8]) -> [u8; 32] {
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    ctx.update(master_key);
    ctx.update(b":amuseic-audio-v2:");
    ctx.update(&[purpose]);
    ctx.update(b":");
    ctx.update(track_key.as_bytes());
    ctx.update(b":");
    ctx.update(salt);
    let digest = ctx.finish();
    let mut out = [0u8; 32];
    out.copy_from_slice(digest.as_ref());
    out
}

fn build_audio_aad(purpose: u8, salt: &[u8], track_key: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(6 + salt.len() + track_key.len());
    aad.extend_from_slice(AUDIO_MAGIC);
    aad.push(AUDIO_FORMAT_VERSION);
    aad.push(purpose);
    aad.extend_from_slice(salt);
    aad.extend_from_slice(track_key.as_bytes());
    aad
}

pub fn encrypt_audio_payload(
    master_key: &[u8; 32],
    purpose: u8,
    track_key: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    let rng = SystemRandom::new();
    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    rng.fill(&mut salt)
        .map_err(|_| "failed to generate encryption salt".to_owned())?;
    rng.fill(&mut nonce_bytes)
        .map_err(|_| "failed to generate encryption nonce".to_owned())?;

    let file_key = derive_file_key(master_key, purpose, track_key, &salt);
    let unbound = UnboundKey::new(&AES_256_GCM, &file_key)
        .map_err(|_| "failed to create AES-256-GCM key".to_owned())?;
    let aead = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let aad = build_audio_aad(purpose, &salt, track_key);

    let mut in_out = plaintext.to_vec();
    aead.seal_in_place_append_tag(nonce, Aad::from(&aad), &mut in_out)
        .map_err(|_| "AES-256-GCM encryption failed".to_owned())?;

    let mut blob = Vec::with_capacity(4 + 1 + 1 + 16 + 12 + in_out.len());
    blob.extend_from_slice(AUDIO_MAGIC);
    blob.push(AUDIO_FORMAT_VERSION);
    blob.push(purpose);
    blob.extend_from_slice(&salt);
    blob.extend_from_slice(&nonce_bytes);
    blob.extend_from_slice(&in_out);
    Ok(blob)
}

pub fn decrypt_audio_payload(
    master_key: &[u8; 32],
    expected_purpose: u8,
    track_key: &str,
    blob: &[u8],
) -> Result<Vec<u8>, String> {
    if blob.len() < 34 + 16 {
        return Err("encrypted payload is truncated".into());
    }
    if &blob[..4] != AUDIO_MAGIC {
        return Err("invalid encrypted payload header".into());
    }
    if blob[4] != AUDIO_FORMAT_VERSION {
        return Err(format!("unsupported encrypted payload version {}", blob[4]));
    }
    if blob[5] != expected_purpose {
        return Err("encrypted payload purpose mismatch".into());
    }
    let salt = &blob[6..22];
    let mut nonce_bytes = [0u8; 12];
    nonce_bytes.copy_from_slice(&blob[22..34]);

    let file_key = derive_file_key(master_key, expected_purpose, track_key, salt);
    let unbound = UnboundKey::new(&AES_256_GCM, &file_key)
        .map_err(|_| "failed to create AES-256-GCM key".to_owned())?;
    let aead = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let aad = build_audio_aad(expected_purpose, salt, track_key);

    let mut buf = blob[34..].to_vec();
    let plain = aead
        .open_in_place(nonce, Aad::from(&aad), &mut buf)
        .map_err(|_| "encrypted payload authentication failed".to_owned())?;
    Ok(plain.to_vec())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredSegmentedManifest {
    init_plain: Vec<u8>,
    segments: Vec<OfflineSegmentMeta>,
    total_duration_ms: u64,
    format: AudioFormat,
    encryption: Option<SerializableHlsEncryption>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum StoredPackageKind {
    SegmentedHls,
    Progressive,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TempCacheEntry {
    pub cache_key: String,
    pub track_id: String,
    #[serde(default)]
    pub catalog_id: String,
    pub audio_quality: AudioQuality,
    pub audio_format: AudioFormat,
    #[serde(default)]
    pub duration_ms: u64,
    pub dir_name: String,
    package_kind: StoredPackageKind,
    pub size_bytes: u64,
    pub cached_at: u64,
    pub last_accessed_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TempCacheIndex {
    version: u32,
    entries: HashMap<String, TempCacheEntry>,
}

impl Default for TempCacheIndex {
    fn default() -> Self {
        Self {
            version: 2,
            entries: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineLyricsPayload {
    pub kind: String,
    pub provider: String,
    pub data: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineTrackRecord {
    pub track: TrackItem,
    pub audio_quality: AudioQuality,
    pub audio_format: AudioFormat,
    pub dir_name: String,
    package_kind: StoredPackageKind,
    #[serde(default)]
    pub lyrics_file_name: String,
    #[serde(default)]
    pub artwork_file_name: String,
    pub size_bytes: u64,
    pub downloaded_at: u64,
    pub last_verified_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingOfflineRedownload {
    pub track: TrackItem,
    pub audio_quality: AudioQuality,
}

#[derive(Debug, Clone, Deserialize)]
struct LegacyOfflineTrackRecord {
    track: TrackItem,
    #[serde(default)]
    audio_quality: AudioQuality,
}

#[derive(Debug, Clone, Deserialize)]
struct LegacyOfflineDownloadIndex {
    #[serde(default)]
    tracks: HashMap<String, LegacyOfflineTrackRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OfflineDownloadIndex {
    version: u32,
    #[serde(default)]
    last_online_verified_at: u64,
    #[serde(default = "default_lease_days")]
    lease_days: u64,
    tracks: HashMap<String, OfflineTrackRecord>,
    #[serde(default)]
    pending_redownloads: HashMap<String, PendingOfflineRedownload>,
}

fn default_lease_days() -> u64 {
    OFFLINE_LEASE_DAYS
}

impl Default for OfflineDownloadIndex {
    fn default() -> Self {
        Self {
            version: 2,
            last_online_verified_at: 0,
            lease_days: OFFLINE_LEASE_DAYS,
            tracks: HashMap::new(),
            pending_redownloads: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum CachedAudioPayload {
    Segmented(Arc<dyn OfflineSegmentSource>),
    Progressive(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct CachedAudioHit {
    pub payload: CachedAudioPayload,
    pub format: AudioFormat,
    pub is_offline_download: bool,
}

#[derive(Debug)]
struct OfflineHlsSource {
    track_dir: PathBuf,
    canonical_key: String,
    purpose: u8,
    master_key: [u8; 32],
    init_plain: Vec<u8>,
    segments: Vec<OfflineSegmentMeta>,
    total_duration_ms: u64,
    format: AudioFormat,
    encryption: Option<HlsStreamEncryption>,
}

impl OfflineSegmentSource for OfflineHlsSource {
    fn init_plain(&self) -> &[u8] {
        &self.init_plain
    }

    fn segments(&self) -> &[OfflineSegmentMeta] {
        &self.segments
    }

    fn total_duration_ms(&self) -> u64 {
        self.total_duration_ms
    }

    fn format(&self) -> AudioFormat {
        self.format
    }

    fn encryption(&self) -> Option<&HlsStreamEncryption> {
        self.encryption.as_ref()
    }

    fn read_raw_segment(&self, idx: usize) -> Result<Vec<u8>, PlaybackError> {
        if idx >= self.segments.len() {
            return Err(PlaybackError::Io(format!(
                "offline segment index {idx} out of bounds"
            )));
        }
        let seg_path = self.track_dir.join(format!("seg_{idx:04}.am2"));
        let blob = std::fs::read(&seg_path)
            .map_err(|e| PlaybackError::Io(format!("read {}: {e}", seg_path.display())))?;
        let seg_key = format!("{}:seg:{idx}", self.canonical_key);
        decrypt_audio_payload(&self.master_key, self.purpose, &seg_key, &blob)
            .map_err(PlaybackError::Decode)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadTaskInfo {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artwork_url: String,
    pub progress: f32,
    pub stage: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OfflineStorageStats {
    pub save_dir: String,
    pub cache_enabled: bool,
    pub cache_max_bytes: u64,
    pub cache_used_bytes: u64,
    pub cache_track_count: usize,
    pub offline_used_bytes: u64,
    pub offline_track_count: usize,
    pub lease_days: u64,
    pub last_online_verified_at: u64,
    pub days_remaining: i64,
    pub lease_expired: bool,
    pub last_purged_count: usize,
    pub downloaded_ids: Vec<String>,
    pub downloading_ids: Vec<String>,
    pub active_downloads: Vec<DownloadTaskInfo>,
}

struct StorageInner {
    cache_enabled: bool,
    cache_max_bytes: u64,
    temp_index: TempCacheIndex,
    offline_index: OfflineDownloadIndex,
    active_downloads: HashMap<String, DownloadTaskInfo>,
    caching_keys: HashSet<String>,
    last_purged_count: usize,
}

pub struct OfflineStorageManager {
    save_dir: PathBuf,
    cache_dir: PathBuf,
    offline_dir: PathBuf,
    master_key: [u8; 32],
    state: Mutex<StorageInner>,
}

fn cleanup_legacy_v1_artifacts(dir: &Path) {
    let legacy_index = dir.join("index.json");
    if legacy_index.exists() {
        let _ = std::fs::remove_file(legacy_index);
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && let Some(ext) = path.extension().and_then(|e| e.to_str())
                && matches!(ext, "amcache" | "amoff" | "amlyr")
            {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

fn write_package_dir(
    master_key: &[u8; 32],
    purpose: u8,
    track_key: &str,
    dest_dir: &Path,
    package: &RawAudioPackage,
) -> Result<(StoredPackageKind, AudioFormat, u64), String> {
    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_dir = dest_dir.with_file_name(format!(
        ".{}.tmp.{}.{}",
        dest_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("pkg"),
        std::process::id(),
        seq
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("create temp package dir {}: {e}", tmp_dir.display()))?;

    let mut total_bytes = 0u64;
    let (kind, format) = match package {
        RawAudioPackage::SegmentedHls {
            init_plain,
            segments,
            total_duration_ms,
            format,
            encryption,
        } => {
            if segments.is_empty() {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err("segmented audio package has no segments".into());
            }
            let mut seg_metas = Vec::with_capacity(segments.len());
            for (idx, seg) in segments.iter().enumerate() {
                let seg_key = format!("{track_key}:seg:{idx}");
                let enc_seg = encrypt_audio_payload(master_key, purpose, &seg_key, &seg.bytes)?;
                total_bytes = total_bytes.saturating_add(enc_seg.len() as u64);
                let seg_path = tmp_dir.join(format!("seg_{idx:04}.am2"));
                if let Err(e) = std::fs::write(&seg_path, &enc_seg) {
                    let _ = std::fs::remove_dir_all(&tmp_dir);
                    return Err(format!("write segment {}: {e}", seg_path.display()));
                }
                seg_metas.push(OfflineSegmentMeta {
                    start_ms: seg.start_ms,
                    duration_ms: seg.duration_ms,
                });
            }

            let manifest = StoredSegmentedManifest {
                init_plain: init_plain.clone(),
                segments: seg_metas,
                total_duration_ms: *total_duration_ms,
                format: *format,
                encryption: encryption.clone(),
            };
            let manifest_bytes = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
            let manifest_key = format!("{track_key}:manifest");
            let enc_manifest = encrypt_audio_payload(
                master_key,
                PURPOSE_TRACK_MANIFEST,
                &manifest_key,
                &manifest_bytes,
            )?;
            total_bytes = total_bytes.saturating_add(enc_manifest.len() as u64);
            let manifest_path = tmp_dir.join("manifest.am2");
            if let Err(e) = std::fs::write(&manifest_path, &enc_manifest) {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err(format!("write manifest {}: {e}", manifest_path.display()));
            }
            (StoredPackageKind::SegmentedHls, *format)
        }
        RawAudioPackage::Progressive { bytes, format } => {
            if bytes.is_empty() {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err("progressive audio package is empty".into());
            }
            let prog_key = format!("{track_key}:prog");
            let enc = encrypt_audio_payload(master_key, purpose, &prog_key, bytes)?;
            total_bytes = enc.len() as u64;
            let prog_path = tmp_dir.join("audio.am2");
            if let Err(e) = std::fs::write(&prog_path, &enc) {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err(format!(
                    "write progressive audio {}: {e}",
                    prog_path.display()
                ));
            }
            (StoredPackageKind::Progressive, *format)
        }
    };

    let _ = std::fs::remove_dir_all(dest_dir);
    if let Err(e) = std::fs::rename(&tmp_dir, dest_dir) {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "rename {} -> {}: {e}",
            tmp_dir.display(),
            dest_dir.display()
        ));
    }

    Ok((kind, format, total_bytes))
}

fn load_package_dir(
    master_key: &[u8; 32],
    purpose: u8,
    track_key: &str,
    track_dir: &Path,
    kind: StoredPackageKind,
) -> Result<(CachedAudioPayload, AudioFormat), String> {
    match kind {
        StoredPackageKind::SegmentedHls => {
            let manifest_blob = std::fs::read(track_dir.join("manifest.am2"))
                .map_err(|e| format!("read manifest: {e}"))?;
            let manifest_key = format!("{track_key}:manifest");
            let plain = decrypt_audio_payload(
                master_key,
                PURPOSE_TRACK_MANIFEST,
                &manifest_key,
                &manifest_blob,
            )?;
            let manifest: StoredSegmentedManifest =
                serde_json::from_slice(&plain).map_err(|e| format!("parse manifest: {e}"))?;
            let encryption = manifest.encryption.map(|s| HlsStreamEncryption {
                defaults: s.defaults,
                keys: s.keys.into_iter().collect(),
                fairplay_templates: HashMap::new(),
            });
            let format = manifest.format;
            let src = Arc::new(OfflineHlsSource {
                track_dir: track_dir.to_path_buf(),
                canonical_key: track_key.to_owned(),
                purpose,
                master_key: *master_key,
                init_plain: manifest.init_plain,
                segments: manifest.segments,
                total_duration_ms: manifest.total_duration_ms,
                format,
                encryption,
            });
            Ok((CachedAudioPayload::Segmented(src), format))
        }
        StoredPackageKind::Progressive => {
            let blob = std::fs::read(track_dir.join("audio.am2"))
                .map_err(|e| format!("read progressive audio: {e}"))?;
            let prog_key = format!("{track_key}:prog");
            let bytes = decrypt_audio_payload(master_key, purpose, &prog_key, &blob)?;
            if bytes.is_empty() {
                return Err("progressive audio payload is empty".into());
            }
            Ok((CachedAudioPayload::Progressive(bytes), AudioFormat::Unknown))
        }
    }
}

impl OfflineStorageManager {
    pub fn new_default() -> Self {
        Self::new_in_dir(default_amuseic_save_dir(), true)
    }

    pub fn new_in_dir(save_dir: PathBuf, allow_keyring: bool) -> Self {
        let cache_dir = save_dir.join("audio_cache");
        let offline_dir = save_dir.join("offline_downloads");
        let _ = std::fs::create_dir_all(&cache_dir);
        let _ = std::fs::create_dir_all(&offline_dir);

        let master_key =
            load_or_create_master_key(&save_dir, allow_keyring).unwrap_or_else(|err| {
                tracing::warn!("falling back to ephemeral audio storage key: {err}");
                let mut fallback = [0u8; 32];
                let _ = SystemRandom::new().fill(&mut fallback);
                fallback
            });

        let temp_index = Self::load_encrypted_index::<TempCacheIndex>(
            &master_key,
            PURPOSE_TEMP_INDEX,
            "temp_index",
            &cache_dir.join(TEMP_INDEX_FILE),
        )
        .unwrap_or_default();
        let mut offline_index = Self::load_encrypted_index::<OfflineDownloadIndex>(
            &master_key,
            PURPOSE_OFFLINE_INDEX,
            "offline_index",
            &offline_dir.join(OFFLINE_INDEX_FILE),
        )
        .unwrap_or_default();

        // Preserve legacy v1 download list before cleaning up v1 artifacts so tracks
        // are automatically re-downloaded in the background into the v2 DRM format.
        let legacy_offline_index_path = offline_dir.join("index.json");
        let mut migrated_legacy = false;
        if let Ok(legacy_raw) = std::fs::read_to_string(&legacy_offline_index_path)
            && let Ok(legacy) = serde_json::from_str::<LegacyOfflineDownloadIndex>(&legacy_raw)
        {
            for (legacy_key, rec) in legacy.tracks {
                let mut canon = canonical_track_id(&rec.track.id, &rec.track.catalog_id);
                if canon.is_empty() {
                    canon = legacy_key;
                }
                if !canon.is_empty() && !offline_index.tracks.contains_key(&canon) {
                    offline_index.pending_redownloads.insert(
                        canon,
                        PendingOfflineRedownload {
                            track: rec.track,
                            audio_quality: rec.audio_quality,
                        },
                    );
                    migrated_legacy = true;
                }
            }
        }

        if migrated_legacy {
            let enc = serde_json::to_vec(&offline_index).ok().and_then(|raw| {
                encrypt_audio_payload(&master_key, PURPOSE_OFFLINE_INDEX, "offline_index", &raw)
                    .ok()
            });
            if let Some(blob) = enc {
                let _ = atomic_write(&offline_dir.join(OFFLINE_INDEX_FILE), &blob);
            }
        }

        cleanup_legacy_v1_artifacts(&cache_dir);
        cleanup_legacy_v1_artifacts(&offline_dir);

        let mgr = Self {
            save_dir,
            cache_dir,
            offline_dir,
            master_key,
            state: Mutex::new(StorageInner {
                cache_enabled: true,
                cache_max_bytes: DEFAULT_CACHE_MAX_BYTES,
                temp_index,
                offline_index,
                active_downloads: HashMap::new(),
                caching_keys: HashSet::new(),
                last_purged_count: 0,
            }),
        };
        let _ = mgr.enforce_offline_lease_at(unix_now_secs());
        mgr
    }

    fn load_encrypted_index<T: for<'de> Deserialize<'de>>(
        master_key: &[u8; 32],
        purpose: u8,
        key: &str,
        path: &Path,
    ) -> Option<T> {
        let blob = std::fs::read(path).ok()?;
        let plain = decrypt_audio_payload(master_key, purpose, key, &blob).ok()?;
        serde_json::from_slice(&plain).ok()
    }

    pub fn save_dir(&self) -> &Path {
        &self.save_dir
    }

    pub fn set_cache_config(&self, enabled: bool, max_bytes: u64) {
        let clamped = max_bytes.max(MIN_CACHE_MAX_BYTES);
        let mut to_remove = Vec::new();
        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            g.cache_enabled = enabled;
            g.cache_max_bytes = clamped;
            if enabled {
                to_remove = evict_temp_cache_lru(&mut g.temp_index, clamped);
                if !to_remove.is_empty() {
                    let _ = self.save_temp_index_locked(&g.temp_index);
                }
            }
        }
        for dname in to_remove {
            let _ = std::fs::remove_dir_all(self.cache_dir.join(dname));
        }
    }

    pub fn is_cache_enabled(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cache_enabled
    }

    pub fn record_online_checkin(&self) {
        self.record_online_checkin_at(unix_now_secs());
    }

    pub fn record_online_checkin_at(&self, now: u64) {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let prev = g.offline_index.last_online_verified_at;
        if now == 0 {
            return;
        }
        g.offline_index.last_online_verified_at = now;
        for rec in g.offline_index.tracks.values_mut() {
            rec.last_verified_at = now;
        }
        if prev != now {
            let _ = self.save_offline_index_locked(&g.offline_index);
        }
    }

    pub fn enforce_offline_lease(&self) -> usize {
        self.enforce_offline_lease_at(unix_now_secs())
    }

    pub fn enforce_offline_lease_at(&self, now: u64) -> usize {
        let mut offline_dirs_to_delete = Vec::new();
        let mut offline_lyrics_to_delete = Vec::new();
        let mut cache_dirs_to_delete = Vec::new();
        let mut purged_offline = 0usize;

        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let lease_secs = g
                .offline_index
                .lease_days
                .max(1)
                .saturating_mul(24 * 60 * 60);

            let global_last = g.offline_index.last_online_verified_at;
            let global_expired = global_last > 0
                && (now.saturating_sub(global_last) >= lease_secs
                    || now.saturating_add(CLOCK_ROLLBACK_GRACE_SECS) < global_last);

            let mut expired_keys = Vec::new();
            for (k, rec) in &g.offline_index.tracks {
                let rec_last = if rec.last_verified_at > 0 {
                    rec.last_verified_at
                } else {
                    rec.downloaded_at
                };
                let rec_expired = global_expired
                    || (rec_last > 0
                        && (now.saturating_sub(rec_last) >= lease_secs
                            || now.saturating_add(CLOCK_ROLLBACK_GRACE_SECS) < rec_last));
                if rec_expired || !self.offline_dir.join(&rec.dir_name).is_dir() {
                    expired_keys.push(k.clone());
                }
            }

            if !expired_keys.is_empty() {
                for k in expired_keys {
                    if let Some(rec) = g.offline_index.tracks.remove(&k) {
                        offline_dirs_to_delete.push(rec.dir_name);
                        if !rec.lyrics_file_name.is_empty() {
                            offline_lyrics_to_delete.push(rec.lyrics_file_name);
                        }
                        if !rec.artwork_file_name.is_empty() {
                            offline_lyrics_to_delete.push(rec.artwork_file_name);
                        }
                        purged_offline += 1;
                    }
                }
                g.last_purged_count = purged_offline;
                let _ = self.save_offline_index_locked(&g.offline_index);
            }

            let mut expired_cache_keys = Vec::new();
            for (k, entry) in &g.temp_index.entries {
                let age_expired = entry.cached_at > 0
                    && (now.saturating_sub(entry.cached_at) >= OFFLINE_LEASE_SECS
                        || now.saturating_add(CLOCK_ROLLBACK_GRACE_SECS) < entry.cached_at);
                if age_expired || !self.cache_dir.join(&entry.dir_name).is_dir() {
                    expired_cache_keys.push(k.clone());
                }
            }
            if !expired_cache_keys.is_empty() {
                for k in expired_cache_keys {
                    if let Some(entry) = g.temp_index.entries.remove(&k) {
                        cache_dirs_to_delete.push(entry.dir_name);
                    }
                }
                let _ = self.save_temp_index_locked(&g.temp_index);
            }
        }

        for dname in offline_dirs_to_delete {
            let _ = std::fs::remove_dir_all(self.offline_dir.join(dname));
        }
        for fname in offline_lyrics_to_delete {
            let _ = std::fs::remove_file(self.offline_dir.join(fname));
        }
        for dname in cache_dirs_to_delete {
            let _ = std::fs::remove_dir_all(self.cache_dir.join(dname));
        }

        purged_offline
    }

    pub fn begin_download_task(&self, canonical_id: &str, track: &TrackItem) -> bool {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if g.active_downloads.contains_key(canonical_id) {
            return false;
        }
        g.active_downloads.insert(
            canonical_id.to_owned(),
            DownloadTaskInfo {
                id: canonical_id.to_owned(),
                title: track.title.clone(),
                artist: track.artist_name.clone(),
                artwork_url: track.artwork_url.clone(),
                progress: 0.1,
                stage: "resolving".to_owned(),
            },
        );
        true
    }

    pub fn update_download_progress(&self, canonical_id: &str, progress: f32, stage: &str) {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task) = g.active_downloads.get_mut(canonical_id) {
            task.progress = progress.clamp(0.0, 1.0);
            task.stage = stage.to_owned();
        }
    }

    pub fn finish_download_task(&self, canonical_id: &str) {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        g.active_downloads.remove(canonical_id);
    }

    pub fn try_begin_temp_cache(&self, track_id: &str, quality: AudioQuality) -> bool {
        let key = temp_cache_key(track_id, quality);
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !g.cache_enabled || g.temp_index.entries.contains_key(&key) {
            return false;
        }
        g.caching_keys.insert(key)
    }

    pub fn finish_temp_cache(&self, track_id: &str, quality: AudioQuality) {
        let key = temp_cache_key(track_id, quality);
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        g.caching_keys.remove(&key);
    }

    pub fn store_offline_download(
        &self,
        track: TrackItem,
        audio_quality: AudioQuality,
        package: &RawAudioPackage,
    ) -> Result<OfflineTrackRecord, String> {
        let canonical_id = canonical_track_id(&track.id, &track.catalog_id);
        if canonical_id.is_empty() {
            return Err("track has no valid id".into());
        }

        let dir_name = format!("{}.am2", sha256_hex_prefix(&canonical_id, 16));
        let dest_dir = self.offline_dir.join(&dir_name);
        let (package_kind, audio_format, size_bytes) = write_package_dir(
            &self.master_key,
            PURPOSE_OFFLINE_DOWNLOAD,
            &canonical_id,
            &dest_dir,
            package,
        )?;

        let now = unix_now_secs();
        let record = OfflineTrackRecord {
            track,
            audio_quality,
            audio_format,
            dir_name,
            package_kind,
            lyrics_file_name: String::new(),
            artwork_file_name: String::new(),
            size_bytes,
            downloaded_at: now,
            last_verified_at: now,
        };

        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        g.offline_index.last_online_verified_at = now;
        g.offline_index.lease_days = OFFLINE_LEASE_DAYS;
        g.offline_index.pending_redownloads.remove(&canonical_id);
        g.offline_index.tracks.insert(canonical_id, record.clone());
        g.last_purged_count = 0;
        self.save_offline_index_locked(&g.offline_index)?;
        Ok(record)
    }

    pub fn has_pending_redownloads(&self) -> bool {
        !self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .offline_index
            .pending_redownloads
            .is_empty()
    }

    pub fn pending_redownloads(&self) -> Vec<(TrackItem, AudioQuality)> {
        let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        g.offline_index
            .pending_redownloads
            .values()
            .map(|p| (p.track.clone(), p.audio_quality))
            .collect()
    }

    pub fn store_temp_cache(
        &self,
        track_id: &str,
        catalog_id: &str,
        audio_quality: AudioQuality,
        duration_ms: u64,
        package: &RawAudioPackage,
    ) -> Result<(), String> {
        let canonical_id = canonical_track_id(track_id, catalog_id);
        if canonical_id.is_empty() {
            return Ok(());
        }
        let max_bytes = {
            let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !g.cache_enabled {
                return Ok(());
            }
            g.cache_max_bytes
        };

        let key = temp_cache_key(&canonical_id, audio_quality);
        let dir_name = format!("{}.am2", sha256_hex_prefix(&key, 16));
        let dest_dir = self.cache_dir.join(&dir_name);
        let (package_kind, audio_format, size_bytes) = write_package_dir(
            &self.master_key,
            PURPOSE_TEMP_CACHE,
            &key,
            &dest_dir,
            package,
        )?;
        if size_bytes > max_bytes {
            let _ = std::fs::remove_dir_all(&dest_dir);
            return Ok(());
        }

        let now = unix_now_secs();
        let entry = TempCacheEntry {
            cache_key: key.clone(),
            track_id: track_id.to_owned(),
            catalog_id: catalog_id.to_owned(),
            audio_quality,
            audio_format,
            duration_ms,
            dir_name,
            package_kind,
            size_bytes,
            cached_at: now,
            last_accessed_at: now,
        };

        let to_remove = {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            g.temp_index.entries.insert(key, entry);
            let limit = g.cache_max_bytes;
            let evicted = evict_temp_cache_lru(&mut g.temp_index, limit);
            let _ = self.save_temp_index_locked(&g.temp_index);
            evicted
        };
        for dname in to_remove {
            let _ = std::fs::remove_dir_all(self.cache_dir.join(dname));
        }
        Ok(())
    }

    pub fn load_local_audio(
        &self,
        track_id: &str,
        catalog_id: &str,
        preferred_quality: AudioQuality,
    ) -> Option<CachedAudioHit> {
        let _ = self.enforce_offline_lease();

        let offline_match: Option<(String, String, AudioFormat, StoredPackageKind)> = {
            let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            find_offline_record(&g.offline_index.tracks, track_id, catalog_id).map(|(k, rec)| {
                (
                    k.clone(),
                    rec.dir_name.clone(),
                    rec.audio_format,
                    rec.package_kind,
                )
            })
        };
        if let Some((canonical_key, dir_name, rec_fmt, kind)) = offline_match {
            let track_dir = self.offline_dir.join(&dir_name);
            match load_package_dir(
                &self.master_key,
                PURPOSE_OFFLINE_DOWNLOAD,
                &canonical_key,
                &track_dir,
                kind,
            ) {
                Ok((payload, pkg_fmt)) => {
                    let format = if pkg_fmt != AudioFormat::Unknown {
                        pkg_fmt
                    } else {
                        rec_fmt
                    };
                    return Some(CachedAudioHit {
                        payload,
                        format,
                        is_offline_download: true,
                    });
                }
                Err(err) => {
                    tracing::warn!("failed to load offline track {canonical_key}: {err}");
                }
            }
        }

        let cache_match: Option<(String, String, AudioFormat, StoredPackageKind)> = {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !g.cache_enabled {
                None
            } else {
                let found_key = find_temp_cache_key(
                    &g.temp_index.entries,
                    track_id,
                    catalog_id,
                    preferred_quality,
                );
                if let Some(k) = found_key {
                    let now = unix_now_secs();
                    let res = g.temp_index.entries.get_mut(&k).map(|e| {
                        e.last_accessed_at = now;
                        (
                            e.cache_key.clone(),
                            e.dir_name.clone(),
                            e.audio_format,
                            e.package_kind,
                        )
                    });
                    let _ = self.save_temp_index_locked(&g.temp_index);
                    res
                } else {
                    None
                }
            }
        };

        if let Some((cache_key, dir_name, entry_fmt, kind)) = cache_match {
            let track_dir = self.cache_dir.join(&dir_name);
            match load_package_dir(
                &self.master_key,
                PURPOSE_TEMP_CACHE,
                &cache_key,
                &track_dir,
                kind,
            ) {
                Ok((payload, pkg_fmt)) => {
                    let format = if pkg_fmt != AudioFormat::Unknown {
                        pkg_fmt
                    } else {
                        entry_fmt
                    };
                    return Some(CachedAudioHit {
                        payload,
                        format,
                        is_offline_download: false,
                    });
                }
                Err(err) => {
                    tracing::warn!("failed to load temp cached track {cache_key}: {err}");
                    let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    g.temp_index.entries.remove(&cache_key);
                    let _ = self.save_temp_index_locked(&g.temp_index);
                    let _ = std::fs::remove_dir_all(&track_dir);
                }
            }
        }

        None
    }

    pub fn remove_temp_cache(
        &self,
        track_id: &str,
        catalog_id: &str,
        quality: AudioQuality,
    ) -> bool {
        let removed_dir = {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let found = find_temp_cache_key(&g.temp_index.entries, track_id, catalog_id, quality);
            if let Some(k) = found {
                let entry = g.temp_index.entries.remove(&k);
                let _ = self.save_temp_index_locked(&g.temp_index);
                entry.map(|e| e.dir_name)
            } else {
                None
            }
        };
        if let Some(dname) = removed_dir {
            let _ = std::fs::remove_dir_all(self.cache_dir.join(dname));
            true
        } else {
            false
        }
    }

    pub fn is_track_downloaded(&self, track_id: &str, catalog_id: &str) -> bool {
        let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        find_offline_record(&g.offline_index.tracks, track_id, catalog_id).is_some()
    }

    pub fn remove_offline_download(&self, track_id: &str) -> bool {
        let removed_files = {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let key = find_offline_record(&g.offline_index.tracks, track_id, track_id)
                .map(|(k, _)| k.clone());
            let removed_pending = g
                .offline_index
                .pending_redownloads
                .remove(track_id)
                .is_some();
            if let Some(k) = key {
                g.offline_index.pending_redownloads.remove(&k);
                let rec = g.offline_index.tracks.remove(&k);
                let _ = self.save_offline_index_locked(&g.offline_index);
                rec.map(|r| (r.dir_name, r.lyrics_file_name, r.artwork_file_name))
            } else {
                if removed_pending {
                    let _ = self.save_offline_index_locked(&g.offline_index);
                }
                None
            }
        };
        if let Some((audio_dir, lyrics_f, artwork_f)) = removed_files {
            let _ = std::fs::remove_dir_all(self.offline_dir.join(audio_dir));
            if !lyrics_f.is_empty() {
                let _ = std::fs::remove_file(self.offline_dir.join(lyrics_f));
            }
            if !artwork_f.is_empty() {
                let _ = std::fs::remove_file(self.offline_dir.join(artwork_f));
            }
            true
        } else {
            false
        }
    }

    pub fn clear_temp_cache(&self) {
        let dirs: Vec<String> = {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let d = g
                .temp_index
                .entries
                .values()
                .map(|e| e.dir_name.clone())
                .collect();
            g.temp_index.entries.clear();
            let _ = self.save_temp_index_locked(&g.temp_index);
            d
        };
        for dname in dirs {
            let _ = std::fs::remove_dir_all(self.cache_dir.join(dname));
        }
    }

    pub fn clear_all_offline_downloads(&self) {
        let (dirs, lyrics): (Vec<String>, Vec<String>) = {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let mut d = Vec::with_capacity(g.offline_index.tracks.len());
            let mut l = Vec::new();
            for r in g.offline_index.tracks.values() {
                d.push(r.dir_name.clone());
                if !r.lyrics_file_name.is_empty() {
                    l.push(r.lyrics_file_name.clone());
                }
                if !r.artwork_file_name.is_empty() {
                    l.push(r.artwork_file_name.clone());
                }
            }
            g.offline_index.tracks.clear();
            g.offline_index.pending_redownloads.clear();
            let _ = self.save_offline_index_locked(&g.offline_index);
            (d, l)
        };
        for dname in dirs {
            let _ = std::fs::remove_dir_all(self.offline_dir.join(dname));
        }
        for fname in lyrics {
            let _ = std::fs::remove_file(self.offline_dir.join(fname));
        }
    }

    pub fn store_offline_lyrics(
        &self,
        track_id: &str,
        catalog_id: &str,
        kind: &str,
        provider: &str,
        data: &str,
    ) -> Result<(), String> {
        if data.trim().is_empty() {
            return Ok(());
        }
        let key = {
            let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            find_offline_record(&g.offline_index.tracks, track_id, catalog_id)
                .map(|(k, _)| k.clone())
        };
        let Some(canonical_key) = key else {
            return Ok(());
        };
        let payload = OfflineLyricsPayload {
            kind: kind.to_owned(),
            provider: provider.to_owned(),
            data: data.to_owned(),
        };
        let plain = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        let encrypted = encrypt_audio_payload(
            &self.master_key,
            PURPOSE_OFFLINE_LYRICS,
            &canonical_key,
            &plain,
        )?;
        let file_name = format!("{}.amlyr2", sha256_hex_prefix(&canonical_key, 16));
        let dest = self.offline_dir.join(&file_name);
        atomic_write(&dest, &encrypted)?;

        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(rec) = g.offline_index.tracks.get_mut(&canonical_key) {
            rec.lyrics_file_name = file_name;
            let _ = self.save_offline_index_locked(&g.offline_index);
        }
        Ok(())
    }

    pub fn load_offline_lyrics(
        &self,
        track_id: &str,
        catalog_id: &str,
    ) -> Option<OfflineLyricsPayload> {
        let _ = self.enforce_offline_lease();
        let found: Option<(String, String)> = {
            let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            find_offline_record(&g.offline_index.tracks, track_id, catalog_id).and_then(|(k, r)| {
                if r.lyrics_file_name.is_empty() {
                    None
                } else {
                    Some((k.clone(), r.lyrics_file_name.clone()))
                }
            })
        };
        let (canonical_key, file_name) = found?;
        let blob = std::fs::read(self.offline_dir.join(file_name)).ok()?;
        let plain = decrypt_audio_payload(
            &self.master_key,
            PURPOSE_OFFLINE_LYRICS,
            &canonical_key,
            &blob,
        )
        .ok()?;
        serde_json::from_slice(&plain).ok()
    }

    pub fn store_offline_artwork(
        &self,
        track_id: &str,
        catalog_id: &str,
        bytes: &[u8],
        ext: &str,
    ) -> Result<String, String> {
        if bytes.is_empty() {
            return Ok(String::new());
        }
        let key = {
            let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            find_offline_record(&g.offline_index.tracks, track_id, catalog_id)
                .map(|(k, _)| k.clone())
        };
        let Some(canonical_key) = key else {
            return Ok(String::new());
        };
        let safe_ext = match ext
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .as_str()
        {
            "webp" => "webp",
            "png" => "png",
            _ => "jpg",
        };
        let rel_name = format!(
            "artwork/{}.{}",
            sha256_hex_prefix(&canonical_key, 16),
            safe_ext
        );
        let dest = self.offline_dir.join(&rel_name);
        atomic_write(&dest, bytes)?;

        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(rec) = g.offline_index.tracks.get_mut(&canonical_key) {
            rec.artwork_file_name = rel_name.clone();
            let _ = self.save_offline_index_locked(&g.offline_index);
        }
        Ok(rel_name)
    }

    pub fn offline_artwork_file_url(&self, track_id: &str, catalog_id: &str) -> Option<String> {
        let rel_name = {
            let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            find_offline_record(&g.offline_index.tracks, track_id, catalog_id)
                .map(|(_, r)| r.artwork_file_name.clone())
        }?;
        if rel_name.is_empty() {
            return None;
        }
        let path = self.offline_dir.join(&rel_name);
        if !path.is_file() {
            return None;
        }
        url::Url::from_file_path(&path).ok().map(|u| u.to_string())
    }

    pub fn list_downloaded_tracks(&self) -> Vec<TrackItem> {
        let _ = self.enforce_offline_lease();
        let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut records: Vec<&OfflineTrackRecord> = g.offline_index.tracks.values().collect();
        records.sort_by_key(|r| std::cmp::Reverse(r.downloaded_at));
        records
            .into_iter()
            .map(|r| {
                let mut t = r.track.clone();
                if !r.artwork_file_name.is_empty() {
                    let path = self.offline_dir.join(&r.artwork_file_name);
                    if path.is_file()
                        && let Ok(file_url) = url::Url::from_file_path(&path)
                    {
                        t.artwork_url = file_url.to_string();
                    }
                }
                t
            })
            .collect()
    }

    pub fn stats(&self) -> OfflineStorageStats {
        let now = unix_now_secs();
        let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let cache_used_bytes: u64 = g.temp_index.entries.values().map(|e| e.size_bytes).sum();
        let offline_used_bytes: u64 = g.offline_index.tracks.values().map(|r| r.size_bytes).sum();
        let lease_days = g.offline_index.lease_days.max(1);
        let lease_secs = lease_days.saturating_mul(24 * 60 * 60);
        let last_verified = g.offline_index.last_online_verified_at;

        let (days_remaining, lease_expired) =
            if g.offline_index.tracks.is_empty() || last_verified == 0 {
                (lease_days as i64, false)
            } else if now.saturating_add(CLOCK_ROLLBACK_GRACE_SECS) < last_verified {
                (0, true)
            } else {
                let elapsed = now.saturating_sub(last_verified);
                if elapsed >= lease_secs {
                    (0, true)
                } else {
                    let rem_secs = lease_secs.saturating_sub(elapsed);
                    let rem_days = rem_secs.div_ceil(86_400);
                    (rem_days as i64, false)
                }
            };

        let mut downloaded_ids = Vec::with_capacity(g.offline_index.tracks.len() * 2);
        for (k, rec) in &g.offline_index.tracks {
            if !k.is_empty() {
                downloaded_ids.push(k.clone());
            }
            if !rec.track.id.is_empty() && rec.track.id != *k {
                downloaded_ids.push(rec.track.id.clone());
            }
            if !rec.track.catalog_id.is_empty()
                && rec.track.catalog_id != *k
                && rec.track.catalog_id != rec.track.id
            {
                downloaded_ids.push(rec.track.catalog_id.clone());
            }
        }
        downloaded_ids.sort();
        downloaded_ids.dedup();

        let mut downloading_ids: Vec<String> = g.active_downloads.keys().cloned().collect();
        downloading_ids.sort();

        let mut active_downloads: Vec<DownloadTaskInfo> =
            g.active_downloads.values().cloned().collect();
        active_downloads.sort_by(|a, b| a.id.cmp(&b.id));

        OfflineStorageStats {
            save_dir: self.save_dir.display().to_string(),
            cache_enabled: g.cache_enabled,
            cache_max_bytes: g.cache_max_bytes,
            cache_used_bytes,
            cache_track_count: g.temp_index.entries.len(),
            offline_used_bytes,
            offline_track_count: g.offline_index.tracks.len(),
            lease_days,
            last_online_verified_at: last_verified,
            days_remaining,
            lease_expired,
            last_purged_count: g.last_purged_count,
            downloaded_ids,
            downloading_ids,
            active_downloads,
        }
    }

    fn save_temp_index_locked(&self, index: &TempCacheIndex) -> Result<(), String> {
        let raw = serde_json::to_vec(index).map_err(|e| e.to_string())?;
        let enc = encrypt_audio_payload(&self.master_key, PURPOSE_TEMP_INDEX, "temp_index", &raw)?;
        atomic_write(&self.cache_dir.join(TEMP_INDEX_FILE), &enc)
    }

    fn save_offline_index_locked(&self, index: &OfflineDownloadIndex) -> Result<(), String> {
        let raw = serde_json::to_vec(index).map_err(|e| e.to_string())?;
        let enc = encrypt_audio_payload(
            &self.master_key,
            PURPOSE_OFFLINE_INDEX,
            "offline_index",
            &raw,
        )?;
        atomic_write(&self.offline_dir.join(OFFLINE_INDEX_FILE), &enc)
    }
}

pub fn canonical_track_id(track_id: &str, catalog_id: &str) -> String {
    let cid = catalog_id.trim();
    if !cid.is_empty() {
        return cid.to_owned();
    }
    track_id.trim().to_owned()
}

fn temp_cache_key(canonical_id: &str, quality: AudioQuality) -> String {
    format!("{}:{}", canonical_id.trim(), quality.as_str_key())
}

fn find_offline_record<'a>(
    tracks: &'a HashMap<String, OfflineTrackRecord>,
    track_id: &str,
    catalog_id: &str,
) -> Option<(&'a String, &'a OfflineTrackRecord)> {
    let cid = catalog_id.trim();
    let tid = track_id.trim();
    if !cid.is_empty()
        && let Some((k, v)) = tracks.get_key_value(cid)
    {
        return Some((k, v));
    }
    if !tid.is_empty()
        && let Some((k, v)) = tracks.get_key_value(tid)
    {
        return Some((k, v));
    }
    tracks.iter().find(|(_, rec)| {
        (!tid.is_empty() && (rec.track.id == tid || rec.track.catalog_id == tid))
            || (!cid.is_empty() && (rec.track.id == cid || rec.track.catalog_id == cid))
    })
}

fn find_temp_cache_key(
    entries: &HashMap<String, TempCacheEntry>,
    track_id: &str,
    catalog_id: &str,
    quality: AudioQuality,
) -> Option<String> {
    let cid = catalog_id.trim();
    let tid = track_id.trim();
    if !cid.is_empty() {
        let k = temp_cache_key(cid, quality);
        if entries.contains_key(&k) {
            return Some(k);
        }
    }
    if !tid.is_empty() {
        let k = temp_cache_key(tid, quality);
        if entries.contains_key(&k) {
            return Some(k);
        }
    }
    entries
        .values()
        .find(|e| {
            e.audio_quality == quality
                && ((!tid.is_empty() && (e.track_id == tid || e.catalog_id == tid))
                    || (!cid.is_empty() && (e.track_id == cid || e.catalog_id == cid)))
        })
        .map(|e| e.cache_key.clone())
}

fn evict_temp_cache_lru(index: &mut TempCacheIndex, max_bytes: u64) -> Vec<String> {
    let mut total: u64 = index.entries.values().map(|e| e.size_bytes).sum();
    if total <= max_bytes {
        return Vec::new();
    }
    let mut order: Vec<(String, u64)> = index
        .entries
        .iter()
        .map(|(k, e)| (k.clone(), e.last_accessed_at))
        .collect();
    order.sort_by_key(|(_, ts)| *ts);

    let mut removed_dirs = Vec::new();
    for (k, _) in order {
        if total <= max_bytes {
            break;
        }
        if let Some(entry) = index.entries.remove(&k) {
            total = total.saturating_sub(entry.size_bytes);
            removed_dirs.push(entry.dir_name);
        }
    }
    removed_dirs
}

#[cfg(test)]
mod tests {
    use super::*;
    use amuseic_playback::RawHlsSegment;
    use amuseic_playback::cenc::{EncryptionScheme, TrackEncryptionDefaults};

    fn sample_track(id: &str) -> TrackItem {
        TrackItem {
            id: id.to_owned(),
            catalog_id: id.to_owned(),
            title: format!("Track {id}"),
            artist_name: "Test Artist".to_owned(),
            album_name: "Test Album".to_owned(),
            duration_ms: 180_000,
            kind: "songs".to_owned(),
            ..Default::default()
        }
    }

    #[test]
    fn encrypted_audio_roundtrip_and_tamper_detection() {
        let master = [0x42u8; 32];
        let plain = b"ftypM4A_fake_audio_bytes_1234567890";
        let blob = encrypt_audio_payload(&master, PURPOSE_OFFLINE_DOWNLOAD, "12345", plain)
            .expect("encrypt");
        assert_ne!(&blob[34..], plain);
        assert_eq!(&blob[..4], AUDIO_MAGIC);

        let dec = decrypt_audio_payload(&master, PURPOSE_OFFLINE_DOWNLOAD, "12345", &blob)
            .expect("decrypt");
        assert_eq!(dec, plain);

        assert!(decrypt_audio_payload(&master, PURPOSE_OFFLINE_DOWNLOAD, "99999", &blob).is_err());

        let mut tampered = blob.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xff;
        assert!(
            decrypt_audio_payload(&master, PURPOSE_OFFLINE_DOWNLOAD, "12345", &tampered).is_err()
        );
    }

    #[test]
    fn segmented_raw_drm_roundtrip_preserves_segments_and_encrypts_index() {
        let tmp = std::env::temp_dir().join(format!("amuseic_v2_seg_test_{}", unix_now_secs()));
        let _ = std::fs::remove_dir_all(&tmp);
        let mgr = OfflineStorageManager::new_in_dir(tmp.clone(), false);

        let kid = [0x11u8; 16];
        let key = [0x22u8; 16];
        let pkg = RawAudioPackage::SegmentedHls {
            init_plain: b"ftyp_init_segment".to_vec(),
            segments: vec![
                RawHlsSegment {
                    bytes: b"cbcs_encrypted_seg_0".to_vec(),
                    start_ms: 0,
                    duration_ms: 6_000,
                },
                RawHlsSegment {
                    bytes: b"cbcs_encrypted_seg_1".to_vec(),
                    start_ms: 6_000,
                    duration_ms: 6_000,
                },
            ],
            total_duration_ms: 12_000,
            format: AudioFormat::Alac,
            encryption: Some(SerializableHlsEncryption {
                defaults: Some(TrackEncryptionDefaults {
                    scheme: EncryptionScheme::Cbcs,
                    original_format: *b"alac",
                    crypt_byte_block: 1,
                    skip_byte_block: 9,
                    is_protected: true,
                    per_sample_iv_size: 16,
                    default_kid: kid,
                    default_constant_iv: Some(vec![0x33u8; 16]),
                    default_sample_description_index: 1,
                    default_sample_size: 0,
                    extra_descriptions: Vec::new(),
                }),
                keys: vec![(kid, key)],
            }),
        };

        let rec = mgr
            .store_offline_download(sample_track("song-seg"), AudioQuality::Lossless, &pkg)
            .expect("store segmented offline");

        // Plaintext index.json must NOT exist; encrypted index.amidx must exist.
        assert!(!tmp.join("offline_downloads").join("index.json").exists());
        assert!(
            tmp.join("offline_downloads")
                .join(OFFLINE_INDEX_FILE)
                .exists()
        );
        assert!(tmp.join("offline_downloads").join(&rec.dir_name).is_dir());

        let hit = mgr
            .load_local_audio("song-seg", "song-seg", AudioQuality::Lossless)
            .expect("load offline segmented");
        assert!(hit.is_offline_download);
        assert_eq!(hit.format, AudioFormat::Alac);

        let CachedAudioPayload::Segmented(seg_src) = hit.payload else {
            panic!("expected segmented payload");
        };
        assert_eq!(seg_src.init_plain(), b"ftyp_init_segment");
        assert_eq!(seg_src.segments().len(), 2);
        assert_eq!(
            seg_src.read_raw_segment(0).unwrap(),
            b"cbcs_encrypted_seg_0"
        );
        assert_eq!(
            seg_src.read_raw_segment(1).unwrap(),
            b"cbcs_encrypted_seg_1"
        );
        assert_eq!(seg_src.encryption().unwrap().keys.get(&kid), Some(&key));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn offline_lease_purges_after_30_days() {
        let tmp = std::env::temp_dir().join(format!("amuseic_offline_test_{}", unix_now_secs()));
        let _ = std::fs::remove_dir_all(&tmp);
        let mgr = OfflineStorageManager::new_in_dir(tmp.clone(), false);

        let track = sample_track("song-1");
        let pkg = RawAudioPackage::Progressive {
            bytes: b"audio-data".to_vec(),
            format: AudioFormat::Alac,
        };
        let rec = mgr
            .store_offline_download(track, AudioQuality::Lossless, &pkg)
            .expect("store offline");
        assert!(tmp.join("offline_downloads").join(&rec.dir_name).is_dir());

        let purged_29d = mgr.enforce_offline_lease_at(rec.downloaded_at + 29 * 86_400);
        assert_eq!(purged_29d, 0);
        assert!(mgr.is_track_downloaded("song-1", "song-1"));

        let purged_30d = mgr.enforce_offline_lease_at(rec.downloaded_at + OFFLINE_LEASE_SECS);
        assert_eq!(purged_30d, 1);
        assert!(!mgr.is_track_downloaded("song-1", "song-1"));
        assert!(!tmp.join("offline_downloads").join(&rec.dir_name).is_dir());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn legacy_v1_index_is_migrated_to_pending_redownloads_and_cleared_on_store() {
        let tmp = std::env::temp_dir().join(format!("amuseic_v1_migrate_{}", unix_now_secs()));
        let _ = std::fs::remove_dir_all(&tmp);
        let offline_dir = tmp.join("offline_downloads");
        std::fs::create_dir_all(&offline_dir).unwrap();

        let legacy_json = serde_json::json!({
            "version": 1,
            "last_online_verified_at": 1000,
            "lease_days": 30,
            "tracks": {
                "song-legacy-1": {
                    "track": sample_track("song-legacy-1"),
                    "audio_quality": "Lossless",
                    "audio_format": "Alac",
                    "file_name": "abc.amoff",
                    "lyrics_file_name": "",
                    "size_bytes": 1234,
                    "downloaded_at": 1000,
                    "last_verified_at": 1000
                }
            }
        });
        std::fs::write(
            offline_dir.join("index.json"),
            serde_json::to_vec(&legacy_json).unwrap(),
        )
        .unwrap();
        std::fs::write(offline_dir.join("abc.amoff"), b"legacy-blob").unwrap();

        let mgr = OfflineStorageManager::new_in_dir(tmp.clone(), false);
        assert!(!offline_dir.join("index.json").exists());
        assert!(!offline_dir.join("abc.amoff").exists());
        assert!(mgr.has_pending_redownloads());
        let pending = mgr.pending_redownloads();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].0.id, "song-legacy-1");
        assert_eq!(pending[0].1, AudioQuality::Lossless);

        // Re-opening manager before re-download finishes preserves pending queue.
        drop(mgr);
        let mgr2 = OfflineStorageManager::new_in_dir(tmp.clone(), false);
        assert_eq!(mgr2.pending_redownloads().len(), 1);

        // Storing the re-downloaded v2 package clears it from pending_redownloads.
        let pkg = RawAudioPackage::Progressive {
            bytes: b"v2-audio".to_vec(),
            format: AudioFormat::Alac,
        };
        mgr2.store_offline_download(sample_track("song-legacy-1"), AudioQuality::Lossless, &pkg)
            .expect("store v2");
        assert!(!mgr2.has_pending_redownloads());
        assert!(mgr2.is_track_downloaded("song-legacy-1", "song-legacy-1"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn offline_artwork_is_stored_served_as_file_url_and_cleaned_up() {
        let tmp = std::env::temp_dir().join(format!("amuseic_art_test_{}", unix_now_secs()));
        let _ = std::fs::remove_dir_all(&tmp);
        let mgr = OfflineStorageManager::new_in_dir(tmp.clone(), false);

        let track = sample_track("song-art");
        let pkg = RawAudioPackage::Progressive {
            bytes: b"audio-bytes".to_vec(),
            format: AudioFormat::Aac,
        };
        mgr.store_offline_download(track, AudioQuality::Aac, &pkg)
            .expect("store");
        let rel = mgr
            .store_offline_artwork("song-art", "song-art", b"fake-webp-bytes", "webp")
            .expect("store artwork");
        assert!(rel.starts_with("artwork/"));
        let art_path = tmp.join("offline_downloads").join(&rel);
        assert!(art_path.is_file());

        let file_url = mgr
            .offline_artwork_file_url("song-art", "song-art")
            .expect("file url");
        assert!(file_url.starts_with("file://"));

        let tracks = mgr.list_downloaded_tracks();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].artwork_url, file_url);

        assert!(mgr.remove_offline_download("song-art"));
        assert!(!art_path.exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
