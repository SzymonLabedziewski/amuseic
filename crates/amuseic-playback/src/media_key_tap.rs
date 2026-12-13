use crate::media_controls::OsMediaCommand;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc;

unsafe extern "C" {
    fn amuseic_media_key_tap_run(
        ctx: *mut c_void,
        on_key: extern "C" fn(*mut c_void, i32),
        keep_running: extern "C" fn(*mut c_void) -> bool,
    ) -> bool;
}

const NX_KEYTYPE_PLAY: i32 = 16;
const NX_KEYTYPE_NEXT: i32 = 17;
const NX_KEYTYPE_PREVIOUS: i32 = 18;

struct TapContext {
    running: Arc<AtomicBool>,
    cmd_tx: mpsc::Sender<OsMediaCommand>,
}

extern "C" fn on_key(ctx: *mut c_void, key: i32) {
    let ctx = unsafe { &*(ctx as *const TapContext) };
    let cmd = match key {
        NX_KEYTYPE_PLAY => OsMediaCommand::Toggle,
        NX_KEYTYPE_NEXT => OsMediaCommand::Next,
        NX_KEYTYPE_PREVIOUS => OsMediaCommand::Previous,
        _ => return,
    };
    let _ = ctx.cmd_tx.try_send(cmd);
}

extern "C" fn keep_running(ctx: *mut c_void) -> bool {
    let ctx = unsafe { &*(ctx as *const TapContext) };
    ctx.running.load(Ordering::Acquire)
}

/// Grabs Play/Pause, Next and Previous system-wide while alive, so they reach AMuseic even when
/// another app owns Now Playing. Dropping it releases the keys within about a second.
pub(crate) struct MediaKeyTap {
    running: Arc<AtomicBool>,
}

impl MediaKeyTap {
    pub(crate) fn start(cmd_tx: mpsc::Sender<OsMediaCommand>) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let ctx = TapContext {
            running: Arc::clone(&running),
            cmd_tx,
        };
        let spawned = std::thread::Builder::new()
            .name("media-key-tap".into())
            .spawn(move || {
                let ctx_ptr = &ctx as *const TapContext as *mut c_void;
                // The C side returns before this frame ends, so ctx outlives every callback.
                let created = unsafe { amuseic_media_key_tap_run(ctx_ptr, on_key, keep_running) };
                if !created {
                    tracing::warn!("media key capture: CGEventTapCreate failed");
                }
            });
        if let Err(err) = spawned {
            tracing::warn!("media key capture: failed to spawn tap thread: {err}");
        }
        Self { running }
    }
}

impl Drop for MediaKeyTap {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
    }
}
