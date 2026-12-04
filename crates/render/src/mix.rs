//! The mixer. The player runs it live and the tools run it offline, so what
//! gets measured is what gets heard.

use crate::sources::{DRUM_BUSES, Loops, SOURCES, TARGETS, default_gain_db, is_drum_bus, mono_target, same_both_sides};
use anyhow::{Result, bail};
use kit::Stem;
use pedal::block::{BlockDef, BlockRt, Fault};
use pedal::chain::{Chain, ChainSlot, Limiter};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const MAX_BLOCK: usize = 1024;

/// Everything that decides how the loops sound.
#[derive(Clone, Default)]
pub struct Setup {
    /// Blocks per target, in playing order.
    pub chains: BTreeMap<String, Vec<ChainSlot>>,
    /// Level per source in dB. Missing entries use the default.
    pub gains_db: BTreeMap<String, f32>,
    pub mute: BTreeSet<String>,
    /// Hear only this target (or several, joined by commas: see `solo_list`).
    pub solo: Option<String>,
    /// Pan per target (-1 left .. 1 right; missing is the middle), after its blocks: a band part, a drum bus or
    /// the whole kit ("drums").
    pub pans: BTreeMap<String, f32>,
}

impl Setup {
    pub fn gain_db(&self, source: &str) -> f32 {
        self.gains_db.get(source).copied().unwrap_or_else(|| default_gain_db(source))
    }

    /// The same levels with every chain empty.
    pub fn dry(&self) -> Setup {
        Setup { chains: BTreeMap::new(), gains_db: self.gains_db.clone(), mute: BTreeSet::new(), solo: None, pans: self.pans.clone() }
    }
}

/// Where to copy one target's sound (after its chain) while mixing.
pub struct Tap<'a> {
    pub target: &'a str,
    pub l: &'a mut [f32],
    pub r: &'a mut [f32],
}

pub struct Mix {
    pub loops: Arc<Loops>,
    src: Vec<Chain>,
    drums: Chain,
    master: Chain,
    gain: [f32; SOURCES.len()],
    audible: [bool; SOURCES.len()],
    /// Left and right gain per source from its pan ((1, 1) in the middle).
    pan: [(f32, f32); SOURCES.len()],
    drums_pan: (f32, f32),
    /// The whole kit's level, after the drums chain.
    pub drums_gain: f32,
    /// The whole mix's level, after the master chain and before the safety limiter.
    pub master_gain: f32,
    pub pos: usize,
    /// A stretch to go round and round (start, end) in frames; `None` plays the
    /// whole thing.
    pub range: Option<(usize, usize)>,
    /// With no range: stop at the end instead of starting again (a song, not a loop).
    pub stop_at_end: bool,
    /// Set when the end was reached with `stop_at_end`; the engine stops playing.
    pub ended: bool,
    /// Which source the live playing goes into (a place in `SOURCES`).
    pub live_lane: usize,
    /// Live playing sounds on top of the loop's part there, not in place of it.
    pub live_adds: bool,
    /// How much of the loop's own guitar, keys, bass and lead sounds: it fades
    /// to nothing while someone plays live in place of the band (the drummer
    /// stays), and back when they stop.
    pub band: f32,
    /// How loud the loop is right now, 0 to 1. It moves toward `loop_target`
    /// by `loop_step` a frame; at 0 the loop stands still.
    pub loop_gain: f32,
    pub loop_target: f32,
    pub loop_step: f32,
    pub limiter: Limiter,
    /// The last-resort limiter at the output.
    pub limit: bool,
    /// Whether the song's own tracks (the extra entry after `SOURCES` in the loops, already
    /// mixed) are heard: with no solo or the master soloed.
    pub free_audible: bool,
    /// A mix played as it is (a saved mix while the tracks are made): level, mute and block changes are not
    /// applied to it (they are already in it, or wait for the mixer that replaces it).
    pub fixed: bool,
    /// Frames made so far from the start (the song is still being made past here). Playing stops here and
    /// waits, silent, until a mixer that has more replaces this one.
    pub ready: usize,
    /// The song's own tracks and buses that go straight to the master, one by one, so muting, soloing or moving
    /// one is heard at once: what is played is the mixed tracks plus each one times (its gain now minus the gain it
    /// was mixed with). Set by `set_free`; empty without.
    pub free: Arc<Vec<FreeStem>>,
    /// The gain each of `free` has now, per side (as mixed: `FreeStem::mixed`).
    free_now: Vec<[f32; 2]>,
    /// Where each gain is on its way to `free_now` (a change slides over about 3 ms, so it does not click).
    free_cur: Vec<[f32; 2]>,
    bl: Vec<f32>,
    br: Vec<f32>,
    dl: Vec<f32>,
    dr: Vec<f32>,
}

