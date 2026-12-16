use amuseic_api::activity::{DEFAULT_PLAY_ACTIVITY_URL, PlayActivityClient};
use amuseic_api::client::AmpClient;
use amuseic_core::models::TrackItem;
use amuseic_musickit::controller::{MusicKitController, PersistedPlaybackState};
use amuseic_musickit::instance::{
    MusicKitConfig, MusicKitInstance, PlaybackStates, PlayerRepeatMode, PlayerShuffleMode,
};
use amuseic_musickit::media_item::{MediaItem, MediaItemState};
use amuseic_musickit::queue::{AdvanceOutcome, QueueManager};
use amuseic_musickit::resolver::{MKPlayableAssetResolver, ResolverOptions};
use amuseic_musickit::storekit::{InMemoryCredentialStore, Reflector, StoreKit, StoreKitEndpoints};
use amuseic_playback::{
    AudioFormat, BackendState, BoxFuture, LoadSource, NativeHlsBackend, PlaybackBackend,
    PlaybackError, PlaybackEvent,
};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn sample_track(id: &str, preview_url: &str) -> TrackItem {
    TrackItem {
        id: id.to_owned(),
        track_number: 1,
        disc_number: 1,
        title: format!("Track {id}"),
        artist_name: "Artist".into(),
        album_name: "Album".into(),
        duration_ms: 30_000,
        artwork_url: "https://is1-ssl.mzstatic.com/image/thumb/x/{w}x{h}bb.{f}".into(),
        is_explicit: false,
        preview_url: preview_url.to_owned(),
        kind: "songs".into(),
        artist_id: "1".into(),
        album_id: "2".into(),
        share_url: String::new(),
        in_library: false,
        is_favorited: false,
        rating: 0,
        ..Default::default()
    }
}

fn make_wav_file(name: &str) -> std::path::PathBuf {
    let sr: u32 = 44_100;
    let frames: u32 = 22_050;
    let data_bytes = frames * 4;
    let mut out = Vec::with_capacity((44 + data_bytes) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&(sr * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    out.resize(44 + data_bytes as usize, 0);

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("amuseic_mk_{name}_{stamp}.wav"));
    std::fs::write(&path, out).unwrap();
    path
}

struct CountingBackend {
    clears: AtomicUsize,
    tx: tokio::sync::broadcast::Sender<PlaybackEvent>,
}

impl CountingBackend {
    fn new() -> Self {
        let (tx, _) = tokio::sync::broadcast::channel(8);
        Self {
            clears: AtomicUsize::new(0),
            tx,
        }
    }
}

impl PlaybackBackend for CountingBackend {
    fn load(&self, _source: LoadSource) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async { Ok(()) })
    }
    fn play(&self) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async { Ok(()) })
    }
    fn pause(&self) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async { Ok(()) })
    }
    fn stop(&self) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async { Ok(()) })
    }
    fn seek(&self, _position_ms: u64) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async { Ok(()) })
    }
    fn set_volume(&self, _volume: f32) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async { Ok(()) })
    }
    fn state(&self) -> BackendState {
        BackendState::Idle
    }
    fn position_ms(&self) -> u64 {
        0
    }
    fn duration_ms(&self) -> u64 {
        0
    }
    fn current_format(&self) -> AudioFormat {
        AudioFormat::Unknown
    }
    fn subscribe(&self) -> tokio::sync::broadcast::Receiver<PlaybackEvent> {
        self.tx.subscribe()
    }
    fn clear_next(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.clears.fetch_add(1, Ordering::SeqCst);
        })
    }
}

