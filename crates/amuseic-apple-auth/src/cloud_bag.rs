use crate::client::{AppleStoreError, store_request_raw};
use crate::ffi::{aauth_client, aauth_store_session};

pub(crate) const STORE_BAG_URL: &str = "https://init.itunes.apple.com/bag.xml?ix=5";

#[derive(Debug, Clone)]
pub(crate) struct CloudBagUrls {
    pub cloud_add_computer: String,
    pub daap_base_url: String,
    pub cloud_assets_update: String,
}

pub(crate) fn fetch_store_bag_plist(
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

pub(crate) fn unwrap_store_bag_dict(
    val: &plist::Value,
) -> Result<plist::Dictionary, AppleStoreError> {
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

pub(crate) fn resolve_cloud_bag_urls(
    client: *mut aauth_client,
    session: *mut aauth_store_session,
) -> Result<CloudBagUrls, AppleStoreError> {
    let val = fetch_store_bag_plist(client, session)?;
    parse_cloud_bag_plist(&val)
}

pub(crate) fn extract_profile_image_uploader_url(
    val: &plist::Value,
) -> Result<String, AppleStoreError> {
    let bag = unwrap_store_bag_dict(val)?;
    bag.get("directUploaderRichPostImage")
        .and_then(|v| v.as_string())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_owned())
        .ok_or_else(|| {
            AppleStoreError::Store("Store bag missing directUploaderRichPostImage".into())
        })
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn extracts_profile_image_uploader_url_from_wrapped_bag() {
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
    }
}