/// The soloed targets: `solo` holds one target or several joined by commas ("bass,keys"); empty when nothing is
/// soloed. "master" soloed means everything plays.
pub fn solo_list(solo: &Option<String>) -> Vec<&str> {
    solo.as_deref().map(|s| s.split(',').map(str::trim).filter(|x| !x.is_empty()).collect()).unwrap_or_default()
}

/// Whether source `src` plays under the solo (true when nothing, or the master, is soloed).
pub fn solo_lets(solo: &Option<String>, src: &str) -> bool {
    let l = solo_list(solo);
    l.is_empty() || l.contains(&"master") || l.iter().any(|t| *t == src || (*t == "drums" && is_drum_bus(src)))
}

/// Whether the song's own tracks and buses play under the band solo (nothing soloed, or the master).
pub fn solo_lets_tracks(solo: &Option<String>) -> bool {
    let l = solo_list(solo);
    l.is_empty() || l.contains(&"master")
}

/// Each source's left and right gain from its pan, and the whole kit's.
pub fn pans(setup: &Setup) -> ([(f32, f32); SOURCES.len()], (f32, f32)) {
    let lr = |t: &str| setup.pans.get(t).filter(|p| p.abs() > 1e-4).map(|p| pan_gains(*p)).unwrap_or((1.0, 1.0));
    let mut out = [(1.0, 1.0); SOURCES.len()];
    for (i, s) in SOURCES.iter().enumerate() {
        out[i] = lr(s);
    }
    (out, lr("drums"))
}

/// How loud each source plays and whether it is heard, from the levels,
/// mutes and solo.
pub fn levels(setup: &Setup) -> ([f32; SOURCES.len()], [bool; SOURCES.len()]) {
    let mut gain = [1.0f32; SOURCES.len()];
    let mut audible = [true; SOURCES.len()];
    for (i, s) in SOURCES.iter().enumerate() {
        gain[i] = pedal::db_to_lin(setup.gain_db(s));
        let soloed = solo_lets(&setup.solo, s);
        audible[i] = soloed && !setup.mute.contains(*s) && !(is_drum_bus(s) && setup.mute.contains("drums"));
    }
    (gain, audible)
}

/// The level of the whole kit and of the whole mix ("drums" and "master" in the levels; 0 dB when not set).
pub fn group_levels(setup: &Setup) -> (f32, f32) {
    let g = |name: &str| pedal::db_to_lin(setup.gains_db.get(name).copied().unwrap_or(0.0).clamp(-60.0, 12.0));
    (g("drums"), g("master"))
}

impl Mix {
    pub fn new(loops: Arc<Loops>, setup: &Setup) -> Result<Self> {
        let n = loops.frames;
        Self::new_partial(loops, setup, n)
    }

