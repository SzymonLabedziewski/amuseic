use crate::client::{AmpClient, ApiError};
use crate::query::AmpQuery;
use amuseic_core::artwork::{ArtworkFormat, format_artwork_url, format_artwork_url_js};
use amuseic_core::models::{ArtistCredit, LockupItem, PageData, TrackItem};
use amuseic_core::resource_map::{ResourceMapper, extract_data_identifiers};
use serde_json::Value;
use std::collections::HashMap;

pub(super) fn primary_resource_opt<'a>(
    body: &'a Value,
    mapper: &'a ResourceMapper,
) -> Option<&'a Value> {
    extract_data_identifiers(body)
        .first()
        .and_then(|d| mapper.resource(&d.id, &d.resource_type))
        .or_else(|| body.pointer("/data/0"))
}

pub(super) fn primary_resource<'a>(
    body: &'a Value,
    mapper: &'a ResourceMapper,
    path: impl Into<String>,
) -> Result<&'a Value, ApiError> {
    primary_resource_opt(body, mapper).ok_or_else(|| ApiError::EmptyBody(path.into()))
}

pub(super) fn primary_resource_with_types<'a>(
    body: &'a Value,
    mapper: &'a ResourceMapper,
    fallback_types: &[&str],
) -> Option<&'a Value> {
    extract_data_identifiers(body)
        .first()
        .and_then(|d| mapper.resource(&d.id, &d.resource_type))
        .or_else(|| {
            fallback_types
                .iter()
                .find_map(|ty| mapper.resources_for_type(ty).into_iter().next())
        })
        .or_else(|| body.pointer("/data/0"))
}

pub(super) fn view_values<'a>(
    mapper: &'a ResourceMapper,
    resource: &'a Value,
    view_name: &str,
) -> Vec<&'a Value> {
    let Some(arr) = resource
        .pointer(&format!("/views/{view_name}/data"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    arr.iter().map(|v| resolve_or_inline(mapper, v)).collect()
}

pub(super) fn view_lockups(
    mapper: &ResourceMapper,
    resource: &Value,
    view_name: &str,
) -> Vec<LockupItem> {
    view_values(mapper, resource, view_name)
        .into_iter()
        .map(lockup_from_value)
        .collect()
}

fn parse_bg_hex(raw: &str) -> Option<(String, bool)> {
    let hex = raw.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    let lum = 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
    Some((format!("#{hex}"), lum < 128.0))
}

pub(super) fn bg_color_and_dark(v: &Value) -> (String, bool) {
    v.pointer("/attributes/artwork/bgColor")
        .and_then(Value::as_str)
        .and_then(parse_bg_hex)
        .unwrap_or_else(|| (String::new(), false))
}

pub(super) fn artwork_colors_from_value(v: &Value) -> Vec<String> {
    let mut out = Vec::with_capacity(4);
    for field in ["bgColor", "textColor1", "textColor2", "textColor3"] {
        let Some(hex) = v
            .pointer(&format!("/attributes/artwork/{field}"))
            .and_then(Value::as_str)
            .and_then(parse_bg_hex)
            .map(|(h, _)| h)
        else {
            return out.into_iter().take(1).collect();
        };
        out.push(hex);
    }
    out
}

pub(super) fn artist_hero_bg_color_and_dark(v: &Value) -> (String, bool) {
    const HERO_BG_POINTERS: &[&str] = &[
        "/attributes/editorialVideo/motionArtistFullscreen16x9/previewFrame/bgColor",
        "/attributes/editorialVideo/motionArtistWide16x9/previewFrame/bgColor",
        "/attributes/editorialVideo/motionArtistSingular16x9/previewFrame/bgColor",
        "/attributes/editorialArtwork/centeredFullscreenBackground/bgColor",
        "/attributes/editorialArtwork/vipSquare/bgColor",
        "/attributes/hero/0/content/0/artwork/bgColor",
        "/attributes/artwork/bgColor",
    ];
    for ptr in HERO_BG_POINTERS {
        if let Some(parsed) = v
            .pointer(ptr)
            .and_then(Value::as_str)
            .and_then(parse_bg_hex)
        {
            return parsed;
        }
    }
    (String::new(), false)
}

pub(super) fn resolve_or_inline<'a>(mapper: &'a ResourceMapper, item: &'a Value) -> &'a Value {
    if let (Some(id), Some(kind)) = (
        item.get("id").and_then(Value::as_str),
        item.get("type").and_then(Value::as_str),
    ) && let Some(resolved) = mapper.resource(id, kind)
    {
        return resolved;
    }
    item
}

pub(super) fn attr_str(v: &Value, field: &str) -> String {
    v.get("attributes")
        .and_then(|a| a.get(field))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

pub(super) fn audio_traits_from_album_or_tracks(album: &Value, tracks: &[&Value]) -> Vec<String> {
    fn scan(
        node: &Value,
        has_hires: &mut bool,
        has_lossless: &mut bool,
        has_atmos: &mut bool,
        has_spatial: &mut bool,
    ) {
        if let Some(arr) = node
            .pointer("/attributes/audioTraits")
            .and_then(Value::as_array)
        {
            for t in arr.iter().filter_map(Value::as_str) {
                match t {
                    "hi-res-lossless" => *has_hires = true,
                    "lossless" => *has_lossless = true,
                    "atmos" => *has_atmos = true,
                    "spatial" => *has_spatial = true,
                    _ => {}
                }
            }
        }
    }

    let mut has_hires = false;
    let mut has_lossless = false;
    let mut has_atmos = false;
    let mut has_spatial = false;

    scan(
        album,
        &mut has_hires,
        &mut has_lossless,
        &mut has_atmos,
        &mut has_spatial,
    );
    if !has_hires && !has_lossless && !has_atmos && !has_spatial {
        for tr in tracks {
            scan(
                tr,
                &mut has_hires,
                &mut has_lossless,
                &mut has_atmos,
                &mut has_spatial,
            );
        }
    }

    let mut out = Vec::new();
    if has_hires {
        out.push("Hi-Res Lossless".into());
    } else if has_lossless {
        out.push("Lossless".into());
    }
    if has_atmos {
        out.push("Dolby Atmos".into());
    } else if has_spatial {
        out.push("Spatial Audio".into());
    }
    out
}

pub(super) fn artwork_from_value(v: &Value, size: u32) -> String {
    let raw = v
        .pointer("/attributes/artwork/url")
        .and_then(Value::as_str)
        .unwrap_or("");
    format_artwork_url_js(raw, size, size, Some("bb"), None, ArtworkFormat::Webp, 2.0)
}

pub(super) fn lockup_artwork_from_value(v: &Value, kind: &str) -> String {
    let raw = v
        .pointer("/attributes/artwork/url")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            const EDITORIAL_KEYS: &[&str] = &[
                "staticDetailSquare",
                "radioShowArtwork",
                "subscriptionHero",
                "storeFlowcase",
                "superHeroWide",
                "superHeroTall",
                "originalFlowcaseBrick",
                "bannerUber",
                "generalBadge",
            ];
            for key in EDITORIAL_KEYS {
                if let Some(u) = v
                    .pointer(&format!("/attributes/editorialArtwork/{key}/url"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    return Some(u);
                }
            }
            const VIDEO_KEYS: &[&str] = &[
                "motionDetailSquare",
                "motionSquareVideo1x1",
                "motionMediumVideo16x9",
                "motionWideVideo21x9",
            ];
            for key in VIDEO_KEYS {
                if let Some(u) = v
                    .pointer(&format!(
                        "/attributes/editorialVideo/{key}/previewFrame/url"
                    ))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    return Some(u);
                }
            }
            None
        })
        .unwrap_or("");
    let is_wide = matches!(
        kind,
        "music-videos" | "uploaded-videos" | "library-music-videos"
    );
    let crop = match kind {
        "playlists" | "library-playlists" | "artists" | "library-artists" | "stations"
        | "station-events" | "curators" | "apple-curators" | "record-labels"
        | "uploaded-videos" | "uploaded-audios" => "cc",
        "editorial-items" => "sr",
        _ => "bf",
    };
    let (w, h) = if is_wide { (640, 360) } else { (632, 632) };
    format_artwork_url_js(raw, w, h, Some(crop), None, ArtworkFormat::Webp, 1.0)
}

