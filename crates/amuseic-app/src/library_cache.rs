use amuseic_core::models::TrackItem;
use std::path::{Path, PathBuf};

const SNAPSHOT_VERSION: u32 = 1;

fn snapshot_key(lang: &str, sort: Option<&str>) -> String {
    let key = format!("{lang}|{sort:?}");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn library_snapshot_file(dir: &Path, lang: &str, sort: Option<&str>) -> PathBuf {
    dir.join(format!("library-songs-{}.json", snapshot_key(lang, sort)))
}

pub(crate) fn save_library_snapshot(tracks: &[TrackItem], lang: &str, sort: Option<&str>) -> bool {
    let Some(dir) = crate::bridge::state::app_support_dir() else {
        return false;
    };
    save_library_snapshot_to(&dir, tracks, lang, sort)
}

pub(crate) fn load_library_snapshot(
    lang: &str,
    sort: Option<&str>,
) -> Option<(Vec<TrackItem>, u64)> {
    load_library_snapshot_from(&crate::bridge::state::app_support_dir()?, lang, sort)
}

pub(crate) fn snapshot_disk_info(lang: &str, sort: Option<&str>) -> Option<(PathBuf, u64, u64)> {
    let dir = crate::bridge::state::app_support_dir()?;
    let path = library_snapshot_file(&dir, lang, sort);
    let metadata = std::fs::metadata(&path).ok()?;
    let saved_at_unix = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or_default();
    Some((path, saved_at_unix, metadata.len()))
}

pub(crate) fn clear_library_snapshots() {
    let Some(dir) = crate::bridge::state::app_support_dir() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("library-songs-")
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub(crate) fn save_library_snapshot_to(
    dir: &Path,
    tracks: &[TrackItem],
    lang: &str,
    sort: Option<&str>,
) -> bool {
    let path = library_snapshot_file(dir, lang, sort);
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let saved_at_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let json = serde_json::json!({
        "version": SNAPSHOT_VERSION,
        "saved_at_unix": saved_at_unix,
        "tracks": tracks,
    });
    let Ok(data) = serde_json::to_vec(&json) else {
        return false;
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, &data).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

pub(crate) fn load_library_snapshot_from(
    dir: &Path,
    lang: &str,
    sort: Option<&str>,
) -> Option<(Vec<TrackItem>, u64)> {
    let raw = std::fs::read(library_snapshot_file(dir, lang, sort)).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    if value.get("version").and_then(serde_json::Value::as_u64) != Some(SNAPSHOT_VERSION.into()) {
        return None;
    }
    let saved_at_unix = value
        .get("saved_at_unix")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_default();
    let tracks: Vec<TrackItem> = serde_json::from_value(value.get("tracks")?.clone()).ok()?;
    Some((tracks, saved_at_unix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tracks() -> Vec<TrackItem> {
        ["s.1", "s.2", "s.3"]
            .into_iter()
            .map(|id| TrackItem {
                id: id.to_owned(),
                title: format!("Track {id}"),
                ..Default::default()
            })
            .collect()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        std::env::temp_dir().join(format!(
            "amuseic-library-cache-{tag}-{}-{unique}",
            std::process::id()
        ))
    }

    #[test]
    fn snapshot_round_trips() {
        let dir = temp_dir("round-trip");
        let tracks = sample_tracks();
        assert!(save_library_snapshot_to(&dir, &tracks, "en-GB", None));
        let (loaded, saved_at_unix) =
            load_library_snapshot_from(&dir, "en-GB", None).expect("snapshot loads");
        assert_eq!(loaded, tracks);
        assert!(saved_at_unix > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_snapshot_returns_none() {
        let dir = temp_dir("missing");
        assert!(load_library_snapshot_from(&dir, "en-GB", None).is_none());
    }
}
