//! Reading the notes out of a single-note guitar take, with the player's timing, loudness and
//! lengths, slides (a pitch change with no new pluck) and dead notes (a pluck with no pitch).

use analyze::notes::{PitchTrack, notes_from_track};
use analyze::onset::{Onset, onsets};
use serde::Serialize;

/// One note read from the take.
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct ReadNote {
    pub start_s: f64,
    pub dur_s: f64,
    /// Guitar pitch (MIDI). The bass plays `midi - 12`.
    pub midi: u8,
    /// 1..127, from the note's peak level relative to the loudest note.
    pub vel: u8,
    /// Reached by sliding from the previous note (no pluck of its own).
    pub slid: bool,
    /// A pluck with no clear pitch (fretting hand muting the string).
    pub dead: bool,
    pub level_db: f32,
}

/// Onset times of the take (seconds).
pub fn plucks(x: &[f32], sr: u32) -> Vec<Onset> {
    onsets(x, sr)
}

/// Notes of a single-line take.
pub fn read(x: &[f32], sr: u32, tr: &PitchTrack) -> Vec<ReadNote> {
    let ons = plucks(x, sr);
    let raw = notes_from_track(tr, &ons);
    let near_onset = |t: f64, w: f64| ons.iter().any(|o| (o.time - t).abs() <= w);
    let mut out: Vec<ReadNote> = vec![];
    for n in raw.iter() {
        let picked = near_onset(n.start, 0.04);
        let prev = out.last().copied();
        // The glide of a slide produces short in-between fragments with no pluck: fold them in.
        if !picked && n.length < 0.07 {
            if let Some(p) = out.last_mut() {
                if n.start - (p.start_s + p.dur_s) < 0.05 {
                    continue;
                }
            }
        }
        let slid = !picked && prev.is_some_and(|p| n.start - (p.start_s + p.dur_s) < 0.09 && p.midi != n.midi);
        // a repeated pitch with no pluck is the same note carried on
        if !picked && let Some(p) = out.last_mut() {
            if p.midi == n.midi && n.start - (p.start_s + p.dur_s) < 0.06 {
                p.dur_s = n.start + n.length - p.start_s;
                p.level_db = p.level_db.max(n.level_db);
                continue;
            }
        }
        // a slid note's predecessor lasts until the glide starts
        out.push(ReadNote { start_s: n.start, dur_s: n.length, midi: n.midi, vel: 0, slid, dead: false, level_db: n.level_db });
    }
    // Plucks with no note near them: dead notes, at the pitch of the nearest note. A dead note
    // is struck about as hard as the others; faint "plucks" are string and hand noise.
    let mut lv: Vec<f32> = out.iter().map(|n| n.level_db).collect();
    lv.sort_by(f32::total_cmp);
    let typical = lv.get(lv.len() / 2).copied().unwrap_or(-200.0);
    for o in &ons {
        let covered = out.iter().any(|n| o.time >= n.start_s - 0.05 && o.time < n.start_s + n.dur_s - 0.02);
        if covered {
            continue;
        }
        let i0 = (o.time * sr as f64) as usize;
        let i1 = (i0 + (0.03 * sr as f64) as usize).min(x.len());
        if i0 >= i1 {
            continue;
        }
        let pk = x[i0..i1].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let level_db = 20.0 * pk.max(1e-9).log10();
        if level_db < typical - 12.0 {
            continue;
        }
        let near = out.iter().min_by(|a, b| (a.start_s - o.time).abs().total_cmp(&(b.start_s - o.time).abs()));
        let midi = near.map(|n| n.midi).unwrap_or(40);
        out.push(ReadNote { start_s: o.time, dur_s: 0.05, midi, vel: 0, slid: false, dead: true, level_db });
    }
    out.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
    // Use onset times for note starts (they are sharper than the pitch track's).
    for n in out.iter_mut() {
        if n.slid || n.dead {
            continue;
        }
        if let Some(o) = ons.iter().filter(|o| (o.time - n.start_s).abs() <= 0.04).min_by(|a, b| (a.time - n.start_s).abs().total_cmp(&(b.time - n.start_s).abs())) {
            let end = n.start_s + n.dur_s;
            n.start_s = o.time;
            n.dur_s = (end - o.time).max(0.03);
        }
    }
    // Dead (muted) notes: a pluck whose sound dies within a few tens of milliseconds. A fretted
    // note, even a short staccato one, keeps ringing at least until the next pluck.
    let win = |t: f64| {
        let a = ((t * sr as f64) as usize).min(x.len());
        let b = (a + (0.012 * sr as f64) as usize).min(x.len());
        crate::dsp::rms(&x[a..b])
    };
    for i in 0..out.len() {
        let n = out[i];
        if n.dead || n.slid || n.dur_s > 0.12 {
            continue;
        }
        let next = out.get(i + 1).map(|m| m.start_s).unwrap_or(f64::INFINITY);
        let late = n.start_s + 0.055;
        if late + 0.012 > next {
            continue;
        }
        let early = win(n.start_s + 0.003);
        if crate::dsp::db(early) - crate::dsp::db(win(late)) > 15.0 {
            out[i].dead = true;
            out[i].dur_s = out[i].dur_s.min(0.06);
        }
    }
    // A note ends where the next one starts at the latest (single line).
    for i in 0..out.len().saturating_sub(1) {
        let next = out[i + 1].start_s;
        if out[i].start_s + out[i].dur_s > next {
            out[i].dur_s = (next - out[i].start_s).max(0.02);
        }
    }
    velocities(&mut out);
    out
}

