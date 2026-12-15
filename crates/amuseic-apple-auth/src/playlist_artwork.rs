use crate::client::{AppleStoreError, collect_store_headers, store_request_raw};
use crate::ffi::{aauth_client, aauth_store_session};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Duration;

pub(crate) const STORE_BAG_URL: &str = "https://init.itunes.apple.com/bag.xml?ix=5";
const DAAP_SUPPORTED_FEATURES: &str = "1643";
const MAX_ARTWORK_BYTES: usize = 25 * 1024 * 1024;
const MAX_WORK_ORDER_ATTEMPTS: usize = 5;
const MAX_UPLOAD_RESPONSE_ATTEMPTS: usize = 6;

#[derive(Debug, Clone)]
pub(crate) struct CloudBagUrls {
    pub cloud_add_computer: String,
    pub daap_base_url: String,
    pub cloud_assets_update: String,
}

#[derive(Debug, Clone)]
struct WorkOrder {
    upload_url: String,
    headers: Vec<(String, String)>,
    response_data: Option<plist::Value>,
}

#[derive(Debug, Clone, Copy)]
struct PlaylistDaapContext {
    session_id: u32,
    db_id: u32,
    revision: u32,
    item_id: u32,
    cloud_id: i64,
    has_active_cover_recipe: bool,
}

pub(crate) fn upload_playlist_artwork_inner(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    guid: &str,
    account_id: &str,
    cached_cloud_info: &mut Option<(String, String)>,
    playlist_global_id: &str,
    playlist_name: &str,
    image_path: &Path,
) -> Result<String, AppleStoreError> {
    let image_bytes = read_and_validate_artwork(image_path)?;
    let dsid = parse_dsid(account_id)?;

    let bag = resolve_cloud_bag_urls(client, session)?;
    let (cuid, troveid) = ensure_cloud_client_info(
        client,
        session,
        &bag.cloud_add_computer,
        guid,
        cached_cloud_info,
    )?;

    let daap_ctx = resolve_playlist_daap_context(
        client,
        session,
        &bag.daap_base_url,
        playlist_global_id,
        playlist_name,
    )?;

    // Clearing an active cover recipe with version "0.0" is required before uploading custom artwork.
    if daap_ctx.has_active_cover_recipe {
        send_cover_artwork_recipe_edit(
            client,
            session,
            &bag.daap_base_url,
            daap_ctx,
            COVER_RECIPE_CUSTOM_ARTWORK_JSON,
        )?;
    }

    upload_artwork_bytes_with_ctx(
        client,
        session,
        &bag,
        &cuid,
        &troveid,
        dsid,
        daap_ctx.cloud_id,
        &image_bytes,
    )
}

pub(crate) fn set_playlist_cover_recipe_inner(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    playlist_global_id: &str,
    playlist_name: &str,
    recipe_id: i32,
    palette_json: Option<&str>,
) -> Result<(), AppleStoreError> {
    let recipe_json = build_cover_artwork_recipe_json(recipe_id, palette_json)?;

    let bag = resolve_cloud_bag_urls(client, session)?;
    let ctx = resolve_playlist_daap_context(
        client,
        session,
        &bag.daap_base_url,
        playlist_global_id,
        playlist_name,
    )?;

    // Prebuilt recipes only send ajAR; calling cloud-assets-update would mark the playlist as custom artwork.
    send_cover_artwork_recipe_edit(client, session, &bag.daap_base_url, ctx, &recipe_json)
}

pub(crate) fn upload_profile_artwork_inner(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    image_path: &Path,
) -> Result<String, AppleStoreError> {
    let image_bytes = read_and_validate_artwork(image_path)?;
    let bag_val = fetch_store_bag_plist(client, session)?;
    let upload_url = extract_profile_image_uploader_url(&bag_val)?;

    let is_jpeg = image_bytes.starts_with(&[0xFF, 0xD8, 0xFF]);
    let content_type = if is_jpeg { "image/jpeg" } else { "image/png" };
    let filename = if is_jpeg {
        "photo_upload.jpg"
    } else {
        "photo_upload.png"
    };
    // Bypass aauth_client_store_request because vendor/apple-auth caps request bodies at 1 MiB.
    let headers = collect_store_headers(
        client,
        session,
        &upload_url,
        &[
            ("Content-Type", content_type),
            ("X-Original-Filename", filename),
            ("Accept", "application/json"),
        ],
    )?;
    let (status, body) = post_profile_artwork_bytes(&upload_url, &headers, &image_bytes)?;
    if !(200..300).contains(&status) {
        return Err(AppleStoreError::Store(format!(
            "Profile photo upload returned HTTP {status}{}",
            format_body_snippet(&body)
        )));
    }
    parse_profile_image_upload_token(&body)
}

fn read_and_validate_artwork(image_path: &Path) -> Result<Vec<u8>, AppleStoreError> {
    let image_bytes = std::fs::read(image_path).map_err(|e| {
        AppleStoreError::Store(format!(
            "Failed to read cover image {}: {e}",
            image_path.display()
        ))
    })?;
    if image_bytes.is_empty() {
        return Err(AppleStoreError::Store("Cover image file is empty".into()));
    }
    if image_bytes.len() > MAX_ARTWORK_BYTES {
        return Err(AppleStoreError::Store(
            "Cover image exceeds 25 MB limit".into(),
        ));
    }
    Ok(image_bytes)
}

fn parse_dsid(account_id: &str) -> Result<i64, AppleStoreError> {
    account_id.trim().parse().map_err(|_| {
        AppleStoreError::Store(format!("Invalid numeric Apple Account DSID: {account_id}"))
    })
}

