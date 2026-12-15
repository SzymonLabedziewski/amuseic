use super::mapping::{artwork_from_value, attr_str, lockup_from_value};
use crate::client::{AmpClient, ApiError};
use amuseic_core::models::{LockupItem, PageData, ShelfSection};
use amuseic_core::resource_map::{ResourceMapper, extract_data_identifiers};
use serde_json::Value;
use std::collections::HashMap;

pub async fn fetch_social_profile_page(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    handle: &str,
) -> Result<PageData, ApiError> {
    let clean_handle = handle.trim().trim_start_matches('@');
    let mut is_owner = clean_handle.is_empty() || clean_handle.eq_ignore_ascii_case("me");
    let mut profile_id = if is_owner {
        "me".to_owned()
    } else {
        String::new()
    };
    let mut resolved_fallback: Option<Value> = None;

    if !is_owner {
        if let Ok(resolved) =
            crate::extended_endpoints::resolve_social_handle(client, lang, clean_handle).await
        {
            if let Some(me_res) = resolved.pointer("/resources/personal-social-profiles/me") {
                is_owner = true;
                profile_id = me_res
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("me")
                    .to_owned();
            } else if let Some(pid) = resolved.pointer("/data/0/id").and_then(Value::as_str) {
                profile_id = pid.to_owned();
                if let Some(res) = resolved.pointer(&format!("/resources/social-profiles/{pid}"))
                    && attr_str(res, "followState") == "self"
                {
                    is_owner = true;
                }
            }
            resolved_fallback = Some(resolved);
        } else if !clean_handle.is_empty() {
            profile_id = clean_handle.to_owned();
        }
    }

    let body = if is_owner {
        match crate::extended_endpoints::fetch_me_social_profile(client, lang, false).await {
            Ok(v) => v,
            Err(e) => match resolved_fallback.take() {
                Some(v) => v,
                None => return Err(e),
            },
        }
    } else if !profile_id.is_empty() {
        match crate::extended_endpoints::fetch_social_profiles(
            client,
            sf,
            lang,
            &[profile_id.as_str()],
        )
        .await
        {
            Ok(v) => v,
            Err(e) => match resolved_fallback.take() {
                Some(v) => v,
                None => return Err(e),
            },
        }
    } else {
        match resolved_fallback.take() {
            Some(v) => v,
            None => crate::extended_endpoints::fetch_me_social_profile(client, lang, false).await?,
        }
    };

    let pmap = ResourceMapper::from_response(&body);
    let prof = extract_data_identifiers(&body)
        .first()
        .and_then(|d| pmap.resource(&d.id, &d.resource_type))
        .or_else(|| {
            pmap.resources_for_type("personal-social-profiles")
                .into_iter()
                .next()
        })
        .or_else(|| {
            pmap.resources_for_type("social-profiles")
                .into_iter()
                .next()
        })
        .or_else(|| body.pointer("/data/0"));

    let resolved_id = prof
        .and_then(|p| p.get("id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| profile_id.clone());

    let handle_out = prof
        .map(|p| attr_str(p, "handle"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if clean_handle.eq_ignore_ascii_case("me") {
                String::new()
            } else {
                clean_handle.to_owned()
            }
        });

    let title = prof
        .map(|p| attr_str(p, "name"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if !handle_out.is_empty() {
                format!("@{handle_out}")
            } else {
                "Profile".to_owned()
            }
        });

    let subtitle = if !handle_out.is_empty() {
        format!("@{handle_out}")
    } else {
        String::new()
    };

    let raw_follow_state = prof.map(|p| attr_str(p, "followState")).unwrap_or_default();
    let is_own_profile = is_owner || raw_follow_state == "self";
    let follow_state = if is_own_profile {
        "self".to_owned()
    } else if !raw_follow_state.is_empty() {
        raw_follow_state
    } else {
        "notFollowing".to_owned()
    };

    let is_private_profile = prof
        .and_then(|p| p.pointer("/attributes/isPrivate"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let is_verified_profile = prof
        .and_then(|p| p.pointer("/attributes/isVerified"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let hide_listening_to = prof
        .and_then(|p| p.pointer("/attributes/hideListeningTo"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut pending_followers_count = prof
        .and_then(|p| p.pointer("/attributes/pendingFollowersCount"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;

    let mut shelves = Vec::new();
    if let Some(p) = prof {
        if is_own_profile {
            let pending_items: Vec<LockupItem> = pmap
                .related(p, "pending-followers")
                .into_iter()
                .map(lockup_from_value)
                .filter(|l| !l.id.is_empty() && !l.title.is_empty())
                .collect();
            if !pending_items.is_empty() {
                if pending_followers_count == 0 {
                    pending_followers_count = pending_items.len() as u32;
                }
                shelves.push(ShelfSection {
                    id: "profile-pending-followers".into(),
                    title: "Follow Requests".into(),
                    kind: "pending_followers".into(),
                    items: pending_items,
                    ..Default::default()
                });
            }
        }

        for (rel, label, shelf_kind) in [
            ("listening-to", "Listening To", "lockup"),
            ("shared-playlists", "Playlists", "lockup"),
            ("followers", "Followers", "circle_lockup"),
            ("followees", "Following", "circle_lockup"),
        ] {
            let items: Vec<LockupItem> = pmap
                .related(p, rel)
                .into_iter()
                .map(lockup_from_value)
                .filter(|l| !l.title.is_empty())
                .collect();
            if !items.is_empty() {
                shelves.push(ShelfSection {
                    id: format!("profile-{rel}"),
                    title: label.into(),
                    kind: shelf_kind.into(),
                    items,
                    ..Default::default()
                });
            }
        }
    }

    let share_url = prof
        .map(|p| attr_str(p, "url"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if !handle_out.is_empty() {
                format!("https://music.apple.com/profile/{handle_out}")
            } else {
                String::new()
            }
        });

    let editorial_notes = if !is_own_profile && shelves.is_empty() && is_private_profile {
        "This is a private profile. Before you can see its contents, the owner has to approve your request to follow them.".to_owned()
    } else {
        String::new()
    };

    Ok(PageData {
        title,
        subtitle,
        artwork_url: prof.map(|p| artwork_from_value(p, 300)).unwrap_or_default(),
        editorial_notes,
        resource_id: resolved_id,
        resource_kind: "social-profiles".into(),
        share_url,
        is_favorited: follow_state == "following",
        follow_state,
        is_own_profile,
        is_private_profile,
        is_verified_profile,
        hide_listening_to,
        pending_followers_count,
        shelves,
        ..Default::default()
    })
}

pub async fn fetch_social_profile_editor_data(
    client: &AmpClient,
    lang: &str,
) -> Result<Value, ApiError> {
    let (body_res, sug_res) = tokio::join!(
        crate::extended_endpoints::fetch_me_social_profile(client, lang, true),
        crate::extended_endpoints::fetch_suggested_handles(client, lang),
    );
    let body = body_res?;
    let suggested_handles: Vec<String> = sug_res
        .ok()
        .and_then(|v| {
            v.pointer("/results/suggestedHandles")
                .or_else(|| v.pointer("/meta/suggestedHandles"))
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.trim().trim_start_matches('@').to_owned())
                        .filter(|s| !s.is_empty())
                        .take(5)
                        .collect()
                })
        })
        .unwrap_or_default();
    let pmap = ResourceMapper::from_response(&body);
    let prof = extract_data_identifiers(&body)
        .first()
        .and_then(|d| pmap.resource(&d.id, &d.resource_type))
        .or_else(|| {
            pmap.resources_for_type("personal-social-profiles")
                .into_iter()
                .next()
        })
        .or_else(|| {
            pmap.resources_for_type("social-profiles")
                .into_iter()
                .next()
        })
        .or_else(|| body.pointer("/data/0"));

    let id = prof
        .and_then(|p| p.get("id"))
        .and_then(Value::as_str)
        .unwrap_or("me");
    let name = prof.map(|p| attr_str(p, "name")).unwrap_or_default();
    let handle = prof.map(|p| attr_str(p, "handle")).unwrap_or_default();
    let artwork_url = prof.map(|p| artwork_from_value(p, 240)).unwrap_or_default();
    let is_private = prof
        .and_then(|p| p.pointer("/attributes/isPrivate"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let hide_listening_to = prof
        .and_then(|p| p.pointer("/attributes/hideListeningTo"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let shareable_playlists: Vec<Value> = prof
        .map(|p| {
            pmap.related(p, "shareable-playlists")
                .into_iter()
                .filter_map(|pl| {
                    let pid = pl.get("id").and_then(Value::as_str)?;
                    let pname = attr_str(pl, "name");
                    if pid.is_empty() || pname.is_empty() {
                        return None;
                    }
                    let is_public = pl
                        .pointer("/attributes/isPublic")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let track_count = pl
                        .pointer("/attributes/trackCount")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    Some(serde_json::json!({
                        "id": pid,
                        "name": pname,
                        "artwork_url": artwork_from_value(pl, 120),
                        "is_public": is_public,
                        "track_count": track_count,
                    }))
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(serde_json::json!({
        "loaded": true,
        "id": id,
        "name": name,
        "handle": handle,
        "artwork_url": artwork_url,
        "is_private": is_private,
        "hide_listening_to": hide_listening_to,
        "suggested_handles": suggested_handles,
        "shareable_playlists": shareable_playlists,
    }))
}

pub async fn fetch_resolved_social_badging_map(
    client: &AmpClient,
    sf: &str,
    lang: &str,
    force_refresh: bool,
) -> Result<Value, ApiError> {
    let resp = crate::extended_endpoints::fetch_social_badging_map(client, force_refresh).await?;
    let Some(raw_map) = resp
        .body
        .pointer("/results/badgingMap")
        .and_then(Value::as_object)
    else {
        return Ok(serde_json::json!({}));
    };

    let mut item_to_profile_ids: Vec<(String, Vec<String>)> = Vec::with_capacity(raw_map.len());
    let mut unique_profile_ids: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();

    for (item_id, val) in raw_map {
        let mut pids: Vec<String> = Vec::new();
        if let Some(arr) = val.as_array() {
            for entry in arr {
                if let Some(s) = entry.as_str() {
                    if !s.is_empty() {
                        pids.push(s.to_owned());
                    }
                } else if let Some(s) = entry.get("id").and_then(Value::as_str)
                    && !s.is_empty()
                {
                    pids.push(s.to_owned());
                }
            }
        } else if let Some(arr) = val.get("socialProfileIds").and_then(Value::as_array) {
            for entry in arr {
                if let Some(s) = entry.as_str()
                    && !s.is_empty()
                {
                    pids.push(s.to_owned());
                }
            }
        }
        if !pids.is_empty() {
            for pid in &pids {
                unique_profile_ids.insert(pid.clone());
            }
            item_to_profile_ids.push((item_id.clone(), pids));
        }
    }

    if unique_profile_ids.is_empty() {
        return Ok(serde_json::json!({}));
    }

    let all_ids: Vec<String> = unique_profile_ids.into_iter().collect();
    let mut profile_lookup: HashMap<String, Value> = HashMap::new();
    for chunk in all_ids.chunks(100) {
        let refs: Vec<&str> = chunk.iter().map(String::as_str).collect();
        if let Ok(prof_body) =
            crate::extended_endpoints::fetch_social_profiles_light(client, sf, lang, &refs).await
        {
            let pmap = ResourceMapper::from_response(&prof_body);
            for prof in pmap.resources_for_type("social-profiles") {
                if let Some(pid) = prof.get("id").and_then(Value::as_str) {
                    let name = attr_str(prof, "name");
                    let handle = attr_str(prof, "handle");
                    let route_path = if !handle.is_empty() {
                        format!("/profile/{handle}")
                    } else {
                        format!("/profile/{pid}")
                    };
                    profile_lookup.insert(
                        pid.to_owned(),
                        serde_json::json!({
                            "id": pid,
                            "name": if !name.is_empty() { name } else { format!("@{handle}") },
                            "handle": handle,
                            "artwork_url": artwork_from_value(prof, 96),
                            "route_path": route_path,
                        }),
                    );
                }
            }
        }
    }

    let mut resolved = serde_json::Map::new();
    for (item_id, pids) in item_to_profile_ids {
        let friends: Vec<Value> = pids
            .into_iter()
            .filter_map(|pid| profile_lookup.get(&pid).cloned())
            .collect();
        if !friends.is_empty() {
            resolved.insert(item_id, Value::Array(friends));
        }
    }
    Ok(Value::Object(resolved))
}
