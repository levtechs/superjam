//! The tape: a rolling buffer of the last N minutes of input. Every block written is stamped with the
//! transport position it was played at.
//!
//! Write path (audio callback): [`TapeWriter::write`] does atomic stores into preallocated memory only.
//! No allocation, no locks, no system calls. There is exactly one writer (`TapeWriter` is not `Clone`).
//! Read path (any other thread): [`Tape::read`] copies a range out and then checks that the writer did
//! not overwrite it while copying (seqlock-style validation on the monotonic write counter).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};

/// Transport position of a block: where the song transport was when the block's first sample was
/// captured, in samples on the song timeline, plus whether the transport was running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    /// Tape index (samples since the tape started) of the block's first sample.
    pub tape_index: u64,
    /// Transport position in samples (song timeline) of that sample.
    pub transport: i64,
    pub playing: bool,
    pub len: u32,
}

struct StampSlot {
    tape_index: AtomicU64,
    transport: AtomicI64,
    /// bit 0: playing, bits 1..: block length
    flags: AtomicU32,
}

struct Shared {
    sr: u32,
    samples: Box<[AtomicU32]>,
    stamps: Box<[StampSlot]>,
    /// Total samples ever written (monotonic). Released after the samples it covers.
    written: AtomicU64,
    /// End index of the block currently being written (seqlock "intent"); stored before the samples.
    writing_to: AtomicU64,
    /// Total blocks ever stamped.
    blocks: AtomicU64,
    /// Number of write calls with a block longer than the tape (truncated).
    overruns: AtomicU64,
    armed: AtomicBool,
}

/// Reader side of the tape; cheap to clone and share between threads.
#[derive(Clone)]
pub struct Tape {
    s: Arc<Shared>,
}

/// The single writer, owned by the audio callback.
pub struct TapeWriter {
    s: Arc<Shared>,
    // local copies so the callback does not have to load atomics it owns
    written: u64,
    blocks: u64,
}

/// Creates a tape holding `seconds` of mono audio at `sr`, with room for stamps of blocks as small as
/// `min_block` samples. All memory is allocated here, never in the callback.
pub fn tape(sr: u32, seconds: f64, min_block: usize) -> (TapeWriter, Tape) {
    let cap = ((seconds * sr as f64) as usize).max(1);
    let n_stamps = (cap / min_block.max(1)).max(16) + 16;
    let samples: Box<[AtomicU32]> = (0..cap).map(|_| AtomicU32::new(0)).collect();
    let stamps: Box<[StampSlot]> = (0..n_stamps)
        .map(|_| StampSlot { tape_index: AtomicU64::new(u64::MAX), transport: AtomicI64::new(0), flags: AtomicU32::new(0) })
        .collect();
    let s = Arc::new(Shared {
        sr,
        samples,
        stamps,
        written: AtomicU64::new(0),
        writing_to: AtomicU64::new(0),
        blocks: AtomicU64::new(0),
        overruns: AtomicU64::new(0),
        armed: AtomicBool::new(true),
    });
    (TapeWriter { s: s.clone(), written: 0, blocks: 0 }, Tape { s })
}

impl TapeWriter {
    /// Appends one block. Real-time safe: atomic stores into preallocated memory only.
    #[inline]
    pub fn write(&mut self, block: &[f32], transport: i64, playing: bool) {
        let s = &*self.s;
        let cap = s.samples.len();
        let block = if block.len() > cap {
            s.overruns.fetch_add(1, Ordering::Relaxed);
            &block[block.len() - cap..]
        } else {
            block
        };
        let start = self.written;
        s.writing_to.store(start + block.len() as u64, Ordering::Relaxed);
        std::sync::atomic::fence(Ordering::Release);
        let mut i = (start % cap as u64) as usize;
        for &x in block {
            s.samples[i].store(x.to_bits(), Ordering::Relaxed);
            i += 1;
            if i == cap {
                i = 0;
            }
        }
        let slot = &s.stamps[(self.blocks % s.stamps.len() as u64) as usize];
        // invalidate, fill, publish
        slot.tape_index.store(u64::MAX, Ordering::Relaxed);
        std::sync::atomic::fence(Ordering::Release);
        slot.transport.store(transport, Ordering::Relaxed);
        slot.flags.store(((block.len() as u32) << 1) | playing as u32, Ordering::Relaxed);
        slot.tape_index.store(start, Ordering::Release);
        self.written += block.len() as u64;
        self.blocks += 1;
        s.blocks.store(self.blocks, Ordering::Release);
        s.written.store(self.written, Ordering::Release);
    }

    pub fn written(&self) -> u64 {
        self.written
    }
}

impl Tape {
    pub fn sample_rate(&self) -> u32 {
        self.s.sr
    }
    pub fn capacity(&self) -> usize {
        self.s.samples.len()
    }
    /// Total samples written so far (tape index of the next sample).
    pub fn written(&self) -> u64 {
        self.s.written.load(Ordering::Acquire)
    }
    /// The range of tape indices currently held.
    pub fn available(&self) -> (u64, u64) {
        let w = self.written();
        (w.saturating_sub(self.capacity() as u64), w)
    }
    pub fn overruns(&self) -> u64 {
        self.s.overruns.load(Ordering::Relaxed)
    }
    pub fn set_armed(&self, on: bool) {
        self.s.armed.store(on, Ordering::Relaxed)
    }
    pub fn armed(&self) -> bool {
        self.s.armed.load(Ordering::Relaxed)
    }

