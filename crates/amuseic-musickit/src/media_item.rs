use amuseic_core::artwork::{ArtworkFormat, format_artwork_url};
use amuseic_core::models::{ArtistCredit, TrackItem};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[repr(i32)]
pub enum MediaItemState {
    #[default]
    None = 0,
    Loading = 1,
    Ready = 2,
    Playing = 3,
    Ended = 4,
    Unavailable = 5,
    Restricted = 6,
    Error = 7,
    Unsupported = 8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlayParams {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub catalog_id: Option<String>,
    #[serde(default)]
    pub purchased_id: Option<String>,
    #[serde(default)]
    pub reporting: bool,
    #[serde(default)]
    pub is_library: bool,
    #[serde(default)]
    pub raw_asset_url: String,
    #[serde(default)]
    pub has_drm: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MediaItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub artist_name: String,
    pub album_name: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub artists: Vec<ArtistCredit>,
    #[serde(default)]
    pub album_id: String,
    pub artwork_url: String,
    pub preview_url: String,
    #[serde(default)]
    pub share_url: String,
    pub duration_ms: u64,
    #[serde(default)]
    pub track_number: u32,
    #[serde(default)]
    pub disc_number: u32,
    pub is_explicit: bool,
    pub is_playable: bool,
    pub is_live: bool,
    #[serde(default)]
    pub is_uts: bool,
    pub state: MediaItemState,
    pub play_params: PlayParams,
    #[serde(default)]
    pub container_id: Option<String>,
    #[serde(default)]
    pub is_autoplay: bool,
}

impl MediaItem {
    pub fn from_track_item(t: &TrackItem, container_id: Option<String>) -> Self {
        let kind = if t.kind.is_empty() {
            "songs".to_owned()
        } else {
            t.kind.clone()
        };
        let is_library = kind.starts_with("library-");
        let play_params_kind = match kind.as_str() {
            "songs" => "song".to_owned(),
            "library-songs" => "library-song".to_owned(),
            "music-videos" => "musicVideo".to_owned(),
            "stations" => "radioStation".to_owned(),
            other => other.to_owned(),
        };
        Self {
            id: t.id.clone(),
            kind: kind.clone(),
            title: t.title.clone(),
            artist_name: t.artist_name.clone(),
            album_name: t.album_name.clone(),
            artist_id: t.artist_id.clone(),
            artists: t.artists.clone(),
            album_id: t.album_id.clone(),
            artwork_url: t.artwork_url.clone(),
            preview_url: t.preview_url.clone(),
            share_url: t.share_url.clone(),
            duration_ms: t.duration_ms,
            track_number: t.track_number,
            disc_number: t.disc_number,
            is_explicit: t.is_explicit,
            is_playable: !t.is_unavailable && (!t.id.is_empty() || !t.preview_url.is_empty()),
            is_live: kind == "stations",
            is_uts: false,
            state: if t.is_unavailable {
                MediaItemState::Unavailable
            } else {
                MediaItemState::None
            },
            play_params: PlayParams {
                id: t.id.clone(),
                kind: play_params_kind,
                catalog_id: (!t.catalog_id.is_empty()).then(|| t.catalog_id.clone()),
                purchased_id: None,
                reporting: true,
                is_library,
                raw_asset_url: String::new(),
                has_drm: None,
            },
            container_id,
            is_autoplay: false,
        }
    }

    pub fn is_library_item(&self) -> bool {
        self.kind.starts_with("library-") || self.play_params.is_library
    }

    pub fn artwork_url_for(&self, h: u32, w: u32, dpr: f32) -> String {
        if self.artwork_url.is_empty() {
            return String::new();
        }
        format_artwork_url(
            &self.artwork_url,
            w,
            h,
            None,
            None,
            ArtworkFormat::Jpeg,
            dpr,
        )
    }

    pub fn transition_state(&mut self, next: MediaItemState) {
        self.state = next;
    }
}
