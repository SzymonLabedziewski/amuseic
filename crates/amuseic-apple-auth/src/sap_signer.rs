use crate::client::AppleStoreError;
use crate::ffi::{
    AAUTH_OK, AAUTH_SAP_PLATFORM_ANDROID, OwnedBuffer, aauth_sap_session, aauth_sap_session_create,
    aauth_sap_session_finish, aauth_sap_session_free, aauth_sap_session_request,
    aauth_sap_session_sign, last_sap_error_message,
};
use crate::playlist_artwork::STORE_BAG_URL;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use url::Url;

const STORE_USER_AGENT: &str = "Music/4.9.1 (Android 14; Pixel 8) AppleWebKit/537.36";
const BAG_TTL: Duration = Duration::from_secs(6 * 3600);

struct NativeSapSession {
    ptr: *mut aauth_sap_session,
}

unsafe impl Send for NativeSapSession {}

impl Drop for NativeSapSession {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                aauth_sap_session_free(self.ptr);
            }
            self.ptr = std::ptr::null_mut();
        }
    }
}

impl NativeSapSession {
    fn create(cert: &[u8]) -> Result<Self, AppleStoreError> {
        let mut ptr: *mut aauth_sap_session = std::ptr::null_mut();
        let st = unsafe {
            aauth_sap_session_create(
                cert.as_ptr(),
                cert.len(),
                AAUTH_SAP_PLATFORM_ANDROID,
                &mut ptr,
            )
        };
        if st != AAUTH_OK || ptr.is_null() {
            return Err(sap_error("aauth_sap_session_create", st));
        }
        Ok(Self { ptr })
    }

    fn request(&self) -> Result<Vec<u8>, AppleStoreError> {
        let mut buf = Default::default();
        let st = unsafe { aauth_sap_session_request(self.ptr, &mut buf) };
        let owned = OwnedBuffer(buf);
        if st != AAUTH_OK {
            return Err(sap_error("aauth_sap_session_request", st));
        }
        Ok(owned.to_vec())
    }

    fn finish(&mut self, reply: &[u8]) -> Result<(), AppleStoreError> {
        let st = unsafe { aauth_sap_session_finish(self.ptr, reply.as_ptr(), reply.len()) };
        if st != AAUTH_OK {
            return Err(sap_error("aauth_sap_session_finish", st));
        }
        Ok(())
    }

    fn sign(&self, payload: &[u8]) -> Result<Vec<u8>, AppleStoreError> {
        let mut buf = Default::default();
        let st =
            unsafe { aauth_sap_session_sign(self.ptr, payload.as_ptr(), payload.len(), &mut buf) };
        let owned = OwnedBuffer(buf);
        if st != AAUTH_OK {
            return Err(sap_error("aauth_sap_session_sign", st));
        }
        Ok(owned.to_vec())
    }
}

