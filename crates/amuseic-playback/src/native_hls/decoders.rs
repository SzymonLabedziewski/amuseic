use super::probe::{audio_decoder_options, codec_to_audio_format, source_sample_rate};
use super::ring::RING_REFILL_MS;
use super::segmented::{ActiveDecodeSource, SegmentedStreamState};
use super::shared::SharedAudio;
use crate::eac3::{Eac3Decoder, extract_fmp4_audio_samples};
use crate::resampler::StereoResampler;
use crate::sing::DEMUCS_SAMPLE_RATE;
use crate::traits::{AudioFormat, BackendState, PlaybackEvent};
use reqwest::Client;
use std::io::Cursor;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::well_known::{CODEC_ID_AAC, CODEC_ID_ALAC};
use symphonia::core::codecs::audio::{
    AudioCodecId, AudioCodecParameters, AudioDecoder, CODEC_ID_NULL_AUDIO,
};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::packet::Packet;
use symphonia::core::units::{Time, Timestamp};

fn push_to_sing_pipe(stereo_44100: &[f32], shared: &SharedAudio) {
    if stereo_44100.is_empty() {
        return;
    }
    let cur_epoch = shared.sing_epoch.load(Ordering::SeqCst);
    if let Ok(mut pipe) = shared.sing_pipe.lock() {
        if pipe.epoch != cur_epoch {
            pipe.epoch = cur_epoch;
            pipe.pcm_44100.clear();
            pipe.eof = false;
        }
        pipe.pcm_44100.extend(stereo_44100.iter().copied());
    }
    shared.sing_pipe_cv.notify_one();
}

fn push_interleaved_to_target(
    raw: &[f32],
    ch: usize,
    rate: u32,
    out_rate: u32,
    resampler: &mut StereoResampler,
    stereo_out: &mut Vec<f32>,
    next_gen: u64,
    shared: &SharedAudio,
) {
    let promoted = shared.promoted_next_gen.load(Ordering::Acquire) == next_gen;
    let target_rate = if promoted && shared.sing.is_enabled() {
        DEMUCS_SAMPLE_RATE
    } else {
        out_rate
    };
    resampler.process_interleaved(raw, ch, rate, target_rate, stereo_out);
    if stereo_out.is_empty() {
        return;
    }
    if promoted {
        if shared.sing.is_enabled() {
            push_to_sing_pipe(stereo_out, shared);
        } else {
            shared.push_stereo_blocking(stereo_out, false);
        }
    } else {
        shared.push_stereo_blocking(stereo_out, true);
    }
}

fn flush_target_resampler(
    resampler: &mut StereoResampler,
    stereo_out: &mut Vec<f32>,
    next_gen: u64,
    shared: &SharedAudio,
) {
    resampler.flush(stereo_out);
    if stereo_out.is_empty() {
        return;
    }
    if shared.promoted_next_gen.load(Ordering::Acquire) == next_gen {
        if shared.sing.is_enabled() {
            push_to_sing_pipe(stereo_out, shared);
        } else {
            shared.push_stereo_blocking(stereo_out, false);
        }
    } else {
        shared.push_stereo_blocking(stereo_out, true);
    }
}

