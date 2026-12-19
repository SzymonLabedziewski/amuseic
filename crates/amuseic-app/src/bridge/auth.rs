use super::page::mock_playlists_list;
use super::qobject;
use super::state::{
    current_locale, is_mock_auth_enabled, log_error, log_info, mark_session_boot_ready,
    mock_auth_state, mock_pins_state, set_shared_locale, shared_client, shared_controller,
    shared_hls_backend, shared_runtime, shared_storekit, sync_storefront_supported_languages,
};
use amuseic_api::client::AmpClient;
use amuseic_api::endpoints;
use amuseic_api::pins::{self, PinResultStatus, PollConfig};
use amuseic_core::models::PinItem;
use amuseic_musickit::library_store::LibraryDetailKind;
use amuseic_musickit::storekit::{AuthorizationStatus, StoreKit};
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use serde::Deserialize;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};

fn apple_account_2fa_sender() -> &'static Mutex<Option<std::sync::mpsc::Sender<String>>> {
    static TX: OnceLock<Mutex<Option<std::sync::mpsc::Sender<String>>>> = OnceLock::new();
    TX.get_or_init(|| Mutex::new(None))
}

#[derive(Debug, Deserialize)]
struct AuthHelperOutput {
    status: String,
    #[serde(rename = "userToken")]
    user_token: Option<String>,
    restricted: Option<bool>,
    cid: Option<String>,
}

pub struct AuthBridgeRust {
    pub(super) is_authenticated: bool,
    pub(super) authorization_status: i32,
    pub(super) auth_busy: bool,
    pub(super) apple_store_needs_2fa: bool,
    pub(super) auth_error: QString,
    pub(super) storefront: QString,
    pub(super) language: QString,
    pub(super) user_display_name: QString,
    pub(super) user_handle: QString,
    pub(super) user_avatar_url: QString,
    pub(super) has_subscription: bool,
    pub(super) pins_json: QString,
    pub(super) playlists_json: QString,
    pub(super) max_pins_reached: bool,
    pub(super) library_revision: i32,
    pub(super) library_sync_active: bool,
    pub(super) library_sync_stage: QString,
    pub(super) library_sync_progress: f64,
    pub(super) library_sync_completed_steps: i32,
    pub(super) library_sync_total_steps: i32,
    pub(super) library_sync_last_unix: i64,
    pub(super) library_sync_error: QString,
    pub(super) social_profile_editor_json: QString,
    pub(super) social_badging_json: QString,
    pub(super) social_busy: bool,
    pub(super) social_status_message: QString,
    pub(super) social_revision: i32,
    pub(super) social_search_results_json: QString,
    pub(super) social_search_busy: bool,
    pub(super) playlist_search_results_json: QString,
    pub(super) playlist_search_busy: bool,
    pub(super) playlist_edit_busy: bool,
    pub(super) playlist_edit_error: QString,
    pub(super) playlist_edit_revision: i32,
}

impl Default for AuthBridgeRust {
    fn default() -> Self {
        let (sf, lang) = current_locale();
        Self {
            is_authenticated: false,
            authorization_status: AuthorizationStatus::NotDetermined as i32,
            auth_busy: false,
            apple_store_needs_2fa: false,
            auth_error: QString::default(),
            storefront: QString::from(&sf),
            language: QString::from(&lang),
            user_display_name: QString::default(),
            user_handle: QString::default(),
            user_avatar_url: QString::default(),
            has_subscription: false,
            pins_json: QString::from("[]"),
            playlists_json: QString::from("[]"),
            max_pins_reached: false,
            library_revision: 0,
            library_sync_active: false,
            library_sync_stage: QString::from("idle"),
            library_sync_progress: 0.0,
            library_sync_completed_steps: 0,
            library_sync_total_steps: 0,
            library_sync_last_unix: 0,
            library_sync_error: QString::default(),
            social_profile_editor_json: QString::from("{}"),
            social_badging_json: QString::from("{}"),
            social_busy: false,
            social_status_message: QString::default(),
            social_revision: 0,
            social_search_results_json: QString::from("[]"),
            social_search_busy: false,
            playlist_search_results_json: QString::from("[]"),
            playlist_search_busy: false,
            playlist_edit_busy: false,
            playlist_edit_error: QString::default(),
            playlist_edit_revision: 0,
        }
    }
}

