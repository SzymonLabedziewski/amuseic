use amuseic_playback::hls::{HlsPlaylist, inspect_fmp4_segment, parse_m3u8};
use amuseic_playback::{
    AudioFormat, BackendState, LoadSource, MediaMetadata, NativeHlsBackend, PlaybackBackend,
    PlaybackError, decode_audio_bytes,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn make_pcm_wav_bytes(sample_rate: u32, duration_secs: f32) -> Vec<u8> {
    let channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let num_frames = (sample_rate as f32 * duration_secs) as u32;
    let data_bytes = num_frames * u32::from(channels) * 2;
    let riff_size = 36 + data_bytes;

    let mut out = Vec::with_capacity((44 + data_bytes) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * u32::from(channels) * 2;
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..num_frames {
        let s = (((i as f32 * 440.0 * 2.0 * std::f32::consts::PI) / sample_rate as f32).sin()
            * 8000.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[test]
fn reference_preview_mp4_fragment_inspects_cleanly() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir.parent().unwrap().parent().unwrap();
    let sample_path = workspace_root.join(
        "reference/sources/https:/aod-ssl.itunes.apple.com/itunes-assets/Music211/v4/37/52/fc/3752fcc5-f8d7-1dc9-2200-4434b7ff01ca/mzaf_A1832972259.rmhq.aac.wa.mp4",
    );
    let bytes = if sample_path.exists() {
        std::fs::read(&sample_path).expect("reference mp4 fixture must be readable")
    } else {
        // Synthetic encrypted moof+mdat fMP4 fragment for CI environments without local reference/ dumps.
        let mut trun_payload = vec![0u8; 4];
        trun_payload.extend_from_slice(&430u32.to_be_bytes());
        let traf = mp4_box(
            b"traf",
            &[mp4_box(b"trun", &trun_payload), mp4_box(b"senc", &[0u8; 8])].concat(),
        );
        let moof = mp4_box(b"moof", &traf);
        let mdat = mp4_box(b"mdat", &vec![0u8; 4096]);
        [moof, mdat].concat()
    };
    let info = inspect_fmp4_segment(&bytes).expect("moof+mdat fMP4 segment parses");
    assert_eq!(info.top_boxes, vec!["moof", "mdat"]);
    assert!(info.is_fragment);
    assert!(info.is_drm_encrypted);
    assert_eq!(info.sample_count, 430);
    assert!(info.payload_bytes >= 4096);

    let err = decode_audio_bytes(&bytes).unwrap_err();
    assert!(matches!(err, PlaybackError::DrmRequired(_)));
}

#[test]
fn audio_format_tag_mapping_matches_spec() {
    assert_eq!(
        AudioFormat::from_codec_tag("mp4a.40.2", None),
        AudioFormat::Aac
    );
    assert_eq!(
        AudioFormat::from_codec_tag("mp4a.40.5", None),
        AudioFormat::HeAac
    );
    assert_eq!(
        AudioFormat::from_codec_tag("mp4a.40.34", None),
        AudioFormat::Mp3
    );
    assert_eq!(AudioFormat::from_codec_tag("alac", None), AudioFormat::Alac);
    assert_eq!(AudioFormat::from_codec_tag("flac", None), AudioFormat::Flac);
    assert_eq!(AudioFormat::from_codec_tag("ac-3", None), AudioFormat::Ac3);
    assert_eq!(
        AudioFormat::from_codec_tag("ec-3", Some("6")),
        AudioFormat::Ec3
    );
    assert_eq!(
        AudioFormat::from_codec_tag("ec-3", Some("16/JOC")),
        AudioFormat::Atmos
    );
}

#[test]
fn parses_master_and_media_hls_manifests() {
    let master = r#"#EXTM3U
#EXT-X-SESSION-DATA:DATA-ID="com.apple.hls.audio-type",VALUE="Atmos"
#EXT-X-STREAM-INF:BANDWIDTH=256000,CODECS="mp4a.40.2"
aac/stream.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=1500000,CODECS="alac"
alac/stream.m3u8
"#;
    match parse_m3u8("https://example.apple.com/master.m3u8", master).unwrap() {
        HlsPlaylist::Master {
            variants,
            session_data,
        } => {
            assert_eq!(variants.len(), 2);
            assert_eq!(variants[0].uri, "https://example.apple.com/aac/stream.m3u8");
            assert_eq!(variants[1].audio_format, AudioFormat::Alac);
            assert_eq!(
                session_data
                    .get("com.apple.hls.audio-type")
                    .map(String::as_str),
                Some("Atmos")
            );
        }
        _ => panic!("expected Master playlist"),
    }

    let media = r#"#EXTM3U
#EXT-X-MAP:URI="init.mp4"
#EXT-X-KEY:METHOD=NONE
#EXTINF:6.0,
seg1.mp4
"#;
    match parse_m3u8("https://example.apple.com/aac/stream.m3u8", media).unwrap() {
        HlsPlaylist::Media {
            init_uri,
            segments,
            is_encrypted,
            ..
        } => {
            assert_eq!(
                init_uri.as_deref(),
                Some("https://example.apple.com/aac/init.mp4")
            );
            assert_eq!(segments.len(), 1);
            assert_eq!(segments[0].uri, "https://example.apple.com/aac/seg1.mp4");
            assert!(!is_encrypted);
        }
        _ => panic!("expected Media playlist"),
    }
}

#[tokio::test]
async fn native_hls_backend_decodes_plays_and_seeks_pcm_wav() {
    unsafe {
        std::env::set_var("AMUSEIC_HEADLESS_AUDIO", "1");
    }
    let wav = make_pcm_wav_bytes(44_100, 1.0);
    let summary = decode_audio_bytes(&wav).expect("symphonia decodes PCM WAV");
    assert_eq!(summary.sample_rate, 44_100);
    assert_eq!(summary.channels, 2);
    assert!(summary.decoded_frames >= 44_000);

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp = std::env::temp_dir().join(format!("amuseic_test_{stamp}.wav"));
    std::fs::write(&tmp, &wav).unwrap();

    let backend = NativeHlsBackend::default();
    backend
        .load(LoadSource {
            url: tmp.to_string_lossy().into_owned(),
            metadata: MediaMetadata {
                title: "Tone".into(),
                artist: "Amuseic".into(),
                album: "Verify".into(),
                artwork_url: String::new(),
                duration_ms: 1000,
                is_preview: true,
                audio_format: AudioFormat::Pcm,
            },
            bearer_token: None,
            user_token: None,
            ..Default::default()
        })
        .await
        .expect("loads local WAV cleanly");
    assert_eq!(backend.state(), BackendState::Ready);
    backend.set_volume(0.5).await.unwrap();
    backend.play().await.unwrap();
    assert_eq!(backend.state(), BackendState::Playing);
    backend.seek(350).await.unwrap();
    assert!(backend.position_ms() >= 350);
    backend.pause().await.unwrap();
    assert_eq!(backend.state(), BackendState::Paused);
    backend.stop().await.unwrap();
    assert_eq!(backend.state(), BackendState::Stopped);

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn parses_dual_fairplay_and_widevine_hls_keys() {
    let media = r#"#EXTM3U
#EXT-X-MAP:URI="P1561774686_AAC-.mp4",BYTERANGE="1521@0"
#EXT-X-KEY:METHOD=SAMPLE-AES,URI="skd://12345",KEYFORMAT="com.apple.streamingkeydelivery",KEYFORMATVERSIONS="1"
#EXT-X-KEY:METHOD=SAMPLE-AES,URI="data:text/plain;base64,AAAAPnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAAB4iFnVuYnJhbmRlZF90ZXN0X3Bzc2hfMDE=",KEYFORMAT="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed",KEYFORMATVERSIONS="1"
#EXT-X-BYTERANGE:328840@1521
P1561774686_AAC-.mp4
"#;
    match parse_m3u8("https://example.apple.com/aac/prog.m3u8", media).unwrap() {
        HlsPlaylist::Media {
            init_byterange,
            segments,
            keys,
            is_encrypted,
            ..
        } => {
            assert!(is_encrypted);
            assert_eq!(init_byterange, Some((1521, Some(0))));
            assert_eq!(segments[0].byterange, Some((328840, Some(1521))));
            assert_eq!(keys.len(), 2);
            assert_eq!(
                keys[1].keyformat.as_deref(),
                Some("urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed")
            );
        }
        _ => panic!("expected Media"),
    }
}

fn mp4_box(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + payload.len());
    b.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
    b.extend_from_slice(fourcc);
    b.extend_from_slice(payload);
    b
}

#[test]
fn decrypts_cbcs_fmp4_segment_in_memory() {
    use aes::Aes128;
    use aes::cipher::{BlockEncryptMut, KeyIvInit};
    use amuseic_playback::cenc::decrypt_fmp4_stream;
    use std::collections::HashMap;

    let kid: [u8; 16] = [0x11; 16];
    let key: [u8; 16] = [0x22; 16];
    let iv: [u8; 16] = [0x33; 16];

    let plaintext: Vec<u8> = (0u8..48).collect();
    let mut cipher_sample = plaintext.clone();
    let mut enc = cbc::Encryptor::<Aes128>::new(&key.into(), &iv.into());
    let blk0 = aes::cipher::generic_array::GenericArray::from_mut_slice(&mut cipher_sample[0..16]);
    enc.encrypt_block_mut(blk0);

    let mut tenc_payload = Vec::new();
    tenc_payload.extend_from_slice(&[1, 0, 0, 0]);
    tenc_payload.push(0);
    tenc_payload.push((1 << 4) | 9);
    tenc_payload.push(1);
    tenc_payload.push(0);
    tenc_payload.extend_from_slice(&kid);
    tenc_payload.push(16);
    tenc_payload.extend_from_slice(&iv);

    let mut schm_payload = vec![0, 0, 0, 0];
    schm_payload.extend_from_slice(b"cbcs");
    schm_payload.extend_from_slice(&1u32.to_be_bytes());
    let sinf = mp4_box(
        b"sinf",
        &[
            mp4_box(b"frma", b"mp4a"),
            mp4_box(b"schm", &schm_payload),
            mp4_box(b"schi", &mp4_box(b"tenc", &tenc_payload)),
        ]
        .concat(),
    );

    let mut enca_payload = vec![0u8; 28];
    enca_payload.extend_from_slice(&sinf);
    let mut stsd_payload = vec![0u8; 4];
    stsd_payload.extend_from_slice(&1u32.to_be_bytes());
    stsd_payload.extend_from_slice(&mp4_box(b"enca", &enca_payload));
    let moov = mp4_box(
        b"moov",
        &mp4_box(
            b"trak",
            &mp4_box(
                b"mdia",
                &mp4_box(b"minf", &mp4_box(b"stbl", &mp4_box(b"stsd", &stsd_payload))),
            ),
        ),
    );
    let init = [mp4_box(b"ftyp", b"isom\0\0\0\0"), moov].concat();

    let mut trun_payload = Vec::new();
    trun_payload.extend_from_slice(&[0, 0, 0x02, 0x00]);
    trun_payload.extend_from_slice(&1u32.to_be_bytes());
    trun_payload.extend_from_slice(&(cipher_sample.len() as u32).to_be_bytes());
    let traf = mp4_box(b"traf", &mp4_box(b"trun", &trun_payload));
    let moof = mp4_box(b"moof", &traf);
    let mdat = mp4_box(b"mdat", &cipher_sample);
    let seg = [moof, mdat].concat();

    let mut keys = HashMap::new();
    keys.insert(kid, key);
    let out = decrypt_fmp4_stream(&init, &[seg], &keys).expect("decrypt cbcs fMP4");
    assert!(out.windows(4).any(|w| w == b"mp4a"));
    assert!(!out.windows(4).any(|w| w == b"enca"));
    assert!(out.windows(48).any(|w| w == plaintext.as_slice()));

    let combined = [
        init.clone(),
        [mp4_box(b"moof", &traf), mp4_box(b"mdat", &cipher_sample)].concat(),
    ]
    .concat();
    let out_combined = amuseic_playback::cenc::decrypt_fragment_buffer(&combined, None, &keys)
        .expect("decrypt combined fMP4");
    assert!(!out_combined.windows(4).any(|w| w == b"enca"));
    assert!(out_combined.windows(48).any(|w| w == plaintext.as_slice()));

    let built_pssh = amuseic_playback::widevine_cdm::build_pssh_box_from_kid(&kid);
    let parsed_pssh = widevine::Pssh::from_bytes(&built_pssh).expect("synthesized KID PSSH parses");
    assert_eq!(parsed_pssh.key_ids, vec![kid]);
}

#[test]
fn skips_apple_auth_headers_on_presigned_blobstore_urls() {
    use amuseic_playback::hls::should_send_apple_auth;
    assert!(!should_send_apple_auth(
        "https://store-035.blobstore.apple.com/sq-mq-us-035-000001/audio?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Signature=abc"
    ));
    assert!(!should_send_apple_auth(
        "https://example.cdn.com/asset?X-Amz-Signature=deadbeef"
    ));
    assert!(!should_send_apple_auth(
        "https://aod.itunes.apple.com/itunes-assets/HLSMusic211/playlist.m3u8"
    ));
    assert!(should_send_apple_auth(
        "https://play.itunes.apple.com/WebObjects/MZPlay.woa/hls/playlist.m3u8"
    ));
    assert!(should_send_apple_auth(
        "https://amp-api.music.apple.com/v1/catalog/us/songs/1"
    ));
}

#[test]
fn parses_music_video_master_audio_video_and_subtitles() {
    use amuseic_playback::hls::{parse_master_media_tracks, parse_webvtt};

    let master = r#"#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="aud-aac",NAME="AAC",DEFAULT=YES,URI="audio/prog.m3u8"
#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID="subs",NAME="English",LANGUAGE="en",DEFAULT=YES,URI="subs/en.m3u8"
#EXT-X-STREAM-INF:BANDWIDTH=4500000,RESOLUTION=1920x1080,CODECS="avc1.640028,mp4a.40.2",AUDIO="aud-aac",SUBTITLES="subs"
video/1080p.m3u8
"#;
    let (renditions, videos) = parse_master_media_tracks(
        "https://play.itunes.apple.com/WebObjects/MZPlay.woa/hls/playlist.m3u8",
        master,
    );
    assert_eq!(renditions.len(), 2);
    assert_eq!(renditions[0].media_type, "AUDIO");
    assert_eq!(
        renditions[0].uri,
        "https://play.itunes.apple.com/WebObjects/MZPlay.woa/hls/audio/prog.m3u8"
    );
    assert_eq!(renditions[1].media_type, "SUBTITLES");
    assert_eq!(renditions[1].language, "en");
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].height, 1080);
    assert_eq!(videos[0].audio_group, "aud-aac");

    let vtt = "WEBVTT\n\n00:01.200 --> 00:04.500\n<i>Percik kecil</i> di matamu\n\n01:05.000 --> 01:08.250\nDua baris\n";
    let cues = parse_webvtt(vtt);
    assert_eq!(cues.len(), 2);
    assert_eq!(cues[0].start_ms, 1200);
    assert_eq!(cues[0].end_ms, 4500);
    assert_eq!(cues[0].text, "Percik kecil di matamu");
    assert_eq!(cues[1].start_ms, 65000);
    assert_eq!(cues[1].text, "Dua baris");
}

#[test]
fn parses_enhanced_hls_master_and_selects_by_audio_quality() {
    use amuseic_playback::AudioQuality;
    use amuseic_playback::hls::{HlsPlaylist, parse_m3u8, select_hls_variant};

    let master = r#"#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="audio-stereo-256-binaural",AUTOSELECT=YES,CHANNELS="2/-/BINAURAL",NAME="songEnhanced"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="audio-stereo-256",AUTOSELECT=YES,CHANNELS="2",NAME="songEnhanced"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="audio-alac-stereo-48000-24",AUTOSELECT=YES,CHANNELS="2",NAME="songEnhanced",SAMPLE-RATE=48000,BIT-DEPTH=24
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="audio-alac-stereo-192000-24",AUTOSELECT=YES,CHANNELS="2",NAME="songEnhanced",SAMPLE-RATE=192000,BIT-DEPTH=24
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="audio-atmos-2768",AUTOSELECT=YES,CHANNELS="16/JOC",NAME="songEnhanced"
#EXT-X-STREAM-INF:BANDWIDTH=265000,CODECS="mp4a.40.2",AUDIO="audio-stereo-256-binaural"
aac_binaural.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=260000,CODECS="mp4a.40.2",AUDIO="audio-stereo-256"
aac.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=1679857,CODECS="alac",AUDIO="audio-alac-stereo-48000-24"
alac_48_24.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=5421282,CODECS="alac",AUDIO="audio-alac-stereo-192000-24"
alac_192_24.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=771078,CODECS="ec-3",AUDIO="audio-atmos-2768"
atmos_768.m3u8
"#;

    let HlsPlaylist::Master { variants, .. } =
        parse_m3u8("https://cdn.example.com/master.m3u8", master).expect("parse master")
    else {
        panic!("expected master");
    };
    assert_eq!(variants.len(), 5);
    assert_eq!(variants[3].sample_rate, Some(192_000));
    assert_eq!(variants[3].bit_depth, Some(24));
    assert_eq!(variants[4].audio_format, AudioFormat::Atmos);

    assert_eq!(
        select_hls_variant(&variants, AudioQuality::Aac)
            .unwrap()
            .audio_group
            .as_deref(),
        Some("audio-stereo-256")
    );
    assert_eq!(
        select_hls_variant(&variants, AudioQuality::Lossless)
            .unwrap()
            .audio_group
            .as_deref(),
        Some("audio-alac-stereo-48000-24")
    );
    assert_eq!(
        select_hls_variant(&variants, AudioQuality::HiResLossless)
            .unwrap()
            .audio_group
            .as_deref(),
        Some("audio-alac-stereo-192000-24")
    );
    assert_eq!(
        select_hls_variant(&variants, AudioQuality::DolbyAtmos)
            .unwrap()
            .audio_group
            .as_deref(),
        Some("audio-atmos-2768")
    );
    assert_eq!(
        select_hls_variant(&variants, AudioQuality::Auto)
            .unwrap()
            .audio_group
            .as_deref(),
        Some("audio-alac-stereo-48000-24")
    );
}

#[test]
fn validates_alac_config_box_parsing() {
    use amuseic_playback::alac::AlacConfig;

    let mut payload = vec![0u8; 28];
    payload[4..8].copy_from_slice(&4096u32.to_be_bytes());
    payload[9] = 24;
    payload[10] = 40;
    payload[11] = 10;
    payload[12] = 14;
    payload[13] = 2;
    payload[24..28].copy_from_slice(&96_000u32.to_be_bytes());

    let cfg = AlacConfig::from_alac_box_payload(&payload).expect("valid alac config");
    assert_eq!(cfg.frame_length, 4096);
    assert_eq!(cfg.bit_depth, 24);
    assert_eq!(cfg.channels, 2);
    assert_eq!(cfg.sample_rate, 96_000);
}

#[test]
fn decodes_ffmpeg_alac_lossless_and_eac3_fmp4_streams() {
    if std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_err()
    {
        return;
    }
    let tmp = std::env::temp_dir().join("amuseic_codec_verify");
    let _ = std::fs::create_dir_all(&tmp);

    let alac_path = tmp.join("test_alac_96k.mp4");
    let st = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=96000:duration=0.4",
            "-ac",
            "2",
            "-c:a",
            "alac",
            "-sample_fmt",
            "s32p",
            "-movflags",
            "+frag_keyframe+empty_moov+default_base_moof",
        ])
        .arg(&alac_path)
        .status()
        .expect("run ffmpeg alac");
    assert!(st.success(), "ffmpeg alac failed");
    let alac_bytes = std::fs::read(&alac_path).unwrap();
    let alac_summary = decode_audio_bytes(&alac_bytes).expect("decode ALAC fMP4");
    assert_eq!(alac_summary.format, AudioFormat::Alac);
    assert_eq!(alac_summary.sample_rate, 96_000);
    assert!(alac_summary.decoded_frames > 10_000);

    let alac_cfg = amuseic_playback::alac::extract_alac_config_from_init(&alac_bytes)
        .expect("extract alac config from moov");
    assert_eq!(alac_cfg.sample_rate, 96_000);
    assert_eq!(alac_cfg.channels, 2);

    let eac3_path = tmp.join("test_eac3_51.mp4");
    let st = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=0.4",
            "-ac",
            "6",
            "-c:a",
            "eac3",
            "-b:a",
            "448k",
            "-movflags",
            "+frag_keyframe+delay_moov+default_base_moof",
        ])
        .arg(&eac3_path)
        .status()
        .expect("run ffmpeg eac3");
    assert!(st.success(), "ffmpeg eac3 failed");
    let eac3_bytes = std::fs::read(&eac3_path).unwrap();
    let eac3_summary = decode_audio_bytes(&eac3_bytes).expect("decode E-AC-3 fMP4");
    assert_eq!(eac3_summary.format, AudioFormat::Ec3);
    assert_eq!(eac3_summary.sample_rate, 48_000);
    assert_eq!(eac3_summary.channels, 2);
    assert!(eac3_summary.decoded_frames > 10_000);

    let eac3_samples = amuseic_playback::eac3::extract_fmp4_audio_samples(&eac3_bytes).unwrap();
    let mut eac3_dec = amuseic_playback::eac3::Eac3Decoder::new();
    let mut pcm_left = Vec::new();
    for s in &eac3_samples {
        let f = eac3_dec.decode_sample(s).unwrap();
        for ch in f.samples.as_chunks::<2>().0 {
            pcm_left.push(ch[0]);
        }
    }
    let active = &pcm_left[2048.min(pcm_left.len())..];
    let rms = (active.iter().map(|x| x * x).sum::<f32>() / active.len() as f32).sqrt();
    assert!(rms > 0.01, "expected real audio energy, got rms={rms}");
    let first_nz = active.iter().position(|x| x.abs() > 0.01).unwrap_or(0);
    let last_nz = active
        .iter()
        .rposition(|x| x.abs() > 0.01)
        .unwrap_or(active.len().saturating_sub(1));
    let span = &active[first_nz..=last_nz];
    let zc = span
        .windows(2)
        .filter(|w| w[0] <= -0.005 && w[1] > -0.005)
        .count();
    let est_hz = (zc as f32) * 48_000.0 / (span.len().max(1) as f32);
    let non_zero: Vec<f32> = active
        .iter()
        .copied()
        .filter(|x| x.abs() > 0.01)
        .take(16)
        .collect();
    assert!(
        (est_hz - 440.0).abs() < 35.0,
        "expected ~440Hz tone from Dolby E-AC-3 decoder, got {est_hz}Hz (rms={rms}, non_zero[..16]={non_zero:?})"
    );

    let ac3_path = tmp.join("test_ac3_stereo.mp4");
    let st = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=523:sample_rate=48000:duration=0.4",
            "-ac",
            "2",
            "-c:a",
            "ac3",
            "-b:a",
            "192k",
            "-movflags",
            "+frag_keyframe+delay_moov+default_base_moof",
        ])
        .arg(&ac3_path)
        .status()
        .expect("run ffmpeg ac3");
    assert!(st.success(), "ffmpeg ac3 failed");

    let mut sw_eac3_dec = amuseic_playback::eac3::Eac3Decoder::new();
    let mut sw_eac3_pcm = Vec::new();
    for s in &eac3_samples {
        let f = sw_eac3_dec.decode_sample_software(s).unwrap();
        for ch in f.samples.as_chunks::<2>().0 {
            sw_eac3_pcm.push(ch[0]);
        }
    }
    let sw_eac3_rms =
        (sw_eac3_pcm.iter().map(|x| x * x).sum::<f32>() / sw_eac3_pcm.len().max(1) as f32).sqrt();
    assert!(
        sw_eac3_rms > 0.01,
        "expected real audio energy from pure-Rust E-AC-3 path, got rms={sw_eac3_rms}"
    );

    let ac3_bytes = std::fs::read(&ac3_path).unwrap();
    let ac3_samples = amuseic_playback::eac3::extract_fmp4_audio_samples(&ac3_bytes).unwrap();
    let mut sw_dec = amuseic_playback::eac3::Eac3Decoder::new();
    let mut sw_pcm = Vec::new();
    for s in &ac3_samples {
        let f = sw_dec.decode_sample_software(s).unwrap();
        for ch in f.samples.as_chunks::<2>().0 {
            sw_pcm.push(ch[0]);
        }
    }
    let sw_rms = (sw_pcm.iter().map(|x| x * x).sum::<f32>() / sw_pcm.len().max(1) as f32).sqrt();
    assert!(
        sw_rms > 0.01,
        "expected real audio energy from pure-Rust AC-3 path, got rms={sw_rms}"
    );

    unsafe { std::env::set_var("AMUSEIC_HEADLESS_AUDIO", "1") };
    unsafe { std::env::set_var("AMUSEIC_NO_KEYCHAIN", "1") };
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let backend = NativeHlsBackend::new(reqwest::Client::new());
        backend
            .load(LoadSource {
                url: format!("file://{}", ac3_path.display()),
                metadata: MediaMetadata {
                    title: "AC3 Test".into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .await
            .expect("load ac3 fMP4");
        assert_eq!(backend.state(), BackendState::Ready);
        assert_eq!(backend.current_format(), AudioFormat::Ec3);
        backend.play().await.expect("play");
        assert_eq!(backend.state(), BackendState::Playing);
        backend.stop().await.expect("stop");
    });

    let _ = std::fs::remove_dir_all(&tmp);
}