pub(super) fn run_next_track_decoder(
    shared: Arc<SharedAudio>,
    source: ActiveDecodeSource,
    active_gen: u64,
    next_gen: u64,
    out_rate: u32,
    rt_handle: tokio::runtime::Handle,
) {
    let is_promoted = || shared.promoted_next_gen.load(Ordering::Acquire) == next_gen;
    let still_valid = || {
        !shared.shutdown.load(Ordering::Relaxed)
            && shared.generation.load(Ordering::SeqCst) == active_gen
            && (shared.next_gen.load(Ordering::SeqCst) == next_gen || is_promoted())
    };
    let set_eof = |resampler: &mut StereoResampler, stereo_scratch: &mut Vec<f32>| {
        flush_target_resampler(resampler, stereo_scratch, next_gen, &shared);
        if is_promoted() {
            shared.signal_decode_eof();
        } else {
            shared.next_decode_eof.store(true, Ordering::SeqCst);
        }
    };
    let max_staged_frames = (out_rate as usize) * 14;
    let staged_full = || {
        let buffered = if is_promoted() {
            shared.ring_frames.load(Ordering::Acquire)
        } else {
            shared.next_ring_frames.load(Ordering::Acquire)
        };
        buffered >= max_staged_frames
    };

    match source {
        ActiveDecodeSource::Progressive(bytes) => {
            let cursor = Cursor::new(ArcBytes(bytes));
            let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
            let Ok(mut format) = symphonia::default::get_probe().probe(
                &Hint::new(),
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            ) else {
                return;
            };
            let Some(track) = format.default_track(TrackType::Audio) else {
                return;
            };
            let track_id = track.id;
            let Some(params) = track.codec_params.as_ref().and_then(|p| p.audio()).cloned() else {
                return;
            };
            let src_rate = params.sample_rate.unwrap_or(44_100).max(1);
            let Ok(mut decoder) = symphonia::default::get_codecs()
                .make_audio_decoder(&params, &audio_decoder_options())
            else {
                return;
            };
            let mut resampler = StereoResampler::new();
            let mut sample_buf: Vec<f32> = Vec::new();
            let mut stereo_scratch = Vec::new();
            while still_valid() {
                if staged_full() {
                    shared.ring_space.park_while(
                        || staged_full() && still_valid(),
                        || Duration::from_millis(RING_REFILL_MS),
                    );
                    continue;
                }
                match format.next_packet() {
                    Ok(Some(pkt)) => {
                        if pkt.track_id != track_id {
                            continue;
                        }
                        if let Ok(decoded) = decoder.decode(&pkt) {
                            let spec = decoded.spec();
                            let ch = spec.channels().count();
                            let rate = spec.rate().max(src_rate);
                            decoded.copy_to_vec_interleaved(&mut sample_buf);
                            push_interleaved_to_target(
                                &sample_buf,
                                ch,
                                rate,
                                out_rate,
                                &mut resampler,
                                &mut stereo_scratch,
                                next_gen,
                                &shared,
                            );
                        }
                    }
                    Ok(None) => break,
                    Err(SymphoniaError::IoError(ref e))
                        if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                    {
                        break;
                    }
                    Err(SymphoniaError::ResetRequired) => {
                        decoder.reset();
                    }
                    Err(_) => break,
                }
            }
            if still_valid() {
                set_eof(&mut resampler, &mut stereo_scratch);
            }
        }
        ActiveDecodeSource::LiveIcy { .. } => (),
        ActiveDecodeSource::Segmented(stream) => {
            let mut resampler = StereoResampler::new();
            let mut sample_buf: Vec<f32> = Vec::new();
            let mut stereo_scratch = Vec::new();
            let mut persistent_decoder: Option<(AudioCodecId, u32, Box<dyn AudioDecoder>)> = None;
            let mut use_fallback = false;
            let mut seg_idx = 0usize;
            let mut track_pos_us = 0u64;
            loop {
                if !still_valid() {
                    return;
                }
                let seg_count = stream.active_segment_count(use_fallback);
                if seg_idx >= seg_count {
                    break;
                }
                loop {
                    if !still_valid() {
                        return;
                    }
                    if !staged_full() {
                        break;
                    }
                    shared.ring_space.park_while(
                        || staged_full() && still_valid(),
                        || Duration::from_millis(RING_REFILL_MS),
                    );
                }
                let Ok(fetched) = rt_handle.block_on(stream.get_segment_with_fallback(
                    use_fallback,
                    seg_idx,
                    0,
                    Some(track_pos_us),
                )) else {
                    break;
                };
                use_fallback = fetched.use_fallback;
                let cur_seg_idx = fetched.seg_idx;
                seg_idx = cur_seg_idx + 1;
                let active_init = fetched.init_plain;
                let seg_bytes = fetched.seg_bytes;
                let mut combined = Vec::with_capacity(active_init.len() + seg_bytes.len());
                combined.extend_from_slice(&active_init);
                combined.extend_from_slice(&seg_bytes);
                let cursor = Cursor::new(combined);
                let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
                let Ok(mut format) = symphonia::default::get_probe().probe(
                    &Hint::new(),
                    mss,
                    FormatOptions::default(),
                    MetadataOptions::default(),
                ) else {
                    continue;
                };
                let Some(track) = format.default_track(TrackType::Audio) else {
                    continue;
                };
                let track_id = track.id;
                let Some(mut params) = track.codec_params.as_ref().and_then(|p| p.audio()).cloned()
                else {
                    continue;
                };
                if params.codec == CODEC_ID_ALAC
                    && let Some(cfg) = crate::alac::extract_alac_config_from_init(&active_init)
                {
                    params.sample_rate = Some(cfg.sample_rate);
                }
                if is_promoted() {
                    let detected = codec_to_audio_format(params.codec);
                    if let Ok(mut f) = shared.current_format.lock()
                        && *f != detected
                    {
                        *f = detected;
                        let _ = shared.events.send(PlaybackEvent::FormatDetected(*f));
                    }
                }
                let src_rate = params.sample_rate.unwrap_or(44_100).max(1);
                let mut skip_src_frames = fetched.exact_skip_src_frames.unwrap_or_else(|| {
                    if fetched.intra_seek_ms > 0 {
                        (fetched.intra_seek_ms.saturating_mul(u64::from(src_rate))) / 1000
                    } else {
                        0
                    }
                });
                let reuse_ok = persistent_decoder
                    .as_ref()
                    .is_some_and(|(c, sr, _)| *c == params.codec && *sr == src_rate);
                if !reuse_ok {
                    let Ok(mut new_dec) = symphonia::default::get_codecs()
                        .make_audio_decoder(&params, &audio_decoder_options())
                    else {
                        continue;
                    };
                    if use_fallback
                        && cur_seg_idx > 0
                        && params.codec == CODEC_ID_AAC
                        && let Ok(prev_seg) =
                            rt_handle.block_on(stream.get_fallback_segment_by_idx(cur_seg_idx - 1))
                    {
                        prime_decoder_from_prev_segment(&mut new_dec, &active_init, &prev_seg);
                    }
                    persistent_decoder = Some((params.codec, src_rate, new_dec));
                }
                let decoder = &mut persistent_decoder.as_mut().unwrap().2;
                while still_valid() {
                    match format.next_packet() {
                        Ok(Some(pkt)) => {
                            if pkt.track_id != track_id {
                                continue;
                            }
                            if let Ok(decoded) = decoder.decode(&pkt) {
                                let spec = decoded.spec();
                                let ch = spec.channels().count();
                                let rate = spec.rate().max(src_rate);
                                decoded.copy_to_vec_interleaved(&mut sample_buf);
                                let raw = &sample_buf;
                                let target_rate = if shared.sing.is_enabled() {
                                    DEMUCS_SAMPLE_RATE
                                } else {
                                    out_rate
                                };
                                if skip_src_frames > 0 {
                                    let frames = (raw.len() / ch.max(1)) as u64;
                                    if skip_src_frames >= frames {
                                        skip_src_frames -= frames;
                                        continue;
                                    }
                                    let offset = (skip_src_frames as usize) * ch.max(1);
                                    skip_src_frames = 0;
                                    push_interleaved_to_target(
                                        &raw[offset..],
                                        ch,
                                        rate,
                                        out_rate,
                                        &mut resampler,
                                        &mut stereo_scratch,
                                        next_gen,
                                        &shared,
                                    );
                                } else {
                                    push_interleaved_to_target(
                                        raw,
                                        ch,
                                        rate,
                                        out_rate,
                                        &mut resampler,
                                        &mut stereo_scratch,
                                        next_gen,
                                        &shared,
                                    );
                                }
                                let pushed_frames = (stereo_scratch.len() / 2) as u64;
                                track_pos_us = track_pos_us.saturating_add(
                                    (pushed_frames.saturating_mul(1_000_000))
                                        / u64::from(target_rate.max(1)),
                                );
                            }
                        }
                        Ok(None) => break,
                        Err(SymphoniaError::IoError(ref e))
                            if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                        {
                            break;
                        }
                        Err(SymphoniaError::ResetRequired) => {
                            decoder.reset();
                        }
                        Err(_) => break,
                    }
                }
            }
            if still_valid() {
                set_eof(&mut resampler, &mut stereo_scratch);
            }
        }
    }
}

#[derive(Clone)]
struct ArcBytes(Arc<Vec<u8>>);

impl AsRef<[u8]> for ArcBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

