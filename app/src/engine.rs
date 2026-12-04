//! The part that runs in the audio callback. It owns the mixer, takes changes
//! from the window through a lock-free queue, and never allocates, locks or
//! frees memory: anything it is finished with goes back to the window to drop.

use render::mix::Mix;
use render::sources::SOURCES;
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

/// Most blocks the window can show a load for.
pub const MAX_BLOCKS: usize = 96;
const CHUNK: usize = 1024;
/// Most live input that may wait to be heard, in frames. More is dropped, so
/// the delay between playing and hearing cannot grow.
const BACKLOG: usize = 384;
/// Frames of live input that must be waiting before reading starts.
const CUSHION: usize = 64;
const N: usize = SOURCES.len();
/// How much playing the tape remembers.
pub const TAPE_SECONDS: f64 = 600.0;

/// A change for the audio thread.
/// Most of the song's own tracks and buses whose mute, solo and level are heard at once (the rest wait for the
/// next mix).
pub const MAX_FREE: usize = 64;

pub enum Msg {
    /// Go round this stretch (start, end in frames), or play everything with `None`.
    /// `stop_at_end`: with no range, stop when the end is reached (a song), instead of going round.
    Range { range: Option<(usize, usize)>, stop_at_end: bool },
    /// A whole new mixer. The old one is faded out and handed back.
    Swap(Box<Mix>),
    Slider { chain: u8, block: u8, value: f32 },
    Opt { chain: u8, block: u8, option: u8, value: f32 },
    Levels { gain: [f32; N], audible: [bool; N], drums: f32, master: f32, pan: [(f32, f32); N], drums_pan: (f32, f32) },
    /// The gain of each of the song's own tracks and buses now, in the order of the newest mixer's `free`
    /// (see `render::mix::FreeStem::gain`). Heard within one buffer.
    FreeGains([[f32; 2]; MAX_FREE]),
    Play(bool),
    /// Jump to a place in the loop, in frames.
    Seek(usize),
    /// Start listening to live input. It is heard through a lane's chain and
    /// written to the tape whether or not the loop is playing.
    LiveOn(Consumer<f32>),
    LiveOff,
    /// Whether the live input is heard (it is remembered on the tape either way).
    Hear(bool),
    /// Which source the live playing goes into (a place in `SOURCES`), and
    /// whether it sounds on top of what the loop has there or in its place.
    LiveLane { lane: u8, adds: bool },
    /// One note to hear at once, over whatever plays (a note placed or a key clicked in the editor).
    /// It replaces the one still sounding.
    Preview(Box<Voice>),
}

/// A short sound already made, at the engine's rate.
pub struct Voice {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

/// Things the audio thread no longer needs, sent back to be dropped elsewhere.
pub enum Trash {
    Mix(Box<Mix>),
    Input(Consumer<f32>),
    Voice(Box<Voice>),
}

/// What the audio thread tells the window. All plain numbers.
pub struct Shared {
    /// Playhead, in frames from the start of the loop.
    pub pos: AtomicUsize,
    /// Loudest sample since the window last looked, left and right.
    pub peak: [AtomicU32; 2],
    pub playing: AtomicBool,
    /// Playing has reached the end of what is made so far and waits there.
    pub waiting: AtomicBool,
    /// Samples the safety limiter had to hold back since the last swap.
    pub limiter_hits: AtomicU64,
    /// Share of real time each block uses on average, in mixer order.
    pub load: [AtomicU32; MAX_BLOCKS],
    /// Worst share of real time each block has used.
    pub worst: [AtomicU32; MAX_BLOCKS],
    /// 0 fine, 1 not a number, 2 crashed, 3 too slow.
    pub fault: [AtomicU8; MAX_BLOCKS],
    /// Worst share of its deadline a whole callback used since last read.
    pub callback_load: AtomicU32,
    /// Callbacks that ran with no live input ready.
    pub input_gaps: AtomicU64,
    /// Loudest live input sample since the window last looked.
    pub input_peak: AtomicU32,
    /// Frames the sound card asked for last time, and how often it has asked.
    pub buffer: AtomicU32,
    pub callbacks: AtomicU64,
    /// Longest wait between two asks, in millionths of a second.
    pub longest_gap_us: AtomicU32,
    /// Times the sound card reported that it ran dry or overflowed.
    pub xruns: AtomicU64,
    /// Times playing stopped by itself at the end of the song.
    pub ends: AtomicU64,
    /// How long after a callback its sound comes out of the speakers, as the sound card reports it
    /// (millionths of a second; 0 until a real device has run).
    pub out_latency_us: AtomicU32,
}

impl Shared {
    fn new() -> Self {
        Self {
            pos: AtomicUsize::new(0),
            peak: [AtomicU32::new(0), AtomicU32::new(0)],
            playing: AtomicBool::new(false),
            waiting: AtomicBool::new(false),
            limiter_hits: AtomicU64::new(0),
            load: std::array::from_fn(|_| AtomicU32::new(0)),
            worst: std::array::from_fn(|_| AtomicU32::new(0)),
            fault: std::array::from_fn(|_| AtomicU8::new(0)),
            callback_load: AtomicU32::new(0),
            input_gaps: AtomicU64::new(0),
            input_peak: AtomicU32::new(0),
            buffer: AtomicU32::new(0),
            callbacks: AtomicU64::new(0),
            longest_gap_us: AtomicU32::new(0),
            xruns: AtomicU64::new(0),
            ends: AtomicU64::new(0),
            out_latency_us: AtomicU32::new(0),
        }
    }

