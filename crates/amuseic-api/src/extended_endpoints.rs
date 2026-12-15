use crate::client::{AmpClient, AmpHost, AmpResponse, ApiError};
use crate::query::AmpQuery;
use serde_json::{Value, json};

pub async fn fetch_charts(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    genre: Option<&str>,
) -> Result<Value, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("limit", "50")
        .param("include", "tracks")
        .param(
            "fields[albums]",
            "artistName,artistUrl,artwork,contentRating,editorialArtwork,name,playParams,releaseDate,url,trackCount",
        )
        .param(
            "fields[playlists]",
            "artistName,artistUrl,artwork,contentRating,editorialArtwork,name,playParams,releaseDate,url,curatorName",
        )
        .param("include[songs]", "artists")
        .param("relate[songs]", "albums")
        .param("include[albums]", "artists")
        .param("include[music-videos]", "artists")
        .param("fields[artists]", "name")
        .param("omit[resource]", "autos")
        .add_to_set("with", &["cityCharts", "dailyGlobalTopCharts"])
        .add_to_set("types", &["albums", "songs", "music-videos", "playlists"])
        .add_to_set("extend", &["artistUrl"]);
    let g = genre.filter(|s| !s.is_empty()).unwrap_or("34");
    q = q.param("genre", g);
    client
        .get_json(&format!("/v1/catalog/{sf}/charts"), &q)
        .await
}

pub async fn fetch_genres(client: &AmpClient, sf: &str, lang: &str) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .param("ids[l]", lang)
        .param("ids[platform]", "mac");
    client
        .get_json(&format!("/v1/catalog/{sf}/genres"), &q)
        .await
}

pub async fn fetch_room(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .param("omit[resource:artists]", "autos")
        .param("relate[songs]", "albums")
        .param("include[albums]", "artists,composers")
        .param("include[songs]", "artists,composers")
        .param("fields[albums]", "artistName,artistUrl,artwork,contentRating,editorialArtwork,editorialNotes,name,playParams,releaseDate,url,trackCount")
        .param("extend[albums]", "artistUrl")
        .set_art_url(&["c", "f"])
        .add_to_set("extend", &["offers", "seoTitle", "seoDescription"]);
    client
        .get_edge_json(&format!("/v1/editorial/{sf}/rooms/{id}"), &q)
        .await
}

pub async fn fetch_multiroom(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .add_to_set(
            "extend",
            &[
                "editorialArtwork",
                "uber",
                "lockupStyle",
                "seoTitle",
                "seoDescription",
            ],
        )
        .set_art_url(&["c", "f"]);
    client
        .get_edge_json(&format!("/v1/editorial/{sf}/multirooms/{id}"), &q)
        .await
}

pub async fn fetch_multiplex(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang);
    client
        .get_edge_json(&format!("/v1/editorial/{sf}/multiplex/{id}"), &q)
        .await
}

pub async fn fetch_artist_view(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    artist_id: &str,
    section_id: &str,
    offset: usize,
    limit: usize,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include[songs]", "artists,composers")
        .param("include[albums]", "artists,composers")
        .param("include[music-videos]", "artists,composers")
        .param("limit", limit.max(1).to_string())
        .param("offset", offset.to_string())
        .add_to_set("with", &["attributes"]);
    client
        .get_json(
            &format!("/v1/catalog/{sf}/artists/{artist_id}/view/{section_id}"),
            &q,
        )
        .await
}

pub async fn fetch_catalog_playlist_tracks(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    playlist_id: &str,
    offset: usize,
    limit: usize,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include[songs]", "artists,composers")
        .param("fields[artists]", "name,url")
        .param("fields[library-songs]", "id,artwork,url")
        .param("omit[resource]", "autos")
        .param("offset", offset.to_string())
        .param("limit", limit.max(1).to_string());
    client
        .get_json(
            &format!("/v1/catalog/{sf}/playlists/{playlist_id}/tracks"),
            &q,
        )
        .await
}

pub async fn fetch_tv_seasons(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    ids: &[&str],
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .param("ids", ids.join(","))
        .param("include", "episodes")
        .add_to_set("extend", &["credits", "editorialArtwork"]);
    client
        .get_json(&format!("/v1/catalog/{sf}/tv-seasons"), &q)
        .await
}

pub async fn fetch_contents(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
    by_post_filter: bool,
) -> Result<Value, ApiError> {
    let mut q = AmpQuery::new(lang).param("include", "artists,curator");
    if by_post_filter {
        q = q.param("filter[post]", id);
    } else {
        q = q.param("ids", id);
    }
    client
        .get_json(&format!("/v1/catalog/{sf}/contents"), &q)
        .await
}