fn push_decoded_packet(
    decoded: GenericAudioBufferRef<'_>,
    out_rate: u32,
    resampler: &mut StereoResampler,
    skip_src_frames: &mut u64,
    sample_buf: &mut Vec<f32>,
    stereo_scratch: &mut Vec<f32>,
    shared: &SharedAudio,
) -> bool {
    let spec = decoded.spec();
    let ch = spec.channels().count().max(1);
    let rate = spec.rate().max(1);
    let total_frames = decoded.frames();
    if total_frames == 0 {
        return false;
    }
    decoded.copy_to_vec_interleaved(sample_buf);
    push_interleaved_f32(
        sample_buf,
        ch,
        rate,
        out_rate,
        resampler,
        skip_src_frames,
        stereo_scratch,
        shared,
    )
}

fn push_interleaved_f32(
    raw: &[f32],
    ch: usize,
    rate: u32,
    out_rate: u32,
    resampler: &mut StereoResampler,
    skip_src_frames: &mut u64,
    stereo_out: &mut Vec<f32>,
    shared: &SharedAudio,
) -> bool {
    let ch = ch.max(1);
    let rate = rate.max(1);
    let total_frames = raw.len() / ch;
    if total_frames == 0 {
        return false;
    }

    let start_frame = if *skip_src_frames > 0 {
        let to_skip = (*skip_src_frames).min(total_frames as u64) as usize;
        *skip_src_frames -= to_skip as u64;
        if to_skip >= total_frames {
            return false;
        }
        to_skip
    } else {
        0
    };

    let slice = &raw[start_frame * ch..total_frames * ch];
    let sing_on = shared.sing.is_enabled();
    let target_rate = if sing_on {
        DEMUCS_SAMPLE_RATE
    } else {
        out_rate
    };
    resampler.process_interleaved(slice, ch, rate, target_rate, stereo_out);

    if stereo_out.is_empty() {
        return false;
    }
    if sing_on {
        push_to_sing_pipe(stereo_out, shared);
    } else {
        shared.push_stereo_blocking(stereo_out, false);
    }
    true
}

fn flush_decoder_resampler(
    resampler: &mut StereoResampler,
    stereo_out: &mut Vec<f32>,
    shared: &SharedAudio,
) {
    resampler.flush(stereo_out);
    if stereo_out.is_empty() {
        return;
    }
    if shared.sing.is_enabled() {
        push_to_sing_pipe(stereo_out, shared);
    } else {
        shared.push_stereo_blocking(stereo_out, false);
    }
}

/// Primes a newly created AAC decoder with the preceding segment's packets so
/// its MDCT overlap-add state is warm at the start of the target segment.
fn prime_decoder_from_prev_segment(
    decoder: &mut Box<dyn AudioDecoder>,
    init_plain: &[u8],
    prev_seg: &[u8],
) {
    let mut combined = Vec::with_capacity(init_plain.len() + prev_seg.len());
    combined.extend_from_slice(init_plain);
    combined.extend_from_slice(prev_seg);
    let cursor = Cursor::new(combined);
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let Ok(mut format) = symphonia::default::get_probe().probe(
        &Hint::new(),
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    ) else {
        return;
    };
    let Some(track_id) = format.default_track(TrackType::Audio).map(|t| t.id) else {
        return;
    };
    while let Ok(Some(pkt)) = format.next_packet() {
        if pkt.track_id == track_id {
            let _ = decoder.decode(&pkt);
        }
    }
}

/// Streams AC-3/E-AC-3 access units as IEC 61937 bursts, untouched, for an
/// external decoder (HDMI/S-PDIF receiver). Returns `false` when passthrough
/// could not start, so the caller can fall back to normal decoding.
pub(super) fn run_passthrough_hls_decoder(
    shared: Arc<SharedAudio>,
    stream: Arc<SegmentedStreamState>,
    gen_id: u64,
    out_rate: u32,
    start_ms: u64,
    rt_handle: tokio::runtime::Handle,
) -> bool {
    let (mut seg_idx, mut intra_seek_ms) = stream.segment_index_for_ms(start_ms);
    let mut local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
    let mut pending_cue_ms: Option<u64> = if start_ms > 0 { Some(start_ms) } else { None };
    let mut resampler = StereoResampler::new();
    let mut scratch = Vec::new();
    let mut verified = false;

    loop {
        if !shared.is_primary_gen_active(gen_id) || shared.shutdown.load(Ordering::Relaxed) {
            return true;
        }
        if let Ok(mut seek_opt) = shared.seek_request_ms.lock()
            && let Some(target_ms) = seek_opt.take()
        {
            local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
            let (idx, intra) = stream.segment_index_for_ms(target_ms);
            seg_idx = idx;
            intra_seek_ms = intra;
            pending_cue_ms = Some(target_ms);
            shared.clear_samples();
            shared.decode_eof.store(false, Ordering::Relaxed);
            shared.reset_clock(target_ms);
        }
        if seg_idx >= stream.segment_count() {
            break;
        }
        let seg_bytes = match rt_handle.block_on(stream.get_segment(seg_idx)) {
            Ok(b) => b,
            Err(err) => {
                eprintln!("[amuseic-audio] passthrough segment {seg_idx} fetch failed: {err}");
                shared.seeking.store(false, Ordering::SeqCst);
                shared.decode_eof.store(true, Ordering::Relaxed);
                return true;
            }
        };
        if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
            continue;
        }
        let mut combined = Vec::with_capacity(stream.init_plain.len() + seg_bytes.len());
        combined.extend_from_slice(&stream.init_plain);
        combined.extend_from_slice(&seg_bytes);
        let Ok(samples) = extract_fmp4_audio_samples(&combined) else {
            seg_idx += 1;
            intra_seek_ms = 0;
            continue;
        };

        // One access unit covers 1536 samples at 48 kHz (32 ms).
        let mut skip_units = (intra_seek_ms.saturating_mul(48_000) / 1000) / 1536;
        intra_seek_ms = 0;
        let mut sought_away = false;
        for raw in samples {
            if !shared.is_primary_gen_active(gen_id) {
                return true;
            }
            if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                sought_away = true;
                break;
            }
            if skip_units > 0 {
                skip_units -= 1;
                continue;
            }
            let Some((layout, burst)) = crate::iec61937::pack_burst(&raw) else {
                continue;
            };
            if !verified {
                if layout.pcm_rate != out_rate {
                    eprintln!(
                        "[amuseic-audio] Dolby passthrough needs {} Hz but device runs at {out_rate} Hz; decoding instead",
                        layout.pcm_rate
                    );
                    shared.passthrough_active.store(false, Ordering::SeqCst);
                    return false;
                }
                eprintln!(
                    "[amuseic-audio] Dolby passthrough active ({} Hz IEC 61937)",
                    layout.pcm_rate
                );
                verified = true;
            }
            if !shared.wait_for_decoder_space(out_rate, gen_id, local_seek_seq) {
                return true;
            }
            if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                sought_away = true;
                break;
            }
            let pcm = crate::iec61937::to_f32(&burst);
            let mut no_skip = 0u64;
            if push_interleaved_f32(
                &pcm,
                2,
                out_rate,
                out_rate,
                &mut resampler,
                &mut no_skip,
                &mut scratch,
                &shared,
            ) {
                if let Some(cue_ms) = pending_cue_ms.take() {
                    shared.reset_clock(cue_ms);
                }
                if shared.seek_seq.load(Ordering::SeqCst) == local_seek_seq {
                    shared.seeking.store(false, Ordering::SeqCst);
                }
            }
        }
        if !sought_away {
            seg_idx += 1;
        }
    }

    if shared.is_primary_gen_active(gen_id) {
        shared.signal_decode_eof();
    }
    true
}