#[allow(clippy::too_many_arguments)]
fn upload_artwork_bytes_with_ctx(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    bag: &CloudBagUrls,
    cuid: &str,
    troveid: &str,
    dsid: i64,
    cloud_id: i64,
    image_bytes: &[u8],
) -> Result<String, AppleStoreError> {
    let md5 = md5_hex(image_bytes);
    let sha256 = sha256_hex(image_bytes);

    let init_plist = build_initiate_plist(
        cuid,
        troveid,
        dsid,
        cloud_id,
        image_bytes.len(),
        &md5,
        &sha256,
    );
    let init_resp = send_plist_gzip(client, session, &bag.cloud_assets_update, &init_plist)?;

    let download_requests_url = init_resp
        .get("download-requests-url")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppleStoreError::Store("Initiate response missing download-requests-url".into())
        })?
        .to_owned();
    let upload_responses_url = init_resp
        .get("upload-responses-url")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppleStoreError::Store("Initiate response missing upload-responses-url".into())
        })?
        .to_owned();

    let mut backoff_ms = init_resp
        .get("back-off-delay-in-ms")
        .and_then(|v| v.as_signed_integer())
        .unwrap_or(0);

    let work_order_req = build_work_order_plist(cuid, troveid, dsid);
    let mut work_order: Option<WorkOrder> = None;

    for attempt in 0..MAX_WORK_ORDER_ATTEMPTS {
        if backoff_ms > 0 {
            let sleep_ms = backoff_ms.clamp(100, 15_000) as u64;
            std::thread::sleep(Duration::from_millis(sleep_ms));
        }
        let resp = send_plist_gzip(client, session, &download_requests_url, &work_order_req)?;
        if let Some(order) = parse_work_order(&resp) {
            work_order = Some(order);
            break;
        }
        backoff_ms = resp
            .get("back-off-delay-in-ms")
            .and_then(|v| v.as_signed_integer())
            .unwrap_or(1000);
        if attempt + 1 == MAX_WORK_ORDER_ATTEMPTS {
            return Err(AppleStoreError::Store(
                "Timed out waiting for Apple Cloud artwork upload work order".into(),
            ));
        }
    }

    let order = work_order.ok_or_else(|| {
        AppleStoreError::Store("Apple Cloud did not return an artwork upload work order".into())
    })?;

    let put_status = put_artwork_bytes(&order.upload_url, &order.headers, image_bytes)?;
    eprintln!(
        "[amuseic-artwork] PUT artwork succeeded (HTTP {put_status}, cloud_id={cloud_id}, has_response_data={})",
        order.response_data.is_some()
    );

    let final_plist = build_final_metadata_plist(
        cuid,
        troveid,
        dsid,
        cloud_id,
        put_status,
        order.response_data,
    );
    for attempt in 0..MAX_UPLOAD_RESPONSE_ATTEMPTS {
        let final_resp = send_plist_gzip(client, session, &upload_responses_url, &final_plist)?;
        if let Some(token) = extract_artwork_token(&final_resp) {
            return Ok(token);
        }
        let keys: Vec<&str> = final_resp.keys().map(String::as_str).collect();
        let status_val = final_resp.get("status").and_then(|v| v.as_signed_integer());
        let retry_raw = final_resp
            .get("retry-in-ms")
            .and_then(|v| v.as_signed_integer());
        eprintln!(
            "[amuseic-artwork] upload-responses-url attempt {}/{}: status={status_val:?} retry-in-ms={retry_raw:?} keys=[{}]",
            attempt + 1,
            MAX_UPLOAD_RESPONSE_ATTEMPTS,
            keys.join(", ")
        );
        if attempt + 1 < MAX_UPLOAD_RESPONSE_ATTEMPTS {
            let retry_ms = retry_raw.unwrap_or(1000).clamp(100, 5_000) as u64;
            std::thread::sleep(Duration::from_millis(retry_ms));
        } else {
            let status_str = status_val
                .map(|s| format!(", status={s}"))
                .unwrap_or_default();
            return Err(AppleStoreError::Store(format!(
                "Apple Cloud upload-responses-url did not return token-artwork (keys: {}{})",
                keys.join(", "),
                status_str
            )));
        }
    }
    unreachable!()
}

fn send_cover_artwork_recipe_edit(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    daap_base_url: &str,
    ctx: PlaylistDaapContext,
    recipe_json: &str,
) -> Result<(), AppleStoreError> {
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32;
    let target_item_id = if ctx.item_id > 0 {
        ctx.item_id
    } else {
        ctx.cloud_id as u32
    };
    let dmap_body =
        build_set_playlist_cover_recipe_dmap(ctx.revision, now_secs, target_item_id, recipe_json);

    let edit_url = format!(
        "{daap_base_url}/databases/{}/containers/edit?session-id={}",
        ctx.db_id, ctx.session_id
    );
    let headers = [
        ("Client-DAAP-Version", "3.9"),
        ("Client-Cloud-DAAP-Version", "1.6/UnknownAndroid"),
        ("X-DAAP-Supported-Features", DAAP_SUPPORTED_FEATURES),
        ("X-Apple-Private-Listening", "false"),
        ("Accept-Encoding", "identity"),
        ("Content-Type", "application/x-dmap-tagged"),
    ];
    eprintln!(
        "[amuseic-artwork] Sending ajAR (item_id={target_item_id}, rev={}): {recipe_json}",
        ctx.revision
    );
    let (status, body) =
        store_request_raw(client, session, &edit_url, "POST", &headers, &dmap_body)?;
    let mstt = parse_dmap_u32_recursive(&body, *b"mstt");
    let musr = parse_dmap_u32_recursive(&body, *b"musr");
    let root_tag = body
        .get(0..4)
        .and_then(|b| std::str::from_utf8(b).ok())
        .unwrap_or("?");
    eprintln!(
        "[amuseic-artwork] DAAP containers/edit HTTP {status} (root={root_tag}, mstt={mstt:?}, musr={musr:?}, bytes={}){}",
        body.len(),
        format_body_snippet(&body)
    );
    if !(200..300).contains(&status) {
        return Err(AppleStoreError::Store(format!(
            "DAAP containers/edit returned HTTP {status}{}",
            format_body_snippet(&body)
        )));
    }
    if mstt != Some(200) {
        return Err(AppleStoreError::Store(format!(
            "DAAP containers/edit returned DMAP status {mstt:?}{}",
            format_body_snippet(&body)
        )));
    }
    Ok(())
}

fn fetch_store_bag_plist(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
) -> Result<plist::Value, AppleStoreError> {
    let (status, body) = store_request_raw(
        client,
        session,
        STORE_BAG_URL,
        "GET",
        &[("Accept", "*/*"), ("Accept-Encoding", "identity")],
        &[],
    )?;
    if !(200..300).contains(&status) {
        return Err(AppleStoreError::Store(format!(
            "Store bag returned HTTP {status}"
        )));
    }
    plist::from_bytes(&body)
        .map_err(|e| AppleStoreError::Store(format!("Invalid Store bag plist: {e}")))
}

fn unwrap_store_bag_dict(val: &plist::Value) -> Result<plist::Dictionary, AppleStoreError> {
    let root = val
        .as_dictionary()
        .ok_or_else(|| AppleStoreError::Store("Store bag plist root is not a dictionary".into()))?;

    // Apple's bag.xml?ix=5 wraps the actual plist as raw XML/binary bytes inside the `bag` <data> key.
    match root.get("bag").or_else(|| root.get("urlBag")) {
        Some(plist::Value::Data(bytes)) => {
            let inner: plist::Value = plist::from_bytes(bytes).map_err(|e| {
                AppleStoreError::Store(format!("Invalid inner Store bag plist data: {e}"))
            })?;
            inner.into_dictionary().ok_or_else(|| {
                AppleStoreError::Store("Inner Store bag plist is not a dictionary".into())
            })
        }
        Some(plist::Value::Dictionary(dict)) => Ok(dict.clone()),
        _ => Ok(root.clone()),
    }
}

