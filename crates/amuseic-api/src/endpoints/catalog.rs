use super::concerts::{concert_lockup_from_value, concert_view_resources};
use super::library::{
    fetch_library_album_detail_for_storefront, fetch_library_artist_detail,
    fetch_library_playlist_detail_for_storefront,
};
use super::mapping::{
    artist_hero_bg_color_and_dark, artwork_from_value, attr_str, audio_traits_from_album_or_tracks,
    bg_color_and_dark, detail_static_artwork, editorial_video_from_value, extract_resource_artists,
    hydrate_artist_credits_names, hydrate_catalog_detail_user_states, hydrate_tracks_artists,
    lockup_from_value, resolve_or_inline, track_with_catalog_fallback, view_lockups, view_values,
};
use crate::client::{AmpClient, ApiError};
use crate::query::AmpQuery;
use amuseic_core::artwork::{ArtworkFormat, format_artwork_url, format_artwork_url_js};
use amuseic_core::models::{LockupItem, PageData, ShelfSection, TrackItem};
use amuseic_core::resource_map::{ResourceMapper, extract_data_identifiers};
use serde_json::Value;

pub async fn fetch_album(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include", "record-labels,artists")
        .param("meta[albums:tracks]", "popularity")
        .param("include[songs]", "artists,composers,albums")
        .param("include[playlists]", "curator")
        .param("include[music-videos]", "artists")
        .param("fields[artists]", "name,url")
        .param("fields[record-labels]", "name,url")
        .param("fields[curators]", "name")
        .add_to_set(
            "views",
            &[
                "appears-on",
                "more-by-artist",
                "related-videos",
                "other-versions",
                "you-might-also-like",
                "audio-extras",
                "video-extras",
            ],
        )
        .add_to_set(
            "extend",
            &[
                "offers",
                "editorialArtwork",
                "editorialVideo",
                "extendedAssetUrls",
                "seoTitle",
                "seoDescription",
            ],
        );

    let body = client
        .get_json(&format!("/v1/catalog/{sf}/albums/{id}"), &q)
        .await?;

    let mapper = ResourceMapper::from_response(&body);
    let album =
        super::mapping::primary_resource(&body, &mapper, format!("/v1/catalog/{sf}/albums/{id}"))?;

    let album_artists = extract_resource_artists(album, &mapper);
    let album_artist_id = album
        .pointer("/relationships/artists/data/0/id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| {
            mapper
                .related(album, "artists")
                .first()
                .and_then(|a| a.get("id").and_then(Value::as_str))
                .map(ToOwned::to_owned)
        })
        .or_else(|| album_artists.first().map(|a| a.id.clone()))
        .unwrap_or_default();

    let popularity_by_id: std::collections::HashMap<&str, f64> = album
        .pointer("/relationships/tracks/data")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| {
                    let tid = entry.get("id").and_then(Value::as_str)?;
                    let pop = entry.pointer("/meta/popularity").and_then(Value::as_f64)?;
                    Some((tid, pop))
                })
                .collect()
        })
        .unwrap_or_default();

    let mut tracks: Vec<TrackItem> = mapper
        .related(album, "tracks")
        .into_iter()
        .enumerate()
        .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
        .collect();
    super::mapping::append_album_track_pages(client, lang, album, &mut tracks).await?;
    for t in &mut tracks {
        if t.album_id.is_empty() {
            t.album_id = id.to_owned();
        }
        if t.artist_id.is_empty() && !album_artist_id.is_empty() {
            t.artist_id = album_artist_id.clone();
        }
        if !t.is_popular
            && let Some(&pop) = popularity_by_id.get(t.id.as_str())
        {
            t.is_popular = pop >= 0.75;
        }
    }

    let mut shelves = Vec::new();
    for (view_key, title) in [
        ("appears-on", "Featured On"),
        ("more-by-artist", "More By Artist"),
        ("related-videos", "Music Videos"),
        ("you-might-also-like", "You Might Also Like"),
        ("other-versions", "Other Versions"),
        ("audio-extras", "Audio Extras"),
        ("video-extras", "Video Extras"),
    ] {
        let items = view_lockups(&mapper, album, view_key);
        if !items.is_empty() {
            shelves.push(ShelfSection {
                id: format!("album-{view_key}"),
                title: title.into(),
                kind: "lockup".into(),
                items,
                tracks: Vec::new(),
                ..Default::default()
            });
        }
    }

    let (bg_color, is_dark_ambient) = bg_color_and_dark(album);

    let video_url = editorial_video_from_value(album, &["motionDetailSquare"]).unwrap_or_default();
    let video_url_mobile =
        editorial_video_from_value(album, &["motionDetailTall", "motionDetailSquare"])
            .unwrap_or_default();

    let mut page = PageData {
        title: attr_str(album, "name"),
        subtitle: attr_str(album, "artistName"),
        artist_id: album_artist_id,
        artists: album_artists,
        artwork_url: detail_static_artwork(album, 600),
        video_url,
        video_url_mobile,
        bg_color,
        is_dark_ambient,
        editorial_notes: album
            .pointer("/attributes/editorialNotes/standard")
            .or_else(|| album.pointer("/attributes/editorialNotes/short"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        genre: album
            .pointer("/attributes/genreNames/0")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        release_date: attr_str(album, "releaseDate"),
        audio_traits: audio_traits_from_album_or_tracks(album, &mapper.related(album, "tracks")),
        copyright: attr_str(album, "copyright"),
        resource_id: id.to_owned(),
        resource_kind: "albums".into(),
        share_url: attr_str(album, "url"),
        shelves,
        tracks,
        ..Default::default()
    };
    hydrate_artist_credits_names(client, sf, lang, &mut page.artists).await;
    hydrate_tracks_artists(client, sf, lang, &mut page.tracks).await;
    hydrate_catalog_detail_user_states(client, sf, lang, "albums", id, &mut page).await;
    Ok(page)
}

pub async fn fetch_playlist(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include", "curator,tracks")
        .param("include[songs]", "artists")
        .param("include[music-videos]", "artists")
        .param("extend[songs]", "artistUrl")
        .param("extend[music-videos]", "artistUrl")
        .param("omit[resource]", "autos")
        .param("limit[collaborators]", "100")
        .param(
            "fields[collaborators]",
            "name,handle,artwork,socialProfileUrl,role",
        )
        .param("associate[playlists:tracks]", "collaborators,reactions")
        .add_to_set("with", &["lightProfiles"])
        .add_to_set("views", &["more-by-curator", "featured-artists"])
        .param("limit[view.more-by-curator]", "15")
        .param("limit[view.featured-artists]", "15")
        .add_to_set(
            "extend",
            &[
                "editorialArtwork",
                "editorialVideo",
                "extendedAssetUrls",
                "followState",
            ],
        )
        .param("relate[playlists]", "tracks");

    let body = client
        .get_json(&format!("/v1/catalog/{sf}/playlists/{id}"), &q)
        .await?;

    let mapper = ResourceMapper::from_response(&body);
    let playlist = super::mapping::primary_resource(
        &body,
        &mapper,
        format!("/v1/catalog/{sf}/playlists/{id}"),
    )?;

    let mut tracks: Vec<TrackItem> = mapper
        .related(playlist, "tracks")
        .into_iter()
        .enumerate()
        .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
        .collect();

    let mut next_tracks_href = playlist
        .pointer("/relationships/tracks/next")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned);
    for _ in 0..30 {
        let Some(href) = next_tracks_href.take() else {
            break;
        };
        let Ok(next_body) = crate::extended_endpoints::fetch_next_cursor(
            client,
            crate::client::AmpHost::Default,
            &href,
            lang,
        )
        .await
        else {
            break;
        };
        let next_mapper = ResourceMapper::from_response(&next_body);
        if let Some(arr) = next_body.get("data").and_then(Value::as_array) {
            for item in arr {
                let resolved = resolve_or_inline(&next_mapper, item);
                let num = (tracks.len() + 1) as u32;
                tracks.push(track_with_catalog_fallback(&next_mapper, resolved, num));
            }
        }
        next_tracks_href = next_body
            .get("next")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(str::to_owned);
    }

    let mut shelves = Vec::new();
    let featured_artists = view_lockups(&mapper, playlist, "featured-artists");
    if !featured_artists.is_empty() {
        shelves.push(ShelfSection {
            id: "playlist-featured-artists".into(),
            title: "Featured Artists".into(),
            kind: "lockup".into(),
            items: featured_artists,
            tracks: Vec::new(),
            ..Default::default()
        });
    }
    let more_by_curator = view_lockups(&mapper, playlist, "more-by-curator");
    if !more_by_curator.is_empty() {
        let curator_name = attr_str(playlist, "curatorName");
        let title = if curator_name.is_empty() {
            "More by Curator".into()
        } else {
            format!("More by {curator_name}")
        };
        shelves.push(ShelfSection {
            id: "playlist-more-by-curator".into(),
            title,
            kind: "lockup".into(),
            items: more_by_curator,
            tracks: Vec::new(),
            ..Default::default()
        });
    }

    let (bg_color, is_dark_ambient) = bg_color_and_dark(playlist);

    let video_url =
        editorial_video_from_value(playlist, &["motionDetailSquare"]).unwrap_or_default();
    let video_url_mobile =
        editorial_video_from_value(playlist, &["motionDetailTall", "motionDetailSquare"])
            .unwrap_or_default();

    let mut page = PageData {
        title: attr_str(playlist, "name"),
        subtitle: attr_str(playlist, "curatorName"),
        artwork_url: detail_static_artwork(playlist, 600),
        video_url,
        video_url_mobile,
        bg_color,
        is_dark_ambient,
        editorial_notes: playlist
            .pointer("/attributes/description/standard")
            .or_else(|| playlist.pointer("/attributes/description/short"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        release_date: attr_str(playlist, "lastModifiedDate"),
        resource_id: id.to_owned(),
        resource_kind: "playlists".into(),
        share_url: attr_str(playlist, "url"),
        shelves,
        tracks,
        ..Default::default()
    };
    hydrate_tracks_artists(client, sf, lang, &mut page.tracks).await;
    hydrate_catalog_detail_user_states(client, sf, lang, "playlists", id, &mut page).await;
    Ok(page)
}

pub async fn fetch_artist(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include", "albums,songs,playlists,music-videos")
        .param("include[songs]", "artists")
        .param("include[music-videos]", "artists")
        .param("extend[songs]", "artistUrl")
        .param("extend[music-videos]", "artistUrl")
        .param(
            "views",
            [
                "featured-release",
                "latest-release",
                "top-songs",
                "full-albums",
                "singles",
                "live-albums",
                "playlists",
                "music-videos",
                "similar-artists",
                "all-upcoming-concerts",
            ]
            .join(","),
        )
        .param("include[concerts]", "venues")
        .add_to_set(
            "extend",
            &[
                "editorialArtwork",
                "editorialVideo",
                "hero",
                "artistBio",
                "keyColor",
            ],
        )
        .param("omit[resource]", "autos");

    let body = client
        .get_json(&format!("/v1/catalog/{sf}/artists/{id}"), &q)
        .await?;

    let mut page = parse_artist_response(&body, id)?;
    for shelf in &mut page.shelves {
        if !shelf.tracks.is_empty() {
            hydrate_tracks_artists(client, sf, lang, &mut shelf.tracks).await;
        }
    }
    hydrate_catalog_detail_user_states(client, sf, lang, "artists", id, &mut page).await;
    Ok(page)
}

pub(super) fn parse_artist_response(body: &Value, id: &str) -> Result<PageData, ApiError> {
    let mapper = ResourceMapper::from_response(body);
    let artist =
        super::mapping::primary_resource(body, &mapper, format!("/v1/catalog/artists/{id}"))?;

    let mut shelves = Vec::new();

    let artist_name = attr_str(artist, "name");
    let map_release_items = |vals: Vec<&Value>| -> Vec<LockupItem> {
        vals.into_iter()
            .map(|v| {
                let mut item = lockup_from_value(v);
                let rel_date = attr_str(v, "releaseDate");
                let track_count = v
                    .pointer("/attributes/trackCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                if !rel_date.is_empty() {
                    item.eyebrow = rel_date;
                }
                if track_count > 0 {
                    item.description = if track_count == 1 {
                        "1 song".into()
                    } else {
                        format!("{track_count} songs")
                    };
                }
                item
            })
            .collect()
    };

    let latest_vals = view_values(&mapper, artist, "latest-release");
    let featured_vals = view_values(&mapper, artist, "featured-release");
    let (latest_title, latest_items) = if !featured_vals.is_empty() {
        let ttl = artist
            .pointer("/views/featured-release/attributes/title")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && *s != "Featured Release")
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("Pinned by {artist_name}"));
        (ttl, map_release_items(featured_vals))
    } else {
        ("Latest Release".to_owned(), map_release_items(latest_vals))
    };
    if !latest_items.is_empty() {
        shelves.push(ShelfSection {
            id: "artist-latest-release".into(),
            title: latest_title,
            kind: "latest_release".into(),
            items: latest_items,
            tracks: Vec::new(),
            ..Default::default()
        });
    }

    let songs: Vec<TrackItem> = view_values(&mapper, artist, "top-songs")
        .into_iter()
        .take(12)
        .enumerate()
        .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
        .collect();
    if !songs.is_empty() {
        shelves.push(ShelfSection {
            id: "artist-top-songs".into(),
            title: "Top Songs".into(),
            kind: "song_grid".into(),
            items: Vec::new(),
            tracks: songs,
            see_all_route: format!("/artist/{id}/see-all/top-songs"),
            ..Default::default()
        });
    }

    for (view_key, title, wide) in [
        ("full-albums", "Albums", false),
        ("singles", "Singles & EPs", false),
        ("live-albums", "Live Albums", false),
        ("compilation-albums", "Compilations", false),
        ("appears-on-albums", "Appears On", false),
        ("music-videos", "Music Videos", true),
        ("playlists", "Artist Playlists", false),
        ("similar-artists", "Similar Artists", false),
    ] {
        let mut items = view_lockups(&mapper, artist, view_key);
        if wide {
            for it in &mut items {
                it.aspect_ratio = "wide".into();
            }
        }
        if !items.is_empty() {
            shelves.push(ShelfSection {
                id: format!("artist-{view_key}"),
                title: title.into(),
                kind: "lockup".into(),
                items,
                tracks: Vec::new(),
                see_all_route: format!("/artist/{id}/see-all/{view_key}"),
                ..Default::default()
            });
        }
        if view_key == "music-videos" {
            let upcoming_concerts: Vec<LockupItem> =
                concert_view_resources(&mapper, artist, "all-upcoming-concerts")
                    .into_iter()
                    .map(|c| concert_lockup_from_value(c, &mapper))
                    .filter(|l| !l.title.is_empty())
                    .take(8)
                    .collect();
            if !upcoming_concerts.is_empty() {
                shelves.push(ShelfSection {
                    id: "artist-upcoming-concerts".into(),
                    title: "All Upcoming Concerts".into(),
                    kind: "concert_list".into(),
                    see_all_route: format!("/concerts/artist/{id}"),
                    items: upcoming_concerts,
                    ..Default::default()
                });
            }
        }
    }

    let centered_fullscreen_art = artist
        .pointer("/attributes/editorialArtwork/centeredFullscreenBackground/url")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|raw| {
            format_artwork_url_js(
                raw,
                2400,
                933,
                Some("sr"),
                Some(60),
                ArtworkFormat::Webp,
                1.0,
            )
        });

    let identity_hero_art = artist
        .pointer("/attributes/hero/0/content/0/artwork")
        .and_then(|art| {
            let raw = art
                .get("url")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())?;
            let has_vf = art
                .get("recommendedCropCodes")
                .and_then(Value::as_array)
                .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some("vf")));
            if !has_vf {
                return None;
            }
            Some(format_artwork_url_js(
                raw,
                2400,
                933,
                Some("vf"),
                Some(60),
                ArtworkFormat::Webp,
                1.0,
            ))
        });

    let wide_video_preview_art = [
        ("motionArtistFullscreen16x9", "sr"),
        ("motionArtistWide16x9", "sr"),
        ("motionArtistSingular16x9", "cc"),
    ]
    .into_iter()
    .find_map(|(key, crop)| {
        artist
            .pointer(&format!(
                "/attributes/editorialVideo/{key}/previewFrame/url"
            ))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|raw| {
                format_artwork_url_js(
                    raw,
                    2400,
                    933,
                    Some(crop),
                    Some(60),
                    ArtworkFormat::Webp,
                    1.0,
                )
            })
    });

    let hero_artwork_url = centered_fullscreen_art
        .or(identity_hero_art)
        .or(wide_video_preview_art)
        .unwrap_or_default();

    let artist_portrait_url = artist
        .pointer("/attributes/editorialArtwork/vipSquare/url")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|raw| format_artwork_url(raw, 380, 380, Some("sr"), None, ArtworkFormat::Webp, 2.0))
        .or_else(|| {
            artist
                .pointer("/attributes/hero/0/content/0/artwork/url")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(|raw| {
                    format_artwork_url(raw, 380, 380, Some("sr"), None, ArtworkFormat::Webp, 2.0)
                })
        })
        .or_else(|| {
            artist
                .pointer("/attributes/artwork/url")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(|raw| {
                    format_artwork_url(raw, 380, 380, Some("ac"), None, ArtworkFormat::Webp, 2.0)
                })
        })
        .unwrap_or_default();

    let key_color = artist
        .pointer("/attributes/keyColor")
        .and_then(Value::as_str)
        .map(|s| s.trim_start_matches('#'))
        .filter(|s| s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|s| format!("#{s}"))
        .unwrap_or_default();

    let logo_artwork_url = artist
        .pointer("/attributes/editorialArtwork/musicContentColorLogoTrimmed")
        .and_then(|logo| {
            let raw = logo
                .get("url")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())?;
            let w = logo.get("width").and_then(Value::as_u64).unwrap_or(800) as f64;
            let h = logo
                .get("height")
                .and_then(Value::as_u64)
                .unwrap_or(266)
                .max(1) as f64;
            let out_w = ((94.0 * (w / h)).round() as u32).clamp(120, 640);
            Some(format_artwork_url(
                raw,
                out_w,
                94,
                Some("bb"),
                None,
                ArtworkFormat::Webp,
                2.0,
            ))
        })
        .unwrap_or_default();

    let (mut bg_color, mut is_dark_ambient) = artist_hero_bg_color_and_dark(artist);
    let video_url = editorial_video_from_value(
        artist,
        &[
            "motionArtistFullscreen16x9",
            "motionArtistWide16x9",
            "motionArtistSingular16x9",
        ],
    )
    .unwrap_or_default();
    if !hero_artwork_url.is_empty() || !video_url.is_empty() {
        if bg_color.is_empty() {
            bg_color = "#1f1f1f".into();
        }
        is_dark_ambient = true;
    }

    let page = PageData {
        title: artist_name,
        subtitle: artist
            .pointer("/attributes/genreNames/0")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        artwork_url: artist_portrait_url,
        hero_artwork_url,
        logo_artwork_url,
        video_url,
        video_url_mobile: editorial_video_from_value(
            artist,
            &[
                "motionArtistSquare1x1",
                "motionArtistFullscreen16x9",
                "motionArtistWide16x9",
            ],
        )
        .unwrap_or_default(),
        bg_color,
        key_color,
        is_dark_ambient,
        editorial_notes: attr_str(artist, "plainEditorialNotes"),
        resource_id: id.to_owned(),
        resource_kind: "artists".into(),
        share_url: attr_str(artist, "url"),
        shelves,
        ..Default::default()
    };
    Ok(page)
}

