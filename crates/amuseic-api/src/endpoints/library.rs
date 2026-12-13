use super::mapping::{
    artist_hero_bg_color_and_dark, artwork_from_value, attr_str, audio_traits_from_album_or_tracks,
    bg_color_and_dark, detail_static_artwork, editorial_artwork_from_value,
    editorial_video_from_value, extract_resource_artists, fetch_library_user_states,
    hydrate_artist_credits_names, hydrate_library_detail_user_states, hydrate_tracks_artists,
    lockup_from_value, resolve_or_inline, track_with_catalog_fallback,
};
use crate::client::{AmpClient, AmpHost, AmpResponse, ApiError};
use crate::query::AmpQuery;
use amuseic_core::library_search::{LibraryQuery, track_search_text};
use amuseic_core::models::{LockupItem, PageData, ShelfSection, TrackItem};
use amuseic_core::resource_map::{ResourceMapper, extract_data_identifiers};
use serde_json::Value;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LIBRARY_ALBUM_FIELDS: &str =
    "artistName,artistUrl,artwork,contentRating,editorialArtwork,name,playParams,releaseDate,url";

pub async fn fetch_library_recently_added(
    client: &AmpClient,
    lang: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("limit", "25")
        .param("includeOnly", "catalog,artists")
        .param("include[library-albums]", "catalog,artists")
        .param("include[library-artists]", "catalog")
        .param("fields[artists]", "name,url")
        .param("fields[albums]", LIBRARY_ALBUM_FIELDS)
        .param("omit[resource]", "autos");

    let body = client.get_json("/v1/me/library/recently-added", &q).await?;
    let items =
        collect_paginated_library_items(client, "/v1/me/library/recently-added", &q, body, 4)
            .await?;
    let shelves = if items.is_empty() {
        Vec::new()
    } else {
        vec![ShelfSection {
            id: "library-recently-added".into(),
            title: "Recently Added".into(),
            kind: "lockup".into(),
            items,
            tracks: Vec::new(),
            ..Default::default()
        }]
    };
    Ok(PageData {
        title: "Recently Added".into(),
        shelves,
        ..Default::default()
    })
}

pub async fn fetch_library_artists(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
) -> Result<PageData, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("offset", "0")
        .param("limit", "100")
        .param("include", "catalog")
        .param("meta", "sorts");
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        q = q.param("sort", s);
    }

    let body = client.get_json("/v1/me/library/artists", &q).await?;
    let items =
        collect_paginated_library_items(client, "/v1/me/library/artists", &q, body, 10).await?;
    let shelves = if items.is_empty() {
        Vec::new()
    } else {
        vec![ShelfSection {
            id: "library-artists".into(),
            title: "Artists".into(),
            kind: "lockup".into(),
            items,
            tracks: Vec::new(),
            ..Default::default()
        }]
    };
    Ok(PageData {
        title: "Artists".into(),
        shelves,
        ..Default::default()
    })
}

pub async fn fetch_library_artist_detail(
    client: &AmpClient,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    let encoded_id = url::form_urlencoded::byte_serialize(id.as_bytes()).collect::<String>();
    let q = AmpQuery::new(lang)
        .param("omit[resource]", "autos")
        .param("include[library-artists]", "albums,catalog")
        .param("include[library-albums]", "catalog")
        .param("fields[library-artists]", "classicalUrl,name,url")
        .param("fields[albums]", LIBRARY_ALBUM_FIELDS);

    let body = client
        .get_json(&format!("/v1/me/library/artists/{encoded_id}"), &q)
        .await?;
    let mapper = ResourceMapper::from_response(&body);
    let artist = super::mapping::primary_resource_with_types(&body, &mapper, &["library-artists"])
        .ok_or_else(|| ApiError::EmptyBody(format!("/v1/me/library/artists/{id}")))?;

    let albums: Vec<LockupItem> = mapper
        .related(artist, "albums")
        .into_iter()
        .map(|alb| {
            let mut l = lockup_from_value(alb);
            let cat = mapper.related(alb, "catalog").into_iter().next();
            if l.artwork_url.is_empty()
                && let Some(c) = cat
            {
                l.artwork_url = artwork_from_value(c, 300);
            }
            if l.catalog_id.is_empty()
                && let Some(c) = cat
            {
                l.catalog_id = c.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
            }
            let rel = attr_str(alb, "releaseDate");
            let rel = if rel.is_empty() {
                cat.map(|c| attr_str(c, "releaseDate")).unwrap_or_default()
            } else {
                rel
            };
            if rel.len() >= 4 {
                l.subtitle = rel[..4].to_owned();
            }
            l
        })
        .collect();
    let shelves = if albums.is_empty() {
        Vec::new()
    } else {
        vec![ShelfSection {
            id: "library-artist-albums".into(),
            title: "Albums".into(),
            kind: "lockup".into(),
            items: albums,
            tracks: Vec::new(),
            ..Default::default()
        }]
    };

    let cat_artist = mapper.related(artist, "catalog").into_iter().next();
    let (bg_color, is_dark_ambient) = cat_artist
        .map(artist_hero_bg_color_and_dark)
        .unwrap_or_else(|| artist_hero_bg_color_and_dark(artist));
    let art = cat_artist
        .map(|c| artwork_from_value(c, 300))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| artwork_from_value(artist, 300));
    let hero_art = cat_artist
        .and_then(|c| editorial_artwork_from_value(c, 1200, 480))
        .unwrap_or_else(|| art.clone());

    Ok(PageData {
        title: attr_str(artist, "name"),
        artwork_url: art,
        hero_artwork_url: hero_art,
        bg_color,
        is_dark_ambient,
        resource_id: id.to_owned(),
        resource_kind: "library-artists".into(),
        catalog_id: cat_artist
            .and_then(|c| c.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        share_url: cat_artist
            .map(|c| attr_str(c, "url"))
            .unwrap_or_else(|| attr_str(artist, "url")),
        in_library: true,
        shelves,
        ..Default::default()
    })
}

pub async fn fetch_library_albums(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
) -> Result<PageData, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("offset", "0")
        .param("limit", "100")
        .param("includeOnly", "catalog,artists")
        .param("include[library-albums]", "catalog,artists")
        .param("include[albums]", "artists")
        .param("fields[artists]", "name,url")
        .param("fields[albums]", LIBRARY_ALBUM_FIELDS)
        .param("meta", "sorts");
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        q = q.param("sort", s);
    }

    let body = client.get_json("/v1/me/library/albums", &q).await?;
    let items =
        collect_paginated_library_items(client, "/v1/me/library/albums", &q, body, 10).await?;
    let shelves = if items.is_empty() {
        Vec::new()
    } else {
        vec![ShelfSection {
            id: "library-albums".into(),
            title: "Albums".into(),
            kind: "lockup".into(),
            items,
            tracks: Vec::new(),
            ..Default::default()
        }]
    };
    Ok(PageData {
        title: "Albums".into(),
        shelves,
        ..Default::default()
    })
}

