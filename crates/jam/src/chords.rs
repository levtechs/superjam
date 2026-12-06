//! The chords of each bar, placed on beats. One reader for the window (a kept phrase) and for the
//! agent's tools (`read_recording`, `keep_phrase`), so both say the same thing.
//!
//! The sound of every beat is measured on its own (the middle of the beat, away from the strum of
//! the next chord that may come early and the ring of the last one). Each bar is then written the
//! simplest way that fits: one chord; two, a half bar each; or a change on another beat ("C . . G"
//! in 4/4). A bar is only split when the split fits clearly better than one chord, so the noise of
//! a strum does not read as a change.

use analyze::chords::Quality;
use analyze::chroma::{Chroma, chroma, cosine, harmonic_template};
use analyze::BeatGrid;
use serde::{Deserialize, Serialize};

/// One bar as read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    /// Counted from 1.
    pub bar: u32,
    /// Where the bar starts, seconds into the audio that was read.
    pub start_s: f64,
    /// Each chord and the beat of the bar it starts on (0 = the first beat).
    pub chords: Vec<(u32, String)>,
    /// 0 to 1: how well the chords of this bar matched what was played.
    pub sure: f32,
    /// Nothing was heard in the bar; the chord before is carried on.
    #[serde(default)]
    pub silent: bool,
}

impl Bar {
    /// The bar the way a song writes it: "C", "C G" (half and half), "C . . G" (a change on beat 4).
    pub fn text(&self, beats_per_bar: u32) -> String {
        let n = beats_per_bar.max(1);
        match self.chords.as_slice() {
            [] => "-".into(),
            [(_, c)] => c.clone(),
            [(0, a), (h, b)] if n % 2 == 0 && *h == n / 2 => format!("{a} {b}"),
            _ => {
                let mut slots: Vec<String> = vec![".".into(); n as usize];
                for (at, c) in &self.chords {
                    if let Some(s) = slots.get_mut(*at as usize) {
                        *s = c.clone();
                    }
                }
                slots.join(" ")
            }
        }
    }
}

/// The chords of a stretch, bar by bar.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Reading {
    pub beats_per_bar: u32,
    pub bars: Vec<Bar>,
}

impl Reading {
    /// "Em | C G | % | D . . C", "%" for a bar that repeats the one before.
    pub fn text(&self) -> String {
        let mut out: Vec<String> = Vec::new();
        let mut last = String::new();
        for b in &self.bars {
            let t = b.text(self.beats_per_bar);
            out.push(if !out.is_empty() && t == last { "%".into() } else { t.clone() });
            last = t;
        }
        out.join(" | ")
    }

    /// Mean of the bars' `sure`, leaving out bars where nothing was heard.
    pub fn sure(&self) -> f32 {
        let v: Vec<f32> = self.bars.iter().filter(|b| !b.silent).map(|b| b.sure).collect();
        if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
    }

    /// Bars (counted from 1) that matched poorly.
    pub fn unsure_bars(&self) -> Vec<u32> {
        self.bars.iter().filter(|b| !b.silent && b.sure < 0.5).map(|b| b.bar).collect()
    }
}

/// How eagerly a bar is split. Measured on the simulated test set in `tests/chords.rs`.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// What a split into two half bars has to gain, in match per beat summed over the bar.
    pub half: f32,
    /// What any other split has to gain, per chord added.
    pub other: f32,
    /// A chord held for a single beat has to gain this much more.
    pub one_beat: f32,
    /// Added to a chord whose root is the lowest note heard.
    pub bass: f32,
}

impl Default for Params {
    fn default() -> Self {
        Params { half: 0.1, other: 0.1, one_beat: 0.1, bass: 0.05 }
    }
}

struct Cand {
    label: String,
    root: u8,
    prior: f32,
    /// A triad or a power chord. A bar is cut using these only: a four-note chord can cover two
    /// triads side by side (Cm7 holds Cm and Eb) and would hide the change.
    plain: bool,
    template: [f32; 12],
}

