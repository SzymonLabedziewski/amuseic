use crate::ffi::{
    AAUTH_AUTHENTICATION_ERROR, AAUTH_DEVICE_ANDROID, AAUTH_NETWORK_ERROR, AAUTH_OK,
    AAUTH_SESSION_STORE, OwnedBuffer, aauth_client, aauth_client_config, aauth_client_create,
    aauth_client_free, aauth_client_options, aauth_client_session_data,
    aauth_client_set_session_data, aauth_client_state, aauth_client_store_headers,
    aauth_client_store_login, aauth_client_store_request, aauth_http_request, aauth_store_session,
    aauth_store_session_free, aauth_store_session_from_plist, aauth_store_session_headers,
    aauth_store_session_info, aauth_store_session_plist, last_error_message,
};
use crate::state_storage::{read_state, remove_state_files, write_state};
use crate::store_playback::{StorePlayback, TRACK_SYNC};
use crate::transport::{StoreTransport, transport_callback};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use kotone::{ckc, generator, tllv};
use serde_json::Value;
use std::collections::HashMap;
use std::ffi::{CString, c_char, c_int, c_void};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

pub const FPS_URL: &str = "https://play.itunes.apple.com/WebObjects/MZPlay.woa/music/fps";
pub const FPS_CERTIFICATE_URL: &str = "https://s.mzstatic.com/skdtool_2021_certbundle.bin";
const MISSING_FAIRPLAY_TOKEN: &str = "MZFinance.NoFairplayTokenFailureKey";

#[derive(Debug, Error)]
pub enum AppleStoreError {
    #[error("Apple Account authentication required")]
    NotSignedIn,
    #[error("Apple Store network error: {0}")]
    Transport(String),
    #[error("Apple Store authentication failed: {0}")]
    Authentication(String),
    #[error("Apple Store error: {0}")]
    Store(String),
}

struct TwoFactorContext {
    provider: Box<dyn FnMut() -> Option<String> + Send>,
}

unsafe extern "C" fn two_factor_trampoline(
    context: *mut c_void,
    output: *mut c_char,
    capacity: usize,
    written: *mut usize,
) -> c_int {
    if context.is_null() || output.is_null() || capacity == 0 || written.is_null() {
        return -1;
    }
    let ctx = unsafe { &mut *(context as *mut TwoFactorContext) };
    let Some(code) = (ctx.provider)() else {
        return -1;
    };
    let trimmed = code.trim();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() || bytes.len() >= capacity {
        return -1;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), output as *mut u8, bytes.len());
        *output.add(bytes.len()) = 0;
        *written = bytes.len();
    }
    0
}

struct InnerState {
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    _transport: Box<StoreTransport>,
    playback: Option<StorePlayback>,
    certificate: Option<Vec<u8>>,
    account_id: Option<String>,
    storefront: Option<String>,
    device_guid: Option<String>,
    cloud_client_info: Option<(String, String)>,
}

unsafe impl Send for InnerState {}

impl Drop for InnerState {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                aauth_store_session_free(self.session);
            }
            if !self.client.is_null() {
                aauth_client_free(self.client);
            }
        }
    }
}

pub struct AppleMusicStore {
    state_path: PathBuf,
    inner: Mutex<Option<InnerState>>,
    device_limit_hit: AtomicBool,
    sap_signer: crate::sap_signer::AmpSapSigner,
}

impl AppleMusicStore {
    pub fn new(state_path: impl Into<PathBuf>) -> Self {
        Self {
            state_path: state_path.into(),
            inner: Mutex::new(None),
            device_limit_hit: AtomicBool::new(false),
            sap_signer: crate::sap_signer::AmpSapSigner::new(),
        }
    }

    pub fn state_path(&self) -> &Path {
        &self.state_path
    }

    pub fn is_signed_in(&self) -> bool {
        self.inner
            .lock()
            .ok()
            .is_some_and(|g| g.as_ref().is_some_and(|s| !s.session.is_null()))
    }

    pub fn account_summary(&self) -> Option<(String, Option<String>)> {
        self.inner.lock().ok().and_then(|g| {
            g.as_ref()
                .and_then(|s| s.account_id.clone().map(|id| (id, s.storefront.clone())))
        })
    }

    pub fn has_device_provisioning(&self) -> bool {
        if self.is_signed_in() {
            return true;
        }
        fs::metadata(&self.state_path)
            .map(|m| m.len() > 0)
            .unwrap_or(false)
    }

    pub fn device_summary(&self) -> String {
        let guid = self
            .inner
            .lock()
            .ok()
            .and_then(|g| g.as_ref().and_then(|s| s.device_guid.clone()));
        if let Some(g) = guid {
            return format!("Virtual device provisioned (GUID {})", short_guid(&g));
        }
        if self.is_signed_in() {
            return "Virtual device provisioned (active session)".into();
        }
        if self.has_device_provisioning() {
            return "Virtual device saved on disk (reused on next sign-in)".into();
        }
        "No local virtual device provisioned".into()
    }

    pub fn last_device_limit_hit(&self) -> bool {
        self.device_limit_hit.load(Ordering::Relaxed)
    }

    pub fn clear_device_limit_hit(&self) {
        self.device_limit_hit.store(false, Ordering::Relaxed);
    }

