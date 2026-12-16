//! Background library synchronization coordinator.
//!
//! When an Apple Account Store session is signed in, sync uses Apple Cloud
//! Library DAAP (`daap_check_revision` + `daap_sync_library`) for fast revision
//! checks and delta/full track updates, then refreshes only the AMP collections
//! that changed or are missing from disk. When not signed in (or if DAAP fails),
//! it falls back cleanly to AMP probe + collection sync.

use super::state::{
    current_auth_bridge_thread, current_locale, log_error, log_info, shared_client,
    shared_hls_backend, shared_library_store, shared_runtime, wait_for_session_boot,
};
use amuseic_api::client::AmpClient;
use amuseic_api::endpoints;
use amuseic_apple_auth::{AppleMusicStore, DaapTrack};
use amuseic_core::models::{LockupItem, TrackItem};
use amuseic_musickit::library_store::{
    LibraryCollection, LibraryProbeSnapshot, LibraryStore, LibrarySyncProgress,
    RECENTLY_ADDED_PROBE_LIMIT, now_unix_secs,
};
use cxx_qt_lib::QString;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static LIBRARY_SYNC_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static LIBRARY_SYNC_PERIODIC_STARTED: AtomicBool = AtomicBool::new(false);

/// Bumped on sign-out so a sync started by the previous account stops writing
/// its snapshot and state after the session has moved on.
static LIBRARY_SYNC_EPOCH: AtomicU64 = AtomicU64::new(0);

const PERIODIC_SYNC_INTERVAL_SECS: u64 = 15 * 60;

fn is_current_epoch(epoch: u64) -> bool {
    LIBRARY_SYNC_EPOCH.load(Ordering::Acquire) == epoch
}

pub(crate) fn library_sync_state() -> &'static str {
    let progress = shared_library_store().progress();
    if progress.active {
        "building"
    } else if progress.last_sync_unix > 0 && progress.error.is_empty() {
        "ready"
    } else {
        "idle"
    }
}

pub(super) fn reset_library_sync() {
    LIBRARY_SYNC_EPOCH.fetch_add(1, Ordering::AcqRel);
    LIBRARY_SYNC_IN_FLIGHT.store(false, Ordering::Release);
    LIBRARY_SYNC_PERIODIC_STARTED.store(false, Ordering::Release);
    shared_library_store().clear_all();
    publish_progress(LibrarySyncProgress::default());
}

pub(super) fn spawn_library_sync(force_full: bool) {
    if LIBRARY_SYNC_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    let epoch = LIBRARY_SYNC_EPOCH.load(Ordering::Acquire);
    ensure_periodic_sync(epoch);
    shared_runtime().spawn(async move {
        run_library_sync(epoch, force_full).await;
        if is_current_epoch(epoch) {
            LIBRARY_SYNC_IN_FLIGHT.store(false, Ordering::Release);
        }
    });
}

/// Refreshes Recently Added once Apple's list reflects an add, then syncs the
/// other collections. The list lags the add by a few seconds, and a full sync
/// can spend minutes on songs before it publishes, so the page is refreshed
/// here instead of waiting on it.
pub(super) fn spawn_library_sync_after_add() {
    let epoch = LIBRARY_SYNC_EPOCH.load(Ordering::Acquire);
    shared_runtime().spawn(async move {
        let (_, lang) = current_locale();
        let client = shared_client();
        let store = shared_library_store();
        let before = store.recent_top_ids();
        for delay_secs in [1, 2, 3, 5, 8, 13] {
            tokio::time::sleep(std::time::Duration::from_secs(delay_secs)).await;
            match endpoints::fetch_library_recently_added_top_ids(
                client,
                &lang,
                RECENTLY_ADDED_PROBE_LIMIT,
            )
            .await
            {
                Ok(ids) if ids != before => {
                    match endpoints::fetch_library_recently_added(client, &lang).await {
                        Ok(page) if is_current_epoch(epoch) => {
                            store.save_recently_added(
                                page.shelves.into_iter().flat_map(|s| s.items).collect(),
                            );
                            publish_refresh(None);
                        }
                        Ok(_) => return,
                        Err(err) => log_error(
                            "library-sync",
                            &format!("recently-added refresh failed: {err}"),
                        ),
                    }
                    break;
                }
                Ok(_) => {}
                Err(err) => {
                    log_error(
                        "library-sync",
                        &format!("recently-added probe failed: {err}"),
                    );
                    break;
                }
            }
        }
        spawn_library_sync(false);
    });
}