impl qobject::AuthBridge {
    pub fn init_session(self: Pin<&mut Self>) {
        let qt_thread = self.qt_thread();
        super::state::register_auth_bridge_thread(qt_thread.clone());
        let client = Arc::clone(shared_client());
        let sk = Arc::clone(shared_storekit());

        shared_runtime().spawn(async move {
            if is_mock_auth_enabled() {
                *mock_auth_state().write().unwrap_or_else(|e| e.into_inner()) = true;
                mark_session_boot_ready();
                let pins = mock_pins_state().read().unwrap_or_else(|e| e.into_inner()).clone();
                let playlists = mock_playlists_list();
                let pins_json = serde_json::to_string(&pins).unwrap_or_else(|_| "[]".into());
                let playlists_json =
                    serde_json::to_string(&playlists).unwrap_or_else(|_| "[]".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_is_authenticated(true);
                    qobj.as_mut()
                        .set_authorization_status(AuthorizationStatus::Authorized as i32);
                    qobj.as_mut().set_user_display_name(QString::from("Apple Account"));
                    qobj.as_mut().set_user_handle(QString::from("@amuseic"));
                    qobj.as_mut().set_user_avatar_url(QString::from(
                        "https://is1-ssl.mzstatic.com/image/thumb/vJ-FAXn5A8y33QNcOF80wg/120x120bb.jpg"
                    ));
                    qobj.as_mut().set_has_subscription(true);
                    qobj.as_mut().set_pins_json(QString::from(&pins_json));
                    qobj.as_mut().set_playlists_json(QString::from(&playlists_json));
                });
                return;
            }

            if let Ok(dev) = client.developer_token(false).await {
                sk.set_developer_token(dev).await;
                shared_controller().record_online_checkin();
            }
            let status = sk.authorization_status().await;
            let ut = sk.user_token().await;
            let (_, lang) = current_locale();

            if let Some(tok) = ut.filter(|_| status.is_authorized()) {
                let sf = sk.storefront_country_code().await;
                set_shared_locale(&sf, &lang);
                client.set_user_token(Some(tok)).await;
                sync_storefront_supported_languages(&client).await;
                let (eff_sf, eff_lang) = current_locale();
                shared_controller().set_locale(&eff_sf, &eff_lang).await;
                mark_session_boot_ready();
                shared_controller().resume_pending_offline_redownloads();
                let cached_playlists_json = super::state::shared_library_store()
                    .playlists_items()
                    .and_then(|items| serde_json::to_string(&items).ok());
                super::library_sync::spawn_library_sync(false);

                let sf_imm = sf.clone();
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_is_authenticated(true);
                    qobj.as_mut().set_authorization_status(status as i32);
                    qobj.as_mut().set_storefront(QString::from(&sf_imm));
                    if let Some(json) = cached_playlists_json {
                        qobj.as_mut().set_playlists_json(QString::from(&json));
                    }
                });

                let (cur_sf, lang) = current_locale();
                let (summary, pins_res, playlists_res, badging_res) = tokio::join!(
                    sk.me(),
                    pins::get_library_pins(&client, &lang),
                    endpoints::fetch_library_all_playlists(&client, &lang),
                    endpoints::fetch_resolved_social_badging_map(&client, &cur_sf, &lang, false),
                );
                let summary = summary.ok();
                let pins = pins_res.unwrap_or_default();
                let playlists = playlists_res
                    .ok()
                    .and_then(|p| p.shelves.into_iter().next())
                    .map(|s| s.items)
                    .unwrap_or_default();
                if !playlists.is_empty() {
                    super::state::shared_library_store().save_playlists(playlists.clone());
                }
                let social_badging = match badging_res {
                    Ok(v) => v,
                    Err(e) => {
                        log_error("social", &format!("Social badging fetch failed: {e}"));
                        serde_json::json!({})
                    }
                };
                let active_status = sk.authorization_status().await;
                let sf_after = sk.storefront_country_code().await;
                set_shared_locale(&sf_after, &lang);

                let pins_json = serde_json::to_string(&pins).unwrap_or_else(|_| "[]".into());
                let playlists_json =
                    serde_json::to_string(&playlists).unwrap_or_else(|_| "[]".into());
                let social_badging_json =
                    serde_json::to_string(&social_badging).unwrap_or_else(|_| "{}".into());
                let is_auth = active_status.is_authorized();

                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_is_authenticated(is_auth);
                    qobj.as_mut().set_authorization_status(active_status as i32);
                    qobj.as_mut().set_storefront(QString::from(&sf_after));
                    if let Some(s) = summary {
                        qobj.as_mut()
                            .set_user_display_name(QString::from(&s.display_name));
                        qobj.as_mut().set_user_handle(QString::from(&s.handle));
                        qobj.as_mut().set_user_avatar_url(QString::from(&s.avatar_url));
                        qobj.as_mut().set_has_subscription(s.subscription_active);
                    }
                    qobj.as_mut().set_pins_json(QString::from(&pins_json));
                    qobj.as_mut()
                        .set_playlists_json(QString::from(&playlists_json));
                    qobj.as_mut()
                        .set_social_badging_json(QString::from(&social_badging_json));
                });
            } else {
                mark_session_boot_ready();
            }
        });
    }

    pub fn sign_in_apple_account(
        mut self: Pin<&mut Self>,
        email: &QString,
        password: &QString,
        otp: &QString,
    ) {
        let email = email.to_string();
        let password = password.to_string();
        let mut initial_otp = Some(otp.to_string().trim().to_owned()).filter(|s| !s.is_empty());
        if email.trim().is_empty() || password.is_empty() {
            self.as_mut().set_auth_error(QString::from(
                "Apple Account email and password are required.",
            ));
            return;
        }
        self.as_mut().set_auth_busy(true);
        self.as_mut().set_apple_store_needs_2fa(false);
        self.as_mut().set_auth_error(QString::default());

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        if let Ok(mut slot) = apple_account_2fa_sender().lock() {
            *slot = Some(tx);
        }

        let qt_thread = self.qt_thread();
        let qt_for_2fa = qt_thread.clone();
        let client = Arc::clone(shared_client());
        let sk = Arc::clone(shared_storekit());

        shared_runtime().spawn(async move {
            let store = Arc::clone(shared_hls_backend().apple_store());
            let store_login = Arc::clone(&store);
            let login_res = tokio::task::spawn_blocking(move || {
                store_login.login(&email, &password, move || {
                    if let Some(code) = initial_otp.take() {
                        return Some(code);
                    }
                    eprintln!("[amuseic-auth] Apple Account 2FA code requested");
                    let _ = qt_for_2fa.queue(|mut qobj| {
                        qobj.as_mut().set_apple_store_needs_2fa(true);
                    });
                    rx.recv().ok()
                })
            })
            .await
            .unwrap_or_else(|e| {
                Err(amuseic_apple_auth::AppleStoreError::Store(format!(
                    "Apple Account task panicked: {e}"
                )))
            });

            if let Ok(mut slot) = apple_account_2fa_sender().lock() {
                *slot = None;
            }
            let _ = qt_thread.queue(|mut qobj| {
                qobj.as_mut().set_apple_store_needs_2fa(false);
            });

            let (_account_id, storefront) = match login_res {
                Ok(meta) => meta,
                Err(err) => {
                    eprintln!("[amuseic-auth] Apple Account login failed: {err}");
                    queue_auth_error(qt_thread, err.to_string());
                    return;
                }
            };

            shared_hls_backend()
                .fairplay_cdm()
                .set_apple_store(Some(Arc::clone(&store)));

            let dev_tok = match client.developer_token(false).await {
                Ok(t) if !t.is_empty() => t,
                Ok(_) => {
                    queue_auth_error(qt_thread, "Empty Apple Music developer token".into());
                    return;
                }
                Err(e) => {
                    queue_auth_error(qt_thread, format!("Developer token error: {e}"));
                    return;
                }
            };
            sk.set_developer_token(&dev_tok).await;

            let store_tok = Arc::clone(&store);
            let dev_for_tok = dev_tok.clone();
            let token_res =
                tokio::task::spawn_blocking(move || store_tok.exchange_music_token(&dev_for_tok))
                    .await
                    .unwrap_or_else(|e| {
                        Err(amuseic_apple_auth::AppleStoreError::Store(format!(
                            "Music token exchange panicked: {e}"
                        )))
                    });

            let music_token = match token_res {
                Ok(t) => t,
                Err(err) => {
                    queue_auth_error(qt_thread, err.to_string());
                    return;
                }
            };

            let sf_opt = storefront.as_deref().map(str::to_ascii_lowercase);
            match sk
                .apply_credentials(&music_token, None, None, sf_opt.as_deref())
                .await
            {
                Ok(_) => hydrate_after_auth(client, sk, qt_thread).await,
                Err(e) => queue_auth_error(qt_thread, e.to_string()),
            }
        });
    }

    pub fn submit_apple_account_2fa(mut self: Pin<&mut Self>, code: &QString) {
        let trimmed = code.to_string().trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        self.as_mut().set_apple_store_needs_2fa(false);
        if let Ok(mut slot) = apple_account_2fa_sender().lock()
            && let Some(tx) = slot.take()
        {
            let _ = tx.send(trimmed);
        }
    }

    pub fn cancel_apple_account_2fa(mut self: Pin<&mut Self>) {
        self.as_mut().set_apple_store_needs_2fa(false);
        self.as_mut().set_auth_busy(false);
        if let Ok(mut slot) = apple_account_2fa_sender().lock() {
            slot.take();
        }
    }

    pub fn launch_oauth_sign_in(mut self: Pin<&mut Self>) {
        self.as_mut().set_auth_busy(true);
        self.as_mut().set_auth_error(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        let sk = Arc::clone(shared_storekit());

        shared_runtime().spawn(async move {
            let dev_tok = client.developer_token(false).await.unwrap_or_default();
            sk.set_developer_token(&dev_tok).await;
            let auth_url = sk.authorize_url().await;

            let helper_res =
                tokio::task::spawn_blocking(move || run_auth_helper(&auth_url, &dev_tok))
                    .await
                    .unwrap_or_else(|e| Err(format!("Auth helper task panicked: {e}")));

            match helper_res {
                Ok(out) if out.status == "authorized" => {
                    if let Some(token) = out.user_token {
                        match sk
                            .apply_credentials(&token, out.restricted, out.cid.as_deref(), None)
                            .await
                        {
                            Ok(_) => {
                                hydrate_after_auth(client, sk, qt_thread).await;
                            }
                            Err(e) => {
                                queue_auth_error(qt_thread, e.to_string());
                            }
                        }
                    } else {
                        queue_auth_error(qt_thread, "Sign-in returned empty user token".into());
                    }
                }
                Ok(out) => {
                    let msg = match out.status.as_str() {
                        "declined" => "Sign in was declined.",
                        "unavailable" => "Apple Music authorization is currently unavailable.",
                        _ => "",
                    };
                    let msg = msg.to_owned();
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut().set_auth_busy(false);
                        qobj.as_mut().set_auth_error(QString::from(&msg));
                    });
                }
                Err(err) => queue_auth_error(qt_thread, err),
            }
        });
    }

    pub fn import_user_token(mut self: Pin<&mut Self>, token: &QString, storefront: &QString) {
        let tok_str = token.to_string().trim().to_owned();
        let sf_str = storefront.to_string().trim().to_ascii_lowercase();
        if tok_str.is_empty() {
            self.as_mut()
                .set_auth_error(QString::from("Please enter a valid Media User Token."));
            return;
        }
        self.as_mut().set_auth_busy(true);
        self.as_mut().set_auth_error(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        let sk = Arc::clone(shared_storekit());

        shared_runtime().spawn(async move {
            let dev_tok = client.developer_token(false).await.unwrap_or_default();
            sk.set_developer_token(&dev_tok).await;
            let sf_opt = (!sf_str.is_empty()).then_some(sf_str.as_str());
            match sk.apply_credentials(&tok_str, None, None, sf_opt).await {
                Ok(_) => hydrate_after_auth(client, sk, qt_thread).await,
                Err(e) => queue_auth_error(qt_thread, e.to_string()),
            }
        });
    }

    pub fn sign_out(mut self: Pin<&mut Self>) {
        self.as_mut().set_auth_busy(true);
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        let sk = Arc::clone(shared_storekit());

        shared_runtime().spawn(async move {
            *mock_auth_state().write().unwrap_or_else(|e| e.into_inner()) = false;
            let _ = shared_hls_backend().apple_store().logout();
            shared_hls_backend().fairplay_cdm().set_apple_store(None);
            sk.revoke_user_token().await;
            client.set_user_token(None).await;
            // Invalidate a running sync first so it cannot save after the clear.
            super::library_sync::reset_library_sync();
            crate::library_cache::clear_library_snapshots();
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut().set_auth_busy(false);
                qobj.as_mut().set_is_authenticated(false);
                qobj.as_mut()
                    .set_authorization_status(AuthorizationStatus::NotDetermined as i32);
                qobj.as_mut().set_user_display_name(QString::default());
                qobj.as_mut().set_user_handle(QString::default());
                qobj.as_mut().set_user_avatar_url(QString::default());
                qobj.as_mut().set_has_subscription(false);
                qobj.as_mut().set_pins_json(QString::from("[]"));
                qobj.as_mut().set_playlists_json(QString::from("[]"));
                qobj.as_mut().set_social_badging_json(QString::from("{}"));
                qobj.as_mut()
                    .set_social_profile_editor_json(QString::from("{}"));
                qobj.as_mut().set_social_status_message(QString::default());
                qobj.as_mut()
                    .set_social_search_results_json(QString::from("[]"));
                qobj.as_mut().set_social_search_busy(false);
                log_info("auth", "Signed out");
            });
        });
    }

    pub fn set_locale(mut self: Pin<&mut Self>, storefront: &QString, language: &QString) {
        let sf = storefront.to_string().trim().to_ascii_lowercase();
        let lang = language.to_string().trim().to_owned();
        if sf.is_empty() {
            return;
        }
        let effective_lang = if lang.is_empty() {
            "en-GB".to_owned()
        } else {
            lang
        };
        set_shared_locale(&sf, &effective_lang);
        let (eff_sf, eff_lang) = current_locale();
        self.as_mut().set_storefront(QString::from(&eff_sf));
        self.as_mut().set_language(QString::from(&eff_lang));

        let sk = Arc::clone(shared_storekit());
        let client = Arc::clone(shared_client());
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            sk.set_storefront_country_code(&eff_sf).await;
            client.clear_cache().await;
            ctrl.set_locale(&eff_sf, &eff_lang).await;
        });
    }

    pub fn refresh_pins(self: Pin<&mut Self>) {
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            if *mock_auth_state().read().unwrap_or_else(|e| e.into_inner()) {
                let pins = mock_pins_state()
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let json = serde_json::to_string(&pins).unwrap_or_else(|_| "[]".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_pins_json(QString::from(&json));
                });
                return;
            }
            let (_, lang) = current_locale();
            if let Ok(pins) = pins::get_library_pins(&client, &lang).await {
                let json = serde_json::to_string(&pins).unwrap_or_else(|_| "[]".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_pins_json(QString::from(&json));
                });
            }
        });
    }

    pub fn pin_item(self: Pin<&mut Self>, item_id: &QString) {
        let id = item_id.to_string();
        if id.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            if *mock_auth_state().read().unwrap_or_else(|e| e.into_inner()) {
                let mut pins = mock_pins_state().write().unwrap_or_else(|e| e.into_inner());
                if pins.len() >= 6 {
                    let json = serde_json::to_string(&*pins).unwrap_or_else(|_| "[]".into());
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut().set_pins_json(QString::from(&json));
                        qobj.as_mut().set_max_pins_reached(true);
                    });
                    return;
                }
                if !pins.iter().any(|p| p.id == id) {
                    let next_pos = pins.len() + 1;
                    pins.push(PinItem {
                        id: id.clone(),
                        kind: "albums".into(),
                        title: format!("Pinned {id}"),
                        subtitle: "Library".into(),
                        artwork_url: String::new(),
                        route_path: format!("/album/{id}"),
                        default_action: "play".into(),
                        can_edit: true,
                        is_explicit: false,
                        position_id: format!("pos-{next_pos}"),
                    });
                }
                let json = serde_json::to_string(&*pins).unwrap_or_else(|_| "[]".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_pins_json(QString::from(&json));
                    log_info("pins", "Pinned to Library");
                });
                return;
            }
            let (_, lang) = current_locale();
            match pins::add_library_pin(&client, &lang, &id, PollConfig::default()).await {
                Ok(res) => {
                    let json = serde_json::to_string(&res.pins).unwrap_or_else(|_| "[]".into());
                    let max = res.status == PinResultStatus::MaxPins;
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut().set_pins_json(QString::from(&json));
                        if max {
                            qobj.as_mut().set_max_pins_reached(true);
                        } else {
                            log_info("pins", "Pinned to Library");
                        }
                    });
                }
                Err(e) => log_error("pins", &format!("Pin failed: {e}")),
            }
        });
    }

    pub fn unpin_item(self: Pin<&mut Self>, item_id: &QString) {
        let id = item_id.to_string();
        if id.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            if *mock_auth_state().read().unwrap_or_else(|e| e.into_inner()) {
                let mut pins = mock_pins_state().write().unwrap_or_else(|e| e.into_inner());
                pins.retain(|p| p.id != id);
                let json = serde_json::to_string(&*pins).unwrap_or_else(|_| "[]".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_pins_json(QString::from(&json));
                    log_info("pins", "Unpinned");
                });
                return;
            }
            let (_, lang) = current_locale();
            match pins::delete_library_pin(&client, &lang, &id, PollConfig::default()).await {
                Ok(res) => {
                    let json = serde_json::to_string(&res.pins).unwrap_or_else(|_| "[]".into());
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut().set_pins_json(QString::from(&json));
                        log_info("pins", "Unpinned");
                    });
                }
                Err(e) => log_error("pins", &format!("Unpin failed: {e}")),
            }
        });
    }

    pub fn move_pin(self: Pin<&mut Self>, item_id: &QString, after_id: &QString) {
        let id = item_id.to_string();
        let after = after_id.to_string();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let after_opt = (!after.is_empty()).then_some(after.as_str());
            if let Ok(res) =
                pins::move_library_pin(&client, &lang, &id, after_opt, PollConfig::default()).await
            {
                let json = serde_json::to_string(&res.pins).unwrap_or_else(|_| "[]".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_pins_json(QString::from(&json));
                });
            }
        });
    }

    pub fn update_pin_action(self: Pin<&mut Self>, item_id: &QString, action: &QString) {
        let id = item_id.to_string();
        let act = action.to_string();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            if let Ok(res) =
                pins::update_library_pin_action(&client, &lang, &id, &act, PollConfig::default())
                    .await
            {
                let json = serde_json::to_string(&res.pins).unwrap_or_else(|_| "[]".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_pins_json(QString::from(&json));
                });
            }
        });
    }

    pub fn add_to_library(self: Pin<&mut Self>, kind: &QString, id: &QString) {
        let kind_s = normalize_catalog_type(&kind.to_string());
        let id_s = id.to_string();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match endpoints::add_to_library(&client, &lang, &kind_s, &id_s).await {
                Ok(()) => {
                    queue_library_toast(&qt_thread, "Amuseic.Library.Added");
                    queue_library_mutated(qt_thread, "Added to Library".into());
                    super::library_sync::spawn_library_sync_after_add();
                }
                Err(e) => log_error("library", &format!("Could not add to Library: {e}")),
            }
        });
    }

    pub fn delete_from_library(self: Pin<&mut Self>, kind: &QString, id: &QString) {
        let kind_s = kind.to_string();
        let ids: Vec<String> = id
            .to_string()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if ids.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            let mut removed = false;
            let mut failed = 0usize;
            for id_s in &ids {
                match endpoints::delete_from_library(&client, &sf, &lang, &kind_s, id_s).await {
                    Ok(()) => {
                        super::state::shared_library_store().remove_item_locally(id_s);
                        removed = true;
                    }
                    Err(e) => {
                        failed += 1;
                        log_error("library", &format!("Could not remove {id_s}: {e}"));
                    }
                }
            }
            if !removed {
                return;
            }
            let store = super::state::shared_library_store();
            // A track's album_id may be the catalog id, so drop cached album pages that could list it.
            if kind_s.contains("song") {
                store.invalidate_details_of_kind(LibraryDetailKind::Album);
            }
            if failed == 0 {
                queue_library_toast(&qt_thread, "Amuseic.Library.Removed");
            }
            queue_library_mutated(qt_thread, "Removed from Library".into());
            super::library_sync::spawn_library_sync(false);
        });
    }

    pub fn toggle_favorite(self: Pin<&mut Self>, kind: &QString, id: &QString, favorited: bool) {
        let kind_s = kind.to_string();
        let id_s = id.to_string();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match endpoints::set_favorite(&client, &lang, &kind_s, &id_s, favorited).await {
                Ok(()) => {
                    super::state::shared_library_store()
                        .invalidate_detail(LibraryDetailKind::Album, &id_s);
                    super::state::shared_library_store()
                        .invalidate_detail(LibraryDetailKind::Playlist, &id_s);
                    queue_library_mutated(
                        qt_thread,
                        if favorited {
                            "Favourited".into()
                        } else {
                            "Removed Favourite".into()
                        },
                    );
                }
                Err(e) => log_error("library", &format!("Favourite update failed: {e}")),
            }
        });
    }

    pub fn suggest_less(self: Pin<&mut Self>, kind: &QString, id: &QString) {
        let kind_s = kind.to_string();
        let id_s = id.to_string();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match endpoints::set_rating(&client, &lang, &kind_s, &id_s, Some(-1)).await {
                Ok(()) => log_info("ratings", "Updated preference: suggest less like this"),
                Err(e) => log_error("ratings", &format!("Could not update preference: {e}")),
            }
        });
    }

    pub fn add_to_playlist(
        self: Pin<&mut Self>,
        playlist_id: &QString,
        track_id: &QString,
        track_kind: &QString,
    ) {
        let pid = playlist_id.to_string();
        let tkind = track_kind.to_string();
        let id_strings: Vec<String> = track_id
            .to_string()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if id_strings.is_empty() {
            log_error("library", "Add to Playlist failed: no track ids");
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let ids: Vec<&str> = id_strings.iter().map(String::as_str).collect();
            match endpoints::add_to_playlist(&client, &lang, &pid, &ids, &tkind).await {
                Ok(()) => {
                    super::state::shared_library_store()
                        .invalidate_detail(LibraryDetailKind::Playlist, &pid);
                    queue_library_mutated(qt_thread, "Added to Playlist".into());
                }
                Err(e) => log_error("library", &format!("Add to Playlist failed: {e}")),
            }
        });
    }

    pub fn undo_suggest_less(self: Pin<&mut Self>, kind: &QString, id: &QString) {
        let kind_s = kind.to_string();
        let id_s = id.to_string();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match endpoints::set_rating(&client, &lang, &kind_s, &id_s, None).await {
                Ok(()) => log_info("ratings", "Cleared suggest-less preference"),
                Err(e) => log_error("ratings", &format!("Could not undo suggest less: {e}")),
            }
        });
    }

    pub fn create_playlist_with_item(
        self: Pin<&mut Self>,
        name: &QString,
        description: &QString,
        track_id: &QString,
        track_kind: &QString,
    ) {
        let pl_name = name.to_string().trim().to_owned();
        if pl_name.is_empty() {
            return;
        }
        let pl_desc = description.to_string();
        let tid = track_id.to_string();
        let tkind = track_kind.to_string();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match endpoints::create_playlist(&client, &lang, &pl_name, &pl_desc, false).await {
                Ok(val) => {
                    let new_pid = val
                        .pointer("/data/0/id")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    if !new_pid.is_empty()
                        && !tid.is_empty()
                        && let Err(e) = endpoints::add_to_playlist(
                            &client,
                            &lang,
                            &new_pid,
                            &[tid.as_str()],
                            &tkind,
                        )
                        .await
                    {
                        log_error(
                            "library",
                            &format!("Created playlist but failed to add item: {e}"),
                        );
                    }
                    if let Ok(pl_page) =
                        endpoints::fetch_library_all_playlists(&client, &lang).await
                    {
                        let items: Vec<amuseic_core::models::LockupItem> =
                            pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                        super::state::shared_library_store().save_playlists(items.clone());
                        let pl_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
                        let _ = qt_thread.queue(move |mut qobj| {
                            qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                        });
                    }
                    super::state::shared_library_store()
                        .invalidate_details_of_kind(LibraryDetailKind::PlaylistFolder);
                    queue_library_mutated(qt_thread, format!("Created playlist “{pl_name}”"));
                }
                Err(e) => log_error("library", &format!("Create playlist failed: {e}")),
            }
        });
    }

    pub fn remove_from_playlist(self: Pin<&mut Self>, playlist_id: &QString, track_ids: &QString) {
        let pid = playlist_id.to_string();
        let id_strings: Vec<String> = track_ids
            .to_string()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if pid.is_empty() || id_strings.is_empty() {
            return;
        }
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let ids: Vec<&str> = id_strings.iter().map(String::as_str).collect();
            match amuseic_api::extended_endpoints::remove_library_playlist_tracks(
                &client, &lang, &pid, &ids,
            )
            .await
            {
                Ok(()) => {
                    super::state::shared_library_store()
                        .invalidate_detail(LibraryDetailKind::Playlist, &pid);
                    log_info("library", "Removed track(s) from playlist");
                }
                Err(e) => log_error("library", &format!("Remove from playlist failed: {e}")),
            }
        });
    }

    pub fn update_playlist(
        self: Pin<&mut Self>,
        playlist_id: &QString,
        name: &QString,
        description: &QString,
        is_public: bool,
    ) {
        let pid = playlist_id.to_string().trim().to_owned();
        let pl_name = name.to_string().trim().to_owned();
        if pid.is_empty() || pl_name.is_empty() {
            return;
        }
        let pl_desc = description.to_string();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::update_library_playlist(
                &client,
                &lang,
                &pid,
                Some(&pl_name),
                Some(&pl_desc),
                Some(is_public),
            )
            .await
            {
                Ok(_) => {
                    super::state::shared_library_store()
                        .invalidate_detail(LibraryDetailKind::Playlist, &pid);
                    client
                        .invalidate_cache_containing("/me/library/playlist-folders")
                        .await;
                    client
                        .invalidate_cache_containing("/me/library/playlists")
                        .await;
                    client.invalidate_cache_containing(&pid).await;
                    if let Ok(pl_page) =
                        endpoints::fetch_library_all_playlists(&client, &lang).await
                    {
                        let items: Vec<amuseic_core::models::LockupItem> =
                            pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                        super::state::shared_library_store().save_playlists(items.clone());
                        let pl_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
                        let _ = qt_thread.queue(move |mut qobj| {
                            qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                        });
                    }
                    queue_library_mutated(qt_thread, format!("Updated playlist “{pl_name}”"));
                }
                Err(e) => log_error("library", &format!("Update playlist failed: {e}")),
            }
        });
    }

    pub fn upload_playlist_artwork(
        self: Pin<&mut Self>,
        playlist_id: &QString,
        playlist_name: &QString,
        image_path: &QString,
    ) {
        let pid = playlist_id.to_string().trim().to_owned();
        let pl_name = playlist_name.to_string().trim().to_owned();
        let raw_path = image_path.to_string().trim().to_owned();
        if pid.is_empty() || raw_path.is_empty() {
            return;
        }
        let local_path = resolve_local_file_path(&raw_path);
        log_info("library", &format!("Uploading playlist artwork for {pid}…"));
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let store = Arc::clone(shared_hls_backend().apple_store());
            if !store.is_signed_in() {
                log_error(
                    "library",
                    "Playlist cover upload requires an active Apple Account Store session",
                );
                return;
            }
            let pid_bg = pid.clone();
            let name_bg = pl_name.clone();
            let upload_res = tokio::task::spawn_blocking(move || {
                store.upload_playlist_artwork(&pid_bg, &name_bg, &local_path)
            })
            .await
            .unwrap_or_else(|e| {
                Err(amuseic_apple_auth::AppleStoreError::Store(format!(
                    "Artwork upload task panicked: {e}"
                )))
            });

            match upload_res {
                Ok(token) => {
                    super::state::shared_library_store()
                        .invalidate_detail(LibraryDetailKind::Playlist, &pid);
                    client
                        .invalidate_cache_containing("/me/library/playlist-folders")
                        .await;
                    client
                        .invalidate_cache_containing("/me/library/playlists")
                        .await;
                    client.invalidate_cache_containing(&pid).await;
                    let (_, lang) = current_locale();
                    if let Ok(pl_page) =
                        endpoints::fetch_library_all_playlists(&client, &lang).await
                    {
                        let items: Vec<amuseic_core::models::LockupItem> =
                            pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                        super::state::shared_library_store().save_playlists(items.clone());
                        let pl_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
                        let _ = qt_thread.queue(move |mut qobj| {
                            qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                        });
                    }
                    queue_library_mutated(
                        qt_thread,
                        format!("Updated playlist artwork (token={token})"),
                    );
                }
                Err(e) => log_error("library", &format!("Playlist artwork upload failed: {e}")),
            }
        });
    }

    pub fn set_playlist_cover_recipe(
        self: Pin<&mut Self>,
        playlist_id: &QString,
        playlist_name: &QString,
        recipe_id: i32,
        palette_json: &QString,
    ) {
        let pid = playlist_id.to_string().trim().to_owned();
        let pl_name = playlist_name.to_string().trim().to_owned();
        let palette_bg = palette_json.to_string();
        if pid.is_empty() {
            return;
        }
        log_info(
            "library",
            &format!("Applying playlist cover preset ({recipe_id}) for {pid}…"),
        );
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let store = Arc::clone(shared_hls_backend().apple_store());
            if !store.is_signed_in() {
                log_error(
                    "library",
                    "Playlist cover preset requires an active Apple Account Store session",
                );
                return;
            }
            let pid_bg = pid.clone();
            let name_bg = pl_name.clone();
            let res = tokio::task::spawn_blocking(move || {
                let palette_opt = (!palette_bg.trim().is_empty()).then_some(palette_bg.as_str());
                store.set_playlist_cover_recipe(&pid_bg, &name_bg, recipe_id, palette_opt)
            })
            .await
            .unwrap_or_else(|e| {
                Err(amuseic_apple_auth::AppleStoreError::Store(format!(
                    "Cover preset task panicked: {e}"
                )))
            });

            match res {
                Ok(()) => {
                    // Apple renders preset covers asynchronously after DAAP containers/edit.
                    let (_, lang) = current_locale();
                    let mut has_artwork = false;
                    for delay_secs in [0u64, 2, 3, 5] {
                        if delay_secs > 0 {
                            tokio::time::sleep(std::time::Duration::from_secs(delay_secs)).await;
                        }
                        super::state::shared_library_store()
                            .invalidate_detail(LibraryDetailKind::Playlist, &pid);
                        client
                            .invalidate_cache_containing("/me/library/playlist-folders")
                            .await;
                        client
                            .invalidate_cache_containing("/me/library/playlists")
                            .await;
                        client.invalidate_cache_containing(&pid).await;
                        if let Ok(pl_page) =
                            endpoints::fetch_library_all_playlists(&client, &lang).await
                        {
                            let items: Vec<amuseic_core::models::LockupItem> =
                                pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                            has_artwork = playlist_has_artwork(&items, &pid);
                            super::state::shared_library_store().save_playlists(items.clone());
                            let pl_json =
                                serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
                            let _ = qt_thread.queue(move |mut qobj| {
                                qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                            });
                        }
                        if delay_secs == 0 || has_artwork {
                            queue_library_mutated(
                                qt_thread.clone(),
                                format!("Updated playlist cover preset ({recipe_id})"),
                            );
                        }
                        if has_artwork {
                            break;
                        }
                    }
                }
                Err(e) => log_error("library", &format!("Playlist cover preset failed: {e}")),
            }
        });
    }

    pub fn clear_playlist_edit_error(mut self: Pin<&mut Self>) {
        self.as_mut().set_playlist_edit_error(QString::default());
    }

    pub fn prepare_cropped_artwork_path(&self) -> QString {
        let ts_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("amuseic-playlist-crop-{pid}-{ts_ms}.png"));
        QString::from(path.to_string_lossy().as_ref())
    }

    pub fn save_playlist_edits(
        mut self: Pin<&mut Self>,
        playlist_id: &QString,
        title: &QString,
        description: &QString,
        is_public: bool,
        metadata_changed: bool,
        cover_mode: &QString,
        image_path: &QString,
        recipe_id: i32,
        palette_json: &QString,
    ) {
        let pid = playlist_id.to_string().trim().to_owned();
        let pl_name = title.to_string().trim().to_owned();
        let pl_desc = description.to_string();
        let mode = cover_mode.to_string().trim().to_owned();
        let raw_path = image_path.to_string().trim().to_owned();
        let palette_bg = palette_json.to_string();

        if pid.is_empty() || pl_name.is_empty() {
            return;
        }
        if !metadata_changed && mode != "custom" && mode != "preset" {
            let next = self.as_ref().playlist_edit_revision.wrapping_add(1);
            self.as_mut().set_playlist_edit_error(QString::default());
            self.as_mut().set_playlist_edit_busy(false);
            self.as_mut().set_playlist_edit_revision(next);
            return;
        }

        self.as_mut().set_playlist_edit_busy(true);
        self.as_mut().set_playlist_edit_error(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());

        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();

            if metadata_changed
                && let Err(e) = amuseic_api::extended_endpoints::update_library_playlist(
                    &client,
                    &lang,
                    &pid,
                    Some(&pl_name),
                    Some(&pl_desc),
                    Some(is_public),
                )
                .await
            {
                queue_playlist_edit_error(qt_thread, format!("Update playlist failed: {e}"));
                return;
            }

            if mode == "custom" && !raw_path.is_empty() {
                let local_path = resolve_local_file_path(&raw_path);
                let store = Arc::clone(shared_hls_backend().apple_store());
                if !store.is_signed_in() {
                    cleanup_temp_cropped_artwork(&local_path);
                    queue_playlist_edit_error(
                        qt_thread,
                        "Playlist cover upload requires an active Apple Account Store session"
                            .into(),
                    );
                    return;
                }
                log_info("library", &format!("Uploading playlist artwork for {pid}…"));
                let pid_bg = pid.clone();
                let name_bg = pl_name.clone();
                let path_for_upload = local_path.clone();
                let upload_res = tokio::task::spawn_blocking(move || {
                    store.upload_playlist_artwork(&pid_bg, &name_bg, &path_for_upload)
                })
                .await
                .unwrap_or_else(|e| {
                    Err(amuseic_apple_auth::AppleStoreError::Store(format!(
                        "Artwork upload task panicked: {e}"
                    )))
                });
                cleanup_temp_cropped_artwork(&local_path);
                match upload_res {
                    Ok(token) => log_info(
                        "library",
                        &format!("Updated playlist artwork (token={token})"),
                    ),
                    Err(e) => {
                        queue_playlist_edit_error(
                            qt_thread,
                            format!("Playlist artwork upload failed: {e}"),
                        );
                        return;
                    }
                }
            } else if mode == "preset" {
                let store = Arc::clone(shared_hls_backend().apple_store());
                if !store.is_signed_in() {
                    queue_playlist_edit_error(
                        qt_thread,
                        "Playlist cover preset requires an active Apple Account Store session"
                            .into(),
                    );
                    return;
                }
                log_info(
                    "library",
                    &format!("Applying playlist cover preset ({recipe_id}) for {pid}…"),
                );
                let pid_bg = pid.clone();
                let name_bg = pl_name.clone();
                let res = tokio::task::spawn_blocking(move || {
                    let palette_opt =
                        (!palette_bg.trim().is_empty()).then_some(palette_bg.as_str());
                    store.set_playlist_cover_recipe(&pid_bg, &name_bg, recipe_id, palette_opt)
                })
                .await
                .unwrap_or_else(|e| {
                    Err(amuseic_apple_auth::AppleStoreError::Store(format!(
                        "Cover preset task panicked: {e}"
                    )))
                });
                if let Err(e) = res {
                    queue_playlist_edit_error(
                        qt_thread,
                        format!("Playlist cover preset failed: {e}"),
                    );
                    return;
                }
            }

            super::state::shared_library_store()
                .invalidate_detail(LibraryDetailKind::Playlist, &pid);
            client
                .invalidate_cache_containing("/me/library/playlist-folders")
                .await;
            client
                .invalidate_cache_containing("/me/library/playlists")
                .await;
            client.invalidate_cache_containing(&pid).await;

            let mut has_artwork = false;
            let mut refreshed_playlists_json: Option<String> = None;
            if let Ok(pl_page) = endpoints::fetch_library_all_playlists(&client, &lang).await {
                let items: Vec<amuseic_core::models::LockupItem> =
                    pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                has_artwork = playlist_has_artwork(&items, &pid);
                super::state::shared_library_store().save_playlists(items.clone());
                refreshed_playlists_json = serde_json::to_string(&items).ok();
            }

            let qt_done = qt_thread.clone();
            let _ = qt_done.queue(move |mut qobj| {
                if let Some(pl_json) = refreshed_playlists_json {
                    qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                }
                qobj.as_mut().set_playlist_edit_busy(false);
                qobj.as_mut().set_playlist_edit_error(QString::default());
                let next_edit = qobj.as_ref().playlist_edit_revision.wrapping_add(1);
                qobj.as_mut().set_playlist_edit_revision(next_edit);
                let next_lib = qobj.as_ref().library_revision.wrapping_add(1);
                qobj.as_mut().set_library_revision(next_lib);
            });
            log_info("library", &format!("Saved playlist edits for “{pl_name}”"));

            // Apple renders preset covers asynchronously after DAAP containers/edit.
            if mode == "preset" && !has_artwork {
                for delay_secs in [2u64, 3, 5] {
                    tokio::time::sleep(std::time::Duration::from_secs(delay_secs)).await;
                    super::state::shared_library_store()
                        .invalidate_detail(LibraryDetailKind::Playlist, &pid);
                    client
                        .invalidate_cache_containing("/me/library/playlist-folders")
                        .await;
                    client
                        .invalidate_cache_containing("/me/library/playlists")
                        .await;
                    client.invalidate_cache_containing(&pid).await;
                    if let Ok(pl_page) =
                        endpoints::fetch_library_all_playlists(&client, &lang).await
                    {
                        let items: Vec<amuseic_core::models::LockupItem> =
                            pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                        let ready = playlist_has_artwork(&items, &pid);
                        super::state::shared_library_store().save_playlists(items.clone());
                        let pl_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
                        let _ = qt_thread.queue(move |mut qobj| {
                            qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                        });
                        if ready {
                            queue_library_mutated(
                                qt_thread.clone(),
                                format!("Refreshed playlist cover preset ({recipe_id})"),
                            );
                            break;
                        }
                    }
                }
            }
        });
    }

    pub fn reorder_playlist_tracks(
        self: Pin<&mut Self>,
        playlist_id: &QString,
        from_index: i32,
        to_index: i32,
    ) {
        let pid = playlist_id.to_string().trim().to_owned();
        if pid.is_empty() || from_index < 0 || to_index < 0 || from_index == to_index {
            return;
        }
        let from_idx = from_index as usize;
        let to_idx = to_index as usize;
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::fetch_library_playlist_track_ids(
                &client, &lang, &pid,
            )
            .await
            {
                Ok(mut items) => {
                    if from_idx >= items.len() || to_idx >= items.len() {
                        return;
                    }
                    let moved = items.remove(from_idx);
                    items.insert(to_idx, moved);
                    let pairs: Vec<(&str, &str)> = items
                        .iter()
                        .map(|(id, kind)| (id.as_str(), kind.as_str()))
                        .collect();
                    match amuseic_api::extended_endpoints::reorder_library_playlist_tracks(
                        &client, &lang, &pid, &pairs,
                    )
                    .await
                    {
                        Ok(_) => {
                            super::state::shared_library_store()
                                .invalidate_detail(LibraryDetailKind::Playlist, &pid);
                            queue_library_mutated(qt_thread, "Reordered playlist tracks".into());
                        }
                        Err(e) => log_error("library", &format!("Reorder playlist failed: {e}")),
                    }
                }
                Err(e) => log_error(
                    "library",
                    &format!("Fetch playlist track IDs for reorder failed: {e}"),
                ),
            }
        });
    }

    pub fn replace_playlist_tracks(
        self: Pin<&mut Self>,
        playlist_id: &QString,
        tracks_json: &QString,
    ) {
        let pid = playlist_id.to_string().trim().to_owned();
        let raw = tracks_json.to_string();
        if pid.is_empty() {
            return;
        }
        #[derive(Deserialize)]
        struct TrackRef {
            id: String,
            #[serde(default)]
            kind: String,
        }
        let parsed: Vec<TrackRef> = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                log_error(
                    "library",
                    &format!("Invalid tracks_json for replace_playlist_tracks: {e}"),
                );
                return;
            }
        };
        let owned_pairs: Vec<(String, String)> = parsed
            .into_iter()
            .filter(|t| !t.id.trim().is_empty())
            .map(|t| {
                let id = t.id.trim().to_owned();
                let kind = match t.kind.trim() {
                    "library-songs" | "library-music-videos" | "songs" | "music-videos" => {
                        t.kind.trim().to_owned()
                    }
                    _ => {
                        if id.starts_with("i.") {
                            "library-songs".to_owned()
                        } else {
                            "songs".to_owned()
                        }
                    }
                };
                (id, kind)
            })
            .collect();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let pairs: Vec<(&str, &str)> = owned_pairs
                .iter()
                .map(|(id, kind)| (id.as_str(), kind.as_str()))
                .collect();
            match amuseic_api::extended_endpoints::reorder_library_playlist_tracks(
                &client, &lang, &pid, &pairs,
            )
            .await
            {
                Ok(_) => {
                    super::state::shared_library_store()
                        .invalidate_detail(LibraryDetailKind::Playlist, &pid);
                    queue_library_mutated(qt_thread, "Updated playlist tracks".into());
                }
                Err(e) => log_error("library", &format!("Replace playlist tracks failed: {e}")),
            }
        });
    }

    pub fn delete_playlist(self: Pin<&mut Self>, playlist_id: &QString) {
        let pid = playlist_id.to_string().trim().to_owned();
        if pid.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::delete_library_playlist(&client, &lang, &pid)
                .await
            {
                Ok(()) => {
                    let store = super::state::shared_library_store();
                    store.remove_item_locally(&pid);
                    store.invalidate_detail(LibraryDetailKind::Playlist, &pid);
                    store.invalidate_details_of_kind(LibraryDetailKind::PlaylistFolder);
                    if let Ok(pl_page) =
                        endpoints::fetch_library_all_playlists(&client, &lang).await
                    {
                        let items: Vec<amuseic_core::models::LockupItem> =
                            pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                        store.save_playlists(items.clone());
                        let pl_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
                        let _ = qt_thread.queue(move |mut qobj| {
                            qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                        });
                    }
                    queue_library_mutated(qt_thread, "Deleted playlist".into());
                }
                Err(e) => log_error("library", &format!("Delete playlist failed: {e}")),
            }
        });
    }

    pub fn search_playlist_add_tracks(mut self: Pin<&mut Self>, term: &QString) {
        let query = term.to_string().trim().to_owned();
        if query.is_empty() {
            self.as_mut().set_playlist_search_busy(false);
            self.as_mut()
                .set_playlist_search_results_json(QString::from("[]"));
            return;
        }
        self.as_mut().set_playlist_search_busy(true);
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            let json_str = match amuseic_api::extended_endpoints::search_songs_for_playlist(
                &client, &sf, &lang, &query,
            )
            .await
            {
                Ok(val) => serde_json::to_string(&val).unwrap_or_else(|_| "[]".into()),
                Err(e) => {
                    log_error("library", &format!("Playlist add-songs search failed: {e}"));
                    "[]".to_owned()
                }
            };
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut()
                    .set_playlist_search_results_json(QString::from(&json_str));
                qobj.as_mut().set_playlist_search_busy(false);
            });
        });
    }

    pub fn clear_playlist_search(mut self: Pin<&mut Self>) {
        self.as_mut().set_playlist_search_busy(false);
        self.as_mut()
            .set_playlist_search_results_json(QString::from("[]"));
    }

    pub fn move_playlist_to_folder(
        self: Pin<&mut Self>,
        playlist_id: &QString,
        folder_id: &QString,
    ) {
        let pid = playlist_id.to_string().trim().to_owned();
        let fid = folder_id.to_string().trim().to_owned();
        if pid.is_empty() || fid.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::move_library_playlist_to_folder(
                &client, &lang, &pid, &fid,
            )
            .await
            {
                Ok(_) => {
                    super::state::shared_library_store()
                        .invalidate_details_of_kind(LibraryDetailKind::PlaylistFolder);
                    if let Ok(pl_page) =
                        endpoints::fetch_library_all_playlists(&client, &lang).await
                    {
                        let items: Vec<amuseic_core::models::LockupItem> =
                            pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                        super::state::shared_library_store().save_playlists(items.clone());
                        let pl_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
                        let _ = qt_thread.queue(move |mut qobj| {
                            qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                        });
                    }
                    queue_library_mutated(qt_thread, "Moved playlist to folder".into());
                }
                Err(e) => log_error("library", &format!("Move playlist to folder failed: {e}")),
            }
        });
    }

    pub fn create_playlist_folder(self: Pin<&mut Self>, name: &QString) {
        let folder_name = name.to_string().trim().to_owned();
        if folder_name.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::create_library_playlist_folder(
                &client,
                &lang,
                &folder_name,
            )
            .await
            {
                Ok(_) => {
                    if let Ok(pl_page) =
                        endpoints::fetch_library_all_playlists(&client, &lang).await
                    {
                        let items: Vec<amuseic_core::models::LockupItem> =
                            pl_page.shelves.into_iter().flat_map(|s| s.items).collect();
                        let pl_json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
                        let _ = qt_thread.queue(move |mut qobj| {
                            qobj.as_mut().set_playlists_json(QString::from(&pl_json));
                        });
                    }
                    queue_library_mutated(qt_thread, format!("Created folder “{folder_name}”"));
                }
                Err(e) => log_error("library", &format!("Create playlist folder failed: {e}")),
            }
        });
    }

    pub fn update_notification_settings(
        self: Pin<&mut Self>,
        artists_and_shows: bool,
        friends: bool,
    ) {
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            if let Err(e) = amuseic_api::extended_endpoints::update_notification_settings(
                &client,
                &lang,
                artists_and_shows,
                friends,
            )
            .await
            {
                log_error(
                    "settings",
                    &format!("Update notification settings failed: {e}"),
                );
            }
        });
    }

    pub fn follow_social_profile(mut self: Pin<&mut Self>, profile_id: &QString, follow: bool) {
        let pid = profile_id.to_string();
        if pid.is_empty() {
            return;
        }
        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let res = if follow {
                amuseic_api::extended_endpoints::follow_social_profiles(
                    &client,
                    &lang,
                    &[pid.as_str()],
                )
                .await
            } else {
                amuseic_api::extended_endpoints::unfollow_social_profile(&client, &lang, &pid).await
            };
            match res {
                Ok(()) => {
                    client.invalidate_cache_containing("/social").await;
                    queue_social_mutated(
                        qt_thread,
                        if follow {
                            "Followed profile".into()
                        } else {
                            "Unfollowed profile".into()
                        },
                    );
                }
                Err(e) => {
                    queue_social_error(qt_thread, format!("Social follow update failed: {e}"))
                }
            }
        });
    }

    pub fn cancel_follow_request(mut self: Pin<&mut Self>, profile_id: &QString) {
        let pid = profile_id.to_string();
        if pid.is_empty() {
            return;
        }
        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::cancel_follow_request(&client, &lang, &pid).await
            {
                Ok(()) => {
                    client.invalidate_cache_containing("/social").await;
                    queue_social_mutated(qt_thread, "Cancelled follow request".into());
                }
                Err(e) => {
                    queue_social_error(qt_thread, format!("Cancel follow request failed: {e}"))
                }
            }
        });
    }

    pub fn accept_follow_request(mut self: Pin<&mut Self>, profile_id: &QString) {
        let pid = profile_id.to_string();
        if pid.is_empty() {
            return;
        }
        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::accept_follow_request(&client, &lang, &pid).await
            {
                Ok(()) => {
                    client.invalidate_cache_containing("/social").await;
                    queue_social_mutated(qt_thread, "Accepted follow request".into());
                }
                Err(e) => {
                    queue_social_error(qt_thread, format!("Accept follow request failed: {e}"))
                }
            }
        });
    }

    pub fn accept_all_follow_requests(mut self: Pin<&mut Self>, profile_ids_json: &QString) {
        let ids: Vec<String> = serde_json::from_str::<Vec<String>>(&profile_ids_json.to_string())
            .unwrap_or_default()
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect();
        if ids.is_empty() {
            return;
        }
        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
            match amuseic_api::extended_endpoints::accept_follow_requests_batch(
                &client, &lang, &refs,
            )
            .await
            {
                Ok(()) => {
                    client.invalidate_cache_containing("/social").await;
                    queue_social_mutated(qt_thread, "Accepted all follow requests".into());
                }
                Err(e) => {
                    queue_social_error(qt_thread, format!("Accept all follow requests failed: {e}"))
                }
            }
        });
    }

    pub fn reject_follow_request(mut self: Pin<&mut Self>, profile_id: &QString) {
        let pid = profile_id.to_string();
        if pid.is_empty() {
            return;
        }
        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::reject_follow_request(&client, &lang, &pid).await
            {
                Ok(()) => {
                    client.invalidate_cache_containing("/social").await;
                    queue_social_mutated(qt_thread, "Declined follow request".into());
                }
                Err(e) => {
                    queue_social_error(qt_thread, format!("Decline follow request failed: {e}"))
                }
            }
        });
    }

    pub fn remove_follower(mut self: Pin<&mut Self>, profile_id: &QString) {
        let pid = profile_id.to_string();
        if pid.is_empty() {
            return;
        }
        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::remove_follower(&client, &lang, &pid).await {
                Ok(()) => {
                    client.invalidate_cache_containing("/social").await;
                    queue_social_mutated(qt_thread, "Removed follower".into());
                }
                Err(e) => queue_social_error(qt_thread, format!("Remove follower failed: {e}")),
            }
        });
    }

    pub fn block_social_profile(mut self: Pin<&mut Self>, profile_id: &QString, block: bool) {
        let pid = profile_id.to_string();
        if pid.is_empty() {
            return;
        }
        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let res = if block {
                amuseic_api::extended_endpoints::block_social_profile(&client, &lang, &pid).await
            } else {
                amuseic_api::extended_endpoints::unblock_social_profile(&client, &lang, &pid).await
            };
            match res {
                Ok(()) => {
                    client.invalidate_cache_containing("/social").await;
                    queue_social_mutated(
                        qt_thread,
                        if block {
                            "Blocked profile".into()
                        } else {
                            "Unblocked profile".into()
                        },
                    );
                }
                Err(e) => queue_social_error(qt_thread, format!("Social block update failed: {e}")),
            }
        });
    }

    pub fn remove_recommended_friend(mut self: Pin<&mut Self>, profile_id: &QString) {
        let pid = profile_id.to_string();
        if pid.is_empty() {
            return;
        }
        self.as_mut().set_social_busy(true);
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match amuseic_api::extended_endpoints::remove_recommended_friend(&client, &lang, &pid)
                .await
            {
                Ok(()) => {
                    client.invalidate_cache_containing("/social").await;
                    queue_social_mutated(qt_thread, "Removed recommended friend".into());
                }
                Err(e) => {
                    queue_social_error(qt_thread, format!("Remove recommended friend failed: {e}"))
                }
            }
        });
    }

    pub fn refresh_social_badging(self: Pin<&mut Self>, force_refresh: bool) {
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            if let Ok(map) =
                endpoints::fetch_resolved_social_badging_map(&client, &sf, &lang, force_refresh)
                    .await
            {
                let json = serde_json::to_string(&map).unwrap_or_else(|_| "{}".into());
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().set_social_badging_json(QString::from(&json));
                });
            }
        });
    }

    pub fn search_social_profiles(mut self: Pin<&mut Self>, term: &QString) {
        let query = term.to_string().trim().to_owned();
        if query.is_empty() {
            self.as_mut().set_social_search_busy(false);
            self.as_mut()
                .set_social_search_results_json(QString::from("[]"));
            return;
        }
        self.as_mut().set_social_search_busy(true);
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            let json_str = match amuseic_api::extended_endpoints::search_social_profiles(
                &client, &sf, &lang, &query,
            )
            .await
            {
                Ok(val) => serde_json::to_string(&val).unwrap_or_else(|_| "[]".into()),
                Err(e) => {
                    log_error("social", &format!("Social profile search failed: {e}"));
                    "[]".to_owned()
                }
            };
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut()
                    .set_social_search_results_json(QString::from(&json_str));
                qobj.as_mut().set_social_search_busy(false);
            });
        });
    }

    pub fn clear_social_search(mut self: Pin<&mut Self>) {
        self.as_mut().set_social_search_busy(false);
        self.as_mut()
            .set_social_search_results_json(QString::from("[]"));
    }

    pub fn load_social_profile_editor(mut self: Pin<&mut Self>) {
        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            match endpoints::fetch_social_profile_editor_data(&client, &lang).await {
                Ok(val) => {
                    let json = serde_json::to_string(&val).unwrap_or_else(|_| "{}".into());
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut()
                            .set_social_profile_editor_json(QString::from(&json));
                        qobj.as_mut().set_social_busy(false);
                    });
                }
                Err(e) => {
                    queue_social_error(qt_thread, format!("Could not load profile editor: {e}"))
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_social_profile(
        mut self: Pin<&mut Self>,
        name: &QString,
        handle: &QString,
        is_private: bool,
        hide_listening_to: bool,
        shared_playlist_ids_json: &QString,
        avatar_mode: &QString,
        avatar_image_path: &QString,
    ) {
        let clean_name = name.to_string().trim().to_owned();
        let clean_handle = handle.to_string().trim().trim_start_matches('@').to_owned();
        let shared_ids: Vec<String> =
            serde_json::from_str(&shared_playlist_ids_json.to_string()).unwrap_or_default();
        let mode = avatar_mode.to_string().trim().to_owned();
        let raw_avatar_path = avatar_image_path.to_string().trim().to_owned();

        self.as_mut().set_social_busy(true);
        self.as_mut().set_social_status_message(QString::default());
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        shared_runtime().spawn(async move {
            let (_, lang) = current_locale();
            let mut attrs = serde_json::Map::new();
            if !clean_name.is_empty() {
                attrs.insert("name".into(), serde_json::Value::String(clean_name.clone()));
            }
            if !clean_handle.is_empty() {
                attrs.insert(
                    "handle".into(),
                    serde_json::Value::String(clean_handle.clone()),
                );
            }
            attrs.insert("isPrivate".into(), serde_json::Value::Bool(is_private));

            if mode == "upload" && !raw_avatar_path.is_empty() {
                let local_path = resolve_local_file_path(&raw_avatar_path);
                let store = Arc::clone(shared_hls_backend().apple_store());
                if !store.is_signed_in() {
                    cleanup_temp_cropped_artwork(&local_path);
                    queue_social_error(
                        qt_thread,
                        "Profile photo upload requires an active Apple Account Store session"
                            .into(),
                    );
                    return;
                }
                let path_for_upload = local_path.clone();
                let upload_res = tokio::task::spawn_blocking(move || {
                    store.upload_profile_artwork(&path_for_upload)
                })
                .await
                .unwrap_or_else(|e| {
                    Err(amuseic_apple_auth::AppleStoreError::Store(format!(
                        "Profile photo upload task panicked: {e}"
                    )))
                });
                cleanup_temp_cropped_artwork(&local_path);
                match upload_res {
                    Ok(token) => {
                        attrs.insert("artworkToken".into(), serde_json::Value::String(token));
                    }
                    Err(e) => {
                        queue_social_error(qt_thread, format!("Profile photo upload failed: {e}"));
                        return;
                    }
                }
            } else if mode == "remove" {
                // Apple Music clears the profile avatar when artworkToken is a single space.
                attrs.insert("artworkToken".into(), serde_json::Value::String(" ".into()));
            }

            if let Err(e) = amuseic_api::extended_endpoints::update_me_social_profile(
                &client,
                &lang,
                serde_json::Value::Object(attrs),
                false,
            )
            .await
            {
                let raw_err = e.to_string();
                let mut err_msg = format!("Could not update profile: {raw_err}");
                if raw_err.to_ascii_lowercase().contains("handle")
                    && let Ok(sug) =
                        amuseic_api::extended_endpoints::fetch_suggested_handles(&client, &lang)
                            .await
                    && let Some(alt) = sug
                        .pointer("/results/suggestedHandles/0")
                        .and_then(serde_json::Value::as_str)
                {
                    err_msg = format!("Handle unavailable. Try @{alt}");
                }
                queue_social_error(qt_thread, err_msg);
                return;
            }

            // Apple Music rejects `hideListeningTo` when bundled with other profile attributes (40007).
            if let Err(e) = amuseic_api::extended_endpoints::update_me_social_profile(
                &client,
                &lang,
                serde_json::json!({ "hideListeningTo": hide_listening_to }),
                false,
            )
            .await
            {
                queue_social_error(
                    qt_thread,
                    format!("Updated profile, but Listening To setting failed: {e}"),
                );
                return;
            }

            let id_refs: Vec<&str> = shared_ids.iter().map(String::as_str).collect();
            if let Err(e) =
                amuseic_api::extended_endpoints::update_shared_playlists(&client, &lang, &id_refs)
                    .await
            {
                queue_social_error(
                    qt_thread,
                    format!("Updated profile, but shared playlists failed: {e}"),
                );
                return;
            }

            client.invalidate_cache_containing("/social").await;
            let updated_avatar = if mode == "remove" {
                Some(String::new())
            } else if mode == "upload" {
                endpoints::fetch_social_profile_editor_data(&client, &lang)
                    .await
                    .ok()
                    .and_then(|v| {
                        v.get("artwork_url")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned)
                    })
            } else {
                None
            };

            let _ = qt_thread.queue(move |mut qobj| {
                if !clean_name.is_empty() {
                    qobj.as_mut()
                        .set_user_display_name(QString::from(&clean_name));
                }
                if !clean_handle.is_empty() {
                    qobj.as_mut().set_user_handle(QString::from(&clean_handle));
                }
                if let Some(avatar_url) = updated_avatar {
                    qobj.as_mut()
                        .set_user_avatar_url(QString::from(&avatar_url));
                }
                qobj.as_mut().set_social_busy(false);
                qobj.as_mut()
                    .set_social_status_message(QString::from("Profile updated"));
                let next = qobj.as_ref().social_revision.wrapping_add(1);
                qobj.as_mut().set_social_revision(next);
            });
            log_info("social", "Updated social profile");
        });
    }

    pub fn clear_max_pins_warning(mut self: Pin<&mut Self>) {
        self.as_mut().set_max_pins_reached(false);
    }

    pub fn sync_library_now(self: Pin<&mut Self>) {
        super::state::register_auth_bridge_thread(self.qt_thread());
        super::library_sync::spawn_library_sync(true);
    }
}