    /// Takes the peak since the last call.
    pub fn take_peak(&self) -> [f32; 2] {
        [f32::from_bits(self.peak[0].swap(0, Relaxed)), f32::from_bits(self.peak[1].swap(0, Relaxed))]
    }
}

/// The window's end of the queues.
pub struct Remote {
    pub tx: Producer<Msg>,
    pub trash: Consumer<Trash>,
    pub shared: Arc<Shared>,
    pub rate: u32,
    /// Everything played into the live input lately, with where the loop was
    /// at each moment.
    pub tape: capture::tape::Tape,
}

impl Remote {
    /// Sends a change. Returns false when the queue is full (the audio thread
    /// is not running); the caller can try again on the next frame.
    pub fn send(&mut self, m: Msg) -> Result<(), Msg> {
        self.tx.push(m).map_err(|rtrb::PushError::Full(m)| m)
    }

    /// Drops what the audio thread handed back. Call once a frame.
    pub fn empty_trash(&mut self) {
        while self.trash.pop().is_ok() {}
    }
}

impl Core {
    /// Puts earlier playing on the tape, as if it had just been played (with the loop stopped). Only on the
    /// window's thread, before this core goes to the audio thread.
    pub fn prefill_tape(&mut self, samples: &[f32]) {
        for c in samples.chunks(4096) {
            self.tape.write(c, 0, false);
        }
    }
}

pub struct Core {
    cur: Option<Box<Mix>>,
    next: Option<Box<Mix>>,
    /// A mixer that arrived while a fade was running; it starts when that fade ends.
    pending: Option<Box<Mix>>,
    /// A jump asked for while the loop sounds: the loop fades out first.
    pending_seek: Option<usize>,
    range: Option<(usize, usize)>,
    stop_at_end: bool,
    /// Live input is read only once a small cushion has built up.
    primed: bool,
    in_min: usize,
    in_since: usize,
    fade: usize,
    fade_len: usize,
    rx: Consumer<Msg>,
    trash: Producer<Trash>,
    /// Something that could not be handed back yet because the queue was full.
    held: Option<Trash>,
    play: bool,
    play_gain: f32,
    play_step: f32,
    live: Option<Consumer<f32>>,
    hear: bool,
    live_lane: usize,
    live_adds: bool,
    tape: capture::tape::TapeWriter,
    l: Vec<f32>,
    r: Vec<f32>,
    l2: Vec<f32>,
    r2: Vec<f32>,
    input: Vec<f32>,
    shared: Arc<Shared>,
    rate: u32,
    /// Do all the work but send silence to the sound card. For trying the
    /// real device without making a sound.
    pub silent: bool,
    last_call: Option<std::time::Instant>,
    voice: Option<Box<Voice>>,
    voice_at: usize,
}

/// Makes the audio side and the window's handle to it.
pub fn new(rate: u32) -> (Core, Remote) {
    let (tx, rx) = RingBuffer::new(4096);
    let (trash_tx, trash_rx) = RingBuffer::new(64);
    let shared = Arc::new(Shared::new());
    let (tape_w, tape) = capture::tape::tape(rate, TAPE_SECONDS, 32);
    let core = Core {
        cur: None,
        next: None,
        pending: None,
        pending_seek: None,
        range: None,
        stop_at_end: false,
        primed: false,
        in_min: usize::MAX,
        in_since: 0,
        fade: 0,
        fade_len: (rate as f32 * 0.03) as usize,
        rx,
        trash: trash_tx,
        held: None,
        play: false,
        play_gain: 0.0,
        play_step: 1.0 / (rate as f32 * 0.008),
        live: None,
        hear: true,
        live_lane: SOURCES.iter().position(|s| *s == "guitar").unwrap_or(0),
        live_adds: false,
        tape: tape_w,
        l: vec![0.0; CHUNK],
        r: vec![0.0; CHUNK],
        l2: vec![0.0; CHUNK],
        r2: vec![0.0; CHUNK],
        input: vec![0.0; CHUNK],
        shared: shared.clone(),
        rate,
        silent: false,
        last_call: None,
        voice: None,
        voice_at: 0,
    };
    (core, Remote { tx, trash: trash_rx, shared, rate, tape })
}

impl Core {
    fn discard(&mut self, t: Trash) {
        if self.held.is_some() {
            // The window has stopped collecting. Leaking is the only choice
            // that never blocks; it cannot happen while the window runs.
            std::mem::forget(t);
            return;
        }
        if let Err(rtrb::PushError::Full(t)) = self.trash.push(t) {
            self.held = Some(t);
        }
    }