#[tokio::test]
async fn queue_mutations_clear_prepared_next() {
    let store = Arc::new(InMemoryCredentialStore::new());
    let http = reqwest::Client::new();
    let reflector = Reflector::with_domain_bases(http.clone(), Vec::new());
    let sk = Arc::new(StoreKit::with_dependencies(
        "dev-tok",
        store,
        reflector,
        http,
        StoreKitEndpoints::default(),
    ));
    let instance = MusicKitInstance::new(MusicKitConfig::default(), sk);
    let client = Arc::new(AmpClient::with_base_url("http://127.0.0.1:1").unwrap());
    let backend = Arc::new(CountingBackend::new());
    let activity = PlayActivityClient::new(reqwest::Client::new(), "http://127.0.0.1:1/play");
    let ctrl = MusicKitController::new(instance, client, backend.clone(), activity);

    let items: Vec<MediaItem> = ["1", "2"]
        .iter()
        .map(|id| MediaItem::from_track_item(&sample_track(id, ""), None))
        .collect();
    ctrl.restore_persisted_state(PersistedPlaybackState {
        items: items.clone(),
        unshuffled_items: items,
        history: Vec::new(),
        current_index: Some(0),
        shuffle_mode: PlayerShuffleMode::Off,
        repeat_mode: PlayerRepeatMode::Off,
        autoplay_enabled: false,
        context_container_id: None,
        context_title: None,
        volume: 0.8,
        muted: false,
        saved_volume: 0.8,
        position_ms: 0,
    })
    .await;

    ctrl.insert_tracks_at(vec![sample_track("3", "")], 1).await;
    assert_eq!(backend.clears.load(Ordering::SeqCst), 1);

    ctrl.play_next_tracks(vec![sample_track("4", "")], false)
        .await;
    assert_eq!(backend.clears.load(Ordering::SeqCst), 2);
}

#[test]
fn media_item_states_and_artwork_dpr_scaling() {
    let mut item =
        MediaItem::from_track_item(&sample_track("101", "https://example.com/p.m4a"), None);
    assert_eq!(item.state, MediaItemState::None);
    item.transition_state(MediaItemState::Loading);
    assert_eq!(item.state, MediaItemState::Loading);
    item.transition_state(MediaItemState::Ready);
    assert_eq!(item.state, MediaItemState::Ready);
    item.transition_state(MediaItemState::Playing);
    assert_eq!(item.state, MediaItemState::Playing);
    item.transition_state(MediaItemState::Ended);
    assert_eq!(item.state, MediaItemState::Ended);

    let art_1x = item.artwork_url_for(100, 100, 1.0);
    let art_2x = item.artwork_url_for(100, 100, 2.0);
    assert!(art_1x.contains("100x100"));
    assert!(art_2x.contains("200x200"));
}

#[test]
fn resolver_should_play_preview_matches_musickit_spec() {
    let item = MediaItem::from_track_item(
        &sample_track("101", "https://aod-ssl.itunes.apple.com/p.mp4"),
        None,
    );
    let mut lib_item = item.clone();
    lib_item.kind = "library-songs".into();
    lib_item.play_params.is_library = true;
    lib_item.preview_url.clear();

    assert!(MKPlayableAssetResolver::should_play_preview(
        &item,
        &ResolverOptions {
            preview_only: true,
            has_subscription: true,
            drm_available: true,
            ..Default::default()
        }
    ));
    assert!(MKPlayableAssetResolver::should_play_preview(
        &item,
        &ResolverOptions {
            has_subscription: false,
            drm_available: true,
            ..Default::default()
        }
    ));
    assert!(!MKPlayableAssetResolver::should_play_preview(
        &lib_item,
        &ResolverOptions {
            has_subscription: false,
            drm_available: true,
            ..Default::default()
        }
    ));
    assert!(!MKPlayableAssetResolver::should_play_preview(
        &item,
        &ResolverOptions {
            has_subscription: true,
            drm_available: true,
            ..Default::default()
        }
    ));
    assert!(MKPlayableAssetResolver::should_play_preview(
        &item,
        &ResolverOptions {
            has_subscription: true,
            drm_available: false,
            ..Default::default()
        }
    ));

    let parsed = MKPlayableAssetResolver::parse_play_assets_response(
        &json!({
            "results": {
                "assets": [{
                    "url": "https://audio.example.com/master.m3u8",
                    "keyServerUrl": "https://play.itunes.apple.com/WebObjects/MZPlay.woa/wa/fpsRequest",
                    "fairPlayKeyCertificateUrl": "https://s.mzstatic.com/skdtool_2021_certbundle.bin"
                }]
            }
        }),
        None,
    )
    .unwrap();
    assert!(parsed.requires_drm);
    assert_eq!(parsed.url, "https://audio.example.com/master.m3u8");
}