// The mp4a sample entry stores its rate as 16.16 fixed point, so 96 kHz cannot fit.
// Encoders write 0 or a wrong value there; the true rate lives in the AAC config.
#[test]
fn probes_96k_aac_duration_from_codec_rate_not_sample_entry() {
    if std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_err()
    {
        return;
    }
    let tmp = std::env::temp_dir().join("amuseic_aac96_verify");
    let _ = std::fs::create_dir_all(&tmp);
    let path = tmp.join("aac_96k.m4a");
    let st = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=96000:duration=1",
            "-c:a",
            "aac",
        ])
        .arg(&path)
        .status()
        .expect("run ffmpeg aac");
    assert!(st.success(), "ffmpeg aac failed");
    let bytes = std::fs::read(&path).unwrap();
    let mp4a = bytes
        .windows(4)
        .position(|w| w == b"mp4a")
        .expect("mp4a sample entry");
    let rate_field = mp4a + 4 + 24;

    for entry_rate in [None, Some(0u32)] {
        let mut file = bytes.clone();
        if let Some(rate) = entry_rate {
            file[rate_field..rate_field + 4].copy_from_slice(&(rate << 16).to_be_bytes());
        }
        let summary = decode_audio_bytes(&file).expect("decode 96 kHz AAC");
        assert_eq!(summary.sample_rate, 96_000, "entry rate {entry_rate:?}");
        assert!(
            summary.duration_ms.abs_diff(1_000) < 50,
            "entry rate {entry_rate:?}: duration_ms={}",
            summary.duration_ms
        );
    }
}