#[derive(Debug, Clone, Default)]
pub struct ConcertsHubOptions<'a> {
    pub geo_hash: Option<&'a str>,
    pub date_filter: Option<&'a str>,
    pub genre_ids: &'a [&'a str],
}

pub async fn fetch_concerts_hub(
    client: &AmpClient,
    lang: &str,
    hub_id: &str,
    containers: &[&str],
) -> Result<Value, ApiError> {
    fetch_concerts_hub_with_options(
        client,
        lang,
        hub_id,
        containers,
        ConcertsHubOptions::default(),
    )
    .await
}

pub async fn fetch_concerts_hub_with_options(
    client: &AmpClient,
    lang: &str,
    hub_id: &str,
    containers: &[&str],
    opts: ConcertsHubOptions<'_>,
) -> Result<Value, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("include[concerts]", "venues,artists")
        .param("omit[resource]", "autos")
        .param("art[artists:url]", "c")
        .param("limit[concerts-this-week]", "12")
        .param("limit[concerts-next-week]", "12")
        .add_to_set("extend", &["editorialArtwork", "hero"]);
    if !containers.is_empty() {
        q = q.param("containers", containers.join(","));
    }
    if let Some(gh) = opts.geo_hash.filter(|s| !s.is_empty()) {
        q = q.param("geoHashLocation", gh);
    }
    if let Some(df) = opts.date_filter.filter(|s| !s.is_empty()) {
        q = q.param("filter[date]", df);
    }
    if !opts.genre_ids.is_empty() {
        q = q.param("filter[genre]", opts.genre_ids.join(","));
    }
    let body = client
        .get_json(&format!("/v1/concerts/{hub_id}/hub"), &q)
        .await?;
    let is_empty = body
        .get("data")
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty);
    if is_empty
        && hub_id != "global"
        && let Ok(global_body) = client.get_json("/v1/concerts/global/hub", &q).await
    {
        return Ok(global_body);
    }
    Ok(body)
}

pub async fn fetch_concert_detail(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .param("include[concerts]", "venues,artists,playlists")
        .param("fields[artists]", "artwork,name")
        .param("include[artists]", "default-playable-content")
        .param(
            "extend[concerts]",
            "tickets,eventDataProviders,ticketDataProvider",
        )
        .param("omit[resource]", "autos")
        .param("limit[more-upcoming-concerts]", "5")
        .add_to_set("views", &["more-upcoming-concerts"])
        .set_art_url(&["c", "f"]);
    client
        .get_json(&format!("/v1/catalog/{sf}/concerts/{id}"), &q)
        .await
}

pub async fn fetch_artist_concerts(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    id: &str,
    geo_hash: Option<&str>,
) -> Result<Value, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("fields[artists]", "artwork,name")
        .param("include[concerts]", "venues")
        .add_to_set("views", &["all-upcoming-concerts"])
        .set_art_url(&["c", "f"]);
    if let Some(gh) = geo_hash.filter(|s| !s.is_empty()) {
        q = q
            .param("geoHashLocation", gh)
            .add_to_set("views", &["nearby-upcoming-concerts"]);
    }
    client
        .get_json(&format!("/v1/catalog/{sf}/artists/{id}"), &q)
        .await
}

pub async fn submit_concern(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    concern_payload: Value,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang).without_format_map();
    client
        .post_json(
            &format!("/v1/catalog/{sf}/concerns"),
            &q,
            Some(concern_payload),
        )
        .await
}

pub async fn fetch_storefronts(client: &AmpClient, lang: &str) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang).without_format_map();
    client.get_json("/v1/storefronts", &q).await
}

pub async fn fetch_next_cursor(
    client: &AmpClient,
    host: AmpHost,
    next_href: &str,
    lang: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang);
    match host {
        AmpHost::Default => client.get_json(next_href, &q).await,
        AmpHost::Edge => client.get_edge_json(next_href, &q).await,
    }
}

pub async fn fetch_me_storefront(client: &AmpClient, lang: &str) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang).without_format_map();
    client.get_json("/v1/me/storefront", &q).await
}

pub async fn fetch_recommendations_see_all(
    client: &AmpClient,
    lang: &str,
    recommendation_id: &str,
    tz_offset: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .with_timezone(tz_offset)
        .param("action", "refresh")
        .param("name", "listen-now")
        .param("extend", "artistUrl")
        .param("include[personal-recommendation]", "contents")
        .param("include[library-playlists]", "catalog")
        .param("limit[contents]", "100")
        .param("omit[resource]", "autos")
        .add_to_set("with", &["library", "social", "friendsMix"])
        .add_to_set(
            "types",
            &[
                "artists",
                "albums",
                "concerts",
                "editorial-items",
                "library-albums",
                "library-playlists",
                "music-movies",
                "playlists",
                "stations",
                "uploaded-audios",
            ],
        );
    client
        .get_json(
            &format!("/v1/me/recommendations/{recommendation_id}/view/see-all"),
            &q,
        )
        .await
}