    /// The mixer that changes belong to: the one fading in, if any. Places in
    /// a chain mean something different in the one fading out.
    fn newest(&mut self) -> Option<&mut Box<Mix>> {
        if self.pending.is_some() {
            return self.pending.as_mut();
        }
        match self.next.as_mut() {
            Some(n) => Some(n),
            None => self.cur.as_mut(),
        }
    }

    fn seek_now(&mut self, pos: usize) {
        for m in [self.cur.as_mut(), self.next.as_mut(), self.pending.as_mut()].into_iter().flatten() {
            m.pos = pos % m.loops.frames.max(1);
        }
    }

    fn take(&mut self) {
        if let Some(t) = self.held.take() {
            if let Err(rtrb::PushError::Full(t)) = self.trash.push(t) {
                self.held = Some(t);
            }
        }
        while let Ok(m) = self.rx.pop() {
            match m {
                Msg::Range { range, stop_at_end } => {
                    self.range = range;
                    self.stop_at_end = stop_at_end;
                    for m in [self.cur.as_mut(), self.next.as_mut(), self.pending.as_mut()].into_iter().flatten() {
                        m.set_range(range);
                        m.stop_at_end = stop_at_end;
                    }
                }
                Msg::Swap(mut mix) => {
                    mix.set_realtime();
                    mix.set_range(self.range);
                    mix.stop_at_end = self.stop_at_end;
                    if self.next.is_some() {
                        // A fade is running. Cutting it short would click, so
                        // this one waits for it; a newer one replaces a waiting one.
                        if let Some(p) = self.pending.replace(mix) {
                            self.discard(Trash::Mix(p));
                        }
                    } else {
                        match &self.cur {
                            Some(c) => {
                                mix.pos = c.pos % mix.loops.frames.max(1);
                                mix.loop_gain = c.loop_gain;
                                mix.band = c.band;
                                self.next = Some(mix);
                                self.fade = 0;
                            }
                            None => {
                                mix.loop_gain = if self.play { 1.0 } else { 0.0 };
                                self.cur = Some(mix);
                            }
                        }
                    }
                }
                Msg::Slider { chain, block, value } => {
                    if let Some(b) = self.newest().and_then(|m| m.chain_at(chain as usize)).and_then(|c| c.blocks.get_mut(block as usize)) {
                        b.set_slider(value);
                    }
                }
                Msg::Opt { chain, block, option, value } => {
                    if let Some(b) = self.newest().and_then(|m| m.chain_at(chain as usize)).and_then(|c| c.blocks.get_mut(block as usize)) {
                        b.set_option_at(option as usize, value);
                    }
                }
                Msg::Levels { gain, audible, drums, master, pan, drums_pan } => {
                    if let Some(m) = self.newest().filter(|m| !m.fixed) {
                        m.set_levels(gain, audible);
                        m.set_group_levels(drums, master);
                        m.set_pans(pan, drums_pan);
                    }
                }
                Msg::FreeGains(g) => {
                    if let Some(m) = self.newest().filter(|m| !m.fixed) {
                        m.set_free_gains(&g);
                    }
                }
                Msg::Play(on) => self.play = on,
                Msg::Seek(pos) => {
                    let sounding = self.play && self.cur.as_ref().map(|c| c.loop_gain > 0.0).unwrap_or(false);
                    if sounding {
                        self.pending_seek = Some(pos);
                    } else {
                        self.pending_seek = None;
                        self.seek_now(pos);
                    }
                }
                Msg::LiveOn(c) => {
                    self.primed = false;
                    self.in_min = usize::MAX;
                    self.in_since = 0;
                    if let Some(old) = self.live.replace(c) {
                        self.discard(Trash::Input(old));
                    }
                }
                Msg::Hear(on) => self.hear = on,
                Msg::LiveOff => {
                    if let Some(old) = self.live.take() {
                        self.discard(Trash::Input(old));
                    }
                }
                Msg::LiveLane { lane, adds } => {
                    self.live_lane = (lane as usize).min(N - 1);
                    self.live_adds = adds;
                }
                Msg::Preview(v) => {
                    if let Some(old) = self.voice.replace(v) {
                        self.discard(Trash::Voice(old));
                    }
                    self.voice_at = 0;
                }
            }
        }
    }