    /// A mixer for a song made only up to `ready` frames (its parts may end there).
    pub fn new_partial(loops: Arc<Loops>, setup: &Setup, ready: usize) -> Result<Self> {
        let ready = ready.min(loops.frames);
        for t in setup.chains.keys() {
            if !TARGETS.contains(&t.as_str()) {
                bail!("'{t}' is not a target; targets are {}", TARGETS.join(", "));
            }
        }
        // The mixer reads every part up to the loop's length without checking. A part with no frames at all is
        // silent and is not read (a song made of its own tracks leaves the band's parts empty).
        for (i, t) in loops.tracks.iter().enumerate() {
            let silent = t.l.is_empty() && t.r.is_empty();
            if !silent && (t.l.len() < ready || t.r.len() < ready) {
                bail!("part {} of the loop is shorter than the loop itself", SOURCES.get(i).copied().unwrap_or("?"));
            }
        }
        let rate = loops.rate;
        let empty: Vec<ChainSlot> = Vec::new();
        let slots = |t: &str| setup.chains.get(t).unwrap_or(&empty);
        let mut src = Vec::new();
        for (i, s) in SOURCES.iter().enumerate() {
            let mono = mono_target(s) && loops.tracks.get(i).map(same_both_sides).unwrap_or(true);
            src.push(Chain::build(slots(s), rate, mono)?);
        }
        let drums = Chain::build(slots("drums"), rate, false)?;
        let master = Chain::build(slots("master"), rate, false)?;
        let (pan, drums_pan) = pans(setup);
        let (gain, audible) = levels(setup);
        let (drums_gain, master_gain) = group_levels(setup);
        Ok(Self {
            loops,
            src,
            drums,
            master,
            gain,
            audible,
            pan,
            drums_pan,
            drums_gain,
            master_gain,
            pos: 0,
            range: None,
            stop_at_end: false,
            ended: false,
            live_lane: SOURCES.iter().position(|s| *s == "guitar").unwrap_or(0),
            live_adds: false,
            band: 1.0,
            loop_gain: 1.0,
            loop_target: 1.0,
            loop_step: 1.0 / (rate as f32 * 0.008),
            limiter: Limiter::default(),
            limit: true,
            free_audible: solo_lets_tracks(&setup.solo),
            fixed: false,
            ready,
            free: Arc::new(Vec::new()),
            free_now: Vec::new(),
            free_cur: Vec::new(),
            bl: vec![0.0; MAX_BLOCK],
            br: vec![0.0; MAX_BLOCK],
            dl: vec![0.0; MAX_BLOCK],
            dr: vec![0.0; MAX_BLOCK],
        })
    }

    /// Changes levels, mutes and solo while playing. Safe on the audio thread.
    pub fn set_levels(&mut self, gain: [f32; SOURCES.len()], audible: [bool; SOURCES.len()]) {
        self.gain = gain;
        self.audible = audible;
    }

    /// Gives the mixer the song's tracks one by one (see `free`). Not on the audio thread.
    pub fn set_free(&mut self, free: Arc<Vec<FreeStem>>) {
        self.free_now = free.iter().map(|f| f.mixed()).collect();
        self.free_cur = self.free_now.clone();
        self.free = free;
    }

    /// The gain of each of `free` now, in its order (from `FreeStem::gain`); missing ones keep theirs. Safe on
    /// the audio thread.
    /// Whether playing has reached the end of what is made and waits there.
    pub fn waiting(&self) -> bool {
        self.ready < self.loops.frames && self.pos >= self.ready
    }

    pub fn set_free_gains(&mut self, g: &[[f32; 2]]) {
        for (d, s) in self.free_now.iter_mut().zip(g) {
            *d = *s;
        }
    }

    /// Changes each source's pan and the whole kit's while playing (from `pans`). Safe on the audio thread.
    pub fn set_pans(&mut self, pan: [(f32, f32); SOURCES.len()], drums: (f32, f32)) {
        self.pan = pan;
        self.drums_pan = drums;
    }

    /// Changes the whole kit's and the whole mix's level while playing. Safe on the audio thread.
    pub fn set_group_levels(&mut self, drums: f32, master: f32) {
        self.drums_gain = drums;
        self.master_gain = master;
    }

    /// A chain by its place in `TARGETS`. Safe on the audio thread.
    pub fn chain_at(&mut self, i: usize) -> Option<&mut Chain> {
        let n = SOURCES.len();
        if i < n {
            self.src.get_mut(i)
        } else if i == n {
            Some(&mut self.drums)
        } else if i == n + 1 {
            Some(&mut self.master)
        } else {
            None
        }
    }