#[test]
fn unencrypts_multi_entry_stsd_for_symphonia_compatibility() {
    use amuseic_playback::cenc::parse_and_unencrypt_init;

    fn mk_box(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + payload.len());
        out.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
        out.extend_from_slice(fourcc);
        out.extend_from_slice(payload);
        out
    }

    let frma = mk_box(b"frma", b"mp4a");
    let sinf = mk_box(b"sinf", &frma);
    let mut enca_payload = vec![0u8; 28];
    enca_payload.extend_from_slice(&sinf);
    let enca = mk_box(b"enca", &enca_payload);
    let mp4a = mk_box(b"mp4a", &[0u8; 28]);

    let mut stsd_payload = vec![0u8; 4];
    stsd_payload.extend_from_slice(&2u32.to_be_bytes());
    stsd_payload.extend_from_slice(&enca);
    stsd_payload.extend_from_slice(&mp4a);
    let stsd = mk_box(b"stsd", &stsd_payload);
    let stbl = mk_box(b"stbl", &stsd);
    let minf = mk_box(b"minf", &stbl);
    let mdia = mk_box(b"mdia", &minf);
    let trak = mk_box(b"trak", &mdia);
    let moov = mk_box(b"moov", &trak);

    let (unenc, _) = parse_and_unencrypt_init(&moov).expect("unencrypt multi-entry stsd");
    let stsd_pos = unenc
        .windows(4)
        .position(|w| w == b"stsd")
        .expect("stsd box");
    let entry_count = u32::from_be_bytes([
        unenc[stsd_pos + 8],
        unenc[stsd_pos + 9],
        unenc[stsd_pos + 10],
        unenc[stsd_pos + 11],
    ]);
    assert_eq!(entry_count, 1);
}