fn extract_profile_image_uploader_url(val: &plist::Value) -> Result<String, AppleStoreError> {
    let bag = unwrap_store_bag_dict(val)?;
    bag.get("directUploaderRichPostImage")
        .and_then(|v| v.as_string())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_owned())
        .ok_or_else(|| {
            AppleStoreError::Store("Store bag missing directUploaderRichPostImage".into())
        })
}

fn parse_profile_image_upload_token(body: &[u8]) -> Result<String, AppleStoreError> {
    let val: serde_json::Value = serde_json::from_slice(body).map_err(|e| {
        AppleStoreError::Store(format!(
            "Invalid profile image upload response JSON: {e}{}",
            format_body_snippet(body)
        ))
    })?;
    if let Some(token) = val
        .get("token")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(token.to_owned());
    }
    let status_val = val.get("status").and_then(serde_json::Value::as_i64);
    Err(AppleStoreError::Store(format!(
        "Profile image upload response missing token (status={status_val:?})"
    )))
}

fn resolve_cloud_bag_urls(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
) -> Result<CloudBagUrls, AppleStoreError> {
    let val = fetch_store_bag_plist(client, session)?;
    parse_cloud_bag_plist(&val)
}

fn parse_cloud_bag_plist(val: &plist::Value) -> Result<CloudBagUrls, AppleStoreError> {
    let bag = unwrap_store_bag_dict(val)?;

    let cloud_add_computer = bag
        .get("cloud-add-computer")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            let sample: Vec<&str> = bag
                .keys()
                .filter(|k| k.contains("cloud") || k.contains("daap") || k.contains("library"))
                .map(String::as_str)
                .take(12)
                .collect();
            AppleStoreError::Store(format!(
                "Store bag missing cloud-add-computer (found: {})",
                sample.join(", ")
            ))
        })?
        .to_owned();

    let daap_base_url = bag
        .get("library-daap/base-url")
        .and_then(|v| v.as_string())
        .or_else(|| {
            bag.get("library-daap")
                .and_then(|v| v.as_dictionary())
                .and_then(|d| d.get("base-url"))
                .and_then(|v| v.as_string())
        })
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppleStoreError::Store("Store bag missing library-daap/base-url".into()))?
        .trim_end_matches('/')
        .to_owned();

    let cloud_assets_update = bag
        .get("cloud-assets-update")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppleStoreError::Store("Store bag missing cloud-assets-update".into()))?
        .to_owned();

    Ok(CloudBagUrls {
        cloud_add_computer,
        daap_base_url,
        cloud_assets_update,
    })
}

fn ensure_cloud_client_info(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    cloud_add_computer_url: &str,
    guid: &str,
    cached: &mut Option<(String, String)>,
) -> Result<(String, String), AppleStoreError> {
    if let Some(pair) = cached.as_ref() {
        return Ok(pair.clone());
    }

    let sep = if cloud_add_computer_url.contains('?') {
        '&'
    } else {
        '?'
    };
    let url = format!("{cloud_add_computer_url}{sep}guid={guid}");
    let (status, body) = store_request_raw(
        client,
        session,
        &url,
        "GET",
        &[("Accept", "*/*"), ("Accept-Encoding", "identity")],
        &[],
    )?;
    if !(200..300).contains(&status) {
        return Err(AppleStoreError::Store(format!(
            "cloud-add-computer returned HTTP {status}"
        )));
    }
    let val: plist::Value = plist::from_bytes(&body)
        .map_err(|e| AppleStoreError::Store(format!("Invalid cloud-add-computer plist: {e}")))?;
    let root = val
        .as_dictionary()
        .ok_or_else(|| AppleStoreError::Store("cloud-add-computer plist not a dict".into()))?;
    let info = root
        .get("cloud-info")
        .and_then(|v| v.as_dictionary())
        .unwrap_or(root);
    let cuid = info
        .get("cuid")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppleStoreError::Store("cloud-add-computer missing cuid".into()))?
        .to_owned();
    let troveid = info
        .get("troveid")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppleStoreError::Store("cloud-add-computer missing troveid".into()))?
        .to_owned();

    *cached = Some((cuid.clone(), troveid.clone()));
    Ok((cuid, troveid))
}

fn format_body_snippet(body: &[u8]) -> String {
    if body.is_empty() {
        return String::new();
    }
    let text: String = body
        .iter()
        .take(240)
        .map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            }
        })
        .collect();
    format!(" (body: {text})")
}

fn resolve_playlist_daap_context(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    daap_base_url: &str,
    playlist_global_id: &str,
    playlist_name: &str,
) -> Result<PlaylistDaapContext, AppleStoreError> {
    let daap_headers = [
        ("Client-DAAP-Version", "3.9"),
        ("Client-Cloud-DAAP-Version", "1.6/UnknownAndroid"),
        ("X-DAAP-Supported-Features", DAAP_SUPPORTED_FEATURES),
        ("X-Apple-Private-Listening", "false"),
        ("Accept-Encoding", "identity"),
    ];

    let login_url = format!("{daap_base_url}/login");
    let (st_login, login_body) =
        store_request_raw(client, session, &login_url, "GET", &daap_headers, &[])?;
    if !(200..300).contains(&st_login) {
        return Err(AppleStoreError::Store(format!(
            "DAAP login returned HTTP {st_login}{}",
            format_body_snippet(&login_body)
        )));
    }
    let session_id = parse_dmap_u32_recursive(&login_body, *b"mlid").ok_or_else(|| {
        AppleStoreError::Store("DAAP login response missing session-id (mlid)".into())
    })?;

    let update_url = format!("{daap_base_url}/update?session-id={session_id}&revision-number=1");
    let (st_up, up_body) =
        store_request_raw(client, session, &update_url, "GET", &daap_headers, &[])?;
    if !(200..300).contains(&st_up) {
        return Err(AppleStoreError::Store(format!(
            "DAAP update returned HTTP {st_up}{}",
            format_body_snippet(&up_body)
        )));
    }
    let revision = parse_dmap_u32_recursive(&up_body, *b"musr").ok_or_else(|| {
        AppleStoreError::Store("DAAP update response missing revision (musr)".into())
    })?;

    let db_url = format!(
        "{daap_base_url}/databases?session-id={session_id}&revision-number={revision}&delta=0"
    );
    let (st_db, db_body) = store_request_raw(client, session, &db_url, "GET", &daap_headers, &[])?;
    if !(200..300).contains(&st_db) {
        return Err(AppleStoreError::Store(format!(
            "DAAP databases returned HTTP {st_db}{}",
            format_body_snippet(&db_body)
        )));
    }
    let db_id = parse_dmap_u32_recursive(&db_body, *b"miid").ok_or_else(|| {
        AppleStoreError::Store("DAAP databases response missing database id (miid)".into())
    })?;

    let containers_url = format!(
        "{daap_base_url}/databases/{db_id}/containers?session-id={session_id}&revision-number={revision}&delta=0&meta=dmap.itemid,dmap.itemname,com.apple.itunes.cloud-id,com.apple.itunes.store.playlist-global-id,com.apple.itunes.store.cover-artwork-recipe"
    );
    let (st_pl, pl_body) =
        store_request_raw(client, session, &containers_url, "GET", &daap_headers, &[])?;
    if !(200..300).contains(&st_pl) {
        return Err(AppleStoreError::Store(format!(
            "DAAP containers returned HTTP {st_pl}{}",
            format_body_snippet(&pl_body)
        )));
    }

    let (item_id, cloud_id, has_active_cover_recipe) =
        find_container_ids(&pl_body, playlist_global_id, playlist_name).ok_or_else(|| {
            AppleStoreError::Store(format!(
                "Playlist {playlist_global_id} not found in Apple Cloud Library"
            ))
        })?;

    Ok(PlaylistDaapContext {
        session_id,
        db_id,
        revision,
        item_id,
        cloud_id,
        has_active_cover_recipe,
    })
}

