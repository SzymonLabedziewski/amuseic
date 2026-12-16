use crate::cenc;
use crate::fairplay::{FairPlayCdmManager, FairPlayDecryptionMaterial};
use crate::traits::{AudioFormat, AudioQuality, LoadSource, PlaybackError};
use crate::video_server::{
    HlsServeMedia, LazyHlsFetcher, LazyHlsSegment, LazyTrackCrypto, LocalHlsServerHandle,
    SubtitleCue, SubtitleTrack, start_local_hls_server,
};
use crate::widevine_cdm::WidevineCdmManager;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use futures::stream::{self, StreamExt};
use reqwest::Client;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::time::Instant;
use temari::rounds::Template as TemariTemplate;
use url::Url;

const WIDEVINE_KEYFORMAT: &str = "edef8ba9-79d6-4ace-a3c8-27dcd51d21ed";
const FAIRPLAY_KEYFORMAT: &str = "com.apple.streamingkeydelivery";
pub const DEFAULT_APPLE_KEY_SERVER: &str =
    "https://play.itunes.apple.com/WebObjects/MZPlay.woa/wa/acquireWebPlaybackLicense";

/// `(CHANNELS, SAMPLE-RATE, BIT-DEPTH)` of an `#EXT-X-MEDIA` audio group.
type AudioGroupAttrs = (Option<String>, Option<u32>, Option<u8>);

