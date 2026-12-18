use crate::sing::{DEMUCS_SAMPLE_RATE, DEMUCS_SEGMENT_SAMPLES};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

pub(super) const SING_OVERLAP_FRAMES: usize = (DEMUCS_SAMPLE_RATE as usize) / 2;
pub(super) const SING_MAX_QUEUE_SAMPLES: usize = DEMUCS_SEGMENT_SAMPLES * 2 * 4;
pub(super) const RING_CAPACITY_FRAMES: usize = 1_048_576;
pub(super) const RING_PUSH_BATCH_FRAMES: usize = 2048;
pub(super) const RING_REFILL_MS: u64 = 250;
pub(super) const RING_PAUSED_RECHECK_MS: u64 = 1000;

#[derive(Clone, Copy, Default)]
pub(super) struct StereoFrame {
    pub(super) inst_l: f32,
    pub(super) inst_r: f32,
    pub(super) voc_l: f32,
    pub(super) voc_r: f32,
}

#[repr(align(64))]
struct CachePadded<T>(T);

pub(super) struct SpscFrameRing {
    buf: Box<[std::cell::UnsafeCell<StereoFrame>]>,
    mask: usize,
    read_pos: CachePadded<AtomicUsize>,
    write_pos: CachePadded<AtomicUsize>,
    pub(super) flush_epoch: AtomicU64,
    flush_target: AtomicUsize,
    producer_lock: Mutex<()>,
}

unsafe impl Send for SpscFrameRing {}
unsafe impl Sync for SpscFrameRing {}

impl SpscFrameRing {
    pub(super) fn with_capacity(min_frames: usize) -> Self {
        let cap = min_frames.max(4096).next_power_of_two();
        let mut v = Vec::with_capacity(cap);
        for _ in 0..cap {
            v.push(std::cell::UnsafeCell::new(StereoFrame::default()));
        }
        Self {
            buf: v.into_boxed_slice(),
            mask: cap - 1,
            read_pos: CachePadded(AtomicUsize::new(0)),
            write_pos: CachePadded(AtomicUsize::new(0)),
            flush_epoch: AtomicU64::new(0),
            flush_target: AtomicUsize::new(0),
            producer_lock: Mutex::new(()),
        }
    }

    #[inline]
    pub(super) fn capacity(&self) -> usize {
        self.mask + 1
    }

    #[inline]
    pub(super) fn len(&self) -> usize {
        let w = self.write_pos.0.load(Ordering::Acquire);
        let r = self.read_pos.0.load(Ordering::Acquire);
        let ft = self.flush_target.load(Ordering::Acquire);
        let raw = w.wrapping_sub(r);
        let after_flush = w.wrapping_sub(ft);
        if after_flush <= raw { after_flush } else { raw }
    }

    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub(super) fn is_full(&self) -> bool {
        let w = self.write_pos.0.load(Ordering::Acquire);
        let r = self.read_pos.0.load(Ordering::Acquire);
        w.wrapping_sub(r) >= self.capacity()
    }

    pub(super) fn clear(&self) {
        let _guard = self.producer_lock.lock();
        let w = self.write_pos.0.load(Ordering::Relaxed);
        self.flush_target.store(w, Ordering::Release);
        self.flush_epoch.fetch_add(1, Ordering::Release);
    }

    pub(super) fn push_stereo_interleaved(&self, stereo: &[f32]) -> usize {
        let total = stereo.len() / 2;
        if total == 0 {
            return 0;
        }
        let _guard = self.producer_lock.lock();
        let cap = self.capacity();
        let w = self.write_pos.0.load(Ordering::Relaxed);
        let r = self.read_pos.0.load(Ordering::Acquire);
        let used = w.wrapping_sub(r);
        let free = cap.saturating_sub(used);
        let take = total.min(free);
        if take == 0 {
            return 0;
        }
        let start = w & self.mask;
        let first = (cap - start).min(take);
        let base_ptr = self.buf.as_ptr() as *mut StereoFrame;
        // SAFETY: `[w, w + take)` is disjoint from consumer `[r, w)` and split at `cap`.
        unsafe {
            for i in 0..first {
                let idx = i * 2;
                *base_ptr.add(start + i) = StereoFrame {
                    inst_l: *stereo.get_unchecked(idx),
                    inst_r: *stereo.get_unchecked(idx + 1),
                    voc_l: 0.0,
                    voc_r: 0.0,
                };
            }
            let rem = take - first;
            for i in 0..rem {
                let idx = (first + i) * 2;
                *base_ptr.add(i) = StereoFrame {
                    inst_l: *stereo.get_unchecked(idx),
                    inst_r: *stereo.get_unchecked(idx + 1),
                    voc_l: 0.0,
                    voc_r: 0.0,
                };
            }
        }
        self.write_pos
            .0
            .store(w.wrapping_add(take), Ordering::Release);
        take
    }