fn ensure_periodic_sync(epoch: u64) {
    if LIBRARY_SYNC_PERIODIC_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    shared_runtime().spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(PERIODIC_SYNC_INTERVAL_SECS)).await;
            if !is_current_epoch(epoch) {
                return;
            }
            if shared_client().has_user_token().await {
                spawn_library_sync(false);
            }
        }
    });
}

fn publish_progress(progress: LibrarySyncProgress) {
    shared_library_store().set_progress(progress.clone());
    if let Some(qt_thread) = current_auth_bridge_thread() {
        let _ = qt_thread.queue(move |mut qobj| {
            qobj.as_mut().set_library_sync_active(progress.active);
            qobj.as_mut()
                .set_library_sync_stage(QString::from(&progress.stage));
            qobj.as_mut().set_library_sync_progress(progress.progress);
            qobj.as_mut()
                .set_library_sync_completed_steps(progress.completed_steps as i32);
            qobj.as_mut()
                .set_library_sync_total_steps(progress.total_steps as i32);
            qobj.as_mut()
                .set_library_sync_last_unix(progress.last_sync_unix as i64);
            qobj.as_mut()
                .set_library_sync_error(QString::from(&progress.error));
        });
    }
}

fn publish_refresh(playlists: Option<Vec<LockupItem>>) {
    if let Some(qt_thread) = current_auth_bridge_thread() {
        let playlists_json = playlists.and_then(|items| serde_json::to_string(&items).ok());
        let _ = qt_thread.queue(move |mut qobj| {
            if let Some(json) = playlists_json {
                qobj.as_mut().set_playlists_json(QString::from(&json));
            }
            let next = qobj.as_ref().library_revision.wrapping_add(1);
            qobj.as_mut().set_library_revision(next);
        });
    }
}

struct CollectionSyncOutcome {
    any_updated: bool,
    synced: Vec<LibraryCollection>,
    updated_playlists: Option<Vec<LockupItem>>,
    first_error: Option<String>,
}

