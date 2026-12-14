use super::qobject;
use super::state::{
    current_locale, log_error, log_info, mock_auth_state, shared_client, shared_controller,
    shared_library_store, shared_runtime, wait_for_session_boot,
};
use amuseic_api::endpoints;
use amuseic_core::models::{LockupItem, PageData, ShelfSection, TrackItem};
use amuseic_core::router::Route;
use amuseic_musickit::library_store::LibraryDetailKind;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use std::pin::Pin;
use std::sync::Arc;

const LIBRARY_SONGS_WINDOW: usize = 100;

pub struct PageModelRust {
    pub(super) loading: bool,
    pub(super) error_message: QString,
    pub(super) route_kind: QString,
    pub(super) title: QString,
    pub(super) subtitle: QString,
    pub(super) artist_id: QString,
    pub(super) artists_json: QString,
    pub(super) artwork_url: QString,
    pub(super) hero_artwork_url: QString,
    pub(super) logo_artwork_url: QString,
    pub(super) video_url: QString,
    pub(super) video_url_mobile: QString,
    pub(super) bg_color: QString,
    pub(super) key_color: QString,
    pub(super) is_dark_ambient: bool,
    pub(super) editorial_notes: QString,
    pub(super) genre: QString,
    pub(super) release_date: QString,
    pub(super) audio_traits_json: QString,
    pub(super) copyright: QString,
    pub(super) resource_id: QString,
    pub(super) resource_kind: QString,
    pub(super) catalog_id: QString,
    pub(super) share_url: QString,
    pub(super) in_library: bool,
    pub(super) is_favorited: bool,
    pub(super) can_edit: bool,
    pub(super) is_public: bool,
    pub(super) follow_state: QString,
    pub(super) is_own_profile: bool,
    pub(super) is_private_profile: bool,
    pub(super) is_verified_profile: bool,
    pub(super) hide_listening_to: bool,
    pub(super) pending_followers_count: i32,
    pub(super) concert_start_iso: QString,
    pub(super) concert_timezone: QString,
    pub(super) concert_venue_name: QString,
    pub(super) concert_venue_address: QString,
    pub(super) concert_ticket_url: QString,
    pub(super) concert_ticket_provider: QString,
    pub(super) concert_tickets_json: QString,
    pub(super) concert_geo_hash: QString,
    pub(super) concert_date_preset: QString,
    pub(super) shelves_json: QString,
    pub(super) tracks_json: QString,
    pub(super) suggestions_json: QString,
    pub(super) selected_artist_json: QString,
    pub(super) selected_artist_loading: bool,
    pub(super) library_more_available: bool,
    pub(super) loading_more: bool,
    pub(super) active_request_id: u64,
    pub(super) active_suggestion_id: u64,
    pub(super) active_artist_detail_req_id: u64,
}

impl Default for PageModelRust {
    fn default() -> Self {
        Self {
            loading: false,
            error_message: QString::default(),
            route_kind: QString::from("new"),
            title: QString::default(),
            subtitle: QString::default(),
            artist_id: QString::default(),
            artists_json: QString::from("[]"),
            artwork_url: QString::default(),
            hero_artwork_url: QString::default(),
            logo_artwork_url: QString::default(),
            video_url: QString::default(),
            video_url_mobile: QString::default(),
            bg_color: QString::default(),
            key_color: QString::default(),
            is_dark_ambient: false,
            editorial_notes: QString::default(),
            genre: QString::default(),
            release_date: QString::default(),
            audio_traits_json: QString::from("[]"),
            copyright: QString::default(),
            resource_id: QString::default(),
            resource_kind: QString::default(),
            catalog_id: QString::default(),
            share_url: QString::default(),
            in_library: false,
            is_favorited: false,
            can_edit: false,
            is_public: false,
            follow_state: QString::default(),
            is_own_profile: false,
            is_private_profile: false,
            is_verified_profile: false,
            hide_listening_to: false,
            pending_followers_count: 0,
            concert_start_iso: QString::default(),
            concert_timezone: QString::default(),
            concert_venue_name: QString::default(),
            concert_venue_address: QString::default(),
            concert_ticket_url: QString::default(),
            concert_ticket_provider: QString::default(),
            concert_tickets_json: QString::from("[]"),
            concert_geo_hash: QString::default(),
            concert_date_preset: QString::from("all"),
            shelves_json: QString::from("[]"),
            tracks_json: QString::from("[]"),
            suggestions_json: QString::from("[]"),
            selected_artist_json: QString::default(),
            selected_artist_loading: false,
            library_more_available: false,
            loading_more: false,
            active_request_id: 0,
            active_suggestion_id: 0,
            active_artist_detail_req_id: 0,
        }
    }
}

fn apply_page_data_to_qt(
    mut qobj: Pin<&mut qobject::PageModel>,
    data: &PageData,
    shelves: &str,
    tracks: &str,
) {
    qobj.as_mut().set_title(QString::from(&data.title));
    qobj.as_mut().set_subtitle(QString::from(&data.subtitle));
    qobj.as_mut().set_artist_id(QString::from(&data.artist_id));
    let artists_json = serde_json::to_string(&data.artists).unwrap_or_else(|_| "[]".into());
    qobj.as_mut().set_artists_json(QString::from(&artists_json));
    qobj.as_mut()
        .set_artwork_url(QString::from(&data.artwork_url));
    qobj.as_mut()
        .set_hero_artwork_url(QString::from(&data.hero_artwork_url));
    qobj.as_mut()
        .set_logo_artwork_url(QString::from(&data.logo_artwork_url));
    qobj.as_mut().set_video_url(QString::from(&data.video_url));
    qobj.as_mut()
        .set_video_url_mobile(QString::from(&data.video_url_mobile));
    qobj.as_mut().set_bg_color(QString::from(&data.bg_color));
    qobj.as_mut().set_key_color(QString::from(&data.key_color));
    qobj.as_mut().set_is_dark_ambient(data.is_dark_ambient);
    qobj.as_mut()
        .set_editorial_notes(QString::from(&data.editorial_notes));
    qobj.as_mut().set_genre(QString::from(&data.genre));
    qobj.as_mut()
        .set_release_date(QString::from(&data.release_date));
    let audio_traits_json =
        serde_json::to_string(&data.audio_traits).unwrap_or_else(|_| "[]".into());
    qobj.as_mut()
        .set_audio_traits_json(QString::from(&audio_traits_json));
    qobj.as_mut().set_copyright(QString::from(&data.copyright));
    qobj.as_mut()
        .set_resource_id(QString::from(&data.resource_id));
    qobj.as_mut()
        .set_resource_kind(QString::from(&data.resource_kind));
    qobj.as_mut()
        .set_catalog_id(QString::from(&data.catalog_id));
    qobj.as_mut().set_share_url(QString::from(&data.share_url));
    qobj.as_mut().set_in_library(data.in_library);
    qobj.as_mut().set_is_favorited(data.is_favorited);
    qobj.as_mut().set_can_edit(data.can_edit);
    qobj.as_mut().set_is_public(data.is_public);
    qobj.as_mut()
        .set_follow_state(QString::from(&data.follow_state));
    qobj.as_mut().set_is_own_profile(data.is_own_profile);
    qobj.as_mut()
        .set_is_private_profile(data.is_private_profile);
    qobj.as_mut()
        .set_is_verified_profile(data.is_verified_profile);
    qobj.as_mut().set_hide_listening_to(data.hide_listening_to);
    qobj.as_mut()
        .set_pending_followers_count(data.pending_followers_count as i32);
    qobj.as_mut()
        .set_concert_start_iso(QString::from(&data.concert_start_iso));
    qobj.as_mut()
        .set_concert_timezone(QString::from(&data.concert_timezone));
    qobj.as_mut()
        .set_concert_venue_name(QString::from(&data.concert_venue_name));
    qobj.as_mut()
        .set_concert_venue_address(QString::from(&data.concert_venue_address));
    qobj.as_mut()
        .set_concert_ticket_url(QString::from(&data.concert_ticket_url));
    qobj.as_mut()
        .set_concert_ticket_provider(QString::from(&data.concert_ticket_provider));
    qobj.as_mut().set_concert_tickets_json(QString::from(
        if data.concert_tickets_json.is_empty() {
            "[]"
        } else {
            &data.concert_tickets_json
        },
    ));
    qobj.as_mut()
        .set_concert_geo_hash(QString::from(&data.concert_geo_hash));
    qobj.as_mut()
        .set_concert_date_preset(QString::from(if data.concert_date_preset.is_empty() {
            "all"
        } else {
            &data.concert_date_preset
        }));
    qobj.as_mut().set_shelves_json(QString::from(shelves));
    qobj.as_mut().set_tracks_json(QString::from(tracks));
    mirror_page(qobj.as_ref());
}