#[test]
fn queue_manager_shuffle_repeat_reorder_and_autoplay_seeds() {
    let mut q = QueueManager::default();
    let items: Vec<MediaItem> = (1..=6)
        .map(|i| {
            MediaItem::from_track_item(&sample_track(&format!("{i}"), ""), Some("alb-1".into()))
        })
        .collect();

    q.replace_queue(
        items,
        2,
        Some(PlayerShuffleMode::Off),
        Some(PlayerRepeatMode::Off),
        Some("alb-1".into()),
    );
    assert_eq!(q.current_item().unwrap().id, "3");

    q.set_shuffle_mode(PlayerShuffleMode::On);
    assert_eq!(q.current_index, Some(0));
    assert_eq!(q.current_item().unwrap().id, "3");
    assert_eq!(q.items.len(), 6);

    q.set_shuffle_mode(PlayerShuffleMode::Off);
    assert_eq!(q.current_index, Some(2));
    assert_eq!(
        q.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        vec!["1", "2", "3", "4", "5", "6"]
    );

    q.play_next(
        vec![MediaItem::from_track_item(&sample_track("99", ""), None)],
        false,
    );
    assert_eq!(q.items[3].id, "99");
    q.play_later(vec![MediaItem::from_track_item(
        &sample_track("100", ""),
        None,
    )]);
    assert_eq!(q.items.last().unwrap().id, "100");

    assert!(q.move_item(3, 4));
    assert_eq!(q.current_item().unwrap().id, "3");
    assert!(q.remove_item(0));
    assert_eq!(q.current_item().unwrap().id, "3");

    q.set_repeat_mode(PlayerRepeatMode::One);
    assert_eq!(q.advance_on_end(), AdvanceOutcome::RepeatCurrent);

    q.clear_upcoming();
    assert_eq!(q.up_next_items().len(), 0);
    assert!(!q.seedable_autoplay_items().is_empty());
}