pub(super) fn run_streaming_hls_decoder(
    shared: Arc<SharedAudio>,
    stream: Arc<SegmentedStreamState>,
    gen_id: u64,
    out_rate: u32,
    start_ms: u64,
    rt_handle: tokio::runtime::Handle,
) {
    let (mut use_fallback, mut seg_idx, mut intra_seek_ms) =
        stream.segment_index_for_cursor(start_ms);
    let mut track_pos_us: u64 = start_ms.saturating_mul(1000);
    let mut local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
    let mut pending_cue_ms: Option<u64> = if start_ms > 0 { Some(start_ms) } else { None };
    let mut resampler = StereoResampler::new();
    let mut decode_errors = 0u64;
    let mut live_empty_polls = 0u32;
    let mut last_timed_meta: Option<crate::traits::TimedMetadata> = None;
    let mut eac3_dec = Eac3Decoder::new();
    let mut sample_buf: Vec<f32> = Vec::new();
    let mut stereo_scratch = Vec::new();
    let mut persistent_decoder: Option<(AudioCodecId, u32, Box<dyn AudioDecoder>)> = None;

    loop {
        if !shared.is_primary_gen_active(gen_id) || shared.shutdown.load(Ordering::Relaxed) {
            return;
        }

        if let Ok(mut seek_opt) = shared.seek_request_ms.lock()
            && let Some(target_ms) = seek_opt.take()
        {
            local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
            let (next_fb, next_idx, next_intra) = stream.segment_index_for_cursor(target_ms);
            use_fallback = next_fb;
            seg_idx = next_idx;
            intra_seek_ms = next_intra;
            track_pos_us = target_ms.saturating_mul(1000);
            pending_cue_ms = Some(target_ms);
            shared.clear_samples();
            shared.decode_eof.store(false, Ordering::Relaxed);
            shared.reset_clock(target_ms);
            resampler.reset();
            persistent_decoder = None;
        }

        let seg_count = stream.active_segment_count(use_fallback);
        if seg_idx >= seg_count {
            if !use_fallback && stream.is_live.load(Ordering::Relaxed) {
                match rt_handle.block_on(stream.refresh_live_segments()) {
                    Ok(added) if added > 0 => {
                        live_empty_polls = 0;
                        continue;
                    }
                    Ok(_) => {
                        live_empty_polls += 1;
                        if live_empty_polls < 20 {
                            std::thread::sleep(Duration::from_millis(750));
                            continue;
                        }
                    }
                    Err(err) => {
                        tracing::warn!("Live HLS playlist refresh failed: {err}");
                    }
                }
            }
            break;
        }

        for ahead in 1..=2 {
            if seg_idx + ahead < seg_count {
                let prefetch_stream = Arc::clone(&stream);
                let next_idx = seg_idx + ahead;
                let fb = use_fallback;
                rt_handle.spawn(async move {
                    prefetch_stream.prefetch_segment(fb, next_idx).await;
                });
            }
        }

        let fetched = match rt_handle.block_on(stream.get_segment_with_fallback(
            use_fallback,
            seg_idx,
            intra_seek_ms,
            Some(track_pos_us),
        )) {
            Ok(b) => b,
            Err(err) => {
                if shared.is_primary_gen_active(gen_id) {
                    eprintln!("[amuseic-audio] HLS segment {seg_idx} fetch failed: {err}");
                    if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                        continue;
                    }
                    shared.seeking.store(false, Ordering::SeqCst);
                    shared.decode_eof.store(true, Ordering::Relaxed);
                }
                return;
            }
        };
        use_fallback = fetched.use_fallback;
        seg_idx = fetched.seg_idx;
        intra_seek_ms = fetched.intra_seek_ms;
        let exact_skip_src_frames = fetched.exact_skip_src_frames;
        let active_init = fetched.init_plain;
        let seg_bytes = fetched.seg_bytes;

        if !shared.is_primary_gen_active(gen_id) {
            return;
        }
        if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
            continue;
        }

        if stream.is_live.load(Ordering::Relaxed)
            && let Some(meta) = crate::hls::extract_live_timed_metadata(&seg_bytes)
            && last_timed_meta.as_ref() != Some(&meta)
        {
            last_timed_meta = Some(meta.clone());
            let _ = shared
                .events
                .send(PlaybackEvent::TimedMetadataChanged(meta));
        }

        let mut combined_vec = Vec::with_capacity(active_init.len() + seg_bytes.len());
        combined_vec.extend_from_slice(&active_init);
        combined_vec.extend_from_slice(&seg_bytes);
        let combined = Arc::new(combined_vec);

        let cursor = Cursor::new(ArcBytes(Arc::clone(&combined)));
        let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
        let symphonia_ready = symphonia::default::get_probe()
            .probe(
                &Hint::new(),
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .ok()
            .and_then(|format| {
                let track = format.default_track(TrackType::Audio)?;
                let track_id = track.id;
                let mut params = track
                    .codec_params
                    .as_ref()
                    .and_then(|p| p.audio())
                    .cloned()?;
                // Symphonia can demux ec-3/ac-3 sample entries but has no decoder for them;
                // route those through the AudioToolbox/E-AC-3 sample path instead of skipping.
                if params.codec == CODEC_ID_NULL_AUDIO
                    || symphonia::default::get_codecs()
                        .make_audio_decoder(&params, &audio_decoder_options())
                        .is_err()
                {
                    return None;
                }
                if params.codec == CODEC_ID_ALAC
                    && let Some(cfg) = crate::alac::extract_alac_config_from_init(&active_init)
                {
                    params.sample_rate = Some(cfg.sample_rate);
                }
                Some((format, track_id, params))
            });

        let Some((mut format, track_id, params)) = symphonia_ready else {
            if let Ok(samples) = extract_fmp4_audio_samples(&combined) {
                let mut sought_away = false;
                let mut skip_src_frames = 0u64;
                let mut first_sample = true;
                for raw_sample in samples {
                    if !shared.is_primary_gen_active(gen_id) {
                        return;
                    }
                    if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                        if let Ok(mut seek_opt) = shared.seek_request_ms.lock()
                            && let Some(target_ms) = seek_opt.take()
                        {
                            local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
                            let (next_fb, next_idx, next_intra) =
                                stream.segment_index_for_cursor(target_ms);
                            use_fallback = next_fb;
                            seg_idx = next_idx;
                            intra_seek_ms = next_intra;
                            pending_cue_ms = Some(target_ms);
                            shared.clear_samples();
                            shared.decode_eof.store(false, Ordering::Relaxed);
                            shared.reset_clock(target_ms);
                            resampler.reset();
                            eac3_dec.reset();
                        }
                        sought_away = true;
                        break;
                    }
                    if !shared.wait_for_decoder_space(out_rate, gen_id, local_seek_seq) {
                        return;
                    }
                    if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                        sought_away = true;
                        break;
                    }
                    if let Ok(decoded) = eac3_dec.decode_sample(&raw_sample) {
                        if first_sample {
                            first_sample = false;
                            if intra_seek_ms > 0 {
                                skip_src_frames = (intra_seek_ms
                                    .saturating_mul(u64::from(decoded.sample_rate.max(1))))
                                    / 1000;
                                intra_seek_ms = 0;
                            }
                            if let Ok(mut f) = shared.current_format.lock()
                                && *f != AudioFormat::Ec3
                            {
                                *f = AudioFormat::Ec3;
                                let _ = shared.events.send(PlaybackEvent::FormatDetected(*f));
                            }
                        }
                        if push_interleaved_f32(
                            &decoded.samples,
                            decoded.channels,
                            decoded.sample_rate,
                            out_rate,
                            &mut resampler,
                            &mut skip_src_frames,
                            &mut stereo_scratch,
                            &shared,
                        ) {
                            if let Some(cue_ms) = pending_cue_ms.take() {
                                shared.reset_clock(cue_ms);
                            }
                            if !shared.sing.is_enabled()
                                && shared.seek_seq.load(Ordering::SeqCst) == local_seek_seq
                            {
                                shared.seeking.store(false, Ordering::SeqCst);
                            }
                        }
                    }
                }
                if !sought_away {
                    seg_idx += 1;
                }
                continue;
            }
            eprintln!(
                "[amuseic-audio] segment {seg_idx} undecodable (no symphonia/E-AC-3 samples); skipping"
            );
            seg_idx += 1;
            intra_seek_ms = 0;
            continue;
        };

        let detected = codec_to_audio_format(params.codec);
        if let Ok(mut f) = shared.current_format.lock()
            && *f != detected
        {
            *f = detected;
            let _ = shared.events.send(PlaybackEvent::FormatDetected(*f));
        }

        let src_rate = params.sample_rate.unwrap_or(44_100).max(1);
        let reuse_ok = persistent_decoder
            .as_ref()
            .is_some_and(|(c, sr, _)| *c == params.codec && *sr == src_rate);
        if !reuse_ok {
            let Ok(mut new_dec) = symphonia::default::get_codecs()
                .make_audio_decoder(&params, &audio_decoder_options())
            else {
                seg_idx += 1;
                intra_seek_ms = 0;
                continue;
            };
            if use_fallback
                && seg_idx > 0
                && params.codec == CODEC_ID_AAC
                && let Ok(prev_seg) =
                    rt_handle.block_on(stream.get_fallback_segment_by_idx(seg_idx - 1))
            {
                prime_decoder_from_prev_segment(&mut new_dec, &active_init, &prev_seg);
            }
            persistent_decoder = Some((params.codec, src_rate, new_dec));
        }
        let decoder = &mut persistent_decoder.as_mut().unwrap().2;

        let mut skip_src_frames: u64 = if let Some(exact) = exact_skip_src_frames {
            intra_seek_ms = 0;
            exact
        } else if intra_seek_ms > 0 {
            let frames = (intra_seek_ms.saturating_mul(u64::from(src_rate))) / 1000;
            intra_seek_ms = 0;
            frames
        } else {
            0
        };

        let mut sought_away = false;
        loop {
            if !shared.is_primary_gen_active(gen_id) {
                return;
            }

            if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                if let Ok(mut seek_opt) = shared.seek_request_ms.lock()
                    && let Some(target_ms) = seek_opt.take()
                {
                    local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
                    let (next_fb, next_idx, next_intra) =
                        stream.segment_index_for_cursor(target_ms);
                    use_fallback = next_fb;
                    seg_idx = next_idx;
                    intra_seek_ms = next_intra;
                    track_pos_us = target_ms.saturating_mul(1000);
                    pending_cue_ms = Some(target_ms);
                    shared.clear_samples();
                    shared.decode_eof.store(false, Ordering::Relaxed);
                    shared.reset_clock(target_ms);
                    resampler.reset();
                    decoder.reset();
                }
                sought_away = true;
                break;
            }

            if !shared.wait_for_decoder_space(out_rate, gen_id, local_seek_seq) {
                return;
            }
            if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                sought_away = true;
                break;
            }

            let packet = match format.next_packet() {
                Ok(Some(pkt)) => pkt,
                Ok(None) => break,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    break;
                }
                Err(SymphoniaError::ResetRequired) => {
                    decoder.reset();
                    continue;
                }
                Err(_) => break,
            };
            if packet.track_id != track_id {
                continue;
            }

            match decoder.decode(&packet) {
                Ok(decoded) => {
                    // Never push stale samples or release the seek gate if a newer seek has arrived.
                    if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                        sought_away = true;
                        break;
                    }
                    if push_decoded_packet(
                        decoded,
                        out_rate,
                        &mut resampler,
                        &mut skip_src_frames,
                        &mut sample_buf,
                        &mut stereo_scratch,
                        &shared,
                    ) {
                        let target_rate = if shared.sing.is_enabled() {
                            DEMUCS_SAMPLE_RATE
                        } else {
                            out_rate
                        };
                        let pushed_frames = (stereo_scratch.len() / 2) as u64;
                        track_pos_us = track_pos_us.saturating_add(
                            (pushed_frames.saturating_mul(1_000_000))
                                / u64::from(target_rate.max(1)),
                        );
                        if let Some(cue_ms) = pending_cue_ms.take() {
                            shared.reset_clock(cue_ms);
                        }
                        if !shared.sing.is_enabled()
                            && shared.seek_seq.load(Ordering::SeqCst) == local_seek_seq
                        {
                            shared.seeking.store(false, Ordering::SeqCst);
                        }
                    }
                }
                Err(err) => {
                    decode_errors += 1;
                    if decode_errors <= 5 {
                        eprintln!(
                            "[amuseic-audio] streaming packet decode error #{decode_errors}: {err}"
                        );
                    }
                }
            }
        }

        if !sought_away {
            seg_idx += 1;
        }
    }

    if shared.is_primary_gen_active(gen_id) {
        flush_decoder_resampler(&mut resampler, &mut stereo_scratch, &shared);
        shared.signal_decode_eof();
    }
}