    pub fn chain_mut(&mut self, target: &str) -> Option<&mut Chain> {
        match target {
            "drums" => Some(&mut self.drums),
            "master" => Some(&mut self.master),
            t => SOURCES.iter().position(|s| *s == t).map(|i| &mut self.src[i]),
        }
    }

    fn chains(&self) -> impl Iterator<Item = (&'static str, &Chain)> {
        SOURCES.iter().copied().zip(self.src.iter()).chain([("drums", &self.drums), ("master", &self.master)])
    }

    /// Every block in every chain.
    pub fn blocks_mut(&mut self) -> impl Iterator<Item = &mut BlockRt> {
        self.src.iter_mut().chain([&mut self.drums, &mut self.master]).flat_map(|c| c.blocks.iter_mut())
    }

    /// Blocks that were switched off by a guard: (target, block id, what happened).
    pub fn faults(&self) -> Vec<(String, String, Fault)> {
        let mut v = Vec::new();
        for (t, c) in self.chains() {
            for b in &c.blocks {
                if let Some(f) = b.fault {
                    v.push((t.to_string(), b.id.clone(), f));
                }
            }
        }
        v
    }

    /// Share of real time each block uses: (target, block id, average, worst).
    pub fn loads(&self) -> Vec<(String, String, f32, f32)> {
        let mut v = Vec::new();
        for (t, c) in self.chains() {
            for b in &c.blocks {
                v.push((t.to_string(), b.id.clone(), b.mean_load(), b.peak_load));
            }
        }
        v
    }

    /// In front of a sound card: every block's program gets a short deadline.
    pub fn set_realtime(&mut self) {
        for b in self.blocks_mut() {
            b.set_realtime(true);
        }
    }

    /// Offline rendering has no deadline, so the "too slow" guard is off.
    pub fn set_offline(&mut self) {
        for b in self.blocks_mut() {
            b.budget = f32::INFINITY;
        }
    }

    /// The stretch being played: the loop range when there is a valid one, else everything.
    pub fn span(&self) -> (usize, usize) {
        let frames = self.loops.frames.max(1);
        match self.range {
            Some((a, b)) if a < b && b <= frames && b - a >= 64 => (a, b),
            _ => (0, frames),
        }
    }

    /// Sets the loop range (frames), or plays everything with `None`.
    pub fn set_range(&mut self, range: Option<(usize, usize)>) {
        self.range = range;
    }

