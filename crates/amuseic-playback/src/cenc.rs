use crate::traits::PlaybackError;
use aes::Aes128;
use aes::cipher::{BlockDecryptMut, KeyIvInit, StreamCipher};
use std::collections::HashMap;
use std::sync::Arc;
use temari::rounds::Template as TemariTemplate;

pub const WIDEVINE_SYSTEM_ID: [u8; 16] = [
    0xed, 0xef, 0x8b, 0xa9, 0x79, 0xd6, 0x4a, 0xce, 0xa3, 0xc8, 0x27, 0xdc, 0xd5, 0x1d, 0x21, 0xed,
];

pub const ENHANCED_HLS_PREFETCH_KEY: [u8; 16] = [
    0x32, 0xb8, 0xad, 0xe1, 0x76, 0x9e, 0x26, 0xb1, 0xff, 0xb8, 0x98, 0x63, 0x52, 0x79, 0x3f, 0xc6,
];

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncryptionScheme {
    Cbcs,
    Cenc,
    Cbc1,
    Cens,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackEncryptionDefaults {
    pub scheme: EncryptionScheme,
    pub original_format: [u8; 4],
    pub crypt_byte_block: u8,
    pub skip_byte_block: u8,
    pub is_protected: bool,
    pub per_sample_iv_size: u8,
    pub default_kid: [u8; 16],
    pub default_constant_iv: Option<Vec<u8>>,
    pub default_sample_description_index: u32,
    pub default_sample_size: u32,
    pub extra_descriptions: Vec<TrackEncryptionDefaults>,
}

#[derive(Debug, Clone)]
struct SampleEncEntry {
    iv: Vec<u8>,
    subsamples: Vec<(u16, u32)>,
}

#[derive(Debug, Clone)]
struct SeigGroupEntry {
    crypt_byte_block: u8,
    skip_byte_block: u8,
    is_encrypted: bool,
    #[allow(dead_code)]
    iv_size: u8,
    kid: [u8; 16],
    constant_iv: Vec<u8>,
}

/// Samples that share one Temari decryption template, as `(offset, len)` ranges.
type TemariBatch = (Arc<TemariTemplate>, Vec<(usize, usize)>);

fn read_box_header(buf: &[u8], pos: usize) -> Option<(usize, usize, [u8; 4])> {
    if pos + 8 > buf.len() {
        return None;
    }
    let size32 = u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
    let fourcc: [u8; 4] = buf[pos + 4..pos + 8].try_into().ok()?;
    let (hdr_len, box_size) = if size32 == 1 && pos + 16 <= buf.len() {
        let s64 = u64::from_be_bytes(buf[pos + 8..pos + 16].try_into().ok()?) as usize;
        (16, s64)
    } else if size32 == 0 {
        (8, buf.len() - pos)
    } else {
        (8, size32)
    };
    if box_size < hdr_len || pos + box_size > buf.len() {
        return None;
    }
    Some((hdr_len, box_size, fourcc))
}

pub fn extract_pssh_boxes(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    collect_pssh_recursive(bytes, 0, bytes.len(), &mut out);
    out
}

/// Extracts `(timescale, elst_media_time, seg_tfdt)` from an fMP4 init + fragment.
pub fn extract_fmp4_timing(init: &[u8], seg: &[u8]) -> Option<(u32, u64, u64)> {
    let (timescale, elst_media_time) = extract_init_timing(init)?;
    let seg_tfdt = extract_seg_tfdt(seg)?;
    Some((timescale, elst_media_time, seg_tfdt))
}

fn extract_init_timing(buf: &[u8]) -> Option<(u32, u64)> {
    let mut timescale = None;
    let mut elst_media_time = 0u64;
    walk_init_timing(buf, 0, buf.len(), &mut timescale, &mut elst_media_time);
    timescale
        .filter(|&ts| ts > 0)
        .map(|ts| (ts, elst_media_time))
}

fn walk_init_timing(
    buf: &[u8],
    start: usize,
    end: usize,
    timescale: &mut Option<u32>,
    elst_media_time: &mut u64,
) {
    let mut pos = start;
    while pos < end {
        let Some((hdr, size, fourcc)) = read_box_header(&buf[..end], pos) else {
            break;
        };
        let p = &buf[pos + hdr..pos + size];
        match &fourcc {
            b"moov" | b"trak" | b"mdia" | b"edts" => {
                walk_init_timing(buf, pos + hdr, pos + size, timescale, elst_media_time);
            }
            b"mdhd" if p.len() >= 16 => {
                let version = p[0];
                if version == 0 && p.len() >= 16 {
                    *timescale = Some(u32::from_be_bytes([p[12], p[13], p[14], p[15]]));
                } else if version == 1 && p.len() >= 24 {
                    *timescale = Some(u32::from_be_bytes([p[20], p[21], p[22], p[23]]));
                }
            }
            b"elst" if p.len() >= 8 => {
                let version = p[0];
                let count = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
                if count >= 1 {
                    if version == 0 && p.len() >= 16 {
                        let mt = i32::from_be_bytes([p[12], p[13], p[14], p[15]]);
                        if mt > 0 {
                            *elst_media_time = mt as u64;
                        }
                    } else if version == 1 && p.len() >= 24 {
                        let mt = i64::from_be_bytes(p[16..24].try_into().unwrap_or([0; 8]));
                        if mt > 0 {
                            *elst_media_time = mt as u64;
                        }
                    }
                }
            }
            _ => {}
        }
        pos += size;
    }
}

fn extract_seg_tfdt(buf: &[u8]) -> Option<u64> {
    let mut pos = 0usize;
    while pos < buf.len() {
        let Some((hdr, size, fourcc)) = read_box_header(buf, pos) else {
            break;
        };
        if &fourcc == b"moof" {
            let moof_end = pos + size;
            let mut tpos = pos + hdr;
            while tpos < moof_end {
                let Some((thdr, tsize, tfourcc)) = read_box_header(&buf[..moof_end], tpos) else {
                    break;
                };
                if &tfourcc == b"traf" {
                    let traf_end = tpos + tsize;
                    let mut cpos = tpos + thdr;
                    while cpos < traf_end {
                        let Some((chdr, csize, cfourcc)) = read_box_header(&buf[..traf_end], cpos)
                        else {
                            break;
                        };
                        if &cfourcc == b"tfdt" {
                            let p = &buf[cpos + chdr..cpos + csize];
                            if p.len() >= 8 && p[0] == 0 {
                                return Some(u32::from_be_bytes([p[4], p[5], p[6], p[7]]) as u64);
                            } else if p.len() >= 12 && p[0] == 1 {
                                return Some(u64::from_be_bytes(
                                    p[4..12].try_into().unwrap_or([0; 8]),
                                ));
                            }
                        }
                        cpos += csize;
                    }
                }
                tpos += tsize;
            }
        }
        pos += size;
    }
    None
}

fn collect_pssh_recursive(buf: &[u8], start: usize, end: usize, out: &mut Vec<Vec<u8>>) {
    let mut pos = start;
    while pos < end {
        let Some((hdr, size, fourcc)) = read_box_header(&buf[..end], pos) else {
            break;
        };
        if &fourcc == b"pssh" {
            out.push(buf[pos..pos + size].to_vec());
        } else if matches!(&fourcc, b"moov" | b"moof" | b"trak") {
            collect_pssh_recursive(buf, pos + hdr, pos + size, out);
        }
        pos += size;
    }
}

pub fn parse_and_unencrypt_init(
    init_bytes: &[u8],
) -> Result<(Vec<u8>, Option<TrackEncryptionDefaults>), PlaybackError> {
    let mut out = init_bytes.to_vec();
    let mut found_defaults: Option<TrackEncryptionDefaults> = None;
    let mut trex_defaults: Option<(u32, u32)> = None;

    let mut pos = 0usize;
    while let Some((hdr, size, fourcc)) = read_box_header(&out, pos) {
        if &fourcc == b"moov" {
            let end = pos + size;
            walk_moov_mut(
                &mut out,
                pos + hdr,
                end,
                &mut found_defaults,
                &mut trex_defaults,
            );
        }
        pos += size;
    }

    if let (Some(def), Some((desc_idx, sample_sz))) = (found_defaults.as_mut(), trex_defaults) {
        def.default_sample_description_index = desc_idx.max(1);
        def.default_sample_size = sample_sz;
    }

    Ok((out, found_defaults))
}

fn walk_moov_mut(
    buf: &mut [u8],
    start: usize,
    end: usize,
    found: &mut Option<TrackEncryptionDefaults>,
    trex_defaults: &mut Option<(u32, u32)>,
) {
    let mut pos = start;
    while pos < end {
        let Some((hdr, size, fourcc)) = read_box_header(&buf[..end], pos) else {
            break;
        };
        if &fourcc == b"pssh" {
            buf[pos + 4..pos + 8].copy_from_slice(b"free");
        } else if &fourcc == b"trex" && pos + hdr + 20 <= pos + size {
            let p = &buf[pos + hdr..pos + size];
            let desc_idx = u32::from_be_bytes([p[8], p[9], p[10], p[11]]).max(1);
            let sample_sz = u32::from_be_bytes([p[16], p[17], p[18], p[19]]);
            if trex_defaults.is_none() {
                *trex_defaults = Some((desc_idx, sample_sz));
            }
        } else if &fourcc == b"stsd" && pos + hdr + 8 <= pos + size {
            walk_stsd_mut(buf, pos + hdr + 8, pos + size, found);
            let entry_count = u32::from_be_bytes([
                buf[pos + hdr + 4],
                buf[pos + hdr + 5],
                buf[pos + hdr + 6],
                buf[pos + hdr + 7],
            ]);
            if entry_count > 1 {
                buf[pos + hdr + 4..pos + hdr + 8].copy_from_slice(&1u32.to_be_bytes());
            }
        } else if matches!(&fourcc, b"trak" | b"mdia" | b"minf" | b"stbl" | b"mvex") {
            walk_moov_mut(buf, pos + hdr, pos + size, found, trex_defaults);
        }
        pos += size;
    }
}

fn walk_stsd_mut(
    buf: &mut [u8],
    start: usize,
    end: usize,
    found: &mut Option<TrackEncryptionDefaults>,
) {
    let mut pos = start;
    while pos < end {
        let Some((hdr, size, fourcc)) = read_box_header(&buf[..end], pos) else {
            break;
        };
        if matches!(
            &fourcc,
            b"enca" | b"encv" | b"mp4a" | b"alac" | b"ec-3" | b"ac-3" | b"drms"
        ) {
            let payload_start = pos + hdr;
            let entry_end = pos + size;
            let mut stripped = None;
            let guess = if &fourcc == b"encv" {
                payload_start + 78
            } else if payload_start + 10 <= entry_end {
                let version = u16::from_be_bytes([buf[payload_start + 8], buf[payload_start + 9]]);
                match version {
                    0 => payload_start + 28,
                    1 => payload_start + 44,
                    2 => payload_start + 64,
                    _ => payload_start + 28,
                }
            } else {
                payload_start + 28
            };
            if guess < entry_end {
                stripped = inspect_and_strip_sinf(buf, guess, entry_end);
            }
            if stripped.is_none() && entry_end > payload_start + 16 {
                let mut k = payload_start + 8;
                while k + 12 <= entry_end {
                    if &buf[k + 4..k + 8] == b"sinf"
                        && let Some((_, ssize, _)) = read_box_header(&buf[..entry_end], k)
                        && ssize >= 12
                    {
                        stripped = inspect_and_strip_sinf(buf, k, k + ssize);
                        if stripped.is_some() {
                            break;
                        }
                    }
                    k += 1;
                }
            }
            if let Some(defaults) = stripped {
                if &fourcc == b"enca" || &fourcc == b"encv" || &fourcc == b"drms" {
                    buf[pos + 4..pos + 8].copy_from_slice(&defaults.original_format);
                }
                if let Some(primary) = found.as_mut() {
                    primary.extra_descriptions.push(defaults);
                } else {
                    *found = Some(defaults);
                }
            } else if found.is_some() {
                // Keep 1-to-1 sample_description_index alignment when a clear entry follows an encrypted one.
                if let Some(primary) = found.as_mut() {
                    primary.extra_descriptions.push(TrackEncryptionDefaults {
                        scheme: EncryptionScheme::Cbcs,
                        original_format: fourcc,
                        crypt_byte_block: 0,
                        skip_byte_block: 0,
                        is_protected: false,
                        per_sample_iv_size: 0,
                        default_kid: [0u8; 16],
                        default_constant_iv: None,
                        default_sample_description_index: 1,
                        default_sample_size: 0,
                        extra_descriptions: Vec::new(),
                    });
                }
            }
        }
        pos += size;
    }
}

fn inspect_and_strip_sinf(
    buf: &mut [u8],
    start: usize,
    end: usize,
) -> Option<TrackEncryptionDefaults> {
    let mut pos = start;
    while pos < end {
        let Some((hdr, size, fourcc)) = read_box_header(&buf[..end], pos) else {
            break;
        };
        if &fourcc == b"sinf" {
            let parsed = parse_sinf(&buf[pos + hdr..pos + size]);
            buf[pos + 4..pos + 8].copy_from_slice(b"free");
            return parsed;
        }
        pos += size;
    }
    None
}

fn parse_sinf(sinf_payload: &[u8]) -> Option<TrackEncryptionDefaults> {
    let mut original_format = *b"mp4a";
    let mut scheme = EncryptionScheme::Cbcs;
    let mut tenc_data: Option<&[u8]> = None;

    let mut pos = 0usize;
    while let Some((hdr, size, fourcc)) = read_box_header(sinf_payload, pos) {
        let p = &sinf_payload[pos + hdr..pos + size];
        match &fourcc {
            b"frma" if p.len() >= 4 => {
                original_format = p[0..4].try_into().ok()?;
            }
            b"schm" if p.len() >= 8 => {
                let s = &p[4..8];
                scheme = match s {
                    b"cbcs" => EncryptionScheme::Cbcs,
                    b"cenc" => EncryptionScheme::Cenc,
                    b"cbc1" => EncryptionScheme::Cbc1,
                    b"cens" => EncryptionScheme::Cens,
                    _ => EncryptionScheme::Cbcs,
                };
            }
            b"schi" => {
                let mut sp = 0usize;
                while let Some((sh, ss, scc)) = read_box_header(p, sp) {
                    if &scc == b"tenc" {
                        tenc_data = Some(&p[sp + sh..sp + ss]);
                    }
                    sp += ss;
                }
            }
            _ => {}
        }
        pos += size;
    }

    let t = tenc_data?;
    if t.len() < 24 {
        return None;
    }
    let version = t[0];
    let (crypt_byte_block, skip_byte_block) = if version >= 1 {
        (t[5] >> 4, t[5] & 0x0f)
    } else {
        (0, 0)
    };
    let is_protected = t[6] != 0;
    let per_sample_iv_size = t[7];
    let default_kid: [u8; 16] = t[8..24].try_into().ok()?;
    let default_constant_iv = if is_protected && per_sample_iv_size == 0 && t.len() >= 25 {
        let iv_len = t[24] as usize;
        if t.len() >= 25 + iv_len {
            Some(t[25..25 + iv_len].to_vec())
        } else {
            None
        }
    } else {
        None
    };

    Some(TrackEncryptionDefaults {
        scheme,
        original_format,
        crypt_byte_block,
        skip_byte_block,
        is_protected,
        per_sample_iv_size,
        default_kid,
        default_constant_iv,
        default_sample_description_index: 1,
        default_sample_size: 0,
        extra_descriptions: Vec::new(),
    })
}

pub fn decrypt_fmp4_parts(
    init_bytes: &[u8],
    media_segments: &[Vec<u8>],
    keys: &HashMap<[u8; 16], [u8; 16]>,
) -> Result<(Vec<u8>, Vec<Vec<u8>>), PlaybackError> {
    let (plain_init, defaults) = parse_and_unencrypt_init(init_bytes)?;
    let Some(def) = defaults else {
        return Err(PlaybackError::DrmRequired(
            "init segment missing sinf/tenc encryption defaults".into(),
        ));
    };
    let mut out_segs = Vec::with_capacity(media_segments.len());
    for seg in media_segments {
        out_segs.push(decrypt_fragment_buffer(seg, Some(&def), keys)?);
    }
    Ok((plain_init, out_segs))
}

pub fn decrypt_fmp4_stream(
    init_bytes: &[u8],
    media_segments: &[Vec<u8>],
    keys: &HashMap<[u8; 16], [u8; 16]>,
) -> Result<Vec<u8>, PlaybackError> {
    let (mut out, segs) = decrypt_fmp4_parts(init_bytes, media_segments, keys)?;
    for decrypted_seg in segs {
        out.extend_from_slice(&decrypted_seg);
    }
    Ok(out)
}

pub fn decrypt_fragment_buffer(
    buf: &[u8],
    defaults: Option<&TrackEncryptionDefaults>,
    keys: &HashMap<[u8; 16], [u8; 16]>,
) -> Result<Vec<u8>, PlaybackError> {
    decrypt_fragment_buffer_with_temari(buf, defaults, keys, &HashMap::new())
}

pub fn decrypt_fragment_buffer_with_temari(
    buf: &[u8],
    defaults: Option<&TrackEncryptionDefaults>,
    keys: &HashMap<[u8; 16], [u8; 16]>,
    fairplay_templates: &HashMap<[u8; 16], Arc<TemariTemplate>>,
) -> Result<Vec<u8>, PlaybackError> {
    let mut out = buf.to_vec();
    let mut top_defaults = defaults.cloned();

    let mut pos = 0usize;
    let mut pending_moof: Option<usize> = None;

    while pos < out.len() {
        let Some((hdr, size, fourcc)) = read_box_header(&out, pos) else {
            break;
        };
        if &fourcc == b"moov" {
            let mut moov_defaults: Option<TrackEncryptionDefaults> = None;
            let mut trex_defaults: Option<(u32, u32)> = None;
            walk_moov_mut(
                &mut out,
                pos + hdr,
                pos + size,
                &mut moov_defaults,
                &mut trex_defaults,
            );
            if moov_defaults.is_some() {
                top_defaults = moov_defaults;
            }
            if let (Some(def), Some((desc_idx, sample_sz))) = (top_defaults.as_mut(), trex_defaults)
            {
                def.default_sample_description_index = desc_idx.max(1);
                def.default_sample_size = sample_sz;
            }
        } else if &fourcc == b"moof" {
            pending_moof = Some(pos);
        } else if &fourcc == b"mdat"
            && let Some(moof_pos) = pending_moof.take()
        {
            let Some(def) = top_defaults.as_ref() else {
                return Err(PlaybackError::DrmRequired(
                    "fMP4 moof+mdat encountered before sinf/tenc defaults".into(),
                ));
            };
            decrypt_moof_mdat_pair(&mut out, moof_pos, pos, hdr, def, keys, fairplay_templates)?;
        }
        pos += size;
    }

    Ok(out)
}

fn decrypt_moof_mdat_pair(
    buf: &mut [u8],
    moof_pos: usize,
    mdat_pos: usize,
    mdat_hdr: usize,
    defaults: &TrackEncryptionDefaults,
    keys: &HashMap<[u8; 16], [u8; 16]>,
    fairplay_templates: &HashMap<[u8; 16], Arc<TemariTemplate>>,
) -> Result<(), PlaybackError> {
    let Some((moof_hdr, moof_size, _)) = read_box_header(buf, moof_pos) else {
        return Ok(());
    };
    let moof_end = moof_pos + moof_size;

    let mut default_sample_size = defaults.default_sample_size;
    let mut sample_description_index = defaults.default_sample_description_index.max(1);
    let mut trun_runs: Vec<(Option<i32>, Vec<u32>)> = Vec::new();
    let mut senc_range: Option<(usize, usize)> = None;
    let mut seig_entries: Vec<SeigGroupEntry> = Vec::new();
    let mut sbgp_sample_group_indices: Vec<u32> = Vec::new();
    let mut senc_iv_size = defaults.per_sample_iv_size;

    let mut tpos = moof_pos + moof_hdr;
    while tpos < moof_end {
        let Some((thdr, tsize, tfourcc)) = read_box_header(&buf[..moof_end], tpos) else {
            break;
        };
        if &tfourcc == b"traf" {
            let traf_end = tpos + tsize;
            let mut cpos = tpos + thdr;
            while cpos < traf_end {
                let Some((chdr, csize, cfourcc)) = read_box_header(&buf[..traf_end], cpos) else {
                    break;
                };
                let p = &buf[cpos + chdr..cpos + csize];
                match &cfourcc {
                    b"tfhd" => {
                        let (desc_idx, dss) = parse_tfhd(
                            p,
                            defaults.default_sample_description_index.max(1),
                            defaults.default_sample_size,
                        );
                        sample_description_index = desc_idx;
                        default_sample_size = dss;
                    }
                    b"trun" => {
                        let (off, sizes) = parse_trun(p, default_sample_size);
                        trun_runs.push((off, sizes));
                    }
                    b"senc" => {
                        senc_range = Some((cpos + chdr, cpos + csize));
                        buf[cpos + 4..cpos + 8].copy_from_slice(b"free");
                    }
                    b"saiz" | b"saio" => {
                        buf[cpos + 4..cpos + 8].copy_from_slice(b"free");
                    }
                    b"sgpd" if p.len() >= 8 && &p[4..8] == b"seig" => {
                        seig_entries = parse_sgpd_seig(p);
                    }
                    b"sbgp" if p.len() >= 8 && &p[4..8] == b"seig" => {
                        sbgp_sample_group_indices = parse_sbgp(p);
                    }
                    _ => {}
                }
                cpos += csize;
            }
        }
        tpos += tsize;
    }

    if trun_runs.is_empty() {
        return Ok(());
    }

    let traf_defaults = if sample_description_index >= 2 {
        defaults
            .extra_descriptions
            .get((sample_description_index - 2) as usize)
            .unwrap_or(defaults)
    } else {
        defaults
    };
    let senc_entries: Vec<SampleEncEntry> = senc_range
        .map(|(start, end)| {
            parse_senc(
                &buf[start..end],
                traf_defaults.per_sample_iv_size,
                &mut senc_iv_size,
            )
        })
        .unwrap_or_default();

    let mut sample_cursor = mdat_pos + mdat_hdr;
    let mut idx = 0usize;
    let mut temari_batches: Vec<TemariBatch> = Vec::new();

    for (data_offset, sample_sizes) in trun_runs {
        if let Some(off) = data_offset
            && off >= 0
            && (moof_pos + off as usize) >= mdat_pos
        {
            sample_cursor = moof_pos + off as usize;
        }
        for sample_len_u32 in sample_sizes {
            let sample_len = sample_len_u32 as usize;
            if sample_cursor + sample_len > buf.len() {
                break;
            }

            let seig = sbgp_sample_group_indices
                .get(idx)
                .and_then(|&gidx| gidx.checked_sub(1))
                .and_then(|gidx| seig_entries.get(gidx as usize));

            let active_defaults = if sample_description_index >= 2 {
                defaults
                    .extra_descriptions
                    .get((sample_description_index - 2) as usize)
                    .unwrap_or(defaults)
            } else {
                defaults
            };

            let is_enc = seig
                .map(|s| s.is_encrypted)
                .unwrap_or(active_defaults.is_protected);
            let kid = seig.map(|s| s.kid).unwrap_or(active_defaults.default_kid);
            let crypt_blocks = seig
                .map(|s| s.crypt_byte_block)
                .unwrap_or(active_defaults.crypt_byte_block);
            let skip_blocks = seig
                .map(|s| s.skip_byte_block)
                .unwrap_or(active_defaults.skip_byte_block);

            if is_enc {
                let is_enhanced_prefetch = !defaults.extra_descriptions.is_empty()
                    && active_defaults.scheme == EncryptionScheme::Cbcs
                    && sample_description_index == 1;
                let key = if is_enhanced_prefetch {
                    Some(&ENHANCED_HLS_PREFETCH_KEY)
                } else {
                    keys.get(&kid)
                        .or_else(|| (keys.len() == 1).then(|| keys.values().next().unwrap()))
                };

                let subsamples = senc_entries
                    .get(idx)
                    .map(|e| e.subsamples.as_slice())
                    .unwrap_or(&[]);

                if let Some(key) = key {
                    let iv_slice: Vec<u8> = senc_entries
                        .get(idx)
                        .filter(|e| !e.iv.is_empty())
                        .map(|e| e.iv.clone())
                        .or_else(|| {
                            seig.filter(|s| !s.constant_iv.is_empty())
                                .map(|s| s.constant_iv.clone())
                        })
                        .or_else(|| active_defaults.default_constant_iv.clone())
                        .unwrap_or_else(|| vec![0u8; 16]);

                    let sample_slice = &mut buf[sample_cursor..sample_cursor + sample_len];
                    decrypt_sample_payload(
                        sample_slice,
                        active_defaults.scheme,
                        key,
                        &iv_slice,
                        subsamples,
                        crypt_blocks,
                        skip_blocks,
                    );
                } else if let Some(tmpl) = fairplay_templates.get(&kid).or_else(|| {
                    (fairplay_templates.len() == 1)
                        .then(|| fairplay_templates.values().next().unwrap())
                }) {
                    if subsamples.is_empty() {
                        if let Some((_, ranges)) = temari_batches
                            .iter_mut()
                            .find(|(t, _)| Arc::ptr_eq(t, tmpl))
                        {
                            ranges.push((sample_cursor, sample_len));
                        } else {
                            temari_batches
                                .push((Arc::clone(tmpl), vec![(sample_cursor, sample_len)]));
                        }
                    } else {
                        let sample_slice = &mut buf[sample_cursor..sample_cursor + sample_len];
                        decrypt_temari_subsamples(sample_slice, tmpl, subsamples);
                    }
                } else {
                    return Err(PlaybackError::DrmRequired(
                        "no content key or FairPlay template for track KID".into(),
                    ));
                }
            }

            sample_cursor += sample_len;
            idx += 1;
        }
    }

    for (tmpl, ranges) in temari_batches {
        if ranges.len() == 1 {
            let (start, len) = ranges[0];
            let plain = temari::rounds::decrypt(&tmpl, &buf[start..start + len]);
            buf[start..start + len].copy_from_slice(&plain);
        } else if !ranges.is_empty() {
            let slices: Vec<&[u8]> = ranges
                .iter()
                .map(|&(start, len)| &buf[start..start + len])
                .collect();
            let plains = temari::rounds::decrypt_par(&tmpl, &slices);
            for ((start, len), plain) in ranges.into_iter().zip(plains) {
                buf[start..start + len].copy_from_slice(&plain);
            }
        }
    }

    Ok(())
}

fn decrypt_temari_subsamples(sample: &mut [u8], tmpl: &TemariTemplate, subsamples: &[(u16, u32)]) {
    let mut encrypted = Vec::new();
    let mut positions = Vec::with_capacity(subsamples.len());
    let mut pos = 0usize;
    for &(clear, enc) in subsamples {
        pos = pos.saturating_add(clear as usize);
        let enc_len = enc as usize;
        if pos + enc_len > sample.len() {
            break;
        }
        if enc_len > 0 {
            encrypted.extend_from_slice(&sample[pos..pos + enc_len]);
            positions.push((pos, enc_len));
        }
        pos += enc_len;
    }
    if encrypted.is_empty() {
        return;
    }
    let plain = temari::rounds::decrypt(tmpl, &encrypted);
    let mut offset = 0usize;
    for (start, enc_len) in positions {
        sample[start..start + enc_len].copy_from_slice(&plain[offset..offset + enc_len]);
        offset += enc_len;
    }
}

fn decrypt_sample_payload(
    sample: &mut [u8],
    scheme: EncryptionScheme,
    key: &[u8; 16],
    iv_raw: &[u8],
    subsamples: &[(u16, u32)],
    crypt_blocks: u8,
    skip_blocks: u8,
) {
    let mut iv16 = [0u8; 16];
    let n = iv_raw.len().min(16);
    iv16[..n].copy_from_slice(&iv_raw[..n]);

    match scheme {
        EncryptionScheme::Cbcs | EncryptionScheme::Cbc1 => {
            if subsamples.is_empty() {
                decrypt_cbcs_range(sample, key, &mut iv16, crypt_blocks, skip_blocks);
            } else if scheme == EncryptionScheme::Cbcs
                && crypt_blocks == 0
                && skip_blocks == 0
                && subsamples.len() > 1
            {
                // Compact all encrypted subsample slices into one contiguous buffer so
                // 16-byte AES-CBC blocks split across subsample boundaries decrypt cleanly.
                let mut encrypted = Vec::new();
                let mut positions = Vec::with_capacity(subsamples.len());
                let mut pos = 0usize;
                for &(clear, enc) in subsamples {
                    pos = pos.saturating_add(clear as usize);
                    let enc_len = enc as usize;
                    if pos + enc_len > sample.len() {
                        break;
                    }
                    encrypted.extend_from_slice(&sample[pos..pos + enc_len]);
                    positions.push((pos, enc_len));
                    pos += enc_len;
                }
                decrypt_cbcs_range(&mut encrypted, key, &mut iv16, 0, 0);
                let mut offset = 0usize;
                for (start, enc_len) in positions {
                    sample[start..start + enc_len]
                        .copy_from_slice(&encrypted[offset..offset + enc_len]);
                    offset += enc_len;
                }
            } else {
                let mut pos = 0usize;
                for &(clear, enc) in subsamples {
                    pos = pos.saturating_add(clear as usize);
                    let enc_len = enc as usize;
                    if pos + enc_len > sample.len() {
                        break;
                    }
                    if scheme == EncryptionScheme::Cbcs {
                        let mut sub_iv = iv16;
                        decrypt_cbcs_range(
                            &mut sample[pos..pos + enc_len],
                            key,
                            &mut sub_iv,
                            crypt_blocks,
                            skip_blocks,
                        );
                    } else {
                        decrypt_cbcs_range(
                            &mut sample[pos..pos + enc_len],
                            key,
                            &mut iv16,
                            crypt_blocks,
                            skip_blocks,
                        );
                    }
                    pos += enc_len;
                }
            }
        }
        EncryptionScheme::Cenc | EncryptionScheme::Cens => {
            let mut cipher = ctr::Ctr128BE::<Aes128>::new(key.into(), &iv16.into());
            if subsamples.is_empty() {
                cipher.apply_keystream(sample);
            } else {
                let mut pos = 0usize;
                for &(clear, enc) in subsamples {
                    pos = pos.saturating_add(clear as usize);
                    let enc_len = enc as usize;
                    if pos + enc_len > sample.len() {
                        break;
                    }
                    cipher.apply_keystream(&mut sample[pos..pos + enc_len]);
                    pos += enc_len;
                }
            }
        }
    }
}

fn decrypt_cbcs_range(
    data: &mut [u8],
    key: &[u8; 16],
    iv: &mut [u8; 16],
    crypt_blocks: u8,
    skip_blocks: u8,
) {
    let mut dec = cbc::Decryptor::<Aes128>::new(key.into(), (&*iv).into());
    let total_full_blocks = data.len() / 16;
    if total_full_blocks == 0 {
        return;
    }
    if crypt_blocks == 0 && skip_blocks == 0 {
        for b in 0..total_full_blocks {
            let off = b * 16;
            iv.copy_from_slice(&data[off..off + 16]);
            let block =
                aes::cipher::generic_array::GenericArray::from_mut_slice(&mut data[off..off + 16]);
            dec.decrypt_block_mut(block);
        }
        return;
    }

    let c = usize::from(crypt_blocks).max(1);
    let s = usize::from(skip_blocks);
    let mut blk = 0usize;
    while blk < total_full_blocks {
        for _ in 0..c {
            if blk >= total_full_blocks {
                return;
            }
            let off = blk * 16;
            iv.copy_from_slice(&data[off..off + 16]);
            let block =
                aes::cipher::generic_array::GenericArray::from_mut_slice(&mut data[off..off + 16]);
            dec.decrypt_block_mut(block);
            blk += 1;
        }
        blk += s;
    }
}

fn parse_tfhd(p: &[u8], default_desc_idx: u32, default_sample_sz: u32) -> (u32, u32) {
    if p.len() < 8 {
        return (default_desc_idx.max(1), default_sample_sz);
    }
    let flags = u32::from_be_bytes([0, p[1], p[2], p[3]]);
    let mut off = 8usize;
    if flags & 0x01 != 0 {
        off += 8;
    }
    let mut desc_idx = default_desc_idx.max(1);
    if flags & 0x02 != 0 && off + 4 <= p.len() {
        desc_idx = u32::from_be_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]).max(1);
        off += 4;
    }
    if flags & 0x08 != 0 {
        off += 4;
    }
    let mut dss = default_sample_sz;
    if flags & 0x10 != 0 && off + 4 <= p.len() {
        dss = u32::from_be_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]);
    }
    (desc_idx, dss)
}