fn run_eac3_progressive_decoder(
    shared: &Arc<SharedAudio>,
    bytes: &[u8],
    gen_id: u64,
    out_rate: u32,
    start_ms: u64,
) -> bool {
    let samples = if let Ok(s) = extract_fmp4_audio_samples(bytes) {
        s
    } else if bytes.windows(2).any(|w| w == [0x0B, 0x77]) {
        vec![bytes.to_vec()]
    } else {
        return false;
    };

    let mut dec = Eac3Decoder::new();
    let mut resampler = StereoResampler::new();
    let mut skip_src_frames: u64 = 0;
    let mut first = true;
    let mut local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
    let mut stereo_scratch = Vec::new();

    for raw_sample in samples {
        if !shared.is_primary_gen_active(gen_id) || shared.shutdown.load(Ordering::Relaxed) {
            return true;
        }
        if !shared.wait_for_decoder_space(out_rate, gen_id, local_seek_seq) {
            return true;
        }
        if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
            local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
            shared.clear_samples();
            resampler.reset();
            shared.seeking.store(false, Ordering::SeqCst);
        }
        if let Ok(decoded) = dec.decode_sample(&raw_sample) {
            if first {
                first = false;
                if start_ms > 0 {
                    skip_src_frames =
                        (start_ms.saturating_mul(u64::from(decoded.sample_rate.max(1)))) / 1000;
                }
                if let Ok(mut f) = shared.current_format.lock()
                    && *f == AudioFormat::Unknown
                {
                    *f = AudioFormat::Ec3;
                    let _ = shared.events.send(PlaybackEvent::FormatDetected(*f));
                }
            }
            push_interleaved_f32(
                &decoded.samples,
                decoded.channels,
                decoded.sample_rate,
                out_rate,
                &mut resampler,
                &mut skip_src_frames,
                &mut stereo_scratch,
                shared,
            );
        }
    }

    if shared.is_primary_gen_active(gen_id) {
        flush_decoder_resampler(&mut resampler, &mut stereo_scratch, shared);
        shared.signal_decode_eof();
    }
    true
}