fn sanitize_hex_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(trimmed.to_ascii_uppercase())
    } else {
        None
    }
}

fn parse_cover_palette(
    palette_json: Option<&str>,
) -> Result<(String, String, String, String, String), AppleStoreError> {
    let raw = palette_json
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppleStoreError::Store("Cover preset palette is required".into()))?;
    let val: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| AppleStoreError::Store(format!("Invalid cover palette JSON: {e}")))?;
    let obj = val
        .as_object()
        .ok_or_else(|| AppleStoreError::Store("Cover palette JSON must be an object".into()))?;
    let read_color = |key: &str| {
        obj.get(key)
            .and_then(|v| v.as_str())
            .and_then(sanitize_hex_color)
            .ok_or_else(|| {
                AppleStoreError::Store(format!("Cover palette missing or invalid {key}"))
            })
    };
    let c1 = read_color("color1")?;
    let c2 = read_color("color2")?;
    let c3 = read_color("color3")?;
    let c4 = read_color("color4")?;
    let text_color = read_color("textColor")?;
    if text_color != "FFFFFF" && text_color != "000000" {
        return Err(AppleStoreError::Store(format!(
            "Cover palette textColor must be FFFFFF or 000000, got {text_color}"
        )));
    }
    Ok((c1, c2, c3, c4, text_color))
}

const COVER_RECIPE_CUSTOM_ARTWORK_JSON: &str = r#"{"version":"0.0"}"#;

#[derive(serde::Serialize)]
struct CoverArtworkColorInfo {
    color1: String,
    color2: String,
    color3: String,
    color4: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CoverArtworkRecipePayload {
    version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    expression_id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color_info: Option<CoverArtworkColorInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text_color: Option<String>,
}

fn build_cover_artwork_recipe_json(
    recipe_id: i32,
    palette_json: Option<&str>,
) -> Result<String, AppleStoreError> {
    let payload = match recipe_id {
        0 => CoverArtworkRecipePayload {
            version: "0.1",
            expression_id: None,
            color_info: None,
            text_color: None,
        },
        1..=9 => {
            let (color1, color2, color3, color4, text_color) = parse_cover_palette(palette_json)?;
            CoverArtworkRecipePayload {
                version: "1.0",
                expression_id: Some(recipe_id),
                color_info: Some(CoverArtworkColorInfo {
                    color1,
                    color2,
                    color3,
                    color4,
                }),
                text_color: Some(text_color),
            }
        }
        _ => {
            return Err(AppleStoreError::Store(format!(
                "Invalid cover preset id: {recipe_id}"
            )));
        }
    };
    serde_json::to_string(&payload)
        .map_err(|e| AppleStoreError::Store(format!("Failed to serialize CoverArtworkRecipe: {e}")))
}

fn push_dmap_atom(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
}

fn build_set_playlist_cover_recipe_dmap(
    revision: u32,
    timestamp: u32,
    item_id: u32,
    recipe_json: &str,
) -> Vec<u8> {
    let mut mlit = Vec::new();
    push_dmap_atom(&mut mlit, b"miid", &item_id.to_be_bytes());
    push_dmap_atom(&mut mlit, b"ajAR", recipe_json.as_bytes());

    let mut mlcl = Vec::with_capacity(8 + mlit.len());
    push_dmap_atom(&mut mlcl, b"mlit", &mlit);

    let mut mebs = Vec::new();
    push_dmap_atom(&mut mebs, b"mikd", &[1u8]);
    push_dmap_atom(&mut mebs, b"musr", &revision.to_be_bytes());
    push_dmap_atom(&mut mebs, b"mstc", &timestamp.to_be_bytes());
    push_dmap_atom(&mut mebs, b"mlcl", &mlcl);

    let mut out = Vec::with_capacity(8 + mebs.len());
    push_dmap_atom(&mut out, b"mebs", &mebs);
    out
}

fn send_plist_gzip(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    url: &str,
    payload: &plist::Value,
) -> Result<plist::Dictionary, AppleStoreError> {
    let mut xml_bytes = Vec::new();
    payload
        .to_writer_xml(&mut xml_bytes)
        .map_err(|e| AppleStoreError::Store(format!("Failed to encode XML plist: {e}")))?;
    let gz_bytes = gzip_encode(&xml_bytes);

    let (status, body) = store_request_raw(
        client,
        session,
        url,
        "POST",
        &[
            ("Content-Encoding", "gzip"),
            ("Content-Type", "application/x-apple-plist"),
            ("Accept", "*/*"),
        ],
        &gz_bytes,
    )?;
    if !(200..300).contains(&status) {
        return Err(AppleStoreError::Store(format!(
            "Cloud artwork endpoint returned HTTP {status}{}",
            format_body_snippet(&body)
        )));
    }
    let val: plist::Value = plist::from_bytes(&body).map_err(|e| {
        AppleStoreError::Store(format!("Invalid Cloud artwork response plist: {e}"))
    })?;
    val.into_dictionary()
        .ok_or_else(|| AppleStoreError::Store("Cloud artwork response is not a dictionary".into()))
}

fn put_artwork_bytes(
    upload_url: &str,
    headers: &[(String, String)],
    image_bytes: &[u8],
) -> Result<u16, AppleStoreError> {
    let http = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| AppleStoreError::Transport(e.to_string()))?;