fn sap_error(op: &str, status: i32) -> AppleStoreError {
    let detail = last_sap_error_message();
    if detail.is_empty() {
        AppleStoreError::Store(format!("SAP {op} failed with status {status}"))
    } else {
        AppleStoreError::Store(format!("SAP {op} failed ({status}): {detail}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SignedActionRule {
    pub headers: Vec<String>,
    pub fields: Vec<String>,
    pub include_path: bool,
}

struct SapSignerState {
    bag: plist::Dictionary,
    bag_fetched_at: Instant,
    session: Option<NativeSapSession>,
}

pub(crate) struct AmpSapSigner {
    state: Mutex<Option<SapSignerState>>,
}

impl AmpSapSigner {
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(None),
        }
    }

    pub(crate) fn sign_amp_request(
        &self,
        method: &str,
        url_str: &str,
        headers: &[(String, String)],
        body: &[u8],
        dsid: Option<&str>,
    ) -> Result<Vec<(String, String)>, AppleStoreError> {
        if !matches!(method, "GET" | "POST" | "PUT" | "DELETE" | "PATCH") {
            return Ok(Vec::new());
        }
        let parsed_url = Url::parse(url_str)
            .map_err(|e| AppleStoreError::Store(format!("invalid AMP URL for SAP signing: {e}")))?;

        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppleStoreError::Store("SAP signer mutex poisoned".into()))?;

        let http = build_http_client()?;
        let need_bag = guard
            .as_ref()
            .is_none_or(|s| s.bag_fetched_at.elapsed() >= BAG_TTL);
        if need_bag {
            let bag = fetch_store_bag_dict(&http)?;
            if let Some(existing) = guard.as_mut() {
                existing.bag = bag;
                existing.bag_fetched_at = Instant::now();
            } else {
                *guard = Some(SapSignerState {
                    bag,
                    bag_fetched_at: Instant::now(),
                    session: None,
                });
            }
        }

        let state = guard.as_mut().unwrap();
        let Some(rule) = extract_signed_action_rule(&state.bag, parsed_url.path()) else {
            return Ok(Vec::new());
        };

        if state.session.is_none() {
            state.session = Some(establish_sap_session(&http, &state.bag)?);
        }

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let timestamp = format_request_timestamp(now_secs);

        let mut effective_headers: Vec<(String, String)> = headers.to_vec();
        let mut added_headers: Vec<(String, String)> = Vec::with_capacity(3);

        effective_headers.push(("X-Request-TimeStamp".into(), timestamp.clone()));
        added_headers.push(("X-Request-TimeStamp".into(), timestamp));

        let has_dsid = effective_headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("X-Dsid"));
        if !has_dsid && let Some(d) = dsid.map(str::trim).filter(|s| !s.is_empty()) {
            effective_headers.push(("X-Dsid".into(), d.to_owned()));
            added_headers.push(("X-Dsid".into(), d.to_owned()));
        }

        let payload = build_signing_payload(
            method,
            &parsed_url,
            &effective_headers,
            body,
            &rule,
            &state.bag,
        );

        let sig_bytes = match state.session.as_ref().unwrap().sign(payload.as_bytes()) {
            Ok(bytes) => bytes,
            Err(_) => {
                state.session = Some(establish_sap_session(&http, &state.bag)?);
                state.session.as_ref().unwrap().sign(payload.as_bytes())?
            }
        };

        added_headers.push(("X-Apple-ActionSignature".into(), B64.encode(sig_bytes)));
        Ok(added_headers)
    }
}

fn build_http_client() -> Result<reqwest::blocking::Client, AppleStoreError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(STORE_USER_AGENT)
        .build()
        .map_err(|e| AppleStoreError::Transport(e.to_string()))
}

fn fetch_store_bag_dict(
    http: &reqwest::blocking::Client,
) -> Result<plist::Dictionary, AppleStoreError> {
    let resp = http
        .get(STORE_BAG_URL)
        .header("Accept", "*/*")
        .header("Accept-Encoding", "identity")
        .send()
        .map_err(|e| AppleStoreError::Transport(format!("Store bag fetch failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppleStoreError::Store(format!(
            "Store bag returned HTTP {}",
            resp.status().as_u16()
        )));
    }
    let body = resp
        .bytes()
        .map_err(|e| AppleStoreError::Transport(format!("Store bag body read failed: {e}")))?;
    let val: plist::Value = plist::from_bytes(&body)
        .map_err(|e| AppleStoreError::Store(format!("Invalid Store bag plist: {e}")))?;
    unwrap_store_bag_dict(&val)
}

