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
    /// Hear only this target.
    pub solo: Option<String>,
}

impl Setup {
    pub fn gain_db(&self, source: &str) -> f32 {
        self.gains_db.get(source).copied().unwrap_or_else(|| default_gain_db(source))
    }

    /// The same levels with every chain empty.
    pub fn dry(&self) -> Setup {
        Setup { chains: BTreeMap::new(), gains_db: self.gains_db.clone(), mute: BTreeSet::new(), solo: None }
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
    bl: Vec<f32>,
    br: Vec<f32>,
    dl: Vec<f32>,
    dr: Vec<f32>,
}

/// How loud each source plays and whether it is heard, from the levels,
/// mutes and solo.
pub fn levels(setup: &Setup) -> ([f32; SOURCES.len()], [bool; SOURCES.len()]) {
    let mut gain = [1.0f32; SOURCES.len()];
    let mut audible = [true; SOURCES.len()];
    for (i, s) in SOURCES.iter().enumerate() {
        gain[i] = pedal::db_to_lin(setup.gain_db(s));
        let soloed = match setup.solo.as_deref() {
            None | Some("master") => true,
            Some("drums") => is_drum_bus(s),
            Some(t) => t == *s,
        };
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
        for t in setup.chains.keys() {
            if !TARGETS.contains(&t.as_str()) {
                bail!("'{t}' is not a target; targets are {}", TARGETS.join(", "));
            }
        }
        // The mixer reads every part up to the loop's length without checking. A part with no frames at all is
        // silent and is not read (a song made of its own tracks leaves the band's parts empty).
        for (i, t) in loops.tracks.iter().enumerate() {
            let silent = t.l.is_empty() && t.r.is_empty();
            if !silent && (t.l.len() < loops.frames || t.r.len() < loops.frames) {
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
        let (gain, audible) = levels(setup);
        let (drums_gain, master_gain) = group_levels(setup);
        Ok(Self {
            loops,
            src,
            drums,
            master,
            gain,
            audible,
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
            free_audible: matches!(setup.solo.as_deref(), None | Some("master")),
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
                if DRUM_BUSES.contains(&name) {
                    for k in 0..len {
                        self.dl[k] += bl[k];
                        self.dr[k] += br[k];
                    }
                } else {
                    for k in 0..len {
                        ol[k] += bl[k];
                        or[k] += br[k];
                    }
                }
            }
            let (dl, dr) = (&mut self.dl[..len], &mut self.dr[..len]);
            self.drums.process(dl, dr);
            if self.drums_gain != 1.0 {
                let g = self.drums_gain;
                for k in 0..len {
                    dl[k] *= g;
                    dr[k] *= g;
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