pub async fn fetch_playlist_suggested_songs(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
    save: bool,
) -> Result<Value, ApiError> {
    let mut q = AmpQuery::new(lang)
        .param("omit[resource]", "autos")
        .param("contexts", "playlist-suggested-songs")
        .param("include[songs]", "artists")
        .add_to_set("types", &["songs"])
        .param("limit", "20")
        .param("meta", "source")
        .param(
            "fields[songs]",
            "artwork,name,url,artistName,albumName,previews",
        );
    if save {
        q = q.param("action", "save");
    }
    let body = json!({
        "targetContent": {
            "id": playlist_id,
            "type": "library-playlists"
        }
    });
    client
        .post_json("/v1/me/recommendations/suggested", &q, Some(body))
        .await
}

pub async fn fetch_recent_radio_stations(
    client: &AmpClient,
    lang: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .param("limit", "30")
        .param("include[stations]", "radio-show")
        .param("omit[resource]", "autos");
    client
        .get_json_no_cache("/v1/me/recent/radio-stations", &q)
        .await
}

pub async fn fetch_taste_preferences(client: &AmpClient, lang: &str) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang);
    client.get_json("/v1/me/taste/taste-preferences", &q).await
}

pub async fn submit_taste_preferences(
    client: &AmpClient,
    lang: &str,
    bubbles: Value,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang);
    client
        .post_json(
            "/v1/me/taste/taste-preferences",
            &q,
            Some(json!({ "data": bubbles })),
        )
        .await
}

pub async fn update_notification_settings(
    client: &AmpClient,
    lang: &str,
    artists_and_shows: bool,
    friends: bool,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang);
    let body = json!({
        "attributes": {
            "notificationSettings": {
                "push": {
                    "notifications.music.account.artistsAndShows": artists_and_shows,
                    "notifications.music.account.friends": friends
                }
            }
        }
    });
    client.patch_json("/v1/me/account", &q, Some(body)).await?;
    Ok(())
}

pub async fn update_library_playlist(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
    name: Option<&str>,
    description: Option<&str>,
    is_public: Option<bool>,
) -> Result<Value, ApiError> {
    let mut attrs = serde_json::Map::new();
    if let Some(n) = name {
        attrs.insert("name".into(), Value::String(n.to_owned()));
    }
    if let Some(d) = description {
        attrs.insert("description".into(), Value::String(d.to_owned()));
    }
    if let Some(p) = is_public {
        attrs.insert("isPublic".into(), Value::Bool(p));
    }
    // Match Apple Music web JS (UpdatePlaylistIntent): pass with=shared when making public.
    let mut q = AmpQuery::new(lang).without_format_map();
    if is_public == Some(true) {
        q = q.param("with", "shared");
    }
    let res = client
        .patch_json(
            &format!("/v1/me/library/playlists/{playlist_id}"),
            &q,
            Some(json!({ "attributes": attrs })),
        )
        .await?;
    client
        .invalidate_cache_containing("/v1/me/library/playlists")
        .await;
    client
        .invalidate_cache_containing("/v1/me/library/playlist-folders")
        .await;
    Ok(res)
}

pub async fn fetch_library_playlist_track_ids(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
) -> Result<Vec<(String, String)>, ApiError> {
    // Match Apple Music web JS (requestAllPlaylistTrackIds / Hwe):
    // paginate GET /v1/me/library/playlists/{id}/tracks?omit[resource]=autos and validate meta.total
    // so we never risk overwriting a large playlist with a truncated prefix on PUT.
    let q = AmpQuery::new(lang)
        .without_format_map()
        .param("omit[resource]", "autos");
    let mut out: Vec<(String, String)> = Vec::new();
    let mut expected_total: Option<usize> = None;
    let mut next_path: Option<String> =
        Some(format!("/v1/me/library/playlists/{playlist_id}/tracks"));
    let mut first = true;
    for _ in 0..100 {
        let Some(path) = next_path.take() else {
            break;
        };
        let body = if first {
            first = false;
            client.get_json_no_cache(&path, &q).await?
        } else {
            let empty_q = AmpQuery::new(lang).without_format_map();
            client.get_json_no_cache(&path, &empty_q).await?
        };
        if expected_total.is_none() {
            expected_total = body
                .pointer("/meta/total")
                .and_then(Value::as_u64)
                .map(|n| n as usize);
        }
        if let Some(arr) = body.get("data").and_then(Value::as_array) {
            for item in arr {
                let id = item.get("id").and_then(Value::as_str).unwrap_or("").trim();
                let kind = item
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("library-songs")
                    .trim();
                if !id.is_empty() {
                    out.push((id.to_owned(), kind.to_owned()));
                }
            }
        }
        next_path = body
            .get("next")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
    }
    if next_path.is_some()
        || expected_total.is_some_and(|total| total > out.len() && out.len() >= 1000)
    {
        return Err(ApiError::Http(format!(
            "Playlist track pagination incomplete ({} fetched, total {:?}); aborting to prevent truncation",
            out.len(),
            expected_total
        )));
    }
    Ok(out)
}