    /// Copies tape indices [from, to). Returns `None` if any part is not (or no longer) on the tape,
    /// including the case where the writer overtook the copy while it was running.
    pub fn read(&self, from: u64, to: u64) -> Option<Vec<f32>> {
        let cap = self.capacity() as u64;
        let (lo, hi) = self.available();
        if from < lo || to > hi || from > to {
            return None;
        }
        let mut out = Vec::with_capacity((to - from) as usize);
        for t in from..to {
            out.push(f32::from_bits(self.s.samples[(t % cap) as usize].load(Ordering::Relaxed)));
        }
        std::sync::atomic::fence(Ordering::Acquire);
        // validate: the oldest sample we copied must still be on the tape after the copy
        let w2 = self.s.writing_to.load(Ordering::Relaxed).max(self.written());
        if w2.saturating_sub(cap) > from {
            return None;
        }
        Some(out)
    }

    /// The last `seconds` of the tape (or less if not that much was recorded), with its start index.
    pub fn read_last(&self, seconds: f64) -> (u64, Vec<f32>) {
        loop {
            let (lo, hi) = self.available();
            let n = ((seconds * self.s.sr as f64) as u64).min(hi - lo).min(self.capacity() as u64 * 7 / 8);
            let from = hi - n;
            if let Some(v) = self.read(from, hi) {
                return (from, v);
            }
        }
    }

    /// All valid stamps, oldest first.
    pub fn stamps(&self) -> Vec<Stamp> {
        let nb = self.s.blocks.load(Ordering::Acquire);
        let ns = self.s.stamps.len() as u64;
        let (lo, _) = self.available();
        let mut v = vec![];
        for b in nb.saturating_sub(ns)..nb {
            let slot = &self.s.stamps[(b % ns) as usize];
            let ti = slot.tape_index.load(Ordering::Acquire);
            if ti == u64::MAX || ti < lo {
                continue;
            }
            let transport = slot.transport.load(Ordering::Relaxed);
            let flags = slot.flags.load(Ordering::Relaxed);
            // re-check the slot was not rewritten while reading
            std::sync::atomic::fence(Ordering::Acquire);
            if slot.tape_index.load(Ordering::Acquire) != ti {
                continue;
            }
            v.push(Stamp { tape_index: ti, transport, playing: flags & 1 == 1, len: flags >> 1 });
        }
        v.sort_by_key(|s| s.tape_index);
        v
    }

    /// Transport position (song samples) of a tape index, from the block stamp that contains it.
    /// `None` if the block is gone or the transport was stopped.
    pub fn transport_at(&self, tape_index: u64) -> Option<i64> {
        let st = self.stamps();
        let i = st.partition_point(|s| s.tape_index <= tape_index);
        if i == 0 {
            return None;
        }
        let s = st[i - 1];
        if tape_index >= s.tape_index + s.len as u64 || !s.playing {
            return None;
        }
        Some(s.transport + (tape_index - s.tape_index) as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_stamps() {
        let (mut w, t) = tape(1000, 1.0, 10);
        let block: Vec<f32> = (0..100).map(|i| i as f32).collect();
        for b in 0..25 {
            w.write(&block, 5000 + b * 100, true);
        }
        assert_eq!(t.written(), 2500);
        assert_eq!(t.available(), (1500, 2500));
        assert!(t.read(1000, 1600).is_none());
        let v = t.read(1500, 1600).unwrap();
        assert_eq!(v[0], 0.0);
        assert_eq!(v[99], 99.0);
        assert_eq!(t.transport_at(2450), Some(5000 + 2450));
        assert_eq!(t.transport_at(10), None);
    }

    #[test]
    fn concurrent_reads_are_consistent() {
        // the writer writes a ramp; a reader must never see a torn (non-consecutive) range
        let (mut w, t) = tape(48000, 0.5, 64);
        let stop = Arc::new(AtomicBool::new(false));
        let st = stop.clone();
        let h = std::thread::spawn(move || {
            let mut n = 0u64;
            let mut block = [0f32; 64];
            while !st.load(Ordering::Relaxed) {
                for b in block.iter_mut() {
                    *b = (n % 1_000_000) as f32;
                    n += 1;
                }
                w.write(&block, n as i64, true);
            }
        });
        let mut ok = 0;
        while ok < 200 {
            let (lo, hi) = t.available();
            if hi - lo < 4800 {
                continue;
            }
            if let Some(v) = t.read(hi - 4800, hi) {
                for k in 1..v.len() {
                    let d = v[k] - v[k - 1];
                    assert!(d == 1.0 || v[k] == 0.0, "torn read at {k}: {} -> {}", v[k - 1], v[k]);
                }
                ok += 1;
            }
        }
        stop.store(true, Ordering::Relaxed);
        h.join().unwrap();
    }
}