/// Fetches and persists each requested AMP library collection in order,
/// reporting progress with an optional `completed_offset` (used when DAAP
/// already completed the songs step).
#[allow(clippy::too_many_arguments)]
async fn sync_collections(
    epoch: u64,
    collections: &[LibraryCollection],
    completed_offset: u32,
    total_steps: u32,
    prev_last_sync: u64,
    client: &Arc<AmpClient>,
    store: &Arc<LibraryStore>,
    lang: &str,
) -> Option<CollectionSyncOutcome> {
    let mut outcome = CollectionSyncOutcome {
        any_updated: false,
        synced: Vec::new(),
        updated_playlists: None,
        first_error: None,
    };

    for (idx, collection) in collections.iter().copied().enumerate() {
        if !is_current_epoch(epoch) {
            return None;
        }
        let completed = completed_offset.saturating_add(idx as u32);
        publish_progress(LibrarySyncProgress {
            active: true,
            stage: collection.stage_key().into(),
            progress: (completed as f64 + 0.15) / (total_steps.max(1) as f64),
            completed_steps: completed,
            total_steps,
            last_sync_unix: prev_last_sync,
            error: String::new(),
        });

        match collection {
            LibraryCollection::Playlists => {
                match endpoints::fetch_library_all_playlists(client, lang).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if is_current_epoch(epoch) {
                            store.save_playlists(items.clone());
                            outcome.updated_playlists = Some(items);
                            outcome.any_updated = true;
                            outcome.synced.push(collection);
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("playlists sync failed: {err}"));
                        outcome.first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::MadeForYou => {
                match endpoints::fetch_library_made_for_you(client, lang, None).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if is_current_epoch(epoch) {
                            store.save_made_for_you(items);
                            outcome.any_updated = true;
                            outcome.synced.push(collection);
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("made-for-you sync failed: {err}"));
                        outcome.first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::RecentlyAdded => {
                match endpoints::fetch_library_recently_added(client, lang).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if is_current_epoch(epoch) {
                            store.save_recently_added(items);
                            outcome.any_updated = true;
                            outcome.synced.push(collection);
                        }
                    }
                    Err(err) => {
                        log_error(
                            "library-sync",
                            &format!("recently-added sync failed: {err}"),
                        );
                        outcome.first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::Albums => {
                match endpoints::fetch_library_albums(client, lang, None).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if is_current_epoch(epoch) {
                            store.save_albums(items);
                            outcome.any_updated = true;
                            outcome.synced.push(collection);
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("albums sync failed: {err}"));
                        outcome.first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::Artists => {
                match endpoints::fetch_library_artists(client, lang, None).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if is_current_epoch(epoch) {
                            store.save_artists(items);
                            outcome.any_updated = true;
                            outcome.synced.push(collection);
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("artists sync failed: {err}"));
                        outcome.first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::Songs => {
                match endpoints::warm_library_song_snapshot(client, lang, None).await {
                    Ok(tracks) => {
                        if is_current_epoch(epoch) {
                            store.save_songs_shared(Arc::clone(&tracks));
                            crate::library_cache::save_library_snapshot(&tracks, lang, None);
                            outcome.any_updated = true;
                            outcome.synced.push(collection);
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("songs sync failed: {err}"));
                        outcome.first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::MusicVideos => {
                match endpoints::fetch_library_music_videos(client, lang).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if is_current_epoch(epoch) {
                            store.save_music_videos(items, page.tracks);
                            outcome.any_updated = true;
                            outcome.synced.push(collection);
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("music-videos sync failed: {err}"));
                        outcome.first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
        }
    }

    if !is_current_epoch(epoch) {
        return None;
    }
    Some(outcome)
}

async fn run_library_sync(epoch: u64, force_full: bool) {
    wait_for_session_boot().await;
    if !is_current_epoch(epoch) {
        return;
    }
    let client = shared_client();
    if !client.has_user_token().await {
        return;
    }
    let (_, lang) = current_locale();
    let store = shared_library_store();
    let has_cached_data = store.load_from_disk_if_needed();

    if let Some(tracks) = store.songs_all() {
        client
            .install_library_song_snapshot(
                &lang,
                None,
                tracks,
                std::time::Instant::now() + std::time::Duration::from_secs(7 * 24 * 3600),
            )
            .await;
    } else if let Some((tracks, _)) = crate::library_cache::load_library_snapshot(&lang, None) {
        let tracks = Arc::new(tracks);
        store.save_songs_shared(Arc::clone(&tracks));
        client
            .install_library_song_snapshot(
                &lang,
                None,
                tracks,
                std::time::Instant::now() + std::time::Duration::from_secs(7 * 24 * 3600),
            )
            .await;
    }

    let prev_last_sync = store.progress().last_sync_unix;
    if force_full || !has_cached_data {
        publish_progress(LibrarySyncProgress {
            active: true,
            stage: "checking".into(),
            progress: 0.05,
            completed_steps: 0,
            total_steps: LibraryCollection::ALL.len() as u32,
            last_sync_unix: prev_last_sync,
            error: String::new(),
        });
    }

    let apple_store = shared_hls_backend().apple_store();
    if apple_store.is_signed_in() {
        match try_run_daap_sync(
            epoch,
            force_full,
            Arc::clone(apple_store),
            client,
            store,
            &lang,
            has_cached_data,
            prev_last_sync,
        )
        .await
        {
            Ok(()) => return,
            Err(err) => {
                log_error(
                    "library-sync",
                    &format!("DAAP library sync failed ({err}); falling back to AMP"),
                );
            }
        }
    }

    run_amp_sync(epoch, force_full, client, store, &lang, prev_last_sync).await;
}

async fn run_amp_sync(
    epoch: u64,
    force_full: bool,
    client: &Arc<AmpClient>,
    store: &Arc<LibraryStore>,
    lang: &str,
    prev_last_sync: u64,
) {
    let (songs_total, albums_total, artists_total, mv_total, recent_ids, pl_fp) = tokio::join!(
        endpoints::fetch_library_collection_total(client, lang, "/v1/me/library/songs"),
        endpoints::fetch_library_collection_total(client, lang, "/v1/me/library/albums"),
        endpoints::fetch_library_collection_total(client, lang, "/v1/me/library/artists"),
        endpoints::fetch_library_collection_total(client, lang, "/v1/me/library/music-videos"),
        endpoints::fetch_library_recently_added_top_ids(client, lang, RECENTLY_ADDED_PROBE_LIMIT),
        endpoints::fetch_library_playlist_fingerprints(client, lang),
    );

    if !is_current_epoch(epoch) {
        return;
    }

    let probe = LibraryProbeSnapshot {
        songs_total: songs_total.ok().flatten(),
        albums_total: albums_total.ok().flatten(),
        artists_total: artists_total.ok().flatten(),
        music_videos_total: mv_total.ok().flatten(),
        recent_top_ids: recent_ids.unwrap_or_default(),
        playlist_fingerprints: pl_fp.unwrap_or_default(),
    };

    let now = now_unix_secs();
    let needed = store.collections_needing_sync(&probe, lang, now, force_full);
    if needed.is_empty() {
        store.record_probe_commit(&probe, lang, now, false);
        publish_progress(LibrarySyncProgress {
            active: false,
            stage: "ready".into(),
            progress: 1.0,
            completed_steps: 0,
            total_steps: 0,
            last_sync_unix: now,
            error: String::new(),
        });
        log_info("library-sync", "library up to date");
        return;
    }

    let total_steps = needed.len() as u32;
    let Some(outcome) = sync_collections(
        epoch,
        &needed,
        0,
        total_steps,
        prev_last_sync,
        client,
        store,
        lang,
    )
    .await
    else {
        return;
    };

    store.invalidate_details_after_sync(&outcome.synced, &probe.playlist_fingerprints, force_full);
    let finished_unix = now_unix_secs();
    if let Some(err) = outcome.first_error {
        publish_progress(LibrarySyncProgress {
            active: false,
            stage: "error".into(),
            progress: 0.0,
            completed_steps: 0,
            total_steps,
            last_sync_unix: prev_last_sync,
            error: err,
        });
    } else {
        let full_done = force_full || needed.len() == LibraryCollection::ALL.len();
        store.record_probe_commit(&probe, lang, finished_unix, full_done);
        publish_progress(LibrarySyncProgress {
            active: false,
            stage: "ready".into(),
            progress: 1.0,
            completed_steps: total_steps,
            total_steps,
            last_sync_unix: finished_unix,
            error: String::new(),
        });
        log_info("library-sync", "library sync completed");
    }

    if outcome.any_updated {
        publish_refresh(outcome.updated_playlists);
    }
}

#[allow(clippy::too_many_arguments)]
async fn try_run_daap_sync(
    epoch: u64,
    force_full: bool,
    apple_store: Arc<AppleMusicStore>,
    client: &Arc<AmpClient>,
    store: &Arc<LibraryStore>,
    lang: &str,
    has_cached_data: bool,
    prev_last_sync: u64,
) -> Result<(), String> {
    let prev_rev = store.daap_revision().unwrap_or(0);
    let rev_store = Arc::clone(&apple_store);
    let server_rev = tokio::task::spawn_blocking(move || rev_store.daap_check_revision())
        .await
        .map_err(|e| format!("DAAP revision task failed: {e}"))?
        .map_err(|e| e.to_string())?;

    if !is_current_epoch(epoch) {
        return Ok(());
    }

    let now = now_unix_secs();
    if !force_full
        && has_cached_data
        && prev_rev == server_rev
        && store.has_all_cached_collections(lang)
    {
        store.record_daap_commit(server_rev, None, lang, now, false);
        publish_progress(LibrarySyncProgress {
            active: false,
            stage: "ready".into(),
            progress: 1.0,
            completed_steps: 0,
            total_steps: 0,
            last_sync_unix: now,
            error: String::new(),
        });
        log_info(
            "library-sync",
            &format!("library up to date via DAAP (rev {server_rev})"),
        );
        return Ok(());
    }

    let since_rev = if force_full || store.songs_all().is_none() {
        0
    } else {
        prev_rev
    };

    publish_progress(LibrarySyncProgress {
        active: true,
        stage: "songs".into(),
        progress: 0.15,
        completed_steps: 0,
        total_steps: 4,
        last_sync_unix: prev_last_sync,
        error: String::new(),
    });

    let sync_store = Arc::clone(&apple_store);
    let daap_res = tokio::task::spawn_blocking(move || sync_store.daap_sync_library(since_rev))
        .await
        .map_err(|e| format!("DAAP sync task failed: {e}"))?
        .map_err(|e| e.to_string())?;

    if !is_current_epoch(epoch) {
        return Ok(());
    }

    let is_full = daap_res.is_full_snapshot();
    let items_changed = daap_res.items_changed();
    let containers_changed = daap_res.containers_changed();
    let mv_changed = daap_res.upserted_items.iter().any(DaapTrack::is_music_video)
        || !daap_res.deleted_item_ids.is_empty();

    let mut any_updated = false;
    let mut synced: Vec<LibraryCollection> = Vec::new();
    let mut updated_id_map = None;

    if is_full || items_changed {
        let incoming_songs: Vec<(u32, TrackItem)> = daap_res
            .upserted_items
            .iter()
            .filter(|t| !t.is_music_video())
            .map(|t| (t.daap_id, daap_track_to_track_item(t)))
            .collect();
        let (tracks, id_map) =
            store.apply_daap_songs_sync(incoming_songs, &daap_res.deleted_item_ids, is_full);
        updated_id_map = Some(id_map);
        client
            .install_library_song_snapshot(
                lang,
                None,
                Arc::clone(&tracks),
                std::time::Instant::now() + std::time::Duration::from_secs(7 * 24 * 3600),
            )
            .await;
        crate::library_cache::save_library_snapshot(&tracks, lang, None);
        any_updated = true;
        synced.push(LibraryCollection::Songs);
    }

    let missing = store.missing_collections();
    let mut followups: Vec<LibraryCollection> = Vec::new();
    let mut push_unique = |c: LibraryCollection| {
        if !followups.contains(&c) {
            followups.push(c);
        }
    };
    if is_full || containers_changed || missing.contains(&LibraryCollection::Playlists) {
        push_unique(LibraryCollection::Playlists);
    }
    if is_full || containers_changed || missing.contains(&LibraryCollection::MadeForYou) {
        push_unique(LibraryCollection::MadeForYou);
    }
    if is_full || items_changed || missing.contains(&LibraryCollection::RecentlyAdded) {
        push_unique(LibraryCollection::RecentlyAdded);
    }
    if is_full || items_changed || missing.contains(&LibraryCollection::Albums) {
        push_unique(LibraryCollection::Albums);
    }
    if is_full || items_changed || missing.contains(&LibraryCollection::Artists) {
        push_unique(LibraryCollection::Artists);
    }
    if is_full || mv_changed || missing.contains(&LibraryCollection::MusicVideos) {
        push_unique(LibraryCollection::MusicVideos);
    }

    let total_steps = (followups.len() as u32).saturating_add(1);
    let Some(outcome) = sync_collections(
        epoch,
        &followups,
        1,
        total_steps,
        prev_last_sync,
        client,
        store,
        lang,
    )
    .await
    else {
        return Ok(());
    };

    any_updated |= outcome.any_updated;
    synced.extend(outcome.synced);

    store.invalidate_details_after_sync(&synced, &[], force_full || containers_changed);
    let finished_unix = now_unix_secs();
    if let Some(err) = outcome.first_error {
        publish_progress(LibrarySyncProgress {
            active: false,
            stage: "error".into(),
            progress: 0.0,
            completed_steps: 0,
            total_steps,
            last_sync_unix: prev_last_sync,
            error: err,
        });
    } else {
        store.record_daap_commit(
            daap_res.server_revision,
            updated_id_map,
            lang,
            finished_unix,
            is_full,
        );
        publish_progress(LibrarySyncProgress {
            active: false,
            stage: "ready".into(),
            progress: 1.0,
            completed_steps: total_steps,
            total_steps,
            last_sync_unix: finished_unix,
            error: String::new(),
        });
        log_info(
            "library-sync",
            &format!(
                "library sync completed via DAAP (rev {}, delta_from={}, upserted={}, deleted={})",
                daap_res.server_revision,
                daap_res.delta_from_revision,
                daap_res.upserted_items.len(),
                daap_res.deleted_item_ids.len()
            ),
        );
    }

    if any_updated {
        publish_refresh(outcome.updated_playlists);
    }
    Ok(())
}

fn daap_track_to_track_item(t: &DaapTrack) -> TrackItem {
    let artist_name = if !t.artist_name.is_empty() {
        t.artist_name.clone()
    } else {
        t.album_artist.clone()
    };
    TrackItem {
        id: t.effective_library_id(),
        track_number: t.track_number,
        disc_number: t.disc_number,
        title: t.title.clone(),
        artist_name,
        album_name: t.album_name.clone(),
        duration_ms: t.duration_ms,
        artwork_url: String::new(),
        artwork_colors: Vec::new(),
        is_explicit: t.is_explicit,
        preview_url: String::new(),
        kind: if t.is_music_video() {
            "library-music-videos".into()
        } else {
            "library-songs".into()
        },
        catalog_id: t.effective_catalog_id(),
        artist_id: t.cloud_artist_id.clone(),
        artists: Vec::new(),
        album_id: t.cloud_album_id.clone(),
        share_url: String::new(),
        in_library: true,
        is_favorited: t.liked_state == 2,
        rating: match t.liked_state {
            2 => 1,
            3 => -1,
            _ => 0,
        },
        is_popular: false,
        is_unavailable: false,
    }
}
