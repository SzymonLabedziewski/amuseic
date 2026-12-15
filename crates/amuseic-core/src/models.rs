use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LockupItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub eyebrow: String,
    pub description: String,
    pub artwork_url: String,
    pub hero_artwork_url: String,
    #[serde(default)]
    pub video_url: String,
    #[serde(default)]
    pub video_url_mobile: String,
    pub route_path: String,
    pub is_explicit: bool,
    pub aspect_ratio: String,
    #[serde(default)]
    pub bg_color: String,
    #[serde(default)]
    pub hide_title: bool,
    #[serde(default)]
    pub gradient_color: String,
    #[serde(default)]
    pub text_color: String,
    #[serde(default)]
    pub show_legibility_gradient: bool,
    #[serde(default)]
    pub share_url: String,
    #[serde(default)]
    pub catalog_id: String,
    #[serde(default)]
    pub in_library: bool,
    #[serde(default)]
    pub is_favorited: bool,
    #[serde(default)]
    pub is_folder: bool,
    #[serde(default)]
    pub can_edit: bool,
    #[serde(default)]
    pub is_public: bool,
    #[serde(default)]
    pub is_favorite_songs: bool,
    #[serde(default)]
    pub follow_state: String,
    #[serde(default)]
    pub is_verified: bool,
    #[serde(default)]
    pub children: Vec<LockupItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShelfSection {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub items: Vec<LockupItem>,
    pub tracks: Vec<TrackItem>,
    #[serde(default)]
    pub header_eyebrow: String,
    #[serde(default)]
    pub header_artwork_url: String,
    #[serde(default)]
    pub header_artwork_kind: String,
    #[serde(default)]
    pub hide_chevron: bool,
    #[serde(default)]
    pub see_all_route: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtistCredit {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackItem {
    pub id: String,
    pub track_number: u32,
    pub disc_number: u32,
    pub title: String,
    pub artist_name: String,
    pub album_name: String,
    pub duration_ms: u64,
    pub artwork_url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artwork_colors: Vec<String>,
    pub is_explicit: bool,
    pub preview_url: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub catalog_id: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub artists: Vec<ArtistCredit>,
    #[serde(default)]
    pub album_id: String,
    #[serde(default)]
    pub share_url: String,
    #[serde(default)]
    pub in_library: bool,
    #[serde(default)]
    pub is_favorited: bool,
    #[serde(default)]
    pub rating: i8,
    #[serde(default)]
    pub is_popular: bool,
    #[serde(default)]
    pub is_unavailable: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PinItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub artwork_url: String,
    pub route_path: String,
    pub default_action: String,
    pub can_edit: bool,
    pub is_explicit: bool,
    pub position_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountSummary {
    pub storefront: String,
    pub subscription_active: bool,
    pub subscriber_type: String,
    pub is_u13: bool,
    pub parental_controls_enabled: bool,
    pub needs_gdpr: bool,
    pub display_name: String,
    pub handle: String,
    #[serde(default)]
    pub avatar_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageData {
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub artists: Vec<ArtistCredit>,
    pub artwork_url: String,
    pub hero_artwork_url: String,
    #[serde(default)]
    pub logo_artwork_url: String,
    #[serde(default)]
    pub video_url: String,
    #[serde(default)]
    pub video_url_mobile: String,
    pub bg_color: String,
    #[serde(default)]
    pub key_color: String,
    pub is_dark_ambient: bool,
    pub editorial_notes: String,
    pub genre: String,
    pub release_date: String,
    #[serde(default)]
    pub audio_traits: Vec<String>,
    pub copyright: String,
    #[serde(default)]
    pub resource_id: String,
    #[serde(default)]
    pub resource_kind: String,
    #[serde(default)]
    pub catalog_id: String,
    #[serde(default)]
    pub share_url: String,
    #[serde(default)]
    pub in_library: bool,
    #[serde(default)]
    pub is_favorited: bool,
    #[serde(default)]
    pub can_edit: bool,
    #[serde(default)]
    pub is_public: bool,
    #[serde(default)]
    pub follow_state: String,
    #[serde(default)]
    pub is_own_profile: bool,
    #[serde(default)]
    pub is_private_profile: bool,
    #[serde(default)]
    pub is_verified_profile: bool,
    #[serde(default)]
    pub hide_listening_to: bool,
    #[serde(default)]
    pub pending_followers_count: u32,
    #[serde(default)]
    pub concert_start_iso: String,
    #[serde(default)]
    pub concert_timezone: String,
    #[serde(default)]
    pub concert_venue_name: String,
    #[serde(default)]
    pub concert_venue_address: String,
    #[serde(default)]
    pub concert_ticket_url: String,
    #[serde(default)]
    pub concert_ticket_provider: String,
    #[serde(default)]
    pub concert_tickets_json: String,
    #[serde(default)]
    pub concert_geo_hash: String,
    #[serde(default)]
    pub concert_date_preset: String,
    pub shelves: Vec<ShelfSection>,
    pub tracks: Vec<TrackItem>,
    pub suggestions: Vec<String>,
}