pub(super) fn detail_static_artwork(v: &Value, size: u32) -> String {
    let raw = v
        .pointer("/attributes/editorialArtwork/staticDetailSquare/url")
        .or_else(|| v.pointer("/attributes/artwork/url"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
    let crop = match kind {
        "playlists" | "library-playlists" | "stations" | "curators" | "apple-curators" => "cc",
        _ => "bb",
    };
    format_artwork_url_js(raw, size, size, Some(crop), None, ArtworkFormat::Webp, 2.0)
}

pub(super) fn editorial_artwork_from_value(v: &Value, w: u32, h: u32) -> Option<String> {
    for key in [
        "superHeroWide",
        "storeFlowcase",
        "subscriptionHero",
        "superHeroTall",
    ] {
        if let Some(raw) = v
            .pointer(&format!("/attributes/editorialArtwork/{key}/url"))
            .and_then(Value::as_str)
        {
            return Some(format_artwork_url_js(
                raw,
                w,
                h,
                Some("sr"),
                None,
                ArtworkFormat::Webp,
                2.0,
            ));
        }
    }
    None
}

pub(super) fn hero_card_artwork_from_value(v: &Value, w: u32, h: u32) -> Option<(String, bool)> {
    for (key, is_22_9) in [
        ("subscriptionHero", false),
        ("editorialCard", false),
        ("hero", false),
        ("superHeroWide", true),
        ("storeFlowcase", true),
    ] {
        if let Some(raw) = v
            .pointer(&format!("/attributes/editorialArtwork/{key}/url"))
            .and_then(Value::as_str)
            && !raw.is_empty()
        {
            return Some((
                format_artwork_url_js(raw, w, h, Some("sr"), None, ArtworkFormat::Webp, 2.0),
                is_22_9,
            ));
        }
    }
    None
}

pub(super) fn editorial_video_from_value(v: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(url) = v
            .pointer(&format!("/attributes/editorialVideo/{key}/video"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            return Some(url.to_owned());
        }
    }
    None
}

pub(super) fn editorial_video_with_preview(
    v: &Value,
    keys: &[&str],
    w: u32,
    h: u32,
) -> (String, String) {
    for key in keys {
        let Some(entry) = v.pointer(&format!("/attributes/editorialVideo/{key}")) else {
            continue;
        };
        let Some(video_url) = entry
            .get("video")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let preview = entry
            .pointer("/previewFrame/url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|raw| format_artwork_url(raw, w, h, Some("bb"), None, ArtworkFormat::Jpeg, 2.0))
            .unwrap_or_default();
        return (video_url.to_owned(), preview);
    }
    (String::new(), String::new())
}

pub(super) fn lockup_from_value(v: &Value) -> LockupItem {
    let id = v.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
    let kind = v
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let title = {
        let name = attr_str(v, "name");
        if !name.is_empty() {
            name
        } else {
            v.pointer("/attributes/shortName")
                .or_else(|| v.pointer("/attributes/editorialNotes/name"))
                .or_else(|| v.pointer("/attributes/title"))
                .or_else(|| v.pointer("/attributes/headline"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        }
    };
    let subtitle = match kind.as_str() {
        "albums" | "library-albums" => attr_str(v, "artistName"),
        "playlists" | "library-playlists" => {
            let c = attr_str(v, "curatorName");
            if c.is_empty() {
                attr_str(v, "artistName")
            } else {
                c
            }
        }
        "library-playlist-folders" => "Playlist Folder".to_owned(),
        "stations" | "station-events" => v
            .pointer("/attributes/editorialNotes/tagline")
            .or_else(|| v.pointer("/attributes/editorialNotes/short"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        "apple-curators" | "curators" => v
            .pointer("/attributes/editorialNotes/tagline")
            .or_else(|| v.pointer("/attributes/editorialNotes/short"))
            .or_else(|| v.pointer("/attributes/kind"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        "uploaded-videos" | "uploaded-audios" => {
            let a = attr_str(v, "artistName");
            if !a.is_empty() {
                a
            } else {
                v.pointer("/attributes/curatorName")
                    .or_else(|| v.pointer("/attributes/editorialNotes/tagline"))
                    .or_else(|| v.pointer("/attributes/editorialNotes/short"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            }
        }
        "artists" | "library-artists" => v
            .pointer("/attributes/genreNames/0")
            .and_then(Value::as_str)
            .unwrap_or("Artist")
            .to_owned(),
        "social-profiles" | "personal-social-profiles" => {
            let h = attr_str(v, "handle");
            if !h.is_empty() {
                format!("@{h}")
            } else {
                String::new()
            }
        }
        _ => {
            let a = attr_str(v, "artistName");
            if !a.is_empty() {
                a
            } else {
                v.pointer("/attributes/editorialNotes/tagline")
                    .or_else(|| v.pointer("/attributes/editorialNotes/short"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            }
        }
    };
    let description = v
        .pointer("/attributes/editorialNotes/short")
        .or_else(|| v.pointer("/attributes/plainEditorialNotes/short"))
        .or_else(|| v.pointer("/attributes/description/standard"))
        .or_else(|| v.pointer("/attributes/description/short"))
        .or_else(|| v.pointer("/attributes/editorialNotes/standard"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let route_path = match kind.as_str() {
        "albums" => format!("/album/{id}"),
        "playlists" => format!("/playlist/{id}"),
        "artists" => format!("/artist/{id}"),
        "stations" => format!("/radio/{id}"),
        "station-events" => v
            .pointer("/relationships/station/data/0/id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|sid| format!("/radio/{sid}"))
            .or_else(|| {
                v.pointer("/attributes/url")
                    .and_then(Value::as_str)
                    .and_then(|u| {
                        u.strip_prefix("https://music.apple.com")
                            .or_else(|| u.strip_prefix("https://beta.music.apple.com"))
                    })
                    .filter(|p| p.starts_with('/'))
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| format!("/radio/{id}")),
        "apple-curators" | "curators" => format!("/curator/{id}"),
        "rooms" => format!("/room/{id}"),
        "multirooms" => format!("/multi-room/{id}"),
        "groupings" => format!("/grouping/{id}"),
        "songs" => v
            .pointer("/relationships/albums/data/0/id")
            .and_then(Value::as_str)
            .map(|alb_id| format!("/album/{alb_id}"))
            .unwrap_or_else(|| format!("/songs/{id}")),
        "library-albums" => format!("/library/albums/{id}"),
        "library-playlists" => format!("/library/playlist/{id}"),
        "library-artists" => format!("/library/artist/{id}"),
        "library-playlist-folders" => format!("/library/playlist-folder/{id}"),
        "music-videos" | "library-music-videos" | "uploaded-videos" => {
            format!("/music-video/{id}")
        }
        "uploaded-audios" => format!("/uploaded-audio/{id}"),
        "social-profiles" => {
            let handle = attr_str(v, "handle");
            if !handle.is_empty() {
                format!("/profile/{handle}")
            } else {
                format!("/profile/{id}")
            }
        }
        _ => v
            .pointer("/attributes/url")
            .or_else(|| v.pointer("/attributes/link/url"))
            .and_then(Value::as_str)
            .and_then(|u| {
                u.strip_prefix("https://music.apple.com")
                    .or_else(|| u.strip_prefix("https://beta.music.apple.com"))
            })
            .filter(|p| p.starts_with('/'))
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("/{kind}/{id}")),
    };
    let is_wide =
        kind == "music-videos" || kind == "uploaded-videos" || kind == "library-music-videos";
    let is_folder = kind == "library-playlist-folders";
    let share_url = attr_str(v, "url");
    let catalog_id = v
        .pointer("/relationships/catalog/data/0/id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let is_favorite_songs = kind == "library-playlists"
        && v.pointer("/attributes/tags")
            .and_then(Value::as_array)
            .is_some_and(|tags| {
                tags.iter().any(|t| {
                    matches!(
                        t.as_str().unwrap_or(""),
                        "favorites" | "favoritesSongs" | "favorited"
                    )
                })
            });
    let artwork_url = lockup_artwork_from_value(v, &kind);
    LockupItem {
        id,
        kind: kind.clone(),
        title,
        subtitle,
        eyebrow: String::new(),
        description,
        artwork_url,
        hero_artwork_url: String::new(),
        video_url: String::new(),
        video_url_mobile: String::new(),
        route_path,
        is_explicit: v
            .pointer("/attributes/contentRating")
            .and_then(Value::as_str)
            == Some("explicit"),
        aspect_ratio: if is_wide {
            "wide".into()
        } else {
            "square".into()
        },
        bg_color: format_bg_hex(v),
        hide_title: false,
        gradient_color: String::new(),
        text_color: String::new(),
        show_legibility_gradient: true,
        share_url,
        catalog_id,
        in_library: kind.starts_with("library-"),
        is_favorited: false,
        is_folder,
        can_edit: v
            .pointer("/attributes/canEdit")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        is_public: v
            .pointer("/attributes/isPublic")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        is_favorite_songs,
        follow_state: attr_str(v, "followState"),
        is_verified: v
            .pointer("/attributes/isVerified")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        children: Vec::new(),
    }
}

fn resource_has_playable_params(v: &Value) -> bool {
    let Some(attrs) = v.get("attributes").and_then(Value::as_object) else {
        return false;
    };
    if attrs.get("playParams").is_some_and(Value::is_object) {
        return true;
    }
    attrs
        .get("offers")
        .and_then(Value::as_array)
        .is_some_and(|offers| {
            offers
                .iter()
                .any(|o| o.get("kind").and_then(Value::as_str) == Some("subscription"))
        })
}

fn resource_is_available(v: &Value) -> bool {
    if v.get("attributes").and_then(Value::as_object).is_none() {
        return true;
    }
    resource_has_playable_params(v)
}

pub(super) fn track_from_value(v: &Value, fallback_num: u32) -> TrackItem {
    let id = v.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
    let kind = v
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("songs")
        .to_owned();
    let track_number = v
        .pointer("/attributes/trackNumber")
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .unwrap_or(fallback_num);
    let disc_number = v
        .pointer("/attributes/discNumber")
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .unwrap_or(1);
    let duration_ms = v
        .pointer("/attributes/durationInMillis")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let preview_url = v
        .pointer("/attributes/previews/0/url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let catalog_id = v
        .pointer("/attributes/playParams/catalogId")
        .or_else(|| v.pointer("/relationships/catalog/data/0/id"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let artist_id = v
        .pointer("/relationships/artists/data/0/id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let album_id = v
        .pointer("/relationships/albums/data/0/id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let rating = v
        .pointer("/attributes/personalRating")
        .and_then(Value::as_i64)
        .map(|r| r.clamp(-1, 1) as i8)
        .unwrap_or(0);
    let in_library = v
        .pointer("/attributes/inLibrary")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| kind.starts_with("library-"));
    TrackItem {
        id,
        track_number,
        disc_number,
        title: attr_str(v, "name"),
        artist_name: attr_str(v, "artistName"),
        album_name: attr_str(v, "albumName"),
        duration_ms,
        artwork_url: artwork_from_value(v, 300),
        artwork_colors: artwork_colors_from_value(v),
        is_explicit: v
            .pointer("/attributes/contentRating")
            .and_then(Value::as_str)
            == Some("explicit"),
        preview_url,
        in_library,
        kind,
        catalog_id,
        artist_id,
        artists: extract_artist_credits(v, None),
        album_id,
        share_url: attr_str(v, "url"),
        is_favorited: rating == 1,
        rating,
        is_popular: v
            .pointer("/meta/popularity")
            .or_else(|| v.pointer("/attributes/popularity"))
            .and_then(Value::as_f64)
            .is_some_and(|p| p >= 0.75),
        is_unavailable: !resource_is_available(v),
    }
}

fn extract_collaboration_artist_ids(v: &Value) -> Vec<String> {
    let Some(raw_url) = v
        .pointer("/attributes/artistUrl")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| s.contains("viewCollaboration"))
    else {
        return Vec::new();
    };
    let Some((_, query)) = raw_url.split_once('?') else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for pair in query.split('&') {
        let Some((k, val)) = pair.split_once('=') else {
            continue;
        };
        if k == "ids" {
            for id in val.split('-').map(str::trim).filter(|s| !s.is_empty()) {
                if !out.iter().any(|existing: &String| existing == id) {
                    out.push(id.to_owned());
                }
            }
        }
    }
    out
}

pub(super) fn extract_artist_credits(
    v: &Value,
    mapper: Option<&ResourceMapper>,
) -> Vec<ArtistCredit> {
    let mut out = Vec::new();
    if let Some(arr) = v
        .pointer("/relationships/artists/data")
        .and_then(Value::as_array)
    {
        for item in arr {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned();
            if id.is_empty() {
                continue;
            }
            let typ = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("artists");
            let inline_name = item
                .pointer("/attributes/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned();
            let name = if !inline_name.is_empty() {
                inline_name
            } else if let Some(m) = mapper {
                m.resource(&id, typ)
                    .and_then(|res| res.pointer("/attributes/name").and_then(Value::as_str))
                    .unwrap_or("")
                    .trim()
                    .to_owned()
            } else {
                String::new()
            };
            if !out.iter().any(|existing: &ArtistCredit| existing.id == id) {
                out.push(ArtistCredit { id, name });
            }
        }
    }

    for id in extract_collaboration_artist_ids(v) {
        if out.iter().any(|existing: &ArtistCredit| existing.id == id) {
            continue;
        }
        let name = mapper
            .and_then(|m| m.resource(&id, "artists"))
            .and_then(|res| res.pointer("/attributes/name").and_then(Value::as_str))
            .unwrap_or("")
            .trim()
            .to_owned();
        out.push(ArtistCredit { id, name });
    }
    out
}

pub(super) fn extract_resource_artists(v: &Value, mapper: &ResourceMapper) -> Vec<ArtistCredit> {
    let mut artists = extract_artist_credits(v, Some(mapper));
    if let Some(cat) = mapper.related(v, "catalog").into_iter().next() {
        let cat_artists = extract_artist_credits(cat, Some(mapper));
        let cat_named = cat_artists.iter().filter(|a| !a.name.is_empty()).count();
        let cur_named = artists.iter().filter(|a| !a.name.is_empty()).count();
        if !cat_artists.is_empty()
            && (cat_artists.len() > artists.len()
                || artists.is_empty()
                || (cat_artists.len() == artists.len() && cat_named > cur_named))
        {
            artists = cat_artists;
        }
    }
    artists
}

pub(super) fn fill_page_metadata_from_tracks(page: &mut PageData) {
    if page.artists.iter().all(|a| a.name.is_empty()) {
        let mut artists: Vec<ArtistCredit> = Vec::new();
        for track in &page.tracks {
            for credit in track.artists.iter().filter(|c| !c.name.is_empty()) {
                let duplicate = artists
                    .iter()
                    .any(|a| (!credit.id.is_empty() && a.id == credit.id) || a.name == credit.name);
                if !duplicate {
                    artists.push(credit.clone());
                }
            }
            if !track.artist_name.is_empty() {
                let duplicate = artists.iter().any(|a| {
                    a.name == track.artist_name
                        || (!track.artist_id.is_empty() && a.id == track.artist_id)
                });
                if !duplicate {
                    artists.push(ArtistCredit {
                        id: track.artist_id.clone(),
                        name: track.artist_name.clone(),
                    });
                }
            }
        }
        if !artists.is_empty() {
            page.artists = artists;
        }
    }
    if page.artist_id.is_empty() {
        if let Some(id) = page.artists.iter().map(|a| &a.id).find(|id| !id.is_empty()) {
            page.artist_id = id.clone();
        } else if let Some(id) = page
            .tracks
            .iter()
            .map(|t| &t.artist_id)
            .find(|id| !id.is_empty())
        {
            page.artist_id = id.clone();
        }
    }
    if page.subtitle.is_empty() {
        if let Some(name) = page
            .artists
            .iter()
            .map(|a| &a.name)
            .find(|name| !name.is_empty())
        {
            page.subtitle = name.clone();
        } else if let Some(name) = page
            .tracks
            .iter()
            .map(|t| &t.artist_name)
            .find(|name| !name.is_empty())
        {
            page.subtitle = name.clone();
        }
    }
    if page.artwork_url.is_empty()
        && let Some(url) = page
            .tracks
            .iter()
            .map(|t| &t.artwork_url)
            .find(|url| !url.is_empty())
    {
        page.artwork_url = url.clone();
    }
}

/// Appends the tracks Apple leaves out of an album's inline `relationships/tracks`
/// by following its `next` cursor. Tracks get the same numbering as inline ones.
/// Callers still apply their album/artist/popularity fallbacks to the full list.
pub(super) async fn append_album_track_pages(
    client: &AmpClient,
    lang: &str,
    album: &Value,
    tracks: &mut Vec<TrackItem>,
) -> Result<(), ApiError> {
    const MAX_TRACK_PAGES: usize = 30;
    let mut next = album
        .pointer("/relationships/tracks/next")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned);
    let mut pages = 0;
    while let Some(href) = next.take() {
        if pages == MAX_TRACK_PAGES {
            return Err(ApiError::Http(format!(
                "Album track pagination exceeded {MAX_TRACK_PAGES} pages; aborting to avoid a truncated track list"
            )));
        }
        pages += 1;
        let body = crate::extended_endpoints::fetch_next_cursor(
            client,
            crate::client::AmpHost::Default,
            &href,
            lang,
        )
        .await?;
        let mapper = ResourceMapper::from_response(&body);
        if let Some(arr) = body.get("data").and_then(Value::as_array) {
            for item in arr {
                let resolved = resolve_or_inline(&mapper, item);
                let num = (tracks.len() + 1) as u32;
                tracks.push(track_with_catalog_fallback(&mapper, resolved, num));
            }
        }
        next = body
            .get("next")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(str::to_owned);
    }
    Ok(())
}

pub(super) fn track_with_catalog_fallback(
    mapper: &ResourceMapper,
    v: &Value,
    fallback_num: u32,
) -> TrackItem {
    let mut t = track_from_value(v, fallback_num);
    t.artists = extract_resource_artists(v, mapper);
    let cat = mapper.related(v, "catalog").into_iter().next().or_else(|| {
        if t.catalog_id.is_empty() {
            return None;
        }
        let cat_type = if t.kind.contains("music-video") {
            "music-videos"
        } else {
            "songs"
        };
        mapper.resource(&t.catalog_id, cat_type)
    });
    if let Some(cat) = cat {
        if t.catalog_id.is_empty() {
            t.catalog_id = cat
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
        }
        if t.artwork_url.is_empty() {
            t.artwork_url = artwork_from_value(cat, 300);
        }
        if t.artwork_colors.len() < 4 {
            let cat_colors = artwork_colors_from_value(cat);
            if cat_colors.len() > t.artwork_colors.len() {
                t.artwork_colors = cat_colors;
            }
        }
        if t.share_url.is_empty() {
            t.share_url = attr_str(cat, "url");
        }
        if t.preview_url.is_empty() {
            t.preview_url = cat
                .pointer("/attributes/previews/0/url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
        }
        if t.artist_id.is_empty() {
            t.artist_id = cat
                .pointer("/relationships/artists/data/0/id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
        }
        if t.album_id.is_empty() {
            t.album_id = cat
                .pointer("/relationships/albums/data/0/id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
        }
        if t.duration_ms == 0 {
            t.duration_ms = cat
                .pointer("/attributes/durationInMillis")
                .and_then(Value::as_u64)
                .unwrap_or(0);
        }
        if t.is_unavailable && resource_has_playable_params(cat) {
            t.is_unavailable = false;
        }
    }
    if t.artist_id.is_empty()
        && let Some(first) = t.artists.first()
    {
        t.artist_id = first.id.clone();
    }
    t
}

fn track_catalog_lookup(t: &TrackItem) -> Option<(&'static str, &str)> {
    let cid = if !t.catalog_id.is_empty() {
        t.catalog_id.as_str()
    } else if !t.id.is_empty()
        && !t.id.starts_with("i.")
        && !t.id.starts_with("s.")
        && !t.id.starts_with("ra.")
    {
        t.id.as_str()
    } else {
        return None;
    };
    let kind = if t.kind.contains("music-video") {
        "music-videos"
    } else {
        "songs"
    };
    Some((kind, cid))
}

fn track_needs_artist_hydration(t: &TrackItem) -> bool {
    if track_catalog_lookup(t).is_none() {
        return false;
    }
    t.artists.is_empty()
        || t.artists
            .iter()
            .any(|a| a.name.is_empty() || a.id.starts_with("r."))
}

async fn fetch_artist_names_by_ids(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    artist_ids: &[String],
) -> HashMap<String, String> {
    let mut names = HashMap::new();
    if artist_ids.is_empty() {
        return names;
    }
    for chunk in artist_ids.chunks(50) {
        let joined = chunk.join(",");
        let q = AmpQuery::new(lang)
            .param("ids", &joined)
            .param("fields[artists]", "name,url");
        let Ok(body) = client
            .get_json(&format!("/v1/catalog/{sf}/artists"), &q)
            .await
        else {
            continue;
        };
        let mapper = ResourceMapper::from_response(&body);
        for res in mapper.resources_for_type("artists") {
            let id = res.get("id").and_then(Value::as_str).unwrap_or("").trim();
            let name = attr_str(res, "name");
            if !id.is_empty() && !name.is_empty() {
                names.insert(id.to_owned(), name);
            }
        }
        if let Some(arr) = body.get("data").and_then(Value::as_array) {
            for res in arr {
                let id = res.get("id").and_then(Value::as_str).unwrap_or("").trim();
                let name = attr_str(res, "name");
                if !id.is_empty() && !name.is_empty() {
                    names.entry(id.to_owned()).or_insert(name);
                }
            }
        }
    }
    names
}

pub(super) async fn hydrate_artist_credits_names(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    credits: &mut [ArtistCredit],
) {
    let mut missing_ids: Vec<String> = Vec::new();
    for cr in credits.iter() {
        if cr.name.is_empty()
            && !cr.id.is_empty()
            && !cr.id.starts_with("r.")
            && !missing_ids.contains(&cr.id)
        {
            missing_ids.push(cr.id.clone());
        }
    }
    if missing_ids.is_empty() {
        return;
    }
    let names = fetch_artist_names_by_ids(client, sf, lang, &missing_ids).await;
    if names.is_empty() {
        return;
    }
    for cr in credits.iter_mut() {
        if cr.name.is_empty()
            && let Some(nm) = names.get(&cr.id)
        {
            cr.name = nm.clone();
        }
    }
}

pub(super) async fn hydrate_tracks_artists(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    tracks: &mut [TrackItem],
) {
    let mut song_ids: Vec<String> = Vec::new();
    let mut mv_ids: Vec<String> = Vec::new();
    for (idx, tr) in tracks.iter().enumerate() {
        let needs_colors = idx == 0 && tr.artwork_colors.len() < 4;
        if !track_needs_artist_hydration(tr) && !needs_colors {
            continue;
        }
        let Some((kind, cid)) = track_catalog_lookup(tr) else {
            continue;
        };
        let bucket = if kind == "music-videos" {
            &mut mv_ids
        } else {
            &mut song_ids
        };
        if !bucket.iter().any(|existing| existing == cid) {
            bucket.push(cid.to_owned());
        }
    }

    let mut hydrated: HashMap<(&'static str, String), Vec<ArtistCredit>> = HashMap::new();
    let mut hydrated_colors: HashMap<(&'static str, String), Vec<String>> = HashMap::new();
    for (kind, ids) in [("songs", &song_ids), ("music-videos", &mv_ids)] {
        for chunk in ids.chunks(50) {
            let joined = chunk.join(",");
            let q = AmpQuery::new(lang)
                .param("ids", &joined)
                .param("include", "artists")
                .param("fields[artists]", "name,url")
                .param("extend", "artistUrl");
            let Ok(body) = client
                .get_json(&format!("/v1/catalog/{sf}/{kind}"), &q)
                .await
            else {
                continue;
            };
            let mapper = ResourceMapper::from_response(&body);
            for res in mapper.resources_for_type(kind) {
                let Some(rid) = res.get("id").and_then(Value::as_str) else {
                    continue;
                };
                let credits = extract_resource_artists(res, &mapper);
                if !credits.is_empty() {
                    hydrated.insert((kind, rid.to_owned()), credits);
                }
                let colors = artwork_colors_from_value(res);
                if !colors.is_empty() {
                    hydrated_colors.insert((kind, rid.to_owned()), colors);
                }
            }
            if let Some(arr) = body.get("data").and_then(Value::as_array) {
                for item in arr {
                    let resolved = resolve_or_inline(&mapper, item);
                    let Some(rid) = resolved.get("id").and_then(Value::as_str) else {
                        continue;
                    };
                    if let std::collections::hash_map::Entry::Vacant(e) =
                        hydrated.entry((kind, rid.to_owned()))
                    {
                        let credits = extract_resource_artists(resolved, &mapper);
                        if !credits.is_empty() {
                            e.insert(credits);
                        }
                    }
                    if let std::collections::hash_map::Entry::Vacant(e) =
                        hydrated_colors.entry((kind, rid.to_owned()))
                    {
                        let colors = artwork_colors_from_value(resolved);
                        if !colors.is_empty() {
                            e.insert(colors);
                        }
                    }
                }
            }
        }
    }

    for tr in tracks.iter_mut() {
        let Some((kind, cid)) = track_catalog_lookup(tr) else {
            continue;
        };
        let key = (kind, cid.to_owned());
        if tr.artwork_colors.len() < 4
            && let Some(colors) = hydrated_colors.get(&key)
            && colors.len() > tr.artwork_colors.len()
        {
            tr.artwork_colors = colors.clone();
        }
        let Some(new_credits) = hydrated.get(&key) else {
            continue;
        };
        let cur_named = tr.artists.iter().filter(|a| !a.name.is_empty()).count();
        let new_named = new_credits.iter().filter(|a| !a.name.is_empty()).count();
        let has_library_artist = tr.artists.iter().any(|a| a.id.starts_with("r."));
        let has_unnamed = tr.artists.iter().any(|a| a.name.is_empty());
        if tr.artists.is_empty()
            || has_library_artist
            || has_unnamed
            || new_named > cur_named
            || new_credits.len() > tr.artists.len()
        {
            tr.artists = new_credits.clone();
        }
        if (tr.artist_id.is_empty() || tr.artist_id.starts_with("r.")) && !tr.artists.is_empty() {
            tr.artist_id = tr.artists[0].id.clone();
        }
    }

    let mut missing_artist_ids: Vec<String> = Vec::new();
    for tr in tracks.iter() {
        for cr in &tr.artists {
            if cr.name.is_empty()
                && !cr.id.is_empty()
                && !cr.id.starts_with("r.")
                && !missing_artist_ids.contains(&cr.id)
            {
                missing_artist_ids.push(cr.id.clone());
            }
        }
    }
    if !missing_artist_ids.is_empty() {
        let names = fetch_artist_names_by_ids(client, sf, lang, &missing_artist_ids).await;
        if !names.is_empty() {
            for tr in tracks.iter_mut() {
                for cr in &mut tr.artists {
                    if cr.name.is_empty()
                        && let Some(nm) = names.get(&cr.id)
                    {
                        cr.name = nm.clone();
                    }
                }
            }
        }
    }
}

async fn fetch_catalog_user_states(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    resource_type: &str,
    ids: &[&str],
) -> HashMap<String, (bool, i8)> {
    if !client.has_user_token().await || ids.is_empty() {
        return HashMap::new();
    }
    let mut out = HashMap::new();
    for chunk in ids.chunks(50) {
        let joined = chunk.join(",");
        let q = AmpQuery::new(lang)
            .param(format!("ids[{resource_type}]"), &joined)
            .param(
                format!("fields[{resource_type}]"),
                "inLibrary,personalRating",
            )
            .param("relate", "library")
            .param("omit[resource]", "autos");
        let Ok(body) = client.get_json(&format!("/v1/catalog/{sf}"), &q).await else {
            continue;
        };
        let mapper = ResourceMapper::from_response(&body);
        for res in mapper.resources_for_type(resource_type) {
            let Some(rid) = res.get("id").and_then(Value::as_str) else {
                continue;
            };
            let in_lib = res
                .pointer("/attributes/inLibrary")
                .and_then(Value::as_bool)
                .unwrap_or_else(|| !mapper.related(res, "library").is_empty());
            let rating = res
                .pointer("/attributes/personalRating")
                .and_then(Value::as_i64)
                .map(|r| r.clamp(-1, 1) as i8)
                .unwrap_or(0);
            out.insert(rid.to_owned(), (in_lib, rating));
        }
    }
    out
}

pub(super) async fn fetch_library_user_states(
    client: &AmpClient,
    lang: &str,
    resource_type: &str,
    ids: &[&str],
) -> HashMap<String, i8> {
    if !client.has_user_token().await || ids.is_empty() {
        return HashMap::new();
    }
    let mut out = HashMap::new();
    for chunk in ids.chunks(50) {
        let joined = chunk.join(",");
        let q = AmpQuery::new(lang)
            .param(format!("ids[{resource_type}]"), &joined)
            .param(format!("fields[{resource_type}]"), "personalRating")
            .param("relate", "library")
            .param("omit[resource]", "autos");
        let Ok(body) = client.get_json("/v1/me/library", &q).await else {
            continue;
        };
        let mapper = ResourceMapper::from_response(&body);
        for res in mapper.resources_for_type(resource_type) {
            let Some(rid) = res.get("id").and_then(Value::as_str) else {
                continue;
            };
            let rating = res
                .pointer("/attributes/personalRating")
                .and_then(Value::as_i64)
                .map(|r| r.clamp(-1, 1) as i8)
                .unwrap_or(0);
            out.insert(rid.to_owned(), rating);
        }
    }
    out
}

async fn fetch_me_rating(
    client: &AmpClient,
    lang: &str,
    resource_type: &str,
    id: &str,
) -> Option<i8> {
    if !client.has_user_token().await || id.is_empty() {
        return None;
    }
    let q = AmpQuery::new(lang).without_format_map();
    let body = client
        .get_json(&format!("/v1/me/ratings/{resource_type}/{id}"), &q)
        .await
        .ok()?;
    body.pointer("/data/0/attributes/value")
        .and_then(Value::as_i64)
        .map(|v| v.clamp(-1, 1) as i8)
}

pub(super) async fn hydrate_catalog_detail_user_states(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    resource_type: &str,
    id: &str,
    page: &mut PageData,
) {
    if !client.has_user_token().await {
        return;
    }
    let mut track_id_strings: Vec<String> = page
        .tracks
        .iter()
        .filter(|t| !t.id.is_empty())
        .map(|t| t.id.clone())
        .collect();
    for shelf in &page.shelves {
        for tr in &shelf.tracks {
            if !tr.id.is_empty() && !track_id_strings.contains(&tr.id) {
                track_id_strings.push(tr.id.clone());
            }
        }
    }
    let id_slice = [id];
    let track_id_refs: Vec<&str> = track_id_strings.iter().map(String::as_str).collect();
    let (item_states, track_states, direct_rating) = tokio::join!(
        fetch_catalog_user_states(client, sf, lang, resource_type, &id_slice),
        fetch_catalog_user_states(client, sf, lang, "songs", &track_id_refs),
        fetch_me_rating(client, lang, resource_type, id),
    );
    if let Some(&(in_lib, rating)) = item_states.get(id) {
        page.in_library = in_lib;
        page.is_favorited = rating == 1;
    }
    if !page.is_favorited && direct_rating == Some(1) {
        page.is_favorited = true;
    }
    for tr in &mut page.tracks {
        if let Some(&(in_lib, rating)) = track_states.get(&tr.id) {
            tr.in_library = in_lib;
            tr.rating = rating;
            tr.is_favorited = rating == 1;
        }
    }
    for shelf in &mut page.shelves {
        for tr in &mut shelf.tracks {
            if let Some(&(in_lib, rating)) = track_states.get(&tr.id) {
                tr.in_library = in_lib;
                tr.rating = rating;
                tr.is_favorited = rating == 1;
            }
        }
    }
}

pub(super) async fn hydrate_library_detail_user_states(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    lib_kind: &str,
    lib_id: &str,
    cat_kind: &str,
    cat_id: Option<&str>,
    page: &mut PageData,
) {
    if !client.has_user_token().await {
        return;
    }
    let track_lib_ids: Vec<String> = page
        .tracks
        .iter()
        .filter(|t| t.id.starts_with("i."))
        .map(|t| t.id.clone())
        .collect();
    let track_cat_ids: Vec<String> = page
        .tracks
        .iter()
        .filter(|t| !t.catalog_id.is_empty())
        .map(|t| t.catalog_id.clone())
        .collect();
    let lib_id_slice = [lib_id];
    let track_lib_refs: Vec<&str> = track_lib_ids.iter().map(String::as_str).collect();
    let track_cat_refs: Vec<&str> = track_cat_ids.iter().map(String::as_str).collect();
    let (lib_item_states, lib_rating, cat_rating, lib_track_states, cat_track_states) = tokio::join!(
        fetch_library_user_states(client, lang, lib_kind, &lib_id_slice),
        fetch_me_rating(client, lang, lib_kind, lib_id),
        async {
            match cat_id.filter(|s| !s.is_empty()) {
                Some(cid) => fetch_me_rating(client, lang, cat_kind, cid).await,
                None => None,
            }
        },
        fetch_library_user_states(client, lang, "library-songs", &track_lib_refs),
        fetch_catalog_user_states(client, sf, lang, "songs", &track_cat_refs),
    );
    if lib_item_states.get(lib_id) == Some(&1) || lib_rating == Some(1) || cat_rating == Some(1) {
        page.is_favorited = true;
    }
    for tr in &mut page.tracks {
        if let Some(&rating) = lib_track_states.get(&tr.id) {
            tr.rating = rating;
            tr.is_favorited = rating == 1;
        }
        if !tr.is_favorited
            && let Some(&(_, rating)) = cat_track_states.get(&tr.catalog_id)
        {
            tr.rating = rating;
            tr.is_favorited = rating == 1;
        }
    }
}

pub async fn fetch_track_favorite_state(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    kind: &str,
    id: &str,
) -> bool {
    if !client.has_user_token().await || id.is_empty() {
        return false;
    }
    let eff_kind = if kind.is_empty() {
        if id.starts_with("i.") {
            "library-songs"
        } else {
            "songs"
        }
    } else if id.starts_with("i.") && kind == "songs" {
        "library-songs"
    } else {
        kind
    };
    if eff_kind.starts_with("library-") {
        let lib_states = fetch_library_user_states(client, lang, eff_kind, &[id]).await;
        if let Some(&rating) = lib_states.get(id) {
            return rating == 1;
        }
        return fetch_me_rating(client, lang, eff_kind, id).await == Some(1);
    }
    let states = fetch_catalog_user_states(client, sf, lang, eff_kind, &[id]).await;
    if let Some(&(_, rating)) = states.get(id) {
        return rating == 1;
    }
    fetch_me_rating(client, lang, eff_kind, id).await == Some(1)
}

pub fn local_timezone_offset() -> String {
    #[cfg(unix)]
    {
        #[repr(C)]
        struct Tm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            tm_gmtoff: isize,
            tm_zone: *const i8,
        }
        unsafe extern "C" {
            fn time(tloc: *mut isize) -> isize;
            fn localtime_r(timep: *const isize, result: *mut Tm) -> *mut Tm;
        }
        unsafe {
            let now = time(std::ptr::null_mut());
            let mut tm = std::mem::zeroed::<Tm>();
            if !localtime_r(&now, &mut tm).is_null() {
                let total_mins = (tm.tm_gmtoff / 60) as i32;
                let sign = if total_mins >= 0 { '+' } else { '-' };
                let abs = total_mins.abs();
                return format!("{sign}{:02}:{:02}", abs / 60, abs % 60);
            }
        }
    }
    "+00:00".into()
}

pub(super) fn format_bg_hex(v: &Value) -> String {
    let raw = v
        .pointer("/attributes/artwork/bgColor")
        .or_else(|| v.pointer("/attributes/editorialArtwork/superHeroTall/bgColor"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if raw.is_empty() {
        return String::new();
    }
    if raw.starts_with('#') {
        raw.to_owned()
    } else {
        format!("#{raw}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn track_availability_reflects_play_params_and_offers() {
        let playable = track_from_value(
            &json!({
                "id": "1",
                "type": "songs",
                "attributes": {
                    "name": "Playable",
                    "playParams": { "id": "1", "kind": "song" }
                }
            }),
            1,
        );
        assert!(!playable.is_unavailable);

        let delisted = track_from_value(
            &json!({
                "id": "2",
                "type": "songs",
                "attributes": {
                    "name": "Delisted"
                }
            }),
            2,
        );
        assert!(delisted.is_unavailable);

        let subscription_offer = track_from_value(
            &json!({
                "id": "3",
                "type": "songs",
                "attributes": {
                    "name": "Sub Offer",
                    "offers": [{ "kind": "subscription" }]
                }
            }),
            3,
        );
        assert!(!subscription_offer.is_unavailable);

        let stub = track_from_value(&json!({ "id": "4", "type": "songs" }), 4);
        assert!(!stub.is_unavailable);
    }

    #[test]
    fn library_track_uses_catalog_fallback_availability() {
        let body = json!({
            "resources": {
                "library-songs": {
                    "i.1": {
                        "id": "i.1",
                        "type": "library-songs",
                        "attributes": { "name": "Recovered" },
                        "relationships": {
                            "catalog": { "data": [{ "id": "100", "type": "songs" }] }
                        }
                    },
                    "i.2": {
                        "id": "i.2",
                        "type": "library-songs",
                        "attributes": { "name": "Gone" }
                    },
                    "i.3": {
                        "id": "i.3",
                        "type": "library-songs",
                        "attributes": { "name": "Stub Catalog" },
                        "relationships": {
                            "catalog": { "data": [{ "id": "200", "type": "songs" }] }
                        }
                    }
                },
                "songs": {
                    "100": {
                        "id": "100",
                        "type": "songs",
                        "attributes": {
                            "name": "Recovered",
                            "playParams": { "id": "100", "kind": "song" }
                        }
                    },
                    "200": {
                        "id": "200",
                        "type": "songs"
                    }
                }
            }
        });
        let mapper = ResourceMapper::from_response(&body);
        let recovered = track_with_catalog_fallback(
            &mapper,
            mapper.resource("i.1", "library-songs").unwrap(),
            1,
        );
        assert!(!recovered.is_unavailable);

        let gone = track_with_catalog_fallback(
            &mapper,
            mapper.resource("i.2", "library-songs").unwrap(),
            2,
        );
        assert!(gone.is_unavailable);

        let stub_catalog = track_with_catalog_fallback(
            &mapper,
            mapper.resource("i.3", "library-songs").unwrap(),
            3,
        );
        assert!(stub_catalog.is_unavailable);
    }
}