pub async fn fetch_music_video(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include", "artists,albums")
        .param("fields[artists]", "name,url")
        .param("views", "more-by-artist,more-in-genre")
        .param("extend", "editorialNotes");
    let body = match client
        .get_json(&format!("/v1/catalog/{sf}/music-videos/{id}"), &q)
        .await
    {
        Ok(b) => b,
        Err(ApiError::BadStatus { status: 404, .. }) => {
            let uq = AmpQuery::new(lang)
                .param("include", "artists,albums")
                .param("fields[artists]", "name,url")
                .add_to_set("extend", &["editorialNotes", "editorialArtwork"]);
            match client
                .get_json(&format!("/v1/catalog/{sf}/uploaded-videos/{id}"), &uq)
                .await
            {
                Ok(b) => b,
                Err(_) => {
                    client
                        .get_json(&format!("/v1/catalog/{sf}/uploaded-audios/{id}"), &uq)
                        .await?
                }
            }
        }
        Err(e) => return Err(e),
    };
    let mapper = ResourceMapper::from_response(&body);
    let mv = super::mapping::primary_resource(
        &body,
        &mapper,
        format!("/v1/catalog/{sf}/music-videos/{id}"),
    )?;

    let (bg_color, is_dark_ambient) = bg_color_and_dark(mv);
    let mv_artists = extract_resource_artists(mv, &mapper);
    let mv_artist_id = mv
        .pointer("/relationships/artists/data/0/id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| {
            mapper
                .related(mv, "artists")
                .first()
                .and_then(|a| a.get("id").and_then(Value::as_str))
                .map(ToOwned::to_owned)
        })
        .or_else(|| mv_artists.first().map(|a| a.id.clone()))
        .unwrap_or_default();
    let mut track = track_with_catalog_fallback(&mapper, mv, 1);
    if track.artist_id.is_empty() && !mv_artist_id.is_empty() {
        track.artist_id = mv_artist_id.clone();
    }
    let mut shelves = Vec::new();
    for (view_key, fallback_title) in [
        ("more-by-artist", "More by Artist"),
        ("more-in-genre", "You Might Also Like"),
    ] {
        let mut items = view_lockups(&mapper, mv, view_key);
        for it in &mut items {
            if it.kind == "music-videos" || it.kind == "uploaded-videos" {
                it.aspect_ratio = "wide".into();
            }
        }
        if !items.is_empty() {
            let title = mv
                .pointer(&format!("/views/{view_key}/attributes/title"))
                .and_then(Value::as_str)
                .unwrap_or(fallback_title)
                .to_owned();
            shelves.push(ShelfSection {
                id: format!("mv-{view_key}"),
                title,
                kind: "lockup".into(),
                items,
                ..Default::default()
            });
        }
    }

    let raw_art = mv
        .pointer("/attributes/artwork/url")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            mv.pointer("/attributes/editorialArtwork/superHeroWide/url")
                .or_else(|| mv.pointer("/attributes/editorialArtwork/subscriptionHero/url"))
                .or_else(|| mv.pointer("/attributes/editorialArtwork/staticDetailSquare/url"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("");
    let artwork_url = format_artwork_url(
        raw_art,
        640,
        360,
        Some("cc"),
        None,
        ArtworkFormat::Jpeg,
        2.0,
    );
    let resource_kind = mv
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("music-videos")
        .to_owned();
    let mut page = PageData {
        title: attr_str(mv, "name"),
        subtitle: {
            let a = attr_str(mv, "artistName");
            if !a.is_empty() {
                a
            } else {
                mv.pointer("/attributes/editorialNotes/tagline")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            }
        },
        artist_id: mv_artist_id,
        artists: mv_artists,
        artwork_url,
        bg_color,
        is_dark_ambient,
        editorial_notes: mv
            .pointer("/attributes/editorialNotes/standard")
            .or_else(|| mv.pointer("/attributes/editorialNotes/short"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        genre: mv
            .pointer("/attributes/genreNames/0")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        release_date: attr_str(mv, "releaseDate"),
        resource_id: id.to_owned(),
        resource_kind: resource_kind.clone(),
        share_url: attr_str(mv, "url"),
        tracks: vec![track],
        shelves,
        ..Default::default()
    };
    if resource_kind == "music-videos" {
        hydrate_catalog_detail_user_states(client, sf, lang, "music-videos", id, &mut page).await;
    }
    Ok(page)
}

pub async fn fetch_container_tracks(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    kind: &str,
    id: &str,
) -> Result<Vec<TrackItem>, ApiError> {
    match kind {
        "albums" => Ok(fetch_album(client, sf, lang, id).await?.tracks),
        "playlists" => Ok(fetch_playlist(client, sf, lang, id).await?.tracks),
        "artists" => {
            let artist = fetch_artist(client, sf, lang, id).await?;
            Ok(artist
                .shelves
                .into_iter()
                .find(|s| !s.tracks.is_empty())
                .map(|s| s.tracks)
                .unwrap_or_default())
        }
        "library-albums" => Ok(
            fetch_library_album_detail_for_storefront(client, sf, lang, id)
                .await?
                .tracks,
        ),
        "library-playlists" => Ok(fetch_library_playlist_detail_for_storefront(
            client, sf, lang, id,
        )
        .await?
        .tracks),
        "library-artists" => {
            let artist_page = fetch_library_artist_detail(client, lang, id).await?;
            let album_ids: Vec<String> = artist_page
                .shelves
                .into_iter()
                .flat_map(|s| s.items.into_iter())
                .filter(|it| it.kind == "library-albums" && !it.id.is_empty())
                .map(|it| it.id)
                .take(4)
                .collect();
            let mut combined = Vec::new();
            for aid in album_ids {
                if let Ok(alb) =
                    fetch_library_album_detail_for_storefront(client, sf, lang, &aid).await
                {
                    combined.extend(alb.tracks);
                }
            }
            Ok(combined)
        }
        "library-music-videos" => {
            let q = AmpQuery::new(lang)
                .param("include", "catalog,artists,albums")
                .param("include[music-videos]", "artists,albums")
                .param("fields[artists]", "name,url");
            let body = client
                .get_json(&format!("/v1/me/library/music-videos/{id}"), &q)
                .await?;
            let mapper = ResourceMapper::from_response(&body);
            let tracks = extract_data_identifiers(&body)
                .into_iter()
                .filter_map(|ident| mapper.resource(&ident.id, &ident.resource_type))
                .enumerate()
                .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
                .collect();
            Ok(tracks)
        }
        "songs" => {
            let q = AmpQuery::new(lang)
                .param("include", "albums,artists")
                .param("fields[artists]", "name,url");
            let body = client
                .get_json(&format!("/v1/catalog/{sf}/songs/{id}"), &q)
                .await?;
            let mapper = ResourceMapper::from_response(&body);
            let tracks = extract_data_identifiers(&body)
                .into_iter()
                .filter_map(|ident| mapper.resource(&ident.id, &ident.resource_type))
                .enumerate()
                .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
                .collect();
            Ok(tracks)
        }
        "music-videos" => {
            let q = AmpQuery::new(lang)
                .param("include", "artists,albums")
                .param("fields[artists]", "name,url");
            let body = match client
                .get_json(&format!("/v1/catalog/{sf}/music-videos/{id}"), &q)
                .await
            {
                Ok(b) => b,
                Err(ApiError::BadStatus { status: 404, .. }) => {
                    client
                        .get_json(&format!("/v1/catalog/{sf}/uploaded-videos/{id}"), &q)
                        .await?
                }
                Err(e) => return Err(e),
            };
            let mapper = ResourceMapper::from_response(&body);
            let tracks = extract_data_identifiers(&body)
                .into_iter()
                .filter_map(|ident| mapper.resource(&ident.id, &ident.resource_type))
                .enumerate()
                .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
                .collect();
            Ok(tracks)
        }
        "uploaded-videos" => {
            let q = AmpQuery::new(lang)
                .param("include", "artists,albums")
                .param("fields[artists]", "name,url");
            let body = match client
                .get_json(&format!("/v1/catalog/{sf}/uploaded-videos/{id}"), &q)
                .await
            {
                Ok(b) => b,
                Err(ApiError::BadStatus { status: 404, .. }) => {
                    client
                        .get_json(&format!("/v1/catalog/{sf}/music-videos/{id}"), &q)
                        .await?
                }
                Err(e) => return Err(e),
            };
            let mapper = ResourceMapper::from_response(&body);
            let tracks = extract_data_identifiers(&body)
                .into_iter()
                .filter_map(|ident| mapper.resource(&ident.id, &ident.resource_type))
                .enumerate()
                .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
                .collect();
            Ok(tracks)
        }
        "uploaded-audios" => {
            let q = AmpQuery::new(lang)
                .param("include", "artists,albums")
                .param("fields[artists]", "name,url");
            let body = client
                .get_json(&format!("/v1/catalog/{sf}/uploaded-audios/{id}"), &q)
                .await?;
            let mapper = ResourceMapper::from_response(&body);
            let tracks = extract_data_identifiers(&body)
                .into_iter()
                .filter_map(|ident| mapper.resource(&ident.id, &ident.resource_type))
                .enumerate()
                .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
                .collect();
            Ok(tracks)
        }
        "library-songs" => {
            let q = AmpQuery::new(lang)
                .param("include", "catalog,albums,artists")
                .param("include[songs]", "artists,albums")
                .param("fields[artists]", "name,url");
            let body = client
                .get_json(&format!("/v1/me/library/songs/{id}"), &q)
                .await?;
            let mapper = ResourceMapper::from_response(&body);
            let tracks = extract_data_identifiers(&body)
                .into_iter()
                .filter_map(|ident| mapper.resource(&ident.id, &ident.resource_type))
                .enumerate()
                .map(|(i, v)| track_with_catalog_fallback(&mapper, v, (i + 1) as u32))
                .collect();
            Ok(tracks)
        }
        "stations" => {
            let station_meta = client
                .get_json(
                    &format!("/v1/catalog/{sf}/stations/{id}"),
                    &AmpQuery::new(lang).param("include", "radio-show"),
                )
                .await
                .ok();
            let station_node = station_meta.as_ref().and_then(|b| {
                let m = ResourceMapper::from_response(b);
                extract_data_identifiers(b)
                    .first()
                    .and_then(|d| m.resource(&d.id, &d.resource_type))
                    .or_else(|| b.pointer("/data/0"))
                    .cloned()
            });
            let is_live = station_node
                .as_ref()
                .and_then(|s| s.pointer("/attributes/isLive"))
                .and_then(Value::as_bool)
                .unwrap_or(false);

            if !is_live
                && client.has_user_token().await
                && let Ok(tracks) = fetch_station_next_tracks(client, lang, id).await
                && !tracks.is_empty()
            {
                return Ok(tracks);
            }

            let title = station_node
                .as_ref()
                .map(|s| attr_str(s, "name"))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Apple Music Radio".into());
            let artist_name = station_node
                .as_ref()
                .and_then(|s| s.pointer("/attributes/editorialNotes/tagline"))
                .and_then(Value::as_str)
                .unwrap_or(if is_live {
                    "Live Radio"
                } else {
                    "Apple Music Radio"
                })
                .to_owned();
            let artwork_url = station_node
                .as_ref()
                .map(|s| artwork_from_value(s, 300))
                .unwrap_or_default();
            Ok(vec![TrackItem {
                id: id.to_owned(),
                kind: "stations".into(),
                title,
                artist_name,
                album_name: if is_live {
                    "Live Radio".into()
                } else {
                    "Apple Music Radio".into()
                },
                artwork_url,
                ..Default::default()
            }])
        }
        "station-events" => {
            let q = AmpQuery::new(lang).param("include", "station");
            if let Ok(body) = client
                .get_json(&format!("/v1/catalog/{sf}/station-events/{id}"), &q)
                .await
            {
                let mapper = ResourceMapper::from_response(&body);
                let ev = extract_data_identifiers(&body)
                    .first()
                    .and_then(|d| mapper.resource(&d.id, &d.resource_type))
                    .or_else(|| body.pointer("/data/0"));
                if let Some(sid) = ev
                    .and_then(|e| e.pointer("/relationships/station/data/0/id"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    return Box::pin(fetch_container_tracks(client, sf, lang, "stations", sid))
                        .await;
                }
            }
            Ok(Vec::new())
        }
        "apple-curators" | "curators" => {
            let page = super::browse::fetch_curator(client, sf, lang, id).await?;
            for shelf in page.shelves {
                if !shelf.tracks.is_empty() {
                    return Ok(shelf.tracks);
                }
                for item in shelf.items {
                    if matches!(
                        item.kind.as_str(),
                        "stations" | "playlists" | "albums" | "uploaded-videos" | "uploaded-audios"
                    ) && !item.id.is_empty()
                        && let Ok(tracks) = Box::pin(fetch_container_tracks(
                            client, sf, lang, &item.kind, &item.id,
                        ))
                        .await
                        && !tracks.is_empty()
                    {
                        return Ok(tracks);
                    }
                }
            }
            Ok(Vec::new())
        }
        _ => Ok(Vec::new()),
    }
}

pub async fn create_continuous_station(
    client: &AmpClient,
    lang: &str,
    seed_items: &[(String, String, Option<String>)],
) -> Result<(Option<String>, Vec<TrackItem>), ApiError> {
    let data: Vec<Value> = seed_items
        .iter()
        .map(|(id, kind, container_id)| {
            let item_type = match kind.as_str() {
                "library-artists" | "library-artist" => "library-artists",
                "artists" | "artist" => "artists",
                k if k.starts_with("library-") => "library-songs",
                _ => "songs",
            };
            let mut obj = serde_json::json!({
                "id": id,
                "type": item_type,
            });
            if let Some(cid) = container_id.as_deref().filter(|c| !c.is_empty()) {
                obj["meta"] = serde_json::json!({ "container": { "id": cid } });
            }
            obj
        })
        .collect();

    let q = AmpQuery::new(lang)
        .param("limit[results:tracks]", "10")
        .param("with", "tracks");
    let body = client
        .post_json(
            "/v1/me/stations/continuous",
            &q,
            Some(serde_json::json!({ "data": data })),
        )
        .await?;

    let station_id = body
        .pointer("/results/station/id")
        .or_else(|| body.pointer("/results/station/data/0/id"))
        .or_else(|| body.pointer("/data/0/id"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let tracks = parse_station_tracks(&body);
    Ok((station_id, tracks))
}

pub async fn fetch_station_next_tracks(
    client: &AmpClient,
    lang: &str,
    station_id: &str,
) -> Result<Vec<TrackItem>, ApiError> {
    let q = AmpQuery::new(lang).param("limit", "10");
    let body = client
        .post_json(
            &format!("/v1/me/stations/next-tracks/{station_id}"),
            &q,
            None,
        )
        .await?;
    Ok(parse_station_tracks(&body))
}

pub async fn fetch_track_editorial_video(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    track_id: &str,
    album_id: &str,
    kind: &str,
) -> String {
    let keys = &[
        "motionDetailSquare",
        "motionDetailTall",
        "motionSquareVideo1x1",
    ];
    if !album_id.is_empty() && !album_id.starts_with("l.") {
        let q = AmpQuery::new(lang).add_to_set("extend", &["editorialVideo"]);
        if let Ok(body) = client
            .get_json(&format!("/v1/catalog/{sf}/albums/{album_id}"), &q)
            .await
        {
            let mapper = ResourceMapper::from_response(&body);
            if let Some(alb) = extract_data_identifiers(&body)
                .first()
                .and_then(|d| mapper.resource(&d.id, &d.resource_type))
                .or_else(|| body.pointer("/data/0"))
                && let Some(v) = editorial_video_from_value(alb, keys)
            {
                return v;
            }
        }
    }
    if album_id.starts_with("l.") {
        let q = AmpQuery::new(lang)
            .param("include", "catalog")
            .add_to_set("extend[albums]", &["editorialVideo"]);
        if let Ok(body) = client
            .get_json(&format!("/v1/me/library/albums/{album_id}"), &q)
            .await
        {
            let mapper = ResourceMapper::from_response(&body);
            for alb in mapper.resources_for_type("albums") {
                if let Some(v) = editorial_video_from_value(alb, keys) {
                    return v;
                }
            }
        }
    }
    if !track_id.is_empty() && kind != "stations" {
        let (path, q) = if track_id.starts_with("i.") || kind == "library-songs" {
            (
                format!("/v1/me/library/songs/{track_id}"),
                AmpQuery::new(lang)
                    .param("include", "catalog,albums")
                    .param("include[songs]", "albums")
                    .add_to_set("extend[albums]", &["editorialVideo"]),
            )
        } else {
            (
                format!("/v1/catalog/{sf}/songs/{track_id}"),
                AmpQuery::new(lang)
                    .param("include", "albums")
                    .add_to_set("extend[albums]", &["editorialVideo"]),
            )
        };
        if let Ok(body) = client.get_json(&path, &q).await {
            let mapper = ResourceMapper::from_response(&body);
            for alb in mapper.resources_for_type("albums") {
                if let Some(v) = editorial_video_from_value(alb, keys) {
                    return v;
                }
            }
        }
    }
    String::new()
}

fn parse_station_tracks(body: &Value) -> Vec<TrackItem> {
    let mapper = ResourceMapper::from_response(body);
    let mut idents = Vec::new();
    let track_arr = body
        .pointer("/results/tracks/data")
        .or_else(|| body.pointer("/results/tracks"))
        .or_else(|| body.pointer("/data/0/relationships/tracks/data"))
        .and_then(Value::as_array);
    if let Some(arr) = track_arr {
        for item in arr {
            if let (Some(id), Some(t)) = (
                item.get("id").and_then(Value::as_str),
                item.get("type").and_then(Value::as_str),
            ) {
                idents.push((id.to_owned(), t.to_owned()));
            }
        }
    }
    if idents.is_empty() {
        for ident in extract_data_identifiers(body) {
            idents.push((ident.id, ident.resource_type));
        }
    }
    let mut out = Vec::new();
    for (idx, (id, t)) in idents.into_iter().enumerate() {
        if let Some(res) = mapper.resource(&id, &t) {
            let mut tr = track_with_catalog_fallback(&mapper, res, (idx + 1) as u32);
            if !tr.title.is_empty() {
                if tr.artwork_url.is_empty() {
                    tr.artwork_url = artwork_from_value(res, 300);
                }
                out.push(tr);
            }
        }
    }
    out
}

pub async fn fetch_song_to_album_page(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    song_id: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang).param("limit", "1");
    if let Ok(body) = client
        .get_json(&format!("/v1/catalog/{sf}/songs/{song_id}/albums"), &q)
        .await
        && let Some(album_id) = body
            .pointer("/data/0/id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    {
        return fetch_album(client, sf, lang, album_id).await;
    }
    let tracks = fetch_container_tracks(client, sf, lang, "songs", song_id).await?;
    let title = tracks
        .first()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "Song".into());
    Ok(PageData {
        title,
        tracks,
        resource_id: song_id.to_owned(),
        resource_kind: "songs".into(),
        ..Default::default()
    })
}

pub async fn fetch_song_credits(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    let is_lib = id.starts_with("i.");
    let path = if is_lib {
        format!("/v1/me/library/songs/{id}")
    } else {
        format!("/v1/catalog/{sf}/songs/{id}")
    };
    let mut q = AmpQuery::new(lang);
    if is_lib {
        q = q
            .param("include", "catalog,artists,albums")
            .param("include[songs]", "artists,albums");
    } else {
        q = q
            .param("include", "albums,artists,credits,lyrics,music-videos")
            .param("fields[albums]", "artistName,artistUrl,artwork,name,url")
            .add_to_set(
                "extend",
                &["editorialArtwork", "audioTraits", "lyricsExcerpt", "offers"],
            );
    }
    let body = client.get_json(&path, &q).await?;
    let mapper = ResourceMapper::from_response(&body);
    let song = super::mapping::primary_resource(&body, &mapper, path.clone())?;

    let cat_song = if is_lib {
        mapper.related(song, "catalog").into_iter().next()
    } else {
        None
    };
    let src = cat_song.unwrap_or(song);

    let title = attr_str(src, "name");
    let artist_name = attr_str(src, "artistName");
    let album_name = attr_str(src, "albumName");
    let composer = attr_str(src, "composerName");
    let isrc = attr_str(src, "isrc");
    let release_date = attr_str(src, "releaseDate");
    let genre = src
        .pointer("/attributes/genreNames/0")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let traits: Vec<String> = src
        .pointer("/attributes/audioTraits")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|t| match t {
                    "lossless" => "Lossless",
                    "hi-res-lossless" => "Hi-Res Lossless",
                    "atmos" => "Dolby Atmos",
                    "spatial" => "Spatial Audio",
                    "lossy-stereo" => "AAC",
                    other => other,
                })
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let mut lines = Vec::new();
    let mut shelves = Vec::new();
    let mut credit_category_shelves = Vec::new();
    let mut has_performing_artists_cat = false;

    for (cat_idx, credit) in mapper.related(src, "credits").into_iter().enumerate() {
        let credit_artists = mapper.related(credit, "credit-artists");
        if !credit_artists.is_empty() {
            let raw_title = attr_str(credit, "title");
            let cat_title = if raw_title.is_empty() {
                "Credits".to_owned()
            } else {
                raw_title
                    .split_whitespace()
                    .map(|w| {
                        let mut ch = w.chars();
                        match ch.next() {
                            Some(first) => {
                                format!("{}{}", first.to_uppercase(), ch.as_str().to_lowercase())
                            }
                            None => String::new(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let cat_kind = attr_str(credit, "kind");
            if cat_title.eq_ignore_ascii_case("Performing Artists") {
                has_performing_artists_cat = true;
            }
            let mut cat_items = Vec::new();
            let mut summary = Vec::new();
            for ca in credit_artists {
                let name = attr_str(ca, "name");
                if name.is_empty() {
                    continue;
                }
                let roles = ca
                    .pointer("/attributes/roleNames")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                let linked_artist_id = ca
                    .pointer("/relationships/artists/data/0/id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let route_path = if !linked_artist_id.is_empty() {
                    format!("/artist/{linked_artist_id}")
                } else {
                    String::new()
                };
                summary.push(if roles.is_empty() {
                    name.clone()
                } else {
                    format!("{name} ({roles})")
                });
                cat_items.push(LockupItem {
                    id: ca
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                    kind: "credit-artists".into(),
                    title: name,
                    subtitle: roles,
                    artwork_url: artwork_from_value(ca, 160),
                    route_path,
                    aspect_ratio: "square".into(),
                    ..Default::default()
                });
            }
            if !cat_items.is_empty() {
                lines.push(format!("{cat_title}\n{}", summary.join("\n")));
                credit_category_shelves.push(ShelfSection {
                    id: format!("credits-cat-{cat_kind}-{cat_idx}"),
                    title: cat_title,
                    kind: "credit_category".into(),
                    items: cat_items,
                    ..Default::default()
                });
            }
            continue;
        }

        let name = attr_str(credit, "name");
        let name = if name.is_empty() {
            attr_str(credit, "artistName")
        } else {
            name
        };
        if name.is_empty() {
            continue;
        }
        let roles = credit
            .pointer("/attributes/roleNames")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| attr_str(credit, "role"));
        let header = if roles.is_empty() {
            "Credits".to_owned()
        } else {
            roles
        };
        lines.push(format!("{header}\n{name}"));
    }

    if !has_performing_artists_cat && !artist_name.is_empty() {
        lines.insert(0, format!("Performing Artists\n{artist_name}"));
    }
    if credit_category_shelves.is_empty() && !composer.is_empty() {
        lines.push(format!("Composition & Lyrics\n{composer}"));
    }
    if let Some(excerpt) = src
        .pointer("/attributes/lyricsExcerpt/text")
        .or_else(|| src.pointer("/attributes/lyricsExcerpt"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        lines.push(format!("Lyrics\n{}", excerpt.trim()));
    }
    if !album_name.is_empty() {
        lines.push(format!("Album\n{album_name}"));
    }
    if !traits.is_empty() {
        lines.push(format!("Available Audio Quality\n{}", traits.join(" · ")));
    }
    if !isrc.is_empty() {
        lines.push(format!("ISRC\n{isrc}"));
    }

    let song_artists = extract_resource_artists(src, &mapper);
    let artist_id = mapper
        .related(src, "artists")
        .into_iter()
        .next()
        .and_then(|a| a.get("id").and_then(Value::as_str))
        .map(ToOwned::to_owned)
        .or_else(|| song_artists.first().map(|a| a.id.clone()))
        .unwrap_or_default();

    shelves.extend(credit_category_shelves);
    if !has_performing_artists_cat {
        let artist_items: Vec<LockupItem> = mapper
            .related(src, "artists")
            .into_iter()
            .map(lockup_from_value)
            .filter(|l| !l.title.is_empty())
            .collect();
        if !artist_items.is_empty() {
            shelves.push(ShelfSection {
                id: format!("credits-artists-{id}"),
                title: "Performing Artists".into(),
                kind: "circle_lockup".into(),
                items: artist_items,
                ..Default::default()
            });
        }
    }
    let mv_items: Vec<LockupItem> = mapper
        .related(src, "music-videos")
        .into_iter()
        .map(lockup_from_value)
        .filter(|l| !l.title.is_empty())
        .collect();
    if !mv_items.is_empty() {
        shelves.push(ShelfSection {
            id: format!("credits-mv-{id}"),
            title: "Music Videos".into(),
            kind: "lockup".into(),
            items: mv_items,
            ..Default::default()
        });
    }
    let album_items: Vec<LockupItem> = mapper
        .related(src, "albums")
        .into_iter()
        .map(lockup_from_value)
        .filter(|l| !l.title.is_empty())
        .collect();
    if !album_items.is_empty() {
        shelves.push(ShelfSection {
            id: format!("credits-album-{id}"),
            title: "Appears On".into(),
            kind: "lockup".into(),
            items: album_items,
            ..Default::default()
        });
    }

    let (bg_color, is_dark_ambient) = bg_color_and_dark(src);
    Ok(PageData {
        title: if title.is_empty() {
            "Credits".into()
        } else {
            title
        },
        subtitle: artist_name,
        artist_id,
        artists: song_artists,
        artwork_url: detail_static_artwork(src, 600),
        bg_color,
        is_dark_ambient,
        editorial_notes: lines.join(
            "

",
        ),
        genre,
        release_date,
        resource_id: id.to_owned(),
        resource_kind: if is_lib {
            "library-songs".into()
        } else {
            "songs".into()
        },
        share_url: attr_str(src, "url"),
        shelves,
        ..Default::default()
    })
}

pub async fn fetch_song_songwriters(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    song_id: &str,
) -> Result<Vec<String>, ApiError> {
    let mut catalog_id = song_id.trim().to_owned();
    if catalog_id.is_empty() {
        return Ok(Vec::new());
    }
    if catalog_id.starts_with("i.") {
        let q = AmpQuery::new(lang).param("include", "catalog");
        if let Ok(lib_body) = client
            .get_json(&format!("/v1/me/library/songs/{catalog_id}"), &q)
            .await
            && let Some(cid) = lib_body
                .pointer("/data/0/relationships/catalog/data/0/id")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| {
                    ResourceMapper::from_response(&lib_body)
                        .resources_for_type("songs")
                        .first()
                        .and_then(|s| s.get("id").and_then(Value::as_str))
                        .map(str::to_owned)
                })
        {
            catalog_id = cid;
        }
    }

    let q = AmpQuery::new(lang).param("include", "credits");
    let path = format!("/v1/catalog/{sf}/songs/{catalog_id}");
    let body = client.get_json(&path, &q).await?;
    let mapper = ResourceMapper::from_response(&body);
    let src = super::mapping::primary_resource(&body, &mapper, path)?;

    let mut writers: Vec<String> = Vec::new();
    fn push_unique(writers: &mut Vec<String>, name: &str) {
        let trimmed = name.trim();
        if !trimmed.is_empty() && !writers.iter().any(|w| w.eq_ignore_ascii_case(trimmed)) {
            writers.push(trimmed.to_owned());
        }
    }

    for credit in mapper.related(src, "credits") {
        let cat_title = attr_str(credit, "title").to_ascii_lowercase();
        let cat_kind = attr_str(credit, "kind").to_ascii_lowercase();
        let is_writing_cat = cat_kind.contains("composition")
            || cat_kind.contains("writing")
            || cat_kind.contains("songwriter")
            || cat_title.contains("composition")
            || cat_title.contains("lyrics")
            || cat_title.contains("songwriter")
            || cat_title.contains("writing");

        let credit_artists = mapper.related(credit, "credit-artists");
        if !credit_artists.is_empty() {
            for ca in credit_artists {
                let name = attr_str(ca, "name");
                let has_writing_role = ca
                    .pointer("/attributes/roleNames")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter().filter_map(Value::as_str).any(|r| {
                            let rl = r.to_ascii_lowercase();
                            rl.contains("composer")
                                || rl.contains("lyricist")
                                || rl.contains("songwriter")
                                || rl.contains("writer")
                        })
                    })
                    .unwrap_or(false);
                if is_writing_cat || has_writing_role {
                    push_unique(&mut writers, &name);
                }
            }
        } else {
            let name = attr_str(credit, "name");
            let has_writing_role = credit
                .pointer("/attributes/roleNames")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter().filter_map(Value::as_str).any(|r| {
                        let rl = r.to_ascii_lowercase();
                        rl.contains("composer")
                            || rl.contains("lyricist")
                            || rl.contains("songwriter")
                            || rl.contains("writer")
                    })
                })
                .unwrap_or(false);
            if is_writing_cat || has_writing_role {
                push_unique(&mut writers, &name);
            }
        }
    }

    if writers.is_empty() {
        let composer = attr_str(src, "composerName");
        if !composer.is_empty() {
            for part in composer.split(&[',', '&'][..]) {
                push_unique(&mut writers, part);
            }
        }
    }

    Ok(writers)
}