pub async fn fetch_library_album_detail(
    client: &AmpClient,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    fetch_library_album_detail_for_storefront(client, "us", lang, id).await
}

pub async fn fetch_library_album_detail_for_storefront(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("includeOnly", "catalog,artists,tracks")
        .param("include[library-albums]", "artists,tracks,catalog")
        .param("include[library-songs]", "catalog,artists")
        .param("include[songs]", "artists")
        .param("include[albums]", "artists,tracks")
        .param("fields[artists]", "name,url")
        .add_to_set(
            "extend[albums]",
            &[
                "artistUrl",
                "audioTraits",
                "editorialArtwork",
                "editorialVideo",
                "extendedAssetUrls",
            ],
        );

    let body = client
        .get_json(&format!("/v1/me/library/albums/{id}"), &q)
        .await?;
    let mapper = ResourceMapper::from_response(&body);
    let album =
        super::mapping::primary_resource(&body, &mapper, format!("/v1/me/library/albums/{id}"))?;

    let cat_album = mapper.related(album, "catalog").into_iter().next();
    let album_artists = extract_resource_artists(album, &mapper);
    let lib_artist_id = cat_album
        .and_then(|c| {
            c.pointer("/relationships/artists/data/0/id")
                .and_then(Value::as_str)
        })
        .or_else(|| {
            album
                .pointer("/relationships/artists/data/0/id")
                .and_then(Value::as_str)
        })
        .map(ToOwned::to_owned)
        .or_else(|| album_artists.first().map(|a| a.id.clone()))
        .unwrap_or_default();
    let cat_album_id = cat_album
        .and_then(|c| c.get("id").and_then(Value::as_str))
        .unwrap_or(id);
    let tracks: Vec<TrackItem> = mapper
        .related(album, "tracks")
        .into_iter()
        .enumerate()
        .map(|(i, v)| {
            let mut t = track_with_catalog_fallback(&mapper, v, (i + 1) as u32);
            if t.album_id.is_empty() {
                t.album_id = cat_album_id.to_owned();
            }
            if t.artist_id.is_empty() && !lib_artist_id.is_empty() {
                t.artist_id = lib_artist_id.clone();
            }
            t
        })
        .collect();
    let (bg_color, is_dark_ambient) = cat_album
        .map(bg_color_and_dark)
        .unwrap_or_else(|| bg_color_and_dark(album));
    let art = cat_album
        .map(|c| artwork_from_value(c, 300))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| artwork_from_value(album, 300));

    let video_url = cat_album
        .and_then(|c| editorial_video_from_value(c, &["motionDetailSquare"]))
        .or_else(|| editorial_video_from_value(album, &["motionDetailSquare"]))
        .unwrap_or_default();
    let video_url_mobile = cat_album
        .and_then(|c| editorial_video_from_value(c, &["motionDetailTall", "motionDetailSquare"]))
        .or_else(|| editorial_video_from_value(album, &["motionDetailTall", "motionDetailSquare"]))
        .unwrap_or_default();
    let hi_art = cat_album
        .map(|c| detail_static_artwork(c, 600))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let a = detail_static_artwork(album, 600);
            if a.is_empty() { art } else { a }
        });

    let mut page = PageData {
        title: attr_str(album, "name"),
        subtitle: attr_str(album, "artistName"),
        artist_id: lib_artist_id,
        artists: album_artists,
        artwork_url: hi_art,
        video_url,
        video_url_mobile,
        bg_color,
        is_dark_ambient,
        genre: album
            .pointer("/attributes/genreNames/0")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        release_date: attr_str(album, "releaseDate"),
        audio_traits: {
            let cat_tracks: Vec<&Value> = mapper.resources_for_type("songs");
            audio_traits_from_album_or_tracks(cat_album.unwrap_or(album), &cat_tracks)
        },
        copyright: cat_album
            .map(|c| attr_str(c, "copyright"))
            .unwrap_or_default(),
        resource_id: id.to_owned(),
        resource_kind: "library-albums".into(),
        catalog_id: cat_album
            .and_then(|c| c.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        share_url: cat_album
            .map(|c| attr_str(c, "url"))
            .unwrap_or_else(|| attr_str(album, "url")),
        in_library: true,
        tracks,
        ..Default::default()
    };
    let cat_id = cat_album.and_then(|c| c.get("id")).and_then(Value::as_str);
    hydrate_artist_credits_names(client, sf, lang, &mut page.artists).await;
    hydrate_tracks_artists(client, sf, lang, &mut page.tracks).await;
    hydrate_library_detail_user_states(
        client,
        sf,
        lang,
        "library-albums",
        id,
        "albums",
        cat_id,
        &mut page,
    )
    .await;
    Ok(page)
}

pub async fn fetch_library_songs(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
) -> Result<PageData, ApiError> {
    let mut tracks = fetch_library_song_tracks(client, lang, sort).await?;

    let lib_ids: Vec<String> = tracks
        .iter()
        .filter(|t| t.id.starts_with("i."))
        .map(|t| t.id.clone())
        .collect();
    let lib_refs: Vec<&str> = lib_ids.iter().map(String::as_str).collect();
    let ratings = fetch_library_user_states(client, lang, "library-songs", &lib_refs).await;
    for tr in &mut tracks {
        if let Some(&r) = ratings.get(&tr.id) {
            tr.rating = r;
            tr.is_favorited = r == 1;
        }
    }

    Ok(PageData {
        title: "Songs".into(),
        tracks,
        ..Default::default()
    })
}

/// Traverses the whole Songs list once so the snapshot serves later views and
/// library search. It always traverses: an existing snapshot may be one loaded
/// from disk, and the caller persists the returned tracks.
pub async fn warm_library_song_snapshot(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
) -> Result<Vec<TrackItem>, ApiError> {
    let sort = sort.filter(|s| !s.is_empty());
    let load_lock = client.library_songs_load_lock();
    let _load_guard = load_lock.lock().await;
    traverse_library_song_tracks(client, lang, sort).await
}

/// True when the cached snapshot already holds every song in the library, so a
/// full re-traversal would only rewrite the same list.
pub async fn library_song_snapshot_total_matches(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
) -> Result<bool, ApiError> {
    let sort = sort.filter(|s| !s.is_empty());
    let Some(snapshot) = client.cached_library_song_snapshot(lang, sort).await else {
        return Ok(false);
    };
    if snapshot.is_empty() {
        return Ok(false);
    }
    let resp = fetch_library_song_page(client, lang, sort, 0).await?;
    let total = resp
        .body
        .pointer("/meta/total")
        .and_then(serde_json::Value::as_u64);
    Ok(total == Some(snapshot.len() as u64))
}