    pub fn load_saved(&self) -> Result<bool, AppleStoreError> {
        let initial_state = match read_state(&self.state_path) {
            Ok(Some(bytes)) => Some(bytes),
            Ok(None) => return Ok(false),
            Err(e) => return Err(AppleStoreError::Store(e)),
        };
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let mut state = create_client(initial_state.as_deref())?;
        let mut sess_buf = Default::default();
        let st =
            unsafe { aauth_client_session_data(state.client, AAUTH_SESSION_STORE, &mut sess_buf) };
        let owned = OwnedBuffer(sess_buf);
        if st != AAUTH_OK || owned.as_slice().is_empty() {
            return Ok(false);
        }
        let mut session_ptr: *mut aauth_store_session = std::ptr::null_mut();
        let st2 = unsafe {
            aauth_store_session_from_plist(
                owned.as_slice().as_ptr(),
                owned.as_slice().len(),
                &mut session_ptr,
            )
        };
        if st2 != AAUTH_OK || session_ptr.is_null() {
            return Ok(false);
        }
        state.session = session_ptr;
        populate_session_meta(&mut state)?;
        checkpoint_state(state.client, state.session, &self.state_path)?;
        *guard = Some(state);
        Ok(true)
    }

    pub fn login<F>(
        &self,
        email: &str,
        password: &str,
        two_factor: F,
    ) -> Result<(String, Option<String>), AppleStoreError>
    where
        F: FnMut() -> Option<String> + Send + 'static,
    {
        let initial_state = read_state(&self.state_path).ok().flatten();
        let mut state = create_client(initial_state.as_deref())?;
        let email_c = CString::new(email.trim())
            .map_err(|_| AppleStoreError::Authentication("invalid email".into()))?;
        let pass_c = CString::new(password)
            .map_err(|_| AppleStoreError::Authentication("invalid password".into()))?;

        let mut tf_ctx = Box::new(TwoFactorContext {
            provider: Box::new(two_factor),
        });
        let mut session_ptr: *mut aauth_store_session = std::ptr::null_mut();
        let status = unsafe {
            aauth_client_store_login(
                state.client,
                email_c.as_ptr(),
                pass_c.as_ptr(),
                Some(two_factor_trampoline),
                (&mut *tf_ctx as *mut TwoFactorContext).cast(),
                &mut session_ptr,
            )
        };
        if status != AAUTH_OK || session_ptr.is_null() {
            return Err(map_sdk_error(status));
        }
        state.session = session_ptr;
        populate_session_meta(&mut state)?;
        checkpoint_state(state.client, state.session, &self.state_path)?;
        let summary = (
            state.account_id.clone().unwrap_or_default(),
            state.storefront.clone(),
        );
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        *guard = Some(state);
        Ok(summary)
    }

