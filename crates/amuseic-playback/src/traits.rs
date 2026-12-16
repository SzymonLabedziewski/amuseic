use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::broadcast;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackendState {
    Idle,
    Loading,
    Ready,
    Playing,
    Paused,
    Stopped,
    Ended,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioQuality {
    Auto,
    #[default]
    Aac,
    Lossless,
    HiResLossless,
    DolbyAtmos,
}

impl AudioQuality {
    pub fn from_str_key(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "aac" | "high_quality" | "hq" => Self::Aac,
            "lossless" | "alac" => Self::Lossless,
            "hires" | "hi-res" | "hi_res_lossless" | "hires_lossless" => Self::HiResLossless,
            "atmos" | "dolby_atmos" | "eac3" | "dolby" => Self::DolbyAtmos,
            _ => Self::Auto,
        }
    }

    pub fn as_str_key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Aac => "aac",
            Self::Lossless => "lossless",
            Self::HiResLossless => "hires_lossless",
            Self::DolbyAtmos => "atmos",
        }
    }

    pub fn requests_enhanced_hls(self) -> bool {
        !matches!(self, Self::Aac)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AudioFormat {
    #[default]
    Unknown,
    Aac,
    HeAac,
    Mp3,
    Alac,
    Flac,
    Ac3,
    Ec3,
    Atmos,
    Pcm,
}

impl AudioFormat {
    pub fn from_codec_tag(tag: &str, channel_tag: Option<&str>) -> Self {
        let t = tag.trim().to_ascii_lowercase();
        let ch = channel_tag.unwrap_or("").trim();
        if t.is_empty() {
            return Self::Unknown;
        }
        if t == "ec-3" || t == "mp4a.a6" || t.starts_with("ec-3") {
            let is_atmos = ch.ends_with("/JOC")
                && ch
                    .strip_suffix("/JOC")
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            return if is_atmos { Self::Atmos } else { Self::Ec3 };
        }
        if t == "ac-3" || t == "mp4a.a5" {
            return Self::Ac3;
        }
        if t == "alac" {
            return Self::Alac;
        }
        if t == "flac" {
            return Self::Flac;
        }
        if t == "mp4a.40.34" || t == "mp3" {
            return Self::Mp3;
        }
        if t == "mp4a.40.5" || t == "mp4a.40.29" {
            return Self::HeAac;
        }
        if t.starts_with("mp4a.40.") || t == "aac" {
            return Self::Aac;
        }
        if t == "pcm" || t == "wav" {
            return Self::Pcm;
        }
        Self::Unknown
    }

    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Alac | Self::Flac => "Lossless",
            Self::Atmos => "Dolby Atmos",
            Self::Ac3 | Self::Ec3 => "Dolby Audio",
            Self::Aac | Self::HeAac | Self::Mp3 | Self::Pcm | Self::Unknown => "",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MediaMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_url: String,
    pub duration_ms: u64,
    pub is_preview: bool,
    pub audio_format: AudioFormat,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_url: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct OfflineSegmentMeta {
    pub start_ms: u64,
    pub duration_ms: u64,
}

pub trait OfflineSegmentSource: Send + Sync + std::fmt::Debug {
    fn init_plain(&self) -> &[u8];
    fn segments(&self) -> &[OfflineSegmentMeta];
    fn total_duration_ms(&self) -> u64;
    fn format(&self) -> AudioFormat;
    fn encryption(&self) -> Option<&crate::hls::HlsStreamEncryption>;
    fn read_raw_segment(&self, idx: usize) -> Result<Vec<u8>, PlaybackError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawHlsSegment {
    pub bytes: Vec<u8>,
    pub start_ms: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializableHlsEncryption {
    pub defaults: Option<crate::cenc::TrackEncryptionDefaults>,
    pub keys: Vec<([u8; 16], [u8; 16])>,
}

#[derive(Debug, Clone)]
pub enum RawAudioPackage {
    SegmentedHls {
        init_plain: Vec<u8>,
        segments: Vec<RawHlsSegment>,
        total_duration_ms: u64,
        format: AudioFormat,
        encryption: Option<SerializableHlsEncryption>,
    },
    Progressive {
        bytes: Vec<u8>,
        format: AudioFormat,
    },
}

#[derive(Debug, Clone, Default)]
pub struct LoadSource {
    pub url: String,
    pub metadata: MediaMetadata,
    pub audio_quality: AudioQuality,
    pub bearer_token: Option<String>,
    pub user_token: Option<String>,
    pub key_server_url: Option<String>,
    pub widevine_cert_url: Option<String>,
    pub fairplay_cert_url: Option<String>,
    pub adam_id: Option<String>,
    pub catalog_id: Option<String>,
    pub is_library: bool,
    pub loudness_db: Option<f64>,
    pub preloaded_bytes: Option<Vec<u8>>,
    pub offline_segments: Option<Arc<dyn OfflineSegmentSource>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CrossfadeMode {
    Off,
    #[default]
    Automatic,
    Manual,
}

impl CrossfadeMode {
    pub fn from_str_key(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "none" | "disabled" => Self::Off,
            "manual" => Self::Manual,
            _ => Self::Automatic,
        }
    }

    pub fn as_str_key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Automatic => "automatic",
            Self::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossfadeConfig {
    pub mode: CrossfadeMode,
    pub manual_duration_ms: u64,
    pub gapless: bool,
}

impl Default for CrossfadeConfig {
    fn default() -> Self {
        Self {
            mode: CrossfadeMode::Automatic,
            manual_duration_ms: 5000,
            gapless: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CrossfadeCurve {
    #[default]
    EqualPower,
    SmoothDip,
    SoftIntro,
    NaturalOutro,
    NaturalOverlap,
    AppleMusicAuto,
}

impl CrossfadeCurve {
    pub fn to_u8(self) -> u8 {
        match self {
            Self::EqualPower => 0,
            Self::SmoothDip => 1,
            Self::SoftIntro => 2,
            Self::NaturalOutro => 3,
            Self::NaturalOverlap => 4,
            Self::AppleMusicAuto => 5,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::SmoothDip,
            2 => Self::SoftIntro,
            3 => Self::NaturalOutro,
            4 => Self::NaturalOverlap,
            5 => Self::AppleMusicAuto,
            _ => Self::EqualPower,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CrossfadePlan {
    pub duration_ms: u64,
    pub start_at_ms: Option<u64>,
    pub next_entry_offset_ms: u64,
    pub curve: CrossfadeCurve,
    pub out_curve_exp: f32,
    pub in_curve_exp: f32,
    pub in_fade_ratio: f32,
    pub bass_swap: f32,
    pub next_rel_gain: f32,
    pub allow_tail_overlap: bool,
    pub lead_fade_start_ms: Option<u64>,
    pub lead_fade_end_ms: Option<u64>,
    pub lead_fade_applied: bool,
    pub follow_fade_start_ms: Option<u64>,
    pub follow_fade_end_ms: Option<u64>,
    pub follow_fade_applied: bool,
    pub crossing_time_ms: Option<u64>,
}

impl Default for CrossfadePlan {
    fn default() -> Self {
        Self::none()
    }
}

impl CrossfadePlan {
    pub const fn none() -> Self {
        Self {
            duration_ms: 0,
            start_at_ms: None,
            next_entry_offset_ms: 0,
            curve: CrossfadeCurve::EqualPower,
            out_curve_exp: 1.0,
            in_curve_exp: 1.0,
            in_fade_ratio: 0.0,
            bass_swap: 0.0,
            next_rel_gain: 1.0,
            allow_tail_overlap: false,
            lead_fade_start_ms: None,
            lead_fade_end_ms: None,
            lead_fade_applied: false,
            follow_fade_start_ms: None,
            follow_fade_end_ms: None,
            follow_fade_applied: false,
            crossing_time_ms: None,
        }
    }

    pub const fn from_duration_ms(duration_ms: u64) -> Self {
        Self {
            duration_ms,
            start_at_ms: None,
            next_entry_offset_ms: 0,
            curve: CrossfadeCurve::EqualPower,
            out_curve_exp: 1.0,
            in_curve_exp: 1.0,
            in_fade_ratio: 1.0,
            bass_swap: 0.0,
            next_rel_gain: 1.0,
            allow_tail_overlap: false,
            lead_fade_start_ms: None,
            lead_fade_end_ms: None,
            lead_fade_applied: false,
            follow_fade_start_ms: None,
            follow_fade_end_ms: None,
            follow_fade_applied: false,
            crossing_time_ms: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum PlaybackEvent {
    StateChanged(BackendState),
    PositionUpdated {
        position_ms: u64,
        duration_ms: u64,
    },
    TrackEnded,
    NextTrackStarted {
        format: AudioFormat,
        duration_ms: u64,
        position_ms: u64,
    },
    FormatDetected(AudioFormat),
    TimedMetadataChanged(TimedMetadata),
    Error(String),
}

#[derive(Debug, Error)]
pub enum PlaybackError {
    #[error("no audio source provided")]
    MissingSource,
    #[error("DRM license decryption is required for this stream: {0}")]
    DrmRequired(String),
    #[error("HLS playlist parse error: {0}")]
    HlsParse(String),
    #[error("HTTP/IO error fetching stream: {0}")]
    Io(String),
    #[error("audio decode error: {0}")]
    Decode(String),
    #[error("audio output error: {0}")]
    AudioDevice(String),
}

pub trait PlaybackBackend: Send + Sync {
    fn load(&self, source: LoadSource) -> BoxFuture<'_, Result<(), PlaybackError>>;
    fn play(&self) -> BoxFuture<'_, Result<(), PlaybackError>>;
    fn pause(&self) -> BoxFuture<'_, Result<(), PlaybackError>>;
    fn stop(&self) -> BoxFuture<'_, Result<(), PlaybackError>>;
    fn seek(&self, position_ms: u64) -> BoxFuture<'_, Result<(), PlaybackError>>;
    fn set_volume(&self, volume: f32) -> BoxFuture<'_, Result<(), PlaybackError>>;
    fn state(&self) -> BackendState;
    fn position_ms(&self) -> u64;
    fn duration_ms(&self) -> u64;
    fn current_format(&self) -> AudioFormat;
    fn sample_rate_hz(&self) -> u32 {
        0
    }
    fn bit_depth(&self) -> u32 {
        0
    }
    fn has_drm_cdm(&self) -> bool {
        false
    }
    fn prepare_video(
        &self,
        source: LoadSource,
    ) -> BoxFuture<'_, Result<crate::hls::ResolvedVideoPlayback, PlaybackError>> {
        Box::pin(async move {
            Ok(crate::hls::ResolvedVideoPlayback {
                play_url: source.url,
                subtitles: Vec::new(),
                server: None,
            })
        })
    }
    fn subscribe(&self) -> broadcast::Receiver<PlaybackEvent>;
    fn prepare_next(
        &self,
        _source: LoadSource,
        _plan: CrossfadePlan,
    ) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async { Ok(()) })
    }
    /// Prepare the next track's DRM keys and stream ahead of time, best effort.
    fn prefetch_next_stream(&self, _source: LoadSource) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
    fn clear_next(&self) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
    fn set_crossfade_config(&self, _config: CrossfadeConfig) {}
    fn set_eq_config(&self, _config: crate::eq::MuseicEqConfig) {}
    fn set_sound_check(&self, _enabled: bool) {}
    /// Send AC-3/E-AC-3 untouched as IEC 61937 to an HDMI/S-PDIF receiver.
    fn set_dolby_passthrough(&self, _enabled: bool) {}
    fn set_current_loudness_db(&self, _loudness_db: Option<f64>) {}
    fn fetch_full_audio(
        &self,
        _source: LoadSource,
    ) -> BoxFuture<'_, Result<(Vec<u8>, AudioFormat), PlaybackError>> {
        Box::pin(async {
            Err(PlaybackError::Io(
                "full audio download is not supported by this backend".into(),
            ))
        })
    }
    fn fetch_raw_offline_package(
        &self,
        _source: LoadSource,
    ) -> BoxFuture<'_, Result<RawAudioPackage, PlaybackError>> {
        Box::pin(async {
            Err(PlaybackError::Io(
                "raw offline package download is not supported by this backend".into(),
            ))
        })
    }
    /// Resolves with the current track's audio once the decoder has fetched it all;
    /// errors if the track is replaced first.
    fn capture_current_stream(
        &self,
    ) -> Option<BoxFuture<'static, Result<RawAudioPackage, PlaybackError>>> {
        None
    }
}