pub async fn fetch_library_made_for_you(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
) -> Result<PageData, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("filter[featured]", "made-for-you")
        .param("include", "catalog");
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        q = q.param("sort", s);
    }

    let body = client.get_json("/v1/me/library/playlists", &q).await?;
    let items = map_library_items(&body);
    let shelves = if items.is_empty() {
        Vec::new()
    } else {
        vec![ShelfSection {
            id: "library-made-for-you".into(),
            title: "Made for You".into(),
            kind: "lockup".into(),
            items,
            tracks: Vec::new(),
            ..Default::default()
        }]
    };
    Ok(PageData {
        title: "Made for You".into(),
        shelves,
        ..Default::default()
    })
}

fn hydrate_folder_children<'a>(
    client: &'a AmpClient,
    lang: &'a str,
    items: &'a mut [LockupItem],
    depth: u8,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
    Box::pin(async move {
        if depth >= 4 {
            return;
        }
        for item in items.iter_mut() {
            if item.is_folder
                && !item.id.is_empty()
                && let Ok(page) = fetch_library_playlist_folder(client, lang, &item.id).await
                && let Some(shelf) = page.shelves.into_iter().next()
            {
                item.children = shelf.items;
                hydrate_folder_children(client, lang, &mut item.children, depth + 1).await;
            }
        }
    })
}

pub async fn fetch_library_all_playlists(
    client: &AmpClient,
    lang: &str,
) -> Result<PageData, ApiError> {
    let mut page = fetch_library_playlist_folder(client, lang, "p.playlistsroot").await?;
    if let Some(shelf) = page.shelves.first_mut() {
        hydrate_folder_children(client, lang, &mut shelf.items, 0).await;
    }
    Ok(page)
}

pub async fn fetch_library_playlist_folder(
    client: &AmpClient,
    lang: &str,
    folder_id: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include", "catalog")
        .param("offset", "0")
        .param("extend", "hasCollaboration")
        .param("fields[playlists]", "curatorName")
        .param("omit[resource]", "autos")
        .param("extend[library-playlists]", "tags");

    let path = format!("/v1/me/library/playlist-folders/{folder_id}/children");
    let body = client.get_json(&path, &q).await?;
    let items = collect_paginated_library_items(client, &path, &q, body, 10).await?;
    let title = if folder_id == "p.playlistsroot" {
        "All Playlists".to_owned()
    } else {
        "Playlist Folder".to_owned()
    };
    let shelves = if items.is_empty() {
        Vec::new()
    } else {
        vec![ShelfSection {
            id: format!("library-folder-{folder_id}"),
            title: title.clone(),
            kind: "lockup".into(),
            items,
            tracks: Vec::new(),
            ..Default::default()
        }]
    };
    Ok(PageData {
        title,
        shelves,
        ..Default::default()
    })
}

pub async fn fetch_library_playlist_detail(
    client: &AmpClient,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    fetch_library_playlist_detail_for_storefront(client, "us", lang, id).await
}