#[tokio::test]
async fn controller_plays_emits_activity_and_manages_playback() {
    unsafe {
        std::env::set_var("AMUSEIC_HEADLESS_AUDIO", "1");
    }
    let received_events = Arc::new(Mutex::new(Vec::<u8>::new()));
    let hit_count = Arc::new(AtomicUsize::new(0));
    let ev_clone = Arc::clone(&received_events);
    let hc_clone = Arc::clone(&hit_count);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let ev_clone = Arc::clone(&ev_clone);
            let hc_clone = Arc::clone(&hc_clone);
            tokio::spawn(async move {
                let mut raw = Vec::new();
                let mut tmp = [0u8; 4096];
                while let Ok(n) = sock.read(&mut tmp).await {
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&tmp[..n]);
                    let text = String::from_utf8_lossy(&raw);
                    if let Some((hdr, body)) = text.split_once("\r\n\r\n") {
                        let cl = hdr
                            .lines()
                            .find_map(|l| {
                                l.split_once(':')
                                    .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                                    .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if body.len() >= cl {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(body)
                                && let Some(et) =
                                    v.pointer("/data/0/event-type").and_then(|x| x.as_u64())
                            {
                                ev_clone.lock().unwrap().push(et as u8);
                                hc_clone.fetch_add(1, Ordering::SeqCst);
                            }
                            break;
                        }
                    }
                }
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}",
                    )
                    .await;
            });
        }
    });

    let wav1 = make_wav_file("t1");
    let wav2 = make_wav_file("t2");

    let store = Arc::new(InMemoryCredentialStore::new());
    let http = reqwest::Client::new();
    let reflector = Reflector::with_domain_bases(http.clone(), Vec::new());
    let endpoints = StoreKitEndpoints {
        api_base: format!("http://{addr}"),
        itunes_buy_base: format!("http://{addr}"),
        play_base: format!("http://{addr}"),
    };
    let sk = Arc::new(StoreKit::with_dependencies(
        "dev-tok", store, reflector, http, endpoints,
    ));
    sk.apply_credentials("user-tok", Some(false), None, Some("us"))
        .await
        .unwrap();

    let instance = MusicKitInstance::new(
        MusicKitConfig {
            developer_token: "dev-tok".into(),
            ..Default::default()
        },
        sk,
    );
    let client = Arc::new(AmpClient::with_base_url(format!("http://{addr}")).unwrap());
    client.set_developer_token(Some("dev-tok".into())).await;
    let backend = Arc::new(NativeHlsBackend::default());
    let activity = PlayActivityClient::new(reqwest::Client::new(), format!("http://{addr}/play"));
    assert_eq!(
        DEFAULT_PLAY_ACTIVITY_URL,
        "https://universal-activity-service.itunes.apple.com/play"
    );

    let ctrl = MusicKitController::new(instance, client, backend, activity);
    let t1 = sample_track("1", &wav1.to_string_lossy());
    let t2 = sample_track("2", &wav2.to_string_lossy());

    ctrl.play_tracks(vec![t1, t2], 0, false, None)
        .await
        .unwrap();
    let snap = ctrl.snapshot().await;
    assert_eq!(snap.playback_state, PlaybackStates::Playing as i32);
    assert!(snap.is_playing);
    assert!(snap.is_preview);
    assert_eq!(snap.track_id, "1");

    ctrl.seek_ms(120).await.unwrap();
    assert_eq!(ctrl.snapshot().await.position_ms, 120);

    ctrl.next().await.unwrap();
    assert_eq!(ctrl.snapshot().await.track_id, "2");

    ctrl.pause().await.unwrap();
    assert_eq!(
        ctrl.snapshot().await.playback_state,
        PlaybackStates::Paused as i32
    );

    for _ in 0..20 {
        if hit_count.load(Ordering::SeqCst) >= 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(hit_count.load(Ordering::SeqCst) >= 2);
    let evs = received_events.lock().unwrap().clone();
    assert!(evs.contains(&1));
    assert!(evs.contains(&0));

    let _ = std::fs::remove_file(wav1);
    let _ = std::fs::remove_file(wav2);
}

#[tokio::test]
async fn controller_resume_from_paused_emits_play_start_and_subsequent_play_end() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let received_events: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));
    let ev_clone = received_events.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let ev_clone = ev_clone.clone();
            tokio::spawn(async move {
                let mut raw = Vec::new();
                let mut tmp = [0u8; 4096];
                while let Ok(n) = sock.read(&mut tmp).await {
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&tmp[..n]);
                    let text = String::from_utf8_lossy(&raw);
                    if let Some((hdr, body)) = text.split_once("\r\n\r\n") {
                        let cl = hdr
                            .lines()
                            .find_map(|l| {
                                l.split_once(':')
                                    .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                                    .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if body.len() >= cl {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(body)
                                && let Some(et) =
                                    v.pointer("/data/0/event-type").and_then(|x| x.as_u64())
                            {
                                ev_clone.lock().unwrap().push(et as u8);
                            }
                            break;
                        }
                    }
                }
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}",
                    )
                    .await;
            });
        }
    });

    let wav1 = make_wav_file("resume_t1");
    let store = Arc::new(InMemoryCredentialStore::new());
    let http = reqwest::Client::new();
    let reflector = Reflector::with_domain_bases(http.clone(), Vec::new());
    let endpoints = StoreKitEndpoints {
        api_base: format!("http://{addr}"),
        itunes_buy_base: format!("http://{addr}"),
        play_base: format!("http://{addr}"),
    };
    let sk = Arc::new(StoreKit::with_dependencies(
        "dev-tok", store, reflector, http, endpoints,
    ));
    sk.apply_credentials("user-tok", Some(false), None, Some("us"))
        .await
        .unwrap();

    let instance = MusicKitInstance::new(
        MusicKitConfig {
            developer_token: "dev-tok".into(),
            ..Default::default()
        },
        sk,
    );
    let client = Arc::new(AmpClient::with_base_url(format!("http://{addr}")).unwrap());
    client.set_developer_token(Some("dev-tok".into())).await;
    let backend = Arc::new(NativeHlsBackend::default());
    let activity = PlayActivityClient::new(reqwest::Client::new(), format!("http://{addr}/play"));

    let ctrl = MusicKitController::new(instance, client, backend, activity);
    let t1 = sample_track("1", &wav1.to_string_lossy());

    ctrl.play_tracks(vec![t1], 0, false, None).await.unwrap();
    ctrl.pause().await.unwrap();
    ctrl.play().await.unwrap();
    ctrl.pause().await.unwrap();

    for _ in 0..30 {
        if received_events.lock().unwrap().len() >= 4 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let evs = received_events.lock().unwrap().clone();
    let starts = evs.iter().filter(|&&e| e == 1).count();
    let ends = evs.iter().filter(|&&e| e == 0).count();
    assert_eq!(
        (starts, ends),
        (2, 2),
        "expected 2 PlayStart and 2 PlayEnd events across play->pause->play->pause, got {evs:?}"
    );

    let _ = std::fs::remove_file(wav1);
}