pub async fn reorder_library_playlist_tracks(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
    tracks: &[(&str, &str)],
) -> Result<Value, ApiError> {
    let data: Vec<Value> = tracks
        .iter()
        .map(|(id, kind)| json!({ "id": id, "type": kind }))
        .collect();
    let q = AmpQuery::new(lang).without_format_map();
    let res = client
        .put_json(
            &format!("/v1/me/library/playlists/{playlist_id}/tracks"),
            &q,
            Some(json!({ "data": data })),
        )
        .await?;
    client
        .invalidate_cache_containing("/v1/me/library/playlists")
        .await;
    Ok(res)
}

pub async fn remove_library_playlist_tracks(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
    library_song_ids: &[&str],
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang)
        .without_format_map()
        .param("ids[library-songs]", library_song_ids.join(","))
        .param("mode", "all");
    client
        .delete_json(
            &format!("/v1/me/library/playlists/{playlist_id}/tracks"),
            &q,
        )
        .await?;
    client
        .invalidate_cache_containing("/v1/me/library/playlists")
        .await;
    Ok(())
}

pub async fn delete_library_playlist(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_format_map();
    client
        .delete_json(&format!("/v1/me/library/playlists/{playlist_id}"), &q)
        .await?;
    client
        .invalidate_cache_containing("/v1/me/library/playlists")
        .await;
    client
        .invalidate_cache_containing("/v1/me/library/playlist-folders")
        .await;
    Ok(())
}

pub async fn search_songs_for_playlist(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    term: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .param("term", term)
        .param("types", "songs")
        .param("limit", "15")
        .param("omit[resource]", "autos");
    let body = client
        .get_json(&format!("/v1/catalog/{sf}/search"), &q)
        .await?;
    let songs = body
        .pointer("/results/songs/data")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let items: Vec<Value> = songs
        .into_iter()
        .filter_map(|item| {
            let id = item.get("id").and_then(Value::as_str)?.trim().to_owned();
            if id.is_empty() {
                return None;
            }
            let kind = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("songs")
                .to_owned();
            let attrs = item.get("attributes")?;
            let title = attrs
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let artist_name = attrs
                .get("artistName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let album_name = attrs
                .get("albumName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let duration_ms = attrs
                .get("durationInMillis")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let is_explicit = attrs
                .get("contentRating")
                .and_then(Value::as_str)
                .is_some_and(|r| r.eq_ignore_ascii_case("explicit"));
            let artwork_url = attrs
                .pointer("/artwork/url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .replace("{w}", "120")
                .replace("{h}", "120")
                .replace("{f}", "jpg");
            Some(json!({
                "id": id,
                "catalog_id": id,
                "kind": kind,
                "title": title,
                "artist_name": artist_name,
                "album_name": album_name,
                "duration_ms": duration_ms,
                "artwork_url": artwork_url,
                "is_explicit": is_explicit,
            }))
        })
        .collect();
    Ok(Value::Array(items))
}

pub async fn resolve_library_playlist_catalog(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang);
    client
        .post_json(
            &format!("/v1/me/library/playlists/{playlist_id}/catalog"),
            &q,
            None,
        )
        .await
}

pub async fn create_library_playlist_folder(
    client: &AmpClient,
    lang: &str,
    name: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang).without_format_map();
    let body = json!({
        "attributes": { "name": name }
    });
    let res = client
        .post_json("/v1/me/library/playlist-folders", &q, Some(body))
        .await?;
    client
        .invalidate_cache_containing("/v1/me/library/playlist-folders")
        .await;
    Ok(res)
}

pub async fn move_library_playlist_to_folder(
    client: &AmpClient,
    lang: &str,
    playlist_id: &str,
    folder_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_format_map();
    let body = json!({
        "data": [{ "id": folder_id, "type": "library-playlist-folders" }]
    });
    client
        .put_json(
            &format!("/v1/me/library/playlists/{playlist_id}/parent"),
            &q,
            Some(body),
        )
        .await?;
    client
        .invalidate_cache_containing("/v1/me/library/playlist-folders")
        .await;
    Ok(())
}

pub async fn fetch_library_import_progress(
    client: &AmpClient,
    lang: &str,
    session_id: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang);
    client
        .get_json(
            &format!("/v1/me/library/import/jobs/{session_id}/progress"),
            &q,
        )
        .await
}