pub async fn fetch_library_playlist_detail_for_storefront(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include", "catalog,artists,tracks")
        .param("extend", "hasCollaboration,isCollaborativeHost")
        .param("extend[library-playlists]", "tags")
        .param(
            "extend[playlists]",
            "editorialArtwork,editorialVideo,extendedAssetUrls",
        )
        .param("include[library-playlists]", "catalog,tracks,playlists")
        .param("include[library-songs]", "catalog,artists")
        .param("include[playlists]", "curator")
        .param("include[songs]", "artists")
        .param("include[music-videos]", "artists")
        .param("fields[artists]", "name,url")
        .param(
            "fields[songs]",
            "artistUrl,artwork,contentRating,durationInMillis,url",
        )
        .param(
            "fields[music-videos]",
            "artistUrl,artwork,durationInMillis,url",
        )
        .param("art[library-music-videos:url]", "c,f")
        .param("omit[resource]", "autos")
        .param("relate", "catalog");

    let body = client
        .get_json(&format!("/v1/me/library/playlists/{id}"), &q)
        .await?;
    let mapper = ResourceMapper::from_response(&body);
    let playlist =
        super::mapping::primary_resource(&body, &mapper, format!("/v1/me/library/playlists/{id}"))?;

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
    let cat = mapper.related(playlist, "catalog").into_iter().next();
    let (bg_color, is_dark_ambient) = cat
        .map(bg_color_and_dark)
        .unwrap_or_else(|| bg_color_and_dark(playlist));
    let art = cat
        .map(|c| artwork_from_value(c, 300))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| artwork_from_value(playlist, 300));

    let video_url = cat
        .and_then(|c| editorial_video_from_value(c, &["motionDetailSquare"]))
        .or_else(|| editorial_video_from_value(playlist, &["motionDetailSquare"]))
        .unwrap_or_default();
    let video_url_mobile = cat
        .and_then(|c| editorial_video_from_value(c, &["motionDetailTall", "motionDetailSquare"]))
        .or_else(|| {
            editorial_video_from_value(playlist, &["motionDetailTall", "motionDetailSquare"])
        })
        .unwrap_or_default();
    let hi_art = cat
        .map(|c| detail_static_artwork(c, 600))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let a = detail_static_artwork(playlist, 600);
            if a.is_empty() { art } else { a }
        });

    let mut page = PageData {
        title: attr_str(playlist, "name"),
        subtitle: cat
            .map(|c| attr_str(c, "curatorName"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Playlist".into()),
        artwork_url: hi_art,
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
        resource_kind: "library-playlists".into(),
        catalog_id: cat
            .and_then(|c| c.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        share_url: cat
            .map(|c| attr_str(c, "url"))
            .unwrap_or_else(|| attr_str(playlist, "url")),
        in_library: true,
        can_edit: playlist
            .pointer("/attributes/canEdit")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        is_public: playlist
            .pointer("/attributes/isPublic")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        tracks,
        ..Default::default()
    };
    let cat_id = cat.and_then(|c| c.get("id")).and_then(Value::as_str);
    hydrate_tracks_artists(client, sf, lang, &mut page.tracks).await;
    hydrate_library_detail_user_states(
        client,
        sf,
        lang,
        "library-playlists",
        id,
        "playlists",
        cat_id,
        &mut page,
    )
    .await;
    if page.can_edit
        && let Ok(sug_shelf) =
            fetch_playlist_suggested_songs_shelf(client, lang, id, &page.tracks).await
        && !sug_shelf.tracks.is_empty()
    {
        page.shelves.push(sug_shelf);
    }
    Ok(page)
}

pub async fn fetch_playlist_suggested_songs_shelf(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
    existing_tracks: &[TrackItem],
) -> Result<ShelfSection, ApiError> {
    let body =
        crate::extended_endpoints::fetch_playlist_suggested_songs(client, lang, playlist_id, false)
            .await?;
    let mapper = ResourceMapper::from_response(&body);
    let existing_ids: std::collections::HashSet<&str> = existing_tracks
        .iter()
        .flat_map(|t| [t.id.as_str(), t.catalog_id.as_str()])
        .filter(|s| !s.is_empty())
        .collect();
    let mut suggested_tracks = Vec::new();
    if let Some(arr) = body.pointer("/results/suggested").and_then(Value::as_array) {
        for item in arr {
            let sid = item.get("id").and_then(Value::as_str).unwrap_or("");
            if !sid.is_empty() && existing_ids.contains(sid) {
                continue;
            }
            let resolved = resolve_or_inline(&mapper, item);
            let tr =
                track_with_catalog_fallback(&mapper, resolved, (suggested_tracks.len() + 1) as u32);
            if !tr.id.is_empty() && !existing_ids.contains(tr.id.as_str()) {
                suggested_tracks.push(tr);
            }
        }
    }
    Ok(ShelfSection {
        id: "playlist-suggested-songs".into(),
        title: "Suggested Songs".into(),
        kind: "suggested_songs".into(),
        items: Vec::new(),
        tracks: suggested_tracks,
        ..Default::default()
    })
}

pub async fn fetch_library_music_videos(
    client: &AmpClient,
    lang: &str,
) -> Result<PageData, ApiError> {
    let q = AmpQuery::new(lang)
        .param("offset", "0")
        .param("limit", "100")
        .param("meta", "sorts")
        .param("include[library-music-videos]", "catalog");
    let body = client.get_json("/v1/me/library/music-videos", &q).await?;
    let mut items = Vec::new();
    let mut tracks = Vec::new();
    let mut cur = Some(body);
    for _ in 0..=10 {
        let Some(page_body) = cur.take() else { break };
        let mapper = ResourceMapper::from_response(&page_body);
        for d in extract_data_identifiers(&page_body) {
            if let Some(v) = mapper.resource(&d.id, &d.resource_type) {
                let mut item = lockup_from_value(v);
                item.aspect_ratio = "wide".into();
                items.push(item);
                let num = (tracks.len() + 1) as u32;
                tracks.push(track_with_catalog_fallback(&mapper, v, num));
            }
        }
        let Some(href) = page_body
            .get("next")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| !u.is_empty())
        else {
            break;
        };
        let Ok(next_body) = crate::extended_endpoints::fetch_next_cursor(
            client,
            crate::client::AmpHost::Default,
            href,
            lang,
        )
        .await
        else {
            break;
        };
        cur = Some(next_body);
    }
    let shelves = if items.is_empty() {
        Vec::new()
    } else {
        vec![ShelfSection {
            id: "lib-music-videos".into(),
            title: "Music Videos".into(),
            kind: "lockup".into(),
            items,
            ..Default::default()
        }]
    };
    Ok(PageData {
        title: "Music Videos".into(),
        subtitle: if tracks.is_empty() {
            "Music videos you add to your library will appear here.".into()
        } else {
            format!("{} videos", tracks.len())
        },
        shelves,
        tracks,
        ..Default::default()
    })
}

pub async fn fetch_library_search(
    client: &AmpClient,
    lang: &str,
    term: &str,
) -> Result<PageData, ApiError> {
    let mut query = LibraryQuery::new(term);

    let q = AmpQuery::new(lang)
        .param("term", term)
        .param("limit", "21")
        .add_to_set(
            "types",
            &[
                "library-albums",
                "library-artists",
                "library-music-videos",
                "library-playlists",
            ],
        )
        .param("include[library-artists]", "catalog")
        .param("fields[library-artists]", "url,name,artwork");

    let body = client.get_json("/v1/me/library/search", &q).await?;
    let mapper = ResourceMapper::from_response(&body);
    let mut shelves = Vec::new();

    if !query.is_empty() {
        let tracks = fetch_library_song_tracks(client, lang, None).await?;
        let song_tracks = query.rank(&tracks, track_search_text);
        if !song_tracks.is_empty() {
            shelves.push(ShelfSection {
                id: "library-search-songs".into(),
                title: "Songs".into(),
                kind: "song_grid".into(),
                items: Vec::new(),
                tracks: song_tracks,
                ..Default::default()
            });
        }
    }

    if let Some(results) = body.get("results").and_then(Value::as_object) {
        for (key, label) in [
            ("library-albums", "Albums"),
            ("library-artists", "Artists"),
            ("library-music-videos", "Music Videos"),
            ("library-playlists", "Playlists"),
        ] {
            let Some(data) = results
                .get(key)
                .and_then(|s| s.get("data"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            let items: Vec<LockupItem> = data
                .iter()
                .map(|item| {
                    let mut l = lockup_from_value(resolve_or_inline(&mapper, item));
                    if key == "library-music-videos" {
                        l.aspect_ratio = "wide".into();
                    }
                    l
                })
                .collect();
            if !items.is_empty() {
                shelves.push(ShelfSection {
                    id: format!("library-search-{key}"),
                    title: label.into(),
                    kind: "lockup".into(),
                    items,
                    tracks: Vec::new(),
                    ..Default::default()
                });
            }
        }
    }

    Ok(PageData {
        title: format!("Results for “{term}”"),
        subtitle: "Your Library".into(),
        shelves,
        ..Default::default()
    })
}

/// True when every whitespace-separated token appears in the track's title,
/// artist, or album (case-insensitive). Shared with the debug channel's
/// library lookup so it answers exactly what search would.
/// Fetches the library pages after the first one. The `next` cursor drops
/// `limit`, `include`, `sort` and every other param, so each page re-sends
/// `query` with only `offset` changed. `meta.total` sets the page count; lists
/// without a total (recently added) stop after `max_pages_without_total`
/// follow-up pages.
async fn collect_paginated_library_items(
    client: &AmpClient,
    path: &str,
    query: &AmpQuery,
    first_body: Value,
    max_pages_without_total: usize,
) -> Result<Vec<LockupItem>, ApiError> {
    let mut items = map_library_items(&first_body);
    // A cursor without an offset falls back to the first page only.
    let Some(step) = first_body
        .get("next")
        .and_then(Value::as_str)
        .and_then(next_offset)
        .filter(|step| *step > 0)
    else {
        return Ok(items);
    };
    let total = first_body
        .get("meta")
        .and_then(|meta| meta.get("total"))
        .and_then(Value::as_u64);
    let offsets: Vec<usize> = match total {
        Some(total) => (step..total as usize).step_by(step).collect(),
        None => (1..=max_pages_without_total)
            .map(|page| page * step)
            .collect(),
    };
    let mut seen: std::collections::HashSet<String> =
        items.iter().map(|item| item.id.clone()).collect();
    // The pages are independent requests keyed by offset, but firing every one
    // at once would load-shed on a very large library, so they go in rounds.
    for round in offsets.chunks(10) {
        let mut handles = AbortOnDrop(VecDeque::with_capacity(round.len()));
        for &offset in round {
            let task_client = client.clone();
            let task_path = path.to_owned();
            let task_query = query.clone().param("offset", offset.to_string());
            handles.push_back(tokio::spawn(async move {
                with_transient_retries(|| {
                    task_client.get_json_with_meta(AmpHost::Default, &task_path, &task_query)
                })
                .await
            }));
        }
        while let Some(handle) = handles.pop_front() {
            let resp = handle
                .await
                .map_err(|err| ApiError::Http(format!("library page task failed: {err}")))??;
            for item in map_library_items(&resp.body) {
                if seen.insert(item.id.clone()) {
                    items.push(item);
                }
            }
        }
    }
    eprintln!("[amuseic-api] library-list collected {} items", items.len());
    Ok(items)
}

/// Converts an absolute expiration timestamp into a local `Instant`, or `None`
/// when it has already passed.
fn unix_ms_to_instant(unix_ms: u64) -> Option<Instant> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    if unix_ms <= now_ms {
        return None;
    }
    Some(Instant::now() + Duration::from_millis(unix_ms - now_ms))
}

/// Largest page `/v1/me/library/songs` accepts. The `next` cursor drops it, so
/// every page request is rebuilt from `offset` with this limit.
const LIBRARY_SONGS_PAGE: usize = 100;

/// Page requests in flight per traversal round. One page takes about two
/// seconds, so fetching four at a time keeps a large library from blocking
/// the Songs page for a minute while avoiding Apple's load-shedding.
const LIBRARY_SONGS_CONCURRENCY: usize = 4;

/// Library songs query for one page at an explicit limit. `sort` must be sent
/// on every page so the server orders the whole traversal consistently.
fn library_songs_query_with_limit(
    lang: &str,
    sort: Option<&str>,
    offset: usize,
    limit: usize,
) -> AmpQuery {
    let mut q = AmpQuery::new(lang)
        .param("offset", offset.to_string())
        .param("limit", limit.to_string())
        .param("meta", "sorts")
        .param("include[library-songs]", "albums,artists,catalog")
        .param("include[songs]", "artists")
        .param("fields[artists]", "name,url");
    if let Some(s) = sort {
        q = q.param("sort", s);
    }
    q
}

/// Library songs query for one full traversal page.
fn library_songs_query(lang: &str, sort: Option<&str>, offset: usize) -> AmpQuery {
    library_songs_query_with_limit(lang, sort, offset, LIBRARY_SONGS_PAGE)
}

/// Apple sheds load with 429/5xx answers that usually pass on a later attempt.
fn is_transient_library_error(err: &ApiError) -> bool {
    match err {
        // `BadStatus` renders as "bad status code 500 for …"; match on the
        // status so a body or URL change cannot hide it.
        ApiError::BadStatus { status, .. } => matches!(status, 429 | 500 | 502 | 503 | 504),
        ApiError::Http(msg) => [" 429", " 500", " 502", " 503", " 504"]
            .iter()
            .any(|code| msg.contains(code)),
        _ => false,
    }
}

/// Retries a library page fetch on the transient 429/5xx answers Apple returns
/// under load, so one hiccup does not abandon a songs traversal or a page round.
async fn with_transient_retries<T, F, Fut>(mut call: F) -> Result<T, ApiError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, ApiError>>,
{
    const RETRY_DELAYS_MS: [u64; 3] = [1500, 3000, 4500];
    let mut attempt = 0usize;
    loop {
        match call().await {
            Ok(value) => return Ok(value),
            Err(err) => {
                if attempt >= RETRY_DELAYS_MS.len() || !is_transient_library_error(&err) {
                    return Err(err);
                }
                tokio::time::sleep(Duration::from_millis(RETRY_DELAYS_MS[attempt])).await;
                attempt += 1;
            }
        }
    }
}

/// Fetches one Songs page, retrying the transient 5xx/429 answers Apple
/// returns under load so one hiccup does not abandon the whole traversal.
async fn fetch_library_song_page(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
    offset: usize,
) -> Result<AmpResponse, ApiError> {
    let q = library_songs_query(lang, sort, offset);
    with_transient_retries(|| {
        client.get_json_with_meta_no_cache(AmpHost::Default, "/v1/me/library/songs", &q)
    })
    .await
}

/// Offset carried by a `next` cursor href, e.g. `/v1/me/library/songs?l=en-GB&offset=200`.
fn next_offset(href: &str) -> Option<usize> {
    href.split('?')
        .nth(1)?
        .split('&')
        .find_map(|kv| kv.strip_prefix("offset="))?
        .parse()
        .ok()
}

/// Folds one fetched library songs page into the traversal state and returns the
/// `next` href of the page after it, when the server supplied one.
fn absorb_library_song_page(
    resp: &AmpResponse,
    tracks: &mut Vec<TrackItem>,
    earliest_expiry: &mut Option<Instant>,
    all_pages_cacheable: &mut bool,
) -> Option<String> {
    match resp.expiration_unix_ms.and_then(unix_ms_to_instant) {
        Some(expiry) => {
            *earliest_expiry = Some(match *earliest_expiry {
                Some(current) => current.min(expiry),
                None => expiry,
            });
        }
        None => *all_pages_cacheable = false,
    }
    let mapper = ResourceMapper::from_response(&resp.body);
    for ident in extract_data_identifiers(&resp.body) {
        if let Some(res) = mapper.resource(&ident.id, &ident.resource_type) {
            let num = (tracks.len() + 1) as u32;
            tracks.push(track_with_catalog_fallback(&mapper, res, num));
        }
    }
    resp.body
        .get("next")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned)
}

/// One round of in-flight library page requests, consumed in offset order.
/// Whatever is still queued when the round ends for any reason — terminal page,
/// sequential fallback, error, or a dropped caller — is aborted instead of
/// being left running in the background.
struct AbortOnDrop(VecDeque<tokio::task::JoinHandle<Result<AmpResponse, ApiError>>>);

impl AbortOnDrop {
    fn push_back(&mut self, handle: tokio::task::JoinHandle<Result<AmpResponse, ApiError>>) {
        self.0.push_back(handle);
    }

    fn pop_front(&mut self) -> Option<tokio::task::JoinHandle<Result<AmpResponse, ApiError>>> {
        self.0.pop_front()
    }
}

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        for handle in &self.0 {
            handle.abort();
        }
    }
}