#[test]
fn decrypts_cbcs_fmp4_segment_with_temari_template() {
    use amuseic_playback::cenc::decrypt_fragment_buffer_with_temari;
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD as B64;
    use std::collections::HashMap;
    use std::sync::Arc;
    use temari::template::template_from_json;

    let ctx = B64.encode(vec![0x1Au8; 0x8000]);
    let state = B64.encode(vec![0x2Bu8; 0x2000]);
    let json = format!(
        r#"{{"ctx":"{ctx}","state":"{state}","rcx":"0x11","rax":"0x22","rdx":"0x33","r9":"0x44","rbp":"0x55"}}"#
    );
    let tmpl = Arc::new(template_from_json(&json).expect("valid temari template"));

    let kid: [u8; 16] = [0x42; 16];
    let sample0: Vec<u8> = (0u8..40).collect(); // 2 full 16-byte blocks + 8-byte tail
    let sample1: Vec<u8> = (40u8..72).collect(); // 2 full 16-byte blocks

    let expected0 = temari::rounds::decrypt(&tmpl, &sample0);
    let expected1 = temari::rounds::decrypt(&tmpl, &sample1);

    let mut tenc_payload = Vec::new();
    tenc_payload.extend_from_slice(&[1, 0, 0, 0]);
    tenc_payload.push(0);
    tenc_payload.push(0); // crypt=0, skip=0 (full-sample CBCS)
    tenc_payload.push(1); // is_protected
    tenc_payload.push(0); // per_sample_iv_size = 0 (constant IV)
    tenc_payload.extend_from_slice(&kid);
    tenc_payload.push(16);
    tenc_payload.extend_from_slice(&[0u8; 16]);

    let tenc = mp4_box(b"tenc", &tenc_payload);
    let schi = mp4_box(b"schi", &tenc);
    let mut schm_payload = vec![0u8; 4];
    schm_payload.extend_from_slice(b"cbcs");
    schm_payload.extend_from_slice(&0x00010000u32.to_be_bytes());
    let schm = mp4_box(b"schm", &schm_payload);
    let frma = mp4_box(b"frma", b"mp4a");
    let mut sinf_payload = Vec::new();
    sinf_payload.extend_from_slice(&frma);
    sinf_payload.extend_from_slice(&schm);
    sinf_payload.extend_from_slice(&schi);
    let sinf = mp4_box(b"sinf", &sinf_payload);
    let mut enca_payload = vec![0u8; 28];
    enca_payload.extend_from_slice(&sinf);
    let enca = mp4_box(b"enca", &enca_payload);
    let mut stsd_payload = vec![0u8; 4];
    stsd_payload.extend_from_slice(&1u32.to_be_bytes());
    stsd_payload.extend_from_slice(&enca);
    let stsd = mp4_box(b"stsd", &stsd_payload);
    let stbl = mp4_box(b"stbl", &stsd);
    let minf = mp4_box(b"minf", &stbl);
    let mdia = mp4_box(b"mdia", &minf);
    let trak = mp4_box(b"trak", &mdia);
    let moov = mp4_box(b"moov", &trak);

    let mut trun_payload = Vec::new();
    trun_payload.extend_from_slice(&[0, 0, 0x02, 0x00]); // sample_size_present
    trun_payload.extend_from_slice(&2u32.to_be_bytes()); // 2 samples
    trun_payload.extend_from_slice(&(sample0.len() as u32).to_be_bytes());
    trun_payload.extend_from_slice(&(sample1.len() as u32).to_be_bytes());
    let trun = mp4_box(b"trun", &trun_payload);
    let traf = mp4_box(b"traf", &trun);
    let moof = mp4_box(b"moof", &traf);

    let mut mdat_payload = Vec::new();
    mdat_payload.extend_from_slice(&sample0);
    mdat_payload.extend_from_slice(&sample1);
    let mdat = mp4_box(b"mdat", &mdat_payload);

    let mut fragment = Vec::new();
    fragment.extend_from_slice(&moov);
    fragment.extend_from_slice(&moof);
    fragment.extend_from_slice(&mdat);

    let mut fp_templates = HashMap::new();
    fp_templates.insert(kid, tmpl);

    let decrypted =
        decrypt_fragment_buffer_with_temari(&fragment, None, &HashMap::new(), &fp_templates)
            .expect("decrypt with temari");
    let mdat_pos = decrypted
        .windows(4)
        .position(|w| w == b"mdat")
        .expect("mdat")
        - 4;
    let out_payload = &decrypted[mdat_pos + 8..];
    assert_eq!(&out_payload[..sample0.len()], &expected0[..]);
    assert_eq!(&out_payload[sample0.len()..], &expected1[..]);
    // Non-16-aligned tail must pass through unchanged.
    assert_eq!(&out_payload[32..40], &sample0[32..40]);
}