    /// Fills an interleaved output buffer. This is the audio callback.
    pub fn fill(&mut self, out: &mut [f32], channels: usize) {
        let started = std::time::Instant::now();
        if let Some(last) = self.last_call.replace(started) {
            self.shared.longest_gap_us.fetch_max(started.duration_since(last).as_micros().min(u32::MAX as u128) as u32, Relaxed);
        }
        self.take();
        let channels = channels.max(1);
        let frames = out.len() / channels;
        self.shared.buffer.store(frames as u32, Relaxed);
        self.shared.callbacks.fetch_add(1, Relaxed);
        let mut peak = [0.0f32; 2];
        let mut at = 0;
        while at < frames {
            let n = (frames - at).min(CHUNK);
            self.chunk(n);
            self.add_voice(n);
            for k in 0..n {
                let (a, b) = (self.l[k], self.r[k]);
                peak[0] = peak[0].max(a.abs());
                peak[1] = peak[1].max(b.abs());
                let o = &mut out[(at + k) * channels..(at + k + 1) * channels];
                if channels == 1 {
                    o[0] = 0.5 * (a + b);
                } else {
                    o[0] = a;
                    o[1] = b;
                    for x in &mut o[2..] {
                        *x = 0.0;
                    }
                }
            }
            at += n;
        }
        let sh = &self.shared;
        sh.peak[0].fetch_max(peak[0].to_bits(), Relaxed);
        sh.peak[1].fetch_max(peak[1].to_bits(), Relaxed);
        sh.playing.store(self.play, Relaxed);
        sh.waiting.store(self.play && self.cur.as_ref().is_some_and(|m| m.waiting()), Relaxed);
        if let Some(m) = self.cur.as_mut() {
            sh.pos.store(m.pos, Relaxed);
            sh.limiter_hits.store(m.limiter.hits, Relaxed);
            for (i, b) in m.blocks_mut().enumerate().take(MAX_BLOCKS) {
                sh.load[i].store(b.mean_load().to_bits(), Relaxed);
                sh.worst[i].store(b.peak_load.to_bits(), Relaxed);
                sh.fault[i].store(
                    match b.fault {
                        None => 0,
                        Some(pedal::block::Fault::NotANumber) => 1,
                        Some(pedal::block::Fault::Trap) => 2,
                        Some(pedal::block::Fault::TooSlow) => 3,
                    },
                    Relaxed,
                );
            }
        }
        if self.silent {
            out.fill(0.0);
        }
        if frames > 0 {
            let share = started.elapsed().as_secs_f32() / (frames as f32 / self.rate as f32);
            sh.callback_load.fetch_max(share.to_bits(), Relaxed);
        }
    }

    /// Adds the next `n` frames of the previewed note, if one sounds, and hands it back once it is done.
    fn add_voice(&mut self, n: usize) {
        let Some(v) = self.voice.as_ref() else { return };
        let at = self.voice_at;
        let m = v.l.len().min(v.r.len()).saturating_sub(at).min(n);
        for k in 0..m {
            self.l[k] += v.l[at + k];
            self.r[k] += v.r[at + k];
        }
        self.voice_at += m;
        if m < n {
            if let Some(old) = self.voice.take() {
                self.discard(Trash::Voice(old));
            }
        }
    }