fn mirror_page(qobj: Pin<&qobject::PageModel>) {
    let count = |json: &QString| -> usize {
        serde_json::from_str::<Vec<serde_json::Value>>(&json.to_string())
            .map(|items| items.len())
            .unwrap_or(0)
    };
    let shelves = count(qobj.shelves_json());
    let tracks = count(qobj.tracks_json());
    super::debug_server::update_page(|page| {
        page.route_kind = qobj.route_kind().to_string();
        page.title = qobj.title().to_string();
        page.subtitle = qobj.subtitle().to_string();
        page.loading = *qobj.loading();
        page.error_message = qobj.error_message().to_string();
        page.shelves = shelves;
        page.tracks = tracks;
    });
}

impl qobject::PageModel {
    pub fn load_route(mut self: Pin<&mut Self>, path: &QString) {
        let path_str = path.to_string();
        let route = Route::parse(&path_str);
        let next_id = self.active_request_id.wrapping_add(1);
        let next_sug_id = self.active_suggestion_id.wrapping_add(1);
        self.as_mut().rust_mut().active_request_id = next_id;
        self.as_mut().rust_mut().active_suggestion_id = next_sug_id;
        self.as_mut().set_error_message(QString::default());
        self.as_mut().set_suggestions_json(QString::from("[]"));
        self.as_mut()
            .set_route_kind(QString::from(route_kind_name(&route)));

        self.as_mut().set_loading(true);
        super::debug_server::update_page(|page| page.path = path_str);
        mirror_page(self.as_ref());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());