fn parse_trun(p: &[u8], default_sample_size: u32) -> (Option<i32>, Vec<u32>) {
    if p.len() < 8 {
        return (None, Vec::new());
    }
    let flags = u32::from_be_bytes([0, p[1], p[2], p[3]]);
    let count = u32::from_be_bytes([p[4], p[5], p[6], p[7]]) as usize;
    let mut off = 8usize;
    let mut data_offset = None;
    if flags & 0x01 != 0 && off + 4 <= p.len() {
        data_offset = Some(i32::from_be_bytes([
            p[off],
            p[off + 1],
            p[off + 2],
            p[off + 3],
        ]));
        off += 4;
    }
    if flags & 0x04 != 0 {
        off += 4;
    }
    let mut sizes = Vec::with_capacity(count);
    for _ in 0..count {
        if flags & 0x100 != 0 {
            off += 4;
        }
        let sz = if flags & 0x200 != 0 && off + 4 <= p.len() {
            let v = u32::from_be_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]);
            off += 4;
            v
        } else {
            default_sample_size
        };
        if flags & 0x400 != 0 {
            off += 4;
        }
        if flags & 0x800 != 0 {
            off += 4;
        }
        sizes.push(sz);
    }
    (data_offset, sizes)
}

fn parse_senc(p: &[u8], default_iv_size: u8, inferred_iv_size: &mut u8) -> Vec<SampleEncEntry> {
    if p.len() < 8 {
        return Vec::new();
    }
    let flags = u32::from_be_bytes([0, p[1], p[2], p[3]]);
    let use_subsamples = (flags & 0x02) != 0;
    let count = u32::from_be_bytes([p[4], p[5], p[6], p[7]]) as usize;
    if count == 0 {
        return Vec::new();
    }

    let iv_size = if default_iv_size > 0 {
        default_iv_size as usize
    } else if !use_subsamples && p.len() >= 8 + count * 8 {
        if (p.len() - 8) >= count * 16 { 16 } else { 8 }
    } else {
        0
    };
    if iv_size > 0 {
        *inferred_iv_size = iv_size as u8;
    }

    let mut off = 8usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if off + iv_size > p.len() {
            break;
        }
        let iv = p[off..off + iv_size].to_vec();
        off += iv_size;
        let mut subsamples = Vec::new();
        if use_subsamples {
            if off + 2 > p.len() {
                break;
            }
            let sub_count = u16::from_be_bytes([p[off], p[off + 1]]) as usize;
            off += 2;
            for _ in 0..sub_count {
                if off + 6 > p.len() {
                    break;
                }
                let clear = u16::from_be_bytes([p[off], p[off + 1]]);
                let enc = u32::from_be_bytes([p[off + 2], p[off + 3], p[off + 4], p[off + 5]]);
                off += 6;
                subsamples.push((clear, enc));
            }
        }
        out.push(SampleEncEntry { iv, subsamples });
    }
    out
}