    /// Produces `n` frames (at most `CHUNK`) into `self.l` and `self.r`.
    fn chunk(&mut self, n: usize) {
        // Live input comes first: it goes on the tape whether or not the loop
        // is playing, so nothing played is lost.
        let live = match self.live.as_mut() {
            Some(c) => {
                // Reading starts, and starts again after a gap, only once a
                // small cushion has built up: otherwise ordinary jitter between
                // the two devices gives gap after gap.
                if !self.primed && c.slots() >= n + CUSHION {
                    self.primed = true;
                }
                let have = if self.primed { c.slots().min(n) } else { 0 };
                if self.primed && have < n {
                    self.shared.input_gaps.fetch_add(1, Relaxed);
                    self.primed = false;
                }
                // Keep the newest sound: the gap goes at the start.
                self.input[..n - have].fill(0.0);
                let mut peak = 0.0f32;
                for x in &mut self.input[n - have..n] {
                    *x = c.pop().unwrap_or(0.0);
                    peak = peak.max(x.abs());
                }
                self.shared.input_peak.fetch_max(peak.to_bits(), Relaxed);
                // Input that has stayed piled up for a quarter second is dropped
                // so delay stays short. A device that hands over large buffers
                // fills and empties between checks; only what never drains goes.
                self.in_min = self.in_min.min(c.slots());
                self.in_since += n;
                if self.in_since >= self.rate as usize / 4 {
                    let extra = self.in_min.saturating_sub(BACKLOG);
                    for _ in 0..extra {
                        let _ = c.pop();
                    }
                    self.in_min = usize::MAX;
                    self.in_since = 0;
                }
                let pos = self.cur.as_ref().map(|m| m.pos as i64).unwrap_or(0);
                self.tape.write(&self.input[..n], pos, self.play);
                true
            }
            None => false,
        };
        // With live input on, the output stays open while stopped so the
        // player hears the instrument; the loop itself fades inside the mixer.
        // Not heard (laptop microphone next to its speakers): the tape still gets it.
        let live = live && self.hear;
        let open = self.play || live;
        let silent = !open && self.play_gain <= 0.0;
        if self.cur.as_ref().map(|c| c.ended).unwrap_or(false) {
            // The song played to its end: stop there, back at the start.
            self.play = false;
            self.shared.playing.store(false, Relaxed);
            self.shared.ends.fetch_add(1, Relaxed);
            for m in [self.cur.as_mut(), self.next.as_mut(), self.pending.as_mut()].into_iter().flatten() {
                m.ended = false;
            }
        }
        let mut loop_target = if self.play { 1.0 } else { 0.0 };
        // A jump while the loop sounds: fade the loop out, move, fade back in.
        if let Some(p) = self.pending_seek {
            if self.cur.as_ref().map(|c| c.loop_gain <= 0.0).unwrap_or(true) {
                self.seek_now(p);
                self.pending_seek = None;
            } else {
                loop_target = 0.0;
            }
        }
        let (lane, adds) = (self.live_lane, self.live_adds);
        let Some(cur) = self.cur.as_mut().filter(|_| !silent) else {
            self.l[..n].fill(0.0);
            self.r[..n].fill(0.0);
            // A waiting mixer can take over without a fade while nothing sounds.
            let newest = match self.pending.take() {
                Some(p) => {
                    if let Some(skipped) = self.next.take() {
                        self.discard(Trash::Mix(skipped));
                    }
                    Some(p)
                }
                None => self.next.take(),
            };
            if let Some(mut nx) = newest {
                nx.loop_gain = 0.0;
                if let Some(c) = self.cur.as_ref() {
                    nx.pos = c.pos % nx.loops.frames.max(1);
                    nx.band = c.band;
                }
                if let Some(old) = self.cur.replace(nx) {
                    self.discard(Trash::Mix(old));
                }
            }
            return;
        };
        cur.loop_target = loop_target;
        cur.live_lane = lane;
        cur.live_adds = adds;
        if let Some(nx) = self.next.as_mut() {
            nx.loop_target = loop_target;
            nx.live_lane = lane;
            nx.live_adds = adds;
        }
        let input = if live { Some(&self.input[..n]) } else { None };
        cur.process(&mut self.l[..n], &mut self.r[..n], input, None);
        if let Some(nx) = self.next.as_mut() {
            nx.process(&mut self.l2[..n], &mut self.r2[..n], input, None);
            let len = self.fade_len.max(1) as f32;
            for k in 0..n {
                let t = ((self.fade + k) as f32 / len).min(1.0);
                self.l[k] += (self.l2[k] - self.l[k]) * t;
                self.r[k] += (self.r2[k] - self.r[k]) * t;
            }
            self.fade += n;
            if self.fade >= self.fade_len {
                let nx = self.next.take().unwrap();
                if let Some(old) = self.cur.replace(nx) {
                    self.discard(Trash::Mix(old));
                }
                // One that arrived during this fade starts its own now.
                if let Some(mut p) = self.pending.take() {
                    if let Some(c) = self.cur.as_ref() {
                        p.pos = c.pos % p.loops.frames.max(1);
                        p.loop_gain = c.loop_gain;
                        p.band = c.band;
                    }
                    self.next = Some(p);
                    self.fade = 0;
                }
            }
        }
        let target = if open { 1.0 } else { 0.0 };
        if self.play_gain != target || target != 1.0 {
            for k in 0..n {
                if self.play_gain < target {
                    self.play_gain = (self.play_gain + self.play_step).min(1.0);
                } else if self.play_gain > target {
                    self.play_gain = (self.play_gain - self.play_step).max(0.0);
                }
                self.l[k] *= self.play_gain;
                self.r[k] *= self.play_gain;
            }
        }
    }
}

/// The sound card connection. Dropping it stops the sound.
pub struct Output {
    _stream: cpal::Stream,
    pub device: String,
    /// The rate the device itself runs at. When it is not the engine's, the sound is converted on the way out.
    pub device_rate: u32,
    /// The engine, which the device's callback plays. Taken back (the callback then plays silence) to move the
    /// sound to another device without stopping the song.
    core: Arc<std::sync::Mutex<Option<Core>>>,
}

impl Output {
    /// The engine, taken out of this output so it can play somewhere else; this output goes quiet.
    pub fn take_core(&self) -> Option<Core> {
        self.core.lock().ok()?.take()
    }
}

/// The name of the output the Mac itself would use now.
pub fn default_output_name() -> Option<String> {
    use cpal::traits::HostTrait;
    cpal::default_host().default_output_device().map(|d| device_name(&d))
}

/// Opens the default output at `rate` and plays `core` through it.
/// The sound devices there are, by name, with the ones the Mac would use by itself.
#[derive(Clone, Default, Debug)]
pub struct Devices {
    pub outputs: Vec<String>,
    /// Name and how many channels it has.
    pub inputs: Vec<(String, usize)>,
    pub default_output: Option<String>,
    pub default_input: Option<String>,
}

/// Lists the sound devices. Opens nothing, so macOS asks no permission.
pub fn devices() -> Devices {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    let mut d = Devices { default_output: host.default_output_device().map(|x| device_name(&x)), default_input: host.default_input_device().map(|x| device_name(&x)), ..Default::default() };
    if let Ok(list) = host.output_devices() {
        for x in list {
            let n = device_name(&x);
            if !d.outputs.contains(&n) {
                d.outputs.push(n);
            }
        }
    }
    if let Ok(list) = host.input_devices() {
        for x in list {
            let n = device_name(&x);
            let ch = x.supported_input_configs().map(|c| c.map(|c| c.channels() as usize).max().unwrap_or(1)).unwrap_or(1);
            if !d.inputs.iter().any(|(m, _)| *m == n) {
                d.inputs.push((n, ch.max(1)));
            }
        }
    }
    d
}

/// Opens the named output (or the Mac's own choice when `want` is `None` or is not there).
pub fn open_output(core: Core, rate: u32, want: Option<&str>) -> anyhow::Result<Output> {
    try_open_output(core, rate, want).map_err(|(_, e)| e)
}

/// Like `open_output`, but gives the engine back when no output could be opened.
pub fn try_open_output(core: Core, rate: u32, want: Option<&str>) -> Result<Output, (Core, anyhow::Error)> {
    let slot = Arc::new(std::sync::Mutex::new(Some(core)));
    match open_into(slot.clone(), rate, want) {
        Ok(o) => Ok(o),
        Err(e) => match slot.lock().ok().and_then(|mut g| g.take()) {
            Some(core) => Err((core, e)),
            None => Err((new(rate).0, e)),
        },
    }
}

fn open_into(slot: Arc<std::sync::Mutex<Option<Core>>>, rate: u32, want: Option<&str>) -> anyhow::Result<Output> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let named = want.and_then(|w| host.output_devices().ok().and_then(|mut l| l.find(|d| device_name(d) == w)));
    let dev = named.or_else(|| host.default_output_device()).ok_or_else(|| anyhow::anyhow!("this computer has no sound output"))?;
    let device = device_name(&dev);
    let mut pick = None;
    for c in dev.supported_output_configs()? {
        if c.sample_format() != cpal::SampleFormat::F32 || !rate_in(&c, rate) {
            continue;
        }
        let better = match &pick {
            None => true,
            Some(p) => {
                let p: &cpal::SupportedStreamConfigRange = p;
                (c.channels() == 2 && p.channels() != 2) || (p.channels() < 2 && c.channels() > p.channels())
            }
        };
        if better {
            pick = Some(c);
        }
    }
    // A device that cannot run at the engine's rate (Bluetooth headphones are often fixed at 44100 Hz, or lower
    // while their microphone is in use) is opened at the nearest rate it has, and the sound is converted on the way out.
    let mut device_rate = rate;
    let range = match pick {
        Some(r) => r,
        None => {
            let mut best: Option<(u32, cpal::SupportedStreamConfigRange)> = None;
            for c in dev.supported_output_configs()? {
                if c.sample_format() != cpal::SampleFormat::F32 {
                    continue;
                }
                let near = rate.clamp(rate_of(c.min_sample_rate()), rate_of(c.max_sample_rate()));
                let better = match &best {
                    None => true,
                    Some((r, b)) => near.abs_diff(rate) < r.abs_diff(rate) || (near == *r && c.channels() == 2 && b.channels() != 2),
                };
                if better {
                    best = Some((near, c));
                }
            }
            let Some((near, r)) = best else {
                anyhow::bail!("the sound output '{device}' takes sound in a form SuperJam cannot make");
            };
            device_rate = near;
            r
        }
    };
    let cfg = small_buffer(with_rate(range, device_rate));
    let channels = (cfg.channels as usize).max(1);
    let (shared, lat) = {
        let g = slot.lock().map_err(|_| anyhow::anyhow!("the sound engine stopped"))?;
        let c = g.as_ref().ok_or_else(|| anyhow::anyhow!("the sound engine is playing elsewhere"))?;
        (c.shared.clone(), c.shared.clone())
    };
    let core = slot.clone();
    let mut convert = (device_rate != rate).then(|| OutResampler::new(rate, device_rate, channels));
    let stream = dev.build_output_stream(
        cfg,
        move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
            let t = info.timestamp();
            lat.out_latency_us.store(t.playback.duration_since(t.callback).as_micros().min(u32::MAX as u128) as u32, Relaxed);
            // Only the window takes the lock, and only to move the engine to another output: never wait for it here.
            let Ok(mut g) = core.try_lock() else {
                data.fill(0.0);
                return;
            };
            let Some(core) = g.as_mut() else {
                data.fill(0.0);
                return;
            };
            match convert.as_mut() {
                None => core.fill(data, channels),
                Some(c) => c.fill(core, data),
            }
        },
        move |_| {
            shared.xruns.fetch_add(1, Relaxed);
        },
        None,
    )?;
    stream.play()?;
    Ok(Output { _stream: stream, device, device_rate, core: slot })
}