struct FixtureServer {
    url: String,
    hits: Arc<AtomicUsize>,
}

async fn spawn_fixture_server(
    content_type: &'static str,
    body: Vec<u8>,
    content_length: bool,
    keep_open: bool,
) -> FixtureServer {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fixture server");
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&hits);
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let body = body.clone();
            let counter = Arc::clone(&counter);
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut chunk = [0u8; 1024];
                loop {
                    match sock.read(&mut chunk).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => {
                            request.extend_from_slice(&chunk[..n]);
                            if request.windows(4).any(|w| w == b"\r\n\r\n") {
                                break;
                            }
                        }
                    }
                }
                if request.starts_with(b"GET ") {
                    counter.fetch_add(1, Ordering::SeqCst);
                }
                let mut head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nConnection: close\r\n"
                );
                if content_length {
                    head.push_str(&format!("Content-Length: {}\r\n", body.len()));
                }
                head.push_str("\r\n");
                if sock.write_all(head.as_bytes()).await.is_err() {
                    return;
                }
                if !body.is_empty() && sock.write_all(&body).await.is_err() {
                    return;
                }
                if keep_open {
                    std::future::pending::<()>().await;
                }
                let _ = sock.shutdown().await;
            });
        }
    });
    FixtureServer {
        url: format!("http://{addr}/audio.wav"),
        hits,
    }
}

