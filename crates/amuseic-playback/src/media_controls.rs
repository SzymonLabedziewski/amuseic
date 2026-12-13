use crate::traits::MediaMetadata;
use souvlaki::{MediaControlEvent, MediaControls, MediaPlayback, MediaPosition, PlatformConfig};
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::mpsc;

#[cfg(target_os = "windows")]
#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: *mut std::ffi::c_void,
        h_menu: *mut std::ffi::c_void,
        h_instance: *mut std::ffi::c_void,
        lp_param: *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    fn DestroyWindow(h_wnd: *mut std::ffi::c_void) -> i32;
}

#[cfg(target_os = "windows")]
fn create_hidden_smtc_hwnd() -> *mut std::ffi::c_void {
    let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let window_name: Vec<u16> = "AMuseic\0".encode_utf16().collect();
    // Hidden top-level window (not HWND_MESSAGE) required by Windows SMTC / souvlaki.
    unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsMediaCommand {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SetPositionMs(u64),
    SeekOffsetMs(i64),
}

pub struct OsMediaControls {
    inner: Mutex<Option<MediaControls>>,
    #[cfg(target_os = "macos")]
    cmd_tx: mpsc::Sender<OsMediaCommand>,
    #[cfg(target_os = "macos")]
    key_tap: Mutex<Option<crate::media_key_tap::MediaKeyTap>>,
    #[cfg(target_os = "windows")]
    dummy_hwnd: *mut std::ffi::c_void,
}

unsafe impl Send for OsMediaControls {}
unsafe impl Sync for OsMediaControls {}

#[cfg(target_os = "windows")]
impl Drop for OsMediaControls {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.take();
        }
        if !self.dummy_hwnd.is_null() {
            unsafe {
                DestroyWindow(self.dummy_hwnd);
            }
            self.dummy_hwnd = std::ptr::null_mut();
        }
    }
}

impl OsMediaControls {
    pub fn new(cmd_tx: mpsc::Sender<OsMediaCommand>) -> Self {
        #[cfg(target_os = "macos")]
        let key_tap_tx = cmd_tx.clone();
        #[cfg(target_os = "windows")]
        let mut dummy_hwnd = create_hidden_smtc_hwnd();

        #[cfg(target_os = "windows")]
        let hwnd = (!dummy_hwnd.is_null()).then_some(dummy_hwnd);
        #[cfg(not(target_os = "windows"))]
        let hwnd = None;

        #[cfg(target_os = "windows")]
        let can_init = hwnd.is_some();
        #[cfg(not(target_os = "windows"))]
        let can_init = true;

        let controls = if can_init {
            let config = PlatformConfig {
                dbus_name: "com.amuseic.app",
                display_name: "AMuseic",
                hwnd,
            };
            let init_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                MediaControls::new(config)
            }));
            match init_res {
                Ok(Ok(mut mc)) => {
                    if let Err(err) = mc.attach(move |event| {
                        let mapped = match event {
                            MediaControlEvent::Play => Some(OsMediaCommand::Play),
                            MediaControlEvent::Pause => Some(OsMediaCommand::Pause),
                            MediaControlEvent::Toggle => Some(OsMediaCommand::Toggle),
                            MediaControlEvent::Next => Some(OsMediaCommand::Next),
                            MediaControlEvent::Previous => Some(OsMediaCommand::Previous),
                            MediaControlEvent::Stop => Some(OsMediaCommand::Stop),
                            MediaControlEvent::SetPosition(pos) => {
                                Some(OsMediaCommand::SetPositionMs(pos.0.as_millis() as u64))
                            }
                            MediaControlEvent::SeekBy(dir, dur) => {
                                let ms = dur.as_millis() as i64;
                                Some(OsMediaCommand::SeekOffsetMs(match dir {
                                    souvlaki::SeekDirection::Forward => ms,
                                    souvlaki::SeekDirection::Backward => -ms,
                                }))
                            }
                            _ => None,
                        };
                        if let Some(cmd) = mapped {
                            let _ = cmd_tx.try_send(cmd);
                        }
                    }) {
                        tracing::debug!("souvlaki attach skipped: {err:?}");
                    }
                    Some(mc)
                }
                Ok(Err(err)) => {
                    tracing::debug!("souvlaki unavailable in current environment: {err:?}");
                    None
                }
                Err(_) => {
                    tracing::warn!(
                        "souvlaki panicked during initialization; disabling OS media controls"
                    );
                    None
                }
            }
        } else {
            tracing::debug!("souvlaki skipped on Windows: failed to create hidden HWND");
            None
        };

        #[cfg(target_os = "windows")]
        if controls.is_none() && !dummy_hwnd.is_null() {
            unsafe {
                DestroyWindow(dummy_hwnd);
            }
            dummy_hwnd = std::ptr::null_mut();
        }

        Self {
            inner: Mutex::new(controls),
            #[cfg(target_os = "macos")]
            cmd_tx: key_tap_tx,
            #[cfg(target_os = "macos")]
            key_tap: Mutex::new(None),
            #[cfg(target_os = "windows")]
            dummy_hwnd,
        }
    }

    /// Grabs the media keys system-wide while enabled. macOS only; a no-op elsewhere.
    pub fn set_capture_media_keys(&self, enabled: bool) {
        #[cfg(target_os = "macos")]
        {
            let Ok(mut tap) = self.key_tap.lock() else {
                return;
            };
            if enabled != tap.is_some() {
                *tap =
                    enabled.then(|| crate::media_key_tap::MediaKeyTap::start(self.cmd_tx.clone()));
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = enabled;
    }

    pub fn update_metadata(&self, meta: &MediaMetadata) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let Some(mc) = guard.as_mut() else {
            return;
        };
        let dur = if meta.duration_ms > 0 {
            Some(Duration::from_millis(meta.duration_ms))
        } else {
            None
        };
        let cover_url = (!meta.artwork_url.is_empty()).then_some(meta.artwork_url.as_str());
        let _ = mc.set_metadata(souvlaki::MediaMetadata {
            title: Some(meta.title.as_str()),
            artist: (!meta.artist.is_empty()).then_some(meta.artist.as_str()),
            album: (!meta.album.is_empty()).then_some(meta.album.as_str()),
            cover_url,
            duration: dur,
        });
    }

    pub fn update_playback(&self, playing: bool, has_track: bool, position_ms: u64) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let Some(mc) = guard.as_mut() else {
            return;
        };
        let pb = if !has_track {
            MediaPlayback::Stopped
        } else if playing {
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_millis(position_ms))),
            }
        } else {
            MediaPlayback::Paused {
                progress: Some(MediaPosition(Duration::from_millis(position_ms))),
            }
        };
        let _ = mc.set_playback(pb);
    }
}