fn parse_sgpd_seig(p: &[u8]) -> Vec<SeigGroupEntry> {
    if p.len() < 16 {
        return Vec::new();
    }
    let version = p[0];
    let default_len = if version >= 1 {
        u32::from_be_bytes([p[8], p[9], p[10], p[11]]) as usize
    } else {
        0
    };
    let mut off = if version >= 1 { 12 } else { 8 };
    if off + 4 > p.len() {
        return Vec::new();
    }
    let entry_count = u32::from_be_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]) as usize;
    off += 4;
    let mut out = Vec::with_capacity(entry_count);
    for _ in 0..entry_count {
        let entry_len = if version >= 1 && default_len == 0 && off + 4 <= p.len() {
            let l = u32::from_be_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]) as usize;
            off += 4;
            l
        } else {
            default_len
        };
        if off + 20 > p.len() {
            break;
        }
        let crypt_byte_block = p[off + 1] >> 4;
        let skip_byte_block = p[off + 1] & 0x0f;
        let is_encrypted = p[off + 2] != 0;
        let iv_size = p[off + 3];
        let kid: [u8; 16] = p[off + 4..off + 20].try_into().unwrap_or([0; 16]);
        let mut constant_iv = Vec::new();
        if is_encrypted && iv_size == 0 && off + 21 <= p.len() {
            let civ_len = p[off + 20] as usize;
            if off + 21 + civ_len <= p.len() {
                constant_iv = p[off + 21..off + 21 + civ_len].to_vec();
            }
        }
        let adv = if entry_len > 0 {
            entry_len
        } else if is_encrypted && iv_size == 0 && off + 21 <= p.len() {
            21 + (p[off + 20] as usize)
        } else {
            20
        };
        off = off.saturating_add(adv);
        out.push(SeigGroupEntry {
            crypt_byte_block,
            skip_byte_block,
            is_encrypted,
            iv_size,
            kid,
            constant_iv,
        });
    }
    out
}

fn parse_sbgp(p: &[u8]) -> Vec<u32> {
    if p.len() < 12 {
        return Vec::new();
    }
    let version = p[0];
    let mut off = if version >= 1 { 12 } else { 8 };
    if off + 4 > p.len() {
        return Vec::new();
    }
    let entry_count = u32::from_be_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]) as usize;
    off += 4;
    let mut out = Vec::new();
    for _ in 0..entry_count {
        if off + 8 > p.len() {
            break;
        }
        let sc = u32::from_be_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]);
        let gidx = u32::from_be_bytes([p[off + 4], p[off + 5], p[off + 6], p[off + 7]]);
        off += 8;
        for _ in 0..sc {
            out.push(gidx);
        }
    }
    out
}
