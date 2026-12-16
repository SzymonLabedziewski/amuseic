//! RAII Apple Cloud Library DAAP session (`/login` -> requests -> best-effort `/logout`).

use super::dmap;
use crate::client::{AppleStoreError, store_request_raw};
use crate::ffi::{aauth_client, aauth_store_session};

pub(crate) const DAAP_SUPPORTED_FEATURES: &str = "1643";

pub(crate) const DAAP_HEADERS: [(&str, &str); 5] = [
    ("Client-DAAP-Version", "3.9"),
    ("Client-Cloud-DAAP-Version", "1.6/UnknownAndroid"),
    ("X-DAAP-Supported-Features", DAAP_SUPPORTED_FEATURES),
    ("X-Apple-Private-Listening", "false"),
    ("Accept-Encoding", "identity"),
];

pub(crate) struct DaapSession {
    client: *mut aauth_client,
    session: *mut aauth_store_session,
    base_url: String,
    session_id: u32,
}

impl DaapSession {
    /// Opens a DAAP session via `GET /login` and parses `mlid`.
    pub(crate) fn open(
        client: *mut aauth_client,
        session: *mut aauth_store_session,
        daap_base_url: &str,
    ) -> Result<Self, AppleStoreError> {
        let base_url = daap_base_url.trim_end_matches('/').to_owned();
        let url = format!("{base_url}/login");
        let (status, body) = store_request_raw(client, session, &url, "GET", &DAAP_HEADERS, &[])?;
        if !(200..300).contains(&status) {
            return Err(AppleStoreError::Store(format!(
                "DAAP login returned HTTP {status}{}",
                dmap::format_body_snippet(&body)
            )));
        }
        let session_id = dmap::parse_u32_recursive(&body, *b"mlid").ok_or_else(|| {
            AppleStoreError::Store("DAAP login response missing session-id (mlid)".into())
        })?;
        Ok(Self {
            client,
            session,
            base_url,
            session_id,
        })
    }

    pub(crate) fn session_id(&self) -> u32 {
        self.session_id
    }

    pub(crate) fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Queries the current server library revision via `GET /update?revision-number=1`.
    pub(crate) fn update_revision(&self) -> Result<u32, AppleStoreError> {
        let url = format!(
            "{}/update?session-id={}&revision-number=1",
            self.base_url, self.session_id
        );
        let body = self.request("GET", &url, None, "DAAP update")?;
        dmap::parse_u32_recursive(&body, *b"musr").ok_or_else(|| {
            AppleStoreError::Store("DAAP update response missing revision (musr)".into())
        })
    }

    /// Queries the primary cloud database id (`miid`) at `revision`.
    pub(crate) fn database_id(&self, revision: u32) -> Result<u32, AppleStoreError> {
        let url = format!(
            "{}/databases?session-id={}&revision-number={revision}&delta=0",
            self.base_url, self.session_id
        );
        let body = self.request("GET", &url, None, "DAAP databases")?;
        dmap::parse_u32_recursive(&body, *b"miid").ok_or_else(|| {
            AppleStoreError::Store("DAAP databases response missing database id (miid)".into())
        })
    }

    pub(crate) fn get(&self, url: &str, label: &str) -> Result<Vec<u8>, AppleStoreError> {
        self.request("GET", url, None, label)
    }

    pub(crate) fn post_dmap(
        &self,
        url: &str,
        dmap_body: &[u8],
        label: &str,
    ) -> Result<Vec<u8>, AppleStoreError> {
        self.request("POST", url, Some(dmap_body), label)
    }

    /// Sends a signed DMAP POST and returns the raw `(status, body)` for callers
    /// that inspect DMAP status atoms (`mstt`/`musr`) directly.
    pub(crate) fn post_dmap_raw(
        &self,
        url: &str,
        dmap_body: &[u8],
    ) -> Result<(u16, Vec<u8>), AppleStoreError> {
        let mut headers: Vec<(&str, &str)> = DAAP_HEADERS.to_vec();
        headers.push(("Content-Type", "application/x-dmap-tagged"));
        store_request_raw(self.client, self.session, url, "POST", &headers, dmap_body)
    }

    /// Routes DAAP requests through `store_request_raw` (`StoreClient::request`) so
    /// they receive `X-Apple-ActionSignature` (SAP), live session cookies, Apple
    /// root certs, redirect re-signing, and up to 16 MiB per paginated response.
    fn request(
        &self,
        method: &str,
        url: &str,
        dmap_body: Option<&[u8]>,
        label: &str,
    ) -> Result<Vec<u8>, AppleStoreError> {
        let mut headers: Vec<(&str, &str)> = DAAP_HEADERS.to_vec();
        if dmap_body.is_some() {
            headers.push(("Content-Type", "application/x-dmap-tagged"));
        }
        let (status, body) = store_request_raw(
            self.client,
            self.session,
            url,
            method,
            &headers,
            dmap_body.unwrap_or(&[]),
        )?;
        if !(200..300).contains(&status) {
            return Err(AppleStoreError::Store(format!(
                "{label} returned HTTP {status}{}",
                dmap::format_body_snippet(&body)
            )));
        }
        Ok(body)
    }
}

impl Drop for DaapSession {
    fn drop(&mut self) {
        let url = format!("{}/logout?session-id={}", self.base_url, self.session_id);
        let _ = store_request_raw(self.client, self.session, &url, "GET", &DAAP_HEADERS, &[]);
    }
}