#[tokio::test]
async fn snapshot_repeat_mode_matches_musickit_js_codes() {
    let store = Arc::new(InMemoryCredentialStore::new());
    let http = reqwest::Client::new();
    let reflector = Reflector::with_domain_bases(http.clone(), Vec::new());
    let sk = Arc::new(StoreKit::with_dependencies(
        "dev-tok",
        store,
        reflector,
        http,
        StoreKitEndpoints::default(),
    ));
    let instance = MusicKitInstance::new(MusicKitConfig::default(), sk);
    let client = Arc::new(AmpClient::with_base_url("http://127.0.0.1:1").unwrap());
    let backend = Arc::new(NativeHlsBackend::default());
    let activity = PlayActivityClient::new(reqwest::Client::new(), "http://127.0.0.1:1/play");
    let ctrl = MusicKitController::new(instance, client, backend, activity);

    assert_eq!(ctrl.snapshot().await.repeat_mode, 0);

    ctrl.cycle_repeat().await;
    assert_eq!(
        ctrl.snapshot().await.repeat_mode,
        2,
        "RepeatMode::All must be 2"
    );

    ctrl.cycle_repeat().await;
    assert_eq!(
        ctrl.snapshot().await.repeat_mode,
        1,
        "RepeatMode::One must be 1"
    );
}

#[tokio::test]
async fn play_media_items_emits_manually_selected_end_reason_5() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let end_reasons: Arc<Mutex<Vec<u64>>> = Arc::new(Mutex::new(Vec::new()));
    let er_clone = end_reasons.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let er_clone = er_clone.clone();
            tokio::spawn(async move {
                let mut raw = Vec::new();
                let mut tmp = [0u8; 4096];
                while let Ok(n) = sock.read(&mut tmp).await {
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&tmp[..n]);
                    let text = String::from_utf8_lossy(&raw);
                    if let Some((hdr, body)) = text.split_once("\r\n\r\n") {
                        let cl = hdr
                            .lines()
                            .find_map(|l| {
                                l.split_once(':')
                                    .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                                    .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if body.len() >= cl {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(body)
                                && v.pointer("/data/0/event-type").and_then(|x| x.as_u64())
                                    == Some(0)
                                && let Some(er) = v
                                    .pointer("/data/0/end-reason-type")
                                    .and_then(|x| x.as_u64())
                            {
                                er_clone.lock().unwrap().push(er);
                            }
                            break;
                        }
                    }
                }
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}",
                    )
                    .await;
            });
        }
    });

    let wav1 = make_wav_file("f028_t1");
    let wav2 = make_wav_file("f028_t2");
    let store = Arc::new(InMemoryCredentialStore::new());
    let http = reqwest::Client::new();
    let reflector = Reflector::with_domain_bases(http.clone(), Vec::new());
    let endpoints = StoreKitEndpoints {
        api_base: format!("http://{addr}"),
        itunes_buy_base: format!("http://{addr}"),
        play_base: format!("http://{addr}"),
    };
    let sk = Arc::new(StoreKit::with_dependencies(
        "dev-tok", store, reflector, http, endpoints,
    ));
    sk.apply_credentials("user-tok", Some(false), None, Some("us"))
        .await
        .unwrap();

    let instance = MusicKitInstance::new(
        MusicKitConfig {
            developer_token: "dev-tok".into(),
            ..Default::default()
        },
        sk,
    );
    let client = Arc::new(AmpClient::with_base_url(format!("http://{addr}")).unwrap());
    client.set_developer_token(Some("dev-tok".into())).await;
    let backend = Arc::new(NativeHlsBackend::default());
    let activity = PlayActivityClient::new(reqwest::Client::new(), format!("http://{addr}/play"));

    let ctrl = MusicKitController::new(instance, client, backend, activity);
    let t1 = sample_track("1", &wav1.to_string_lossy());
    let t2 = sample_track("2", &wav2.to_string_lossy());

    ctrl.play_tracks(vec![t1], 0, false, None).await.unwrap();
    ctrl.play_tracks(vec![t2], 0, false, None).await.unwrap();

    for _ in 0..20 {
        if !end_reasons.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let reasons = end_reasons.lock().unwrap().clone();
    assert_eq!(
        reasons,
        vec![5],
        "expected MANUALLY_SELECTED_PLAYBACK_OF_A_DIFF_ITEM (5), got {reasons:?}"
    );

    let _ = std::fs::remove_file(wav1);
    let _ = std::fs::remove_file(wav2);
}