    pub fn logout(&self) -> Result<(), AppleStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        if let Some(state) = guard.take() {
            let _ = unsafe {
                aauth_client_set_session_data(state.client, AAUTH_SESSION_STORE, b"".as_ptr(), 0)
            };
            let _ = checkpoint_state(state.client, std::ptr::null_mut(), &self.state_path);
        } else if let Ok(Some(bytes)) = read_state(&self.state_path)
            && !bytes.is_empty()
            && let Ok(state) = create_client(Some(&bytes))
        {
            let _ = unsafe {
                aauth_client_set_session_data(state.client, AAUTH_SESSION_STORE, b"".as_ptr(), 0)
            };
            let _ = checkpoint_state(state.client, std::ptr::null_mut(), &self.state_path);
        }
        Ok(())
    }

    pub fn deauthorize_and_reset_device(&self) -> Result<bool, AppleStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let mut server_deauth_ok = false;
        if let Some(state) = guard.take()
            && !state.session.is_null()
            && let Ok(guid) = session_guid(state.session)
        {
            let mut doc = plist::Dictionary::new();
            doc.insert("guid".into(), plist::Value::String(guid));
            let mut body_bytes = Vec::new();
            if plist::Value::Dictionary(doc)
                .to_writer_xml(&mut body_bytes)
                .is_ok()
            {
                match store_request_json(
                    state.client,
                    state.session,
                    "deauthorizeMachine",
                    "POST",
                    &[
                        ("Content-Type", "application/x-apple-plist"),
                        ("Accept", "*/*"),
                    ],
                    &body_bytes,
                ) {
                    Ok(_) => {
                        server_deauth_ok = true;
                        eprintln!("[amuseic-apple-auth] deauthorizeMachine succeeded");
                    }
                    Err(err) => {
                        eprintln!(
                            "[amuseic-apple-auth] deauthorizeMachine skipped/declined: {err}"
                        );
                    }
                }
            }
        }
        remove_state_files(&self.state_path).map_err(AppleStoreError::Store)?;
        self.device_limit_hit.store(false, Ordering::Relaxed);
        Ok(server_deauth_ok)
    }

    pub fn get_fairplay_key(
        &self,
        track_id: &str,
        key_uri: &str,
    ) -> Result<[u8; 16], AppleStoreError> {
        validate_fairplay_request(track_id, key_uri)?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let state = guard.as_mut().ok_or(AppleStoreError::NotSignedIn)?;
        if state.session.is_null() {
            return Err(AppleStoreError::NotSignedIn);
        }

        let guid = ensure_playback_identity(state)?.guid.clone();
        if state.certificate.is_none() {
            state.certificate = Some(fetch_fps_certificate()?);
        }
        let cert = state.certificate.as_deref().unwrap();

        let sk: [u8; 16] = kotone::tllv::os_rand_bytes(16)
            .map_err(|e| AppleStoreError::Store(format!("RNG failed: {e}")))?
            .try_into()
            .map_err(|_| AppleStoreError::Store("unexpected sk length".into()))?;
        let r1: [u8; 44] = kotone::tllv::os_rand_bytes(44)
            .map_err(|e| AppleStoreError::Store(format!("RNG failed: {e}")))?
            .try_into()
            .map_err(|_| AppleStoreError::Store("unexpected r1 length".into()))?;

        let adam_id: u64 = track_id
            .parse()
            .map_err(|_| AppleStoreError::Store("invalid numeric track ID".into()))?;
        let mut req = generator::SpcRequest::new(cert.to_vec(), key_uri);
        req.adam_id = adam_id;
        req.sk = Some(sk.to_vec());
        req.r1 = Some(r1.to_vec());
        let spc = generator::generate(&req)
            .map_err(|e| AppleStoreError::Store(format!("SPC generation failed: {e}")))?;

        let anti_replay_seed: [u8; 16] = tllv::parse_tllv_stream(&spc.tllv)
            .map_err(|e| AppleStoreError::Store(format!("TLLV parse failed: {e}")))?
            .into_iter()
            .find(|b| b.tag == tllv::TAG_ANTI_REPLAY_SEED)
            .and_then(|b| b.value.try_into().ok())
            .ok_or_else(|| AppleStoreError::Store("SPC missing anti-replay seed".into()))?;

        let body_bytes = serde_json::to_vec(&serde_json::json!({
            "guid": guid,
            "offline": "true",
            "adamId": track_id,
            "spc": B64.encode(&spc.data),
            "keyUri": key_uri,
        }))
        .map_err(|e| AppleStoreError::Store(format!("JSON encode failed: {e}")))?;

        let reply = match store_request_json(
            state.client,
            state.session,
            FPS_URL,
            "POST",
            &[
                ("Content-Type", "application/json"),
                ("Accept", "application/json"),
            ],
            &body_bytes,
        ) {
            Ok(r) => {
                self.device_limit_hit.store(false, Ordering::Relaxed);
                r
            }
            Err(err) => {
                if err.to_string().contains("status=-1004") {
                    self.device_limit_hit.store(true, Ordering::Relaxed);
                }
                return Err(err);
            }
        };
        checkpoint_state(state.client, state.session, &self.state_path)?;

        let ckc_b64 = reply
            .get("ckc")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppleStoreError::Store("Store did not return a FairPlay CKC".into()))?;
        let ckc_bytes = B64
            .decode(ckc_b64.trim())
            .map_err(|e| AppleStoreError::Store(format!("invalid CKC base64: {e}")))?;
        let msg = ckc::parse_ckc(&ckc_bytes)
            .map_err(|e| AppleStoreError::Store(format!("invalid CKC: {e}")))?;
        if msg.version != 1 {
            return Err(AppleStoreError::Store(format!(
                "unsupported CKC version {}",
                msg.version
            )));
        }
        let content = ckc::unwrap_ckc(&msg, &r1, &anti_replay_seed, &sk)
            .map_err(|e| AppleStoreError::Store(format!("CKC unwrap failed: {e}")))?;
        content
            .key
            .as_slice()
            .try_into()
            .map_err(|_| AppleStoreError::Store("FairPlay key is not 16 bytes".into()))
    }

    pub fn get_playback(&self, track_id: &str) -> Result<Value, AppleStoreError> {
        if track_id.is_empty()
            || track_id.len() > 20
            || !track_id.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(AppleStoreError::Store(
                "Store playback requires a numeric catalog song ID".into(),
            ));
        }

        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let state = guard.as_mut().ok_or(AppleStoreError::NotSignedIn)?;
        if state.session.is_null() {
            return Err(AppleStoreError::NotSignedIn);
        }

        let (guid, sbsync) = {
            let pb = ensure_playback_identity(state)?;
            let packet = pb.packet_b64(TRACK_SYNC).map_err(AppleStoreError::Store)?;
            (pb.guid.clone(), packet)
        };

        let mut doc = plist::Dictionary::new();
        doc.insert(
            "salableAdamId".into(),
            plist::Value::String(track_id.to_owned()),
        );
        doc.insert("price".into(), plist::Value::String("0".into()));
        doc.insert(
            "pricingParameters".into(),
            plist::Value::String("SUBS".into()),
        );
        doc.insert("productType".into(), plist::Value::String("S".into()));
        doc.insert("guid".into(), plist::Value::String(guid));
        doc.insert("sbsync".into(), plist::Value::String(sbsync));

        let mut body_bytes = Vec::new();
        plist::Value::Dictionary(doc)
            .to_writer_xml(&mut body_bytes)
            .map_err(|e| AppleStoreError::Store(format!("plist encode failed: {e}")))?;

        let reply = store_request_json(
            state.client,
            state.session,
            "subDownload",
            "POST",
            &[
                ("Content-Type", "application/x-apple-plist"),
                ("Accept", "*/*"),
            ],
            &body_bytes,
        )?;
        checkpoint_state(state.client, state.session, &self.state_path)?;

        let has_song = reply
            .get("songList")
            .and_then(Value::as_array)
            .is_some_and(|songs| {
                songs.iter().any(|song| {
                    song.get("songId").is_some_and(|id| {
                        id.as_str() == Some(track_id)
                            || id.as_u64().map(|n| n.to_string()).as_deref() == Some(track_id)
                    })
                })
            });
        if !has_song {
            return Err(AppleStoreError::Store(
                "Store playback did not include the requested song".into(),
            ));
        }
        Ok(reply)
    }

    pub fn get_playback_hls_url(&self, track_id: &str) -> Result<Option<String>, AppleStoreError> {
        let reply = self.get_playback(track_id)?;
        if reply.get("m-allowed").and_then(Value::as_bool) == Some(false) {
            return Ok(None);
        }
        let Some(songs) = reply.get("songList").and_then(Value::as_array) else {
            return Ok(None);
        };
        for song in songs {
            let matches_id = song.get("songId").is_some_and(|id| {
                id.as_str() == Some(track_id)
                    || id.as_u64().map(|n| n.to_string()).as_deref() == Some(track_id)
            });
            if !matches_id {
                continue;
            }
            for key in ["mp-hls-playlist-url", "hls-playlist-url"] {
                if let Some(url) = song.get(key).and_then(Value::as_str)
                    && url.starts_with("https://")
                {
                    return Ok(Some(url.to_owned()));
                }
            }
        }
        Ok(None)
    }

    pub fn exchange_music_token(&self, developer_token: &str) -> Result<String, AppleStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let state = guard.as_mut().ok_or(AppleStoreError::NotSignedIn)?;
        if state.session.is_null() {
            return Err(AppleStoreError::NotSignedIn);
        }
        let (guid, user_agent) = session_request_fields(state.session)?;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .to_string();
        let body_bytes = serde_json::to_vec(&serde_json::json!({
            "guid": guid,
            "assertion": developer_token,
            "tcc-acceptance-date": now_ms,
        }))
        .map_err(|e| AppleStoreError::Store(format!("JSON encode failed: {e}")))?;

        let reply = store_request_json(
            state.client,
            state.session,
            "createMusicToken",
            "POST",
            &[
                ("Accept", "application/json"),
                ("Content-Type", "application/json; charset=UTF-8"),
                ("X-Apple-Requesting-Bundle-Id", "com.apple.android.music"),
                ("X-Apple-Requesting-Bundle-Version", &user_agent),
            ],
            &body_bytes,
        )?;
        checkpoint_state(state.client, state.session, &self.state_path)?;

        let token = reply
            .get("music_token")
            .or_else(|| reply.get("token"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppleStoreError::Store("Store did not issue a music token".into()))?;
        if !token.is_ascii()
            || token.bytes().any(|b| b.is_ascii_control())
            || token.contains(';')
            || token.contains(' ')
        {
            return Err(AppleStoreError::Store(
                "Store returned an invalid music token".into(),
            ));
        }
        Ok(token.to_owned())
    }

    pub fn upload_playlist_artwork(
        &self,
        playlist_global_id: &str,
        playlist_name: &str,
        image_path: &Path,
    ) -> Result<String, AppleStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let state = guard.as_mut().ok_or(AppleStoreError::NotSignedIn)?;
        if state.session.is_null() {
            return Err(AppleStoreError::NotSignedIn);
        }
        let guid = session_guid(state.session)?;
        let account_id = state
            .account_id
            .as_deref()
            .ok_or(AppleStoreError::NotSignedIn)?;
        let token = crate::playlist_artwork::upload_playlist_artwork_inner(
            state.client,
            state.session,
            &guid,
            account_id,
            &mut state.cloud_client_info,
            playlist_global_id,
            playlist_name,
            image_path,
        )?;
        checkpoint_state(state.client, state.session, &self.state_path)?;
        Ok(token)
    }

    pub fn set_playlist_cover_recipe(
        &self,
        playlist_global_id: &str,
        playlist_name: &str,
        recipe_id: i32,
        palette_json: Option<&str>,
    ) -> Result<(), AppleStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let state = guard.as_mut().ok_or(AppleStoreError::NotSignedIn)?;
        if state.session.is_null() {
            return Err(AppleStoreError::NotSignedIn);
        }
        crate::playlist_artwork::set_playlist_cover_recipe_inner(
            state.client,
            state.session,
            playlist_global_id,
            playlist_name,
            recipe_id,
            palette_json,
        )?;
        checkpoint_state(state.client, state.session, &self.state_path)?;
        Ok(())
    }

    pub fn upload_profile_artwork(&self, image_path: &Path) -> Result<String, AppleStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let state = guard.as_mut().ok_or(AppleStoreError::NotSignedIn)?;
        if state.session.is_null() {
            return Err(AppleStoreError::NotSignedIn);
        }
        let token = crate::playlist_artwork::upload_profile_artwork_inner(
            state.client,
            state.session,
            image_path,
        )?;
        checkpoint_state(state.client, state.session, &self.state_path)?;
        Ok(token)
    }

    pub fn daap_check_revision(&self) -> Result<u32, AppleStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let state = guard.as_mut().ok_or(AppleStoreError::NotSignedIn)?;
        if state.session.is_null() {
            return Err(AppleStoreError::NotSignedIn);
        }
        let rev = crate::daap::check_revision(state.client, state.session)?;
        checkpoint_state(state.client, state.session, &self.state_path)?;
        Ok(rev)
    }

    pub fn daap_sync_library(
        &self,
        since_revision: u32,
    ) -> Result<crate::daap::DaapLibrarySyncResult, AppleStoreError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppleStoreError::Store("store mutex poisoned".into()))?;
        let state = guard.as_mut().ok_or(AppleStoreError::NotSignedIn)?;
        if state.session.is_null() {
            return Err(AppleStoreError::NotSignedIn);
        }
        let res = crate::daap::sync_library(state.client, state.session, since_revision)?;
        checkpoint_state(state.client, state.session, &self.state_path)?;
        Ok(res)
    }

    pub fn sign_amp_request(
        &self,
        method: &str,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<Vec<(String, String)>, AppleStoreError> {
        let dsid = self
            .inner
            .lock()
            .ok()
            .and_then(|g| g.as_ref().and_then(|s| s.account_id.clone()));
        self.sap_signer
            .sign_amp_request(method, url, headers, body, dsid.as_deref())
    }
}