    let mut req = http.put(upload_url).body(image_bytes.to_vec());
    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }

    let resp = req
        .send()
        .map_err(|e| AppleStoreError::Transport(format!("Artwork PUT failed: {e}")))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(AppleStoreError::Store(format!(
            "Artwork upload server returned HTTP {status}"
        )));
    }
    Ok(status)
}

fn post_profile_artwork_bytes(
    upload_url: &str,
    headers: &[(String, String)],
    image_bytes: &[u8],
) -> Result<(u16, Vec<u8>), AppleStoreError> {
    let http = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| AppleStoreError::Transport(e.to_string()))?;

    let mut req = http.post(upload_url).body(image_bytes.to_vec());
    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }

    let resp = req
        .send()
        .map_err(|e| AppleStoreError::Transport(format!("Profile photo upload failed: {e}")))?;
    let status = resp.status().as_u16();
    let body = resp
        .bytes()
        .map_err(|e| {
            AppleStoreError::Transport(format!("Failed to read profile photo upload response: {e}"))
        })?
        .to_vec();
    Ok((status, body))
}

fn build_initiate_plist(
    cuid: &str,
    troveid: &str,
    dsid: i64,
    cloud_id: i64,
    file_size: usize,
    md5: &str,
    sha2: &str,
) -> plist::Value {
    let mut hash_values = plist::Dictionary::new();
    hash_values.insert("md5".into(), plist::Value::String(md5.to_owned()));
    hash_values.insert("sha256".into(), plist::Value::String(sha2.to_owned()));

    let mut artwork = plist::Dictionary::new();
    artwork.insert(
        "file-size".into(),
        plist::Value::Integer((file_size as i64).into()),
    );
    artwork.insert("hash-values".into(), plist::Value::Dictionary(hash_values));

    let mut payload = plist::Dictionary::new();
    payload.insert(
        "cloud-ids".into(),
        plist::Value::Array(vec![plist::Value::Integer(cloud_id.into())]),
    );
    payload.insert("artwork".into(), plist::Value::Dictionary(artwork));

    let mut root = plist::Dictionary::new();
    root.insert("cuid".into(), plist::Value::String(cuid.to_owned()));
    root.insert("troveid".into(), plist::Value::String(troveid.to_owned()));
    root.insert("dsid".into(), plist::Value::Integer(dsid.into()));
    root.insert(
        "min-compatible-version".into(),
        plist::Value::Integer(1.into()),
    );
    root.insert("protocol-version".into(), plist::Value::Integer(1.into()));
    root.insert("payload".into(), plist::Value::Dictionary(payload));
    plist::Value::Dictionary(root)
}

fn build_work_order_plist(cuid: &str, troveid: &str, dsid: i64) -> plist::Value {
    let mut root = plist::Dictionary::new();
    root.insert("cuid".into(), plist::Value::String(cuid.to_owned()));
    root.insert("troveid".into(), plist::Value::String(troveid.to_owned()));
    root.insert("dsid".into(), plist::Value::Integer(dsid.into()));
    root.insert(
        "min-compatible-version".into(),
        plist::Value::Integer(1.into()),
    );
    root.insert("protocol-version".into(), plist::Value::Integer(1.into()));
    plist::Value::Dictionary(root)
}

fn build_final_metadata_plist(
    cuid: &str,
    troveid: &str,
    dsid: i64,
    cloud_id: i64,
    response_code: u16,
    response_data: Option<plist::Value>,
) -> plist::Value {
    let mut artwork = plist::Dictionary::new();
    artwork.insert(
        "response-code".into(),
        plist::Value::String(response_code.to_string()),
    );

    let mut assets = plist::Dictionary::new();
    assets.insert("artwork".into(), plist::Value::Dictionary(artwork));

    let mut action = plist::Dictionary::new();
    action.insert(
        "action".into(),
        plist::Value::String("upload-playlist".into()),
    );
    action.insert("assets".into(), plist::Value::Dictionary(assets));
    if let Some(rd) = response_data {
        action.insert("response-data".into(), rd);
    }

    let mut payload_entry = plist::Dictionary::new();
    payload_entry.insert("cloud-id".into(), plist::Value::Integer(cloud_id.into()));
    payload_entry.insert(
        "actions".into(),
        plist::Value::Array(vec![plist::Value::Dictionary(action)]),
    );

    let mut root = plist::Dictionary::new();
    root.insert("cuid".into(), plist::Value::String(cuid.to_owned()));
    root.insert("troveid".into(), plist::Value::String(troveid.to_owned()));
    root.insert("dsid".into(), plist::Value::Integer(dsid.into()));
    root.insert(
        "min-compatible-version".into(),
        plist::Value::Integer(1.into()),
    );
    root.insert("protocol-version".into(), plist::Value::Integer(1.into()));
    root.insert(
        "payload".into(),
        plist::Value::Array(vec![plist::Value::Dictionary(payload_entry)]),
    );
    plist::Value::Dictionary(root)
}

fn iter_payload_actions<'a>(root: &'a plist::Dictionary) -> Vec<&'a plist::Dictionary> {
    let mut actions = Vec::new();
    let Some(payload) = root.get("payload") else {
        return actions;
    };
    let mut collect_from_dict = |d: &'a plist::Dictionary| {
        if let Some(arr) = d.get("actions").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(ad) = item.as_dictionary() {
                    actions.push(ad);
                }
            }
        }
    };
    if let Some(d) = payload.as_dictionary() {
        collect_from_dict(d);
    } else if let Some(arr) = payload.as_array() {
        for entry in arr {
            if let Some(d) = entry.as_dictionary() {
                collect_from_dict(d);
            }
        }
    }
    actions
}