/// Velocity from peak level: the loudest note is 120, 30 dB below it is 40.
fn velocities(v: &mut [ReadNote]) {
    let top = v.iter().filter(|n| !n.dead).map(|n| n.level_db).fold(-200.0f32, f32::max);
    for n in v.iter_mut() {
        let rel = (n.level_db - top).clamp(-30.0, 0.0);
        let mut vel = 120.0 + rel * (80.0 / 30.0);
        if n.dead {
            vel *= 0.8;
        }
        n.vel = vel.round().clamp(1.0, 127.0) as u8;
    }
}

/// A beat grid to tighten the timing toward.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub bpm: f64,
    /// Time of any beat (seconds).
    pub beat0_s: f64,
    /// Grid steps per beat (2 = eighths, 4 = sixteenths).
    pub div: u32,
    /// 0 keeps the player's timing, 1 snaps fully.
    pub amount: f64,
}

pub fn tighten(notes: &mut [ReadNote], g: &Grid) {
    let step = 60.0 / g.bpm / g.div.max(1) as f64;
    for n in notes.iter_mut() {
        let end = n.start_s + n.dur_s;
        let q = g.beat0_s + ((n.start_s - g.beat0_s) / step).round() * step;
        let ns = n.start_s + (q - n.start_s) * g.amount.clamp(0.0, 1.0);
        let qe = g.beat0_s + ((end - g.beat0_s) / step).round() * step;
        let ne = end + (qe - end) * g.amount.clamp(0.0, 1.0) * 0.5;
        n.start_s = ns.max(0.0);
        n.dur_s = (ne - n.start_s).max(0.03);
    }
}

/// Note-reading score against known notes.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Score {
    pub truth: usize,
    pub found: usize,
    /// Right pitch and start within the window.
    pub hits: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
    /// Matched by start but an octave off.
    pub octave_errors: usize,
    /// Matched by start, other wrong pitch.
    pub pitch_errors: usize,
    pub mean_start_err_ms: f64,
    /// Truth dead notes read as dead / truth slides read as slid.
    pub dead_found: usize,
    pub dead_truth: usize,
    pub slides_found: usize,
    pub slides_truth: usize,
    /// Read as dead or slid where the truth is a plain pluck.
    pub false_dead: usize,
    pub false_slides: usize,
}

/// `truth` as (start, midi, dead, slid). Pitch must match exactly; dead notes match by start only.
pub fn score(found: &[ReadNote], truth: &[(f64, u8, bool, bool)], window_s: f64) -> Score {
    let mut used = vec![false; found.len()];
    let mut s = Score { truth: truth.len(), found: found.len(), ..Default::default() };
    let mut err = 0.0;
    for &(t, m, dead, slid) in truth {
        s.dead_truth += dead as usize;
        s.slides_truth += slid as usize;
        let w = if slid { window_s * 2.0 } else { window_s };
        let best = (0..found.len())
            .filter(|&i| !used[i] && (found[i].start_s - t).abs() <= w)
            .min_by(|&a, &b| (found[a].start_s - t).abs().total_cmp(&(found[b].start_s - t).abs()));
        let Some(i) = best else { continue };
        let f = found[i];
        let ok = if dead { f.dead || f.dur_s < 0.1 } else { f.midi == m && !f.dead };
        if ok {
            used[i] = true;
            s.hits += 1;
            err += (f.start_s - t).abs();
            s.dead_found += (dead && f.dead) as usize;
            s.slides_found += (slid && f.slid) as usize;
            s.false_dead += (!dead && f.dead) as usize;
            s.false_slides += (!slid && f.slid) as usize;
        } else if (f.midi as i32 - m as i32).abs() == 12 {
            used[i] = true;
            s.octave_errors += 1;
        } else {
            used[i] = true;
            s.pitch_errors += 1;
        }
    }
    s.precision = if s.found > 0 { s.hits as f64 / s.found as f64 } else { 0.0 };
    s.recall = if s.truth > 0 { s.hits as f64 / s.truth as f64 } else { 0.0 };
    s.f1 = if s.precision + s.recall > 0.0 { 2.0 * s.precision * s.recall / (s.precision + s.recall) } else { 0.0 };
    s.mean_start_err_ms = if s.hits > 0 { 1000.0 * err / s.hits as f64 } else { 0.0 };
    s
}