fn candidates() -> Vec<Cand> {
    let mut v = Vec::new();
    for q in Quality::ALL {
        for r in 0..12u8 {
            let pcs: Vec<usize> = q.intervals().iter().map(|&i| ((r + i) % 12) as usize).collect();
            let w: Vec<f32> = (0..pcs.len()).map(|i| if i == 0 { 1.3 } else { 1.0 }).collect();
            let prior = match q {
                Quality::Major | Quality::Minor => 0.0,
                Quality::Power => 0.01,
                _ => 0.03,
            };
            let label = analyze::chords::chord_label(r, q);
            let plain = matches!(q, Quality::Major | Quality::Minor | Quality::Power);
            v.push(Cand { label, root: r, prior, plain, template: harmonic_template(&pcs, Some(&w)) });
        }
    }
    v
}

/// The time of a (fractional) beat counted from bar one: on the beats as they were tracked, which
/// follow a player who rushes or drags, and on the steady grid outside them.
fn time_at(g: &BeatGrid, beat: f64) -> f64 {
    let k = beat + g.downbeat as f64;
    let i = k.floor();
    if i >= 0.0 && (i as usize) + 1 < g.beats.len() {
        let i = i as usize;
        g.beats[i] + (k - i as f64) * (g.beats[i + 1] - g.beats[i])
    } else {
        g.time_of(beat)
    }
}

/// Sum of the chroma of the frames whose centre is in [t0, t1), with the number of frames and the
/// summed energy.
fn sum_frames(ch: &Chroma, t0: f64, t1: f64) -> ([f32; 12], [f32; 12], f32, f32) {
    let (mut c, mut b, mut n, mut e) = ([0.0f32; 12], [0.0f32; 12], 0.0f32, 0.0f32);
    for i in 0..ch.times.len() {
        if ch.times[i] >= t0 && ch.times[i] < t1 {
            for k in 0..12 {
                c[k] += ch.frames[i][k];
                b[k] += ch.bass[i][k];
            }
            n += 1.0;
            e += ch.energy[i];
        }
    }
    (c, b, n, e)
}

/// What one beat sounded like.
#[derive(Clone, Copy)]
struct Beat {
    chroma: [f32; 12],
    bass: [f32; 12],
    loud: bool,
}

/// Reads `bars` bars starting at bar `bar_start` (counted from bar one of `grid`) of `audio`.
/// `home` is the chord to write when nothing at all was heard before a bar (the key's chord).
pub fn read(audio: &[f32], rate: u32, grid: &BeatGrid, bar_start: i64, bars: u32, home: &str) -> Reading {
    read_with(audio, rate, grid, bar_start, bars, home, &Params::default())
}

pub fn read_with(audio: &[f32], rate: u32, grid: &BeatGrid, bar_start: i64, bars: u32, home: &str, p: &Params) -> Reading {
    let ch = chroma(audio, rate);
    read_chroma(&ch, grid, bar_start, bars, home, p)
}