pub async fn fetch_me_social_profile(
    client: &AmpClient,
    lang: &str,
    include_shareable: bool,
) -> Result<Value, ApiError> {
    if include_shareable {
        let q = AmpQuery::new(lang)
            .without_platform()
            .param("include", "shareable-playlists")
            .add_to_set("extend", &["hideListeningTo"]);
        match client.get_json_no_cache("/v1/me/social/profile", &q).await {
            Ok(v) => return Ok(v),
            Err(ApiError::BadStatus { status: 400, .. }) => {
                let fallback = AmpQuery::new(lang)
                    .without_platform()
                    .param("include", "shareable-playlists");
                return client
                    .get_json_no_cache("/v1/me/social/profile", &fallback)
                    .await;
            }
            Err(e) => return Err(e),
        }
    }

    let full = AmpQuery::new(lang)
        .without_platform()
        .param(
            "include",
            "followers,followees,pending-followers,shared-playlists,listening-to",
        )
        .param("relate[playlists]", "library")
        .add_to_set(
            "extend",
            &["followState", "pendingFollowersCount", "hideListeningTo"],
        );
    match client
        .get_json_no_cache("/v1/me/social/profile", &full)
        .await
    {
        Ok(v) => return Ok(v),
        Err(ApiError::BadStatus { status: 400, .. }) => {}
        Err(e) => return Err(e),
    }

    let q = AmpQuery::new(lang)
        .without_platform()
        .param("include", "shared-playlists")
        .add_to_set("extend", &["followState", "hideListeningTo"]);
    match client.get_json_no_cache("/v1/me/social/profile", &q).await {
        Ok(v) => Ok(v),
        Err(ApiError::BadStatus { status: 400, .. }) => {
            let fallback = AmpQuery::new(lang)
                .without_platform()
                .add_to_set("extend", &["followState"]);
            match client
                .get_json_no_cache("/v1/me/social/profile", &fallback)
                .await
            {
                Ok(v) => Ok(v),
                Err(ApiError::BadStatus { status: 400, .. }) => {
                    let bare = AmpQuery::new(lang).without_platform();
                    client
                        .get_json_no_cache("/v1/me/social/profile", &bare)
                        .await
                }
                Err(e) => Err(e),
            }
        }
        Err(e) => Err(e),
    }
}

pub async fn update_me_social_profile(
    client: &AmpClient,
    lang: &str,
    attributes: Value,
    allow_non_subscribers: bool,
) -> Result<Value, ApiError> {
    let mut q = AmpQuery::new(lang).without_platform().without_format_map();
    if allow_non_subscribers {
        q = q.param("with", "nonSubscribers");
    }
    client
        .patch_json(
            "/v1/me/social/profile",
            &q,
            Some(json!({ "attributes": attributes })),
        )
        .await
}

pub async fn fetch_social_profiles(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    ids: &[&str],
) -> Result<Value, ApiError> {
    let path = format!("/v1/social/{sf}/social-profiles");
    let full = AmpQuery::new(lang)
        .without_platform()
        .param("ids", ids.join(","))
        .param(
            "include",
            "followers,followees,shared-playlists,listening-to",
        )
        .add_to_set("extend", &["followState"])
        .set_art_url(&["c", "f"]);
    match client.get_json(&path, &full).await {
        Ok(v) => return Ok(v),
        Err(ApiError::BadStatus { status: 400, .. }) => {}
        Err(e) => return Err(e),
    }

    let q = AmpQuery::new(lang)
        .without_platform()
        .param("ids", ids.join(","))
        .param("include", "shared-playlists")
        .add_to_set("extend", &["followState"])
        .set_art_url(&["c", "f"]);
    match client.get_json(&path, &q).await {
        Ok(v) => Ok(v),
        Err(ApiError::BadStatus { status: 400, .. }) => {
            fetch_social_profiles_light(client, sf, lang, ids).await
        }
        Err(e) => Err(e),
    }
}

pub async fn fetch_social_profiles_light(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    ids: &[&str],
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .without_platform()
        .param("ids", ids.join(","))
        .add_to_set("extend", &["followState"])
        .set_art_url(&["c", "f"]);
    client
        .get_json(&format!("/v1/social/{sf}/social-profiles"), &q)
        .await
}

