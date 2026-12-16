//! Pure DMAP binary wire encoder/decoder shared by DAAP library sync and
//! playlist artwork/cover-recipe edits.

/// Appends a single DMAP tag-length-value atom to `out`.
pub(crate) fn push_atom(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
}

/// Returns true for known DMAP container tags whose payloads hold nested atoms.
pub(crate) fn is_container(tag: [u8; 4]) -> bool {
    matches!(
        &tag,
        b"mlog"
            | b"mupd"
            | b"avdb"
            | b"aply"
            | b"mlcl"
            | b"mlit"
            | b"adbs"
            | b"adsr"
            | b"apso"
            | b"msrv"
            | b"mebs"
            | b"mebp"
            | b"merr"
            | b"mlck"
            | b"mudl"
    )
}

/// Iterates top-level `(tag, payload)` atoms in `buf`, stopping cleanly on
/// truncated or overflowing trailing bytes.
pub(crate) fn iter_atoms(mut buf: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        if buf.len() < 8 {
            return None;
        }
        let tag: [u8; 4] = buf[0..4].try_into().ok()?;
        let len = u32::from_be_bytes(buf[4..8].try_into().ok()?) as usize;
        let payload_end = 8usize.checked_add(len)?;
        if payload_end > buf.len() {
            buf = &[];
            return None;
        }
        let payload = &buf[8..payload_end];
        buf = &buf[payload_end..];
        Some((tag, payload))
    })
}

/// Recursively searches DMAP containers for the first 4-byte `u32` atom matching `target_tag`.
pub(crate) fn parse_u32_recursive(data: &[u8], target_tag: [u8; 4]) -> Option<u32> {
    for (tag, payload) in iter_atoms(data) {
        if tag == target_tag && payload.len() == 4 {
            return Some(u32::from_be_bytes(payload.try_into().ok()?));
        }
        if is_container(tag)
            && let Some(found) = parse_u32_recursive(payload, target_tag)
        {
            return Some(found);
        }
    }
    None
}

/// Decodes a 1-, 2-, 4-, or 8-byte big-endian unsigned DMAP integer.
pub(crate) fn decode_uint(val: &[u8]) -> Option<u64> {
    match val.len() {
        1 => Some(u64::from(val[0])),
        2 => Some(u64::from(u16::from_be_bytes(val.try_into().ok()?))),
        4 => Some(u64::from(u32::from_be_bytes(val.try_into().ok()?))),
        8 => Some(u64::from_be_bytes(val.try_into().ok()?)),
        _ => None,
    }
}

/// Decodes a trimmed non-empty UTF-8 DMAP string atom.
pub(crate) fn decode_str(val: &[u8]) -> Option<String> {
    std::str::from_utf8(val)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// Formats up to 240 printable ASCII bytes of an error response body for logs.
pub(crate) fn format_body_snippet(body: &[u8]) -> String {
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
