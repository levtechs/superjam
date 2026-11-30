//! The guitars and the bass: right pitch, no clipping on hard chords, the same
//! audio for the same seed (also from two separately loaded instruments), and a
//! 3-minute part renders quickly. The sampled guitars are used when their
//! FreePats folders are installed; without them these tests check the synths.

use inst::{Note, load};
use std::time::Instant;

const RATE: u32 = 48_000;
const GUITARS: [&str; 3] = ["guitar", "nylon-guitar", "acoustic-guitar"];

/// Fundamental by autocorrelation over 0.15-0.85 s, searched near `expect`.
fn pitch(x: &[f32], expect: f64) -> f64 {
    let a = (0.15 * RATE as f64) as usize;
    let b = (0.85 * RATE as f64) as usize;
    let seg = &x[a..b.min(x.len())];
    let lag_of = |f: f64| RATE as f64 / f;
    let lo = lag_of(expect * 1.12) as usize;
    let hi = lag_of(expect / 1.12) as usize + 1;
    let corr = |lag: usize| -> f64 { seg.iter().zip(&seg[lag..]).map(|(p, q)| (*p as f64) * (*q as f64)).sum() };
    let (mut best, mut best_v) = (lo, f64::MIN);
    for lag in lo..=hi {
        let v = corr(lag);
        if v > best_v {
            best = lag;
            best_v = v;
        }
    }
    let (y0, y1, y2) = (corr(best - 1), best_v, corr(best + 1));
    let shift = 0.5 * (y0 - y2) / (y0 - 2.0 * y1 + y2);
    RATE as f64 / (best as f64 + shift)
}

fn cents(f: f64, want: f64) -> f64 {
    1200.0 * (f / want).log2()
}

fn one(name: &str, key: u8, vel: u8) -> Vec<f32> {
    let i = load(name).unwrap();
    let st = i.render(&[Note { start_s: 0.0, dur_s: 1.5, key, vel }], RATE, 2.0, 3);
    st.l.iter().zip(&st.r).map(|(a, b)| 0.5 * (a + b)).collect()
}

#[test]
fn guitars_play_in_tune() {
    for name in GUITARS {
        for key in [40u8, 45, 50, 55, 59, 64, 69, 76] {
            let want = inst::midi_hz(key as f64);
            let f = pitch(&one(name, key, 100), want);
            let c = cents(f, want);
            assert!(c.abs() < 20.0, "{name} key {key}: {f:.2} Hz is {c:.1} cents off {want:.2}");
        }
    }
}

#[test]
fn bass_plays_in_tune() {
    for key in [28u8, 33, 38, 43, 48, 55] {
        let want = inst::midi_hz(key as f64);
        let f = pitch(&one("bass", key, 100), want);
        let c = cents(f, want);
        assert!(c.abs() < 20.0, "bass key {key}: {f:.2} Hz is {c:.1} cents off {want:.2}");
    }
}

/// Six-string chords as hard as they come, with the bass under them.
fn hard_chords() -> Vec<Note> {
    let shapes: [[u8; 6]; 4] = [[40, 47, 52, 56, 59, 64], [45, 52, 57, 61, 64, 69], [43, 47, 50, 55, 59, 67], [52, 59, 64, 67, 71, 76]];
    let mut v = Vec::new();
    for bar in 0..8 {
        for beat in 0..4 {
            let t = bar as f64 * 2.0 + beat as f64 * 0.5;
            for &k in &shapes[bar % 4] {
                v.push(Note { start_s: t, dur_s: 0.45, key: k, vel: 127 });
            }
        }
    }
    v
}

#[test]
fn no_clipping() {
    for name in GUITARS.iter().copied().chain(["bass"]) {
        let notes: Vec<Note> = if name == "bass" {
            (0..32).map(|i| Note { start_s: i as f64 * 0.5, dur_s: 0.45, key: [28u8, 31, 33, 40][i % 4], vel: 127 }).collect()
        } else {
            hard_chords()
        };
        let st = load(name).unwrap().render(&notes, RATE, 17.0, 1);
        let peak = st.l.iter().chain(&st.r).fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak < 0.98, "{name}: peak {peak}");
        assert!(peak > 0.05, "{name}: too quiet, peak {peak}");
    }
}

#[test]
fn same_seed_same_audio_from_separate_loads() {
    let notes = hard_chords();
    for name in GUITARS.iter().copied().chain(["bass"]) {
        let a = load(name).unwrap().render(&notes[..48], RATE, 5.0, 42);
        let b = load(name).unwrap().render(&notes[..48], RATE, 5.0, 42);
        assert!(a.l == b.l && a.r == b.r, "{name}: not deterministic");
    }
}

/// A 3-minute comping part (a four-note chord on every beat at 120 bpm) and a
/// 3-minute bass line. Limits are for a debug build on a busy machine; the
/// times are printed for the record.
#[test]
fn three_minutes_render_quickly() {
    let shapes: [[u8; 4]; 4] = [[52, 56, 59, 64], [57, 61, 64, 69], [55, 59, 62, 67], [50, 54, 57, 62]];
    let mut chords = Vec::new();
    let mut line = Vec::new();
    for beat in 0..360 {
        let t = beat as f64 * 0.5;
        for &k in &shapes[(beat / 4) % 4] {
            chords.push(Note { start_s: t, dur_s: 0.4, key: k, vel: 70 + (beat % 3) as u8 * 15 });
        }
        line.push(Note { start_s: t, dur_s: 0.45, key: [28u8, 35, 33, 31][(beat / 4) % 4] + (beat % 2) as u8 * 7, vel: 90 });
    }
    for name in GUITARS.iter().copied().chain(["bass"]) {
        let notes = if name == "bass" { &line } else { &chords };
        let t = Instant::now();
        let st = load(name).unwrap().render(notes, RATE, 182.0, 5);
        let s = t.elapsed().as_secs_f64();
        eprintln!("{name}: 3 minutes in {s:.2} s");
        assert_eq!(st.l.len(), 182 * RATE as usize);
        assert!(s < 60.0, "{name}: 3 minutes took {s:.1} s");
    }
}