        shared_runtime().spawn(async move {
            wait_for_session_boot().await;
            let (sf, lang) = current_locale();
            let is_mock = *mock_auth_state().read().unwrap_or_else(|e| e.into_inner());
            let has_user = client.has_user_token().await;

            let is_library_songs = matches!(route, Route::LibrarySongs);
            let mut library_songs_raw_count: Option<usize> = None;
            let res: Result<PageData, String> = match route {
                Route::Home => {
                    if is_mock {
                        Ok(mock_home_page())
                    } else if has_user {
                        endpoints::fetch_home_recommendations(&client, &lang)
                            .await
                            .map_err(|e| e.to_string())
                    } else {
                        endpoints::fetch_home_upsell(&client, &sf, &lang)
                            .await
                            .map_err(|e| e.to_string())
                    }
                }
                Route::New => endpoints::fetch_new_page(&client, &sf, &lang)
                    .await
                    .map_err(|e| e.to_string()),
                Route::Grouping { id } => endpoints::fetch_grouping_by_id(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::Curator { id } => endpoints::fetch_curator(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::Room { id } => endpoints::fetch_room_page(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::MultiRoom { id } => {
                    endpoints::fetch_multiroom_page(&client, &sf, &lang, &id)
                        .await
                        .map_err(|e| e.to_string())
                }
                Route::RecommendationSeeAll { id } => {
                    endpoints::fetch_recommendations_see_all_page(&client, &lang, &id)
                        .await
                        .map_err(|e| e.to_string())
                }
                Route::ArtistSeeAll { id, section } => {
                    endpoints::fetch_artist_see_all_page(&client, &sf, &lang, &id, &section)
                        .await
                        .map_err(|e| e.to_string())
                }
                Route::Concerts {
                    geo_hash,
                    date_preset,
                    genre_id,
                } => endpoints::fetch_concerts_page(
                    &client,
                    &sf,
                    &lang,
                    geo_hash.as_deref(),
                    date_preset.as_deref(),
                    genre_id.as_deref(),
                )
                .await
                .map_err(|e| e.to_string()),
                Route::ConcertDetail { id } => {
                    endpoints::fetch_concert_detail_page(&client, &sf, &lang, &id)
                        .await
                        .map_err(|e| e.to_string())
                }
                Route::ArtistConcerts { id } => {
                    endpoints::fetch_artist_concerts_page(&client, &sf, &lang, &id, None)
                        .await
                        .map_err(|e| e.to_string())
                }
                Route::Charts { kind, genre_id } => endpoints::fetch_charts_page(
                    &client,
                    &sf,
                    &lang,
                    kind.as_deref(),
                    genre_id.as_deref(),
                )
                .await
                .map_err(|e| e.to_string()),
                Route::Replay => endpoints::fetch_replay_page(&client, &sf, &lang)
                    .await
                    .map_err(|e| e.to_string()),
                Route::Song { id } => endpoints::fetch_song_to_album_page(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::Profile { handle } => {
                    endpoints::fetch_social_profile_page(&client, &sf, &lang, &handle)
                        .await
                        .map_err(|e| e.to_string())
                }
                Route::Credits { id } => endpoints::fetch_song_credits(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::LyricsSnippet {
                    id,
                    ts,
                    te,
                    tk,
                    lang: l_override,
                } => {
                    let eff_lang = l_override.as_deref().unwrap_or(&lang);
                    match endpoints::fetch_lyrics_snippet(&client, &sf, eff_lang, &id, ts, te, &tk)
                        .await
                    {
                        Ok(snip) => Ok(PageData {
                            title: if snip.song_name.is_empty() {
                                "Lyrics".into()
                            } else {
                                snip.song_name
                            },
                            subtitle: snip.artist_name,
                            artwork_url: snip.artwork_url,
                            editorial_notes: snip.snippet_lines.join("\n"),
                            share_url: snip.share_url,
                            ..Default::default()
                        }),
                        Err(e) => Err(e.to_string()),
                    }
                }
                Route::Radio => endpoints::fetch_radio_page(&client, &sf, &lang)
                    .await
                    .map_err(|e| e.to_string()),
                Route::LiveRadioSchedule { id } => {
                    endpoints::fetch_station_detail(&client, &sf, &lang, &id)
                        .await
                        .map_err(|e| e.to_string())
                }
                Route::SearchLanding => endpoints::fetch_search_landing(&client, &sf, &lang)
                    .await
                    .map_err(|e| e.to_string()),
                Route::SearchResults { term, scope } => {
                    if scope.as_deref() == Some("library") {
                        if is_mock {
                            Ok(mock_library_search_page(&term))
                        } else if has_user {
                            if let Some(local) = shared_library_store().search_local(&term) {
                                Ok(local)
                            } else {
                                endpoints::fetch_library_search(&client, &lang, &term)
                                    .await
                                    .map_err(|e| e.to_string())
                            }
                        } else {
                            Ok(PageData {
                                title: format!("Results for “{term}”"),
                                subtitle: "Sign in to search Your Library".into(),
                                ..Default::default()
                            })
                        }
                    } else {
                        endpoints::fetch_search_results(&client, &sf, &lang, &term)
                            .await
                            .map_err(|e| e.to_string())
                    }
                }
                Route::Album { id } => endpoints::fetch_album(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::Playlist { id } => endpoints::fetch_playlist(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::Artist { id } => endpoints::fetch_artist(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::MusicVideo { id } => endpoints::fetch_music_video(&client, &sf, &lang, &id)
                    .await
                    .map_err(|e| e.to_string()),
                Route::LibraryRecentlyAdded => {
                    if is_mock {
                        Ok(mock_library_page("Recently Added"))
                    } else if has_user {
                        if let Some(cached) = shared_library_store().recently_added_page() {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_recently_added(&client, &lang).await {
                                Ok(page) => {
                                    let items: Vec<LockupItem> = page
                                        .shelves
                                        .iter()
                                        .flat_map(|s| s.items.clone())
                                        .collect();
                                    shared_library_store().save_recently_added(items);
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("Recently Added"))
                    }
                }
                Route::LibraryArtist { id } if id == "all" => {
                    if is_mock {
                        Ok(mock_library_page("Artists"))
                    } else if has_user {
                        if let Some(cached) = shared_library_store().artists_page() {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_artists(&client, &lang, None).await {
                                Ok(page) => {
                                    let items: Vec<LockupItem> = page
                                        .shelves
                                        .iter()
                                        .flat_map(|s| s.items.clone())
                                        .collect();
                                    shared_library_store().save_artists(items);
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("Artists"))
                    }
                }
                Route::LibraryArtist { id } => {
                    if has_user {
                        if let Some(cached) = shared_library_store().get_detail(
                            LibraryDetailKind::Artist,
                            &id,
                            &lang,
                        ) {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_artist_detail(&client, &lang, &id).await
                            {
                                Ok(page) => {
                                    shared_library_store().save_detail(
                                        LibraryDetailKind::Artist,
                                        &id,
                                        &lang,
                                        page.clone(),
                                    );
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("Artist"))
                    }
                }
                Route::LibraryAlbums => {
                    if is_mock {
                        Ok(mock_library_page("Albums"))
                    } else if has_user {
                        if let Some(cached) = shared_library_store().albums_page() {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_albums(&client, &lang, None).await {
                                Ok(page) => {
                                    let items: Vec<LockupItem> = page
                                        .shelves
                                        .iter()
                                        .flat_map(|s| s.items.clone())
                                        .collect();
                                    shared_library_store().save_albums(items);
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("Albums"))
                    }
                }
                Route::LibraryAlbum { id } => {
                    if is_mock {
                        Ok(mock_library_album_detail(&id))
                    } else if has_user {
                        if let Some(cached) = shared_library_store().get_detail(
                            LibraryDetailKind::Album,
                            &id,
                            &lang,
                        ) {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_album_detail_for_storefront(
                                &client, &sf, &lang, &id,
                            )
                            .await
                            {
                                Ok(page) => {
                                    shared_library_store().save_detail(
                                        LibraryDetailKind::Album,
                                        &id,
                                        &lang,
                                        page.clone(),
                                    );
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("Album"))
                    }
                }
                Route::LibrarySongs => {
                    if is_mock {
                        Ok(mock_library_songs_page())
                    } else if has_user {
                        if let Some((tracks, raw_count)) =
                            shared_library_store().songs_window(0, LIBRARY_SONGS_WINDOW)
                        {
                            library_songs_raw_count = Some(raw_count);
                            Ok(PageData {
                                title: "Songs".into(),
                                tracks,
                                ..Default::default()
                            })
                        } else {
                            endpoints::fetch_library_songs_window_for_storefront(
                                &client,
                                &sf,
                                &lang,
                                None,
                                0,
                                LIBRARY_SONGS_WINDOW,
                            )
                            .await
                            .map(|(tracks, raw_count)| {
                                library_songs_raw_count = Some(raw_count);
                                PageData {
                                    title: "Songs".into(),
                                    tracks,
                                    ..Default::default()
                                }
                            })
                            .map_err(|e| e.to_string())
                        }
                    } else {
                        Ok(unauthenticated_library_page("Songs"))
                    }
                }
                Route::LibraryDownloaded => {
                    let ctrl = shared_controller();
                    let tracks = ctrl.list_downloaded_tracks();
                    let stats = ctrl.offline_storage_stats();
                    let albums = group_downloaded_tracks_into_albums(&tracks);
                    let subtitle = if albums.is_empty() {
                        if stats.last_purged_count > 0 {
                            format!(
                                "{} downloaded track(s) expired after {} days offline. Reconnect to download again.",
                                stats.last_purged_count, stats.lease_days
                            )
                        } else {
                            "Encrypted offline songs stored locally. Connect to the internet at least once every 30 days to keep downloads active.".into()
                        }
                    } else {
                        format!(
                            "{} albums · {} songs · Encrypted · {}d / {}d",
                            albums.len(),
                            tracks.len(),
                            stats.days_remaining,
                            stats.lease_days
                        )
                    };
                    let shelves = if albums.is_empty() {
                        Vec::new()
                    } else {
                        vec![ShelfSection {
                            id: "downloaded-albums".into(),
                            title: "Downloaded".into(),
                            kind: "albums".into(),
                            items: albums,
                            ..Default::default()
                        }]
                    };
                    Ok(PageData {
                        title: "Downloaded".into(),
                        subtitle,
                        shelves,
                        ..Default::default()
                    })
                }
                Route::LibraryDownloadedAlbum { id } => {
                    let ctrl = shared_controller();
                    let tracks = ctrl.list_downloaded_tracks();
                    let mut album_tracks: Vec<TrackItem> = tracks
                        .into_iter()
                        .filter(|t| offline_album_key(t) == id)
                        .collect();
                    album_tracks.sort_by(|a, b| {
                        a.disc_number
                            .cmp(&b.disc_number)
                            .then_with(|| a.track_number.cmp(&b.track_number))
                            .then_with(|| a.title.cmp(&b.title))
                    });
                    let first = album_tracks.first();
                    let title = first
                        .map(|t| {
                            if !t.album_name.is_empty() {
                                t.album_name.clone()
                            } else {
                                t.title.clone()
                            }
                        })
                        .unwrap_or_else(|| "Downloaded".into());
                    let subtitle = first
                        .map(|t| t.artist_name.clone())
                        .unwrap_or_default();
                    let artwork_url = first
                        .map(|t| t.artwork_url.clone())
                        .unwrap_or_default();
                    let artist_id = first
                        .map(|t| t.artist_id.clone())
                        .unwrap_or_default();
                    let artists = first
                        .map(|t| t.artists.clone())
                        .unwrap_or_default();
                    Ok(PageData {
                        title,
                        subtitle,
                        artist_id,
                        artists,
                        artwork_url,
                        resource_id: id,
                        resource_kind: "downloaded-albums".into(),
                        in_library: true,
                        tracks: album_tracks,
                        ..Default::default()
                    })
                }
                Route::LibraryMadeForYou { sort } => {
                    if is_mock {
                        Ok(mock_library_page("Made for You"))
                    } else if has_user {
                        if sort.is_none() {
                            if let Some(cached) = shared_library_store().made_for_you_page() {
                                Ok(cached)
                            } else {
                                match endpoints::fetch_library_made_for_you(&client, &lang, None)
                                    .await
                                {
                                    Ok(page) => {
                                        let items: Vec<LockupItem> = page
                                            .shelves
                                            .iter()
                                            .flat_map(|s| s.items.clone())
                                            .collect();
                                        shared_library_store().save_made_for_you(items);
                                        Ok(page)
                                    }
                                    Err(e) => Err(e.to_string()),
                                }
                            }
                        } else {
                            endpoints::fetch_library_made_for_you(&client, &lang, sort.as_deref())
                                .await
                                .map_err(|e| e.to_string())
                        }
                    } else {
                        Ok(unauthenticated_library_page("Made for You"))
                    }
                }
                Route::LibraryAllPlaylists => {
                    if is_mock {
                        Ok(mock_library_page("All Playlists"))
                    } else if has_user {
                        if let Some(cached) = shared_library_store().playlists_page() {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_all_playlists(&client, &lang).await {
                                Ok(page) => {
                                    let items: Vec<LockupItem> = page
                                        .shelves
                                        .iter()
                                        .flat_map(|s| s.items.clone())
                                        .collect();
                                    shared_library_store().save_playlists(items);
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("All Playlists"))
                    }
                }
                Route::LibraryPlaylistFolder { id } => {
                    if has_user {
                        if let Some(cached) = shared_library_store().get_detail(
                            LibraryDetailKind::PlaylistFolder,
                            &id,
                            &lang,
                        ) {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_playlist_folder(&client, &lang, &id)
                                .await
                            {
                                Ok(page) => {
                                    shared_library_store().save_detail(
                                        LibraryDetailKind::PlaylistFolder,
                                        &id,
                                        &lang,
                                        page.clone(),
                                    );
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("Playlist Folder"))
                    }
                }
                Route::LibraryPlaylist { id } => {
                    if is_mock {
                        Ok(mock_library_playlist_detail(&id))
                    } else if has_user {
                        if let Some(cached) = shared_library_store().get_detail(
                            LibraryDetailKind::Playlist,
                            &id,
                            &lang,
                        ) {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_playlist_detail_for_storefront(
                                &client, &sf, &lang, &id,
                            )
                            .await
                            {
                                Ok(page) => {
                                    shared_library_store().save_detail(
                                        LibraryDetailKind::Playlist,
                                        &id,
                                        &lang,
                                        page.clone(),
                                    );
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("Playlist"))
                    }
                }
                Route::LibraryMusicVideos => {
                    if is_mock {
                        Ok(unauthenticated_library_page("Music Videos"))
                    } else if has_user {
                        if let Some(cached) = shared_library_store().music_videos_page() {
                            Ok(cached)
                        } else {
                            match endpoints::fetch_library_music_videos(&client, &lang).await {
                                Ok(page) => {
                                    let items: Vec<LockupItem> = page
                                        .shelves
                                        .iter()
                                        .flat_map(|s| s.items.clone())
                                        .collect();
                                    shared_library_store()
                                        .save_music_videos(items, page.tracks.clone());
                                    Ok(page)
                                }
                                Err(e) => Err(e.to_string()),
                            }
                        }
                    } else {
                        Ok(unauthenticated_library_page("Music Videos"))
                    }
                }
                other => {
                    log_info(
                        "router",
                        &format!(
                            "Unhandled route {}, loading browse fallback",
                            other.canonical_path()
                        ),
                    );
                    endpoints::fetch_new_page(&client, &sf, &lang)
                        .await
                        .map_err(|e| e.to_string())
                }
            };

            let prepared = res.map(|data| {
                let shelves = serde_json::to_string(&data.shelves).unwrap_or_else(|_| "[]".into());
                let tracks = serde_json::to_string(&data.tracks).unwrap_or_else(|_| "[]".into());
                (data, shelves, tracks)
            });

            let _ = qt_thread.queue(move |mut qobj| {
                if qobj.as_ref().active_request_id != next_id {
                    return;
                }
                match prepared {
                    Ok((data, shelves, tracks)) => {
                        apply_page_data_to_qt(qobj.as_mut(), &data, &shelves, &tracks);
                        let more_available = if is_library_songs {
                            library_songs_raw_count
                                .is_some_and(|raw| raw >= LIBRARY_SONGS_WINDOW)
                        } else {
                            false
                        };
                        qobj.as_mut().set_library_more_available(more_available);
                    }
                    Err(err) => {
                        log_error("page", &err);
                        qobj.as_mut().set_error_message(QString::from(&err));
                        qobj.as_mut().set_library_more_available(false);
                    }
                }
                qobj.as_mut().set_loading_more(false);
                qobj.as_mut().set_loading(false);
                mirror_page(qobj.as_ref());
            });
        });
    }

    pub fn clear_suggestions(mut self: Pin<&mut Self>) {
        let next_sug_id = self.active_suggestion_id.wrapping_add(1);
        self.as_mut().rust_mut().active_suggestion_id = next_sug_id;
        self.as_mut().set_suggestions_json(QString::from("[]"));
    }

    pub fn set_header_favorited(mut self: Pin<&mut Self>, favorited: bool) {
        self.as_mut().set_is_favorited(favorited);
    }

    pub fn set_header_in_library(mut self: Pin<&mut Self>, in_lib: bool) {
        self.as_mut().set_in_library(in_lib);
    }

    pub fn set_header_follow_state(mut self: Pin<&mut Self>, state: &QString) {
        let s = state.to_string();
        self.as_mut().set_is_favorited(s == "following");
        self.as_mut().set_follow_state(QString::from(&s));
    }

    pub fn apply_playlist_header_update(
        mut self: Pin<&mut Self>,
        title: &QString,
        description: &QString,
        is_public: bool,
    ) {
        let t = title.to_string();
        let d = description.to_string();
        self.as_mut().set_title(QString::from(t.trim()));
        self.as_mut().set_editorial_notes(QString::from(&d));
        self.as_mut().set_is_public(is_public);
    }

    pub fn apply_playlist_tracks_json(mut self: Pin<&mut Self>, tracks_json: &QString) {
        let raw = tracks_json.to_string();
        self.as_mut().set_tracks_json(QString::from(&raw));
    }

    /// Appends the next Songs window; the Songs list calls this when scrolled near its end.
    pub fn load_more_library_songs(mut self: Pin<&mut Self>) {
        if *self.loading_more()
            || !*self.library_more_available()
            || self.route_kind().to_string() != "library"
        {
            return;
        }
        let all: Vec<TrackItem> =
            serde_json::from_str(&self.tracks_json().to_string()).unwrap_or_default();
        let offset = all.len();
        self.as_mut().set_loading_more(true);
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let result = if let Some(cached) =
                shared_library_store().songs_window(offset, LIBRARY_SONGS_WINDOW)
            {
                Ok(cached)
            } else {
                let (sf, lang) = current_locale();
                endpoints::fetch_library_songs_window_for_storefront(
                    &client,
                    &sf,
                    &lang,
                    None,
                    offset,
                    LIBRARY_SONGS_WINDOW,
                )
                .await
            };
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut().set_loading_more(false);
                let Ok((mut more, raw_count)) = result else {
                    return;
                };
                let mut current: Vec<TrackItem> =
                    serde_json::from_str(&qobj.as_ref().tracks_json().to_string())
                        .unwrap_or_default();
                // Only append to the list this load started from.
                if current.len() != offset {
                    return;
                }
                let seen: std::collections::HashSet<&str> =
                    current.iter().map(|t| t.id.as_str()).collect();
                more.retain(|t| !seen.contains(t.id.as_str()));
                let more_available = raw_count >= LIBRARY_SONGS_WINDOW;
                current.extend(more);
                qobj.as_mut().set_tracks_json(QString::from(
                    serde_json::to_string(&current).unwrap_or_else(|_| "[]".into()),
                ));
                qobj.as_mut().set_library_more_available(more_available);
                mirror_page(qobj.as_ref());
            });
        });
    }

    pub fn refresh_playlist_suggestions(self: Pin<&mut Self>, playlist_id: &QString) {
        let pid = playlist_id.to_string().trim().to_owned();
        if pid.is_empty() {
            return;
        }
        let existing_tracks: Vec<TrackItem> =
            serde_json::from_str(&self.tracks_json().to_string()).unwrap_or_default();
        let raw_shelves = self.shelves_json().to_string();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            if let Ok(sug_shelf) = endpoints::fetch_playlist_suggested_songs_shelf(
                &client,
                &lang,
                &pid,
                &existing_tracks,
            )
            .await
            {
                let mut shelves: Vec<ShelfSection> =
                    serde_json::from_str(&raw_shelves).unwrap_or_default();
                if let Some(pos) = shelves.iter().position(|s| s.kind == "suggested_songs") {
                    if sug_shelf.tracks.is_empty() {
                        shelves.remove(pos);
                    } else {
                        shelves[pos] = sug_shelf;
                    }
                } else if !sug_shelf.tracks.is_empty() {
                    shelves.push(sug_shelf);
                }
                if let Ok(updated) = serde_json::to_string(&shelves) {
                    let _ = qt_thread.queue(move |mut qobj| {
                        if qobj.resource_id().to_string() == pid {
                            qobj.as_mut().set_shelves_json(QString::from(&updated));
                        }
                    });
                }
            }
        });
    }

    pub fn load_library_artist_detail(mut self: Pin<&mut Self>, artist_id: &QString) {
        let aid = artist_id.to_string().trim().to_owned();
        if aid.is_empty() {
            return;
        }
        let req_id = self.active_artist_detail_req_id.wrapping_add(1);
        self.as_mut().rust_mut().active_artist_detail_req_id = req_id;
        self.as_mut().set_selected_artist_loading(true);
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let json = match endpoints::fetch_library_artist_detail(&client, &lang, &aid).await {
                Ok(page) => serde_json::to_string(&page).unwrap_or_else(|_| "{}".into()),
                Err(_) => "{}".into(),
            };
            let _ = qt_thread.queue(move |mut qobj| {
                if qobj.as_ref().active_artist_detail_req_id != req_id {
                    return;
                }
                qobj.as_mut().set_selected_artist_json(QString::from(&json));
                qobj.as_mut().set_selected_artist_loading(false);
            });
        });
    }

    pub fn set_track_item_favorited(mut self: Pin<&mut Self>, track_id: &QString, favorited: bool) {
        let tid = track_id.to_string();
        if tid.is_empty() {
            return;
        }
        let raw_tracks = self.tracks_json().to_string();
        if let Ok(mut tracks) = serde_json::from_str::<Vec<TrackItem>>(&raw_tracks) {
            let mut changed = false;
            for tr in &mut tracks {
                if tr.id == tid || (!tr.catalog_id.is_empty() && tr.catalog_id == tid) {
                    tr.is_favorited = favorited;
                    tr.rating = if favorited { 1 } else { 0 };
                    changed = true;
                }
            }
            if changed && let Ok(updated) = serde_json::to_string(&tracks) {
                self.as_mut().set_tracks_json(QString::from(&updated));
            }
        }
        let raw_shelves = self.shelves_json().to_string();
        if let Ok(mut shelves) = serde_json::from_str::<Vec<ShelfSection>>(&raw_shelves) {
            let mut changed = false;
            for shelf in &mut shelves {
                for tr in &mut shelf.tracks {
                    if tr.id == tid || (!tr.catalog_id.is_empty() && tr.catalog_id == tid) {
                        tr.is_favorited = favorited;
                        tr.rating = if favorited { 1 } else { 0 };
                        changed = true;
                    }
                }
            }
            if changed && let Ok(updated) = serde_json::to_string(&shelves) {
                self.as_mut().set_shelves_json(QString::from(&updated));
            }
        }
    }

    pub fn load_suggestions(mut self: Pin<&mut Self>, term: &QString) {
        let term_str = term.to_string().trim().to_owned();
        let req_id = self.active_suggestion_id.wrapping_add(1);
        self.as_mut().rust_mut().active_suggestion_id = req_id;
        if term_str.is_empty() {
            self.as_mut().set_suggestions_json(QString::from("[]"));
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());

        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            let res =
                endpoints::fetch_search_suggestion_items(&client, &sf, &lang, &term_str).await;
            if let Ok(list) = res {
                let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    if qobj.as_ref().active_suggestion_id != req_id {
                        return;
                    }
                    qobj.as_mut().set_suggestions_json(QString::from(&json));
                });
            }
        });
    }

    pub fn resolve_track_route(
        self: Pin<&mut Self>,
        track_id: &QString,
        track_kind: &QString,
        target: &QString,
        fallback_term: &QString,
    ) {
        let tid = track_id.to_string().trim().to_owned();
        let tkind = track_kind.to_string().trim().to_owned();
        let tgt = target.to_string().trim().to_ascii_lowercase();
        let fallback = fallback_term.to_string().trim().to_owned();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            let (artist_id, album_id) =
                endpoints::fetch_track_relations(&client, &sf, &lang, &tid, &tkind).await;
            let route = if tgt == "album" {
                if !album_id.is_empty() {
                    if album_id.starts_with("l.") {
                        format!("/library/albums/{album_id}")
                    } else {
                        format!("/album/{album_id}")
                    }
                } else if !fallback.is_empty() {
                    format!("/search?term={fallback}")
                } else {
                    String::new()
                }
            } else if !artist_id.is_empty() {
                if artist_id.starts_with("r.") {
                    format!("/library/artist/{artist_id}")
                } else {
                    format!("/artist/{artist_id}")
                }
            } else if !fallback.is_empty() {
                format!("/search?term={fallback}")
            } else {
                String::new()
            };
            if !route.is_empty() {
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().resolved_route(QString::from(&route));
                });
            }
        });
    }

    pub fn resolve_artist_route(self: Pin<&mut Self>, artist_name: &QString) {
        let name = artist_name.to_string().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            let route = if let Some(aid) =
                endpoints::resolve_artist_id_by_name(&client, &sf, &lang, &name).await
            {
                format!("/artist/{aid}")
            } else {
                format!("/search?term={name}")
            };
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut().resolved_route(QString::from(&route));
            });
        });
    }
}

fn route_kind_name(r: &Route) -> &'static str {
    match r {
        Route::Home => "home",
        Route::New
        | Route::Grouping { .. }
        | Route::Room { .. }
        | Route::MultiRoom { .. }
        | Route::RecommendationSeeAll { .. }
        | Route::ArtistSeeAll { .. } => "new",
        Route::Charts { .. } => "charts",
        Route::Replay => "replay",
        Route::Concerts { .. } => "concerts",
        Route::ConcertDetail { .. } => "concert",
        Route::ArtistConcerts { .. } => "artist-concerts",
        Route::Curator { .. } => "curator",
        Route::Profile { .. } => "profile",
        Route::LyricsSnippet { .. } => "lyrics-snippet",
        Route::Credits { .. } => "credits",
        Route::Radio => "radio",
        Route::SearchLanding | Route::SearchResults { .. } => "search",
        Route::Album { .. }
        | Route::LibraryAlbum { .. }
        | Route::LibraryDownloadedAlbum { .. }
        | Route::Song { .. } => "album",
        Route::Playlist { .. } | Route::LibraryPlaylist { .. } => "playlist",
        Route::LiveRadioSchedule { .. } => "station",
        Route::MusicVideo { .. } => "music-video",
        Route::Artist { id } if id != "all" => "artist",
        Route::LibraryArtist { id } if id != "all" => "artist",
        _ => "library",
    }
}

pub(super) fn offline_album_key(t: &TrackItem) -> String {
    let raw_aid = t.album_id.trim();
    if !raw_aid.is_empty()
        && raw_aid
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
    {
        return raw_aid.to_owned();
    }
    let basis = if !t.album_name.trim().is_empty() {
        format!(
            "{}::{}",
            t.album_name.trim().to_ascii_lowercase(),
            t.artist_name.trim().to_ascii_lowercase()
        )
    } else {
        format!("single::{}", t.id)
    };
    let mut h: u64 = 0xcbf29ce484222325;
    for b in basis.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("alb-{h:016x}")
}

fn group_downloaded_tracks_into_albums(tracks: &[TrackItem]) -> Vec<LockupItem> {
    let mut order: Vec<String> = Vec::new();
    let mut map: std::collections::HashMap<String, Vec<&TrackItem>> =
        std::collections::HashMap::new();
    for t in tracks {
        let key = offline_album_key(t);
        if !map.contains_key(&key) {
            order.push(key.clone());
        }
        map.entry(key).or_default().push(t);
    }
    let mut albums = Vec::with_capacity(order.len());
    for key in order {
        if let Some(group) = map.get(&key)
            && let Some(first) = group.first()
        {
            let title = if !first.album_name.trim().is_empty() {
                first.album_name.clone()
            } else {
                first.title.clone()
            };
            let subtitle = first.artist_name.clone();
            let artwork_url = group
                .iter()
                .find(|t| !t.artwork_url.is_empty())
                .map(|t| t.artwork_url.clone())
                .unwrap_or_default();
            let is_explicit = group.iter().any(|t| t.is_explicit);
            albums.push(LockupItem {
                id: key.clone(),
                kind: "downloaded-albums".into(),
                title,
                subtitle,
                artwork_url,
                route_path: format!("/library/downloaded/album/{key}"),
                is_explicit,
                aspect_ratio: "1:1".into(),
                in_library: true,
                ..Default::default()
            });
        }
    }
    albums
}

fn unauthenticated_library_page(title: &str) -> PageData {
    PageData {
        title: title.to_owned(),
        subtitle: "Sign in to view your personalized library".into(),
        ..Default::default()
    }
}

pub(super) fn mock_playlists_list() -> Vec<LockupItem> {
    vec![
        LockupItem {
            id: "p.pin2".into(),
            kind: "library-playlists".into(),
            title: "Late Night Focus".into(),
            subtitle: "Playlist".into(),
            route_path: "/library/playlist/p.pin2".into(),
            aspect_ratio: "square".into(),
            in_library: true,
            ..Default::default()
        },
        LockupItem {
            id: "p.pl2".into(),
            kind: "library-playlists".into(),
            title: "Electronic Essentials".into(),
            subtitle: "Playlist".into(),
            route_path: "/library/playlist/p.pl2".into(),
            aspect_ratio: "square".into(),
            in_library: true,
            ..Default::default()
        },
    ]
}

fn mock_home_page() -> PageData {
    PageData {
        title: "Home".into(),
        shelves: vec![
            ShelfSection {
                id: "home-top-picks".into(),
                title: "Top Picks for You".into(),
                kind: "powerswoosh".into(),
                hide_chevron: true,
                items: vec![
                    LockupItem {
                        id: "1506824657".into(),
                        kind: "albums".into(),
                        title: "Por Primera Vez".into(),
                        subtitle: "Camilo".into(),
                        eyebrow: "Listen Again".into(),
                        hero_artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music125/v4/a5/62/6a/a5626ad3-8eca-1db3-fdac-2922982d1a9e/886448400929.jpg/450x600SHT.AMTPPS01.webp?l=en-GB".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music125/v4/a5/62/6a/a5626ad3-8eca-1db3-fdac-2922982d1a9e/886448400929.jpg/300x300bb.webp".into(),
                        bg_color: "#19130f".into(),
                        aspect_ratio: "tall".into(),
                        route_path: "/album/1506824657".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "pl.pm-01ed408c735a7f33da0f84983e4001bc".into(),
                        kind: "playlists".into(),
                        title: "Heavy Rotation".into(),
                        subtitle: "Bridgit Mendler, Prominent Band, J-Rocks, Nasyid Gontor and more".into(),
                        eyebrow: "Made for You".into(),
                        hide_title: true,
                        hero_artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Features/v4/ef/70/65/ef7065d4-3fe0-267a-120f-307d6075176d/11950a8d-60ab-4baf-8941-d7af0b1bd8b4.png/450x600sr.webp".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Features/v4/34/00/93/3400936b-a57c-b446-5f61-3ad62516c170/24791cf4-c09d-4f62-a548-08839d984fbb.png/300x300cc.webp".into(),
                        bg_color: "#cb6900".into(),
                        route_path: "/playlist/pl.pm-01ed408c735a7f33da0f84983e4001bc".into(),
                        aspect_ratio: "tall".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "ra.358614488".into(),
                        kind: "stations".into(),
                        title: "Bridgit Mendler & Similar Artists".into(),
                        subtitle: "".into(),
                        eyebrow: "Featuring Bridgit Mendler".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Features124/v4/b6/43/e5/b643e551-c0af-95a1-9b5a-0c76d3489e35/mzl.qlttpcid.jpg/296x296AM.RSMA04.webp?imgLeft=AMCArtistImages211%2Fv4%2F97%2F29%2Ff6%2F9729f658-0695-bcbf-b999-109132dd7aef%2Ffile_cropped.png&imgRight=AMCArtistImages221%2Fv4%2Fb8%2F94%2F67%2Fb8946780-17ee-7897-960b-4365afa4aeae%2Fami-identity-cc64ebed2010125d7f6cfc205f49983d-2025-06-11T16-08-39.460Z_cropped.png".into(),
                        bg_color: "#1a1916".into(),
                        route_path: "/station/ra.358614488".into(),
                        aspect_ratio: "chin".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "1833799253".into(),
                        kind: "albums".into(),
                        title: "Santri Indonesia - Single".into(),
                        subtitle: "Prominent Band".into(),
                        eyebrow: "More from Prominent Band".into(),
                        hero_artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music221/v4/08/a2/93/08a29363-0b92-f9e6-13d4-4de798183ea5/artwork.jpg/450x600SHT.AMTPPS01.webp?l=en-GB".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music221/v4/08/a2/93/08a29363-0b92-f9e6-13d4-4de798183ea5/artwork.jpg/300x300bb.webp".into(),
                        bg_color: "#883114".into(),
                        route_path: "/album/1833799253".into(),
                        aspect_ratio: "tall".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "6835545591".into(),
                        kind: "albums".into(),
                        title: "Sebeeny - Single".into(),
                        subtitle: "TUL8TE".into(),
                        eyebrow: "New Release".into(),
                        hero_artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music211/v4/27/8e/25/278e255b-a3a7-9a10-8a1f-ae8f5acfa8ef/cover.jpg/450x600SHT.AMTPPS01.webp?l=en-GB".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music211/v4/27/8e/25/278e255b-a3a7-9a10-8a1f-ae8f5acfa8ef/cover.jpg/300x300bb.webp".into(),
                        bg_color: "#255494".into(),
                        route_path: "/album/6835545591".into(),
                        aspect_ratio: "tall".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "ra.q-GAI6IGMxODAzZWRhYmVlMjJlZWMxYWJiNzBmZjc1N2FhOTVm".into(),
                        kind: "stations".into(),
                        title: "Discovery Station".into(),
                        subtitle: "".into(),
                        eyebrow: "Made for You".into(),
                        hero_artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Features/v4/c4/b7/c6/c4b7c6fe-d415-d431-205d-e0faf3c5ed18/0e9a45f5-5ceb-4319-be31-d873202aae52.png/450x600sr.webp".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Features/v4/21/37/6d/21376d86-9cd3-8a84-59ae-7bd4714d70ca/9e12fd03-9adc-444e-b787-b0208f0148bf.png/300x300sr.webp".into(),
                        bg_color: "#451793".into(),
                        route_path: "/station/ra.q-GAI6IGMxODAzZWRhYmVlMjJlZWMxYWJiNzBmZjc1N2FhOTVm".into(),
                        aspect_ratio: "tall".into(),
                        ..Default::default()
                    },
                ],
                tracks: Vec::new(),
                ..Default::default()
            },
            ShelfSection {
                id: "home-recently-played".into(),
                title: "Recently Played".into(),
                kind: "lockup".into(),
                items: vec![
                    LockupItem {
                        id: "1823621944".into(),
                        kind: "albums".into(),
                        title: "All or Nothing".into(),
                        subtitle: "Prominent Band".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music211/v4/76/02/2f/76022f4f-a856-6605-1f08-cbfdf9287160/artwork.jpg/296x296bf.webp".into(),
                        route_path: "/album/1823621944".into(),
                        aspect_ratio: "square".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "1454404942".into(),
                        kind: "albums".into(),
                        title: "Qesset Hob".into(),
                        subtitle: "Ramy Ayach".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music114/v4/f8/bc/fe/f8bcfeb2-0c56-06f3-d2d8-b59aaf43ca8a/Qesset_Hob.jpg/296x296bf.webp".into(),
                        route_path: "/album/1454404942".into(),
                        aspect_ratio: "square".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "l.35fkGk".into(),
                        kind: "library-albums".into(),
                        title: "Por Primera Vez".into(),
                        subtitle: "Camilo".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music125/v4/a5/62/6a/a5626ad3-8eca-1db3-fdac-2922982d1a9e/886448400929.jpg/296x296bf.webp".into(),
                        route_path: "/library/albums/l.35fkGk".into(),
                        aspect_ratio: "square".into(),
                        in_library: true,
                        ..Default::default()
                    },
                    LockupItem {
                        id: "1440623290".into(),
                        kind: "albums".into(),
                        title: "Hello My Name Is... (Deluxe Version)".into(),
                        subtitle: "Bridgit Mendler".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music124/v4/9a/ae/0d/9aae0d53-58d9-5082-bc07-db4223758b6d/00050087287467.rgb.jpg/296x296bf.webp".into(),
                        route_path: "/album/1440623290".into(),
                        aspect_ratio: "square".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "p.KoKOWr2u3mRzJ1K".into(),
                        kind: "library-playlists".into(),
                        title: "Indonesian Music Today".into(),
                        subtitle: "Apple Music Indonesian Music".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Features115/v4/bf/dd/8d/bfdd8d51-8402-9aa1-4633-ee85d182adff/U0MtTVMtV1ctSW5kb25lc2lhbl9NdXNpY19Ub2RheS1BREFNX0lEPTEwNDg0Nzg2MTYucG5n.png/296x296SC.DN02.webp".into(),
                        route_path: "/library/playlist/p.KoKOWr2u3mRzJ1K".into(),
                        aspect_ratio: "square".into(),
                        in_library: true,
                        ..Default::default()
                    },
                ],
                tracks: Vec::new(),
                ..Default::default()
            },
            ShelfSection {
                id: "home-more-from".into(),
                title: "Prominent Band".into(),
                header_eyebrow: "More From".into(),
                header_artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music116/v4/e6/86/3c/e6863ce8-51dd-642b-36a8-b5f74a85218b/artwork.jpg/120x120ac.webp".into(),
                header_artwork_kind: "artists".into(),
                kind: "lockup".into(),
                items: vec![
                    LockupItem {
                        id: "1645760556".into(),
                        kind: "albums".into(),
                        title: "Tuk Jadi Pemenang (Ost. Super Camp) - Single".into(),
                        subtitle: "Prominent Band".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music122/v4/e2/34/8e/e2348e2a-b914-9486-3d0d-7c1e3e4e9bfe/artwork.jpg/296x296bf.webp".into(),
                        route_path: "/album/1645760556".into(),
                        aspect_ratio: "square".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "1833799253".into(),
                        kind: "albums".into(),
                        title: "Santri Indonesia - Single".into(),
                        subtitle: "Prominent Band".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music221/v4/08/a2/93/08a29363-0b92-f9e6-13d4-4de798183ea5/artwork.jpg/296x296bf.webp".into(),
                        route_path: "/album/1833799253".into(),
                        aspect_ratio: "square".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "6795882301".into(),
                        kind: "albums".into(),
                        title: "Instrumental Album (Acoustic Version)".into(),
                        subtitle: "Prominent Band".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music211/v4/b3/1c/2b/b31c2b61-419d-083c-a84f-690750c0f4fb/artwork.jpg/296x296bf.webp".into(),
                        route_path: "/album/6795882301".into(),
                        aspect_ratio: "square".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "1606548514".into(),
                        kind: "albums".into(),
                        title: "Tetap Bersamamu (Ost. Yudisium 593) - Single".into(),
                        subtitle: "Prominent Band".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music126/v4/85/9d/1a/859d1a44-5e63-1c63-9927-80c39f160644/artwork.jpg/296x296bf.webp".into(),
                        route_path: "/album/1606548514".into(),
                        aspect_ratio: "square".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "1885973347".into(),
                        kind: "albums".into(),
                        title: "Sang Terdepan (feat. Immortal FC) - Single".into(),
                        subtitle: "Prominent Band".into(),
                        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/Music221/v4/73/bd/99/73bd9993-d3f4-f11e-08bc-9789667f1c67/artwork.jpg/296x296bf.webp".into(),
                        route_path: "/album/1885973347".into(),
                        aspect_ratio: "square".into(),
                        ..Default::default()
                    },
                ],
                tracks: Vec::new(),
                ..Default::default()
            },
            ShelfSection {
                id: "home-circle-artists".into(),
                title: "More Like Daft Punk".into(),
                kind: "circle_lockup".into(),
                items: vec![
                    LockupItem {
                        id: "5468295".into(),
                        kind: "artists".into(),
                        title: "Daft Punk".into(),
                        subtitle: "Artist".into(),
                        route_path: "/artist/5468295".into(),
                        aspect_ratio: "circle".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "29457249".into(),
                        kind: "artists".into(),
                        title: "Justice".into(),
                        subtitle: "Artist".into(),
                        route_path: "/artist/29457249".into(),
                        aspect_ratio: "circle".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "412778295".into(),
                        kind: "artists".into(),
                        title: "Disclosure".into(),
                        subtitle: "Artist".into(),
                        route_path: "/artist/412778295".into(),
                        aspect_ratio: "circle".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "312095".into(),
                        kind: "artists".into(),
                        title: "Kavinsky".into(),
                        subtitle: "Artist".into(),
                        route_path: "/artist/312095".into(),
                        aspect_ratio: "circle".into(),
                        ..Default::default()
                    },
                    LockupItem {
                        id: "651789".into(),
                        kind: "artists".into(),
                        title: "M83".into(),
                        subtitle: "Artist".into(),
                        route_path: "/artist/651789".into(),
                        aspect_ratio: "circle".into(),
                        ..Default::default()
                    },
                ],
                tracks: Vec::new(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

fn mock_library_page(title: &str) -> PageData {
    PageData {
        title: title.to_owned(),
        shelves: vec![ShelfSection {
            id: format!("mock-{}", title.to_ascii_lowercase().replace(' ', "-")),
            title: title.to_owned(),
            kind: "lockup".into(),
            items: vec![
                LockupItem {
                    id: "l.pin1".into(),
                    kind: "library-albums".into(),
                    title: "Random Access Memories".into(),
                    subtitle: "Daft Punk".into(),
                    route_path: "/library/albums/l.pin1".into(),
                    aspect_ratio: "square".into(),
                    in_library: true,
                    ..Default::default()
                },
                LockupItem {
                    id: "p.pin2".into(),
                    kind: "library-playlists".into(),
                    title: "Late Night Focus".into(),
                    subtitle: "Playlist".into(),
                    route_path: "/library/playlist/p.pin2".into(),
                    aspect_ratio: "square".into(),
                    in_library: true,
                    ..Default::default()
                },
            ],
            tracks: Vec::new(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn mock_library_songs_page() -> PageData {
    PageData {
        title: "Songs".into(),
        tracks: vec![
            TrackItem {
                id: "s.1".into(),
                track_number: 1,
                disc_number: 1,
                title: "Get Lucky".into(),
                artist_name: "Daft Punk".into(),
                album_name: "Random Access Memories".into(),
                duration_ms: 248000,
                kind: "library-songs".into(),
                in_library: true,
                ..Default::default()
            },
            TrackItem {
                id: "s.2".into(),
                track_number: 2,
                disc_number: 1,
                title: "Instant Crush".into(),
                artist_name: "Daft Punk".into(),
                album_name: "Random Access Memories".into(),
                duration_ms: 337000,
                kind: "library-songs".into(),
                in_library: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

fn mock_library_album_detail(id: &str) -> PageData {
    let mut p = mock_library_songs_page();
    p.title = "Random Access Memories".into();
    p.subtitle = "Daft Punk".into();
    p.genre = "Electronic".into();
    p.release_date = "2013-05-17".into();
    p.resource_id = id.to_owned();
    p.resource_kind = "library-albums".into();
    p.in_library = true;
    p
}

fn mock_library_playlist_detail(id: &str) -> PageData {
    let mut p = mock_library_songs_page();
    p.title = "Late Night Focus".into();
    p.subtitle = "Your Library".into();
    p.resource_id = id.to_owned();
    p.resource_kind = "library-playlists".into();
    p.in_library = true;
    p
}

fn mock_library_search_page(term: &str) -> PageData {
    let mut p = mock_library_page(&format!("Results for “{term}”"));
    p.subtitle = "Your Library".into();
    p
}