    pub(super) fn push_frames_slice(&self, frames: &[StereoFrame]) -> usize {
        if frames.is_empty() {
            return 0;
        }
        let _guard = self.producer_lock.lock();
        let cap = self.capacity();
        let w = self.write_pos.0.load(Ordering::Relaxed);
        let r = self.read_pos.0.load(Ordering::Acquire);
        let used = w.wrapping_sub(r);
        let free = cap.saturating_sub(used);
        let take = frames.len().min(free);
        if take == 0 {
            return 0;
        }
        let start = w & self.mask;
        let first = (cap - start).min(take);
        let rem = take - first;
        let base_ptr = self.buf.as_ptr() as *mut StereoFrame;
        // SAFETY: Contiguous slices in `[w, w + take)` are disjoint from consumer `[r, w)`.
        unsafe {
            std::ptr::copy_nonoverlapping(frames.as_ptr(), base_ptr.add(start), first);
            if rem > 0 {
                std::ptr::copy_nonoverlapping(frames.as_ptr().add(first), base_ptr, rem);
            }
        }
        self.write_pos
            .0
            .store(w.wrapping_add(take), Ordering::Release);
        take
    }

    #[inline]
    pub(super) fn stream_start_flush_epoch(&self) -> u64 {
        // Start behind the current epoch so the first pop applies any flush queued before this stream was built.
        self.flush_epoch.load(Ordering::Acquire).wrapping_sub(1)
    }

    #[inline]
    pub(super) fn apply_flush(&self, local_flush_epoch: &mut u64) {
        let fe = self.flush_epoch.load(Ordering::Acquire);
        if fe != *local_flush_epoch {
            *local_flush_epoch = fe;
            let r = self.read_pos.0.load(Ordering::Relaxed);
            let w = self.write_pos.0.load(Ordering::Acquire);
            let target = self.flush_target.load(Ordering::Acquire);
            if target.wrapping_sub(r) <= w.wrapping_sub(r) {
                self.read_pos.0.store(target, Ordering::Release);
            }
        }
    }

    #[inline]
    pub(super) fn pop_into(&self, dst: &mut [StereoFrame], local_flush_epoch: &mut u64) -> usize {
        self.apply_flush(local_flush_epoch);
        let r = self.read_pos.0.load(Ordering::Relaxed);
        let w = self.write_pos.0.load(Ordering::Acquire);
        let avail = w.wrapping_sub(r);
        let take = avail.min(dst.len());
        if take == 0 {
            return 0;
        }
        let cap = self.capacity();
        let start = r & self.mask;
        let first = (cap - start).min(take);
        let rem = take - first;
        let base_ptr = self.buf.as_ptr() as *const StereoFrame;
        // SAFETY: Contiguous slices in `[r, r + take)` were published with Release by producer.
        unsafe {
            std::ptr::copy_nonoverlapping(base_ptr.add(start), dst.as_mut_ptr(), first);
            if rem > 0 {
                std::ptr::copy_nonoverlapping(base_ptr, dst.as_mut_ptr().add(first), rem);
            }
        }
        self.read_pos
            .0
            .store(r.wrapping_add(take), Ordering::Release);
        take
    }

    #[inline]
    pub(super) fn staged_bounds(&self) -> (usize, usize) {
        let w = self.write_pos.0.load(Ordering::Relaxed);
        let r = self.read_pos.0.load(Ordering::Acquire);
        let ft = self.flush_target.load(Ordering::Relaxed);
        let start = if w.wrapping_sub(ft) <= w.wrapping_sub(r) {
            ft
        } else {
            r
        };
        (start, w.wrapping_sub(start))
    }

    pub(super) fn trim_leading_silence_staged(&self, max_frames: usize, threshold: f32) -> usize {
        let _guard = self.producer_lock.lock();
        let (start, avail) = self.staged_bounds();
        let limit = avail.min(max_frames);
        let mut trimmed = 0usize;
        while trimmed < limit {
            let slot = start.wrapping_add(trimmed) & self.mask;
            // SAFETY: Ring is inactive (`next_ready == false`) and `producer_lock` is held.
            let f = unsafe { *self.buf[slot].get() };
            if (f.inst_l + f.voc_l).abs() > threshold || (f.inst_r + f.voc_r).abs() > threshold {
                break;
            }
            trimmed += 1;
        }
        if trimmed > 0 {
            self.flush_target
                .store(start.wrapping_add(trimmed), Ordering::Release);
            self.flush_epoch.fetch_add(1, Ordering::Release);
        }
        trimmed
    }

