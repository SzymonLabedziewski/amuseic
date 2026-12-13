use std::io::Write;

/// Installed first thing in `main`: appends every panic (time, thread, message with
/// `file:line`, backtrace) to `panic.log` in the app support dir, then runs the default
/// hook so stderr output is unchanged. Launches from Finder have no stderr, so this file
/// is the only record of a panic there.
pub fn install() {
    let Some(dir) = crate::bridge::state::app_support_dir() else {
        eprintln!("[amuseic-panic] no app support dir; panics are reported on stderr only");
        return;
    };
    let path = dir.join("panic.log");
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let unix_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let thread = std::thread::current();
        let entry = format!(
            "--- unix={unix_secs} version={} thread='{}'\n{info}\n{}\n",
            env!("CARGO_PKG_VERSION"),
            thread.name().unwrap_or("<unnamed>"),
            std::backtrace::Backtrace::force_capture(),
        );
        if let Err(err) = append(&dir, &path, &entry) {
            eprintln!("[amuseic-panic] could not write {}: {err}", path.display());
        }
        default_hook(info);
    }));
}

pub fn record_fatal(message: &str) {
    let Some(dir) = crate::bridge::state::app_support_dir() else {
        return;
    };
    let path = dir.join("panic.log");
    let unix_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let entry = format!(
        "--- unix={unix_secs} version={} fatal\n{message}\n",
        env!("CARGO_PKG_VERSION"),
    );
    if let Err(err) = append(&dir, &path, &entry) {
        eprintln!("[amuseic-panic] could not write {}: {err}", path.display());
    }
}

fn append(dir: &std::path::Path, path: &std::path::Path, entry: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(entry.as_bytes())
}
