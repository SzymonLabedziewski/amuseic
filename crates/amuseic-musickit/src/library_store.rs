use amuseic_core::library_search::{LibraryQuery, lockup_search_text, track_search_text};
use amuseic_core::models::{LockupItem, PageData, ShelfSection, TrackItem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const LIBRARY_STORE_VERSION: u32 = 2;
pub const DETAIL_STORE_VERSION: u32 = 3;
pub const FULL_RECONCILE_TTL_SECS: u64 = 24 * 3600;
pub const RECENTLY_ADDED_PROBE_LIMIT: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryCollection {
    Playlists,
    MadeForYou,
    RecentlyAdded,
    Albums,
    Artists,
    Songs,
    MusicVideos,
}

impl LibraryCollection {
    pub const ALL: [LibraryCollection; 7] = [
        LibraryCollection::Playlists,
        LibraryCollection::MadeForYou,
        LibraryCollection::RecentlyAdded,
        LibraryCollection::Albums,
        LibraryCollection::Artists,
        LibraryCollection::Songs,
        LibraryCollection::MusicVideos,
    ];

    pub fn stage_key(self) -> &'static str {
        match self {
            Self::Playlists => "playlists",
            Self::MadeForYou => "made_for_you",
            Self::RecentlyAdded => "recently_added",
            Self::Albums => "albums",
            Self::Artists => "artists",
            Self::Songs => "songs",
            Self::MusicVideos => "music_videos",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryDetailKind {
    Album,
    Artist,
    Playlist,
    PlaylistFolder,
}

impl LibraryDetailKind {
    pub fn file_prefix(self) -> &'static str {
        match self {
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Playlist => "playlist",
            Self::PlaylistFolder => "folder",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibrarySyncMeta {
    pub version: u32,
    pub lang: String,
    pub last_full_sync_unix: u64,
    pub last_probe_unix: u64,
    pub songs_total: Option<u64>,
    pub albums_total: Option<u64>,
    pub artists_total: Option<u64>,
    pub music_videos_total: Option<u64>,
    pub recent_top_ids: Vec<String>,
    pub playlist_fingerprints: Vec<(String, String)>,
    #[serde(default)]
    pub daap_revision: Option<u32>,
    #[serde(default)]
    pub daap_item_id_map: HashMap<u32, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryProbeSnapshot {
    pub songs_total: Option<u64>,
    pub albums_total: Option<u64>,
    pub artists_total: Option<u64>,
    pub music_videos_total: Option<u64>,
    pub recent_top_ids: Vec<String>,
    pub playlist_fingerprints: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibrarySyncProgress {
    pub active: bool,
    pub stage: String,
    pub progress: f64,
    pub completed_steps: u32,
    pub total_steps: u32,
    pub last_sync_unix: u64,
    pub error: String,
}

impl Default for LibrarySyncProgress {
    fn default() -> Self {
        Self {
            active: false,
            stage: "idle".into(),
            progress: 0.0,
            completed_steps: 0,
            total_steps: 0,
            last_sync_unix: 0,
            error: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SongsFile {
    version: u32,
    saved_at_unix: u64,
    tracks: Vec<TrackItem>,
}

#[derive(Serialize)]
struct SongsFileRef<'a> {
    version: u32,
    saved_at_unix: u64,
    tracks: &'a [TrackItem],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LockupsFile {
    version: u32,
    saved_at_unix: u64,
    items: Vec<LockupItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MusicVideosFile {
    version: u32,
    saved_at_unix: u64,
    items: Vec<LockupItem>,
    tracks: Vec<TrackItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DetailPageFile {
    version: u32,
    saved_at_unix: u64,
    lang: String,
    page: PageData,
}

#[derive(Debug, Default)]
struct LibraryStoreInner {
    loaded_from_disk: bool,
    meta: LibrarySyncMeta,
    songs: Option<Arc<Vec<TrackItem>>>,
    albums: Option<Vec<LockupItem>>,
    artists: Option<Vec<LockupItem>>,
    playlists: Option<Vec<LockupItem>>,
    made_for_you: Option<Vec<LockupItem>>,
    recently_added: Option<Vec<LockupItem>>,
    music_videos: Option<(Vec<LockupItem>, Vec<TrackItem>)>,
    details: HashMap<(LibraryDetailKind, String), (String, PageData)>,
    progress: LibrarySyncProgress,
}

pub struct LibraryStore {
    root_dir: Option<PathBuf>,
    inner: RwLock<LibraryStoreInner>,
}

impl LibraryStore {
    pub fn new(base_app_support_dir: Option<PathBuf>) -> Self {
        Self {
            root_dir: base_app_support_dir.map(|d| d.join("library-cache")),
            inner: RwLock::new(LibraryStoreInner::default()),
        }
    }

    pub fn cache_dir(&self) -> Option<&Path> {
        self.root_dir.as_deref()
    }

    pub fn load_from_disk_if_needed(&self) -> bool {
        {
            let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
            if guard.loaded_from_disk {
                return guard.songs.is_some()
                    || guard.albums.is_some()
                    || guard.artists.is_some()
                    || guard.playlists.is_some()
                    || guard.made_for_you.is_some()
                    || guard.recently_added.is_some()
                    || guard.music_videos.is_some();
            }
        }

        let Some(dir) = self.root_dir.as_deref() else {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.loaded_from_disk = true;
            return false;
        };

        let meta = read_json::<LibrarySyncMeta>(&dir.join("sync_meta.json"))
            .filter(|m| m.version == LIBRARY_STORE_VERSION)
            .unwrap_or_default();
        let songs = read_json::<SongsFile>(&dir.join("songs.json"))
            .filter(|f| f.version == LIBRARY_STORE_VERSION)
            .map(|f| Arc::new(f.tracks));
        let albums = read_json::<LockupsFile>(&dir.join("albums.json"))
            .filter(|f| f.version == LIBRARY_STORE_VERSION)
            .map(|f| f.items);
        let artists = read_json::<LockupsFile>(&dir.join("artists.json"))
            .filter(|f| f.version == LIBRARY_STORE_VERSION)
            .map(|f| f.items);
        let playlists = read_json::<LockupsFile>(&dir.join("playlists.json"))
            .filter(|f| f.version == LIBRARY_STORE_VERSION)
            .map(|f| f.items);
        let made_for_you = read_json::<LockupsFile>(&dir.join("made_for_you.json"))
            .filter(|f| f.version == LIBRARY_STORE_VERSION)
            .map(|f| f.items);
        let recently_added = read_json::<LockupsFile>(&dir.join("recently_added.json"))
            .filter(|f| f.version == LIBRARY_STORE_VERSION)
            .map(|f| f.items);
        let music_videos = read_json::<MusicVideosFile>(&dir.join("music_videos.json"))
            .filter(|f| f.version == LIBRARY_STORE_VERSION)
            .map(|f| (f.items, f.tracks));

        let has_any = songs.is_some()
            || albums.is_some()
            || artists.is_some()
            || playlists.is_some()
            || made_for_you.is_some()
            || recently_added.is_some()
            || music_videos.is_some();

        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        guard.loaded_from_disk = true;
        guard.progress.last_sync_unix = meta.last_full_sync_unix.max(meta.last_probe_unix);
        guard.meta = meta;
        guard.songs = songs;
        guard.albums = albums;
        guard.artists = artists;
        guard.playlists = playlists;
        guard.made_for_you = made_for_you;
        guard.recently_added = recently_added;
        guard.music_videos = music_videos;
        has_any
    }

    pub fn progress(&self) -> LibrarySyncProgress {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .progress
            .clone()
    }

    /// Top ids of the saved Recently Added list, the baseline an add is detected against.
    pub fn recent_top_ids(&self) -> Vec<String> {
        self.load_from_disk_if_needed();
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .recently_added
            .iter()
            .flatten()
            .take(RECENTLY_ADDED_PROBE_LIMIT)
            .map(|item| item.id.clone())
            .collect()
    }

    pub fn set_progress(&self, progress: LibrarySyncProgress) {
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        guard.progress = progress;
    }

    pub fn collections_needing_sync(
        &self,
        probe: &LibraryProbeSnapshot,
        lang: &str,
        now_unix: u64,
        force_full: bool,
    ) -> Vec<LibraryCollection> {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        if force_full
            || guard.meta.version != LIBRARY_STORE_VERSION
            || guard.meta.lang != lang
            || guard.meta.last_full_sync_unix == 0
            || now_unix.saturating_sub(guard.meta.last_full_sync_unix) >= FULL_RECONCILE_TTL_SECS
        {
            return LibraryCollection::ALL.to_vec();
        }

        let mut needed = [false; 7];
        let mut mark = |c: LibraryCollection| {
            let idx = match c {
                LibraryCollection::Playlists => 0,
                LibraryCollection::MadeForYou => 1,
                LibraryCollection::RecentlyAdded => 2,
                LibraryCollection::Albums => 3,
                LibraryCollection::Artists => 4,
                LibraryCollection::Songs => 5,
                LibraryCollection::MusicVideos => 6,
            };
            needed[idx] = true;
        };

        if guard.playlists.is_none() {
            mark(LibraryCollection::Playlists);
        }
        if guard.made_for_you.is_none() {
            mark(LibraryCollection::MadeForYou);
        }
        if guard.recently_added.is_none() {
            mark(LibraryCollection::RecentlyAdded);
        }
        if guard.albums.is_none() {
            mark(LibraryCollection::Albums);
        }
        if guard.artists.is_none() {
            mark(LibraryCollection::Artists);
        }
        if guard.songs.is_none() {
            mark(LibraryCollection::Songs);
        }
        if guard.music_videos.is_none() {
            mark(LibraryCollection::MusicVideos);
        }

        if probe.playlist_fingerprints != guard.meta.playlist_fingerprints {
            mark(LibraryCollection::Playlists);
            mark(LibraryCollection::MadeForYou);
        }

        // Top recently-added catches simultaneous delete+add swaps where meta.total stays unchanged.
        if probe.recent_top_ids != guard.meta.recent_top_ids {
            mark(LibraryCollection::RecentlyAdded);
            mark(LibraryCollection::Albums);
            mark(LibraryCollection::Artists);
            mark(LibraryCollection::Songs);
        }

        if probe.songs_total.is_some() && probe.songs_total != guard.meta.songs_total {
            mark(LibraryCollection::Songs);
            mark(LibraryCollection::RecentlyAdded);
        }
        if probe.albums_total.is_some() && probe.albums_total != guard.meta.albums_total {
            mark(LibraryCollection::Albums);
            mark(LibraryCollection::RecentlyAdded);
        }
        if probe.artists_total.is_some() && probe.artists_total != guard.meta.artists_total {
            mark(LibraryCollection::Artists);
        }
        if probe.music_videos_total.is_some()
            && probe.music_videos_total != guard.meta.music_videos_total
        {
            mark(LibraryCollection::MusicVideos);
        }

        LibraryCollection::ALL
            .into_iter()
            .enumerate()
            .filter_map(|(i, c)| needed[i].then_some(c))
            .collect()
    }

    pub fn record_probe_commit(
        &self,
        probe: &LibraryProbeSnapshot,
        lang: &str,
        now_unix: u64,
        full_sync_completed: bool,
    ) {
        let meta = {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.meta.version = LIBRARY_STORE_VERSION;
            guard.meta.lang = lang.to_owned();
            guard.meta.last_probe_unix = now_unix;
            if full_sync_completed || guard.meta.last_full_sync_unix == 0 {
                guard.meta.last_full_sync_unix = now_unix;
            }
            if probe.songs_total.is_some() {
                guard.meta.songs_total = probe.songs_total;
            }
            if probe.albums_total.is_some() {
                guard.meta.albums_total = probe.albums_total;
            }
            if probe.artists_total.is_some() {
                guard.meta.artists_total = probe.artists_total;
            }
            if probe.music_videos_total.is_some() {
                guard.meta.music_videos_total = probe.music_videos_total;
            }
            guard.meta.recent_top_ids = probe.recent_top_ids.clone();
            guard.meta.playlist_fingerprints = probe.playlist_fingerprints.clone();
            guard.meta.clone()
        };

        if let Some(dir) = self.root_dir.as_deref() {
            let _ = write_json_atomic(&dir.join("sync_meta.json"), &meta);
        }
    }

    pub fn daap_revision(&self) -> Option<u32> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .meta
            .daap_revision
    }

    /// Returns true if the cached songs list contains legacy synthetic `daap.*` IDs
    /// that AMP API endpoints reject and must be re-synced from AMP.
    pub fn songs_have_synthetic_daap_ids(&self) -> bool {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .songs
            .as_ref()
            .is_some_and(|songs| songs.iter().any(|t| t.id.starts_with("daap.")))
    }

    pub fn has_all_cached_collections(&self, lang: &str) -> bool {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        guard.meta.version == LIBRARY_STORE_VERSION
            && guard.meta.lang == lang
            && guard.playlists.is_some()
            && guard.made_for_you.is_some()
            && guard.recently_added.is_some()
            && guard.albums.is_some()
            && guard.artists.is_some()
            && guard.songs.is_some()
            && guard.music_videos.is_some()
    }

    pub fn missing_collections(&self) -> Vec<LibraryCollection> {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        if guard.playlists.is_none() {
            out.push(LibraryCollection::Playlists);
        }
        if guard.made_for_you.is_none() {
            out.push(LibraryCollection::MadeForYou);
        }
        if guard.recently_added.is_none() {
            out.push(LibraryCollection::RecentlyAdded);
        }
        if guard.albums.is_none() {
            out.push(LibraryCollection::Albums);
        }
        if guard.artists.is_none() {
            out.push(LibraryCollection::Artists);
        }
        if guard.songs.is_none() {
            out.push(LibraryCollection::Songs);
        }
        if guard.music_videos.is_none() {
            out.push(LibraryCollection::MusicVideos);
        }
        out
    }

    pub fn record_daap_commit(
        &self,
        daap_revision: u32,
        id_map: Option<HashMap<u32, String>>,
        lang: &str,
        now_unix: u64,
        full_sync_completed: bool,
    ) {
        let meta = {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.meta.version = LIBRARY_STORE_VERSION;
            guard.meta.lang = lang.to_owned();
            guard.meta.last_probe_unix = now_unix;
            if full_sync_completed || guard.meta.last_full_sync_unix == 0 {
                guard.meta.last_full_sync_unix = now_unix;
            }
            guard.meta.daap_revision = Some(daap_revision);
            if let Some(map) = id_map {
                guard.meta.daap_item_id_map = map;
            }
            if let Some(songs) = guard.songs.as_ref() {
                guard.meta.songs_total = Some(songs.len() as u64);
            }
            if let Some(albums) = guard.albums.as_ref() {
                guard.meta.albums_total = Some(albums.len() as u64);
            }
            if let Some(artists) = guard.artists.as_ref() {
                guard.meta.artists_total = Some(artists.len() as u64);
            }
            if let Some(mvs) = guard.music_videos.as_ref() {
                guard.meta.music_videos_total = Some(mvs.1.len() as u64);
            }
            guard.meta.clone()
        };

        if let Some(dir) = self.root_dir.as_deref() {
            let _ = write_json_atomic(&dir.join("sync_meta.json"), &meta);
        }
    }

    pub fn apply_daap_songs_sync(
        &self,
        incoming: Vec<(u32, TrackItem)>,
        deleted_daap_ids: &[u32],
        is_full_snapshot: bool,
    ) -> (Arc<Vec<TrackItem>>, HashMap<u32, String>) {
        let (existing_songs, existing_albums, mut id_map) = {
            let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
            (
                guard.songs.as_ref().map(|s| s.as_ref().clone()).unwrap_or_default(),
                guard.albums.clone().unwrap_or_default(),
                guard.meta.daap_item_id_map.clone(),
            )
        };

        let mut prev_by_id: HashMap<String, &TrackItem> = HashMap::new();
        let mut prev_by_cat: HashMap<String, &TrackItem> = HashMap::new();
        for t in &existing_songs {
            if !t.id.is_empty() {
                prev_by_id.insert(t.id.clone(), t);
            }
            if !t.catalog_id.is_empty() {
                prev_by_cat.insert(t.catalog_id.clone(), t);
            }
        }

        let mut album_art_by_id: HashMap<String, String> = HashMap::new();
        let mut album_art_by_title: HashMap<String, String> = HashMap::new();
        for a in &existing_albums {
            if !a.artwork_url.is_empty() {
                if !a.id.is_empty() {
                    album_art_by_id.insert(a.id.clone(), a.artwork_url.clone());
                }
                let key = a.title.trim().to_ascii_lowercase();
                if !key.is_empty() {
                    album_art_by_title.entry(key).or_insert_with(|| a.artwork_url.clone());
                }
            }
        }

        let enrich = |mut track: TrackItem| -> TrackItem {
            let prev = prev_by_id
                .get(&track.id)
                .copied()
                .or_else(|| {
                    (!track.catalog_id.is_empty())
                        .then(|| prev_by_cat.get(&track.catalog_id).copied())
                        .flatten()
                });
            if let Some(p) = prev {
                if track.artwork_url.is_empty() && !p.artwork_url.is_empty() {
                    track.artwork_url = p.artwork_url.clone();
                }
                if track.artwork_colors.is_empty() && !p.artwork_colors.is_empty() {
                    track.artwork_colors = p.artwork_colors.clone();
                }
                if track.artist_id.is_empty() && !p.artist_id.is_empty() {
                    track.artist_id = p.artist_id.clone();
                }
                if track.artists.is_empty() && !p.artists.is_empty() {
                    track.artists = p.artists.clone();
                }
                if track.album_id.is_empty() && !p.album_id.is_empty() {
                    track.album_id = p.album_id.clone();
                }
                if track.preview_url.is_empty() && !p.preview_url.is_empty() {
                    track.preview_url = p.preview_url.clone();
                }
                if track.share_url.is_empty() && !p.share_url.is_empty() {
                    track.share_url = p.share_url.clone();
                }
            }
            if track.artwork_url.is_empty() {
                if !track.album_id.is_empty()
                    && let Some(url) = album_art_by_id.get(&track.album_id)
                {
                    track.artwork_url = url.clone();
                } else {
                    let key = track.album_name.trim().to_ascii_lowercase();
                    if let Some(url) = album_art_by_title.get(&key) {
                        track.artwork_url = url.clone();
                    }
                }
            }
            track
        };

        let merged: Vec<TrackItem> = if is_full_snapshot {
            id_map.clear();
            let mut out = Vec::with_capacity(incoming.len());
            for (daap_id, track) in incoming {
                let track = enrich(track);
                if daap_id > 0 && !track.id.is_empty() {
                    id_map.insert(daap_id, track.id.clone());
                }
                out.push(track);
            }
            out
        } else {
            let mut deleted_track_ids = std::collections::HashSet::new();
            for daap_id in deleted_daap_ids {
                if let Some(tid) = id_map.remove(daap_id) {
                    deleted_track_ids.insert(tid);
                }
                deleted_track_ids.insert(format!("daap.{daap_id}"));
            }
            let mut out: Vec<TrackItem> = existing_songs
                .iter()
                .filter(|t| !deleted_track_ids.contains(&t.id))
                .cloned()
                .collect();
            let mut pos_by_id: HashMap<String, usize> = out
                .iter()
                .enumerate()
                .map(|(i, t)| (t.id.clone(), i))
                .collect();
            for (daap_id, track) in incoming {
                let track = enrich(track);
                if daap_id > 0 && !track.id.is_empty() {
                    id_map.insert(daap_id, track.id.clone());
                }
                if let Some(&idx) = pos_by_id.get(&track.id) {
                    out[idx] = track;
                } else {
                    pos_by_id.insert(track.id.clone(), out.len());
                    out.push(track);
                }
            }
            out
        };

        let shared = Arc::new(merged);
        self.save_songs_shared(Arc::clone(&shared));
        (shared, id_map)
    }

    pub fn save_songs_shared(&self, tracks: Arc<Vec<TrackItem>>) {
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.songs = Some(Arc::clone(&tracks));
        }
        if let Some(dir) = self.root_dir.as_deref() {
            let file = SongsFileRef {
                version: LIBRARY_STORE_VERSION,
                saved_at_unix: now_unix_secs(),
                tracks: &tracks,
            };
            let _ = write_json_atomic(&dir.join("songs.json"), &file);
        }
    }

    pub fn save_albums(&self, mut items: Vec<LockupItem>) {
        self.fill_album_items_from_songs(&mut items);
        let file = LockupsFile {
            version: LIBRARY_STORE_VERSION,
            saved_at_unix: now_unix_secs(),
            items: items.clone(),
        };
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.albums = Some(items);
        }
        if let Some(dir) = self.root_dir.as_deref() {
            let _ = write_json_atomic(&dir.join("albums.json"), &file);
        }
    }

    fn fill_album_items_from_songs(&self, items: &mut [LockupItem]) {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        if let Some(songs) = guard.songs.as_deref() {
            fill_album_metadata_from_songs(items, songs);
        }
    }

    pub fn save_artists(&self, items: Vec<LockupItem>) {
        let file = LockupsFile {
            version: LIBRARY_STORE_VERSION,
            saved_at_unix: now_unix_secs(),
            items: items.clone(),
        };
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.artists = Some(items);
        }
        if let Some(dir) = self.root_dir.as_deref() {
            let _ = write_json_atomic(&dir.join("artists.json"), &file);
        }
    }

    pub fn save_playlists(&self, items: Vec<LockupItem>) {
        let file = LockupsFile {
            version: LIBRARY_STORE_VERSION,
            saved_at_unix: now_unix_secs(),
            items: items.clone(),
        };
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.playlists = Some(items);
        }
        if let Some(dir) = self.root_dir.as_deref() {
            let _ = write_json_atomic(&dir.join("playlists.json"), &file);
        }
    }

    pub fn save_made_for_you(&self, items: Vec<LockupItem>) {
        let file = LockupsFile {
            version: LIBRARY_STORE_VERSION,
            saved_at_unix: now_unix_secs(),
            items: items.clone(),
        };
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.made_for_you = Some(items);
        }
        if let Some(dir) = self.root_dir.as_deref() {
            let _ = write_json_atomic(&dir.join("made_for_you.json"), &file);
        }
    }

    pub fn save_recently_added(&self, mut items: Vec<LockupItem>) {
        self.fill_album_items_from_songs(&mut items);
        let file = LockupsFile {
            version: LIBRARY_STORE_VERSION,
            saved_at_unix: now_unix_secs(),
            items: items.clone(),
        };
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.recently_added = Some(items);
        }
        if let Some(dir) = self.root_dir.as_deref() {
            let _ = write_json_atomic(&dir.join("recently_added.json"), &file);
        }
    }

    pub fn save_music_videos(&self, items: Vec<LockupItem>, tracks: Vec<TrackItem>) {
        let file = MusicVideosFile {
            version: LIBRARY_STORE_VERSION,
            saved_at_unix: now_unix_secs(),
            items: items.clone(),
            tracks: tracks.clone(),
        };
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.music_videos = Some((items, tracks));
        }
        if let Some(dir) = self.root_dir.as_deref() {
            let _ = write_json_atomic(&dir.join("music_videos.json"), &file);
        }
    }

    pub fn songs_all(&self) -> Option<Arc<Vec<TrackItem>>> {
        self.load_from_disk_if_needed();
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .songs
            .clone()
    }

    pub fn songs_window(&self, offset: usize, limit: usize) -> Option<(Vec<TrackItem>, usize)> {
        self.load_from_disk_if_needed();
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let songs = guard.songs.as_ref()?;
        if offset >= songs.len() {
            return Some((Vec::new(), 0));
        }
        let end = (offset + limit).min(songs.len());
        let slice = songs[offset..end].to_vec();
        let count = slice.len();
        Some((slice, count))
    }

    pub fn playlists_items(&self) -> Option<Vec<LockupItem>> {
        self.load_from_disk_if_needed();
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .playlists
            .clone()
    }

    pub fn recently_added_page(&self) -> Option<PageData> {
        self.load_from_disk_if_needed();
        let mut items = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .recently_added
            .clone()?;
        self.fill_album_items_from_songs(&mut items);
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
        Some(PageData {
            title: "Recently Added".into(),
            shelves,
            ..Default::default()
        })
    }

    pub fn albums_page(&self) -> Option<PageData> {
        self.load_from_disk_if_needed();
        let mut items = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .albums
            .clone()?;
        self.fill_album_items_from_songs(&mut items);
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
        Some(PageData {
            title: "Albums".into(),
            shelves,
            ..Default::default()
        })
    }

    pub fn artists_page(&self) -> Option<PageData> {
        self.load_from_disk_if_needed();
        let items = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .artists
            .clone()?;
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
        Some(PageData {
            title: "Artists".into(),
            shelves,
            ..Default::default()
        })
    }

    pub fn playlists_page(&self) -> Option<PageData> {
        self.load_from_disk_if_needed();
        let items = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .playlists
            .clone()?;
        let shelves = if items.is_empty() {
            Vec::new()
        } else {
            vec![ShelfSection {
                id: "library-folder-p.playlistsroot".into(),
                title: "All Playlists".into(),
                kind: "lockup".into(),
                items,
                tracks: Vec::new(),
                ..Default::default()
            }]
        };
        Some(PageData {
            title: "All Playlists".into(),
            shelves,
            ..Default::default()
        })
    }

    pub fn made_for_you_page(&self) -> Option<PageData> {
        self.load_from_disk_if_needed();
        let items = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .made_for_you
            .clone()?;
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
        Some(PageData {
            title: "Made for You".into(),
            shelves,
            ..Default::default()
        })
    }

    pub fn music_videos_page(&self) -> Option<PageData> {
        self.load_from_disk_if_needed();
        let (items, tracks) = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .music_videos
            .clone()?;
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
        Some(PageData {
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

    pub fn get_detail(&self, kind: LibraryDetailKind, id: &str, lang: &str) -> Option<PageData> {
        if id.is_empty() {
            return None;
        }
        {
            let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
            if let Some((cached_lang, page)) = guard.details.get(&(kind, id.to_owned()))
                && cached_lang == lang
            {
                return Some(page.clone());
            }
        }
        let path = self.detail_file_path(kind, id)?;
        let file = read_json::<DetailPageFile>(&path)
            .filter(|f| f.version == DETAIL_STORE_VERSION && f.lang == lang)?;
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        guard
            .details
            .insert((kind, id.to_owned()), (file.lang, file.page.clone()));
        Some(file.page)
    }

    pub fn save_detail(&self, kind: LibraryDetailKind, id: &str, lang: &str, page: PageData) {
        if id.is_empty() {
            return;
        }
        let file = DetailPageFile {
            version: DETAIL_STORE_VERSION,
            saved_at_unix: now_unix_secs(),
            lang: lang.to_owned(),
            page: page.clone(),
        };
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard
                .details
                .insert((kind, id.to_owned()), (lang.to_owned(), page));
        }
        if let Some(path) = self.detail_file_path(kind, id) {
            let _ = write_json_atomic(&path, &file);
        }
    }

    pub fn invalidate_detail(&self, kind: LibraryDetailKind, id: &str) {
        if id.is_empty() {
            return;
        }
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.details.remove(&(kind, id.to_owned()));
        }
        if let Some(path) = self.detail_file_path(kind, id) {
            let _ = std::fs::remove_file(path);
        }
    }

    pub fn invalidate_details_of_kind(&self, kind: LibraryDetailKind) {
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            guard.details.retain(|(k, _), _| *k != kind);
        }
        let Some(details_dir) = self.root_dir.as_deref().map(|d| d.join("details")) else {
            return;
        };
        let prefix = format!("{}_", kind.file_prefix());
        if let Ok(entries) = std::fs::read_dir(&details_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && name.starts_with(&prefix)
                {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }

    /// Called after a library sync with the collections that refetched successfully,
    /// so one failed collection doesn't leave the others' detail pages stale.
    pub fn invalidate_details_after_sync(
        &self,
        synced: &[LibraryCollection],
        playlist_fingerprints: &[(String, String)],
        force_full: bool,
    ) {
        if synced.contains(&LibraryCollection::Albums) {
            self.invalidate_details_of_kind(LibraryDetailKind::Album);
        }
        if synced.contains(&LibraryCollection::Artists) {
            self.invalidate_details_of_kind(LibraryDetailKind::Artist);
        }
        if synced.contains(&LibraryCollection::Playlists) {
            self.invalidate_details_of_kind(LibraryDetailKind::PlaylistFolder);
            if force_full {
                self.invalidate_details_of_kind(LibraryDetailKind::Playlist);
            }
        }
        self.invalidate_changed_playlist_details(playlist_fingerprints);
    }

    pub fn invalidate_changed_playlist_details(
        &self,
        new_fingerprints: &[(String, String)],
    ) -> Vec<String> {
        let old_map: HashMap<String, String> = {
            let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
            guard.meta.playlist_fingerprints.iter().cloned().collect()
        };
        let new_map: HashMap<&str, &str> = new_fingerprints
            .iter()
            .map(|(id, ts)| (id.as_str(), ts.as_str()))
            .collect();

        let mut changed = Vec::new();
        for (id, old_ts) in &old_map {
            match new_map.get(id.as_str()) {
                Some(new_ts) if *new_ts == old_ts.as_str() => {}
                _ => changed.push(id.clone()),
            }
        }
        for (id, _) in new_fingerprints {
            if !old_map.contains_key(id) {
                changed.push(id.clone());
            }
        }
        for id in &changed {
            self.invalidate_detail(LibraryDetailKind::Playlist, id);
        }
        changed
    }

    pub fn search_local(&self, term: &str) -> Option<PageData> {
        self.load_from_disk_if_needed();
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let has_any = guard.songs.is_some()
            || guard.albums.is_some()
            || guard.artists.is_some()
            || guard.playlists.is_some()
            || guard.music_videos.is_some();
        if !has_any {
            return None;
        }

        let mut query = LibraryQuery::new(term);
        let mut shelves = Vec::new();

        if !query.is_empty() {
            if let Some(songs) = guard.songs.as_ref() {
                let tracks = query.rank(songs, track_search_text);
                if !tracks.is_empty() {
                    shelves.push(ShelfSection {
                        id: "library-search-songs".into(),
                        title: "Songs".into(),
                        kind: "song_grid".into(),
                        items: Vec::new(),
                        tracks,
                        ..Default::default()
                    });
                }
            }

            if let Some(albums) = guard.albums.as_ref() {
                let items = query.rank(albums, lockup_search_text);
                if !items.is_empty() {
                    shelves.push(ShelfSection {
                        id: "library-search-library-albums".into(),
                        title: "Albums".into(),
                        kind: "lockup".into(),
                        items,
                        tracks: Vec::new(),
                        ..Default::default()
                    });
                }
            }

            if let Some(artists) = guard.artists.as_ref() {
                let items = query.rank(artists, lockup_search_text);
                if !items.is_empty() {
                    shelves.push(ShelfSection {
                        id: "library-search-library-artists".into(),
                        title: "Artists".into(),
                        kind: "lockup".into(),
                        items,
                        tracks: Vec::new(),
                        ..Default::default()
                    });
                }
            }

            if let Some((videos, _)) = guard.music_videos.as_ref() {
                let items: Vec<LockupItem> = query
                    .rank(videos, lockup_search_text)
                    .into_iter()
                    .map(|mut l| {
                        l.aspect_ratio = "wide".into();
                        l
                    })
                    .collect();
                if !items.is_empty() {
                    shelves.push(ShelfSection {
                        id: "library-search-library-music-videos".into(),
                        title: "Music Videos".into(),
                        kind: "lockup".into(),
                        items,
                        tracks: Vec::new(),
                        ..Default::default()
                    });
                }
            }

            if let Some(playlists) = guard.playlists.as_ref() {
                let items = query.rank(playlists, lockup_search_text);
                if !items.is_empty() {
                    shelves.push(ShelfSection {
                        id: "library-search-library-playlists".into(),
                        title: "Playlists".into(),
                        kind: "lockup".into(),
                        items,
                        tracks: Vec::new(),
                        ..Default::default()
                    });
                }
            }
        }

        Some(PageData {
            title: format!("Results for “{term}”"),
            subtitle: "Your Library".into(),
            shelves,
            ..Default::default()
        })
    }

    pub fn remove_item_locally(&self, id: &str) {
        if id.is_empty() {
            return;
        }
        let mut songs_to_write = None;
        let mut albums_to_write = None;
        let mut playlists_to_write = None;
        let mut made_for_you_to_write = None;
        let mut recent_to_write = None;
        let mut videos_to_write = None;
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            if let Some(songs) = guard.songs.as_mut() {
                let songs = Arc::make_mut(songs);
                let before = songs.len();
                songs.retain(|t| t.id != id && t.catalog_id != id && t.album_id != id);
                if songs.len() != before {
                    songs_to_write = Some(songs.clone());
                }
            }
            if let Some(albums) = guard.albums.as_mut() {
                let before = albums.len();
                albums.retain(|a| a.id != id && a.catalog_id != id);
                if albums.len() != before {
                    albums_to_write = Some(albums.clone());
                }
            }
            if let Some(playlists) = guard.playlists.as_mut() {
                let before = playlists.len();
                playlists.retain(|p| p.id != id && p.catalog_id != id);
                if playlists.len() != before {
                    playlists_to_write = Some(playlists.clone());
                }
            }
            if let Some(mfy) = guard.made_for_you.as_mut() {
                let before = mfy.len();
                mfy.retain(|p| p.id != id && p.catalog_id != id);
                if mfy.len() != before {
                    made_for_you_to_write = Some(mfy.clone());
                }
            }
            if let Some(recent) = guard.recently_added.as_mut() {
                let before = recent.len();
                recent.retain(|r| r.id != id && r.catalog_id != id);
                if recent.len() != before {
                    recent_to_write = Some(recent.clone());
                }
            }
            if let Some((items, tracks)) = guard.music_videos.as_mut() {
                let before = items.len() + tracks.len();
                items.retain(|v| v.id != id && v.catalog_id != id);
                tracks.retain(|t| t.id != id && t.catalog_id != id);
                if items.len() + tracks.len() != before {
                    videos_to_write = Some((items.clone(), tracks.clone()));
                }
            }
        }
        self.invalidate_detail(LibraryDetailKind::Album, id);
        self.invalidate_detail(LibraryDetailKind::Artist, id);
        self.invalidate_detail(LibraryDetailKind::Playlist, id);
        self.invalidate_detail(LibraryDetailKind::PlaylistFolder, id);

        if let Some(dir) = self.root_dir.as_deref() {
            let now = now_unix_secs();
            if let Some(tracks) = songs_to_write {
                let _ = write_json_atomic(
                    &dir.join("songs.json"),
                    &SongsFile {
                        version: LIBRARY_STORE_VERSION,
                        saved_at_unix: now,
                        tracks,
                    },
                );
            }
            if let Some(items) = albums_to_write {
                let _ = write_json_atomic(
                    &dir.join("albums.json"),
                    &LockupsFile {
                        version: LIBRARY_STORE_VERSION,
                        saved_at_unix: now,
                        items,
                    },
                );
            }
            if let Some(items) = playlists_to_write {
                let _ = write_json_atomic(
                    &dir.join("playlists.json"),
                    &LockupsFile {
                        version: LIBRARY_STORE_VERSION,
                        saved_at_unix: now,
                        items,
                    },
                );
            }
            if let Some(items) = made_for_you_to_write {
                let _ = write_json_atomic(
                    &dir.join("made_for_you.json"),
                    &LockupsFile {
                        version: LIBRARY_STORE_VERSION,
                        saved_at_unix: now,
                        items,
                    },
                );
            }
            if let Some(items) = recent_to_write {
                let _ = write_json_atomic(
                    &dir.join("recently_added.json"),
                    &LockupsFile {
                        version: LIBRARY_STORE_VERSION,
                        saved_at_unix: now,
                        items,
                    },
                );
            }
            if let Some((items, tracks)) = videos_to_write {
                let _ = write_json_atomic(
                    &dir.join("music_videos.json"),
                    &MusicVideosFile {
                        version: LIBRARY_STORE_VERSION,
                        saved_at_unix: now,
                        items,
                        tracks,
                    },
                );
            }
        }
    }

    pub fn clear_all(&self) {
        {
            let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
            *guard = LibraryStoreInner {
                loaded_from_disk: true,
                ..Default::default()
            };
        }
        if let Some(dir) = self.root_dir.as_deref() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    fn detail_file_path(&self, kind: LibraryDetailKind, id: &str) -> Option<PathBuf> {
        let dir = self.root_dir.as_deref()?;
        let safe_id: String = id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        Some(
            dir.join("details")
                .join(format!("{}_{safe_id}.json", kind.file_prefix())),
        )
    }
}

fn fill_album_metadata_from_songs(items: &mut [LockupItem], songs: &[TrackItem]) {
    let mut wanted: HashMap<String, usize> = HashMap::new();
    for (idx, item) in items.iter().enumerate() {
        if item.kind != "library-albums"
            || (!item.subtitle.is_empty() && !item.artwork_url.is_empty())
        {
            continue;
        }
        if !item.id.is_empty() {
            wanted.entry(item.id.clone()).or_insert(idx);
        }
        if !item.catalog_id.is_empty() {
            wanted.entry(item.catalog_id.clone()).or_insert(idx);
        }
    }
    if wanted.is_empty() {
        return;
    }
    for track in songs {
        if track.album_id.is_empty() {
            continue;
        }
        let Some(&idx) = wanted.get(track.album_id.as_str()) else {
            continue;
        };
        let item = &mut items[idx];
        if item.subtitle.is_empty() && !track.artist_name.is_empty() {
            item.subtitle = track.artist_name.clone();
        }
        if item.artwork_url.is_empty() && !track.artwork_url.is_empty() {
            item.artwork_url = track.artwork_url.clone();
        }
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let raw = std::fs::read(path).ok()?;
    serde_json::from_slice(&raw).ok()
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let Ok(bytes) = serde_json::to_vec(value) else {
        return false;
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, &bytes).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(tag: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        std::env::temp_dir().join(format!(
            "amuseic-lib-store-{tag}-{}-{unique}",
            std::process::id()
        ))
    }

    fn sample_track(id: &str) -> TrackItem {
        TrackItem {
            id: id.into(),
            title: format!("Track {id}"),
            artist_name: "Daft Punk".into(),
            album_name: "Discovery".into(),
            ..Default::default()
        }
    }

    fn sample_lockup(id: &str, kind: &str) -> LockupItem {
        LockupItem {
            id: id.into(),
            kind: kind.into(),
            title: format!("Item {id}"),
            subtitle: "Daft Punk".into(),
            ..Default::default()
        }
    }

    fn seed_complete_store(base: &Path, now: u64) -> (LibraryStore, LibraryProbeSnapshot) {
        let store = LibraryStore::new(Some(base.to_path_buf()));
        store.save_songs_shared(std::sync::Arc::new(vec![
            sample_track("i.1"),
            sample_track("i.2"),
        ]));
        store.save_albums(vec![sample_lockup("l.1", "library-albums")]);
        store.save_artists(vec![sample_lockup("r.1", "library-artists")]);
        store.save_playlists(vec![sample_lockup("p.1", "library-playlists")]);
        store.save_made_for_you(vec![sample_lockup("p.mfy1", "library-playlists")]);
        store.save_recently_added(vec![sample_lockup("l.1", "library-albums")]);
        store.save_music_videos(
            vec![sample_lockup("i.mv1", "library-music-videos")],
            vec![sample_track("i.mv1")],
        );
        let probe = LibraryProbeSnapshot {
            songs_total: Some(2),
            albums_total: Some(1),
            artists_total: Some(1),
            music_videos_total: Some(1),
            recent_top_ids: vec!["l.1".into()],
            playlist_fingerprints: vec![
                ("p.1".into(), "2026-12-01T00:00:00Z".into()),
                ("p.2".into(), "2026-12-01T00:00:00Z".into()),
            ],
        };
        store.record_probe_commit(&probe, "en-GB", now, true);
        (store, probe)
    }

    #[test]
    fn round_trip_persists_all_partitions() {
        let base = temp_base("roundtrip");
        let now = 1_750_000_000;
        let (_store, probe) = seed_complete_store(&base, now);

        let reloaded = LibraryStore::new(Some(base.clone()));
        assert!(reloaded.load_from_disk_if_needed());
        assert_eq!(reloaded.songs_all().unwrap().len(), 2);
        assert_eq!(reloaded.albums_page().unwrap().shelves[0].items.len(), 1);
        assert_eq!(reloaded.artists_page().unwrap().shelves[0].items.len(), 1);
        assert_eq!(reloaded.playlists_page().unwrap().shelves[0].items.len(), 1);
        assert_eq!(
            reloaded.made_for_you_page().unwrap().shelves[0].items.len(),
            1
        );
        assert_eq!(
            reloaded.recently_added_page().unwrap().shelves[0]
                .items
                .len(),
            1
        );
        assert_eq!(reloaded.music_videos_page().unwrap().tracks.len(), 1);
        assert!(
            reloaded
                .collections_needing_sync(&probe, "en-GB", now + 60, false)
                .is_empty()
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn probe_detects_remote_deletion_via_total() {
        let base = temp_base("delete-total");
        let now = 1_750_000_000;
        let (store, mut probe) = seed_complete_store(&base, now);

        probe.songs_total = Some(1);
        let needed = store.collections_needing_sync(&probe, "en-GB", now + 120, false);
        assert!(needed.contains(&LibraryCollection::Songs));
        assert!(needed.contains(&LibraryCollection::RecentlyAdded));
        assert!(!needed.contains(&LibraryCollection::Playlists));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn recent_top_ids_follow_the_saved_list_not_the_last_probe() {
        let base = temp_base("recent-baseline");
        let now = 1_750_000_000;
        let (store, _) = seed_complete_store(&base, now);

        store.save_recently_added(vec![
            sample_lockup("l.new", "library-albums"),
            sample_lockup("l.1", "library-albums"),
        ]);
        assert_eq!(store.recent_top_ids(), vec!["l.new", "l.1"]);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn probe_detects_same_total_swap_via_recently_added() {
        let base = temp_base("swap-recent");
        let now = 1_750_000_000;
        let (store, mut probe) = seed_complete_store(&base, now);

        probe.recent_top_ids = vec!["l.2".into()];
        let needed = store.collections_needing_sync(&probe, "en-GB", now + 120, false);
        assert!(needed.contains(&LibraryCollection::RecentlyAdded));
        assert!(needed.contains(&LibraryCollection::Albums));
        assert!(needed.contains(&LibraryCollection::Artists));
        assert!(needed.contains(&LibraryCollection::Songs));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn probe_detects_playlist_edit_and_ttl_expiry() {
        let base = temp_base("playlist-ttl");
        let now = 1_750_000_000;
        let (store, mut probe) = seed_complete_store(&base, now);

        probe.playlist_fingerprints = vec![
            ("p.1".into(), "2026-12-02T10:00:00Z".into()),
            ("p.2".into(), "2026-12-01T00:00:00Z".into()),
        ];
        let needed = store.collections_needing_sync(&probe, "en-GB", now + 120, false);
        assert_eq!(
            needed,
            vec![LibraryCollection::Playlists, LibraryCollection::MadeForYou]
        );

        let expired = store.collections_needing_sync(
            &probe,
            "en-GB",
            now + FULL_RECONCILE_TTL_SECS + 1,
            false,
        );
        assert_eq!(expired, LibraryCollection::ALL.to_vec());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn detail_cache_persists_and_invalidates_changed_playlists_only() {
        let base = temp_base("detail-cache");
        let now = 1_750_000_000;
        let (store, _probe) = seed_complete_store(&base, now);

        let p1 = PageData {
            title: "Playlist 1".into(),
            ..Default::default()
        };
        let p2 = PageData {
            title: "Playlist 2".into(),
            ..Default::default()
        };
        store.save_detail(LibraryDetailKind::Playlist, "p.1", "en-GB", p1);
        store.save_detail(LibraryDetailKind::Playlist, "p.2", "en-GB", p2);

        let reloaded = LibraryStore::new(Some(base.clone()));
        assert_eq!(
            reloaded
                .get_detail(LibraryDetailKind::Playlist, "p.1", "en-GB")
                .unwrap()
                .title,
            "Playlist 1"
        );
        assert!(
            reloaded
                .get_detail(LibraryDetailKind::Playlist, "p.1", "id-ID")
                .is_none()
        );

        let changed = store.invalidate_changed_playlist_details(&[
            ("p.1".into(), "2026-12-03T00:00:00Z".into()),
            ("p.2".into(), "2026-12-01T00:00:00Z".into()),
        ]);
        assert_eq!(changed, vec!["p.1".to_owned()]);
        assert!(
            store
                .get_detail(LibraryDetailKind::Playlist, "p.1", "en-GB")
                .is_none()
        );
        assert!(
            store
                .get_detail(LibraryDetailKind::Playlist, "p.2", "en-GB")
                .is_some()
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn synced_collections_drop_their_detail_pages_even_when_others_failed() {
        let base = temp_base("synced-details");
        let store = LibraryStore::new(Some(base.clone()));
        for (kind, id) in [
            (LibraryDetailKind::Album, "l.1"),
            (LibraryDetailKind::Artist, "r.1"),
            (LibraryDetailKind::Playlist, "p.1"),
            (LibraryDetailKind::PlaylistFolder, "p.f1"),
        ] {
            store.save_detail(kind, id, "en-GB", PageData::default());
        }

        // Songs failed, so only Albums is reported as synced.
        store.invalidate_details_after_sync(&[LibraryCollection::Albums], &[], false);

        let reloaded = LibraryStore::new(Some(base.clone()));
        for s in [&store, &reloaded] {
            assert!(
                s.get_detail(LibraryDetailKind::Album, "l.1", "en-GB")
                    .is_none()
            );
            assert!(
                s.get_detail(LibraryDetailKind::Artist, "r.1", "en-GB")
                    .is_some()
            );
            assert!(
                s.get_detail(LibraryDetailKind::Playlist, "p.1", "en-GB")
                    .is_some()
            );
        }

        store.invalidate_details_after_sync(&[LibraryCollection::Playlists], &[], true);
        assert!(
            store
                .get_detail(LibraryDetailKind::Playlist, "p.1", "en-GB")
                .is_none()
        );
        assert!(
            store
                .get_detail(LibraryDetailKind::PlaylistFolder, "p.f1", "en-GB")
                .is_none()
        );
        assert!(
            store
                .get_detail(LibraryDetailKind::Artist, "r.1", "en-GB")
                .is_some()
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn albums_page_fills_missing_artist_and_artwork_from_songs() {
        let base = temp_base("album-fallback");
        let store = LibraryStore::new(Some(base.clone()));
        let mut album = sample_lockup("l.RTexEG7", "library-albums");
        album.subtitle.clear();
        album.artwork_url.clear();
        store.save_albums(vec![album]);

        let mut track = sample_track("i.1");
        track.album_id = "l.RTexEG7".into();
        track.album_name = "Eusa Kills".into();
        track.artist_name = "The Dead C".into();
        track.artwork_url =
            "https://store-033.blobstore.apple.com/eusa/image?X-Amz-Signature=x".into();
        store.save_songs_shared(std::sync::Arc::new(vec![track]));

        let reloaded = LibraryStore::new(Some(base.clone()));
        assert!(reloaded.load_from_disk_if_needed());
        let page = reloaded.albums_page().unwrap();
        let item = &page.shelves[0].items[0];
        assert_eq!(item.subtitle, "The Dead C");
        assert_eq!(
            item.artwork_url,
            "https://store-033.blobstore.apple.com/eusa/image?X-Amz-Signature=x"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn local_search_filters_cached_collections() {
        let base = temp_base("local-search");
        let empty = LibraryStore::new(Some(base.clone()));
        assert!(empty.search_local("daft").is_none());

        let (store, _probe) = seed_complete_store(&base, 1_750_000_000);
        let page = store.search_local("daft discovery").unwrap();
        assert_eq!(page.shelves.len(), 1);
        assert_eq!(page.shelves[0].id, "library-search-songs");
        assert_eq!(page.shelves[0].tracks.len(), 2);

        let broad = store.search_local("daft").unwrap();
        assert_eq!(broad.shelves.len(), 5);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn local_search_matches_skipped_letters() {
        let base = temp_base("local-search-fuzzy");
        let (store, _probe) = seed_complete_store(&base, 1_750_000_000);
        let page = store.search_local("dfpnk").unwrap();
        assert_eq!(page.shelves[0].id, "library-search-songs");
        assert_eq!(page.shelves[0].tracks.len(), 2);

        let _ = std::fs::remove_dir_all(&base);
    }

    fn search_song_titles(store: &LibraryStore, term: &str) -> Vec<String> {
        let page = store.search_local(term).unwrap();
        page.shelves
            .iter()
            .find(|shelf| shelf.id == "library-search-songs")
            .map(|shelf| shelf.tracks.iter().map(|t| t.title.clone()).collect())
            .unwrap_or_default()
    }

    fn store_with_titles(tag: &str, titles: &[&str]) -> (LibraryStore, PathBuf) {
        let base = temp_base(tag);
        let store = LibraryStore::new(Some(base.clone()));
        store.save_songs_shared(std::sync::Arc::new(
            titles
                .iter()
                .enumerate()
                .map(|(i, title)| TrackItem {
                    id: format!("i.{i}"),
                    title: (*title).into(),
                    ..Default::default()
                })
                .collect(),
        ));
        (store, base)
    }

    #[test]
    fn local_search_ignores_accents() {
        let (store, base) = store_with_titles("local-search-accents", &["Déjà Vu", "Halo"]);
        assert_eq!(search_song_titles(&store, "deja vu"), ["Déjà Vu"]);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn local_search_ranks_closest_match_first() {
        let (store, base) = store_with_titles("local-search-rank", &["Spunky", "Punk"]);
        assert_eq!(search_song_titles(&store, "punk"), ["Punk", "Spunky"]);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn local_search_drops_scattered_matches() {
        let (store, base) = store_with_titles(
            "local-search-scattered",
            &[
                "Also Frightened Animal Collective Live At Arena",
                "Accelera 1 & 2 Autechre Cavity Job",
            ],
        );
        assert_eq!(
            search_song_titles(&store, "accel"),
            ["Accelera 1 & 2 Autechre Cavity Job"]
        );
        assert_eq!(
            search_song_titles(&store, "accelarea"),
            ["Accelera 1 & 2 Autechre Cavity Job"]
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn local_search_tolerates_typos() {
        let (store, base) = store_with_titles(
            "local-search-typos",
            &["Aerodynamic", "Digital Love", "One More Time"],
        );
        assert_eq!(search_song_titles(&store, "aerodinamic"), ["Aerodynamic"]);
        assert_eq!(search_song_titles(&store, "digtial"), ["Digital Love"]);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn local_search_ranks_exact_spelling_above_typos() {
        let (store, base) =
            store_with_titles("local-search-typo-rank", &["Verdis Quo", "Veridis Quo"]);
        assert_eq!(
            search_song_titles(&store, "veridis"),
            ["Veridis Quo", "Verdis Quo"]
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn local_search_skips_typos_in_short_words() {
        let (store, base) = store_with_titles("local-search-short", &["Car"]);
        assert!(search_song_titles(&store, "cat").is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn clear_all_removes_disk_and_memory() {
        let base = temp_base("clear");
        let now = 1_750_000_000;
        let (store, _probe) = seed_complete_store(&base, now);
        assert!(store.cache_dir().unwrap().exists());

        store.clear_all();
        assert!(!store.cache_dir().unwrap().exists());
        assert!(store.songs_all().is_none());
        assert!(store.albums_page().is_none());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn daap_songs_sync_preserves_artwork_and_applies_deltas() {
        let base = temp_base("daap-sync");
        let store = LibraryStore::new(Some(base.clone()));

        let mut existing = sample_track("i.1");
        existing.catalog_id = "1001".into();
        existing.artwork_url = "cached-art-1.jpg".into();
        existing.album_id = "l.1".into();
        store.save_songs_shared(std::sync::Arc::new(vec![existing]));

        let mut album = sample_lockup("l.2", "library-albums");
        album.title = "Homework".into();
        album.artwork_url = "cached-album-art-2.jpg".into();
        store.save_albums(vec![album]);

        // Full DAAP snapshot updates track 1 (preserving artwork) and adds track 2 (filling art from album).
        let mut incoming_1 = sample_track("i.1");
        incoming_1.catalog_id = "1001".into();
        incoming_1.title = "One More Time".into();
        let mut incoming_2 = sample_track("i.2");
        incoming_2.album_name = "Homework".into();
        let (songs, id_map) = store.apply_daap_songs_sync(
            vec![(101, incoming_1), (102, incoming_2)],
            &[],
            true,
        );
        assert_eq!(songs.len(), 2);
        assert_eq!(songs[0].title, "One More Time");
        assert_eq!(songs[0].artwork_url, "cached-art-1.jpg");
        assert_eq!(songs[1].artwork_url, "cached-album-art-2.jpg");
        store.record_daap_commit(42, Some(id_map), "en-GB", 1_750_000_000, true);
        assert_eq!(store.daap_revision(), Some(42));

        // Incremental DAAP delta removes track 2 (daap id 102) and adds track 3.
        let incoming_3 = sample_track("i.3");
        let (songs2, id_map2) = store.apply_daap_songs_sync(
            vec![(103, incoming_3)],
            &[102],
            false,
        );
        assert_eq!(songs2.len(), 2);
        assert!(songs2.iter().any(|t| t.id == "i.1"));
        assert!(songs2.iter().any(|t| t.id == "i.3"));
        assert!(!songs2.iter().any(|t| t.id == "i.2"));
        store.record_daap_commit(43, Some(id_map2), "en-GB", 1_750_000_060, false);

        let reloaded = LibraryStore::new(Some(base.clone()));
        assert!(reloaded.load_from_disk_if_needed());
        assert_eq!(reloaded.daap_revision(), Some(43));
        assert_eq!(reloaded.songs_all().unwrap().len(), 2);

        let _ = std::fs::remove_dir_all(&base);
    }
}