fn fixture_source(url: &str) -> LoadSource {
    LoadSource {
        url: url.to_owned(),
        metadata: MediaMetadata {
            title: "Tone".into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[tokio::test]
async fn progressive_http_wav_consumes_probe_response() {
    let wav = make_pcm_wav_bytes(44_100, 0.5);
    let server = spawn_fixture_server("audio/wav", wav.clone(), true, false).await;

    let prepared = amuseic_playback::hls::prepare_audio_stream_with_cdm(
        &reqwest::Client::new(),
        &fixture_source(&server.url),
        &amuseic_playback::WidevineCdmManager::new(),
    )
    .await
    .expect("prepare progressive WAV over HTTP");

    match prepared {
        amuseic_playback::hls::PreparedAudioStream::Progressive { bytes, .. } => {
            assert_eq!(bytes, wav)
        }
        other => panic!("expected progressive stream, got {other:?}"),
    }
    assert_eq!(
        server.hits.load(Ordering::SeqCst),
        1,
        "finite HTTP response should be consumed, not fetched twice"
    );
}

#[tokio::test]
async fn live_icy_probe_returns_without_reading_unfinished_body() {
    let server = spawn_fixture_server("audio/mpeg", vec![0xFF; 64], false, true).await;

    let prepared = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        amuseic_playback::hls::prepare_audio_stream_with_cdm(
            &reqwest::Client::new(),
            &fixture_source(&server.url),
            &amuseic_playback::WidevineCdmManager::new(),
        ),
    )
    .await
    .expect("ICY probe must not wait for the infinite body")
    .expect("prepare live ICY stream");

    match prepared {
        amuseic_playback::hls::PreparedAudioStream::LiveIcy { content_type, .. } => {
            assert_eq!(content_type, "audio/mpeg");
        }
        other => panic!("expected LiveIcy, got {other:?}"),
    }
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);
}