async fn hydrate_after_auth(
    client: Arc<AmpClient>,
    sk: Arc<StoreKit>,
    qt_thread: cxx_qt::CxxQtThread<qobject::AuthBridge>,
) {
    super::state::register_auth_bridge_thread(qt_thread.clone());
    if let Some(tok) = sk.user_token().await {
        client.set_user_token(Some(tok)).await;
    }
    let summary = sk.me().await.ok();
    let (_, lang) = current_locale();
    let sf = sk.storefront_country_code().await;
    set_shared_locale(&sf, &lang);
    // A fresh sign-in may be a different account: drop the cached library and
    // build this account's snapshot from scratch.
    super::library_sync::reset_library_sync();
    crate::library_cache::clear_library_snapshots();
    super::library_sync::spawn_library_sync(true);
    sync_storefront_supported_languages(&client).await;
    let (sf, lang) = current_locale();
    shared_controller().set_locale(&sf, &lang).await;
    let pins = pins::get_library_pins(&client, &lang)
        .await
        .unwrap_or_default();
    let playlists = endpoints::fetch_library_all_playlists(&client, &lang)
        .await
        .ok()
        .and_then(|p| p.shelves.into_iter().next())
        .map(|s| s.items)
        .unwrap_or_default();
    if !playlists.is_empty() {
        super::state::shared_library_store().save_playlists(playlists.clone());
    }
    let status = sk.authorization_status().await;

    let social_badging = endpoints::fetch_resolved_social_badging_map(&client, &sf, &lang, false)
        .await
        .unwrap_or_else(|_| serde_json::json!({}));
    let pins_json = serde_json::to_string(&pins).unwrap_or_else(|_| "[]".into());
    let playlists_json = serde_json::to_string(&playlists).unwrap_or_else(|_| "[]".into());
    let social_badging_json =
        serde_json::to_string(&social_badging).unwrap_or_else(|_| "{}".into());
    let is_auth = status.is_authorized();

    let _ = qt_thread.queue(move |mut qobj| {
        qobj.as_mut().set_auth_busy(false);
        qobj.as_mut().set_auth_error(QString::default());
        qobj.as_mut().set_is_authenticated(is_auth);
        qobj.as_mut().set_authorization_status(status as i32);
        qobj.as_mut().set_storefront(QString::from(&sf));
        if let Some(s) = summary {
            qobj.as_mut()
                .set_user_display_name(QString::from(&s.display_name));
            qobj.as_mut().set_user_handle(QString::from(&s.handle));
            qobj.as_mut()
                .set_user_avatar_url(QString::from(&s.avatar_url));
            qobj.as_mut().set_has_subscription(s.subscription_active);
        }
        qobj.as_mut().set_pins_json(QString::from(&pins_json));
        qobj.as_mut()
            .set_playlists_json(QString::from(&playlists_json));
        qobj.as_mut()
            .set_social_badging_json(QString::from(&social_badging_json));
        log_info("auth", "Signed in");
    });
}