fn create_client(initial_state: Option<&[u8]>) -> Result<InnerState, AppleStoreError> {
    let mut transport = Box::new(StoreTransport::new().map_err(AppleStoreError::Transport)?);
    let options = aauth_client_options {
        transport: Some(transport_callback),
        observer: None,
        clock: None,
        context: (&mut *transport as *mut StoreTransport).cast(),
    };
    let config = aauth_client_config {
        directory: std::ptr::null(),
        options: &options,
        platform: AAUTH_DEVICE_ANDROID,
        mac_device: std::ptr::null(),
        iphone_device: std::ptr::null(),
        serial_number: std::ptr::null(),
        headers: std::ptr::null(),
        headers_json: std::ptr::null(),
        state: initial_state.map_or(std::ptr::null(), |s| s.as_ptr()),
        state_size: initial_state.map_or(0, |s| s.len()),
    };
    let mut client: *mut aauth_client = std::ptr::null_mut();
    let status = unsafe { aauth_client_create(&config, &mut client) };
    if status != AAUTH_OK || client.is_null() {
        return Err(map_sdk_error(status));
    }
    Ok(InnerState {
        client,
        session: std::ptr::null_mut(),
        _transport: transport,
        playback: None,
        certificate: None,
        account_id: None,
        storefront: None,
        device_guid: None,
        cloud_client_info: None,
    })
}