pub async fn resolve_social_handle(
    client: &AmpClient,
    lang: &str,
    handle: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .without_platform()
        .param("filter[handle]", handle)
        .add_to_set("extend", &["followState"]);
    client.get_json("/v1/social/us/social-profiles", &q).await
}

pub async fn fetch_suggested_handles(client: &AmpClient, lang: &str) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang).without_platform();
    client.get_json("/v1/me/social/suggested-handles", &q).await
}

pub async fn follow_social_profiles(
    client: &AmpClient,
    lang: &str,
    profile_ids: &[&str],
) -> Result<(), ApiError> {
    let data: Vec<Value> = profile_ids
        .iter()
        .map(|id| json!({ "id": id, "type": "social-profiles" }))
        .collect();
    let q = AmpQuery::new(lang).without_platform();
    client
        .post_json(
            "/v1/me/social/profile/followees",
            &q,
            Some(json!({ "data": data })),
        )
        .await?;
    Ok(())
}

pub async fn unfollow_social_profile(
    client: &AmpClient,
    lang: &str,
    profile_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_platform();
    client
        .delete_json_with_body(
            "/v1/me/social/profile/followees",
            &q,
            json!({ "data": [{ "id": profile_id, "type": "social-profiles" }] }),
        )
        .await?;
    Ok(())
}

pub async fn accept_follow_request(
    client: &AmpClient,
    lang: &str,
    profile_id: &str,
) -> Result<(), ApiError> {
    accept_follow_requests_batch(client, lang, &[profile_id]).await
}

pub async fn accept_follow_requests_batch(
    client: &AmpClient,
    lang: &str,
    profile_ids: &[&str],
) -> Result<(), ApiError> {
    let data: Vec<Value> = profile_ids
        .iter()
        .map(|id| id.trim())
        .filter(|id| !id.is_empty())
        .map(|id| json!({ "id": id, "type": "social-profiles" }))
        .collect();
    if data.is_empty() {
        return Ok(());
    }
    let q = AmpQuery::new(lang).without_platform();
    client
        .post_json(
            "/v1/me/social/profile/followers",
            &q,
            Some(json!({ "data": data })),
        )
        .await?;
    Ok(())
}

pub async fn remove_follower(
    client: &AmpClient,
    lang: &str,
    profile_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_platform();
    client
        .delete_json_with_body(
            "/v1/me/social/profile/followers",
            &q,
            json!({ "data": [{ "id": profile_id, "type": "social-profiles" }] }),
        )
        .await?;
    Ok(())
}

pub async fn cancel_follow_request(
    client: &AmpClient,
    lang: &str,
    profile_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_platform();
    client
        .delete_json_with_body(
            "/v1/me/social/profile/pending-followees",
            &q,
            json!({ "data": [{ "id": profile_id, "type": "social-profiles" }] }),
        )
        .await?;
    Ok(())
}

pub async fn reject_follow_request(
    client: &AmpClient,
    lang: &str,
    profile_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_platform();
    client
        .delete_json_with_body(
            "/v1/me/social/profile/pending-followers",
            &q,
            json!({ "data": [{ "id": profile_id, "type": "social-profiles" }] }),
        )
        .await?;
    Ok(())
}

pub async fn block_social_profile(
    client: &AmpClient,
    lang: &str,
    profile_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_platform();
    client
        .post_json(
            "/v1/me/social/profile/blocked-profiles",
            &q,
            Some(json!({ "data": [{ "id": profile_id, "type": "social-profiles" }] })),
        )
        .await?;
    Ok(())
}

pub async fn unblock_social_profile(
    client: &AmpClient,
    lang: &str,
    profile_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_platform();
    client
        .delete_json_with_body(
            "/v1/me/social/profile/blocked-profiles",
            &q,
            json!({ "data": [{ "id": profile_id, "type": "social-profiles" }] }),
        )
        .await?;
    Ok(())
}

pub async fn update_shared_playlists(
    client: &AmpClient,
    lang: &str,
    playlist_ids: &[&str],
) -> Result<(), ApiError> {
    let data: Vec<Value> = playlist_ids
        .iter()
        .map(|id| json!({ "id": id, "type": "library-playlists" }))
        .collect();
    let q = AmpQuery::new(lang).without_platform().without_format_map();
    client
        .put_json(
            "/v1/me/social/profile/shared-playlists",
            &q,
            Some(json!({ "data": data })),
        )
        .await?;
    Ok(())
}