/// Traverses the complete library song list once. The caller holds the
/// single-flight load lock and captures the snapshot generation here, so a
/// concurrent caller never downloads the same 664 pages.
async fn traverse_library_song_tracks(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
) -> Result<Vec<TrackItem>, ApiError> {
    let generation = client.library_song_snapshot_generation().await;

    let mut offset = 0usize;
    let mut tracks = Vec::new();
    let mut earliest_expiry: Option<Instant> = None;
    let mut all_pages_cacheable = true;
    let first = fetch_library_song_page(client, lang, sort, offset).await?;
    let mut next = absorb_library_song_page(
        &first,
        &mut tracks,
        &mut earliest_expiry,
        &mut all_pages_cacheable,
    );
    // Only a full page cursor can be prefetched: a cursor that advances by any
    // other step has to be followed one page at a time.
    let mut sequential = next.as_deref().and_then(next_offset) != Some(offset + LIBRARY_SONGS_PAGE);
    'traversal: while let Some(href) = next.take() {
        if sequential {
            offset = next_offset(&href).unwrap_or(offset + LIBRARY_SONGS_PAGE);
            let resp = fetch_library_song_page(client, lang, sort, offset).await?;
            next = absorb_library_song_page(
                &resp,
                &mut tracks,
                &mut earliest_expiry,
                &mut all_pages_cacheable,
            );
            continue;
        }

        let base = offset + LIBRARY_SONGS_PAGE;
        let task_lang = lang.to_owned();
        let task_sort: Option<String> = sort.map(str::to_owned);
        let mut handles = AbortOnDrop(VecDeque::with_capacity(LIBRARY_SONGS_CONCURRENCY));
        for i in 0..LIBRARY_SONGS_CONCURRENCY {
            let page_offset = base + i * LIBRARY_SONGS_PAGE;
            let task_client = client.clone();
            let task_lang = task_lang.clone();
            let task_sort = task_sort.clone();
            handles.push_back(tokio::spawn(async move {
                fetch_library_song_page(&task_client, &task_lang, task_sort.as_deref(), page_offset)
                    .await
            }));
        }

        let mut round_next = None;
        let mut i = 0usize;
        while let Some(handle) = handles.pop_front() {
            let page_offset = base + i * LIBRARY_SONGS_PAGE;
            i += 1;
            let resp = handle
                .await
                .map_err(|err| ApiError::Http(format!("library songs page task failed: {err}")))?;
            let resp = resp?;
            let page_next = absorb_library_song_page(
                &resp,
                &mut tracks,
                &mut earliest_expiry,
                &mut all_pages_cacheable,
            );
            offset = page_offset;
            let Some(href) = page_next else {
                break 'traversal;
            };
            let full_page = next_offset(&href) == Some(page_offset + LIBRARY_SONGS_PAGE);
            round_next = Some(href);
            if !full_page {
                sequential = true;
                break;
            }
        }
        next = round_next;
    }

    let snapshot_expiry = if all_pages_cacheable {
        earliest_expiry
    } else {
        None
    };
    client
        .finish_library_song_snapshot(generation, lang, sort, &tracks, snapshot_expiry)
        .await?;
    Ok(tracks)
}