fn map_sdk_error(status: c_int) -> AppleStoreError {
    let detail = last_error_message();
    match status {
        AAUTH_NETWORK_ERROR => AppleStoreError::Transport(if detail.is_empty() {
            "Could not connect to Apple Store".into()
        } else {
            detail
        }),
        AAUTH_AUTHENTICATION_ERROR => AppleStoreError::Authentication(if detail.is_empty() {
            "Apple Store authentication rejected".into()
        } else {
            detail
        }),
        _ => AppleStoreError::Store(if detail.is_empty() {
            format!("native status {status}")
        } else {
            format!("native status {status}: {detail}")
        }),
    }
}

fn checkpoint_state(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    path: &Path,
) -> Result<(), AppleStoreError> {
    if !session.is_null() {
        let mut plist_buf = Default::default();
        let st_plist = unsafe { aauth_store_session_plist(session, &mut plist_buf) };
        let plist_owned = OwnedBuffer(plist_buf);
        if st_plist != AAUTH_OK {
            return Err(map_sdk_error(st_plist));
        }
        let slice = plist_owned.as_slice();
        let st_set = unsafe {
            aauth_client_set_session_data(client, AAUTH_SESSION_STORE, slice.as_ptr(), slice.len())
        };
        if st_set != AAUTH_OK {
            return Err(map_sdk_error(st_set));
        }
    }
    let mut buf = Default::default();
    let st = unsafe { aauth_client_state(client, &mut buf) };
    let owned = OwnedBuffer(buf);
    if st != AAUTH_OK {
        return Err(map_sdk_error(st));
    }
    write_state(path, owned.as_slice()).map_err(AppleStoreError::Store)?;
    Ok(())
}

fn populate_session_meta(state: &mut InnerState) -> Result<(), AppleStoreError> {
    let mut info_buf = Default::default();
    let st = unsafe { aauth_store_session_info(state.session, &mut info_buf) };
    let info_owned = OwnedBuffer(info_buf);
    if st != AAUTH_OK {
        return Err(map_sdk_error(st));
    }
    let info: Value = serde_json::from_slice(info_owned.as_slice())
        .map_err(|e| AppleStoreError::Store(format!("invalid session info: {e}")))?;
    state.account_id = info
        .get("account_id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    state.storefront = info
        .get("storefront")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    state.device_guid = session_guid(state.session).ok();
    Ok(())
}

fn short_guid(guid: &str) -> String {
    let chars: Vec<char> = guid.chars().collect();
    if chars.len() <= 12 {
        guid.to_owned()
    } else {
        let head: String = chars[..6].iter().collect();
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{head}…{tail}")
    }
}

fn session_request_fields(
    session: *mut aauth_store_session,
) -> Result<(String, String), AppleStoreError> {
    let mut plist_buf = Default::default();
    let st = unsafe { aauth_store_session_plist(session, &mut plist_buf) };
    let owned = OwnedBuffer(plist_buf);
    if st != AAUTH_OK {
        return Err(map_sdk_error(st));
    }
    let val = plist::Value::from_reader(std::io::Cursor::new(owned.as_slice()))
        .map_err(|e| AppleStoreError::Store(format!("invalid session plist: {e}")))?;
    let dict = val
        .as_dictionary()
        .ok_or_else(|| AppleStoreError::Store("session plist missing dict".into()))?;
    let guid = dict
        .get("guid")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let mut user_agent = dict
        .get("user_agent")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    if user_agent.is_none()
        && let Ok(url_c) =
            CString::new("https://play.itunes.apple.com/WebObjects/MZPlay.woa/wa/webPlayback")
    {
        let mut hdr_buf = Default::default();
        let st_h = unsafe { aauth_store_session_headers(session, url_c.as_ptr(), &mut hdr_buf) };
        let hdr_owned = OwnedBuffer(hdr_buf);
        if st_h == AAUTH_OK
            && let Ok(Value::Object(map)) = serde_json::from_slice(hdr_owned.as_slice())
        {
            user_agent = map
                .get("User-Agent")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned);
        }
    }
    let guid =
        guid.ok_or_else(|| AppleStoreError::Store("saved Store session missing guid".into()))?;
    let user_agent = user_agent
        .ok_or_else(|| AppleStoreError::Store("saved Store session missing user_agent".into()))?;
    Ok((guid, user_agent))
}