pub fn should_send_apple_auth(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    !lower.contains("x-amz-algorithm=")
        && !lower.contains("x-amz-signature=")
        && (lower.contains("://amp-api.music.apple.com/")
            || lower.contains("://amp-api-edge.music.apple.com/")
            || lower.contains("://play.itunes.apple.com/")
            || lower.contains("://linear.tv.apple.com/")
            || lower.contains("://127.0.0.1:")
            || lower.contains("://localhost:"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsKeyEntry {
    pub method: String,
    pub uri: Option<String>,
    pub keyformat: Option<String>,
    pub iv: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsVariant {
    pub bandwidth: u64,
    pub codecs: String,
    pub audio_format: AudioFormat,
    pub uri: String,
    pub audio_group: Option<String>,
    pub channels: Option<String>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
}

pub fn parse_alac_group_id(group_id: &str) -> Option<(u32, u8)> {
    let lower = group_id.trim().to_ascii_lowercase();
    let rest = lower.strip_prefix("audio-alac-")?;
    let rest = rest.strip_prefix("stereo-").unwrap_or(rest);
    let (rate_tok, depth_tok) = rest.split_once('-')?;
    let depth = depth_tok.parse::<u8>().ok()?;
    if !matches!(depth, 16 | 20 | 24 | 32) {
        return None;
    }
    let num: f64 = rate_tok.parse().ok()?;
    let khz = if (num - 44.0).abs() < f64::EPSILON {
        44.1
    } else {
        num
    };
    let rate = if khz < 1000.0 {
        (khz * 1000.0).round() as u32
    } else {
        khz as u32
    };
    if !(8_000..=384_000).contains(&rate) {
        return None;
    }
    Some((rate, depth))
}

pub fn select_hls_variant(variants: &[HlsVariant], quality: AudioQuality) -> Option<&HlsVariant> {
    if variants.is_empty() {
        return None;
    }
    let is_binaural_or_downmix = |v: &HlsVariant| {
        v.channels
            .as_deref()
            .is_some_and(|c| c.contains("BINAURAL") || c.contains("DOWNMIX"))
            || v.audio_group
                .as_deref()
                .is_some_and(|g| g.contains("binaural") || g.contains("downmix"))
    };

    let best_aac = || -> Option<&HlsVariant> {
        variants
            .iter()
            .filter(|v| {
                matches!(
                    v.audio_format,
                    AudioFormat::Aac | AudioFormat::HeAac | AudioFormat::Mp3
                )
            })
            .max_by_key(|v| {
                let stereo_bonus = if is_binaural_or_downmix(v) {
                    0u64
                } else {
                    10_000_000
                };
                let aac_bonus = if v.audio_format == AudioFormat::Aac {
                    5_000_000
                } else {
                    0
                };
                stereo_bonus + aac_bonus + v.bandwidth
            })
    };

    let best_alac = |max_rate: Option<u32>| -> Option<&HlsVariant> {
        let alacs: Vec<&HlsVariant> = variants
            .iter()
            .filter(|v| matches!(v.audio_format, AudioFormat::Alac | AudioFormat::Flac))
            .collect();
        if alacs.is_empty() {
            return None;
        }
        if let Some(cap) = max_rate {
            if let Some(best_under) = alacs
                .iter()
                .copied()
                .filter(|v| v.sample_rate.unwrap_or(44_100) <= cap)
                .max_by_key(|v| {
                    (
                        v.sample_rate.unwrap_or(44_100),
                        v.bit_depth.unwrap_or(16),
                        v.bandwidth,
                    )
                })
            {
                return Some(best_under);
            }
            return alacs.into_iter().min_by_key(|v| {
                (
                    v.sample_rate.unwrap_or(44_100),
                    v.bit_depth.unwrap_or(16),
                    v.bandwidth,
                )
            });
        }
        alacs.into_iter().max_by_key(|v| {
            (
                v.sample_rate.unwrap_or(44_100),
                v.bit_depth.unwrap_or(16),
                v.bandwidth,
            )
        })
    };

    let best_eac = || -> Option<&HlsVariant> {
        variants
            .iter()
            .filter(|v| {
                matches!(
                    v.audio_format,
                    AudioFormat::Atmos | AudioFormat::Ec3 | AudioFormat::Ac3
                )
            })
            .max_by_key(|v| {
                let tier = match v.audio_format {
                    AudioFormat::Atmos => 30_000_000u64,
                    AudioFormat::Ec3 => 20_000_000,
                    AudioFormat::Ac3 => 10_000_000,
                    _ => 0,
                };
                tier + v.bandwidth
            })
    };

    match quality {
        AudioQuality::Aac => best_aac().or_else(|| variants.first()),
        AudioQuality::Lossless => best_alac(Some(48_000))
            .or_else(best_aac)
            .or_else(|| variants.first()),
        AudioQuality::HiResLossless => best_alac(None)
            .or_else(best_aac)
            .or_else(|| variants.first()),
        // Lossless is off in Dolby mode: never pick an ALAC/FLAC variant.
        AudioQuality::DolbyAtmos => best_eac()
            .or_else(best_aac)
            .or_else(|| {
                variants
                    .iter()
                    .find(|v| !matches!(v.audio_format, AudioFormat::Alac | AudioFormat::Flac))
            })
            .or_else(|| variants.first()),
        AudioQuality::Auto => best_alac(Some(48_000))
            .or_else(best_aac)
            .or_else(best_eac)
            .or_else(|| variants.first()),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HlsSegment {
    pub duration_secs: f64,
    pub uri: String,
    pub byterange: Option<(usize, Option<usize>)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HlsPlaylist {
    Master {
        variants: Vec<HlsVariant>,
        session_data: HashMap<String, String>,
    },
    Media {
        init_uri: Option<String>,
        init_byterange: Option<(usize, Option<usize>)>,
        segments: Vec<HlsSegment>,
        is_encrypted: bool,
        key_method: Option<String>,
        key_uri: Option<String>,
        keys: Vec<HlsKeyEntry>,
        session_data: HashMap<String, String>,
        is_live: bool,
    },
}

fn parse_byterange(val: &str) -> Option<(usize, Option<usize>)> {
    let clean = val.trim().trim_matches('"');
    let mut parts = clean.split('@');
    let len = parts.next()?.trim().parse::<usize>().ok()?;
    let off = parts.next().and_then(|s| s.trim().parse::<usize>().ok());
    Some((len, off))
}

pub fn parse_m3u8(base_url: &str, text: &str) -> Result<HlsPlaylist, PlaybackError> {
    let base = Url::parse(base_url).ok();
    let resolve = |raw: &str| -> String {
        let trimmed = raw.trim().trim_matches('"');
        if let Some(b) = &base
            && let Ok(u) = b.join(trimmed)
        {
            return u.to_string();
        }
        trimmed.to_owned()
    };

    let mut is_master = false;
    let mut variants = Vec::new();
    let mut pending_stream: Option<(u64, String, Option<String>)> = None;
    let mut audio_groups: HashMap<String, AudioGroupAttrs> = HashMap::new();

    let mut init_uri = None;
    let mut init_byterange = None;
    let mut segments = Vec::new();
    let mut pending_dur: Option<f64> = None;
    let mut pending_byterange: Option<(usize, Option<usize>)> = None;
    let mut is_encrypted = false;
    let mut key_method = None;
    let mut key_uri = None;
    let mut keys = Vec::new();
    let mut session_data = HashMap::new();
    let mut has_endlist = false;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXT-X-SESSION-DATA:") {
            let attrs = parse_attr_list(rest);
            if let (Some(id), Some(val)) = (attrs.get("DATA-ID"), attrs.get("VALUE")) {
                session_data.insert(id.clone(), val.clone());
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA:") {
            let attrs = parse_attr_list(rest);
            if attrs
                .get("TYPE")
                .is_some_and(|t| t.eq_ignore_ascii_case("AUDIO"))
                && let Some(group_id) = attrs.get("GROUP-ID")
            {
                let channels = attrs.get("CHANNELS").cloned();
                let sr = attrs
                    .get("SAMPLE-RATE")
                    .and_then(|v| v.parse::<u32>().ok())
                    .or_else(|| parse_alac_group_id(group_id).map(|(r, _)| r));
                let bd = attrs
                    .get("BIT-DEPTH")
                    .and_then(|v| v.parse::<u8>().ok())
                    .or_else(|| parse_alac_group_id(group_id).map(|(_, d)| d));
                audio_groups.insert(group_id.clone(), (channels, sr, bd));
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            is_master = true;
            let attrs = parse_attr_list(rest);
            let bw = attrs
                .get("BANDWIDTH")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let codecs = attrs.get("CODECS").cloned().unwrap_or_default();
            let audio_group = attrs.get("AUDIO").cloned();
            pending_stream = Some((bw, codecs, audio_group));
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
            let attrs = parse_attr_list(rest);
            if let Some(u) = attrs.get("URI") {
                init_uri = Some(resolve(u));
            }
            if let Some(br) = attrs.get("BYTERANGE") {
                init_byterange = parse_byterange(br);
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            pending_byterange = parse_byterange(rest);
        } else if let Some(rest) = line
            .strip_prefix("#EXT-X-KEY:")
            .or_else(|| line.strip_prefix("#EXT-X-SESSION-KEY:"))
        {
            let attrs = parse_attr_list(rest);
            let method = attrs.get("METHOD").cloned().unwrap_or_default();
            if !method.is_empty() && !method.eq_ignore_ascii_case("NONE") {
                is_encrypted = true;
                key_method = Some(method.clone());
            }
            let uri = attrs.get("URI").map(|u| resolve(u));
            if uri.is_some() && !method.eq_ignore_ascii_case("NONE") {
                key_uri = uri.clone();
            }
            let keyformat = attrs.get("KEYFORMAT").cloned();
            let iv = attrs.get("IV").cloned();
            if !method.eq_ignore_ascii_case("NONE") {
                keys.push(HlsKeyEntry {
                    method,
                    uri,
                    keyformat,
                    iv,
                });
            }
        } else if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let dur_str = rest.split(',').next().unwrap_or("0").trim();
            pending_dur = Some(dur_str.parse::<f64>().unwrap_or(0.0));
        } else if line.starts_with("#EXT-X-ENDLIST") {
            has_endlist = true;
        } else if line.starts_with('#') {
            continue;
        } else if let Some((bandwidth, codecs, audio_group)) = pending_stream.take() {
            let group_meta = audio_group
                .as_deref()
                .and_then(|g| audio_groups.get(g))
                .cloned();
            let (channels, sample_rate, bit_depth) = match group_meta {
                Some((ch, sr, bd)) => (ch, sr, bd),
                None => {
                    let parsed = audio_group.as_deref().and_then(parse_alac_group_id);
                    (None, parsed.map(|(r, _)| r), parsed.map(|(_, d)| d))
                }
            };
            let audio_format = codecs
                .split(',')
                .map(|c| AudioFormat::from_codec_tag(c, channels.as_deref()))
                .find(|f| *f != AudioFormat::Unknown)
                .unwrap_or(AudioFormat::Unknown);
            variants.push(HlsVariant {
                bandwidth,
                codecs,
                audio_format,
                uri: resolve(line),
                audio_group,
                channels,
                sample_rate,
                bit_depth,
            });
        } else {
            let duration_secs = pending_dur.take().unwrap_or(0.0);
            let byterange = pending_byterange.take();
            segments.push(HlsSegment {
                duration_secs,
                uri: resolve(line),
                byterange,
            });
        }
    }

    if is_master || !variants.is_empty() {
        Ok(HlsPlaylist::Master {
            variants,
            session_data,
        })
    } else if !segments.is_empty() || init_uri.is_some() {
        Ok(HlsPlaylist::Media {
            init_uri,
            init_byterange,
            segments,
            is_encrypted,
            key_method,
            key_uri,
            keys,
            session_data,
            is_live: !has_endlist,
        })
    } else {
        Err(PlaybackError::HlsParse(
            "manifest contained neither variants nor segments".into(),
        ))
    }
}

fn parse_attr_list(input: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b',') {
            i += 1;
        }
        let eq = match input[i..].find('=') {
            Some(off) => i + off,
            None => break,
        };
        let key = input[i..eq].trim().to_ascii_uppercase();
        i = eq + 1;
        if i >= bytes.len() {
            break;
        }
        let val = if bytes[i] == b'"' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let s = input[start..i].to_owned();
            if i < bytes.len() {
                i += 1;
            }
            s
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            input[start..i].trim().to_owned()
        };
        out.insert(key, val);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fmp4BoxInfo {
    pub top_boxes: Vec<String>,
    pub has_init: bool,
    pub is_fragment: bool,
    pub is_drm_encrypted: bool,
    pub sample_count: u32,
    pub payload_bytes: usize,
}

pub fn inspect_fmp4_segment(bytes: &[u8]) -> Result<Fmp4BoxInfo, PlaybackError> {
    if bytes.len() < 8 {
        return Err(PlaybackError::Decode(
            "buffer shorter than ISO BMFF header".into(),
        ));
    }
    let mut top_boxes = Vec::new();
    let mut has_init = false;
    let mut is_fragment = false;
    let mut is_drm_encrypted = false;
    let mut sample_count = 0u32;
    let mut payload_bytes = 0usize;

    let mut pos = 0usize;
    while pos + 8 <= bytes.len() {
        let size32 =
            u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                as usize;
        let kind = String::from_utf8_lossy(&bytes[pos + 4..pos + 8]).into_owned();
        let (hdr_len, box_size) = if size32 == 1 && pos + 16 <= bytes.len() {
            let s64 = u64::from_be_bytes(bytes[pos + 8..pos + 16].try_into().unwrap()) as usize;
            (16, s64)
        } else if size32 == 0 {
            (8, bytes.len() - pos)
        } else {
            (8, size32)
        };
        if box_size < hdr_len || pos + box_size > bytes.len() {
            break;
        }
        top_boxes.push(kind.clone());
        match kind.as_str() {
            "ftyp" | "moov" => has_init = true,
            "mdat" => payload_bytes += box_size - hdr_len,
            "moof" => {
                is_fragment = true;
                inspect_moof_children(
                    &bytes[pos + hdr_len..pos + box_size],
                    &mut is_drm_encrypted,
                    &mut sample_count,
                );
            }
            _ => {}
        }
        pos += box_size;
    }

    if top_boxes.is_empty() {
        return Err(PlaybackError::Decode(
            "no valid ISO BMFF boxes found".into(),
        ));
    }

    Ok(Fmp4BoxInfo {
        top_boxes,
        has_init,
        is_fragment,
        is_drm_encrypted,
        sample_count,
        payload_bytes,
    })
}

fn inspect_moof_children(buf: &[u8], is_encrypted: &mut bool, sample_count: &mut u32) {
    let mut pos = 0usize;
    while pos + 8 <= buf.len() {
        let size =
            u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
        let kind = &buf[pos + 4..pos + 8];
        if size < 8 || pos + size > buf.len() {
            break;
        }
        if kind == b"traf" {
            let mut tpos = pos + 8;
            let tend = pos + size;
            while tpos + 8 <= tend {
                let tsize =
                    u32::from_be_bytes([buf[tpos], buf[tpos + 1], buf[tpos + 2], buf[tpos + 3]])
                        as usize;
                let tkind = &buf[tpos + 4..tpos + 8];
                if tsize < 8 || tpos + tsize > tend {
                    break;
                }
                if tkind == b"senc" || tkind == b"saiz" {
                    *is_encrypted = true;
                } else if tkind == b"trun" && tpos + 16 <= tend {
                    let count = u32::from_be_bytes([
                        buf[tpos + 12],
                        buf[tpos + 13],
                        buf[tpos + 14],
                        buf[tpos + 15],
                    ]);
                    *sample_count = sample_count.saturating_add(count);
                }
                tpos += tsize;
            }
        }
        pos += size;
    }
}

pub async fn fetch_playable_audio(
    client: &Client,
    source_url: &str,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<(Vec<u8>, AudioFormat), PlaybackError> {
    let source = LoadSource {
        url: source_url.to_owned(),
        bearer_token: bearer_token.map(ToOwned::to_owned),
        user_token: user_token.map(ToOwned::to_owned),
        ..Default::default()
    };
    let empty_cdm = WidevineCdmManager::new();
    fetch_playable_audio_with_cdm(client, &source, &empty_cdm).await
}

pub async fn fetch_playable_audio_with_cdm(
    client: &Client,
    source: &LoadSource,
    cdm: &WidevineCdmManager,
) -> Result<(Vec<u8>, AudioFormat), PlaybackError> {
    let fairplay = FairPlayCdmManager::new();
    fetch_playable_audio_with_drm(client, source, cdm, &fairplay).await
}

pub async fn fetch_playable_audio_with_drm(
    client: &Client,
    source: &LoadSource,
    cdm: &WidevineCdmManager,
    fairplay: &FairPlayCdmManager,
) -> Result<(Vec<u8>, AudioFormat), PlaybackError> {
    let source_url = source.url.as_str();
    if source_url.starts_with("file://") || !source_url.contains("://") {
        let path = source_url.strip_prefix("file://").unwrap_or(source_url);
        let bytes = tokio::fs::read(path)
            .await
            .map_err(|e| PlaybackError::Io(format!("read {path}: {e}")))?;
        return Ok((bytes, AudioFormat::Unknown));
    }

    let bearer_token = source.bearer_token.as_deref();
    let user_token = source.user_token.as_deref();

    let fetch_bytes = |url: String| async move {
        let mut req = client.get(&url);
        if should_send_apple_auth(&url) {
            if let Some(dev) = bearer_token.filter(|s| !s.is_empty()) {
                req = req.header("Authorization", format!("Bearer {dev}"));
            }
            if let Some(ut) = user_token.filter(|s| !s.is_empty()) {
                req = req.header("Media-User-Token", ut);
            }
        }
        let resp = req
            .send()
            .await
            .map_err(|e| PlaybackError::Io(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(PlaybackError::Io(format!(
                "GET {url} returned HTTP {}",
                resp.status()
            )));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| PlaybackError::Io(e.to_string()))
    };

    let is_m3u8 = source_url.contains(".m3u8");
    let first = fetch_bytes(source_url.to_owned()).await?;
    eprintln!(
        "[amuseic-drm] fetched primary url={} is_m3u8={} bytes={} starts_extm3u={} key_server={:?}",
        source_url,
        is_m3u8,
        first.len(),
        first.starts_with(b"#EXTM3U"),
        source.key_server_url
    );
    if !is_m3u8 && !first.starts_with(b"#EXTM3U") {
        let mut pssh_boxes = cenc::extract_pssh_boxes(&first);
        let (_, tenc_defaults) = cenc::parse_and_unencrypt_init(&first)?;
        let frag_info = inspect_fmp4_segment(&first).ok();
        eprintln!(
            "[amuseic-drm] progressive boxes={:?} pssh_count={} tenc={:?} frag_enc={:?}",
            frag_info.as_ref().map(|f| &f.top_boxes),
            pssh_boxes.len(),
            tenc_defaults
                .as_ref()
                .map(|d| (d.scheme, d.per_sample_iv_size, d.is_protected)),
            frag_info
                .as_ref()
                .map(|f| (f.is_drm_encrypted, f.sample_count))
        );
        if pssh_boxes.is_empty()
            && let Some(ref def) = tenc_defaults
        {
            pssh_boxes.push(crate::widevine_cdm::build_pssh_box_from_kid(
                &def.default_kid,
            ));
        }
        let has_encrypted_frag = frag_info.as_ref().is_some_and(|i| i.is_drm_encrypted)
            || tenc_defaults.as_ref().is_some_and(|d| d.is_protected);

        if has_encrypted_frag {
            if !cdm.is_loaded() {
                return Err(PlaybackError::DrmRequired(
                    "encrypted progressive MP4 requires Widevine .wvd CDM".into(),
                ));
            }
            if pssh_boxes.is_empty() {
                return Err(PlaybackError::DrmRequired(format!(
                    "encrypted progressive MP4 missing both pssh and sinf/tenc (top_boxes={:?})",
                    frag_info.as_ref().map(|f| &f.top_boxes)
                )));
            }
            let key_server = source
                .key_server_url
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(
                    "https://play.itunes.apple.com/WebObjects/MZPlay.woa/wa/acquireWebPlaybackLicense",
                );
            let keys = cdm
                .acquire_content_keys(
                    client,
                    &pssh_boxes,
                    "",
                    key_server,
                    source.widevine_cert_url.as_deref(),
                    Some(fairplay_media_id(source)),
                    source.is_library,
                    bearer_token,
                    user_token,
                )
                .await?;
            let plain = cenc::decrypt_fragment_buffer(&first, tenc_defaults.as_ref(), &keys)?;
            return Ok((plain, AudioFormat::Unknown));
        }
        return Ok((first, AudioFormat::Unknown));
    }

    let manifest_text =
        String::from_utf8(first).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
    let mut playlist = parse_m3u8(source_url, &manifest_text)?;
    let mut detected_format = AudioFormat::Unknown;

    if let HlsPlaylist::Master { variants, .. } = playlist {
        let chosen = select_hls_variant(&variants, source.audio_quality)
            .cloned()
            .ok_or_else(|| PlaybackError::HlsParse("no variants in master playlist".into()))?;
        eprintln!(
            "[amuseic-hls] quality={:?} chosen={:?} ({:?}) from {} variants",
            source.audio_quality,
            chosen.audio_format,
            chosen.audio_group.as_deref().unwrap_or(&chosen.codecs),
            variants.len()
        );
        detected_format = chosen.audio_format;
        let sub_bytes = fetch_bytes(chosen.uri.clone()).await?;
        let sub_text =
            String::from_utf8(sub_bytes).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
        playlist = parse_m3u8(&chosen.uri, &sub_text)?;
    }

    match playlist {
        HlsPlaylist::Media {
            init_uri,
            init_byterange,
            segments,
            is_encrypted,
            key_method,
            key_uri,
            keys,
            ..
        } => {
            // Deduplicate identical BYTERANGE URLs (Apple Music HLS puts init + all segments in one .mp4!).
            let all_same_file = init_uri
                .as_ref()
                .is_some_and(|iu| !segments.is_empty() && segments.iter().all(|s| &s.uri == iu));

            let (init_bytes, seg_chunks) = if all_same_file {
                let single_url = init_uri.clone().unwrap();
                let full_mp4 = fetch_bytes(single_url).await?;
                let (ib, init_end) = match init_byterange {
                    Some((len, off)) => {
                        let start = off.unwrap_or(0);
                        let end = start.saturating_add(len).min(full_mp4.len());
                        (full_mp4[start..end].to_vec(), end)
                    }
                    None => (full_mp4.clone(), full_mp4.len()),
                };
                if init_byterange.is_none() {
                    (Some(ib), Vec::new())
                } else {
                    let mut cursor = init_end;
                    let mut chunks = Vec::with_capacity(segments.len());
                    for seg in &segments {
                        if let Some((len, off)) = seg.byterange {
                            let start = off.unwrap_or(cursor);
                            let end = start.saturating_add(len).min(full_mp4.len());
                            chunks.push(full_mp4[start..end].to_vec());
                            cursor = end;
                        }
                    }
                    eprintln!(
                        "[amuseic-drm] hls single-file BYTERANGE total={} init={} seg_chunks={}",
                        full_mp4.len(),
                        ib.len(),
                        chunks.len()
                    );
                    (Some(ib), chunks)
                }
            } else {
                let resolved_init_range = init_byterange.map(|(len, off)| (off.unwrap_or(0), len));
                let init_bytes = match init_uri {
                    Some(ref init) => Some(
                        fetch_url_bytes_with_range(
                            client,
                            init,
                            resolved_init_range,
                            bearer_token,
                            user_token,
                        )
                        .await?,
                    ),
                    None => None,
                };

                let mut last_uri: Option<String> = init_uri.clone();
                let mut byte_cursor: usize = resolved_init_range
                    .map(|(s, l)| s.saturating_add(l))
                    .unwrap_or(0);
                let mut seg_specs: Vec<(String, Option<(usize, usize)>)> =
                    Vec::with_capacity(segments.len());
                for seg in segments {
                    if last_uri.as_deref() != Some(seg.uri.as_str()) {
                        byte_cursor = 0;
                        last_uri = Some(seg.uri.clone());
                    }
                    let br = seg.byterange.map(|(len, off)| {
                        let start = off.unwrap_or(byte_cursor);
                        byte_cursor = start.saturating_add(len);
                        (start, len)
                    });
                    seg_specs.push((seg.uri, br));
                }
                eprintln!(
                    "[amuseic-drm] hls media is_encrypted={} keys={} init={} segs={}",
                    is_encrypted,
                    keys.len(),
                    init_bytes.as_ref().map(|b| b.len()).unwrap_or(0),
                    seg_specs.len()
                );
                let seg_results: Vec<Result<Vec<u8>, PlaybackError>> = stream::iter(seg_specs)
                    .map(|(u, br)| async move {
                        fetch_url_bytes_with_range(client, &u, br, bearer_token, user_token).await
                    })
                    .buffered(6)
                    .collect()
                    .await;
                let mut seg_chunks = Vec::with_capacity(seg_results.len());
                for r in seg_results {
                    seg_chunks.push(r?);
                }
                (init_bytes, seg_chunks)
            };

            let frag_encrypted = seg_chunks
                .first()
                .and_then(|s| inspect_fmp4_segment(s).ok())
                .is_some_and(|f| f.is_drm_encrypted)
                || init_bytes
                    .as_ref()
                    .and_then(|b| inspect_fmp4_segment(b).ok())
                    .is_some_and(|f| f.is_drm_encrypted);
            if !is_encrypted && !frag_encrypted {
                let mut combined = init_bytes.unwrap_or_default();
                for chunk in seg_chunks {
                    combined.extend_from_slice(&chunk);
                }
                return Ok((combined, detected_format));
            }
            let tenc_defaults = init_bytes.as_deref().and_then(|init| {
                cenc::parse_and_unencrypt_init(init)
                    .ok()
                    .and_then(|(_, defaults)| defaults)
            });
            let encryption = acquire_hls_encryption(
                cdm,
                fairplay,
                client,
                &keys,
                key_uri.as_deref(),
                key_method.as_deref(),
                init_bytes.as_deref(),
                tenc_defaults,
                source,
                bearer_token,
                user_token,
            )
            .await?;
            let mut combined = init_bytes.unwrap_or_default();
            for chunk in seg_chunks {
                combined.extend_from_slice(&chunk);
            }
            let plain = cenc::decrypt_fragment_buffer_with_temari(
                &combined,
                encryption.defaults.as_ref(),
                &encryption.keys,
                &encryption.fairplay_templates,
            )?;
            Ok((plain, detected_format))
        }
        HlsPlaylist::Master { .. } => Err(PlaybackError::HlsParse(
            "unexpected nested master playlist".into(),
        )),
    }
}

async fn acquire_keys_with_fallback(
    cdm: &WidevineCdmManager,
    client: &Client,
    pssh_candidates: &[Vec<u8>],
    active_key_uri: &str,
    key_server: &str,
    source: &LoadSource,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<HashMap<[u8; 16], [u8; 16]>, PlaybackError> {
    let first = cdm
        .acquire_content_keys(
            client,
            pssh_candidates,
            active_key_uri,
            key_server,
            source.widevine_cert_url.as_deref(),
            Some(fairplay_media_id(source)),
            source.is_library,
            bearer_token,
            user_token,
        )
        .await;
    match first {
        Ok(k) => Ok(k),
        Err(err) if err.to_string().contains("status=-1003") => {
            if let Some(cat_id) = source
                .catalog_id
                .as_deref()
                .filter(|c| !c.is_empty() && *c != fairplay_media_id(source))
                && let Ok(k) = cdm
                    .acquire_content_keys(
                        client,
                        pssh_candidates,
                        active_key_uri,
                        key_server,
                        source.widevine_cert_url.as_deref(),
                        Some(cat_id),
                        false,
                        bearer_token,
                        user_token,
                    )
                    .await
            {
                return Ok(k);
            }
            Err(err)
        }
        Err(err) => Err(err),
    }
}

#[derive(Clone)]
pub struct HlsStreamEncryption {
    pub defaults: Option<cenc::TrackEncryptionDefaults>,
    pub keys: HashMap<[u8; 16], [u8; 16]>,
    pub fairplay_templates: HashMap<[u8; 16], Arc<TemariTemplate>>,
}

impl fmt::Debug for HlsStreamEncryption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HlsStreamEncryption")
            .field("defaults", &self.defaults)
            .field("keys_count", &self.keys.len())
            .field("fairplay_templates_count", &self.fairplay_templates.len())
            .finish()
    }
}

fn is_numeric_media_id(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

fn target_kids_from_defaults(defaults: Option<&cenc::TrackEncryptionDefaults>) -> Vec<[u8; 16]> {
    let Some(def) = defaults else {
        return vec![[0u8; 16]];
    };
    if !def.extra_descriptions.is_empty() {
        def.extra_descriptions
            .iter()
            .map(|d| d.default_kid)
            .collect()
    } else {
        vec![def.default_kid]
    }
}

const MAX_PREFETCH_MANIFEST_BYTES: usize = 4 * 1024 * 1024;

/// The media id FairPlay and Widevine license requests send: prefer a numeric Adam ID,
/// then a numeric catalog ID, then whatever raw id the source carries. Library songs
/// whose catalog entry was delisted only license as catalog id + `isLibrary: true`,
/// which is what music.apple.com sends.
fn fairplay_media_id(source: &LoadSource) -> &str {
    source
        .adam_id
        .as_deref()
        .filter(|s| is_numeric_media_id(s))
        .or_else(|| {
            source
                .catalog_id
                .as_deref()
                .filter(|s| is_numeric_media_id(s))
        })
        .or(source.adam_id.as_deref())
        .or(source.catalog_id.as_deref())
        .unwrap_or("0")
}

fn fairplay_key_uris(keys: &[HlsKeyEntry], fallback_key_uri: Option<&str>) -> Vec<String> {
    let mut uris: Vec<String> = Vec::new();
    for k in keys {
        let is_fp = k
            .keyformat
            .as_deref()
            .is_some_and(|kf| kf.to_ascii_lowercase().contains(FAIRPLAY_KEYFORMAT))
            || k.uri
                .as_deref()
                .is_some_and(|u| u.to_ascii_lowercase().starts_with("skd://"));
        if let Some(uri) = k.uri.as_deref()
            && is_fp
            && !uri.contains("P000000000")
            && !uris.iter().any(|u| u == uri)
        {
            uris.push(uri.to_owned());
        }
    }
    if uris.is_empty()
        && let Some(uri) = fallback_key_uri
        && uri.to_ascii_lowercase().starts_with("skd://")
        && !uri.contains("P000000000")
    {
        uris.push(uri.to_owned());
    }
    uris
}

async fn acquire_hls_encryption(
    cdm: &WidevineCdmManager,
    fairplay: &FairPlayCdmManager,
    client: &Client,
    keys: &[HlsKeyEntry],
    fallback_key_uri: Option<&str>,
    key_method: Option<&str>,
    init_raw: Option<&[u8]>,
    tenc_defaults: Option<cenc::TrackEncryptionDefaults>,
    source: &LoadSource,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<HlsStreamEncryption, PlaybackError> {
    let fp_uris = fairplay_key_uris(keys, None);
    if fp_uris.len() > 1 {
        return Err(PlaybackError::DrmRequired(
            "FairPlay key rotation is not supported".into(),
        ));
    }

    let fp_entry = keys
        .iter()
        .rfind(|k| {
            let is_fp = k
                .keyformat
                .as_deref()
                .is_some_and(|kf| kf.to_ascii_lowercase().contains(FAIRPLAY_KEYFORMAT))
                || k.uri
                    .as_deref()
                    .is_some_and(|u| u.to_ascii_lowercase().starts_with("skd://"));
            let is_prefetch = k.uri.as_deref().is_some_and(|u| u.contains("P000000000"));
            is_fp && !is_prefetch
        })
        .or_else(|| {
            keys.iter().rfind(|k| {
                k.keyformat
                    .as_deref()
                    .is_some_and(|kf| kf.to_ascii_lowercase().contains(FAIRPLAY_KEYFORMAT))
                    || k.uri
                        .as_deref()
                        .is_some_and(|u| u.to_ascii_lowercase().starts_with("skd://"))
            })
        });

    let wv_entry = keys.iter().rfind(|k| {
        k.keyformat
            .as_deref()
            .is_some_and(|kf| kf.to_ascii_lowercase().contains(WIDEVINE_KEYFORMAT))
    });
    let active_wv_uri = wv_entry
        .and_then(|k| k.uri.as_deref())
        .or(fallback_key_uri)
        .unwrap_or_default();

    let mut pssh_candidates = Vec::new();
    if let Some(b64_part) = active_wv_uri.split_once(";base64,").map(|(_, b)| b)
        && let Ok(decoded) = B64.decode(b64_part.trim())
    {
        pssh_candidates.push(decoded);
    }
    if let Some(raw_init) = init_raw {
        pssh_candidates.extend(cenc::extract_pssh_boxes(raw_init));
    }
    if pssh_candidates.is_empty()
        && let Some(ref def) = tenc_defaults
    {
        pssh_candidates.push(crate::widevine_cdm::build_pssh_box_from_kid(
            &def.default_kid,
        ));
    }

    if let Some(fp_uri) = fp_entry.and_then(|k| k.uri.as_deref())
        && fp_uri.contains("P000000000")
        && wv_entry.is_none()
    {
        let kids = target_kids_from_defaults(tenc_defaults.as_ref());
        let mut content_keys = HashMap::with_capacity(kids.len());
        for kid in kids {
            content_keys.insert(kid, cenc::ENHANCED_HLS_PREFETCH_KEY);
        }
        return Ok(HlsStreamEncryption {
            defaults: tenc_defaults,
            keys: content_keys,
            fairplay_templates: HashMap::new(),
        });
    }

    if fairplay.is_loaded()
        && let Some(fp_uri) = fp_entry.and_then(|k| k.uri.as_deref())
    {
        let adam_id = fairplay_media_id(source);
        match fairplay
            .acquire_materials_for_uris(
                client,
                &[fp_uri.to_owned()],
                adam_id,
                source.is_library,
                source.key_server_url.as_deref(),
                source.fairplay_cert_url.as_deref(),
                bearer_token,
                user_token,
            )
            .await
        {
            Ok(materials) => {
                let kids = target_kids_from_defaults(tenc_defaults.as_ref());
                let mut content_keys = HashMap::new();
                let mut fairplay_templates = HashMap::new();
                for mat in materials.into_values() {
                    match mat {
                        FairPlayDecryptionMaterial::ContentKey(k) => {
                            for kid in &kids {
                                content_keys.insert(*kid, k);
                            }
                        }
                        FairPlayDecryptionMaterial::TemariTemplate(tmpl) => {
                            for kid in &kids {
                                fairplay_templates.insert(*kid, Arc::clone(&tmpl));
                            }
                        }
                    }
                }
                eprintln!(
                    "[amuseic-drm] FairPlay decryption ready: {} key(s), {} template(s)",
                    content_keys.len(),
                    fairplay_templates.len()
                );
                return Ok(HlsStreamEncryption {
                    defaults: tenc_defaults,
                    keys: content_keys,
                    fairplay_templates,
                });
            }
            Err(fp_err) => {
                if !cdm.is_loaded() || (wv_entry.is_none() && pssh_candidates.is_empty()) {
                    return Err(fp_err);
                }
                eprintln!("[amuseic-drm] FairPlay key failed ({fp_err}); trying Widevine");
            }
        }
    }

    if !cdm.is_loaded() {
        return Err(PlaybackError::DrmRequired(
            key_method
                .map(str::to_owned)
                .unwrap_or_else(|| "encrypted HLS segment".into()),
        ));
    }

    let key_server = source
        .key_server_url
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_APPLE_KEY_SERVER);

    let content_keys = acquire_keys_with_fallback(
        cdm,
        client,
        &pssh_candidates,
        active_wv_uri,
        key_server,
        source,
        bearer_token,
        user_token,
    )
    .await?;

    Ok(HlsStreamEncryption {
        defaults: tenc_defaults,
        keys: content_keys,
        fairplay_templates: HashMap::new(),
    })
}

#[derive(Debug, Clone)]
pub struct PreparedSegment {
    pub uri: String,
    pub byterange: Option<(usize, usize)>,
    pub start_ms: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone)]
pub struct HlsFallbackStream {
    pub init_plain: Vec<u8>,
    pub segments: Vec<PreparedSegment>,
    pub total_duration_ms: u64,
    pub format: AudioFormat,
    pub encryption: Option<HlsStreamEncryption>,
}

#[derive(Debug, Clone)]
pub enum PreparedAudioStream {
    Progressive {
        bytes: Vec<u8>,
        format: AudioFormat,
    },
    SegmentedHls {
        init_plain: Vec<u8>,
        segments: Vec<PreparedSegment>,
        total_duration_ms: u64,
        format: AudioFormat,
        encryption: Option<HlsStreamEncryption>,
        bearer_token: Option<String>,
        user_token: Option<String>,
        media_playlist_url: String,
        is_live: bool,
        prefetched_seg0: Option<Vec<u8>>,
        fallback: Option<Box<HlsFallbackStream>>,
    },
    LiveIcy {
        stream_url: String,
        content_type: String,
        format: AudioFormat,
    },
}

fn parse_pls_stream_url(text: &str) -> Option<String> {
    let mut entries: Vec<(u32, String)> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let kl = k.trim().to_ascii_lowercase();
        if let Some(num_str) = kl.strip_prefix("file")
            && let Ok(idx) = num_str.parse::<u32>()
        {
            let u = v.trim();
            if u.starts_with("http://") || u.starts_with("https://") {
                entries.push((idx, u.to_owned()));
            }
        }
    }
    entries.sort_by_key(|(idx, _)| *idx);
    // Prefer the last entry when TuneIn prepends a preroll ad as File1 and the live station as File2.
    entries.into_iter().last().map(|(_, u)| u)
}

async fn fetch_url_bytes_with_range(
    client: &Client,
    url: &str,
    byterange: Option<(usize, usize)>,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<Vec<u8>, PlaybackError> {
    let mut req = client.get(url);
    if should_send_apple_auth(url) {
        if let Some(dev) = bearer_token.filter(|s| !s.is_empty()) {
            req = req.header("Authorization", format!("Bearer {dev}"));
        }
        if let Some(ut) = user_token.filter(|s| !s.is_empty()) {
            req = req.header("Media-User-Token", ut);
        }
    }
    if let Some((start, len)) = byterange
        && len > 0
    {
        let end = start.saturating_add(len).saturating_sub(1);
        req = req.header("Range", format!("bytes={start}-{end}"));
    }
    let resp = req
        .send()
        .await
        .map_err(|e| PlaybackError::Io(e.to_string()))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(PlaybackError::Io(format!(
            "GET {url} returned HTTP {status}"
        )));
    }
    let is_infinite_live_audio = !url.contains(".m3u8")
        && resp.content_length().is_none()
        && (resp.headers().contains_key("icy-metaint")
            || resp.headers().contains_key("icy-name")
            || resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|ct| {
                    let l = ct.to_ascii_lowercase();
                    l.starts_with("audio/mpeg")
                        || l.starts_with("audio/aac")
                        || l.starts_with("audio/aacp")
                        || l.starts_with("application/ogg")
                }));
    if is_infinite_live_audio {
        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown");
        return Err(PlaybackError::Io(format!(
            "live ICY/Shoutcast stream ({ct}) at {url} requires streaming decoder"
        )));
    }
    let bytes = resp
        .bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| PlaybackError::Io(e.to_string()))?;
    if status == reqwest::StatusCode::OK
        && let Some((start, len)) = byterange
        && len > 0
        && start < bytes.len()
    {
        let end = start.saturating_add(len).min(bytes.len());
        return Ok(bytes[start..end].to_vec());
    }
    Ok(bytes)
}

pub async fn prepare_audio_stream_with_cdm(
    client: &Client,
    source: &LoadSource,
    cdm: &WidevineCdmManager,
) -> Result<PreparedAudioStream, PlaybackError> {
    let fairplay = FairPlayCdmManager::new();
    prepare_audio_stream_with_drm(client, source, cdm, &fairplay).await
}

pub async fn prepare_audio_stream_with_drm(
    client: &Client,
    source: &LoadSource,
    cdm: &WidevineCdmManager,
    fairplay: &FairPlayCdmManager,
) -> Result<PreparedAudioStream, PlaybackError> {
    let source_url = source.url.as_str();
    if source_url.starts_with("file://") || !source_url.contains("://") {
        let path = source_url.strip_prefix("file://").unwrap_or(source_url);
        let bytes = tokio::fs::read(path)
            .await
            .map_err(|e| PlaybackError::Io(format!("read {path}: {e}")))?;
        return Ok(PreparedAudioStream::Progressive {
            bytes,
            format: AudioFormat::Unknown,
        });
    }

    let bearer_token = source.bearer_token.as_deref();
    let user_token = source.user_token.as_deref();

    // Resolve TuneIn / Shoutcast `.pls` playlist files (e.g. `https://pls.tunein.com/.../playlist.pls?...`)
    let mut effective_url = source_url.to_owned();
    if effective_url.to_ascii_lowercase().contains(".pls") {
        let pls_bytes =
            fetch_url_bytes_with_range(client, &effective_url, None, None, None).await?;
        if let Ok(pls_text) = std::str::from_utf8(&pls_bytes)
            && let Some(target) = parse_pls_stream_url(pls_text)
        {
            eprintln!("[amuseic-radio] parsed PLS -> {target}");
            effective_url = target;
        }
    }

    let is_m3u8 = effective_url.contains(".m3u8");
    let first = if !is_m3u8 {
        // Probe headers first so infinite live ICY/Shoutcast HTTP streams don't block on `.bytes().await`
        let mut req = client
            .get(&effective_url)
            .header("User-Agent", "Mozilla/5.0");
        if should_send_apple_auth(&effective_url) {
            if let Some(dev) = bearer_token.filter(|s| !s.is_empty()) {
                req = req.header("Authorization", format!("Bearer {dev}"));
            }
            if let Some(ut) = user_token.filter(|s| !s.is_empty()) {
                req = req.header("Media-User-Token", ut);
            }
        }
        let resp = req
            .send()
            .await
            .map_err(|e| PlaybackError::Io(e.to_string()))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(PlaybackError::Io(format!(
                "GET {effective_url} returned HTTP {status}"
            )));
        }
        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_icy = resp.content_length().is_none()
            && (resp.headers().contains_key("icy-metaint")
                || resp.headers().contains_key("icy-name")
                || ct.starts_with("audio/mpeg")
                || ct.starts_with("audio/aac")
                || ct.starts_with("audio/aacp")
                || ct.starts_with("application/ogg"));
        if is_icy {
            eprintln!("[amuseic-radio] live ICY stream ready: ct={ct} url={effective_url}");
            return Ok(PreparedAudioStream::LiveIcy {
                stream_url: effective_url,
                content_type: ct,
                format: AudioFormat::Aac,
            });
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| PlaybackError::Io(e.to_string()))?
    } else {
        fetch_url_bytes_with_range(client, &effective_url, None, bearer_token, user_token).await?
    };

    let source_url = effective_url.as_str();
    if !is_m3u8
        && first.len() < 16_384
        && let Ok(txt) = std::str::from_utf8(&first)
        && txt.to_ascii_lowercase().contains("[playlist]")
        && let Some(target) = parse_pls_stream_url(txt)
    {
        eprintln!("[amuseic-radio] parsed inline PLS -> {target}");
        return Ok(PreparedAudioStream::LiveIcy {
            stream_url: target,
            content_type: "audio/aac".into(),
            format: AudioFormat::Aac,
        });
    }

    if !is_m3u8 && !first.starts_with(b"#EXTM3U") {
        let mut pssh_boxes = cenc::extract_pssh_boxes(&first);
        let (_, tenc_defaults) = cenc::parse_and_unencrypt_init(&first)?;
        let frag_info = inspect_fmp4_segment(&first).ok();
        if pssh_boxes.is_empty()
            && let Some(ref def) = tenc_defaults
        {
            pssh_boxes.push(crate::widevine_cdm::build_pssh_box_from_kid(
                &def.default_kid,
            ));
        }
        let has_encrypted_frag = frag_info.as_ref().is_some_and(|i| i.is_drm_encrypted)
            || tenc_defaults.as_ref().is_some_and(|d| d.is_protected);
        if has_encrypted_frag {
            if !cdm.is_loaded() {
                return Err(PlaybackError::DrmRequired(
                    "encrypted progressive MP4 requires Widevine .wvd CDM".into(),
                ));
            }
            if pssh_boxes.is_empty() {
                return Err(PlaybackError::DrmRequired(
                    "encrypted progressive MP4 missing both pssh and sinf/tenc".into(),
                ));
            }
            let key_server = source
                .key_server_url
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_APPLE_KEY_SERVER);
            let keys = acquire_keys_with_fallback(
                cdm,
                client,
                &pssh_boxes,
                "",
                key_server,
                source,
                bearer_token,
                user_token,
            )
            .await?;
            let plain = cenc::decrypt_fragment_buffer(&first, tenc_defaults.as_ref(), &keys)?;
            return Ok(PreparedAudioStream::Progressive {
                bytes: plain,
                format: AudioFormat::Unknown,
            });
        }
        return Ok(PreparedAudioStream::Progressive {
            bytes: first,
            format: AudioFormat::Unknown,
        });
    }

    let manifest_text =
        String::from_utf8(first).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
    let playlist = parse_m3u8(source_url, &manifest_text)?;

    if let HlsPlaylist::Master { variants, .. } = playlist {
        let chosen = select_hls_variant(&variants, source.audio_quality)
            .cloned()
            .ok_or_else(|| PlaybackError::HlsParse("no variants in master playlist".into()))?;
        eprintln!(
            "[amuseic-hls] quality={:?} chosen={:?} ({:?}) from {} variants",
            source.audio_quality,
            chosen.audio_format,
            chosen.audio_group.as_deref().unwrap_or(&chosen.codecs),
            variants.len()
        );
        let sub_bytes =
            fetch_url_bytes_with_range(client, &chosen.uri, None, bearer_token, user_token).await?;
        let sub_text =
            String::from_utf8(sub_bytes).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
        let sub_playlist = parse_m3u8(&chosen.uri, &sub_text)?;
        match prepare_media_playlist_with_cdm(
            client,
            source,
            cdm,
            fairplay,
            sub_playlist.clone(),
            chosen.uri.clone(),
            chosen.audio_format,
            bearer_token,
            user_token,
        )
        .await
        {
            Ok(stream) => Ok(stream),
            Err(PlaybackError::DrmRequired(ref msg))
                if chosen.audio_format == AudioFormat::Alac && msg.contains("status=-1002") =>
            {
                if let Some(aac) =
                    select_hls_variant(&variants, AudioQuality::Aac).filter(|v| v.uri != chosen.uri)
                {
                    let fb_bytes = fetch_url_bytes_with_range(
                        client,
                        &aac.uri,
                        None,
                        bearer_token,
                        user_token,
                    )
                    .await?;
                    let fb_text = String::from_utf8(fb_bytes)
                        .map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
                    let fb_playlist = parse_m3u8(&aac.uri, &fb_text)?;
                    let fb_stream = prepare_media_playlist_with_cdm(
                        client,
                        source,
                        cdm,
                        fairplay,
                        fb_playlist,
                        aac.uri.clone(),
                        aac.audio_format,
                        bearer_token,
                        user_token,
                    )
                    .await?;

                    if let Some(hybrid) = try_prepare_alac_prefetch_with_fallback(
                        client,
                        source,
                        sub_playlist,
                        chosen.uri.clone(),
                        &fb_stream,
                        bearer_token,
                        user_token,
                    )
                    .await
                    {
                        eprintln!(
                            "[amuseic-drm] Apple refused Widevine license for ALAC (status=-1002); playing unencrypted/prefetch ALAC then falling back to {:?} ({:?})",
                            aac.audio_format,
                            aac.audio_group.as_deref().unwrap_or(&aac.codecs)
                        );
                        return Ok(hybrid);
                    }

                    eprintln!(
                        "[amuseic-drm] Apple refused Widevine license for ALAC (status=-1002); falling back to {:?} ({:?})",
                        aac.audio_format,
                        aac.audio_group.as_deref().unwrap_or(&aac.codecs)
                    );
                    return Ok(fb_stream);
                }
                Err(PlaybackError::DrmRequired(msg.clone()))
            }
            Err(e) => Err(e),
        }
    } else {
        prepare_media_playlist_with_cdm(
            client,
            source,
            cdm,
            fairplay,
            playlist,
            source_url.to_owned(),
            AudioFormat::Unknown,
            bearer_token,
            user_token,
        )
        .await
    }
}

pub async fn prefetch_audio_drm_keys(
    client: &Client,
    source: &LoadSource,
    fairplay: &FairPlayCdmManager,
) -> Result<(), PlaybackError> {
    let url = source.url.as_str();
    if url.is_empty()
        || url.starts_with("file://")
        || url.starts_with("offline://")
        || url.starts_with("cache://")
        || !url.contains("://")
        || !url.to_ascii_lowercase().contains(".m3u8")
    {
        return Ok(());
    }

    let bearer_token = source.bearer_token.as_deref();
    let user_token = source.user_token.as_deref();

    let bytes = fetch_url_bytes_with_range(client, url, None, bearer_token, user_token).await?;
    if bytes.len() > MAX_PREFETCH_MANIFEST_BYTES {
        return Ok(());
    }
    let text = String::from_utf8(bytes).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
    let playlist = match parse_m3u8(url, &text)? {
        HlsPlaylist::Master { variants, .. } => {
            let Some(chosen) = select_hls_variant(&variants, source.audio_quality) else {
                return Ok(());
            };
            let chosen_uri = chosen.uri.clone();
            let bytes =
                fetch_url_bytes_with_range(client, &chosen_uri, None, bearer_token, user_token)
                    .await?;
            if bytes.len() > MAX_PREFETCH_MANIFEST_BYTES {
                return Ok(());
            }
            let text =
                String::from_utf8(bytes).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
            parse_m3u8(&chosen_uri, &text)?
        }
        other => other,
    };

    let HlsPlaylist::Media {
        is_encrypted,
        key_uri,
        keys,
        ..
    } = playlist
    else {
        return Ok(());
    };
    if !is_encrypted {
        return Ok(());
    }
    let uris = fairplay_key_uris(&keys, key_uri.as_deref());
    if uris.is_empty() {
        return Ok(());
    }

    let _ = fairplay
        .acquire_keys_for_uris(
            client,
            &uris,
            fairplay_media_id(source),
            source.is_library,
            source.key_server_url.as_deref(),
            source.fairplay_cert_url.as_deref(),
            bearer_token,
            user_token,
        )
        .await?;
    Ok(())
}

struct MediaPlaylistParts {
    init_raw: Option<Vec<u8>>,
    init_plain: Vec<u8>,
    tenc_defaults: Option<cenc::TrackEncryptionDefaults>,
    prepared_segments: Vec<PreparedSegment>,
    time_cursor_ms: u64,
    is_encrypted: bool,
    key_method: Option<String>,
    key_uri: Option<String>,
    keys: Vec<HlsKeyEntry>,
    is_live: bool,
    needs_drm: bool,
}

async fn parse_media_playlist_parts(
    client: &Client,
    playlist: HlsPlaylist,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<MediaPlaylistParts, PlaybackError> {
    match playlist {
        HlsPlaylist::Media {
            init_uri,
            init_byterange,
            segments,
            is_encrypted,
            key_method,
            key_uri,
            keys,
            is_live,
            ..
        } => {
            let resolved_init_range = init_byterange.map(|(len, off)| (off.unwrap_or(0), len));
            let init_raw = match init_uri {
                Some(ref iu) => Some(
                    fetch_url_bytes_with_range(
                        client,
                        iu,
                        resolved_init_range,
                        bearer_token,
                        user_token,
                    )
                    .await?,
                ),
                None => None,
            };

            let mut prepared_segments = Vec::with_capacity(segments.len());
            let mut last_uri: Option<String> = init_uri.clone();
            let mut byte_cursor: usize = resolved_init_range
                .map(|(s, l)| s.saturating_add(l))
                .unwrap_or(0);
            let mut time_cursor_ms: u64 = 0;

            for seg in segments {
                if last_uri.as_deref() != Some(seg.uri.as_str()) {
                    byte_cursor = 0;
                    last_uri = Some(seg.uri.clone());
                }
                let br = seg.byterange.map(|(len, off)| {
                    let start = off.unwrap_or(byte_cursor);
                    byte_cursor = start.saturating_add(len);
                    (start, len)
                });
                let dur_ms = (seg.duration_secs.max(0.0) * 1000.0).round() as u64;
                prepared_segments.push(PreparedSegment {
                    uri: seg.uri,
                    byterange: br,
                    start_ms: time_cursor_ms,
                    duration_ms: dur_ms,
                });
                time_cursor_ms = time_cursor_ms.saturating_add(dur_ms);
            }

            let mut init_plain = init_raw.clone().unwrap_or_default();
            let mut tenc_defaults = None;
            let mut init_protected = false;
            if let Some(ref raw_init) = init_raw
                && let Ok((unenc, defs)) = cenc::parse_and_unencrypt_init(raw_init)
            {
                init_protected = defs.as_ref().is_some_and(|d| {
                    d.is_protected || d.extra_descriptions.iter().any(|e| e.is_protected)
                });
                if init_protected || is_encrypted {
                    init_plain = unenc;
                }
                tenc_defaults = defs;
            }

            let needs_drm = is_encrypted || init_protected;
            Ok(MediaPlaylistParts {
                init_raw,
                init_plain,
                tenc_defaults,
                prepared_segments,
                time_cursor_ms,
                is_encrypted,
                key_method,
                key_uri,
                keys,
                is_live,
                needs_drm,
            })
        }
        HlsPlaylist::Master { .. } => Err(PlaybackError::HlsParse(
            "unexpected nested master playlist".into(),
        )),
    }
}

/// Attempts to prepare an ALAC stream using only clear/prefetch-key segments
/// (no Widevine content key) paired with an already-prepared AAC fallback.
/// Returns `None` if segment 0 cannot be decrypted without a Widevine key.
async fn try_prepare_alac_prefetch_with_fallback(
    client: &Client,
    source: &LoadSource,
    alac_playlist: HlsPlaylist,
    alac_playlist_url: String,
    fb_stream: &PreparedAudioStream,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Option<PreparedAudioStream> {
    let PreparedAudioStream::SegmentedHls {
        init_plain: fb_init,
        segments: fb_segments,
        total_duration_ms: fb_dur,
        format: fb_format,
        encryption: fb_enc,
        ..
    } = fb_stream
    else {
        return None;
    };

    let parts = parse_media_playlist_parts(client, alac_playlist, bearer_token, user_token)
        .await
        .ok()?;
    if parts.prepared_segments.is_empty() || parts.is_live {
        return None;
    }

    let prefetch_enc = if parts.needs_drm {
        Some(HlsStreamEncryption {
            defaults: parts.tenc_defaults,
            keys: HashMap::new(),
            fairplay_templates: HashMap::new(),
        })
    } else {
        None
    };

    let seg0 = fetch_and_decrypt_hls_segment(
        client,
        &parts.prepared_segments[0],
        prefetch_enc.as_ref(),
        bearer_token,
        user_token,
    )
    .await
    .ok()?;

    Some(PreparedAudioStream::SegmentedHls {
        init_plain: parts.init_plain,
        segments: parts.prepared_segments,
        total_duration_ms: parts.time_cursor_ms.max(*fb_dur),
        format: AudioFormat::Alac,
        encryption: prefetch_enc,
        bearer_token: source.bearer_token.clone(),
        user_token: source.user_token.clone(),
        media_playlist_url: alac_playlist_url,
        is_live: false,
        prefetched_seg0: Some(seg0),
        fallback: Some(Box::new(HlsFallbackStream {
            init_plain: fb_init.clone(),
            segments: fb_segments.clone(),
            total_duration_ms: *fb_dur,
            format: *fb_format,
            encryption: fb_enc.clone(),
        })),
    })
}

async fn prepare_media_playlist_with_cdm(
    client: &Client,
    source: &LoadSource,
    cdm: &WidevineCdmManager,
    fairplay: &FairPlayCdmManager,
    playlist: HlsPlaylist,
    media_playlist_url: String,
    detected_format: AudioFormat,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<PreparedAudioStream, PlaybackError> {
    let parts = parse_media_playlist_parts(client, playlist, bearer_token, user_token).await?;

    if parts.prepared_segments.is_empty() {
        let raw = parts.init_raw.unwrap_or_default();
        if !parts.is_encrypted {
            return Ok(PreparedAudioStream::Progressive {
                bytes: raw,
                format: detected_format,
            });
        }
        let (_, tenc_defaults) = cenc::parse_and_unencrypt_init(&raw)?;
        let enc = acquire_hls_encryption(
            cdm,
            fairplay,
            client,
            &parts.keys,
            parts.key_uri.as_deref(),
            parts.key_method.as_deref(),
            Some(&raw),
            tenc_defaults,
            source,
            bearer_token,
            user_token,
        )
        .await?;
        let plain = cenc::decrypt_fragment_buffer_with_temari(
            &raw,
            enc.defaults.as_ref(),
            &enc.keys,
            &enc.fairplay_templates,
        )?;
        return Ok(PreparedAudioStream::Progressive {
            bytes: plain,
            format: detected_format,
        });
    }

    let (encryption, raw_seg0) = {
        let keys_future = async {
            if parts.needs_drm {
                let started = Instant::now();
                let encryption = acquire_hls_encryption(
                    cdm,
                    fairplay,
                    client,
                    &parts.keys,
                    parts.key_uri.as_deref(),
                    parts.key_method.as_deref(),
                    parts.init_raw.as_deref(),
                    parts.tenc_defaults,
                    source,
                    bearer_token,
                    user_token,
                )
                .await?;
                eprintln!(
                    "[amuseic-latency] fairplay keys ready in {}ms",
                    started.elapsed().as_millis()
                );
                Ok::<_, PlaybackError>(Some(encryption))
            } else {
                Ok(None)
            }
        };
        let seg0_future = async {
            let Some(seg) = parts.prepared_segments.first() else {
                return Ok::<_, PlaybackError>(None);
            };
            let started = Instant::now();
            let raw = fetch_raw_hls_segment(client, seg, bearer_token, user_token).await?;
            eprintln!(
                "[amuseic-latency] segment 0 fetched in {}ms ({} bytes)",
                started.elapsed().as_millis(),
                raw.len()
            );
            Ok(Some(raw))
        };
        tokio::try_join!(keys_future, seg0_future)?
    };
    let prefetched_seg0 = match raw_seg0 {
        Some(raw) => Some(decrypt_raw_hls_segment(&raw, encryption.as_ref())?),
        None => None,
    };

    Ok(PreparedAudioStream::SegmentedHls {
        init_plain: parts.init_plain,
        segments: parts.prepared_segments,
        total_duration_ms: if parts.is_live {
            0
        } else {
            parts.time_cursor_ms
        },
        format: detected_format,
        encryption,
        bearer_token: source.bearer_token.clone(),
        user_token: source.user_token.clone(),
        media_playlist_url,
        is_live: parts.is_live,
        prefetched_seg0,
        fallback: None,
    })
}

pub async fn refresh_live_hls_segments(
    client: &Client,
    media_playlist_url: &str,
    start_time_ms: u64,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<(Vec<PreparedSegment>, bool), PlaybackError> {
    let raw =
        fetch_url_bytes_with_range(client, media_playlist_url, None, bearer_token, user_token)
            .await?;
    let text = String::from_utf8(raw).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
    match parse_m3u8(media_playlist_url, &text)? {
        HlsPlaylist::Media {
            segments, is_live, ..
        } => {
            let mut out = Vec::with_capacity(segments.len());
            let mut cursor_ms = start_time_ms;
            let mut last_uri: Option<String> = None;
            let mut byte_cursor = 0usize;
            for seg in segments {
                if last_uri.as_deref() != Some(seg.uri.as_str()) {
                    byte_cursor = 0;
                    last_uri = Some(seg.uri.clone());
                }
                let br = seg.byterange.map(|(len, off)| {
                    let start = off.unwrap_or(byte_cursor);
                    byte_cursor = start.saturating_add(len);
                    (start, len)
                });
                let dur_ms = (seg.duration_secs.max(0.0) * 1000.0).round() as u64;
                out.push(PreparedSegment {
                    uri: seg.uri,
                    byterange: br,
                    start_ms: cursor_ms,
                    duration_ms: dur_ms,
                });
                cursor_ms = cursor_ms.saturating_add(dur_ms);
            }
            Ok((out, is_live))
        }
        HlsPlaylist::Master { .. } => Ok((Vec::new(), false)),
    }
}

pub async fn fetch_raw_hls_segment(
    client: &Client,
    seg: &PreparedSegment,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<Vec<u8>, PlaybackError> {
    fetch_url_bytes_with_range(client, &seg.uri, seg.byterange, bearer_token, user_token).await
}

pub fn decrypt_raw_hls_segment(
    raw: &[u8],
    encryption: Option<&HlsStreamEncryption>,
) -> Result<Vec<u8>, PlaybackError> {
    if let Some(enc) = encryption {
        cenc::decrypt_fragment_buffer_with_temari(
            raw,
            enc.defaults.as_ref(),
            &enc.keys,
            &enc.fairplay_templates,
        )
    } else {
        Ok(raw.to_vec())
    }
}

pub async fn fetch_and_decrypt_hls_segment(
    client: &Client,
    seg: &PreparedSegment,
    encryption: Option<&HlsStreamEncryption>,
    bearer_token: Option<&str>,
    user_token: Option<&str>,
) -> Result<Vec<u8>, PlaybackError> {
    let raw = fetch_raw_hls_segment(client, seg, bearer_token, user_token).await?;
    decrypt_raw_hls_segment(&raw, encryption)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsMediaRendition {
    pub media_type: String,
    pub group_id: String,
    pub name: String,
    pub language: String,
    pub uri: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsVideoVariant {
    pub bandwidth: u64,
    pub codecs: String,
    pub width: u32,
    pub height: u32,
    pub audio_group: String,
    pub subtitles_group: String,
    pub uri: String,
}

#[derive(Debug)]
pub struct ResolvedVideoPlayback {
    pub play_url: String,
    pub subtitles: Vec<SubtitleTrack>,
    pub server: Option<LocalHlsServerHandle>,
}

pub fn parse_master_media_tracks(
    base_url: &str,
    text: &str,
) -> (Vec<HlsMediaRendition>, Vec<HlsVideoVariant>) {
    let base = Url::parse(base_url).ok();
    let resolve = |raw: &str| -> String {
        let trimmed = raw.trim().trim_matches('"');
        if let Some(b) = &base
            && let Ok(u) = b.join(trimmed)
        {
            return u.to_string();
        }
        trimmed.to_owned()
    };

    let mut renditions = Vec::new();
    let mut videos = Vec::new();
    let mut pending: Option<(u64, String, u32, u32, String, String)> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA:") {
            let attrs = parse_attr_list(rest);
            let media_type = attrs.get("TYPE").cloned().unwrap_or_default();
            let Some(uri) = attrs.get("URI").filter(|s| !s.is_empty()) else {
                continue;
            };
            renditions.push(HlsMediaRendition {
                media_type,
                group_id: attrs.get("GROUP-ID").cloned().unwrap_or_default(),
                name: attrs.get("NAME").cloned().unwrap_or_default(),
                language: attrs.get("LANGUAGE").cloned().unwrap_or_default(),
                uri: resolve(uri),
                is_default: attrs
                    .get("DEFAULT")
                    .is_some_and(|v| v.eq_ignore_ascii_case("YES")),
            });
        } else if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let attrs = parse_attr_list(rest);
            let bw = attrs
                .get("BANDWIDTH")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let codecs = attrs.get("CODECS").cloned().unwrap_or_default();
            let (w, h) = attrs
                .get("RESOLUTION")
                .and_then(|r| r.split_once('x'))
                .map(|(ws, hs)| {
                    (
                        ws.parse::<u32>().unwrap_or(0),
                        hs.parse::<u32>().unwrap_or(0),
                    )
                })
                .unwrap_or((0, 0));
            let audio_group = attrs.get("AUDIO").cloned().unwrap_or_default();
            let sub_group = attrs.get("SUBTITLES").cloned().unwrap_or_default();
            pending = Some((bw, codecs, w, h, audio_group, sub_group));
        } else if !line.starts_with('#')
            && let Some((bandwidth, codecs, width, height, audio_group, subtitles_group)) =
                pending.take()
        {
            videos.push(HlsVideoVariant {
                bandwidth,
                codecs,
                width,
                height,
                audio_group,
                subtitles_group,
                uri: resolve(line),
            });
        }
    }
    (renditions, videos)
}

fn parse_vtt_timestamp_ms(ts: &str) -> Option<u64> {
    let clean = ts.split_whitespace().next()?;
    let (hms, ms_str) = clean.rsplit_once('.').or_else(|| clean.rsplit_once(','))?;
    let ms = ms_str.get(..ms_str.len().min(3))?.parse::<u64>().ok()?;
    let parts: Vec<&str> = hms.split(':').collect();
    let secs = match parts.as_slice() {
        [m, s] => m.parse::<u64>().ok()? * 60 + s.parse::<u64>().ok()?,
        [h, m, s] => {
            h.parse::<u64>().ok()? * 3600 + m.parse::<u64>().ok()? * 60 + s.parse::<u64>().ok()?
        }
        _ => return None,
    };
    Some(secs * 1000 + ms)
}

fn strip_vtt_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_owned()
}

pub fn parse_webvtt(vtt: &str) -> Vec<SubtitleCue> {
    let mut cues = Vec::new();
    let normalized = vtt.replace("\r\n", "\n");
    for block in normalized.split("\n\n") {
        let mut lines = block.lines().map(str::trim).filter(|l| !l.is_empty());
        let Some(first) = lines.next() else { continue };
        let timing_line = if first.contains("-->") {
            first
        } else {
            let Some(second) = lines.next() else { continue };
            if !second.contains("-->") {
                continue;
            }
            second
        };
        let Some((start_raw, end_raw)) = timing_line.split_once("-->") else {
            continue;
        };
        let (Some(start_ms), Some(end_ms)) = (
            parse_vtt_timestamp_ms(start_raw),
            parse_vtt_timestamp_ms(end_raw),
        ) else {
            continue;
        };
        let text = strip_vtt_tags(&lines.collect::<Vec<_>>().join("\n"));
        if !text.is_empty() {
            cues.push(SubtitleCue {
                start_ms,
                end_ms,
                text,
            });
        }
    }
    cues
}

struct PreparedLazyTrack {
    m3u8: String,
    init_bytes: Vec<u8>,
    segments: HashMap<String, LazyHlsSegment>,
}

async fn prepare_lazy_media_track(
    client: &Client,
    media_url: &str,
    prefix: &str,
    source: &LoadSource,
    cdm: &WidevineCdmManager,
) -> Result<PreparedLazyTrack, PlaybackError> {
    let bearer_token = source.bearer_token.as_deref();
    let user_token = source.user_token.as_deref();
    let get_bytes = |url: String, range: Option<(usize, usize)>| async move {
        let mut req = client.get(&url);
        if should_send_apple_auth(&url) {
            if let Some(dev) = bearer_token.filter(|s| !s.is_empty()) {
                req = req.header("Authorization", format!("Bearer {dev}"));
            }
            if let Some(ut) = user_token.filter(|s| !s.is_empty()) {
                req = req.header("Media-User-Token", ut);
            }
        }
        if let Some((len, off)) = range
            && len > 0
        {
            let end = off.saturating_add(len).saturating_sub(1);
            req = req.header("Range", format!("bytes={off}-{end}"));
        }
        let resp = req
            .send()
            .await
            .map_err(|e| PlaybackError::Io(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(PlaybackError::Io(format!(
                "GET {url} returned HTTP {}",
                resp.status()
            )));
        }
        let partial = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
        let bytes = resp
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| PlaybackError::Io(e.to_string()))?;
        if !partial && let Some((len, off)) = range {
            let end = off.saturating_add(len).min(bytes.len());
            return Ok(bytes[off.min(bytes.len())..end].to_vec());
        }
        Ok(bytes)
    };

    let m3u8_bytes = get_bytes(media_url.to_owned(), None).await?;
    let m3u8_text =
        String::from_utf8(m3u8_bytes).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
    let HlsPlaylist::Media {
        init_uri,
        init_byterange,
        segments,
        is_encrypted,
        key_method,
        key_uri,
        keys,
        ..
    } = parse_m3u8(media_url, &m3u8_text)?
    else {
        return Err(PlaybackError::HlsParse("expected media playlist".into()));
    };

    if is_encrypted && !cdm.is_loaded() {
        return Err(PlaybackError::DrmRequired(
            key_method.unwrap_or_else(|| "encrypted video HLS track".into()),
        ));
    }

    let raw_init = match init_uri {
        Some(u) => {
            let range = init_byterange.map(|(len, off)| (len, off.unwrap_or(0)));
            get_bytes(u, range).await?
        }
        None => Vec::new(),
    };

    let (plain_init, track_crypto) = if is_encrypted && !raw_init.is_empty() {
        let wv_entry = keys.iter().find(|k| {
            k.keyformat
                .as_deref()
                .is_some_and(|kf| kf.to_ascii_lowercase().contains(WIDEVINE_KEYFORMAT))
        });
        let active_key_uri = wv_entry
            .and_then(|k| k.uri.clone())
            .or(key_uri)
            .unwrap_or_default();
        let mut pssh_candidates = Vec::new();
        if let Some(b64_part) = active_key_uri.split_once(";base64,").map(|(_, b)| b)
            && let Ok(decoded) = B64.decode(b64_part.trim())
        {
            pssh_candidates.push(decoded);
        }
        pssh_candidates.extend(cenc::extract_pssh_boxes(&raw_init));
        if pssh_candidates.is_empty()
            && let Ok((_, Some(def))) = cenc::parse_and_unencrypt_init(&raw_init)
        {
            pssh_candidates.push(crate::widevine_cdm::build_pssh_box_from_kid(
                &def.default_kid,
            ));
        }
        let key_server = source
            .key_server_url
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_APPLE_KEY_SERVER);
        let content_keys = acquire_keys_with_fallback(
            cdm,
            client,
            &pssh_candidates,
            &active_key_uri,
            key_server,
            source,
            bearer_token,
            user_token,
        )
        .await?;
        let (unenc_init, defaults) = cenc::parse_and_unencrypt_init(&raw_init)?;
        let Some(def) = defaults else {
            return Err(PlaybackError::DrmRequired(
                "init segment missing sinf/tenc encryption defaults".into(),
            ));
        };
        (
            unenc_init,
            Some(Arc::new(LazyTrackCrypto {
                defaults: def,
                keys: content_keys,
            })),
        )
    } else {
        (raw_init, None)
    };

    let seg_count = segments.len();
    let max_dur = segments
        .iter()
        .map(|s| s.duration_secs.max(0.1))
        .fold(1.0f64, f64::max)
        .ceil() as u64;
    let mut pl = format!(
        "#EXTM3U\n#EXT-X-VERSION:6\n#EXT-X-TARGETDURATION:{}\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-INDEPENDENT-SEGMENTS\n#EXT-X-MAP:URI=\"/{prefix}/init.mp4\"\n",
        max_dur.max(1)
    );

    let mut lazy_segs = HashMap::with_capacity(seg_count);
    let mut cursor = 0usize;
    let content_type = if prefix == "audio" {
        "audio/iso.segment"
    } else {
        "video/iso.segment"
    };

    for (idx, seg) in segments.into_iter().enumerate() {
        let dur = seg.duration_secs.max(0.1);
        let seg_path = format!("/{prefix}/seg_{idx}.m4s");
        pl.push_str(&format!("#EXTINF:{dur:.6},\n{seg_path}\n"));

        let resolved_range = seg.byterange.map(|(len, off)| {
            let start = off.unwrap_or(cursor);
            cursor = start.saturating_add(len);
            (len, start)
        });
        let mut next_paths = Vec::with_capacity(4);
        for ahead in 1..=4 {
            if idx + ahead < seg_count {
                next_paths.push(format!("/{prefix}/seg_{}.m4s", idx + ahead));
            }
        }
        lazy_segs.insert(
            seg_path,
            LazyHlsSegment {
                url: seg.uri,
                byterange: resolved_range,
                content_type,
                crypto: track_crypto.clone(),
                next_paths,
            },
        );
    }
    pl.push_str("#EXT-X-ENDLIST\n");

    Ok(PreparedLazyTrack {
        m3u8: pl,
        init_bytes: plain_init,
        segments: lazy_segs,
    })
}

pub async fn fetch_playable_video_with_cdm(
    client: &Client,
    source: &LoadSource,
    cdm: &WidevineCdmManager,
) -> Result<ResolvedVideoPlayback, PlaybackError> {
    let source_url = source.url.as_str();
    let bearer_token = source.bearer_token.as_deref();
    let user_token = source.user_token.as_deref();
    let get_raw = |url: String| async move {
        let mut req = client.get(&url);
        if should_send_apple_auth(&url) {
            if let Some(dev) = bearer_token.filter(|s| !s.is_empty()) {
                req = req.header("Authorization", format!("Bearer {dev}"));
            }
            if let Some(ut) = user_token.filter(|s| !s.is_empty()) {
                req = req.header("Media-User-Token", ut);
            }
        }
        let resp = req
            .send()
            .await
            .map_err(|e| PlaybackError::Io(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(PlaybackError::Io(format!(
                "GET {url} returned HTTP {}",
                resp.status()
            )));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| PlaybackError::Io(e.to_string()))
    };

    if !source_url.contains(".m3u8") {
        let head = get_raw(source_url.to_owned()).await?;
        if !head.starts_with(b"#EXTM3U") {
            let mut pssh_boxes = cenc::extract_pssh_boxes(&head);
            let (_, tenc_defaults) = cenc::parse_and_unencrypt_init(&head)?;
            let frag_info = inspect_fmp4_segment(&head).ok();
            let has_encrypted = frag_info.as_ref().is_some_and(|i| i.is_drm_encrypted)
                || tenc_defaults.as_ref().is_some_and(|d| d.is_protected);
            if !has_encrypted {
                return Ok(ResolvedVideoPlayback {
                    play_url: source_url.to_owned(),
                    subtitles: Vec::new(),
                    server: None,
                });
            }
            if !cdm.is_loaded() {
                return Err(PlaybackError::DrmRequired(
                    "encrypted progressive video requires Widevine .wvd CDM".into(),
                ));
            }
            if pssh_boxes.is_empty()
                && let Some(ref def) = tenc_defaults
            {
                pssh_boxes.push(crate::widevine_cdm::build_pssh_box_from_kid(
                    &def.default_kid,
                ));
            }
            let key_server = source
                .key_server_url
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_APPLE_KEY_SERVER);
            let keys = acquire_keys_with_fallback(
                cdm,
                client,
                &pssh_boxes,
                "",
                key_server,
                source,
                bearer_token,
                user_token,
            )
            .await?;
            let plain = cenc::decrypt_fragment_buffer(&head, tenc_defaults.as_ref(), &keys)?;
            let mut files = HashMap::new();
            files.insert("/video.mp4".into(), ("video/mp4", plain));
            let srv = start_local_hls_server(HlsServeMedia {
                master_m3u8: String::new(),
                video_m3u8: String::new(),
                audio_m3u8: None,
                files,
                lazy: None,
            })
            .await
            .map_err(|e| PlaybackError::Io(e.to_string()))?;
            let play_url = srv.master_url.replace("/master.m3u8", "/video.mp4");
            return Ok(ResolvedVideoPlayback {
                play_url,
                subtitles: Vec::new(),
                server: Some(srv),
            });
        }
    }

    let master_bytes = get_raw(source_url.to_owned()).await?;
    let master_text =
        String::from_utf8(master_bytes).map_err(|e| PlaybackError::HlsParse(e.to_string()))?;
    let (renditions, mut videos) = parse_master_media_tracks(source_url, &master_text);

    videos.sort_by_key(|v| {
        let is_avc = v.codecs.to_ascii_lowercase().contains("avc1") || v.codecs.is_empty();
        let h_ok = v.height == 0 || v.height <= 1080;
        let bonus = (if is_avc { 100_000_000u64 } else { 0 }) + (if h_ok { 50_000_000 } else { 0 });
        std::cmp::Reverse(bonus + v.bandwidth.min(40_000_000))
    });

    let chosen_video = videos.into_iter().next().ok_or_else(|| {
        PlaybackError::HlsParse("no video variants in music video playlist".into())
    })?;

    let chosen_audio = renditions
        .iter()
        .filter(|r| r.media_type.eq_ignore_ascii_case("AUDIO"))
        .find(|r| {
            (chosen_video.audio_group.is_empty() || r.group_id == chosen_video.audio_group)
                && r.is_default
        })
        .or_else(|| {
            renditions
                .iter()
                .find(|r| r.media_type.eq_ignore_ascii_case("AUDIO"))
        })
        .cloned();

    let sub_renditions: Vec<HlsMediaRendition> = renditions
        .into_iter()
        .filter(|r| r.media_type.eq_ignore_ascii_case("SUBTITLES"))
        .collect();

    let video_fut = prepare_lazy_media_track(client, &chosen_video.uri, "video", source, cdm);
    let audio_fut = async {
        match chosen_audio {
            Some(ref a) => Ok::<_, PlaybackError>(Some(
                prepare_lazy_media_track(client, &a.uri, "audio", source, cdm).await?,
            )),
            None => Ok(None),
        }
    };
    let subs_fut = async {
        let work = async {
            let fetched_tracks: Vec<Option<SubtitleTrack>> =
                stream::iter(sub_renditions.into_iter().take(6))
                    .map(|sr| async move {
                        let sub_pl_bytes = get_raw(sr.uri.clone()).await.ok()?;
                        let sub_pl_text = String::from_utf8(sub_pl_bytes).ok()?;
                        let HlsPlaylist::Media { segments, .. } =
                            parse_m3u8(&sr.uri, &sub_pl_text).ok()?
                        else {
                            return None;
                        };
                        let seg_urls: Vec<String> = segments.into_iter().map(|s| s.uri).collect();
                        let fetched: Vec<Result<Vec<u8>, PlaybackError>> = stream::iter(seg_urls)
                            .map(&get_raw)
                            .buffered(6)
                            .collect()
                            .await;
                        let mut all_cues = Vec::new();
                        for chunk in fetched.into_iter().flatten() {
                            if let Ok(s) = String::from_utf8(chunk) {
                                all_cues.extend(parse_webvtt(&s));
                            }
                        }
                        all_cues.sort_by_key(|c| c.start_ms);
                        all_cues.dedup_by(|a, b| a.start_ms == b.start_ms && a.text == b.text);
                        if all_cues.is_empty() {
                            return None;
                        }
                        Some(SubtitleTrack {
                            language: sr.language,
                            name: if sr.name.is_empty() {
                                "Subtitles".into()
                            } else {
                                sr.name
                            },
                            cues: all_cues,
                        })
                    })
                    .buffer_unordered(6)
                    .collect()
                    .await;
            fetched_tracks.into_iter().flatten().collect::<Vec<_>>()
        };
        tokio::time::timeout(std::time::Duration::from_millis(1500), work)
            .await
            .unwrap_or_default()
    };

    let (video_res, audio_res, subtitles) = tokio::join!(video_fut, audio_fut, subs_fut);
    let video_track = video_res?;
    let audio_track = audio_res?;

    let mut files: HashMap<String, (&'static str, Vec<u8>)> = HashMap::new();
    files.insert(
        "/video/init.mp4".into(),
        ("video/mp4", video_track.init_bytes),
    );
    let mut lazy_segments = video_track.segments;

    let mut master_m3u8 = String::from("#EXTM3U\n#EXT-X-VERSION:6\n");
    let audio_m3u8 = if let Some(at) = audio_track {
        files.insert("/audio/init.mp4".into(), ("audio/mp4", at.init_bytes));
        lazy_segments.extend(at.segments);
        master_m3u8.push_str(
            "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aud\",NAME=\"Audio\",DEFAULT=YES,AUTOSELECT=YES,URI=\"/audio.m3u8\"\n",
        );
        master_m3u8.push_str(&format!(
            "#EXT-X-STREAM-INF:BANDWIDTH={},AUDIO=\"aud\"\n/video.m3u8\n",
            chosen_video.bandwidth.max(1_000_000)
        ));
        Some(at.m3u8)
    } else {
        master_m3u8.push_str(&format!(
            "#EXT-X-STREAM-INF:BANDWIDTH={}\n/video.m3u8\n",
            chosen_video.bandwidth.max(1_000_000)
        ));
        None
    };

    let srv = start_local_hls_server(HlsServeMedia {
        master_m3u8,
        video_m3u8: video_track.m3u8,
        audio_m3u8,
        files,
        lazy: Some(LazyHlsFetcher {
            client: client.clone(),
            bearer_token: source.bearer_token.clone(),
            user_token: source.user_token.clone(),
            segments: lazy_segments,
        }),
    })
    .await
    .map_err(|e| PlaybackError::Io(e.to_string()))?;

    let play_url = srv.master_url.clone();
    Ok(ResolvedVideoPlayback {
        play_url,
        subtitles,
        server: Some(srv),
    })
}

pub fn extract_live_timed_metadata(segment_bytes: &[u8]) -> Option<crate::traits::TimedMetadata> {
    if segment_bytes.len() >= 8 && &segment_bytes[4..8] == b"ftyp" {
        return None;
    }

    let mut offset = 0usize;
    while offset + 8 <= segment_bytes.len() {
        let box_size = u32::from_be_bytes([
            segment_bytes[offset],
            segment_bytes[offset + 1],
            segment_bytes[offset + 2],
            segment_bytes[offset + 3],
        ]) as usize;
        let box_type = &segment_bytes[offset + 4..offset + 8];
        if box_type == b"moof" {
            break;
        }
        if box_size < 8 || offset + box_size > segment_bytes.len() {
            break;
        }
        if box_type == b"emsg"
            && let Some(payload) = parse_emsg_payload(&segment_bytes[offset + 8..offset + box_size])
            && let Some(meta) = parse_id3_timed_metadata(payload)
        {
            return Some(meta);
        }
        offset += box_size;
    }
    None
}

fn parse_emsg_payload(body: &[u8]) -> Option<&[u8]> {
    if body.len() < 4 {
        return None;
    }
    let version = body[0];
    let mut pos = 4;
    if version == 0 {
        pos = skip_cstr(body, pos)?;
        pos = skip_cstr(body, pos)?;
        pos = pos.checked_add(16)?;
    } else if version == 1 {
        pos = pos.checked_add(20)?;
        pos = skip_cstr(body, pos)?;
        pos = skip_cstr(body, pos)?;
    } else {
        return None;
    }
    body.get(pos..)
}

fn skip_cstr(data: &[u8], start: usize) -> Option<usize> {
    let rel = data.get(start..)?.iter().position(|&b| b == 0)?;
    Some(start + rel + 1)
}

fn decode_syncsafe_u32(b: &[u8]) -> usize {
    ((b[0] as usize & 0x7f) << 21)
        | ((b[1] as usize & 0x7f) << 14)
        | ((b[2] as usize & 0x7f) << 7)
        | (b[3] as usize & 0x7f)
}

fn parse_id3_timed_metadata(data: &[u8]) -> Option<crate::traits::TimedMetadata> {
    if data.len() < 10 || &data[0..3] != b"ID3" {
        return None;
    }
    let ver_major = data[3];
    if ver_major != 3 && ver_major != 4 {
        return None;
    }
    let flags = data[5];
    let tag_size = decode_syncsafe_u32(&data[6..10]);
    let tag_end = (10 + tag_size).min(data.len());
    let mut pos = 10usize;
    if flags & 0x40 != 0 && pos + 4 <= tag_end {
        let ext_size = if ver_major == 4 {
            decode_syncsafe_u32(&data[pos..pos + 4])
        } else {
            u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize
                + 4
        };
        pos = (pos + ext_size).min(tag_end);
    }

    let mut meta = crate::traits::TimedMetadata::default();
    while pos + 10 <= tag_end {
        let id = &data[pos..pos + 4];
        if id[0] == 0 {
            break;
        }
        let frame_size = if ver_major == 4 {
            decode_syncsafe_u32(&data[pos + 4..pos + 8])
        } else {
            u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
                as usize
        };
        pos += 10;
        if frame_size == 0 || pos + frame_size > tag_end {
            break;
        }
        let frame_body = &data[pos..pos + frame_size];
        pos += frame_size;

        match id {
            b"TIT2" => meta.title = decode_id3_text(frame_body),
            b"TPE1" => meta.artist = decode_id3_text(frame_body),
            b"TALB" => meta.album = decode_id3_text(frame_body),
            b"WXXX" => {
                if let Some((desc, url)) = decode_id3_wxxx(frame_body)
                    && desc.starts_with("artwork")
                    && meta.artwork_url.is_empty()
                {
                    meta.artwork_url = url;
                }
            }
            _ => {}
        }
    }

    if meta.title.is_empty()
        && meta.artist.is_empty()
        && meta.album.is_empty()
        && meta.artwork_url.is_empty()
    {
        None
    } else {
        Some(meta)
    }
}

fn decode_id3_text(body: &[u8]) -> String {
    if body.is_empty() {
        return String::new();
    }
    decode_id3_encoded_str(body[0], &body[1..])
}

fn decode_id3_wxxx(body: &[u8]) -> Option<(String, String)> {
    if body.is_empty() {
        return None;
    }
    let enc = body[0];
    let rest = &body[1..];
    let (desc_bytes, url_bytes) = if enc == 1 || enc == 2 {
        let mut i = 0;
        let mut split = None;
        while i + 1 < rest.len() {
            if rest[i] == 0 && rest[i + 1] == 0 {
                split = Some((&rest[..i], &rest[i + 2..]));
                break;
            }
            i += 2;
        }
        split?
    } else {
        let pos = rest.iter().position(|&b| b == 0)?;
        (&rest[..pos], &rest[pos + 1..])
    };
    let desc = decode_id3_encoded_str(enc, desc_bytes);
    let url = decode_id3_encoded_str(0, url_bytes);
    Some((desc, url))
}

fn decode_id3_encoded_str(enc: u8, bytes: &[u8]) -> String {
    let s = match enc {
        0 => bytes.iter().map(|&b| b as char).collect::<String>(),
        1 | 2 => {
            let (be, data) = if enc == 1 && bytes.len() >= 2 {
                match (bytes[0], bytes[1]) {
                    (0xFE, 0xFF) => (true, &bytes[2..]),
                    (0xFF, 0xFE) => (false, &bytes[2..]),
                    _ => (true, bytes),
                }
            } else {
                (true, bytes)
            };
            let units: Vec<u16> = data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| {
                    if be {
                        u16::from_be_bytes([c[0], c[1]])
                    } else {
                        u16::from_le_bytes([c[0], c[1]])
                    }
                })
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    s.trim_end_matches('\0').trim().to_owned()
}

#[cfg(test)]
mod timed_metadata_tests {
    use super::{HlsKeyEntry, extract_live_timed_metadata, fairplay_key_uris};

    fn id3_text_frame(id: &[u8; 4], text: &str) -> Vec<u8> {
        let mut body = vec![3u8];
        body.extend_from_slice(text.as_bytes());
        let len = body.len() as u32;
        let mut frame = Vec::new();
        frame.extend_from_slice(id);
        frame.extend_from_slice(&[
            ((len >> 21) & 0x7f) as u8,
            ((len >> 14) & 0x7f) as u8,
            ((len >> 7) & 0x7f) as u8,
            (len & 0x7f) as u8,
        ]);
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&body);
        frame
    }

    fn id3_wxxx_frame(desc: &str, url: &str) -> Vec<u8> {
        let mut body = vec![3u8];
        body.extend_from_slice(desc.as_bytes());
        body.push(0);
        body.extend_from_slice(url.as_bytes());
        let len = body.len() as u32;
        let mut frame = Vec::new();
        frame.extend_from_slice(b"WXXX");
        frame.extend_from_slice(&[
            ((len >> 21) & 0x7f) as u8,
            ((len >> 14) & 0x7f) as u8,
            ((len >> 7) & 0x7f) as u8,
            (len & 0x7f) as u8,
        ]);
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&body);
        frame
    }

    #[test]
    fn extracts_id3_timed_metadata_from_emsg_v1() {
        let mut frames = Vec::new();
        frames.extend_from_slice(&id3_text_frame(b"TIT2", "Cruel Summer"));
        frames.extend_from_slice(&id3_text_frame(b"TPE1", "Taylor Swift"));
        frames.extend_from_slice(&id3_text_frame(b"TALB", "Lover"));
        frames.extend_from_slice(&id3_wxxx_frame(
            "artwork_1",
            "https://is1-ssl.mzstatic.com/image/thumb/Music/{w}x{h}bb.jpg",
        ));

        let tag_len = frames.len() as u32;
        let mut id3 = Vec::from(&b"ID3\x04\x00\x00"[..]);
        id3.extend_from_slice(&[
            ((tag_len >> 21) & 0x7f) as u8,
            ((tag_len >> 14) & 0x7f) as u8,
            ((tag_len >> 7) & 0x7f) as u8,
            (tag_len & 0x7f) as u8,
        ]);
        id3.extend_from_slice(&frames);

        let mut emsg_body = vec![1, 0, 0, 0];
        emsg_body.extend_from_slice(&1000u32.to_be_bytes());
        emsg_body.extend_from_slice(&5000u64.to_be_bytes());
        emsg_body.extend_from_slice(&0u32.to_be_bytes());
        emsg_body.extend_from_slice(&1u32.to_be_bytes());
        emsg_body.extend_from_slice(b"https://aomedia.org/emsg/ID3\0");
        emsg_body.extend_from_slice(b"\0");
        emsg_body.extend_from_slice(&id3);

        let emsg_size = (8 + emsg_body.len()) as u32;
        let mut seg = Vec::new();
        seg.extend_from_slice(&emsg_size.to_be_bytes());
        seg.extend_from_slice(b"emsg");
        seg.extend_from_slice(&emsg_body);
        seg.extend_from_slice(&8u32.to_be_bytes());
        seg.extend_from_slice(b"moof");

        let meta = extract_live_timed_metadata(&seg).expect("should parse emsg ID3");
        assert_eq!(meta.title, "Cruel Summer");
        assert_eq!(meta.artist, "Taylor Swift");
        assert_eq!(meta.album, "Lover");
        assert_eq!(
            meta.artwork_url,
            "https://is1-ssl.mzstatic.com/image/thumb/Music/{w}x{h}bb.jpg"
        );
    }

    #[test]
    fn fairplay_key_uris_collects_skd_dedupes_and_skips_prefetch() {
        let keys = vec![
            HlsKeyEntry {
                method: "SAMPLE-AES".into(),
                uri: Some("skd://first".into()),
                keyformat: None,
                iv: None,
            },
            HlsKeyEntry {
                method: "SAMPLE-AES".into(),
                uri: Some("skd://first".into()),
                keyformat: None,
                iv: None,
            },
            HlsKeyEntry {
                method: "SAMPLE-AES".into(),
                uri: Some("skd://P000000000".into()),
                keyformat: None,
                iv: None,
            },
            HlsKeyEntry {
                method: "SAMPLE-AES".into(),
                uri: Some("skd://second".into()),
                keyformat: None,
                iv: None,
            },
        ];

        assert_eq!(
            fairplay_key_uris(&keys, None),
            vec!["skd://first".to_string(), "skd://second".to_string()]
        );
    }

    #[test]
    fn fairplay_key_uris_collects_keyformat_match_with_mixed_case() {
        let keys = vec![HlsKeyEntry {
            method: "SAMPLE-AES".into(),
            uri: Some("https://keys.example.com/fairplay".into()),
            keyformat: Some("Com.Apple.StreamingKeyDelivery".into()),
            iv: None,
        }];

        assert_eq!(
            fairplay_key_uris(&keys, None),
            vec!["https://keys.example.com/fairplay".to_string()]
        );
    }

    #[test]
    fn fairplay_key_uris_uses_fallback_only_when_no_key_matched() {
        let unmatched = vec![HlsKeyEntry {
            method: "NONE".into(),
            uri: None,
            keyformat: None,
            iv: None,
        }];
        assert_eq!(
            fairplay_key_uris(&unmatched, Some("skd://fallback")),
            vec!["skd://fallback".to_string()]
        );

        let matched = vec![HlsKeyEntry {
            method: "SAMPLE-AES".into(),
            uri: Some("skd://from-key".into()),
            keyformat: None,
            iv: None,
        }];
        assert_eq!(
            fairplay_key_uris(&matched, Some("skd://fallback")),
            vec!["skd://from-key".to_string()]
        );
    }
}