/// Fetches the complete library song list for `lang`/`sort`, reusing one
/// complete snapshot when it has not expired. Ratings are not hydrated here:
/// the library page adds them, search only needs the tracks. Page requests bypass
/// the HTTP cache so delayed responses cannot seed a new account's snapshot.
async fn fetch_library_song_tracks(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
) -> Result<Vec<TrackItem>, ApiError> {
    let sort = sort.filter(|s| !s.is_empty());
    if let Some(tracks) = client.cached_library_song_snapshot(lang, sort).await {
        return Ok(tracks);
    }
    // A background warm-up and a search both want the whole list; sharing one
    // traversal keeps them from downloading 664 pages twice.
    let load_lock = client.library_songs_load_lock();
    let _load_guard = load_lock.lock().await;
    if let Some(tracks) = client.cached_library_song_snapshot(lang, sort).await {
        return Ok(tracks);
    }
    traverse_library_song_tracks(client, lang, sort).await
}

fn map_library_items(body: &Value) -> Vec<LockupItem> {
    let mapper = ResourceMapper::from_response(body);
    extract_data_identifiers(body)
        .into_iter()
        .filter_map(|ident| {
            let res = mapper.resource(&ident.id, &ident.resource_type)?;
            let mut lockup = lockup_from_value(res);
            if let Some(cat) = mapper.related(res, "catalog").into_iter().next() {
                if lockup.artwork_url.is_empty() {
                    lockup.artwork_url = artwork_from_value(cat, 300);
                }
                if lockup.catalog_id.is_empty() {
                    lockup.catalog_id = cat
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                }
            }
            Some(lockup)
        })
        .collect()
}

fn normalize_resource_type<'a>(resource_type: &'a str, id: &str) -> &'a str {
    match resource_type.trim() {
        "song" | "songs" => {
            if id.starts_with("i.") {
                "library-songs"
            } else {
                "songs"
            }
        }
        "library-song" => "library-songs",
        "album" | "albums" => {
            if id.starts_with("l.") {
                "library-albums"
            } else {
                "albums"
            }
        }
        "library-album" => "library-albums",
        "playlist" | "playlists" => {
            if id.starts_with("p.") {
                "library-playlists"
            } else {
                "playlists"
            }
        }
        "library-playlist" => "library-playlists",
        "artist" | "artists" => {
            if id.starts_with("r.") {
                "library-artists"
            } else {
                "artists"
            }
        }
        "library-artist" => "library-artists",
        "music-video" | "musicVideo" | "music-videos" => {
            if id.starts_with("i.") {
                "library-music-videos"
            } else {
                "music-videos"
            }
        }
        "library-music-video" => "library-music-videos",
        "" => {
            if id.starts_with("i.") {
                "library-songs"
            } else if id.starts_with("l.") {
                "library-albums"
            } else if id.starts_with("p.") {
                "library-playlists"
            } else if id.starts_with("r.") {
                "library-artists"
            } else {
                "songs"
            }
        }
        other => other,
    }
}

pub async fn add_to_library(
    client: &AmpClient,
    lang: &str,
    resource_type: &str,
    id: &str,
) -> Result<(), ApiError> {
    let norm_type = normalize_resource_type(resource_type, id);
    let q = AmpQuery::new(lang)
        .without_format_map()
        .param(format!("ids[{norm_type}]"), id)
        .param("representation", "ids");
    client.post_json("/v1/me/library", &q, None).await?;
    Ok(())
}