    /// Mixes the next `out_l.len()` frames. `live` is what is being played
    /// right now: it goes into `live_lane`, in place of what the loop has
    /// there or on top of it (`live_adds`). With `loop_target` at 0 the loop
    /// fades out and stands still, and only the live playing sounds.
    pub fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32], live: Option<&[f32]>, mut tap: Option<Tap>) {
        let n = out_l.len().min(out_r.len());
        // Past what is made: play up to it, then wait there in silence.
        if self.ready < self.loops.frames && self.range.is_none() && tap.is_none() && self.pos + n > self.ready {
            let room = self.ready.saturating_sub(self.pos).min(n);
            if room > 0 {
                self.process(&mut out_l[..room], &mut out_r[..room], live.map(|x| &x[..room.min(x.len())]), None);
            }
            out_l[room..n].fill(0.0);
            out_r[room..n].fill(0.0);
            return;
        }
        let (lo, hi) = self.span();
        let end = self.loops.frames.max(1);
        if self.pos >= end {
            self.pos = lo;
        }
        let mut at = 0;
        while at < n {
            let len = (n - at).min(MAX_BLOCK);
            let (ol, or) = (&mut out_l[at..at + len], &mut out_r[at..at + len]);
            ol.fill(0.0);
            or.fill(0.0);
            let (lg0, lt, ls) = (self.loop_gain, self.loop_target, self.loop_step);
            let moving = lg0 > 0.0 || lt > 0.0;
            let (band0, band_t) = (self.band, if live.is_some() && !self.live_adds { 0.0 } else { 1.0 });
            self.dl[..len].fill(0.0);
            self.dr[..len].fill(0.0);
            for i in 0..SOURCES.len() {
                let name = SOURCES[i];
                let g = self.gain[i];
                let (bl, br) = (&mut self.bl[..len], &mut self.br[..len]);
                let live_here = live.filter(|_| i == self.live_lane);
                let (b0, bt) = if DRUM_BUSES.contains(&name) { (1.0, 1.0) } else { (band0, band_t) };
                if moving && (b0 > 0.0 || bt > 0.0) && !self.loops.tracks[i].l.is_empty() {
                    let t = &self.loops.tracks[i];
                    let mut p = self.pos;
                    if b0 != 1.0 || bt != 1.0 {
                        let (mut lg, mut bg) = (lg0, b0);
                        for k in 0..len {
                            lg = toward(lg, lt, ls);
                            bg = toward(bg, bt, ls);
                            bl[k] = t.l[p] * g * lg * bg;
                            br[k] = t.r[p] * g * lg * bg;
                            p += 1;
                            if p == hi || p >= end {
                                p = lo;
                            }
                        }
                    } else if lg0 == 1.0 && lt == 1.0 {
                        for k in 0..len {
                            bl[k] = t.l[p] * g;
                            br[k] = t.r[p] * g;
                            p += 1;
                            if p == hi || p >= end {
                                p = lo;
                            }
                        }
                    } else {
                        let mut lg = lg0;
                        for k in 0..len {
                            lg = toward(lg, lt, ls);
                            bl[k] = t.l[p] * g * lg;
                            br[k] = t.r[p] * g * lg;
                            p += 1;
                            if p == hi || p >= end {
                                p = lo;
                            }
                        }
                    }
                } else {
                    bl.fill(0.0);
                    br.fill(0.0);
                }
                if let Some(input) = live_here {
                    for k in 0..len {
                        let v = input.get(at + k).copied().unwrap_or(0.0) * g;
                        bl[k] += v;
                        br[k] += v;
                    }
                }
                self.src[i].process(bl, br);
                if let Some(t) = tap.as_mut().filter(|t| t.target == name) {
                    t.l[at..at + len].copy_from_slice(bl);
                    t.r[at..at + len].copy_from_slice(br);
                }
                if !self.audible[i] {
                    continue;
                }
                let (pl, pr) = self.pan[i];
                let (sl, sr) = if DRUM_BUSES.contains(&name) { (&mut self.dl[..len], &mut self.dr[..len]) } else { (&mut ol[..], &mut or[..]) };
                if pl == 1.0 && pr == 1.0 {
                    for k in 0..len {
                        sl[k] += bl[k];
                        sr[k] += br[k];
                    }
                } else {
                    for k in 0..len {
                        sl[k] += bl[k] * pl;
                        sr[k] += br[k] * pr;
                    }
                }
            }
            let (dl, dr) = (&mut self.dl[..len], &mut self.dr[..len]);
            self.drums.process(dl, dr);
            let (gl, gr) = (self.drums_gain * self.drums_pan.0, self.drums_gain * self.drums_pan.1);
            if gl != 1.0 || gr != 1.0 {
                for k in 0..len {
                    dl[k] *= gl;
                    dr[k] *= gr;
                }
            }
            if let Some(t) = tap.as_mut().filter(|t| t.target == "drums") {
                t.l[at..at + len].copy_from_slice(dl);
                t.r[at..at + len].copy_from_slice(dr);
            }
            for k in 0..len {
                ol[k] += dl[k];
                or[k] += dr[k];
            }
            // The song's own tracks, mixed already: into the master as they are.
            if let Some(t) = self.loops.tracks.get(SOURCES.len()).filter(|_| moving && self.free_audible) {
                let (mut p, mut lg) = (self.pos, lg0);
                for k in 0..len {
                    if lg != lt {
                        lg = toward(lg, lt, ls);
                    }
                    ol[k] += t.l[p] * lg;
                    or[k] += t.r[p] * lg;
                    p += 1;
                    if p == hi || p >= end {
                        p = lo;
                    }
                }
                // A track or bus whose gain moved since it was mixed: add the difference.
                let gstep = 1.0 / (self.loops.rate as f32 * 0.003);
                for ((f, now), cur) in self.free.iter().zip(&self.free_now).zip(self.free_cur.iter_mut()) {
                    let m = f.mixed();
                    if *cur == m && *now == m {
                        continue;
                    }
                    let (mut p, mut lg) = (self.pos, lg0);
                    for k in 0..len {
                        if lg != lt {
                            lg = toward(lg, lt, ls);
                        }
                        cur[0] = toward(cur[0], now[0], gstep);
                        cur[1] = toward(cur[1], now[1], gstep);
                        let (a, b) = f.sound.at(p);
                        ol[k] += a * (cur[0] - m[0]) * lg;
                        or[k] += b * (cur[1] - m[1]) * lg;
                        p += 1;
                        if p == hi || p >= end {
                            p = lo;
                        }
                    }
                }
            }
            self.master.process(ol, or);
            if self.master_gain != 1.0 {
                let g = self.master_gain;
                for k in 0..len {
                    ol[k] *= g;
                    or[k] *= g;
                }
            }
            if self.limit {
                self.limiter.process(ol, or);
            }
            if let Some(t) = tap.as_mut().filter(|t| t.target == "master") {
                t.l[at..at + len].copy_from_slice(ol);
                t.r[at..at + len].copy_from_slice(or);
            }
            self.band = if band0 < band_t { (band0 + ls * len as f32).min(band_t) } else { (band0 - ls * len as f32).max(band_t) };
            if moving {
                let mut p = self.pos + len;
                if self.pos < hi && p >= hi {
                    if self.range.is_none() && self.stop_at_end {
                        self.ended = true;
                    }
                    p = lo + (p - hi) % (hi - lo).max(1);
                } else if p >= end {
                    p = lo;
                }
                self.pos = p;
                for _ in 0..len {
                    if self.loop_gain == lt {
                        break;
                    }
                    self.loop_gain = toward(self.loop_gain, lt, ls);
                }
            }
            at += len;
        }
    }
}

