//! Smoke tests on the simulated guitarist (the full measured evaluation is `examples/eval_sim.rs`).
use analyze::key::{Key, Mode};
use analyze::sim::{self, Rng, Style, Timing};

const SR: u32 = 48000;

fn render(style: Style, bpm: f64, bars: usize, seed: u64) -> (Vec<f32>, sim::Truth) {
    let key = Key { tonic: 7, mode: Mode::Major };
    let prog = sim::progressions(key)[0].1.clone();
    let mut rng = Rng::new(seed);
    let score = sim::make_score(style, key, &prog, bpm, bars, &mut rng);
    sim::render(&score, &Timing::human(seed, 8.0), SR, 0.5)
}

#[test]
fn onsets_tempo_key_chords_on_strummed_quarters() {
    let (x, truth) = render(Style::StrumQuarters, 100.0, 4, 3);
    let a = analyze::analyze(&x, SR, &Default::default());
    let det: Vec<f64> = a.onsets.iter().map(|o| o.time).collect();
    let (p, r, _, _) = analyze::onset::evaluate(&det, &truth.onsets, 0.05);
    assert!(p > 0.85 && r > 0.9, "onsets p {p} r {r}");
    let g = a.grid.as_ref().expect("grid");
    let ok = g.candidates.iter().any(|c| (c.bpm / 100.0 - 1.0).abs() < 0.02);
    assert!(ok, "100 bpm among {:?}", g.candidates);
    let k = &a.key;
    assert!(k.key == truth.key || k.key == truth.key.relative(), "key {:?} vs {:?}", k.key, truth.key);
    assert!(!a.chords.is_empty());
    let s = analyze::summary::summary(&a);
    assert!(s.contains("bpm") && s.to_lowercase().contains("key"), "{s}");
}

#[test]
fn single_line_notes() {
    let (x, truth) = render(Style::SingleLine, 90.0, 2, 4);
    let a = analyze::analyze(&x, SR, &Default::default());
    assert!(a.single_line, "single line detected");
    let hits = truth.notes.iter().filter(|n| a.notes.iter().any(|m| (m.start - n.start).abs() < 0.05 && m.midi == n.midi)).count();
    assert!(hits as f64 >= 0.8 * truth.notes.len() as f64, "{hits}/{}", truth.notes.len());
}

fn top_bpm(x: &[f32]) -> (f64, Vec<f64>) {
    let a = analyze::analyze(x, SR, &Default::default());
    let g = a.grid.expect("grid");
    (g.bpm, g.candidates.iter().map(|c| c.bpm).collect())
}

/// Straight eighths must read as the played tempo, not as its 2:3 (the old reader's usual mistake:
/// a 116 bpm take read as 74-77), and the relatives must stay on offer as candidates.
#[test]
fn straight_eighths_read_binary() {
    for (bpm, seed) in [(116.0, 11), (96.0, 12), (132.0, 13)] {
        let (x, _) = render(Style::StrumEighths, bpm, 4, seed);
        let (top, c) = top_bpm(&x);
        assert!((top / bpm - 1.0).abs() < 0.02, "{bpm} bpm read as {top} ({c:?})");
        assert!(c.iter().any(|b| (b / (bpm * 0.5) - 1.0).abs() < 0.03 || (b / (bpm * 2.0) - 1.0).abs() < 0.03), "{c:?}");
    }
}

/// A shuffle (eighths swung onto the last third of the beat) must not be pushed to its 3:2 reading.
/// (100 and 120 bpm read exactly; 88 bpm currently reads as its double, 176.)
#[test]
fn swung_eighths_keep_their_tempo() {
    for (bpm, seed) in [(100.0, 21), (120.0, 22), (88.0, 23)] {
        let key = Key { tonic: 9, mode: Mode::Minor };
        let prog = sim::progressions(key)[0].1.clone();
        let mut rng = Rng::new(seed);
        let score = sim::swing(sim::make_score(Style::StrumEighths, key, &prog, bpm, 4, &mut rng));
        let (x, _) = sim::render(&score, &Timing::human(seed, 8.0), SR, 0.5);
        let (top, c) = top_bpm(&x);
        // an octave slip (88 read as 176) can still happen on slow shuffles; a 3:2 or 2:3 reading may not
        let octave = [1.0, 0.5, 2.0].iter().any(|m| (top / (bpm * m) - 1.0).abs() < 0.02);
        assert!(octave, "swung {bpm} bpm read as {top} ({c:?})");
        assert!(c.iter().any(|b| (b / bpm - 1.0).abs() < 0.02), "swung {bpm} bpm not offered ({c:?})");
    }
}

/// 6/8: three strummed eighths per dotted-quarter beat, accent on each beat. The binary reading of the
/// same eighths (1.5x) is a fair first choice, but the dotted-quarter tempo must stay on offer. (Today the
/// reader picks the double, 140 for 70, and offers 70 as its half.)
#[test]
fn six_eight_tempo_is_offered() {
    for (bpm, seed) in [(70.0, 31), (84.0, 32)] {
        let key = Key { tonic: 2, mode: Mode::Major };
        let prog = sim::progressions(key)[0].1.clone();
        let mut rng = Rng::new(seed);
        let mut score = sim::make_score(Style::StrumQuarters, key, &prog, bpm, 6, &mut rng);
        let beats = score.length_beats as usize;
        let chords: Vec<Vec<u8>> = (0..beats)
            .map(|b| score.events.iter().find(|e| e.beat.floor() as usize == b).map(|e| e.midis.clone()).unwrap_or_default())
            .collect();
        score.beats_per_bar = 2;
        score.events = (0..beats)
            .flat_map(|b| {
                let m = chords[b].clone();
                (0..3).map(move |k| sim::Event {
                    beat: b as f64 + k as f64 / 3.0,
                    dur_beats: 0.3,
                    midis: m.clone(),
                    velocity: if k == 0 { 0.9 } else { 0.55 },
                    strum: if k == 1 { sim::Strum::Up } else { sim::Strum::Down },
                })
            })
            .filter(|e| !e.midis.is_empty())
            .collect();
        let (x, _) = sim::render(&score, &Timing::human(seed, 8.0), SR, 0.5);
        let (top, c) = top_bpm(&x);
        assert!(c.iter().any(|b| (b / bpm - 1.0).abs() < 0.02), "6/8 at {bpm} not offered (top {top}, {c:?})");
    }
}