#[doc(hidden)]
pub fn read_chroma(ch: &Chroma, grid: &BeatGrid, bar_start: i64, bars: u32, home: &str, p: &Params) -> Reading {
    let bpb = grid.beats_per_bar.max(1);
    let cands = candidates();
    let emax = ch.energy.iter().cloned().fold(1e-12f32, f32::max);
    // Each beat: its middle, away from where the chords either side of it leak in. The analysis
    // window is about a sixth of a second long, so a frame centred near a beat line hears both
    // sides of it.
    let beat_of = |k: i64| -> Beat {
        let (t0, t1) = (time_at(grid, k as f64), time_at(grid, k as f64 + 1.0));
        let len = (t1 - t0).max(1e-3);
        let m = (0.085f64).min(0.3 * len);
        let (c, b, n, e) = {
            let s = sum_frames(ch, t0 + m, t1 - 0.6 * m);
            if s.2 > 0.0 { s } else { sum_frames(ch, t0, t1) }
        };
        let loud = n > 0.0 && e / n > emax * 1e-3;
        let norm = |mut v: [f32; 12]| {
            if n > 0.0 {
                for x in v.iter_mut() {
                    *x /= n;
                }
            }
            v
        };
        Beat { chroma: norm(c), bass: norm(b), loud }
    };
    // Ways to cut a bar: the beats each chord starts on. Every cut for bars of up to eight beats,
    // else one chord or two halves.
    let cuts: Vec<Vec<u32>> = if bpb <= 8 {
        (0..1u32 << (bpb - 1)).map(|m| std::iter::once(0).chain((1..bpb).filter(|i| m & (1 << (i - 1)) != 0)).collect()).collect()
    } else {
        vec![vec![0], vec![0, bpb / 2]]
    };
    let mut out = Vec::new();
    let mut prev: Option<String> = None;
    let all: Vec<Vec<Beat>> = (0..bars as i64).map(|bi| (0..bpb as i64).map(|k| beat_of((bar_start + bi) * bpb as i64 + k)).collect()).collect();
    let folded = fold_repeats(&all);
    for bi in 0..bars as i64 {
        let first = (bar_start + bi) * bpb as i64;
        let beats: Vec<Beat> = folded[bi as usize].clone();
        let start_s = time_at(grid, first as f64);
        let heard = beats.iter().filter(|b| b.loud).count();
        if heard == 0 {
            let c = prev.clone().unwrap_or_else(|| home.to_string());
            out.push(Bar { bar: bi as u32 + 1, start_s, chords: vec![(0, c)], sure: 0.0, silent: true });
            continue;
        }
        let mut pick: Option<(f32, Vec<(u32, usize, f32)>)> = None;
        // How well each beat on its own fits each plain chord. A part's chord is the one that fits
        // its beats best taken together, and a part scores the sum over its beats: a beat that
        // does not belong costs the whole of its poor fit, which a blend of the part would hide.
        let fit: Vec<Vec<f32>> = beats
            .iter()
            .map(|b| {
                let bmax = b.bass.iter().cloned().fold(0.0, f32::max);
                cands
                    .iter()
                    .map(|k| {
                        if !b.loud || !k.plain {
                            return 0.0;
                        }
                        let mut s = cosine(&b.chroma, &k.template) - k.prior;
                        if bmax > 1e-6 && (b.bass[k.root as usize] - bmax).abs() < 1e-6 {
                            s += p.bass;
                        }
                        s
                    })
                    .collect()
            })
            .collect();
        'cut: for cut in &cuts {
            let mut segs: Vec<(u32, usize, f32)> = Vec::new();
            let mut score = 0.0f32;
            for (j, &s) in cut.iter().enumerate() {
                let e = cut.get(j + 1).copied().unwrap_or(bpb);
                let w = beats[s as usize..e as usize].iter().filter(|b| b.loud).count() as f32;
                // A chord must be heard: a part of the bar with nothing in it does not start one.
                if w == 0.0 {
                    continue 'cut;
                }
                let (ci, sum) = (0..cands.len())
                    .filter(|&i| cands[i].plain)
                    .map(|i| (i, (s..e).map(|k| fit[k as usize][i]).sum::<f32>()))
                    .max_by(|x, y| x.1.total_cmp(&y.1))
                    .unwrap();
                if let Some(last) = segs.last() {
                    // Two chords on the same root side by side (C and C7) are one chord played
                    // with a different touch, not a change.
                    if cands[last.1].root == cands[ci].root {
                        continue 'cut;
                    }
                }
                score += sum;
                segs.push((s, ci, sum / w));
            }
            let lens: Vec<u32> = cut.iter().enumerate().map(|(j, &s)| cut.get(j + 1).copied().unwrap_or(bpb) - s).collect();
            let half = cut.len() == 2 && bpb % 2 == 0 && cut[1] == bpb / 2;
            let extra = (cut.len() - 1) as f32;
            let mut cost = if half { p.half } else { extra * p.other };
            if bpb > 2 {
                cost += lens.iter().filter(|&&l| l == 1).count() as f32 * p.one_beat;
            }
            let total = score - cost;
            if pick.as_ref().map(|x| total > x.0).unwrap_or(true) {
                pick = Some((total, segs));
            }
        }
        let Some((_, segs)) = pick else {
            let c = prev.clone().unwrap_or_else(|| home.to_string());
            out.push(Bar { bar: bi as u32 + 1, start_s, chords: vec![(0, c)], sure: 0.0, silent: true });
            continue;
        };
        let sure = segs.iter().map(|s| s.2).sum::<f32>() / segs.len() as f32;
        // Each part is named as a triad or a power chord, the way the window has always written
        // kept chords: a guitar's ring makes a major seventh fit a plain chord too often.
        let chords: Vec<(u32, String)> = segs.iter().map(|s| (s.0, song_label(&cands[s.1].label))).collect();
        prev = chords.last().map(|c| c.1.clone());
        out.push(Bar { bar: bi as u32 + 1, start_s, chords, sure: sure.clamp(0.0, 1.0), silent: false });
    }
    Reading { beats_per_bar: bpb, bars: out }
}