pub struct Rendered {
    /// One pass of the loop: the mix, or the tapped target.
    pub audio: Stem,
    pub limiter_hits: u64,
    pub faults: Vec<(String, String, Fault)>,
    pub loads: Vec<(String, String, f32, f32)>,
}

/// Renders the loop offline. Plays it `passes` times and keeps the last, so
/// tails from the end of the loop are present at its start, as when looping.
pub fn render(loops: &Arc<Loops>, setup: &Setup, tap: Option<&str>, passes: usize, limit: bool) -> Result<Rendered> {
    if let Some(t) = tap {
        if !TARGETS.contains(&t) {
            bail!("'{t}' is not a target; targets are {}", TARGETS.join(", "));
        }
    }
    let mut mix = Mix::new(loops.clone(), setup)?;
    mix.set_offline();
    mix.limit = limit;
    let n = loops.frames;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let (mut tl, mut tr) = (vec![0.0f32; n], vec![0.0f32; n]);
    for _ in 0..passes.max(1) {
        mix.limiter.hits = 0;
        match tap {
            Some(t) => mix.process(&mut l, &mut r, None, Some(Tap { target: t, l: &mut tl, r: &mut tr })),
            None => mix.process(&mut l, &mut r, None, None),
        }
    }
    let audio = if tap.is_some() { Stem { l: tl, r: tr } } else { Stem { l, r } };
    Ok(Rendered { audio, limiter_hits: mix.limiter.hits, faults: mix.faults(), loads: mix.loads() })
}

pub struct BlockRun {
    /// Input length plus the tail.
    pub out: Stem,
    pub fault: Option<Fault>,
    /// Average share of real time used.
    pub load: f32,
}