pub async fn fetch_social_badging_map(
    client: &AmpClient,
    should_ignore_cache: bool,
) -> Result<AmpResponse, ApiError> {
    let q = AmpQuery::new("en-GB")
        .without_platform()
        .without_language()
        .param("omit[resource]", "autos");
    if should_ignore_cache {
        client
            .get_json_with_meta_no_cache(AmpHost::Default, "/v1/social/badging-map", &q)
            .await
    } else {
        client
            .get_json_with_meta(AmpHost::Default, "/v1/social/badging-map", &q)
            .await
    }
}

pub async fn remove_recommended_friend(
    client: &AmpClient,
    lang: &str,
    profile_id: &str,
) -> Result<(), ApiError> {
    let q = AmpQuery::new(lang).without_platform();
    client
        .delete_json_with_body(
            "/v1/social/recommended-friends",
            &q,
            json!({ "ids": { "socialProfiles": [profile_id] } }),
        )
        .await?;
    Ok(())
}

pub async fn fetch_social_onboarding_upsell(
    client: &AmpClient,
    sf: &str,
    lang: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang).without_platform().without_format_map();
    client
        .get_json(&format!("/v1/social/{sf}/onboarding-upsell"), &q)
        .await
}

pub async fn fetch_social_search(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    term: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .without_platform()
        .param("term", term)
        .param("limit", "21")
        .add_to_set("with", &["serverBubbles", "lyrics"])
        .param("art[social-profiles:url]", "c")
        .add_to_set("types", &["playlists", "social-profiles"]);
    client
        .get_json(&format!("/v1/social/{sf}/search"), &q)
        .await
}