fn session_guid(session: *mut aauth_store_session) -> Result<String, AppleStoreError> {
    session_request_fields(session).map(|(guid, _)| guid)
}

fn ensure_playback_identity(state: &mut InnerState) -> Result<&StorePlayback, AppleStoreError> {
    if state.playback.is_none() {
        let mut snap_buf = Default::default();
        let st = unsafe { aauth_client_state(state.client, &mut snap_buf) };
        let snap_owned = OwnedBuffer(snap_buf);
        if st != AAUTH_OK {
            return Err(map_sdk_error(st));
        }

        let mut hdr_buf = Default::default();
        let st_hdr = unsafe { aauth_client_store_headers(state.client, &mut hdr_buf) };
        let hdr_owned = OwnedBuffer(hdr_buf);
        if st_hdr != AAUTH_OK {
            return Err(map_sdk_error(st_hdr));
        }
        let store_headers: HashMap<String, String> =
            serde_json::from_slice(hdr_owned.as_slice())
                .map_err(|e| AppleStoreError::Store(format!("invalid store headers: {e}")))?;

        let guid = session_guid(state.session)?;
        let account_id = state
            .account_id
            .as_deref()
            .ok_or(AppleStoreError::NotSignedIn)?;
        let pb =
            StorePlayback::from_device(snap_owned.as_slice(), &guid, account_id, &store_headers)
                .map_err(AppleStoreError::Store)?;
        state.playback = Some(pb);
    }
    Ok(state.playback.as_ref().unwrap())
}

// Decodes Store response bodies while retaining binary plist fields.
fn decode_store_body(raw_body: &[u8]) -> Result<Value, AppleStoreError> {
    let trimmed = raw_body.trim_ascii_start();
    if trimmed.starts_with(b"{") {
        serde_json::from_slice(trimmed)
            .map_err(|e| AppleStoreError::Store(format!("Store returned invalid JSON: {e}")))
    } else {
        let plist: plist::Value = plist::from_bytes(raw_body)
            .map_err(|e| AppleStoreError::Store(format!("Store returned invalid plist: {e}")))?;
        serde_json::to_value(plist)
            .map_err(|e| AppleStoreError::Store(format!("Store returned invalid plist: {e}")))
    }
}

pub(crate) fn collect_store_headers(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    url: &str,
    extra: &[(&str, &str)],
) -> Result<Vec<(String, String)>, AppleStoreError> {
    let mut base_buf = Default::default();
    let st_base = unsafe { aauth_client_store_headers(client, &mut base_buf) };
    let base_owned = OwnedBuffer(base_buf);
    if st_base != AAUTH_OK {
        return Err(map_sdk_error(st_base));
    }
    let base_headers: HashMap<String, String> = serde_json::from_slice(base_owned.as_slice())
        .map_err(|e| AppleStoreError::Store(format!("invalid store headers: {e}")))?;

    let session_headers = fetch_store_session_headers(session, url)?;
    Ok(merge_request_headers(base_headers, session_headers, extra))
}

fn fetch_store_session_headers(
    session: *mut aauth_store_session,
    url: &str,
) -> Result<HashMap<String, String>, AppleStoreError> {
    let try_url = |target: &str| -> Result<HashMap<String, String>, AppleStoreError> {
        let url_c =
            CString::new(target).map_err(|_| AppleStoreError::Store("invalid URL".into()))?;
        let mut hdr_buf = Default::default();
        let st = unsafe { aauth_store_session_headers(session, url_c.as_ptr(), &mut hdr_buf) };
        let hdr_owned = OwnedBuffer(hdr_buf);
        if st != AAUTH_OK {
            return Err(map_sdk_error(st));
        }
        serde_json::from_slice(hdr_owned.as_slice())
            .map_err(|e| AppleStoreError::Store(format!("invalid session headers: {e}")))
    };

    try_url(url).or_else(|_| try_url(crate::cloud_bag::STORE_BAG_URL))
}

fn merge_request_headers(
    base: HashMap<String, String>,
    session: HashMap<String, String>,
    extra: &[(&str, &str)],
) -> Vec<(String, String)> {
    let mut merged: Vec<(String, String)> = Vec::new();
    let mut upsert = |k: String, v: String| {
        if let Some(existing) = merged
            .iter_mut()
            .find(|(ek, _)| ek.eq_ignore_ascii_case(&k))
        {
            *existing = (k, v);
        } else {
            merged.push((k, v));
        }
    };
    for (k, v) in base {
        upsert(k, v);
    }
    for (k, v) in session {
        upsert(k, v);
    }
    for &(k, v) in extra {
        upsert(k.to_owned(), v.to_owned());
    }
    merged
}