fn queue_auth_error(qt_thread: cxx_qt::CxxQtThread<qobject::AuthBridge>, msg: String) {
    log_error("auth", &msg);
    let _ = qt_thread.queue(move |mut qobj| {
        qobj.as_mut().set_auth_busy(false);
        qobj.as_mut().set_auth_error(QString::from(&msg));
    });
}

fn queue_library_toast(qt_thread: &cxx_qt::CxxQtThread<qobject::AuthBridge>, key: &'static str) {
    let _ = qt_thread.queue(move |mut qobj| {
        qobj.as_mut().library_toast(QString::from(key));
    });
}

fn queue_library_mutated(qt_thread: cxx_qt::CxxQtThread<qobject::AuthBridge>, msg: String) {
    log_info("library", &msg);
    let _ = qt_thread.queue(move |mut qobj| {
        let next = qobj.as_ref().library_revision.wrapping_add(1);
        qobj.as_mut().set_library_revision(next);
    });
}

fn queue_social_mutated(qt_thread: cxx_qt::CxxQtThread<qobject::AuthBridge>, msg: String) {
    log_info("social", &msg);
    let _ = qt_thread.queue(move |mut qobj| {
        qobj.as_mut().set_social_busy(false);
        qobj.as_mut().set_social_status_message(QString::default());
        let next = qobj.as_ref().social_revision.wrapping_add(1);
        qobj.as_mut().set_social_revision(next);
    });
}