fn is_client_generated_header(hd: &plist::Dictionary) -> bool {
    match hd.get("clientGenerated") {
        Some(plist::Value::Boolean(b)) => *b,
        Some(plist::Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

fn parse_work_order(root: &plist::Dictionary) -> Option<WorkOrder> {
    for action in iter_payload_actions(root) {
        if action.get("action").and_then(|v| v.as_string()) != Some("upload-playlist") {
            continue;
        }
        let op = action
            .get("assets")
            .or_else(|| action.get("asset"))
            .and_then(|v| v.as_dictionary())
            .and_then(|d| d.get("artwork"))
            .and_then(|v| v.as_dictionary())
            .and_then(|d| d.get("upload-info"))
            .and_then(|v| v.as_dictionary())
            .and_then(|d| d.get("operations"))
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|v| v.as_dictionary())?;

        let upload_url = op
            .get("endpoint")
            .and_then(|v| v.as_string())
            .filter(|s| !s.is_empty())?
            .to_owned();

        let mut headers = Vec::new();
        for key in ["requiredHeaders", "optionalHeaders"] {
            if let Some(arr) = op.get(key).and_then(|v| v.as_array()) {
                for entry in arr {
                    let Some(hd) = entry.as_dictionary() else {
                        continue;
                    };
                    if is_client_generated_header(hd) {
                        continue;
                    }
                    let name = hd
                        .get("key")
                        .or_else(|| hd.get("name"))
                        .and_then(|v| v.as_string());
                    let value = hd.get("value").and_then(|v| v.as_string());
                    if let (Some(k), Some(v)) = (name, value)
                        && !k.is_empty()
                    {
                        headers.push((k.to_owned(), v.to_owned()));
                    }
                }
            }
        }

        let response_data = action.get("response-data").cloned();
        return Some(WorkOrder {
            upload_url,
            headers,
            response_data,
        });
    }
    None
}

fn extract_artwork_token(root: &plist::Dictionary) -> Option<String> {
    if let Some(tok) = root
        .get("token-artwork")
        .and_then(|v| v.as_string())
        .filter(|s| !s.is_empty())
    {
        return Some(tok.to_owned());
    }
    for action in iter_payload_actions(root) {
        if let Some(tok) = action
            .get("token-artwork")
            .and_then(|v| v.as_string())
            .filter(|s| !s.is_empty())
        {
            return Some(tok.to_owned());
        }
        if let Some(tok) = action
            .get("assets")
            .or_else(|| action.get("asset"))
            .and_then(|v| v.as_dictionary())
            .and_then(|d| d.get("artwork"))
            .and_then(|v| v.as_dictionary())
            .and_then(|d| d.get("token-artwork"))
            .and_then(|v| v.as_string())
            .filter(|s| !s.is_empty())
        {
            return Some(tok.to_owned());
        }
    }
    None
}

fn is_dmap_container(tag: [u8; 4]) -> bool {
    matches!(
        &tag,
        b"mlog"
            | b"mupd"
            | b"avdb"
            | b"aply"
            | b"mlcl"
            | b"mlit"
            | b"adbs"
            | b"apso"
            | b"msrv"
            | b"mebs"
            | b"mebp"
            | b"merr"
            | b"mlck"
    )
}

fn parse_dmap_u32_recursive(data: &[u8], target_tag: [u8; 4]) -> Option<u32> {
    let mut pos = 0;
    while pos + 8 <= data.len() {
        let tag: [u8; 4] = data[pos..pos + 4].try_into().ok()?;
        let len = u32::from_be_bytes(data[pos + 4..pos + 8].try_into().ok()?) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.checked_add(len)?;
        if payload_end > data.len() {
            break;
        }
        let payload = &data[payload_start..payload_end];
        if tag == target_tag && payload.len() == 4 {
            return Some(u32::from_be_bytes(payload.try_into().ok()?));
        }
        if is_dmap_container(tag)
            && let Some(found) = parse_dmap_u32_recursive(payload, target_tag)
        {
            return Some(found);
        }
        pos = payload_end;
    }
    None
}

fn find_container_ids(
    data: &[u8],
    playlist_global_id: &str,
    playlist_name: &str,
) -> Option<(u32, i64, bool)> {
    let mut name_fallback: Option<(u32, i64, bool)> = None;
    let target_gid = playlist_global_id.trim();
    let target_name = playlist_name.trim();

    fn walk(
        buf: &[u8],
        target_gid: &str,
        target_name: &str,
        name_fallback: &mut Option<(u32, i64, bool)>,
    ) -> Option<(u32, i64, bool)> {
        let mut pos = 0;
        while pos + 8 <= buf.len() {
            let tag: [u8; 4] = buf[pos..pos + 4].try_into().ok()?;
            let len = u32::from_be_bytes(buf[pos + 4..pos + 8].try_into().ok()?) as usize;
            let payload_start = pos + 8;
            let payload_end = payload_start.checked_add(len)?;
            if payload_end > buf.len() {
                break;
            }
            let payload = &buf[payload_start..payload_end];
            if &tag == b"mlit" {
                if let Some(exact) = inspect_mlit(payload, target_gid, target_name, name_fallback) {
                    return Some(exact);
                }
            } else if is_dmap_container(tag)
                && let Some(exact) = walk(payload, target_gid, target_name, name_fallback)
            {
                return Some(exact);
            }
            pos = payload_end;
        }
        None
    }

    walk(data, target_gid, target_name, &mut name_fallback).or(name_fallback)
}

fn is_active_cover_recipe(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) {
        return !v.get("expressionId").is_none_or(|id| id.is_null());
    }
    true
}

fn inspect_mlit(
    mlit_payload: &[u8],
    target_gid: &str,
    target_name: &str,
    name_fallback: &mut Option<(u32, i64, bool)>,
) -> Option<(u32, i64, bool)> {
    let mut miid: Option<u32> = None;
    let mut aeci: Option<i64> = None;
    let mut aepg: Option<&str> = None;
    let mut minm: Option<&str> = None;
    let mut has_active_recipe = false;
    let mut ajar_raw: Option<&str> = None;

    let mut pos = 0;
    while pos + 8 <= mlit_payload.len() {
        let tag: [u8; 4] = mlit_payload[pos..pos + 4].try_into().ok()?;
        let len = u32::from_be_bytes(mlit_payload[pos + 4..pos + 8].try_into().ok()?) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.checked_add(len)?;
        if payload_end > mlit_payload.len() {
            break;
        }
        let val = &mlit_payload[payload_start..payload_end];
        match &tag {
            b"miid" if val.len() == 4 => {
                miid = Some(u32::from_be_bytes(val.try_into().ok()?));
            }
            b"aeCI" => {
                if val.len() == 8 {
                    aeci = Some(u64::from_be_bytes(val.try_into().ok()?) as i64);
                } else if val.len() == 4 {
                    aeci = Some(u32::from_be_bytes(val.try_into().ok()?) as i64);
                }
            }
            b"aePG" => {
                if let Ok(s) = std::str::from_utf8(val) {
                    aepg = Some(s.trim());
                }
            }
            b"minm" => {
                if let Ok(s) = std::str::from_utf8(val) {
                    minm = Some(s.trim());
                }
            }
            b"ajAR" => {
                if let Ok(s) = std::str::from_utf8(val) {
                    has_active_recipe = is_active_cover_recipe(s);
                    if !s.trim().is_empty() {
                        ajar_raw = Some(s.trim());
                    }
                }
            }
            _ => {}
        }
        pos = payload_end;
    }
    if let Some(raw) = ajar_raw {
        eprintln!(
            "[amuseic-artwork] existing ajAR ({}, {}): {raw}",
            minm.unwrap_or("?"),
            aepg.unwrap_or("?")
        );
    }

    let cloud_id = aeci
        .filter(|&id| id > 0)
        .or_else(|| miid.map(|id| id as i64))?;
    let item_id = miid.unwrap_or(0);
    if !target_gid.is_empty() && aepg == Some(target_gid) {
        return Some((item_id, cloud_id, has_active_recipe));
    }
    if name_fallback.is_none()
        && !target_name.is_empty()
        && let Some(name) = minm
        && name.eq_ignore_ascii_case(target_name)
    {
        *name_fallback = Some((item_id, cloud_id, has_active_recipe));
    }
    None
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    hex::encode(digest)
}

fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let off = i * 4;
            *word =
                u32::from_le_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = temp;
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    hex::encode(out)
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn gzip_encode(data: &[u8]) -> Vec<u8> {
    let block_count = if data.is_empty() {
        1
    } else {
        data.len().div_ceil(65535)
    };
    let mut out = Vec::with_capacity(10 + data.len() + block_count * 5 + 8);
    out.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff]);

    if data.is_empty() {
        out.push(0x01);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(!0u16).to_le_bytes());
    } else {
        let chunks: Vec<&[u8]> = data.chunks(65535).collect();
        for (idx, chunk) in chunks.iter().enumerate() {
            let is_last = idx + 1 == chunks.len();
            out.push(if is_last { 0x01 } else { 0x00 });
            let len = chunk.len() as u16;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(chunk);
        }
    }

    let crc = crc32_ieee(data);
    let isize_val = data.len() as u32;
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&isize_val.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dmap_atom(tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + payload.len());
        out.extend_from_slice(tag);
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn md5_matches_rfc_1321_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"a"), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
        assert_eq!(
            md5_hex(b"abcdefghijklmnopqrstuvwxyz"),
            "c3fcd3d76192e4007dfb496cca67e13b"
        );
    }

    #[test]
    fn crc32_and_gzip_stored_blocks_are_valid() {
        assert_eq!(crc32_ieee(b"123456789"), 0xcbf4_3926);

        let empty_gz = gzip_encode(b"");
        assert_eq!(&empty_gz[0..2], &[0x1f, 0x8b]);
        assert_eq!(empty_gz[10], 0x01);
        assert_eq!(&empty_gz[empty_gz.len() - 4..], &0u32.to_le_bytes());

        let payload = b"hello apple cloud library";
        let gz = gzip_encode(payload);
        assert_eq!(&gz[0..10], &[0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, 0, 0xff]);
        assert_eq!(gz[10], 0x01);
        let stored_len = u16::from_le_bytes([gz[11], gz[12]]) as usize;
        assert_eq!(stored_len, payload.len());
        assert_eq!(&gz[15..15 + stored_len], payload);
        let trailer_crc = u32::from_le_bytes(gz[gz.len() - 8..gz.len() - 4].try_into().unwrap());
        assert_eq!(trailer_crc, crc32_ieee(payload));

        let big = vec![0x42u8; 70_000];
        let big_gz = gzip_encode(&big);
        assert_eq!(big_gz[10], 0x00);
        let second_block_hdr = 10 + 5 + 65535;
        assert_eq!(big_gz[second_block_hdr], 0x01);
        let big_isize = u32::from_le_bytes(big_gz[big_gz.len() - 4..].try_into().unwrap());
        assert_eq!(big_isize, 70_000);
    }

    #[test]
    fn dmap_parses_login_and_playlist_cloud_id() {
        let login = dmap_atom(b"mlog", &dmap_atom(b"mlid", &42u32.to_be_bytes()));
        assert_eq!(parse_dmap_u32_recursive(&login, *b"mlid"), Some(42));

        let mut mupd_inner = Vec::new();
        mupd_inner.extend_from_slice(&dmap_atom(b"mstt", &200u32.to_be_bytes()));
        mupd_inner.extend_from_slice(&dmap_atom(b"musr", &9876u32.to_be_bytes()));
        let mupd = dmap_atom(b"mupd", &mupd_inner);
        assert_eq!(parse_dmap_u32_recursive(&mupd, *b"musr"), Some(9876));

        let mut mlit1 = Vec::new();
        mlit1.extend_from_slice(&dmap_atom(b"miid", &101u32.to_be_bytes()));
        mlit1.extend_from_slice(&dmap_atom(b"aePG", b"p.ABC123"));
        mlit1.extend_from_slice(&dmap_atom(b"minm", b"Chill Mix"));

        let mut mlit2 = Vec::new();
        mlit2.extend_from_slice(&dmap_atom(b"miid", &202u32.to_be_bytes()));
        mlit2.extend_from_slice(&dmap_atom(b"minm", b"Workout"));

        let mut mlcl = Vec::new();
        mlcl.extend_from_slice(&dmap_atom(b"mlit", &mlit1));
        mlcl.extend_from_slice(&dmap_atom(b"mlit", &mlit2));
        let aply = dmap_atom(b"aply", &dmap_atom(b"mlcl", &mlcl));

        assert_eq!(
            find_container_ids(&aply, "p.ABC123", "Other"),
            Some((101, 101, false))
        );
        assert_eq!(
            find_container_ids(&aply, "p.MISSING", "workout"),
            Some((202, 202, false))
        );
        assert_eq!(find_container_ids(&aply, "p.NOPE", "Nope"), None);
    }

    #[test]
    fn cover_artwork_recipe_json_matches_android_schema() {
        let reset_raw = build_cover_artwork_recipe_json(0, None).unwrap();
        assert_eq!(reset_raw, r#"{"version":"0.1"}"#);
        assert_eq!(COVER_RECIPE_CUSTOM_ARTWORK_JSON, r#"{"version":"0.0"}"#);

        let custom = r##"{"color1":"#1a2b3c","color2":"4d5e6f","color3":"#7a8b9c","color4":"#abcdef","textColor":"#000000"}"##;
        let raw = build_cover_artwork_recipe_json(3, Some(custom)).unwrap();
        assert_eq!(
            raw,
            r#"{"version":"1.0","expressionId":3,"colorInfo":{"color1":"1A2B3C","color2":"4D5E6F","color3":"7A8B9C","color4":"ABCDEF"},"textColor":"000000"}"#
        );

        assert!(build_cover_artwork_recipe_json(1, None).is_err());
        assert!(build_cover_artwork_recipe_json(4, Some("not-json")).is_err());
        assert!(build_cover_artwork_recipe_json(10, Some(custom)).is_err());
    }

    #[test]
    fn set_playlist_cover_recipe_dmap_encodes_mebs_mlcl_and_ajar() {
        let palette = r##"{"color1":"F29DA7","color2":"FF4056","color3":"B30014","color4":"400007","textColor":"FFFFFF"}"##;
        let json = build_cover_artwork_recipe_json(3, Some(palette)).unwrap();
        let dmap = build_set_playlist_cover_recipe_dmap(12, 1_700_000_000, 101, &json);
        assert_eq!(&dmap[0..4], b"mebs");
        assert!(
            dmap.windows(4).any(|w| w == b"mlcl"),
            "mlcl container present"
        );
        assert_eq!(parse_dmap_u32_recursive(&dmap, *b"miid"), Some(101));
        let ajar_pos = dmap
            .windows(4)
            .position(|w| w == b"ajAR")
            .expect("ajAR present");
        let ajar_len =
            u32::from_be_bytes(dmap[ajar_pos + 4..ajar_pos + 8].try_into().unwrap()) as usize;
        assert_eq!(
            &dmap[ajar_pos + 8..ajar_pos + 8 + ajar_len],
            json.as_bytes()
        );

        let mut mebp_inner = Vec::new();
        mebp_inner.extend_from_slice(&dmap_atom(b"mstt", &200u32.to_be_bytes()));
        mebp_inner.extend_from_slice(&dmap_atom(b"musr", &13u32.to_be_bytes()));
        let mebp = dmap_atom(b"mebp", &mebp_inner);
        assert_eq!(parse_dmap_u32_recursive(&mebp, *b"mstt"), Some(200));
        assert_eq!(parse_dmap_u32_recursive(&mebp, *b"musr"), Some(13));
    }

    #[test]
    fn final_metadata_plist_places_cloud_id_inside_payload_entry() {
        let val = build_final_metadata_plist(
            "cuid-1",
            "trove-1",
            12345,
            98765,
            200,
            Some(plist::Value::String("rd-token".into())),
        );
        let root = val.as_dictionary().unwrap();
        assert!(!root.contains_key("cloud-id"));
        let payload = root.get("payload").unwrap().as_array().unwrap();
        let entry = payload[0].as_dictionary().unwrap();
        assert_eq!(
            entry.get("cloud-id").and_then(|v| v.as_signed_integer()),
            Some(98765)
        );
        let actions = entry.get("actions").unwrap().as_array().unwrap();
        let action = actions[0].as_dictionary().unwrap();
        assert_eq!(
            action.get("action").and_then(|v| v.as_string()),
            Some("upload-playlist")
        );
        assert_eq!(
            action.get("response-data").and_then(|v| v.as_string()),
            Some("rd-token")
        );
    }

    #[test]
    fn work_order_parser_filters_client_generated_headers() {
        let mut h1 = plist::Dictionary::new();
        h1.insert("name".into(), plist::Value::String("X-Apple-Token".into()));
        h1.insert("value".into(), plist::Value::String("abc".into()));

        let mut h2 = plist::Dictionary::new();
        h2.insert("name".into(), plist::Value::String("Content-Length".into()));
        h2.insert("value".into(), plist::Value::String("123".into()));
        h2.insert("clientGenerated".into(), plist::Value::Boolean(true));

        let mut op = plist::Dictionary::new();
        op.insert(
            "endpoint".into(),
            plist::Value::String("test-upload-endpoint".into()),
        );
        op.insert(
            "requiredHeaders".into(),
            plist::Value::Array(vec![
                plist::Value::Dictionary(h1),
                plist::Value::Dictionary(h2),
            ]),
        );

        let mut upload_info = plist::Dictionary::new();
        upload_info.insert(
            "operations".into(),
            plist::Value::Array(vec![plist::Value::Dictionary(op)]),
        );
        let mut artwork = plist::Dictionary::new();
        artwork.insert("upload-info".into(), plist::Value::Dictionary(upload_info));
        let mut asset = plist::Dictionary::new();
        asset.insert("artwork".into(), plist::Value::Dictionary(artwork));
        let mut action = plist::Dictionary::new();
        action.insert(
            "action".into(),
            plist::Value::String("upload-playlist".into()),
        );
        action.insert("asset".into(), plist::Value::Dictionary(asset));
        action.insert(
            "response-data".into(),
            plist::Value::String("opaque-token".into()),
        );

        let mut payload = plist::Dictionary::new();
        payload.insert(
            "actions".into(),
            plist::Value::Array(vec![plist::Value::Dictionary(action)]),
        );
        let mut root = plist::Dictionary::new();
        root.insert("payload".into(), plist::Value::Dictionary(payload));

        let parsed = parse_work_order(&root).expect("work order parsed");
        assert_eq!(parsed.upload_url, "test-upload-endpoint");
        assert_eq!(parsed.headers, vec![("X-Apple-Token".into(), "abc".into())]);
        assert_eq!(
            parsed.response_data,
            Some(plist::Value::String("opaque-token".into()))
        );
    }

    #[test]
    fn bag_parser_unwraps_signed_data_blob() {
        let mut daap = plist::Dictionary::new();
        daap.insert(
            "base-url".into(),
            plist::Value::String("daap-base-test/".into()),
        );
        let mut inner = plist::Dictionary::new();
        inner.insert(
            "cloud-add-computer".into(),
            plist::Value::String("add-computer-test".into()),
        );
        inner.insert("library-daap".into(), plist::Value::Dictionary(daap));
        inner.insert(
            "cloud-assets-update".into(),
            plist::Value::String("assets-update-test".into()),
        );
        let mut inner_xml = Vec::new();
        plist::Value::Dictionary(inner)
            .to_writer_xml(&mut inner_xml)
            .unwrap();

        let mut outer = plist::Dictionary::new();
        outer.insert("bag".into(), plist::Value::Data(inner_xml));
        outer.insert("signature".into(), plist::Value::Data(vec![1, 2, 3]));

        let urls = parse_cloud_bag_plist(&plist::Value::Dictionary(outer)).unwrap();
        assert_eq!(urls.cloud_add_computer, "add-computer-test");
        assert_eq!(urls.daap_base_url, "daap-base-test");
        assert_eq!(urls.cloud_assets_update, "assets-update-test");
    }

    #[test]
    fn profile_image_bag_and_response_parsers_work() {
        let mut inner = plist::Dictionary::new();
        inner.insert(
            "directUploaderRichPostImage".into(),
            plist::Value::String("https://upload.example/profile".into()),
        );
        let mut inner_xml = Vec::new();
        plist::Value::Dictionary(inner)
            .to_writer_xml(&mut inner_xml)
            .unwrap();
        let mut outer = plist::Dictionary::new();
        outer.insert("bag".into(), plist::Value::Data(inner_xml));

        let url = extract_profile_image_uploader_url(&plist::Value::Dictionary(outer)).unwrap();
        assert_eq!(url, "https://upload.example/profile");

        let token = parse_profile_image_upload_token(
            br#"{"token":"tok-abc-123","tokenType":"image","status":0}"#,
        )
        .unwrap();
        assert_eq!(token, "tok-abc-123");
        assert!(parse_profile_image_upload_token(br#"{"status":-1}"#).is_err());
    }
}
