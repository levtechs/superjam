//! Tests that need no dataset: hand-written patterns only.

use band::bass::{self, BassOptions, FeelHint};
use band::edit;
use band::feel::{humanize, Controls};
use band::tab::{from_tab, to_tab};
use band::{flatten, Inst, Pattern};

/// Two bars of a plain rock beat as a sequencer or an AI would write it.
fn rock() -> Pattern {
    let mut p = Pattern::new(110.0, (4, 4), 2);
    for bar in 0..2 {
        let o = bar as f64 * 4.0;
        for i in 0..8 {
            p.add(o + i as f64 * 0.5, 42, 90);
        }
        p.add(o, 36, 100);
        p.add(o + 2.5, 36, 100);
        p.add(o + 1.0, 38, 105);
        p.add(o + 3.0, 38, 105);
    }
    p.sort();
    p
}

#[test]
fn humanize_works_on_hand_written_and_is_deterministic() {
    let p = rock();
    let a = humanize(&p, "rock", &Controls::default(), 7);
    let b = humanize(&p, "rock", &Controls::default(), 7);
    let c = humanize(&p, "rock", &Controls::default(), 8);
    assert_eq!(a.hits.len(), p.hits.len());
    assert_eq!(format!("{:?}", a.hits), format!("{:?}", b.hits));
    assert_ne!(format!("{:?}", a.hits), format!("{:?}", c.hits));
    // Moves hits off the grid, but by drummer-sized amounts (< 60 ms).
    let ms = p.beat_ms();
    let mut moved = 0;
    for (h, o) in a.hits.iter().zip(&p.hits) {
        let d = (h.beat - o.beat).abs() * ms;
        assert!(d < 60.0, "offset {d} ms");
        if d > 0.5 {
            moved += 1;
        }
    }
    assert!(moved > p.hits.len() / 2);
    // Hats are not all the same loudness any more.
    let hv: Vec<u8> = a.hits.iter().filter(|h| h.key == 42).map(|h| h.vel).collect();
    assert!(hv.iter().max() != hv.iter().min());
}

#[test]
fn tightness_shrinks_spread() {
    let p = rock();
    let spread = |t: f32| {
        let c = Controls { tightness: t, ..Controls::default() };
        let h = humanize(&p, "rock", &c, 3);
        let ms = p.beat_ms();
        let d: Vec<f64> = h.hits.iter().map(|x| (x.beat - (x.beat * 2.0).round() / 2.0) * ms).collect();
        let m = d.iter().sum::<f64>() / d.len() as f64;
        (d.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / d.len() as f64).sqrt()
    };
    assert!(spread(1.0) < spread(0.0));
}

#[test]
fn flatten_is_rigid() {
    let h = humanize(&rock(), "funk", &Controls::default(), 1);
    let f = flatten(&h);
    for x in &f.hits {
        assert!(((x.beat * 4.0) - (x.beat * 4.0).round()).abs() < 1e-9);
    }
    let kv: Vec<u8> = f.hits.iter().filter(|h| h.key == 36).map(|h| h.vel).collect();
    assert!(kv.windows(2).all(|w| w[0] == w[1]));
}

#[test]
fn tab_round_trip_keeps_feel() {
    let h = humanize(&rock(), "rock", &Controls::default(), 11);
    let t = to_tab(&h, true);
    let back = from_tab(&t).unwrap();
    assert_eq!(back.hits.len(), h.hits.len());
    let ms = h.beat_ms();
    let mut a = h.hits.clone();
    let mut b = back.hits.clone();
    a.sort_by(|x, y| (x.key, x.beat).partial_cmp(&(y.key, y.beat)).unwrap());
    b.sort_by(|x, y| (x.key, x.beat).partial_cmp(&(y.key, y.beat)).unwrap());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.key, y.key);
        assert!((x.beat - y.beat).abs() * ms <= 1.0);
        assert!((x.vel as i32 - y.vel as i32).abs() <= 1);
    }
}

#[test]
fn tab_parses_hand_written() {
    let t = "tempo 95 meter 4/4 grid 4 bars 1\nHH|x-x-x-x-x-x-x-x-|\nSD|----X-------X---|\nBD|X-------X-x-----|\n";
    let p = from_tab(&t).unwrap();
    assert_eq!(p.count(Inst::Kick), 3);
    assert_eq!(p.count(Inst::Snare), 2);
    assert!(p.count(Inst::Hat) >= 8);
    assert_eq!(p.bpm, 95.0);
}