/// Converts the engine's sound to an output that runs at another rate, pulling the engine's frames as they are
/// needed, with the same four-point curve as `Resampler`. It adds about two samples of delay plus at most one chunk.
pub struct OutResampler {
    /// Engine frames per device frame.
    step: f64,
    pos: f64,
    channels: usize,
    /// The last four engine frames of each channel.
    hist: Vec<[f32; 4]>,
    /// Engine frames made but not used yet, interleaved like the device's.
    buf: Vec<f32>,
    at: usize,
    have: usize,
}

impl OutResampler {
    pub fn new(from: u32, to: u32, channels: usize) -> OutResampler {
        let channels = channels.max(1);
        OutResampler { step: from.max(1) as f64 / to.max(1) as f64, pos: 0.0, channels, hist: vec![[0.0; 4]; channels], buf: vec![0.0; 256 * channels], at: 0, have: 0 }
    }

    /// Fills `out` (interleaved, `channels` per frame) at the device's rate, asking `core` for engine frames.
    pub fn fill(&mut self, core: &mut Core, out: &mut [f32]) {
        let ch = self.channels;
        self.fill_with(out, |buf| core.fill(buf, ch));
    }

    fn fill_with(&mut self, out: &mut [f32], mut make: impl FnMut(&mut [f32])) {
        let ch = self.channels;
        for frame in out.chunks_mut(ch) {
            while self.pos >= 1.0 {
                if self.at >= self.have {
                    make(&mut self.buf);
                    self.have = self.buf.len() / ch;
                    self.at = 0;
                }
                for (c, h) in self.hist.iter_mut().enumerate() {
                    *h = [h[1], h[2], h[3], self.buf[self.at * ch + c]];
                }
                self.at += 1;
                self.pos -= 1.0;
            }
            let t = self.pos as f32;
            for (o, h) in frame.iter_mut().zip(&self.hist) {
                let [y0, y1, y2, y3] = *h;
                let c1 = 0.5 * (y2 - y0);
                let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
                let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
                *o = ((c3 * t + c2) * t + c1) * t + y1;
            }
            self.pos += self.step;
        }
    }
}

