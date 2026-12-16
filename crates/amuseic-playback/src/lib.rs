pub mod alac;
pub mod cast;
pub mod cenc;
pub mod eac3;
#[cfg(windows)]
mod eac3_windows;
pub mod eq;
pub mod fairplay;
pub mod hls;
pub mod iec61937;
pub mod loudness;
pub mod media_controls;
#[cfg(target_os = "macos")]
mod media_key_tap;
pub mod native_hls;
pub(crate) mod resampler;
pub mod sing;
pub mod sound_check;
pub mod traits;
pub mod video_server;
pub mod widevine_cdm;

pub use cast::{
    CastAudioTap, CastDevice, CastDirectSource, CastManager, CastProtocol, CastRemoteEvent,
    CastStatus, CastTrackMetadata,
};
pub use eac3::Eac3Decoder;
pub use eq::{EQ_BAND_COUNT, MuseicEqConfig, SharedEqEngine};
pub use fairplay::{
    FairPlayCdmManager, FairPlayDecryptionMaterial, FairPlayKeyProvider, FairPlayKeyRequest,
    FairPlayProtocol, KotoneKeyProvider, StoreFairPlayProvider, WrapperKeyProvider,
};
pub use media_controls::{OsMediaCommand, OsMediaControls};
pub use native_hls::{NativeHlsBackend, decode_audio_bytes};
pub use sing::{SharedSingEngine, SingBackendMode, SingModeEngine, SingModelKind};
pub use sound_check::{SOUND_CHECK_TARGET_LUFS, SoundCheckMeter, loudness_db_to_gain};
pub use traits::{
    AudioFormat, AudioQuality, BackendState, BoxFuture, CrossfadeConfig, CrossfadeCurve,
    CrossfadeMode, CrossfadePlan, LoadSource, MediaMetadata, OfflineSegmentMeta,
    OfflineSegmentSource, PlaybackBackend, PlaybackError, PlaybackEvent, RawAudioPackage,
    RawHlsSegment, SerializableHlsEncryption, TimedMetadata,
};
pub use video_server::{LocalHlsServerHandle, SubtitleCue, SubtitleTrack};
pub use widevine_cdm::{WidevineCdmManager, WvdDeviceInfo};