pub(super) fn run_symphonia_decoder(
    shared: Arc<SharedAudio>,
    bytes: Arc<Vec<u8>>,
    gen_id: u64,
    out_rate: u32,
    start_ms: u64,
) {
    let cursor = Cursor::new(ArcBytes(Arc::clone(&bytes)));
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let Ok(mut format) = symphonia::default::get_probe().probe(
        &Hint::new(),
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    ) else {
        if run_eac3_progressive_decoder(&shared, &bytes, gen_id, out_rate, start_ms) {
            return;
        }
        shared.set_state(BackendState::Error);
        let _ = shared.events.send(PlaybackEvent::Error(
            "Unable to probe audio stream with Symphonia".into(),
        ));
        return;
    };

    let Some(track) = format.default_track(TrackType::Audio) else {
        shared.set_state(BackendState::Error);
        return;
    };
    let track_id = track.id;
    let Some(mut params) = track.codec_params.as_ref().and_then(|p| p.audio()).cloned() else {
        shared.set_state(BackendState::Error);
        return;
    };
    let num_frames = track.num_frames;
    let time_base = track.time_base;
    if params.codec == CODEC_ID_ALAC
        && let Some(cfg) = crate::alac::extract_alac_config_from_init(&bytes)
    {
        params.sample_rate = Some(cfg.sample_rate);
    }
    let detected = codec_to_audio_format(params.codec);
    if let Ok(mut f) = shared.current_format.lock() {
        if *f == AudioFormat::Unknown {
            *f = detected;
        }
        let _ = shared.events.send(PlaybackEvent::FormatDetected(*f));
    }

    let Ok(mut decoder) =
        symphonia::default::get_codecs().make_audio_decoder(&params, &audio_decoder_options())
    else {
        if run_eac3_progressive_decoder(&shared, &bytes, gen_id, out_rate, start_ms) {
            return;
        }
        shared.set_state(BackendState::Error);
        return;
    };
    let src_rate = source_sample_rate(decoder.as_ref());

    if let Some(n_frames) = num_frames {
        let dur_ms = (n_frames * 1000) / u64::from(src_rate);
        if dur_ms > 0 {
            shared.duration_ms.store(dur_ms, Ordering::Relaxed);
        }
    }

    let ts_delta_to_frames = |delta_ts: u64| -> u64 {
        if let Some(tb) = time_base {
            let t = tb.calc_time_saturating(Timestamp::new(delta_ts as i64));
            (t.as_secs_f64() * f64::from(src_rate)).round().max(0.0) as u64
        } else {
            delta_ts
        }
    };

    let mut prog_skip_frames: u64 = 0;
    let mut pending_cue_ms: Option<u64> = if start_ms > 0 { Some(start_ms) } else { None };
    if start_ms > 0
        && let Ok(seeked) = format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time: Time::from_millis_u64(start_ms),
                track_id: Some(track_id),
            },
        )
        && seeked.required_ts > seeked.actual_ts
    {
        prog_skip_frames = ts_delta_to_frames(
            seeked
                .required_ts
                .saturating_delta(seeked.actual_ts)
                .get()
                .max(0) as u64,
        );
    }

    let mut local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
    let mut resampler = StereoResampler::new();
    let mut decode_errors = 0u64;
    let mut sample_buf: Vec<f32> = Vec::new();
    let mut stereo_scratch = Vec::new();

    loop {
        if !shared.is_primary_gen_active(gen_id) || shared.shutdown.load(Ordering::Relaxed) {
            return;
        }

        if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq
            && let Ok(mut seek_opt) = shared.seek_request_ms.lock()
            && let Some(target_ms) = seek_opt.take()
        {
            local_seek_seq = shared.seek_seq.load(Ordering::SeqCst);
            prog_skip_frames = 0;
            if let Ok(seeked) = format.seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::from_millis_u64(target_ms),
                    track_id: Some(track_id),
                },
            ) {
                decoder.reset();
                shared.clear_samples();
                shared.decode_eof.store(false, Ordering::Relaxed);
                if seeked.required_ts > seeked.actual_ts {
                    prog_skip_frames = ts_delta_to_frames(
                        seeked
                            .required_ts
                            .saturating_delta(seeked.actual_ts)
                            .get()
                            .max(0) as u64,
                    );
                }
                pending_cue_ms = Some(target_ms);
                shared.reset_clock(target_ms);
                resampler.reset();
            } else {
                shared.seeking.store(false, Ordering::SeqCst);
            }
        }

        if !shared.wait_for_decoder_space(out_rate, gen_id, local_seek_seq) {
            return;
        }
        if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
            continue;
        }

        let packet = match format.next_packet() {
            Ok(Some(pkt)) => pkt,
            Ok(None) => {
                flush_decoder_resampler(&mut resampler, &mut stereo_scratch, &shared);
                shared.signal_decode_eof();
                return;
            }
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                flush_decoder_resampler(&mut resampler, &mut stereo_scratch, &shared);
                shared.signal_decode_eof();
                return;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => {
                flush_decoder_resampler(&mut resampler, &mut stereo_scratch, &shared);
                shared.signal_decode_eof();
                return;
            }
        };
        if packet.track_id != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                if shared.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                    continue;
                }
                if push_decoded_packet(
                    decoded,
                    out_rate,
                    &mut resampler,
                    &mut prog_skip_frames,
                    &mut sample_buf,
                    &mut stereo_scratch,
                    &shared,
                ) {
                    if let Some(cue_ms) = pending_cue_ms.take() {
                        shared.reset_clock(cue_ms);
                    }
                    if !shared.sing.is_enabled()
                        && shared.seek_seq.load(Ordering::SeqCst) == local_seek_seq
                    {
                        shared.seeking.store(false, Ordering::SeqCst);
                    }
                }
            }
            Err(err) => {
                decode_errors += 1;
                if decode_errors <= 5 {
                    eprintln!(
                        "[amuseic-audio] packet decode error #{decode_errors} (len={}): {err}",
                        packet.data.len()
                    );
                }
            }
        }
    }
}