#[cfg(test)]
mod out_resampler_tests {
    use super::OutResampler;

    /// A 1 kHz tone made at 48000 Hz comes out at 44100 Hz still at 1 kHz and at the same level.
    #[test]
    fn a_tone_keeps_its_pitch_and_level_at_another_rate() {
        let mut r = OutResampler::new(48000, 44100, 2);
        let mut n = 0usize;
        let mut out = vec![0.0f32; 44100 * 2];
        r.fill_with(&mut out, |buf| {
            for f in buf.chunks_mut(2) {
                let x = (2.0 * std::f64::consts::PI * 1000.0 * n as f64 / 48000.0).sin() as f32;
                f[0] = x;
                f[1] = x;
                n += 1;
            }
        });
        let l: Vec<f32> = out.chunks(2).map(|f| f[0]).collect();
        let ups = l.windows(2).skip(100).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        let want = 1000.0 * (l.len() - 101) as f64 / 44100.0;
        assert!((ups as f64 - want).abs() <= 1.0, "{ups} cycles, want {want:.1}");
        let peak = l[100..].iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!((peak - 1.0).abs() < 0.01, "peak {peak}");
    }
}

/// A live input. Dropping it stops listening.
pub struct Input {
    _stream: cpal::Stream,
    pub device: String,
    /// The rate the device itself runs at. When it is not the engine's, its sound is converted on the way in.
    pub device_rate: u32,
    /// How long after it was played a sound reaches the input callback, as the sound card reports it
    /// (millionths of a second; 0 until it has run).
    pub latency_us: Arc<AtomicU32>,
}

/// The delay from hearing the loop to having what was played on the tape: the output's delay to the
/// speakers, the input's delay from the strings, and the little the engine waits before reading input.
/// `None` until both devices have reported theirs.
pub fn round_trip_s(out_us: u32, in_us: u32, rate: u32) -> Option<f64> {
    if out_us == 0 || in_us == 0 {
        return None;
    }
    let queue = (CUSHION as f64 + BUFFER as f64) / rate.max(1) as f64;
    Some(((out_us as f64 + in_us as f64) / 1e6 + queue).clamp(0.002, 0.25))
}

/// Converts live input that arrives at another sample rate (a USB microphone fixed at 44100 Hz, say)
/// to the engine's, one sample at a time, with a four-point curve through its neighbours.
/// Plenty for a guitar or a voice; it adds two samples of delay.
pub struct Resampler {
    /// Input samples per output sample.
    step: f64,
    pos: f64,
    hist: [f32; 4],
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Resampler {
        Resampler { step: from.max(1) as f64 / to.max(1) as f64, pos: 0.0, hist: [0.0; 4] }
    }

    /// Takes one input sample and hands `out` each output sample that is due.
    pub fn push(&mut self, x: f32, mut out: impl FnMut(f32)) {
        self.hist = [self.hist[1], self.hist[2], self.hist[3], x];
        while self.pos < 1.0 {
            let [y0, y1, y2, y3] = self.hist;
            let t = self.pos as f32;
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            out(((c3 * t + c2) * t + c1) * t + y1);
            self.pos += self.step;
        }
        self.pos -= 1.0;
    }
}