pub(crate) fn store_request_raw(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    url: &str,
    method: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<(u16, Vec<u8>), AppleStoreError> {
    let url_c = CString::new(url).map_err(|_| AppleStoreError::Store("invalid URL".into()))?;
    let method_c =
        CString::new(method).map_err(|_| AppleStoreError::Store("invalid HTTP method".into()))?;
    let hdr_map: serde_json::Map<String, Value> = headers
        .iter()
        .map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned())))
        .collect();
    let hdr_json = CString::new(Value::Object(hdr_map).to_string())
        .map_err(|_| AppleStoreError::Store("invalid headers JSON".into()))?;
    let req = aauth_http_request {
        url: url_c.as_ptr(),
        method: method_c.as_ptr(),
        headers_json: hdr_json.as_ptr(),
        body: body.as_ptr(),
        body_size: body.len(),
    };
    let mut resp_buf = Default::default();
    let st = unsafe { aauth_client_store_request(client, session, &req, &mut resp_buf) };
    let owned = OwnedBuffer(resp_buf);
    if st != AAUTH_OK {
        return Err(map_sdk_error(st));
    }
    let wrapper: Value = serde_json::from_slice(owned.as_slice())
        .map_err(|e| AppleStoreError::Store(format!("invalid SDK response: {e}")))?;
    let http_status = wrapper.get("status").and_then(Value::as_i64).unwrap_or(0);
    let status_u16 = u16::try_from(http_status).unwrap_or(0);
    let body_b64 = wrapper.get("body").and_then(Value::as_str).unwrap_or("");
    let raw_body = if body_b64.trim().is_empty() {
        Vec::new()
    } else {
        B64.decode(body_b64.trim())
            .map_err(|e| AppleStoreError::Store(format!("invalid SDK body base64: {e}")))?
    };
    Ok((status_u16, raw_body))
}

fn store_request_json(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    url: &str,
    method: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<Value, AppleStoreError> {
    let (http_status, raw_body) = store_request_raw(client, session, url, method, headers, body)?;
    if http_status != 200 {
        return Err(AppleStoreError::Store(format!(
            "Store returned HTTP {http_status}"
        )));
    }
    let reply = decode_store_body(&raw_body)?;

    if reply.get("customerMessage").and_then(Value::as_str)
        == Some("MZFinance.NoFairplayTokenFailureKey_message")
        || reply.get("errorMessageKey").and_then(Value::as_str) == Some(MISSING_FAIRPLAY_TOKEN)
    {
        return Err(AppleStoreError::Store(format!(
            "Store reported missing FairPlay token ({MISSING_FAIRPLAY_TOKEN})"
        )));
    }
    if reply.get("m-allowed").and_then(Value::as_bool) == Some(false) {
        let extra = format_store_diagnostics(&reply);
        eprintln!("[amuseic-apple-auth] Store declined on {url}: m-allowed=false, {extra}");
        return Err(AppleStoreError::Store(format!(
            "Store declined the request (m-allowed=false, {extra})"
        )));
    }
    for key in ["failureType", "errorCode", "status"] {
        if let Some(val) = reply.get(key) {
            let bad = match val {
                Value::Null => false,
                Value::String(s) => !s.is_empty() && s != "0",
                Value::Number(n) => n.as_i64() != Some(0),
                _ => true,
            };
            if bad {
                let extra = format_store_diagnostics(&reply);
                eprintln!("[amuseic-apple-auth] Store failure on {url}: {extra}");
                return Err(AppleStoreError::Store(format!(
                    "Store reported failure in {key} ({extra})"
                )));
            }
        }
    }
    Ok(reply)
}

fn format_store_diagnostics(reply: &Value) -> String {
    let mut parts: Vec<String> = [
        "failureType",
        "errorCode",
        "status",
        "customerMessage",
        "errorMessageKey",
        "message",
        "errorMessage",
    ]
    .iter()
    .filter_map(|k| {
        reply
            .get(*k)
            .filter(|v| !v.is_null())
            .map(|v| format!("{k}={v}"))
    })
    .collect();
    if let Some(dialog) = reply.get("dialog").and_then(Value::as_object) {
        for k in ["message", "explanation"] {
            if let Some(v) = dialog.get(k).filter(|v| !v.is_null()) {
                parts.push(format!("dialog.{k}={v}"));
            }
        }
    }
    if let Some(obj) = reply.as_object() {
        let keys = obj.keys().cloned().collect::<Vec<_>>().join(",");
        parts.push(format!("keys=[{keys}]"));
    }
    parts.join(", ")
}

fn fetch_fps_certificate() -> Result<Vec<u8>, AppleStoreError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| AppleStoreError::Transport(e.to_string()))?;
    let resp = client
        .get(FPS_CERTIFICATE_URL)
        .send()
        .map_err(|e| AppleStoreError::Transport(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(AppleStoreError::Store(format!(
            "FairPlay certificate returned HTTP {}",
            resp.status()
        )));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| AppleStoreError::Transport(e.to_string()))?
        .to_vec();
    if bytes.is_empty() || bytes.len() > 64 * 1024 || bytes.starts_with(b"<") {
        return Err(AppleStoreError::Store(
            "Invalid FairPlay certificate bundle".into(),
        ));
    }
    Ok(bytes)
}