struct ChannelReader {
    rx: Mutex<std::sync::mpsc::Receiver<Vec<u8>>>,
    buf: Vec<u8>,
    pos: usize,
}

impl std::io::Read for ChannelReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.pos >= self.buf.len() {
            let next = self.rx.lock().ok().and_then(|r| r.recv().ok());
            match next {
                Some(chunk) if !chunk.is_empty() => {
                    self.buf = chunk;
                    self.pos = 0;
                }
                Some(_) => continue,
                None => return Ok(0),
            }
        }
        let avail = self.buf.len() - self.pos;
        let n = avail.min(out.len());
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

const ADTS_SAMPLE_RATES: [u32; 13] = [
    96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000,
    7_350,
];

fn run_adts_live_decoder(
    shared: Arc<SharedAudio>,
    rx: std::sync::mpsc::Receiver<Vec<u8>>,
    gen_id: u64,
    out_rate: u32,
) {
    let mut buf: Vec<u8> = Vec::with_capacity(16_384);
    let mut decoder_opt: Option<Box<dyn AudioDecoder>> = None;
    let mut resampler = StereoResampler::new();
    let mut skip_frames = 0u64;
    let mut sample_buf: Vec<f32> = Vec::new();
    let mut stereo_scratch = Vec::new();
    let mut pts: u64 = 0;
    let max_buf_frames = (out_rate as usize) * 8;

    while shared.generation.load(Ordering::SeqCst) == gen_id {
        if shared.ring_frames.load(Ordering::Acquire) >= max_buf_frames {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        while buf.len() < 4096 {
            match rx.recv() {
                Ok(chunk) if !chunk.is_empty() => buf.extend_from_slice(&chunk),
                Ok(_) => continue,
                Err(_) => return,
            }
        }

        let mut sync_pos = None;
        for i in 0..buf.len().saturating_sub(7) {
            if buf[i] == 0xFF && (buf[i + 1] & 0xF6) == 0xF0 {
                sync_pos = Some(i);
                break;
            }
        }
        let Some(pos) = sync_pos else {
            let keep = buf.len().min(7);
            buf.drain(..buf.len() - keep);
            continue;
        };
        if pos > 0 {
            buf.drain(..pos);
        }
        if buf.len() < 7 {
            continue;
        }

        let protection_absent = (buf[1] & 0x01) != 0;
        let hdr_len = if protection_absent { 7usize } else { 9usize };
        let profile_idx = (buf[2] >> 6) & 0x03;
        let sf_idx = (buf[2] >> 2) & 0x0F;
        let ch_cfg = ((buf[2] & 0x01) << 2) | ((buf[3] >> 6) & 0x03);
        let frame_len = (((buf[3] & 0x03) as usize) << 11)
            | ((buf[4] as usize) << 3)
            | (((buf[5] >> 5) & 0x07) as usize);

        if (sf_idx as usize) >= ADTS_SAMPLE_RATES.len() || frame_len < hdr_len || frame_len > 8192 {
            buf.drain(..1);
            continue;
        }
        while buf.len() < frame_len {
            match rx.recv() {
                Ok(chunk) if !chunk.is_empty() => buf.extend_from_slice(&chunk),
                Ok(_) => continue,
                Err(_) => return,
            }
        }

        if decoder_opt.is_none() {
            let sr = ADTS_SAMPLE_RATES[sf_idx as usize];
            let aot = profile_idx + 1;
            let asc = [
                (aot << 3) | (sf_idx >> 1),
                ((sf_idx & 1) << 7) | (ch_cfg << 3),
            ];
            let mut params = AudioCodecParameters::new();
            params
                .for_codec(CODEC_ID_AAC)
                .with_sample_rate(sr)
                .with_extra_data(asc.to_vec().into_boxed_slice());
            match symphonia::default::get_codecs()
                .make_audio_decoder(&params, &audio_decoder_options())
            {
                Ok(dec) => {
                    eprintln!(
                        "[amuseic-radio] ADTS AAC decoder started: sr={sr} ch_cfg={ch_cfg} aot={aot}"
                    );
                    if let Ok(mut f) = shared.current_format.lock() {
                        *f = AudioFormat::Aac;
                        let _ = shared
                            .events
                            .send(PlaybackEvent::FormatDetected(AudioFormat::Aac));
                    }
                    decoder_opt = Some(dec);
                }
                Err(e) => {
                    eprintln!("[amuseic-radio] ADTS AAC decoder init failed: {e}");
                    shared.set_state(BackendState::Error);
                    return;
                }
            }
        }

        if let Some(ref mut decoder) = decoder_opt {
            let pkt = Packet::new(
                0,
                Timestamp::new(pts as i64),
                symphonia::core::units::Duration::new(1024),
                &buf[hdr_len..frame_len],
            );
            pts = pts.saturating_add(1024);
            if let Ok(decoded) = decoder.decode(&pkt) {
                push_decoded_packet(
                    decoded,
                    out_rate,
                    &mut resampler,
                    &mut skip_frames,
                    &mut sample_buf,
                    &mut stereo_scratch,
                    &shared,
                );
            }
        }
        buf.drain(..frame_len);
    }
}

pub(super) fn run_live_icy_decoder(
    shared: Arc<SharedAudio>,
    http: Client,
    url: String,
    content_type: String,
    gen_id: u64,
    out_rate: u32,
    rt_handle: tokio::runtime::Handle,
) {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(32);
    let shared_net = Arc::clone(&shared);
    let url_net = url.clone();
    rt_handle.spawn(async move {
        let resp = match http
            .get(&url_net)
            .header("User-Agent", "Mozilla/5.0")
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[amuseic-radio] stream connect error: {e}");
                return;
            }
        };
        if !resp.status().is_success() {
            eprintln!(
                "[amuseic-radio] stream HTTP {} for {}",
                resp.status(),
                resp.url()
            );
            return;
        }
        let mut resp = resp;
        while shared_net.generation.load(Ordering::SeqCst) == gen_id
            && !shared_net.shutdown.load(Ordering::Relaxed)
        {
            let chunk_res = tokio::time::timeout(Duration::from_secs(15), resp.chunk()).await;
            match chunk_res {
                Ok(Ok(Some(chunk))) => {
                    if chunk.is_empty() {
                        continue;
                    }
                    let mut pending = chunk.to_vec();
                    loop {
                        match tx.try_send(pending) {
                            Ok(()) => break,
                            Err(std::sync::mpsc::TrySendError::Full(buf)) => {
                                if shared_net.generation.load(Ordering::SeqCst) != gen_id
                                    || shared_net.shutdown.load(Ordering::Relaxed)
                                {
                                    return;
                                }
                                pending = buf;
                                tokio::time::sleep(Duration::from_millis(15)).await;
                            }
                            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => return,
                        }
                    }
                }
                Ok(Ok(None)) => break,
                Ok(Err(e)) => {
                    eprintln!("[amuseic-radio] stream chunk error: {e}");
                    break;
                }
                Err(_) => {
                    if shared_net.generation.load(Ordering::SeqCst) != gen_id
                        || shared_net.shutdown.load(Ordering::Relaxed)
                    {
                        break;
                    }
                }
            }
        }
    });

    let ct_low = content_type.to_ascii_lowercase();
    if ct_low.contains("aac") {
        run_adts_live_decoder(shared, rx, gen_id, out_rate);
        return;
    }

    let reader = ChannelReader {
        rx: Mutex::new(rx),
        buf: Vec::new(),
        pos: 0,
    };
    let mss = MediaSourceStream::new(
        Box::new(symphonia::core::io::ReadOnlySource::new(reader)),
        Default::default(),
    );
    let mut hint = Hint::new();
    if !ct_low.is_empty() {
        let base_ct = ct_low.split(';').next().unwrap_or(&ct_low).trim();
        hint.mime_type(base_ct);
    }
    if ct_low.contains("mpeg")
        || ct_low.contains("mp3")
        || url.to_ascii_lowercase().contains(".mp3")
    {
        hint.with_extension("mp3");
    } else if ct_low.contains("ogg") {
        hint.with_extension("ogg");
    } else {
        hint.with_extension("aac");
    }

    let Ok(mut format) = symphonia::default::get_probe().probe(
        &hint,
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    ) else {
        eprintln!(
            "[amuseic-radio] symphonia failed to probe live stream ct={content_type} url={url}"
        );
        shared.set_state(BackendState::Error);
        let _ = shared.events.send(PlaybackEvent::Error(format!(
            "Unable to decode live radio stream ({content_type})"
        )));
        return;
    };

    let Some(track) = format.default_track(TrackType::Audio) else {
        shared.set_state(BackendState::Error);
        return;
    };
    let track_id = track.id;
    let Some(params) = track.codec_params.as_ref().and_then(|p| p.audio()).cloned() else {
        shared.set_state(BackendState::Error);
        return;
    };
    eprintln!(
        "[amuseic-radio] probed live stream: codec={:?} rate={:?} ch={:?}",
        params.codec, params.sample_rate, params.channels
    );
    let detected = codec_to_audio_format(params.codec);
    if let Ok(mut f) = shared.current_format.lock() {
        *f = detected;
        let _ = shared.events.send(PlaybackEvent::FormatDetected(*f));
    }

    let Ok(mut decoder) =
        symphonia::default::get_codecs().make_audio_decoder(&params, &audio_decoder_options())
    else {
        shared.set_state(BackendState::Error);
        return;
    };

    let mut resampler = StereoResampler::new();
    let mut skip_frames = 0u64;
    let mut sample_buf: Vec<f32> = Vec::new();
    let mut stereo_scratch = Vec::new();
    let max_buf_frames = (out_rate as usize) * 8;

    while shared.generation.load(Ordering::SeqCst) == gen_id {
        if shared.ring_frames.load(Ordering::Acquire) >= max_buf_frames {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        match format.next_packet() {
            Ok(Some(packet)) => {
                if packet.track_id != track_id {
                    continue;
                }
                if let Ok(decoded) = decoder.decode(&packet) {
                    push_decoded_packet(
                        decoded,
                        out_rate,
                        &mut resampler,
                        &mut skip_frames,
                        &mut sample_buf,
                        &mut stereo_scratch,
                        &shared,
                    );
                }
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
            }
            Ok(None) | Err(_) => break,
        }
    }
}