/// Runs one block alone over a signal, then over `tail` frames of silence.
/// The end of the input is played first as a warm-up so the start is settled.
#[allow(clippy::too_many_arguments)]
pub fn run_block(
    def: &BlockDef,
    rate: u32,
    slider: f32,
    options: &BTreeMap<String, f32>,
    input: &Stem,
    mono: bool,
    tail: usize,
    force_active: bool,
    comp: Option<&[[f32; 2]]>,
    warm_up: bool,
) -> Result<BlockRun> {
    let mut b = BlockRt::new(def, rate, mono)?;
    b.budget = f32::INFINITY;
    for (k, v) in options {
        b.set_option(k, *v);
    }
    match comp {
        Some(c) => b.set_comp(c.to_vec(), true),
        None => b.set_comp(Vec::new(), false),
    }
    b.set_force_active(force_active);
    b.set_slider(slider);
    b.snap();
    let n = input.l.len();
    if warm_up && n > 0 {
        let w = (rate as usize).min(n);
        let mut l = input.l[n - w..].to_vec();
        let mut r = input.r[n - w..].to_vec();
        for (cl, cr) in l.chunks_mut(MAX_BLOCK).zip(r.chunks_mut(MAX_BLOCK)) {
            b.process(cl, cr);
        }
    }
    let mut l = input.l.clone();
    let mut r = input.r.clone();
    l.resize(n + tail, 0.0);
    r.resize(n + tail, 0.0);
    for (cl, cr) in l.chunks_mut(MAX_BLOCK).zip(r.chunks_mut(MAX_BLOCK)) {
        b.process(cl, cr);
    }
    for x in l.iter_mut().chain(r.iter_mut()) {
        if !x.is_finite() {
            *x = 0.0;
        }
    }
    Ok(BlockRun { out: Stem { l, r }, fault: b.fault, load: b.mean_load() })
}

fn toward(x: f32, target: f32, step: f32) -> f32 {
    if x < target { (x + step).min(target) } else { (x - step).max(target) }
}

/// Frames in one piece of a `Packed` sound.
pub const PACK_FRAMES: usize = 4096;

/// A long stereo sound kept small: pieces of `PACK_FRAMES` frames, 16 bits a sample against the piece's own peak,
/// one channel when both sides are the same, nothing for a silent piece. Reading a frame never allocates.
#[derive(Default)]
pub struct Packed {
    pub frames: usize,
    pieces: Vec<Option<Piece>>,
}

struct Piece {
    scale: f32,
    mono: bool,
    /// Mono: one value a frame; stereo: left, right, left, ...
    data: Box<[i16]>,
}

impl Packed {
    /// `st` times `gain(frame)`, read only inside `sounding` (frames; elsewhere it is silence).
    pub fn pack(st: &Stem, sounding: &[(usize, usize)], gain: impl Fn(usize) -> f32) -> Packed {
        let frames = st.l.len().min(st.r.len());
        let n = frames.div_ceil(PACK_FRAMES);
        let mut pieces: Vec<Option<Piece>> = (0..n).map(|_| None).collect();
        for (k, slot) in pieces.iter_mut().enumerate() {
            let (a, b) = (k * PACK_FRAMES, ((k + 1) * PACK_FRAMES).min(frames));
            if !sounding.iter().any(|&(x, y)| x < b && y > a) {
                continue;
            }
            let g: Vec<f32> = (a..b).map(&gain).collect();
            let (l, r) = (&st.l[a..b], &st.r[a..b]);
            let peak = l.iter().chain(r).zip(g.iter().chain(&g)).fold(0f32, |m, (v, g)| m.max((v * g).abs()));
            if peak == 0.0 || !peak.is_finite() {
                continue;
            }
            let scale = peak / 32767.0;
            let q = |v: f32| (v / scale).round().clamp(-32767.0, 32767.0) as i16;
            let mono = l == r;
            let data: Box<[i16]> = if mono {
                l.iter().zip(&g).map(|(v, g)| q(v * g)).collect()
            } else {
                l.iter().zip(r).zip(&g).flat_map(|((a, b), g)| [q(a * g), q(b * g)]).collect()
            };
            *slot = Some(Piece { scale, mono, data });
        }
        Packed { frames, pieces }
    }