pub async fn search_social_profiles(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    term: &str,
) -> Result<Value, ApiError> {
    let q = AmpQuery::new(lang)
        .without_platform()
        .param("term", term)
        .param("limit", "25")
        .param("art[social-profiles:url]", "c")
        .add_to_set("extend", &["followState"])
        .add_to_set("types", &["social-profiles"]);
    let path = format!("/v1/social/{sf}/search");
    let body = match client.get_json(&path, &q).await {
        Ok(v) => v,
        Err(ApiError::BadStatus { status: 400, .. }) => {
            let fallback = AmpQuery::new(lang)
                .without_platform()
                .param("term", term)
                .param("limit", "25")
                .param("art[social-profiles:url]", "c")
                .add_to_set("types", &["social-profiles"]);
            client.get_json(&path, &fallback).await?
        }
        Err(e) => return Err(e),
    };
    let pmap = amuseic_core::resource_map::ResourceMapper::from_response(&body);
    let mut profiles: Vec<&Value> = body
        .pointer("/results/social-profiles/data")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|entry| {
                    if let Some(id) = entry.get("id").and_then(Value::as_str)
                        && let Some(resolved) = pmap.resource(id, "social-profiles")
                    {
                        resolved
                    } else {
                        entry
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if profiles.is_empty() {
        profiles = pmap.resources_for_type("social-profiles");
    }

    let items: Vec<Value> = profiles
        .into_iter()
        .filter_map(|prof| {
            let id = prof.get("id").and_then(Value::as_str)?.trim().to_owned();
            if id.is_empty() {
                return None;
            }
            let name = prof
                .pointer("/attributes/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned();
            let handle = prof
                .pointer("/attributes/handle")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned();
            if name.is_empty() && handle.is_empty() {
                return None;
            }
            let artwork_url = prof
                .pointer("/attributes/artwork/url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .replace("{w}", "160")
                .replace("{h}", "160")
                .replace("{c}", "bb")
                .replace("{f}", "jpg");
            let is_verified = prof
                .pointer("/attributes/isVerified")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let is_private = prof
                .pointer("/attributes/isPrivate")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let follow_state = prof
                .pointer("/attributes/followState")
                .and_then(Value::as_str)
                .unwrap_or("notFollowing")
                .to_owned();
            let route_path = if !handle.is_empty() {
                format!("/profile/{handle}")
            } else {
                format!("/profile/{id}")
            };
            Some(json!({
                "id": id,
                "name": if !name.is_empty() { name } else { format!("@{handle}") },
                "handle": handle,
                "artwork_url": artwork_url,
                "is_verified": is_verified,
                "is_private": is_private,
                "follow_state": follow_state,
                "route_path": route_path,
            }))
        })
        .collect();
    Ok(Value::Array(items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fetch_charts_defaults_to_genre_34() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let req_c = req_line.clone();

        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
                let _ = sock
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                    .await;
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;
        let _ = fetch_charts(&client, "us", "en-us", None).await.unwrap();

        let line = req_line.lock().unwrap().clone();
        assert!(
            line.contains("genre=34"),
            "expected genre=34 default in request: {line}"
        );
    }

    #[tokio::test]
    async fn fetch_concerts_hub_sends_section_limits() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let req_c = req_line.clone();

        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
                let _ = sock
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                    .await;
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;
        let _ = fetch_concerts_hub(&client, "en-us", "default", &[])
            .await
            .unwrap();

        let line = req_line.lock().unwrap().clone();
        assert!(
            line.contains("limit%5Bconcerts-this-week%5D=12")
                && line.contains("limit%5Bconcerts-next-week%5D=12"),
            "expected concerts section limits in request: {line}"
        );
    }

    #[tokio::test]
    async fn fetch_recent_radio_stations_and_me_social_profile_bypass_cache() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let radio_hits = std::sync::Arc::new(AtomicUsize::new(0));
        let profile_hits = std::sync::Arc::new(AtomicUsize::new(0));
        let rh = radio_hits.clone();
        let ph = profile_hits.clone();

        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let rh = rh.clone();
                let ph = ph.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first = req.lines().next().unwrap_or("");
                    if first.contains("/v1/me/recent/radio-stations") {
                        rh.fetch_add(1, Ordering::SeqCst);
                    } else if first.contains("/v1/me/social/profile") {
                        ph.fetch_add(1, Ordering::SeqCst);
                    }
                    let _ = sock
                        .write_all(b"HTTP/1.1 200 OK\r\nCache-Control: max-age=60\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                        .await;
                });
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;
        client.set_user_token(Some("user-tok".into())).await;

        let _ = fetch_recent_radio_stations(&client, "en-us").await.unwrap();
        let _ = fetch_recent_radio_stations(&client, "en-us").await.unwrap();
        assert_eq!(
            radio_hits.load(Ordering::SeqCst),
            2,
            "fetch_recent_radio_stations must bypass cache"
        );

        let _ = fetch_me_social_profile(&client, "en-us", false)
            .await
            .unwrap();
        let _ = fetch_me_social_profile(&client, "en-us", false)
            .await
            .unwrap();
        assert_eq!(
            profile_hits.load(Ordering::SeqCst),
            2,
            "fetch_me_social_profile must bypass cache"
        );
    }

    #[tokio::test]
    async fn fetch_social_badging_map_supports_should_ignore_cache() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = std::sync::Arc::new(AtomicUsize::new(0));
        let hits_c = hits.clone();

        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let hits_c = hits_c.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let _ = sock.read(&mut buf).await;
                    hits_c.fetch_add(1, Ordering::SeqCst);
                    let _ = sock
                        .write_all(b"HTTP/1.1 200 OK\r\nCache-Control: max-age=60\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                        .await;
                });
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;
        client.set_user_token(Some("user-tok".into())).await;

        let _ = fetch_social_badging_map(&client, false).await.unwrap();
        let _ = fetch_social_badging_map(&client, false).await.unwrap();
        assert_eq!(
            hits.load(Ordering::SeqCst),
            1,
            "should_ignore_cache=false uses cache"
        );

        let _ = fetch_social_badging_map(&client, true).await.unwrap();
        assert_eq!(
            hits.load(Ordering::SeqCst),
            2,
            "should_ignore_cache=true must bypass cache"
        );
    }

    #[tokio::test]
    async fn fetch_room_sends_art_url_cf_and_extend_offers() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let req_c = req_line.clone();

        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
                let _ = sock
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                    .await;
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;
        let _ = fetch_room(&client, "us", "en-us", "ra.1").await.unwrap();

        let line = req_line.lock().unwrap().clone();
        assert!(
            line.contains("art%5Burl%5D=c%2Cf"),
            "expected art[url]=c,f in request: {line}"
        );
        assert!(
            line.contains("offers"),
            "expected extend=...,offers in request: {line}"
        );
    }

    #[tokio::test]
    async fn fetch_playlist_suggested_songs_sends_omit_include_and_fields() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let req_line = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let req_c = req_line.clone();

        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                *req_c.lock().unwrap() = req.lines().next().unwrap_or("").to_owned();
                let _ = sock
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                    .await;
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;
        client.set_user_token(Some("user-tok".into())).await;
        let _ = fetch_playlist_suggested_songs(&client, "en-us", "p.123", false)
            .await
            .unwrap();

        let line = req_line.lock().unwrap().clone();
        assert!(
            line.contains("omit%5Bresource%5D=autos"),
            "expected omit[resource]=autos in request: {line}"
        );
        assert!(
            line.contains("include%5Bsongs%5D=artists"),
            "expected include[songs]=artists in request: {line}"
        );
        assert!(
            line.contains(
                "fields%5Bsongs%5D=artwork%2Cname%2Curl%2CartistName%2CalbumName%2Cpreviews"
            ),
            "expected fields[songs] in request: {line}"
        );
    }
}