#[tokio::test]
async fn report_video_ended_respects_repeat_one() {
    let wav1 = make_wav_file("f032_v1");
    let store = Arc::new(InMemoryCredentialStore::new());
    let http = reqwest::Client::new();
    let reflector = Reflector::with_domain_bases(http.clone(), Vec::new());
    let sk = Arc::new(StoreKit::with_dependencies(
        "dev-tok",
        store,
        reflector,
        http,
        StoreKitEndpoints::default(),
    ));
    let instance = MusicKitInstance::new(MusicKitConfig::default(), sk);
    let client = Arc::new(AmpClient::with_base_url("http://127.0.0.1:1").unwrap());
    let backend = Arc::new(NativeHlsBackend::default());
    let activity = PlayActivityClient::new(reqwest::Client::new(), "http://127.0.0.1:1/play");
    let ctrl = MusicKitController::new(instance, client, backend, activity);

    let t1 = sample_track("1", &wav1.to_string_lossy());
    ctrl.play_tracks(vec![t1], 0, false, None).await.unwrap();
    ctrl.cycle_repeat().await;
    ctrl.cycle_repeat().await;
    assert_eq!(ctrl.snapshot().await.repeat_mode, 1);

    ctrl.report_video_ended().await;
    let snap = ctrl.snapshot().await;
    assert_eq!(
        snap.playback_state,
        PlaybackStates::Playing as i32,
        "RepeatOne video end must replay instead of stopping"
    );

    let _ = std::fs::remove_file(wav1);
}