fn queue_social_error(qt_thread: cxx_qt::CxxQtThread<qobject::AuthBridge>, msg: String) {
    log_error("social", &msg);
    let _ = qt_thread.queue(move |mut qobj| {
        qobj.as_mut().set_social_busy(false);
        qobj.as_mut().set_social_status_message(QString::from(&msg));
    });
}

fn normalize_catalog_type(kind: &str) -> String {
    match kind {
        "library-albums" => "albums".into(),
        "library-songs" => "songs".into(),
        "library-playlists" => "playlists".into(),
        "library-music-videos" => "music-videos".into(),
        other => other.to_owned(),
    }
}

fn resolve_local_file_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let stripped =
            if cfg!(windows) && rest.starts_with('/') && rest.as_bytes().get(2) == Some(&b':') {
                &rest[1..]
            } else {
                rest
            };
        let mut out = Vec::with_capacity(stripped.len());
        let bytes = stripped.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%'
                && i + 2 < bytes.len()
                && let (Some(hi), Some(lo)) = (
                    (bytes[i + 1] as char).to_digit(16),
                    (bytes[i + 2] as char).to_digit(16),
                )
            {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        }
        return PathBuf::from(String::from_utf8_lossy(&out).into_owned());
    }
    PathBuf::from(trimmed)
}