    pub(super) fn intro_rms_staged(&self, frames: usize) -> f32 {
        let _guard = self.producer_lock.lock();
        let (start, avail) = self.staged_bounds();
        let n = avail.min(frames);
        if n == 0 {
            return 0.0;
        }
        let mut sum = 0.0f64;
        for i in 0..n {
            let slot = start.wrapping_add(i) & self.mask;
            // SAFETY: Ring is inactive (`next_ready == false`) and `producer_lock` is held.
            let f = unsafe { *self.buf[slot].get() };
            let l = f64::from(f.inst_l + f.voc_l);
            let r = f64::from(f.inst_r + f.voc_r);
            sum += l * l + r * r;
        }
        (sum / ((n * 2) as f64)).sqrt() as f32
    }
}

/// Callers change the state their `keep_waiting` closure reads, then call `wake()`; the lock makes
/// that wake impossible to miss. The CPAL consumer does not call `wake()`, so the timeout bounds
/// how late a parked decoder notices a drain.
pub(super) struct RingSpaceGate {
    lock: Mutex<()>,
    cv: Condvar,
}

impl RingSpaceGate {
    pub(super) fn new() -> Self {
        Self {
            lock: Mutex::new(()),
            cv: Condvar::new(),
        }
    }

    pub(super) fn wake(&self) {
        let guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.cv.notify_all();
        drop(guard);
    }

    pub(super) fn park_while(
        &self,
        mut keep_waiting: impl FnMut() -> bool,
        timeout: impl Fn() -> Duration,
    ) {
        let mut guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        while keep_waiting() {
            guard = match self.cv.wait_timeout(guard, timeout()) {
                Ok((g, _)) => g,
                Err(e) => e.into_inner().0,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn gate_blocks_while_full() {
        let ring = SpscFrameRing::with_capacity(8192);
        assert_eq!(ring.push_stereo_interleaved(&vec![0.0f32; 12000]), 6000);
        let gate = RingSpaceGate::new();
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                gate.park_while(|| ring.len() > 4000, || Duration::from_secs(10));
                let _ = tx.send(());
            });
            assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
            let mut buf = vec![StereoFrame::default(); 2000];
            let mut epoch = 0u64;
            ring.pop_into(&mut buf, &mut epoch);
            gate.wake();
        });
    }

    #[test]
    fn gate_rechecks_after_drain() {
        let ring = SpscFrameRing::with_capacity(8192);
        assert_eq!(ring.push_stereo_interleaved(&vec![0.0f32; 12000]), 6000);
        let gate = RingSpaceGate::new();
        let (tx, rx) = mpsc::channel();
        let mut buf = vec![StereoFrame::default(); 2000];
        let mut epoch = 0u64;
        std::thread::scope(|scope| {
            scope.spawn(|| {
                gate.park_while(|| ring.len() > 4000, || Duration::from_millis(250));
                let _ = tx.send(());
            });
            ring.pop_into(&mut buf, &mut epoch);
            rx.recv_timeout(Duration::from_secs(1))
                .expect("waiter returns within 1 s");
        });
    }

    #[test]
    fn fresh_stream_skips_samples_flushed_before_it_was_built() {
        let ring = SpscFrameRing::with_capacity(8192);
        let old: Vec<f32> = (0..100).flat_map(|i| [i as f32, i as f32]).collect();
        assert_eq!(ring.push_stereo_interleaved(&old), 100);
        ring.clear();
        let new: Vec<f32> = (100..200).flat_map(|i| [i as f32, i as f32]).collect();
        assert_eq!(ring.push_stereo_interleaved(&new), 100);

        let mut local_epoch = ring.stream_start_flush_epoch();
        let mut buf = vec![StereoFrame::default(); 10];
        assert_eq!(ring.pop_into(&mut buf, &mut local_epoch), 10);
        assert_eq!(buf[0].inst_l, 100.0);
    }

    #[test]
    fn gate_wakes_on_cancel() {
        let ring = SpscFrameRing::with_capacity(8192);
        assert_eq!(ring.push_stereo_interleaved(&vec![0.0f32; 12000]), 6000);
        let gate = RingSpaceGate::new();
        let cancel = AtomicBool::new(false);
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                gate.park_while(
                    || !cancel.load(Ordering::SeqCst) && ring.len() > 4000,
                    || Duration::from_secs(10),
                );
                let _ = tx.send(());
            });
            cancel.store(true, Ordering::SeqCst);
            gate.wake();
            rx.recv_timeout(Duration::from_millis(500))
                .expect("waiter returns within 500 ms");
        });
    }
}