/// Deletes an item from the library. The endpoint only accepts library ids, so
/// a catalog id is first resolved to the library id it is linked to.
pub async fn delete_from_library(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    resource_type: &str,
    id: &str,
) -> Result<(), ApiError> {
    let norm_type = normalize_resource_type(resource_type, id);
    let library_id = if norm_type.starts_with("library-") {
        id.to_owned()
    } else {
        let path = format!("/v1/catalog/{sf}/{norm_type}/{id}");
        let q = AmpQuery::new(lang)
            .without_format_map()
            .param("relate", "library");
        let body = client.get_json_no_cache(&path, &q).await?;
        parse_related_library_id(&body)
            .ok_or_else(|| ApiError::EmptyBody(format!("{path}?relate=library")))?
    };
    let q = AmpQuery::new(lang).without_format_map();
    client
        .delete_json(&library_delete_path(norm_type, &library_id), &q)
        .await?;
    Ok(())
}

fn library_delete_path(norm_type: &str, library_id: &str) -> String {
    let collection = norm_type.strip_prefix("library-").unwrap_or(norm_type);
    format!("/v1/me/library/{collection}/{library_id}")
}

fn parse_related_library_id(body: &Value) -> Option<String> {
    body.pointer("/data/0/relationships/library/data/0/id")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

pub async fn set_favorite(
    client: &AmpClient,
    lang: &str,
    resource_type: &str,
    id: &str,
    favorited: bool,
) -> Result<(), ApiError> {
    let norm_type = normalize_resource_type(resource_type, id);
    let q = AmpQuery::new(lang)
        .without_format_map()
        .param(format!("ids[{norm_type}]"), id);
    if favorited {
        client.post_json("/v1/me/favorites", &q, None).await?;
    } else {
        client.delete_json("/v1/me/favorites", &q).await?;
    }
    Ok(())
}

pub async fn set_rating(
    client: &AmpClient,
    lang: &str,
    resource_type: &str,
    id: &str,
    value: Option<i8>,
) -> Result<(), ApiError> {
    let norm_type = normalize_resource_type(resource_type, id);
    let q = AmpQuery::new(lang).without_format_map();
    let path = format!("/v1/me/ratings/{norm_type}/{id}");
    match value {
        Some(v) => {
            let body = serde_json::json!({
                "type": "rating",
                "attributes": { "value": v }
            });
            client.put_json(&path, &q, Some(body)).await?;
        }
        None => {
            client.delete_json(&path, &q).await?;
        }
    }
    Ok(())
}

pub async fn add_to_playlist(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
    track_id: &str,
    track_type: &str,
) -> Result<(), ApiError> {
    let norm_type = normalize_resource_type(track_type, track_id);
    let q = AmpQuery::new(lang)
        .without_format_map()
        .param("representation", "resources");
    let body = serde_json::json!({
        "data": [{ "id": track_id, "type": norm_type }]
    });
    client
        .post_json(
            &format!("/v1/me/library/playlists/{playlist_id}/tracks"),
            &q,
            Some(body),
        )
        .await?;
    Ok(())
}

pub async fn create_playlist(
    client: &AmpClient,
    lang: &str,
    name: &str,
    description: &str,
    is_public: bool,
) -> Result<Value, ApiError> {
    let mut q = AmpQuery::new(lang).without_format_map();
    if is_public {
        q = q.param("with", "shared");
    }
    let mut attrs = serde_json::Map::new();
    attrs.insert("name".into(), Value::String(name.to_owned()));
    if !description.trim().is_empty() {
        attrs.insert("description".into(), Value::String(description.to_owned()));
    }
    attrs.insert("isPublic".into(), Value::Bool(is_public));
    let body = serde_json::json!({ "attributes": attrs });
    client
        .post_json("/v1/me/library/playlists", &q, Some(body))
        .await
}

pub async fn fetch_library_songs_page(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<PageData, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("offset", offset.to_string())
        .param("limit", limit.max(1).to_string())
        .param("meta", "sorts")
        .param("include[library-songs]", "albums,artists,catalog")
        .param("include[songs]", "artists")
        .param("fields[artists]", "name,url");
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        q = q.param("sort", s);
    }
    let body = client.get_json("/v1/me/library/songs", &q).await?;
    let mapper = ResourceMapper::from_response(&body);
    let tracks: Vec<TrackItem> = extract_data_identifiers(&body)
        .into_iter()
        .enumerate()
        .filter_map(|(i, ident)| {
            let res = mapper.resource(&ident.id, &ident.resource_type)?;
            Some(track_with_catalog_fallback(
                &mapper,
                res,
                (offset + i + 1) as u32,
            ))
        })
        .collect();
    Ok(PageData {
        title: "Songs".into(),
        tracks,
        ..Default::default()
    })
}