/// The sound of each bar, all its loud beats together.
fn bar_sound(beats: &[Beat]) -> Option<[f32; 12]> {
    let mut v = [0.0f32; 12];
    let mut any = false;
    for b in beats.iter().filter(|b| b.loud) {
        any = true;
        for (x, y) in v.iter_mut().zip(b.chroma.iter()) {
            *x += y;
        }
    }
    any.then_some(v)
}

/// A riff or a vamp played round and round (Am7 | D9 for a minute) is read far better from all its
/// rounds together than bar by bar: one strum's noise, a string ringing on, a jazz chord that holds
/// a whole triad of another chord (D9 holds Am, Am7 holds C), all average out. When the bars repeat
/// with a short cycle (1, 2, 3, 4 or 8 bars, at least two rounds), each bar is read from the average
/// of every bar in its place in the cycle, unless it sounds clearly unlike that average (a turnaround
/// at the end), which is then read on its own.
/// How close a bar must sound to the average of its place in the cycle to be read from it.
const FOLD_MATCH: f32 = 0.95;
fn fold_repeats(all: &[Vec<Beat>]) -> Vec<Vec<Beat>> {
    let n = all.len();
    let sounds: Vec<Option<[f32; 12]>> = all.iter().map(|b| bar_sound(b)).collect();
    let sim = |p: usize| -> Option<f32> {
        let v: Vec<f32> = (0..n.saturating_sub(p)).filter_map(|i| Some(cosine(sounds[i].as_ref()?, sounds[i + p].as_ref()?))).collect();
        (v.len() >= p.max(2)).then(|| v.iter().sum::<f32>() / v.len() as f32)
    };
    let tried: Vec<(usize, f32)> = [1usize, 2, 3, 4, 8].iter().filter(|&&p| n >= 2 * p).filter_map(|&p| sim(p).map(|s| (p, s))).collect();
    let Some(best) = tried.iter().map(|t| t.1).reduce(f32::max) else {
        return all.to_vec();
    };
    if best < 0.9 {
        return all.to_vec();
    }
    let Some(&(p, _)) = tried.iter().find(|t| t.1 >= best - 0.015) else {
        return all.to_vec();
    };
    if std::env::var_os("SJ_DEBUG").is_some() {
        eprintln!("chords: the bars repeat every {p} (tried {tried:?}); each bar is read from all its rounds");
    }
    let bpb = all[0].len();
    let mut avg: Vec<Vec<Beat>> = vec![vec![Beat { chroma: [0.0; 12], bass: [0.0; 12], loud: false }; bpb]; p];
    let mut count = vec![vec![0usize; bpb]; p];
    for (i, bar) in all.iter().enumerate() {
        for (k, b) in bar.iter().enumerate().filter(|(_, b)| b.loud) {
            let a = &mut avg[i % p][k];
            for j in 0..12 {
                a.chroma[j] += b.chroma[j];
                a.bass[j] += b.bass[j];
            }
            a.loud = true;
            count[i % p][k] += 1;
        }
    }
    for (row, cnt) in avg.iter_mut().zip(&count) {
        for (a, &c) in row.iter_mut().zip(cnt) {
            if c > 0 {
                for j in 0..12 {
                    a.chroma[j] /= c as f32;
                    a.bass[j] /= c as f32;
                }
            }
        }
    }
    all.iter()
        .enumerate()
        .map(|(i, bar)| {
            let own = sounds[i];
            let place = bar_sound(&avg[i % p]);
            match (own, place) {
                // A bar where nothing was heard stays silent; one unlike its place is read on its own.
                (Some(o), Some(pl)) if cosine(&o, &pl) >= FOLD_MATCH => avg[i % p].iter().zip(bar).map(|(a, b)| Beat { loud: b.loud, ..*a }).collect(),
                _ => bar.clone(),
            }
        })
        .collect()
}

/// A label the song accepts.
fn song_label(l: &str) -> String {
    crate::song_chord(l).unwrap_or_else(|| l.to_string())
}
