use super::CastProtocol;
use std::cell::UnsafeCell;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{RwLock, broadcast};

const TAP_RING_CAP: usize = 1 << 18;
const TAP_RING_MASK: usize = TAP_RING_CAP - 1;

pub type BoxSegmentFuture<'a> = Pin<Box<dyn Future<Output = Option<Arc<Vec<u8>>>> + Send + 'a>>;

pub trait CastHlsSource: Send + Sync {
    fn init_plain(&self) -> Arc<Vec<u8>>;
    fn segment_durations_ms(&self) -> Vec<u64>;
    fn is_live(&self) -> bool;
    fn fetch_segment(&self, idx: usize) -> BoxSegmentFuture<'_>;
}

#[derive(Clone)]
pub enum CastDirectSource {
    Progressive {
        bytes: Arc<Vec<u8>>,
        content_type: &'static str,
        ext: &'static str,
    },
    Hls(Arc<dyn CastHlsSource>),
    DirectUrl {
        url: String,
        content_type: String,
        is_live: bool,
    },
}

#[derive(Debug, Clone)]
pub struct ResolvedCastMedia {
    pub url: String,
    pub content_type: String,
    pub dlna_protocol_info: String,
    pub is_live: bool,
    pub uses_live_tap: bool,
}

pub struct CastAudioTap {
    local_muted: AtomicBool,
    capture_active: AtomicBool,
    sample_rate: AtomicU32,
    live_bytes_sent: AtomicU64,
    buf: Box<[UnsafeCell<i16>]>,
    write_pos: AtomicUsize,
    read_pos: AtomicUsize,
}

unsafe impl Send for CastAudioTap {}
unsafe impl Sync for CastAudioTap {}

impl CastAudioTap {
    pub fn new(initial_sample_rate: u32) -> Self {
        let mut v = Vec::with_capacity(TAP_RING_CAP);
        for _ in 0..TAP_RING_CAP {
            v.push(UnsafeCell::new(0i16));
        }
        Self {
            local_muted: AtomicBool::new(false),
            capture_active: AtomicBool::new(false),
            sample_rate: AtomicU32::new(initial_sample_rate.max(8_000)),
            live_bytes_sent: AtomicU64::new(0),
            buf: v.into_boxed_slice(),
            write_pos: AtomicUsize::new(0),
            read_pos: AtomicUsize::new(0),
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.local_muted.load(Ordering::Relaxed)
    }

    #[inline]
    pub fn is_capturing(&self) -> bool {
        self.capture_active.load(Ordering::Relaxed)
    }

    pub fn set_mode(&self, local_muted: bool, capture_pcm: bool) {
        if capture_pcm && !self.capture_active.load(Ordering::Relaxed) {
            self.clear();
        }
        self.capture_active.store(capture_pcm, Ordering::SeqCst);
        self.local_muted.store(local_muted, Ordering::SeqCst);
    }

    pub fn set_active(&self, active: bool) {
        self.set_mode(active, active);
    }

    #[inline]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate.load(Ordering::Relaxed).max(8_000)
    }

    #[inline]
    pub fn set_sample_rate(&self, rate: u32) {
        if rate >= 8_000 {
            self.sample_rate.store(rate, Ordering::Relaxed);
        }
    }

    pub fn reset_live_bytes_sent(&self) {
        self.live_bytes_sent.store(0, Ordering::Release);
    }