fn validate_fairplay_request(track_id: &str, key_uri: &str) -> Result<(), AppleStoreError> {
    let trimmed = track_id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 20
        || !trimmed.bytes().all(|b| b.is_ascii_digit())
        || trimmed.parse::<u64>().unwrap_or(0) == 0
    {
        return Err(AppleStoreError::Store(
            "FairPlay requires a non-zero numeric catalog media ID".into(),
        ));
    }
    if !key_uri.starts_with("skd://")
        || key_uri.len() <= "skd://".len()
        || key_uri.len() > 8192
        || !key_uri.is_ascii()
        || key_uri.bytes().any(|b| b.is_ascii_control())
    {
        return Err(AppleStoreError::Store(
            "FairPlay requires a valid SKD key URI".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{AppleStoreError, decode_store_body, merge_request_headers};
    use serde_json::json;
    use std::collections::HashMap;

    fn song_dict(song_id: plist::Value, playlist_url: &str, bytes: &[u8]) -> plist::Value {
        let mut dict = plist::Dictionary::new();
        dict.insert("songId".into(), song_id);
        dict.insert(
            "playlistUrl".into(),
            plist::Value::String(playlist_url.into()),
        );
        dict.insert(
            "fairplayMetadata".into(),
            plist::Value::Data(bytes.to_vec()),
        );
        plist::Value::Dictionary(dict)
    }

    #[test]
    fn xml_plist_body_preserves_data_and_playlist_fields() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>status</key><integer>0</integer>
<key>songList</key><array><dict>
<key>songId</key><integer>1440833098</integer>
<key>playlistUrl</key><string>https://audio.itunes.apple.com/stream/abc.m3u8</string>
<key>fairplayMetadata</key><data>AAECAwQ=</data>
</dict></array>
</dict></plist>"#;

        let reply = decode_store_body(xml).expect("xml plist decoded");
        assert_eq!(reply["status"], json!(0));
        let song = &reply["songList"][0];
        assert_eq!(song["songId"], json!(1440833098u64));
        assert_eq!(
            song["playlistUrl"],
            json!("https://audio.itunes.apple.com/stream/abc.m3u8")
        );
        assert_eq!(song["fairplayMetadata"], json!([0, 1, 2, 3, 4]));
    }

    #[test]
    fn binary_plist_body_preserves_data_bytes() {
        let bytes = [0u8, 1, 2, 3, 4, 255];
        let mut root = plist::Dictionary::new();
        root.insert("status".into(), plist::Value::Integer(0.into()));
        root.insert(
            "songList".into(),
            plist::Value::Array(vec![song_dict(
                plist::Value::String("1234567890".into()),
                "https://audio.itunes.apple.com/stream/xyz.m3u8",
                &bytes,
            )]),
        );
        let mut body = Vec::new();
        plist::Value::Dictionary(root)
            .to_writer_binary(&mut body)
            .unwrap();

        let reply = decode_store_body(&body).expect("binary plist decoded");
        assert_eq!(reply["status"], json!(0));
        let song = &reply["songList"][0];
        assert_eq!(song["songId"], json!("1234567890"));
        assert_eq!(
            song["playlistUrl"],
            json!("https://audio.itunes.apple.com/stream/xyz.m3u8")
        );
        assert_eq!(song["fairplayMetadata"], json!(bytes));
    }

    #[test]
    fn json_body_stays_json() {
        let reply = decode_store_body(
            br#"  {"songId":42,"playlistUrl":"https://audio.itunes.apple.com/stream/q.m3u8"}"#,
        )
        .expect("json decoded");
        assert_eq!(reply["songId"], json!(42));
        assert_eq!(
            reply["playlistUrl"],
            json!("https://audio.itunes.apple.com/stream/q.m3u8")
        );
    }

    #[test]
    fn malformed_json_body_errors() {
        let err = decode_store_body(br#"{"songId":}"#).unwrap_err();
        assert!(
            matches!(err, AppleStoreError::Store(ref msg) if msg.starts_with("Store returned invalid JSON:")),
            "{err:?}"
        );
    }

    #[test]
    fn malformed_plist_body_errors() {
        let err = decode_store_body(b"not a plist").unwrap_err();
        assert!(
            matches!(err, AppleStoreError::Store(ref msg) if msg.starts_with("Store returned invalid plist:")),
            "{err:?}"
        );
    }

    #[test]
    fn merge_request_headers_applies_case_insensitive_precedence() {
        let base = HashMap::from([
            ("User-Agent".into(), "base-ua".into()),
            ("X-Apple-AMD".into(), "amd".into()),
        ]);
        let session = HashMap::from([
            ("user-agent".into(), "session-ua".into()),
            ("X-Dsid".into(), "12345".into()),
        ]);
        let merged = merge_request_headers(
            base,
            session,
            &[("Accept", "application/json"), ("x-dsid", "99999")],
        );
        let find = |name: &str| {
            merged
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(find("User-Agent"), Some("session-ua"));
        assert_eq!(find("X-Apple-AMD"), Some("amd"));
        assert_eq!(find("X-Dsid"), Some("99999"));
        assert_eq!(find("Accept"), Some("application/json"));
        assert_eq!(merged.len(), 4);
    }
}