#[test]
fn edits_keep_offsets() {
    let h = humanize(&rock(), "rock", &Controls::default(), 5);
    let ms = h.beat_ms();
    let off = |p: &Pattern, key: u8| -> Vec<i64> {
        p.hits.iter().filter(|x| x.key == key).map(|x| ((x.beat - (x.beat * 4.0).round() / 4.0) * ms * 10.0).round() as i64).collect()
    };
    // hats to ride: same offsets, new key.
    let r = edit::hats_to_ride(&h);
    assert_eq!(r.count(Inst::Hat), 0);
    assert_eq!(off(&h, 42), off(&r, 51));
    // softer keeps timing exactly.
    let s = edit::softer(&h, 0.3);
    assert_eq!(s.hits.iter().map(|x| x.beat.to_bits()).collect::<Vec<_>>(), h.hits.iter().map(|x| x.beat.to_bits()).collect::<Vec<_>>());
    assert!(s.hits.iter().zip(&h.hits).all(|(a, b)| a.vel <= b.vel));
    // every named edit runs and keeps the length.
    for name in ["half time", "double time", "hats to ride", "simpler", "busier", "swing", "fill", "softer"] {
        let e = edit::apply(&h, name, 1).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(e.bars(), h.bars(), "{name}");
        assert!(!e.hits.is_empty(), "{name}");
    }
    assert!(edit::simpler(&h).hits.len() < h.hits.len());
    assert!(edit::busier(&h, 2).hits.len() > h.hits.len());
}

#[test]
fn bass_styles_play_in_range() {
    let styles = bass::builtin_styles();
    for n in ["root8", "root5", "walking", "bossa"] {
        assert!(styles.iter().any(|s| s.name == n), "missing {n}");
    }
    let chords: Vec<_> = ["C", "Am7", "F/A", "G7"].iter().map(|c| bass::parse_chord(c).unwrap()).collect();
    assert_eq!(chords[2].bass, 9);
    assert_eq!(chords[1].root, 9);
    for s in &styles {
        let o = BassOptions::default();
        let notes = bass::generate(s, &chords, 120.0, s.beats_per_bar, 4, &o, 1);
        assert!(!notes.is_empty(), "{}", s.name);
        for n in &notes {
            // Chord tones stay in low..high; octave notes may reach a fifth above.
            assert!(n.key >= o.low && n.key <= o.high + 7, "{} {}", s.name, n.key);
        }
        let busy = bass::generate(s, &chords, 120.0, s.beats_per_bar, 4, &BassOptions { busier: true, ..o.clone() }, 1);
        let simple = bass::generate(s, &chords, 120.0, s.beats_per_bar, 4, &BassOptions { simpler: true, ..o.clone() }, 1);
        assert!(busy.len() >= notes.len() && simple.len() <= notes.len(), "{}", s.name);
    }
    // Root eighths: every downbeat is the chord root (or slash bass).
    let r8 = styles.iter().find(|s| s.name == "root8").unwrap();
    let notes = bass::generate(r8, &chords, 120.0, 4.0, 4, &BassOptions::default(), 1);
    for (bar, want) in [0u8, 9, 9, 7].iter().enumerate() {
        let n = notes.iter().min_by(|a, b| (a.beat - bar as f64 * 4.0).abs().partial_cmp(&(b.beat - bar as f64 * 4.0).abs()).unwrap()).unwrap();
        assert_eq!(n.key % 12, *want, "bar {bar}");
    }
}

#[test]
fn bass_follows_kick() {
    let styles = bass::builtin_styles();
    let s = styles.iter().find(|s| s.name == "root8").unwrap();
    let chords = vec![bass::parse_chord("E").unwrap()];
    let p = humanize(&rock(), "rock", &Controls::default(), 2);
    let o = BassOptions { follow_kick: true, ..BassOptions::default() };
    let notes = bass::generate_with_kick(s, &chords, p.bpm, 4.0, 2, &o, Some(&p), 1);
    let kicks: Vec<f64> = p.hits.iter().filter(|h| h.key == 36).map(|h| h.beat).collect();
    assert_eq!(notes.len(), kicks.len());
    for n in &notes {
        assert!(kicks.iter().any(|k| (k - n.beat).abs() * p.beat_ms() < 15.0));
    }
}

#[test]
fn bass_suggestions() {
    let styles = bass::builtin_styles();
    let slow_swing = bass::suggest(&styles, 140.0, &FeelHint { swing: 0.9, density: 2.0, beats_per_bar: 4.0, genre: Some("jazz".into()) });
    assert_eq!(slow_swing.len(), 3);
    assert_eq!(slow_swing[0].name, "walking");
    let bossa = bass::suggest(&styles, 130.0, &FeelHint { swing: 0.0, density: 2.0, beats_per_bar: 4.0, genre: Some("bossa".into()) });
    assert_eq!(bossa[0].name, "bossa");
    let waltz = bass::suggest(&styles, 120.0, &FeelHint { swing: 0.0, density: 1.0, beats_per_bar: 3.0, genre: None });
    assert_eq!(waltz[0].name, "waltz");
}