    /// The frame at `p` (left, right); silence past the end.
    #[inline]
    pub fn at(&self, p: usize) -> (f32, f32) {
        match self.pieces.get(p / PACK_FRAMES) {
            Some(Some(pc)) => {
                let i = p % PACK_FRAMES;
                if pc.mono {
                    let v = pc.data.get(i).copied().unwrap_or(0) as f32 * pc.scale;
                    (v, v)
                } else {
                    (pc.data.get(2 * i).copied().unwrap_or(0) as f32 * pc.scale, pc.data.get(2 * i + 1).copied().unwrap_or(0) as f32 * pc.scale)
                }
            }
            _ => (0.0, 0.0),
        }
    }

    pub fn bytes(&self) -> usize {
        self.pieces.iter().flatten().map(|p| p.data.len() * 2).sum()
    }
}

/// One of the song's own tracks (or a bus) going straight to the master, as it was mixed: after its blocks, duck,
/// level and pan, before mute and solo. With the settings it was mixed with, so a later gain is played as a
/// difference to those.
pub struct FreeStem {
    /// Track id, or bus name for a bus.
    pub id: String,
    pub bus: bool,
    pub level_db: f32,
    pub pan: f32,
    /// A curve moves the level (or pan): then the fader does not, and only mute and solo are heard at once.
    pub level_moves: bool,
    pub pan_moves: bool,
    /// Whether it was in the mix (not muted, not left out by a solo).
    pub heard: bool,
    pub sound: Packed,
}

/// Constant-power pan with the middle at full level on both sides (-1 left .. 1 right), as the tracks are panned.
pub fn pan_gains(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
}

impl FreeStem {
    /// The gain it was mixed with, per side.
    pub fn mixed(&self) -> [f32; 2] {
        if self.heard { [1.0, 1.0] } else { [0.0, 0.0] }
    }

    /// The gain to play it with now, relative to how it was mixed: `heard` from mute and solo now, with the
    /// fader at `level_db` and the pan at `pan`.
    pub fn gain(&self, heard: bool, level_db: f32, pan: f32) -> [f32; 2] {
        if !heard {
            return [0.0, 0.0];
        }
        let lv = if self.level_moves { 1.0 } else { 10f32.powf((level_db - self.level_db) / 20.0) };
        let (mut l, mut r) = (lv, lv);
        if !self.pan_moves && pan != self.pan {
            let (a0, b0) = pan_gains(self.pan);
            let (a1, b1) = pan_gains(pan);
            // A side that was silent when mixed cannot be brought back here; it waits for the next mix.
            if a0 > 1e-3 {
                l *= a1 / a0;
            }
            if b0 > 1e-3 {
                r *= b1 / b0;
            }
        }
        [l, r]
    }
}

#[cfg(test)]
mod free_tests {
    use super::*;

    #[test]
    fn packed_reads_back_close_and_silent_where_nothing_sounds() {
        let n = 3 * PACK_FRAMES + 100;
        let st = Stem { l: (0..n).map(|i| (i as f32 * 0.01).sin() * 0.5).collect(), r: (0..n).map(|i| (i as f32 * 0.01).sin() * 0.5).collect() };
        let p = Packed::pack(&st, &[(0, PACK_FRAMES)], |_| 1.0);
        assert!((p.at(100).0 - st.l[100]).abs() < 1e-4);
        assert_eq!(p.at(2 * PACK_FRAMES), (0.0, 0.0));
        assert_eq!(p.at(n + 10), (0.0, 0.0));
    }

    #[test]
    fn gains_are_relative_to_how_it_was_mixed() {
        let f = FreeStem { id: "t".into(), bus: false, level_db: -6.0, pan: 0.0, level_moves: false, pan_moves: false, heard: true, sound: Packed::default() };
        assert_eq!(f.gain(true, -6.0, 0.0), [1.0, 1.0]);
        assert_eq!(f.gain(false, -6.0, 0.0), [0.0, 0.0]);
        assert!((f.gain(true, 0.0, 0.0)[0] - 2.0).abs() < 0.01);
        let g = f.gain(true, -6.0, -1.0);
        assert!(g[1] < 1e-3 && (g[0] - std::f32::consts::SQRT_2).abs() < 1e-3);
    }
}