/// Opens the named input (or the Mac's own choice) at `rate`. The sound of one of its
/// channels arrives on the returned queue. The first use makes macOS ask for
/// microphone permission.
pub fn open_input(rate: u32, want: Option<&str>, channel: usize) -> anyhow::Result<(Input, Consumer<f32>)> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let named = want.and_then(|w| host.input_devices().ok().and_then(|mut l| l.find(|d| device_name(d) == w)));
    let dev = named.or_else(|| host.default_input_device()).ok_or_else(|| anyhow::anyhow!("this computer has no sound input"))?;
    let device = device_name(&dev);
    // The layout with the most channels, so any of the device's inputs can be chosen.
    let mut pick: Option<cpal::SupportedStreamConfigRange> = None;
    for c in dev.supported_input_configs()? {
        if c.sample_format() == cpal::SampleFormat::F32 && rate_in(&c, rate) && pick.as_ref().map(|p| c.channels() > p.channels()).unwrap_or(true) {
            pick = Some(c);
        }
    }
    // A device that cannot run at the engine's rate (some USB microphones are fixed at 44100 Hz) is opened at
    // the nearest rate it has, and its sound is converted on the way in.
    let mut device_rate = rate;
    let range = match pick {
        Some(r) => r,
        None => {
            let mut best: Option<(u32, cpal::SupportedStreamConfigRange)> = None;
            for c in dev.supported_input_configs()? {
                if c.sample_format() != cpal::SampleFormat::F32 {
                    continue;
                }
                let (lo, hi) = (rate_of(c.min_sample_rate()), rate_of(c.max_sample_rate()));
                let near = rate.clamp(lo, hi);
                let better = match &best {
                    None => true,
                    Some((r, b)) => near.abs_diff(rate) < r.abs_diff(rate) || (near == *r && c.channels() > b.channels()),
                };
                if better {
                    best = Some((near, c));
                }
            }
            let Some((near, r)) = best else {
                anyhow::bail!("the sound input '{device}' gives its sound in a form SuperJam cannot read");
            };
            device_rate = near;
            r
        }
    };
    let cfg = small_buffer(with_rate(range, device_rate));
    let channels = (cfg.channels as usize).max(1);
    let (mut tx, rx) = RingBuffer::<f32>::new(rate as usize / 2);
    let mut convert = (device_rate != rate).then(|| Resampler::new(device_rate, rate));
    let latency_us = Arc::new(AtomicU32::new(0));
    let lat = latency_us.clone();
    let stream = dev.build_input_stream(
        cfg,
        move |data: &[f32], info: &cpal::InputCallbackInfo| {
            let t = info.timestamp();
            lat.store(t.callback.duration_since(t.capture).as_micros().min(u32::MAX as u128) as u32, Relaxed);
            let ch = channel.min(channels - 1);
            match convert.as_mut() {
                None => {
                    for f in data.chunks(channels) {
                        let _ = tx.push(f[ch]);
                    }
                }
                Some(r) => {
                    for f in data.chunks(channels) {
                        r.push(f[ch], |y| {
                            let _ = tx.push(y);
                        });
                    }
                }
            }
        },
        |e| eprintln!("sound input: {e}"),
        None,
    )?;
    stream.play()?;
    Ok((Input { _stream: stream, device, device_rate, latency_us }, rx))
}

/// Frames per callback asked of the sound card: short enough that playing
/// through the blocks feels immediate (2.7 ms at 48 kHz).
pub const BUFFER: u32 = 128;

/// Asks for short buffers when the device can do them, else its own choice.
fn small_buffer(c: cpal::SupportedStreamConfig) -> cpal::StreamConfig {
    let fits = match c.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } => *min <= BUFFER && BUFFER <= *max,
        cpal::SupportedBufferSize::Unknown => false,
    };
    let mut cfg = c.config();
    if fits {
        cfg.buffer_size = cpal::BufferSize::Fixed(BUFFER);
    }
    cfg
}

fn device_name(dev: &cpal::Device) -> String {
    use cpal::traits::DeviceTrait;
    dev.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "sound device".to_string())
}

fn rate_in(c: &cpal::SupportedStreamConfigRange, rate: u32) -> bool {
    rate_of(c.min_sample_rate()) <= rate && rate_of(c.max_sample_rate()) >= rate
}

fn rate_of(r: cpal::SampleRate) -> u32 {
    r.into_rate()
}

fn with_rate(c: cpal::SupportedStreamConfigRange, rate: u32) -> cpal::SupportedStreamConfig {
    c.with_sample_rate(from_rate(rate))
}

fn from_rate(rate: u32) -> cpal::SampleRate {
    IntoRate::from_rate(rate)
}

/// cpal has had the sample rate as a wrapper and as a plain number; this
/// keeps the rest of the file the same for both.
trait IntoRate {
    fn into_rate(self) -> u32;
    fn from_rate(rate: u32) -> Self;
}

impl IntoRate for u32 {
    fn into_rate(self) -> u32 {
        self
    }
    fn from_rate(rate: u32) -> Self {
        rate
    }
}