    pub fn add_live_bytes_sent(&self, bytes: u64) {
        self.live_bytes_sent.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn live_stream_sent_ms(&self) -> u64 {
        let bytes = self.live_bytes_sent.load(Ordering::Relaxed);
        let bytes_per_sec = u64::from(self.sample_rate()) * 4;
        if bytes_per_sec == 0 {
            return 0;
        }
        bytes.saturating_mul(1000) / bytes_per_sec
    }

    pub fn clear(&self) {
        let w = self.write_pos.load(Ordering::Acquire);
        self.read_pos.store(w, Ordering::Release);
    }

    #[inline]
    pub fn push_stereo_f32(&self, left: f32, right: f32) {
        if !self.capture_active.load(Ordering::Relaxed) {
            return;
        }
        let w = self.write_pos.load(Ordering::Relaxed);
        let r = self.read_pos.load(Ordering::Acquire);
        if w.wrapping_sub(r) + 2 > TAP_RING_CAP {
            return;
        }
        let l_i16 = (left.clamp(-1.0, 1.0) * 32767.0) as i16;
        let r_i16 = (right.clamp(-1.0, 1.0) * 32767.0) as i16;
        unsafe {
            *self.buf[w & TAP_RING_MASK].get() = l_i16;
            *self.buf[(w + 1) & TAP_RING_MASK].get() = r_i16;
        }
        self.write_pos.store(w.wrapping_add(2), Ordering::Release);
    }

    pub fn drain_i16(&self, out: &mut Vec<i16>, max_samples: usize) -> usize {
        let r = self.read_pos.load(Ordering::Relaxed);
        let w = self.write_pos.load(Ordering::Acquire);
        let avail = w.wrapping_sub(r) & !1usize;
        let take = avail.min(max_samples & !1usize);
        if take == 0 {
            return 0;
        }
        out.reserve(take);
        for i in 0..take {
            let sample = unsafe { *self.buf[(r + i) & TAP_RING_MASK].get() };
            out.push(sample);
        }
        self.read_pos.store(r.wrapping_add(take), Ordering::Release);
        take
    }

    pub fn drain_le_bytes(&self, out_le_bytes: &mut Vec<u8>, max_samples: usize) -> usize {
        let r = self.read_pos.load(Ordering::Relaxed);
        let w = self.write_pos.load(Ordering::Acquire);
        let avail = w.wrapping_sub(r) & !1usize;
        let take = avail.min(max_samples & !1usize);
        if take == 0 {
            return 0;
        }
        out_le_bytes.reserve(take * 2);
        for i in 0..take {
            let sample = unsafe { *self.buf[(r + i) & TAP_RING_MASK].get() };
            out_le_bytes.extend_from_slice(&sample.to_le_bytes());
        }
        self.read_pos.store(r.wrapping_add(take), Ordering::Release);
        take
    }
}

pub fn build_streaming_wav_header(sample_rate: u32) -> [u8; 44] {
    let channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let byte_rate: u32 = sample_rate * u32::from(channels) * u32::from(bits_per_sample / 8);
    let block_align: u16 = channels * (bits_per_sample / 8);
    let data_size: u32 = 0x7FFF_FF00;
    let riff_size: u32 = data_size.saturating_add(36);

    let mut hdr = [0u8; 44];
    hdr[0..4].copy_from_slice(b"RIFF");
    hdr[4..8].copy_from_slice(&riff_size.to_le_bytes());
    hdr[8..12].copy_from_slice(b"WAVE");
    hdr[12..16].copy_from_slice(b"fmt ");
    hdr[16..20].copy_from_slice(&16u32.to_le_bytes());
    hdr[20..22].copy_from_slice(&1u16.to_le_bytes());
    hdr[22..24].copy_from_slice(&channels.to_le_bytes());
    hdr[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    hdr[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    hdr[32..34].copy_from_slice(&block_align.to_le_bytes());
    hdr[34..36].copy_from_slice(&bits_per_sample.to_le_bytes());
    hdr[36..40].copy_from_slice(b"data");
    hdr[40..44].copy_from_slice(&data_size.to_le_bytes());
    hdr
}

pub struct CastVideoTap {
    active: AtomicBool,
    header_ready: AtomicBool,
    header: std::sync::Mutex<Vec<u8>>,
    header_notify: tokio::sync::Notify,
    tx: broadcast::Sender<Arc<Vec<u8>>>,
}

impl CastVideoTap {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            active: AtomicBool::new(false),
            header_ready: AtomicBool::new(false),
            header: std::sync::Mutex::new(Vec::new()),
            header_notify: tokio::sync::Notify::new(),
            tx,
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub fn set_active(&self, active: bool) {
        self.active.store(active, Ordering::SeqCst);
        if active {
            self.reset();
        }
    }

    pub fn reset(&self) {
        self.header_ready.store(false, Ordering::SeqCst);
        if let Ok(mut h) = self.header.lock() {
            h.clear();
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Vec<u8>>> {
        self.tx.subscribe()
    }

    pub fn header_bytes(&self) -> Option<Vec<u8>> {
        if !self.header_ready.load(Ordering::Acquire) {
            return None;
        }
        self.header
            .lock()
            .ok()
            .map(|h| h.clone())
            .filter(|h| !h.is_empty())
    }

    pub async fn wait_header(&self, timeout: std::time::Duration) -> Option<Vec<u8>> {
        if let Some(h) = self.header_bytes() {
            return Some(h);
        }
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            if !self.is_active() {
                return None;
            }
            if let Some(h) = self.header_bytes() {
                return Some(h);
            }
            let now = tokio::time::Instant::now();
            if now >= deadline {
                return self
                    .header
                    .lock()
                    .ok()
                    .map(|h| h.clone())
                    .filter(|h| !h.is_empty());
            }
            let _ = tokio::time::timeout(deadline - now, self.header_notify.notified()).await;
        }
    }

    pub fn push_chunk(&self, data: &[u8]) {
        if data.is_empty() || !self.active.load(Ordering::Relaxed) {
            return;
        }
        if !self.header_ready.load(Ordering::Acquire) {
            let mut broadcast_tail: Option<Vec<u8>> = None;
            if let Ok(mut h) = self.header.lock() {
                let prev_len = h.len();
                h.extend_from_slice(data);
                let search_from = prev_len.saturating_sub(3);
                if let Some(rel) = h[search_from..].windows(4).position(|w| w == *b"moof") {
                    let moof_tag_pos = search_from + rel;
                    let box_start = moof_tag_pos.saturating_sub(4);
                    let tail = h.split_off(box_start);
                    self.header_ready.store(true, Ordering::Release);
                    self.header_notify.notify_waiters();
                    if !tail.is_empty() {
                        broadcast_tail = Some(tail);
                    }
                } else if h.len() >= 65_536 {
                    self.header_ready.store(true, Ordering::Release);
                    self.header_notify.notify_waiters();
                }
            }
            if let Some(tail) = broadcast_tail {
                let _ = self.tx.send(Arc::new(tail));
            }
            return;
        }
        let _ = self.tx.send(Arc::new(data.to_vec()));
    }
}

impl Default for CastVideoTap {
    fn default() -> Self {
        Self::new()
    }
}

pub fn detect_lan_ipv4() -> Ipv4Addr {
    for probe in ["8.8.8.8:80", "1.1.1.1:80", "192.168.1.1:80", "10.0.0.1:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
            && sock.connect(probe).is_ok()
            && let Ok(SocketAddr::V4(v4)) = sock.local_addr()
        {
            let ip = *v4.ip();
            if !ip.is_loopback() && !ip.is_unspecified() {
                return ip;
            }
        }
    }
    Ipv4Addr::LOCALHOST
}

fn parse_byte_range(req: &str, total_len: usize) -> Option<(usize, usize)> {
    if total_len == 0 {
        return None;
    }
    for line in req.lines() {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("Range")
        {
            let spec = v.trim().strip_prefix("bytes=")?;
            let first = spec.split(',').next()?.trim();
            let (s_str, e_str) = first.split_once('-')?;
            if s_str.is_empty() {
                let suffix = e_str.parse::<usize>().ok()?;
                let start = total_len.saturating_sub(suffix);
                return Some((start, total_len - 1));
            }
            let start = s_str.parse::<usize>().ok()?;
            if start >= total_len {
                return None;
            }
            let end = if e_str.is_empty() {
                total_len - 1
            } else {
                e_str.parse::<usize>().ok()?.min(total_len - 1)
            };
            if end >= start {
                return Some((start, end));
            }
        }
    }
    None
}

async fn write_bytes_response(
    stream: &mut tokio::net::TcpStream,
    req: &str,
    method: &str,
    content_type: &str,
    data: &[u8],
) {
    let total = data.len();
    if let Some((start, end)) = parse_byte_range(req, total) {
        let slice = &data[start..=end];
        let hdr = format!(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Type: {content_type}\r\n\
             Accept-Ranges: bytes\r\n\
             Content-Range: bytes {start}-{end}/{total}\r\n\
             Content-Length: {}\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Connection: close\r\n\r\n",
            slice.len()
        );
        if stream.write_all(hdr.as_bytes()).await.is_ok() && !method.eq_ignore_ascii_case("HEAD") {
            let _ = stream.write_all(slice).await;
        }
    } else {
        let hdr = format!(
            "HTTP/1.1 200 OK\r\n\
             Content-Type: {content_type}\r\n\
             Accept-Ranges: bytes\r\n\
             Content-Length: {total}\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Connection: close\r\n\r\n"
        );
        if stream.write_all(hdr.as_bytes()).await.is_ok() && !method.eq_ignore_ascii_case("HEAD") {
            let _ = stream.write_all(data).await;
        }
    }
}

fn build_unencrypted_hls_playlist(durations_ms: &[u64], is_live: bool) -> String {
    let max_sec = durations_ms
        .iter()
        .copied()
        .max()
        .map(|ms| ms.div_ceil(1000).max(1))
        .unwrap_or(6);
    let mut m3u8 = format!(
        "#EXTM3U\n\
         #EXT-X-VERSION:7\n\
         #EXT-X-TARGETDURATION:{max_sec}\n\
         #EXT-X-MEDIA-SEQUENCE:0\n\
         #EXT-X-INDEPENDENT-SEGMENTS\n\
         #EXT-X-MAP:URI=\"init.mp4\"\n"
    );
    for (idx, &dur_ms) in durations_ms.iter().enumerate() {
        let secs = (dur_ms as f64) / 1000.0;
        m3u8.push_str(&format!("#EXTINF:{secs:.3},\nseg/{idx}.m4s\n"));
    }
    if !is_live {
        m3u8.push_str("#EXT-X-ENDLIST\n");
    }
    m3u8
}

pub struct CastAudioServer {
    port: u16,
    lan_ip: Ipv4Addr,
    proxy_source: Arc<RwLock<Option<CastDirectSource>>>,
    stop: Arc<AtomicBool>,
    stop_notify: Arc<tokio::sync::Notify>,
}

impl CastAudioServer {
    pub async fn start(
        tap: Arc<CastAudioTap>,
        video_tap: Arc<CastVideoTap>,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind((IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))
            .await
            .map_err(|e| format!("failed to bind cast audio server: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("failed to query cast audio server port: {e}"))?
            .port();
        let lan_ip = detect_lan_ipv4();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_notify = Arc::new(tokio::sync::Notify::new());
        let proxy_source: Arc<RwLock<Option<CastDirectSource>>> = Arc::new(RwLock::new(None));
        let (pcm_tx, _) = broadcast::channel::<Arc<Vec<u8>>>(128);

        Self::spawn_pcm_pump(
            Arc::clone(&tap),
            Arc::clone(&video_tap),
            pcm_tx.clone(),
            Arc::clone(&stop),
        );

        let srv_stop = Arc::clone(&stop);
        let srv_stop_notify = Arc::clone(&stop_notify);
        let srv_tap = Arc::clone(&tap);
        let srv_video_tap = Arc::clone(&video_tap);
        let srv_proxy = Arc::clone(&proxy_source);
        tokio::spawn(async move {
            loop {
                if srv_stop.load(Ordering::Relaxed) {
                    break;
                }
                let accept_res = tokio::select! {
                    res = listener.accept() => res,
                    _ = srv_stop_notify.notified() => break,
                };
                let Ok((mut stream, _peer)) = accept_res else {
                    continue;
                };
                let _ = stream.set_nodelay(true);
                let client_tx = pcm_tx.clone();
                let client_tap = Arc::clone(&srv_tap);
                let client_video_tap = Arc::clone(&srv_video_tap);
                let client_proxy = Arc::clone(&srv_proxy);
                let client_stop = Arc::clone(&srv_stop);

                tokio::spawn(async move {
                    let mut req_buf = [0u8; 4096];
                    let n = match tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        stream.read(&mut req_buf),
                    )
                    .await
                    {
                        Ok(Ok(n)) if n > 0 => n,
                        _ => return,
                    };
                    let req = String::from_utf8_lossy(&req_buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let mut parts = first_line.split_whitespace();
                    let method = parts.next().unwrap_or("");
                    let raw_path = parts.next().unwrap_or("");
                    let path = raw_path.split('?').next().unwrap_or(raw_path);

                    if method.eq_ignore_ascii_case("OPTIONS") {
                        let _ = stream
                            .write_all(
                                b"HTTP/1.1 204 No Content\r\n\
                                  Access-Control-Allow-Origin: *\r\n\
                                  Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n\
                                  Access-Control-Allow-Headers: Range\r\n\
                                  Connection: close\r\n\r\n",
                            )
                            .await;
                        return;
                    }

                    if let Some(rest) = path.strip_prefix("/proxy/") {
                        let sub = rest.split_once('/').map(|(_, s)| s).unwrap_or("");
                        let src_opt = client_proxy.read().await.clone();
                        let Some(src) = src_opt else {
                            let _ = stream
                                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                .await;
                            return;
                        };

                        match src {
                            CastDirectSource::Progressive {
                                bytes,
                                content_type,
                                ..
                            } => {
                                write_bytes_response(
                                    &mut stream,
                                    &req,
                                    method,
                                    content_type,
                                    &bytes,
                                )
                                .await;
                            }
                            CastDirectSource::Hls(hls) => {
                                if sub == "playlist.m3u8" {
                                    let durs = hls.segment_durations_ms();
                                    let m3u8 = build_unencrypted_hls_playlist(&durs, hls.is_live());
                                    write_bytes_response(
                                        &mut stream,
                                        &req,
                                        method,
                                        "application/vnd.apple.mpegurl",
                                        m3u8.as_bytes(),
                                    )
                                    .await;
                                } else if sub == "init.mp4" {
                                    let init = hls.init_plain();
                                    write_bytes_response(
                                        &mut stream,
                                        &req,
                                        method,
                                        "video/mp4",
                                        &init,
                                    )
                                    .await;
                                } else if let Some(seg_part) = sub.strip_prefix("seg/") {
                                    let idx_str = seg_part.strip_suffix(".m4s").unwrap_or(seg_part);
                                    if let Ok(idx) = idx_str.parse::<usize>()
                                        && let Some(seg_bytes) = hls.fetch_segment(idx).await
                                    {
                                        write_bytes_response(
                                            &mut stream,
                                            &req,
                                            method,
                                            "video/mp4",
                                            &seg_bytes,
                                        )
                                        .await;
                                        return;
                                    }
                                    let _ = stream
                                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                        .await;
                                } else {
                                    let hdr = concat!(
                                        "HTTP/1.1 200 OK\r\n",
                                        "Content-Type: audio/mp4\r\n",
                                        "Accept-Ranges: none\r\n",
                                        "Access-Control-Allow-Origin: *\r\n",
                                        "transferMode.dlna.org: Streaming\r\n",
                                        "contentFeatures.dlna.org: DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000\r\n",
                                        "Connection: close\r\n\r\n"
                                    );
                                    if stream.write_all(hdr.as_bytes()).await.is_err()
                                        || method.eq_ignore_ascii_case("HEAD")
                                    {
                                        return;
                                    }
                                    let init = hls.init_plain();
                                    if stream.write_all(&init).await.is_err() {
                                        return;
                                    }
                                    let count = hls.segment_durations_ms().len();
                                    for idx in 0..count {
                                        if client_stop.load(Ordering::Relaxed) {
                                            break;
                                        }
                                        let Some(seg) = hls.fetch_segment(idx).await else {
                                            break;
                                        };
                                        if stream.write_all(&seg).await.is_err() {
                                            break;
                                        }
                                    }
                                }
                            }
                            CastDirectSource::DirectUrl { url, .. } => {
                                let hdr = format!(
                                    "HTTP/1.1 302 Found\r\nLocation: {url}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                                );
                                let _ = stream.write_all(hdr.as_bytes()).await;
                            }
                        }
                        return;
                    }

                    if path.starts_with("/stream/") && path.ends_with(".mp4") {
                        let headers = concat!(
                            "HTTP/1.1 200 OK\r\n",
                            "Content-Type: video/mp4\r\n",
                            "Accept-Ranges: none\r\n",
                            "Cache-Control: no-cache, no-store\r\n",
                            "Access-Control-Allow-Origin: *\r\n",
                            "transferMode.dlna.org: Streaming\r\n",
                            "contentFeatures.dlna.org: DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000\r\n",
                            "Connection: close\r\n\r\n"
                        );
                        if stream.write_all(headers.as_bytes()).await.is_err()
                            || method.eq_ignore_ascii_case("HEAD")
                        {
                            return;
                        }
                        let mut rx = client_video_tap.subscribe();
                        let Some(hdr) = client_video_tap
                            .wait_header(std::time::Duration::from_secs(5))
                            .await
                        else {
                            return;
                        };
                        if stream.write_all(&hdr).await.is_err() {
                            return;
                        }
                        while !client_stop.load(Ordering::Relaxed) && client_video_tap.is_active() {
                            match tokio::time::timeout(std::time::Duration::from_secs(4), rx.recv())
                                .await
                            {
                                Ok(Ok(chunk)) => {
                                    if stream.write_all(&chunk).await.is_err() {
                                        break;
                                    }
                                }
                                Ok(Err(broadcast::error::RecvError::Lagged(_))) => continue,
                                Ok(Err(broadcast::error::RecvError::Closed)) => break,
                                Err(_) => continue,
                            }
                        }
                        return;
                    }

                    if path.starts_with("/stream/") {
                        let headers = concat!(
                            "HTTP/1.1 200 OK\r\n",
                            "Content-Type: audio/wav\r\n",
                            "Accept-Ranges: none\r\n",
                            "Cache-Control: no-cache, no-store\r\n",
                            "Access-Control-Allow-Origin: *\r\n",
                            "transferMode.dlna.org: Streaming\r\n",
                            "contentFeatures.dlna.org: DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000\r\n",
                            "Connection: close\r\n\r\n"
                        );
                        if stream.write_all(headers.as_bytes()).await.is_err()
                            || method.eq_ignore_ascii_case("HEAD")
                        {
                            return;
                        }
                        let hdr = build_streaming_wav_header(client_tap.sample_rate());
                        if stream.write_all(&hdr).await.is_err() {
                            return;
                        }
                        client_tap.reset_live_bytes_sent();
                        let preroll = vec![0u8; 65_536];
                        if stream.write_all(&preroll).await.is_err() {
                            return;
                        }
                        client_tap.add_live_bytes_sent(preroll.len() as u64);
                        let mut rx = client_tx.subscribe();
                        while !client_stop.load(Ordering::Relaxed) {
                            match tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
                                .await
                            {
                                Ok(Ok(chunk)) => {
                                    if stream.write_all(&chunk).await.is_err() {
                                        break;
                                    }
                                    client_tap.add_live_bytes_sent(chunk.len() as u64);
                                }
                                Ok(Err(broadcast::error::RecvError::Lagged(_))) => continue,
                                Ok(Err(broadcast::error::RecvError::Closed)) => break,
                                Err(_) => continue,
                            }
                        }
                        return;
                    }

                    let _ = stream
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                });
            }
        });

        Ok(Self {
            port,
            lan_ip,
            proxy_source,
            stop,
            stop_notify,
        })
    }

    fn spawn_pcm_pump(
        tap: Arc<CastAudioTap>,
        video_tap: Arc<CastVideoTap>,
        tx: broadcast::Sender<Arc<Vec<u8>>>,
        stop: Arc<AtomicBool>,
    ) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(15));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut pending = Vec::with_capacity(16_384);
            let mut empty_ticks: u32 = 0;
            loop {
                interval.tick().await;
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                if video_tap.is_active() {
                    pending.clear();
                    empty_ticks = 0;
                    continue;
                }
                if tx.receiver_count() == 0 {
                    pending.clear();
                    let _ = tap.drain_le_bytes(&mut pending, 32_768);
                    pending.clear();
                    empty_ticks = 0;
                    continue;
                }
                let drained = tap.drain_le_bytes(&mut pending, 32_768);
                if drained > 0 {
                    empty_ticks = 0;
                    let sr = tap.sample_rate() as usize;
                    let target_bytes = ((sr * 40) / 1000).max(1024) * 4;
                    if pending.len() >= target_bytes {
                        let chunk = std::mem::take(&mut pending);
                        pending = Vec::with_capacity(target_bytes * 2);
                        let _ = tx.send(Arc::new(chunk));
                    }
                } else {
                    if !pending.is_empty() {
                        let chunk = std::mem::take(&mut pending);
                        let _ = tx.send(Arc::new(chunk));
                    }
                    empty_ticks = empty_ticks.saturating_add(1);
                    if empty_ticks >= 20 && empty_ticks.is_multiple_of(4) {
                        let sr = tap.sample_rate() as usize;
                        let silence_bytes = ((sr * 60) / 1000).max(512) * 4;
                        let _ = tx.send(Arc::new(vec![0u8; silence_bytes]));
                    }
                }
            }
        });
    }

    pub async fn set_proxy_source(&self, source: Option<CastDirectSource>) {
        *self.proxy_source.write().await = source;
    }

    pub async fn resolve_media(
        &self,
        protocol: CastProtocol,
        token: &str,
        force_live_tap: bool,
        use_tv_video: bool,
    ) -> ResolvedCastMedia {
        if use_tv_video && matches!(protocol, CastProtocol::Chromecast | CastProtocol::Dlna) {
            let url = format!("http://{}:{}/stream/{token}.mp4", self.lan_ip, self.port);
            return ResolvedCastMedia {
                url,
                content_type: "video/mp4".to_owned(),
                dlna_protocol_info: "http-get:*:video/mp4:DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000".to_owned(),
                is_live: true,
                uses_live_tap: true,
            };
        }

        if !force_live_tap && let Some(src) = self.proxy_source.read().await.clone() {
            match src {
                CastDirectSource::DirectUrl {
                    url,
                    content_type,
                    is_live,
                } => {
                    let proto_info = format!(
                        "http-get:*:{content_type}:DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
                    );
                    return ResolvedCastMedia {
                        url,
                        content_type,
                        dlna_protocol_info: proto_info,
                        is_live,
                        uses_live_tap: false,
                    };
                }
                CastDirectSource::Progressive {
                    content_type, ext, ..
                } => {
                    let url = format!(
                        "http://{}:{}/proxy/{token}/audio.{ext}",
                        self.lan_ip, self.port
                    );
                    let proto_info = format!(
                        "http-get:*:{content_type}:DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
                    );
                    return ResolvedCastMedia {
                        url,
                        content_type: content_type.to_owned(),
                        dlna_protocol_info: proto_info,
                        is_live: false,
                        uses_live_tap: false,
                    };
                }
                CastDirectSource::Hls(hls) => {
                    let is_live = hls.is_live();
                    if matches!(protocol, CastProtocol::Chromecast | CastProtocol::AirPlay) {
                        let url = format!(
                            "http://{}:{}/proxy/{token}/playlist.m3u8",
                            self.lan_ip, self.port
                        );
                        return ResolvedCastMedia {
                            url,
                            content_type: "application/vnd.apple.mpegurl".to_owned(),
                            dlna_protocol_info: "http-get:*:application/vnd.apple.mpegurl:*"
                                .to_owned(),
                            is_live,
                            uses_live_tap: false,
                        };
                    } else {
                        let url = format!(
                            "http://{}:{}/proxy/{token}/audio.m4a",
                            self.lan_ip, self.port
                        );
                        return ResolvedCastMedia {
                                url,
                                content_type: "audio/mp4".to_owned(),
                                dlna_protocol_info: "http-get:*:audio/mp4:DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000".to_owned(),
                                is_live,
                                uses_live_tap: false,
                            };
                    }
                }
            }
        }

        let url = format!("http://{}:{}/stream/{token}.wav", self.lan_ip, self.port);
        ResolvedCastMedia {
            url,
            content_type: "audio/wav".to_owned(),
            dlna_protocol_info: "http-get:*:audio/wav:DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000".to_owned(),
            is_live: true,
            uses_live_tap: true,
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for CastAudioServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.stop_notify.notify_waiters();
    }
}