pub(crate) fn unwrap_store_bag_dict(
    val: &plist::Value,
) -> Result<plist::Dictionary, AppleStoreError> {
    let root = val
        .as_dictionary()
        .ok_or_else(|| AppleStoreError::Store("Store bag plist root is not a dictionary".into()))?;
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

fn establish_sap_session(
    http: &reqwest::blocking::Client,
    bag: &plist::Dictionary,
) -> Result<NativeSapSession, AppleStoreError> {
    let cert_url = bag
        .get("sign-sap-setup-cert")
        .and_then(|v| v.as_string())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppleStoreError::Store("Store bag missing sign-sap-setup-cert".into()))?;
    let setup_url = bag
        .get("sign-sap-setup")
        .and_then(|v| v.as_string())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppleStoreError::Store("Store bag missing sign-sap-setup".into()))?;

    let cert_resp = http
        .get(cert_url)
        .header("Accept", "*/*")
        .send()
        .map_err(|e| AppleStoreError::Transport(format!("SAP cert fetch failed: {e}")))?;
    if !cert_resp.status().is_success() {
        return Err(AppleStoreError::Store(format!(
            "SAP certificate endpoint returned HTTP {}",
            cert_resp.status().as_u16()
        )));
    }
    let cert_body = cert_resp
        .bytes()
        .map_err(|e| AppleStoreError::Transport(format!("SAP cert body failed: {e}")))?;
    let cert_plist: plist::Value = plist::from_bytes(&cert_body)
        .map_err(|e| AppleStoreError::Store(format!("Invalid SAP cert plist: {e}")))?;
    let cert_bytes = cert_plist
        .as_dictionary()
        .and_then(|d| d.get("sign-sap-setup-cert"))
        .and_then(|v| v.as_data())
        .filter(|b| !b.is_empty())
        .ok_or_else(|| {
            AppleStoreError::Store("SAP certificate plist missing sign-sap-setup-cert".into())
        })?;

    let mut session = NativeSapSession::create(cert_bytes)?;
    let req_bytes = session.request()?;

    let mut setup_doc = plist::Dictionary::new();
    setup_doc.insert(
        "sign-sap-setup-buffer".into(),
        plist::Value::Data(req_bytes),
    );
    let mut setup_xml = Vec::new();
    plist::Value::Dictionary(setup_doc)
        .to_writer_xml(&mut setup_xml)
        .map_err(|e| AppleStoreError::Store(format!("SAP setup plist encode failed: {e}")))?;

    let setup_resp = http
        .post(setup_url)
        .header("Content-Type", "application/x-apple-plist")
        .header("Accept", "*/*")
        .body(setup_xml)
        .send()
        .map_err(|e| AppleStoreError::Transport(format!("SAP setup POST failed: {e}")))?;
    if !setup_resp.status().is_success() {
        return Err(AppleStoreError::Store(format!(
            "SAP setup endpoint returned HTTP {}",
            setup_resp.status().as_u16()
        )));
    }
    let setup_body = setup_resp
        .bytes()
        .map_err(|e| AppleStoreError::Transport(format!("SAP setup body failed: {e}")))?;
    let setup_plist: plist::Value = plist::from_bytes(&setup_body)
        .map_err(|e| AppleStoreError::Store(format!("Invalid SAP setup plist: {e}")))?;
    let reply_bytes = setup_plist
        .as_dictionary()
        .and_then(|d| d.get("sign-sap-setup-buffer"))
        .and_then(|v| v.as_data())
        .filter(|b| !b.is_empty())
        .ok_or_else(|| {
            AppleStoreError::Store("SAP setup response missing sign-sap-setup-buffer".into())
        })?;

    session.finish(reply_bytes)?;
    Ok(session)
}

pub(crate) fn extract_signed_action_rule(
    bag: &plist::Dictionary,
    url_path: &str,
) -> Option<SignedActionRule> {
    let signed_actions = bag.get("signed-actions")?.as_dictionary()?;
    let segments: Vec<&str> = url_path.split('/').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        return None;
    }

    let key_path: Vec<String> = if segments.len() >= 2 {
        let last = segments[segments.len() - 1].to_owned();
        let prefix = if url_path.starts_with("/v1/me/social/") {
            "/v1/me/social/".to_owned()
        } else if url_path.starts_with("/v1/social/") {
            "/v1/social/".to_owned()
        } else {
            format!("/{}/", segments[..segments.len() - 1].join("/"))
        };
        vec![prefix, last]
    } else {
        segments
            .into_iter()
            .map(|s| {
                if s == "v1" {
                    "/v1/".to_owned()
                } else {
                    s.to_owned()
                }
            })
            .collect()
    };

    let mut current = signed_actions;
    for (idx, key) in key_path.iter().enumerate() {
        let val = current.get(key)?;
        if idx + 1 == key_path.len() {
            let rule_dict = val.as_dictionary()?;
            let headers = rule_dict
                .get("headers")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_string().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let fields = rule_dict
                .get("fields")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_string().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let include_path = rule_dict
                .get("path")
                .and_then(|v| v.as_boolean())
                .unwrap_or(false);
            return Some(SignedActionRule {
                headers,
                fields,
                include_path,
            });
        }
        current = val.as_dictionary()?;
    }
    None
}

pub(crate) fn build_signing_payload(
    method: &str,
    url: &Url,
    headers: &[(String, String)],
    body: &[u8],
    rule: &SignedActionRule,
    bag: &plist::Dictionary,
) -> String {
    if method == "POST"
        && !body.is_empty()
        && matches_sign_sap_request(url, bag)
        && let Ok(body_str) = std::str::from_utf8(body)
        && !body_str.is_empty()
    {
        return body_str.to_owned();
    }

    let mut out = String::new();

    for name in &rule.headers {
        if let Some((_, val)) = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)) {
            out.push_str(val.trim());
        }
    }

    if !rule.fields.is_empty() {
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        for name in &rule.fields {
            if let Some((_, val)) = pairs.iter().find(|(k, _)| k == name) {
                out.push_str(val.trim());
            }
        }
    }

    if rule.include_path {
        out.push_str(url.path());
    }

    out
}