fn locate_auth_helper_bin() -> Option<PathBuf> {
    let bin_name = format!("amuseic-auth-helper{}", std::env::consts::EXE_SUFFIX);
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let candidate = dir.join(&bin_name);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

fn run_auth_helper(auth_url: &str, dev_token: &str) -> Result<AuthHelperOutput, String> {
    let output = if let Some(bin) = locate_auth_helper_bin() {
        let mut cmd = Command::new(bin);
        cmd.args(["--url", auth_url, "--dev-token", dev_token]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.output()
            .map_err(|e| format!("Failed to spawn amuseic-auth-helper: {e}"))?
    } else {
        let mut cmd = Command::new("cargo");
        cmd.args([
            "run",
            "-q",
            "-p",
            "amuseic-auth-helper",
            "--",
            "--url",
            auth_url,
            "--dev-token",
            dev_token,
        ]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.output()
            .map_err(|e| format!("Failed to run amuseic-auth-helper: {e}"))?
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let last_line = stdout
        .lines()
        .rev()
        .find(|l| l.trim().starts_with('{'))
        .ok_or_else(|| {
            let stderr = String::from_utf8_lossy(&output.stderr);
            format!("Auth helper exited without JSON payload: {stderr}")
        })?;
    serde_json::from_str::<AuthHelperOutput>(last_line.trim())
        .map_err(|e| format!("Invalid auth helper JSON: {e}"))
}

fn queue_playlist_edit_error(qt_thread: cxx_qt::CxxQtThread<qobject::AuthBridge>, msg: String) {
    log_error("library", &msg);
    let _ = qt_thread.queue(move |mut qobj| {
        qobj.as_mut().set_playlist_edit_busy(false);
        qobj.as_mut().set_playlist_edit_error(QString::from(&msg));
    });
}

fn cleanup_temp_cropped_artwork(path: &std::path::Path) {
    let temp_dir = std::env::temp_dir();
    let is_temp_crop = path.parent() == Some(temp_dir.as_path())
        && path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("amuseic-playlist-crop-"));
    if is_temp_crop {
        let _ = std::fs::remove_file(path);
    }
}

fn playlist_has_artwork(items: &[amuseic_core::models::LockupItem], playlist_id: &str) -> bool {
    for item in items {
        if item.id == playlist_id {
            return !item.artwork_url.trim().is_empty();
        }
        if !item.children.is_empty() && playlist_has_artwork(&item.children, playlist_id) {
            return true;
        }
    }
    false
}