#[tokio::test]
async fn seek_ms_emits_scrub_begin_and_updates_start_position() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let events = Arc::new(Mutex::new(Vec::<(u64, Option<u64>, Option<u64>)>::new()));
    let ev_clone = events.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let ev_clone = ev_clone.clone();
            tokio::spawn(async move {
                let mut raw = Vec::new();
                let mut tmp = [0u8; 4096];
                while let Ok(n) = sock.read(&mut tmp).await {
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&tmp[..n]);
                    let text = String::from_utf8_lossy(&raw);
                    if let Some((hdr, body)) = text.split_once("\r\n\r\n") {
                        let cl = hdr
                            .lines()
                            .find_map(|l| {
                                l.split_once(':')
                                    .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                                    .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if body.len() >= cl {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(body)
                                && let Some(et) =
                                    v.pointer("/data/0/event-type").and_then(|x| x.as_u64())
                            {
                                let er = v
                                    .pointer("/data/0/end-reason-type")
                                    .and_then(|x| x.as_u64());
                                let sp = v
                                    .pointer("/data/0/start-position-in-milliseconds")
                                    .and_then(|x| x.as_u64());
                                ev_clone.lock().unwrap().push((et, er, sp));
                            }
                            break;
                        }
                    }
                }
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}",
                    )
                    .await;
            });
        }
    });

    let wav1 = make_wav_file("f031_t1");
    let store = Arc::new(InMemoryCredentialStore::new());
    let http = reqwest::Client::new();
    let reflector = Reflector::with_domain_bases(http.clone(), Vec::new());
    let endpoints = StoreKitEndpoints {
        api_base: format!("http://{addr}"),
        itunes_buy_base: format!("http://{addr}"),
        play_base: format!("http://{addr}"),
    };
    let sk = Arc::new(StoreKit::with_dependencies(
        "dev-tok", store, reflector, http, endpoints,
    ));
    sk.apply_credentials("user-tok", Some(false), None, Some("us"))
        .await
        .unwrap();

    let instance = MusicKitInstance::new(
        MusicKitConfig {
            developer_token: "dev-tok".into(),
            ..Default::default()
        },
        sk,
    );
    let client = Arc::new(AmpClient::with_base_url(format!("http://{addr}")).unwrap());
    client.set_developer_token(Some("dev-tok".into())).await;
    let backend = Arc::new(NativeHlsBackend::default());
    let activity = PlayActivityClient::new(reqwest::Client::new(), format!("http://{addr}/play"));

    let ctrl = MusicKitController::new(instance, client, backend, activity);
    let t1 = sample_track("1", &wav1.to_string_lossy());
    ctrl.play_tracks(vec![t1], 0, false, None).await.unwrap();
    ctrl.seek_ms(250).await.unwrap();
    ctrl.pause().await.unwrap();

    for _ in 0..30 {
        if events.lock().unwrap().len() >= 4 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let evs = events.lock().unwrap().clone();
    assert!(
        evs.iter().any(|&(et, er, _)| et == 0 && er == Some(12)),
        "expected ScrubBegin (12) PlayEnd event on seek, got {evs:?}"
    );
    assert!(
        evs.iter()
            .any(|&(et, er, sp)| et == 0 && er == Some(3) && sp == Some(250)),
        "expected Paused (3) PlayEnd with start_position=250 after seek, got {evs:?}"
    );

    let _ = std::fs::remove_file(wav1);
}

#[tokio::test]
async fn context_title_propagates_to_snapshot_and_persisted_state() {
    let make_ctrl = || {
        let store = Arc::new(InMemoryCredentialStore::new());
        let http = reqwest::Client::new();
        let reflector = Reflector::with_domain_bases(http.clone(), Vec::new());
        let sk = Arc::new(StoreKit::with_dependencies(
            "dev-tok",
            store,
            reflector,
            http,
            StoreKitEndpoints::default(),
        ));
        let instance = MusicKitInstance::new(MusicKitConfig::default(), sk);
        let client = Arc::new(AmpClient::with_base_url("http://127.0.0.1:1").unwrap());
        let backend = Arc::new(CountingBackend::new());
        let activity = PlayActivityClient::new(reqwest::Client::new(), "http://127.0.0.1:1/play");
        MusicKitController::new(instance, client, backend, activity)
    };

    let ctrl = make_ctrl();
    let tracks = vec![
        sample_track("101", ""),
        sample_track("102", ""),
        sample_track("103", ""),
    ];

    let _ = ctrl
        .play_tracks_with_context(
            tracks,
            0,
            false,
            Some("p.nahjong".to_string()),
            Some("  Nahjong  ".to_string()),
        )
        .await;

    let snap = ctrl.snapshot().await;
    assert_eq!(snap.queue_context_title, "Nahjong");

    let persisted = ctrl.export_persisted_state().await;
    assert_eq!(persisted.context_title.as_deref(), Some("Nahjong"));

    let restored_ctrl = make_ctrl();
    restored_ctrl.restore_persisted_state(persisted).await;
    let restored_snap = restored_ctrl.snapshot().await;
    assert_eq!(restored_snap.queue_context_title, "Nahjong");
}