fn matches_sign_sap_request(url: &Url, bag: &plist::Dictionary) -> bool {
    let Some(map) = bag.get("sign-sap-request").and_then(|v| v.as_dictionary()) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let path = url.path();
    for (domain_key, prefixes) in map {
        let host_matches = host.eq_ignore_ascii_case(domain_key)
            || host
                .to_ascii_lowercase()
                .ends_with(&format!(".{}", domain_key.to_ascii_lowercase()));
        if !host_matches {
            continue;
        }
        if let Some(arr) = prefixes.as_array() {
            for item in arr {
                if let Some(prefix) = item.as_string()
                    && !prefix.is_empty()
                    && path.starts_with(prefix)
                {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn format_request_timestamp(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    let sec = secs_of_day % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    format!("{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02} +0000")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bag() -> plist::Dictionary {
        let mut profile_rule = plist::Dictionary::new();
        profile_rule.insert(
            "headers".into(),
            plist::Value::Array(vec![
                plist::Value::String("X-Dsid".into()),
                plist::Value::String("X-Request-TimeStamp".into()),
            ]),
        );
        profile_rule.insert(
            "fields".into(),
            plist::Value::Array(vec![plist::Value::String("include".into())]),
        );
        profile_rule.insert("path".into(), plist::Value::Boolean(true));

        let mut me_social = plist::Dictionary::new();
        me_social.insert("profile".into(), plist::Value::Dictionary(profile_rule));

        let mut social_profiles_rule = plist::Dictionary::new();
        social_profiles_rule.insert(
            "headers".into(),
            plist::Value::Array(vec![plist::Value::String("X-Request-TimeStamp".into())]),
        );
        social_profiles_rule.insert(
            "fields".into(),
            plist::Value::Array(vec![plist::Value::String("ids".into())]),
        );
        social_profiles_rule.insert("path".into(), plist::Value::Boolean(true));

        let mut social = plist::Dictionary::new();
        social.insert(
            "social-profiles".into(),
            plist::Value::Dictionary(social_profiles_rule),
        );

        let mut signed_actions = plist::Dictionary::new();
        signed_actions.insert("/v1/me/social/".into(), plist::Value::Dictionary(me_social));
        signed_actions.insert("/v1/social/".into(), plist::Value::Dictionary(social));

        let mut bag = plist::Dictionary::new();
        bag.insert(
            "signed-actions".into(),
            plist::Value::Dictionary(signed_actions),
        );
        bag
    }

    #[test]
    fn extracts_social_signed_action_rules() {
        let bag = sample_bag();
        let me_rule = extract_signed_action_rule(&bag, "/v1/me/social/profile").unwrap();
        assert_eq!(me_rule.headers, vec!["X-Dsid", "X-Request-TimeStamp"]);
        assert_eq!(me_rule.fields, vec!["include"]);
        assert!(me_rule.include_path);

        let other_rule = extract_signed_action_rule(&bag, "/v1/social/id/social-profiles").unwrap();
        assert_eq!(other_rule.headers, vec!["X-Request-TimeStamp"]);
        assert_eq!(other_rule.fields, vec!["ids"]);
        assert!(other_rule.include_path);

        assert!(extract_signed_action_rule(&bag, "/v1/catalog/us/albums/123").is_none());
    }

    #[test]
    fn builds_signing_payload_from_rule() {
        let bag = sample_bag();
        let rule = extract_signed_action_rule(&bag, "/v1/me/social/profile").unwrap();
        let url = Url::parse(
            "https://example.invalid/v1/me/social/profile?include=followers%2Cfollowees&l=en-GB",
        )
        .unwrap();
        let headers = vec![
            ("x-dsid".into(), " 123456789 ".into()),
            (
                "X-Request-TimeStamp".into(),
                "2026-12-15 08:55:00 +0000".into(),
            ),
        ];

        let payload = build_signing_payload("GET", &url, &headers, &[], &rule, &bag);
        assert_eq!(
            payload,
            "1234567892026-12-15 08:55:00 +0000followers,followees/v1/me/social/profile"
        );
    }

    #[test]
    fn formats_utc_request_timestamp() {
        assert_eq!(format_request_timestamp(0), "1970-01-01 00:00:00 +0000");
        assert_eq!(
            format_request_timestamp(1_797_324_900),
            "2026-12-15 08:55:00 +0000"
        );
    }
}