/// One window of the Songs list: tracks plus their personal ratings, and the
/// raw number of identifiers the API page reported before any were dropped.
pub async fn fetch_library_songs_window(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<(Vec<TrackItem>, usize), ApiError> {
    let limit = limit.clamp(1, LIBRARY_SONGS_PAGE);
    let q = library_songs_query_with_limit(lang, sort.filter(|s| !s.is_empty()), offset, limit);
    let body = client.get_json("/v1/me/library/songs", &q).await?;
    let mapper = ResourceMapper::from_response(&body);
    let identifiers = extract_data_identifiers(&body);
    let raw_count = identifiers.len();
    let mut tracks: Vec<TrackItem> = identifiers
        .into_iter()
        .enumerate()
        .filter_map(|(i, ident)| {
            let res = mapper.resource(&ident.id, &ident.resource_type)?;
            Some(track_with_catalog_fallback(
                &mapper,
                res,
                (offset + i + 1) as u32,
            ))
        })
        .collect();

    let lib_ids: Vec<String> = tracks
        .iter()
        .filter(|t| t.id.starts_with("i."))
        .map(|t| t.id.clone())
        .collect();
    let lib_refs: Vec<&str> = lib_ids.iter().map(String::as_str).collect();
    let ratings = fetch_library_user_states(client, lang, "library-songs", &lib_refs).await;
    for tr in &mut tracks {
        if let Some(&r) = ratings.get(&tr.id) {
            tr.rating = r;
            tr.is_favorited = r == 1;
        }
    }
    Ok((tracks, raw_count))
}

pub async fn fetch_library_songs_window_for_storefront(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    sort: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<(Vec<TrackItem>, usize), ApiError> {
    let (mut tracks, raw_count) =
        fetch_library_songs_window(client, lang, sort, offset, limit).await?;
    hydrate_tracks_artists(client, sf, lang, &mut tracks).await;
    Ok((tracks, raw_count))
}

pub async fn fetch_library_albums_page(
    client: &AmpClient,
    lang: &str,
    sort: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<PageData, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("offset", offset.to_string())
        .param("limit", limit.max(1).to_string())
        .param("includeOnly", "catalog,artists")
        .param("include[library-albums]", "catalog,artists")
        .param("include[albums]", "artists")
        .param("fields[artists]", "name,url")
        .param("fields[albums]", LIBRARY_ALBUM_FIELDS)
        .param("meta", "sorts");
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        q = q.param("sort", s);
    }
    let body = client.get_json("/v1/me/library/albums", &q).await?;
    let items = map_library_items(&body);
    let shelves = if items.is_empty() {
        Vec::new()
    } else {
        vec![ShelfSection {
            id: "library-albums".into(),
            title: "Albums".into(),
            kind: "lockup".into(),
            items,
            ..Default::default()
        }]
    };
    Ok(PageData {
        title: "Albums".into(),
        shelves,
        ..Default::default()
    })
}

fn parse_collection_total(body: &Value) -> Option<u64> {
    body.pointer("/meta/total").and_then(Value::as_u64)
}

fn parse_recently_added_top_ids(body: &Value) -> Vec<String> {
    extract_data_identifiers(body)
        .into_iter()
        .map(|ident| ident.id)
        .collect()
}

fn parse_playlist_fingerprints(body: &Value) -> Vec<(String, String)> {
    let mapper = ResourceMapper::from_response(body);
    if let Some(arr) = body.get("data").and_then(Value::as_array) {
        return arr
            .iter()
            .filter_map(|item| {
                let resolved = resolve_or_inline(&mapper, item);
                let id = resolved
                    .get("id")
                    .or_else(|| item.get("id"))
                    .and_then(Value::as_str)?
                    .to_owned();
                if id.is_empty() {
                    return None;
                }
                let modified = attr_str(resolved, "lastModifiedDate");
                Some((id, modified))
            })
            .collect();
    }
    extract_data_identifiers(body)
        .into_iter()
        .map(|ident| {
            let modified = mapper
                .resource(&ident.id, &ident.resource_type)
                .map(|v| attr_str(v, "lastModifiedDate"))
                .unwrap_or_default();
            (ident.id, modified)
        })
        .collect()
}

pub async fn fetch_library_collection_total(
    client: &AmpClient,
    lang: &str,
    path: &str,
) -> Result<Option<u64>, ApiError> {
    let q = AmpQuery::new(lang).param("limit", "1").param("offset", "0");
    let resp = client
        .get_json_with_meta_no_cache(AmpHost::Default, path, &q)
        .await?;
    Ok(parse_collection_total(&resp.body))
}

pub async fn fetch_library_recently_added_top_ids(
    client: &AmpClient,
    lang: &str,
    limit: usize,
) -> Result<Vec<String>, ApiError> {
    let q = AmpQuery::new(lang)
        .param("limit", limit.clamp(1, 25).to_string())
        .param("omit[resource]", "autos");
    let resp = client
        .get_json_with_meta_no_cache(AmpHost::Default, "/v1/me/library/recently-added", &q)
        .await?;
    Ok(parse_recently_added_top_ids(&resp.body))
}

pub async fn fetch_library_playlist_fingerprints(
    client: &AmpClient,
    lang: &str,
) -> Result<Vec<(String, String)>, ApiError> {
    let q = AmpQuery::new(lang)
        .param("limit", "100")
        .param("offset", "0")
        .param("fields[library-playlists]", "lastModifiedDate")
        .param("omit[resource]", "autos");
    let first = client
        .get_json_with_meta_no_cache(AmpHost::Default, "/v1/me/library/playlists", &q)
        .await?;
    let mut fingerprints = parse_playlist_fingerprints(&first.body);
    let mut next_href = first
        .body
        .get("next")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned);
    for _ in 0..4 {
        let Some(href) = next_href.take() else {
            break;
        };
        let Ok(next_body) =
            crate::extended_endpoints::fetch_next_cursor(client, AmpHost::Default, &href, lang)
                .await
        else {
            break;
        };
        fingerprints.extend(parse_playlist_fingerprints(&next_body));
        next_href = next_body
            .get("next")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(str::to_owned);
    }
    fingerprints.sort_by(|a, b| a.0.cmp(&b.0));
    fingerprints.dedup_by(|a, b| a.0 == b.0);
    Ok(fingerprints)
}

#[cfg(test)]
mod probe_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_collection_total_and_recent_ids() {
        let body = json!({
            "data": [
                { "id": "l.1", "type": "library-albums" },
                { "id": "p.2", "type": "library-playlists" }
            ],
            "meta": { "total": 42 }
        });
        assert_eq!(parse_collection_total(&body), Some(42));
        assert_eq!(
            parse_recently_added_top_ids(&body),
            vec!["l.1".to_owned(), "p.2".to_owned()]
        );
    }

    #[test]
    fn parses_playlist_fingerprints() {
        let body = json!({
            "data": [
                {
                    "id": "p.b",
                    "type": "library-playlists",
                    "attributes": { "lastModifiedDate": "2026-12-01T10:00:00Z" }
                },
                {
                    "id": "p.a",
                    "type": "library-playlists",
                    "attributes": { "lastModifiedDate": "2026-12-02T12:00:00Z" }
                }
            ]
        });
        let fp = parse_playlist_fingerprints(&body);
        assert_eq!(
            fp,
            vec![
                ("p.b".to_owned(), "2026-12-01T10:00:00Z".to_owned()),
                ("p.a".to_owned(), "2026-12-02T12:00:00Z".to_owned()),
            ]
        );
    }
}

#[cfg(test)]
mod delete_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn library_delete_path_uses_plain_collection_name() {
        assert_eq!(
            library_delete_path("library-albums", "l.1"),
            "/v1/me/library/albums/l.1"
        );
        assert_eq!(
            library_delete_path("library-songs", "i.1"),
            "/v1/me/library/songs/i.1"
        );
    }

    #[test]
    fn parses_related_library_id() {
        let body = json!({
            "data": [{
                "id": "123",
                "type": "albums",
                "relationships": {
                    "library": { "data": [{ "id": "l.abc", "type": "library-albums" }] }
                }
            }]
        });
        assert_eq!(parse_related_library_id(&body), Some("l.abc".to_owned()));
        let not_in_library = json!({ "data": [{ "id": "123", "type": "albums" }] });
        assert_eq!(parse_related_library_id(&not_in_library), None);
    }
}
