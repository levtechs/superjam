//! Played drums stay human but never stick out (docs/drum-outliers.md).

use band::edit;
use band::{Inst, Pattern};

/// Eight bars of a quiet groove with small, varied timing: hats on eighths
/// (accented "and" of 2 in every bar, a deliberate spot accent), rim on 2 and 4.
fn quiet(bars: u32) -> Pattern {
    let mut p = Pattern::new(120.0, (4, 4), bars);
    let ms = p.beat_ms();
    for bar in 0..bars {
        let o = bar as f64 * 4.0;
        for i in 0..8 {
            let jit = (((bar * 8 + i) * 37 % 11) as f64 - 5.0) / ms; // -5..+5 ms
            let v = if i == 3 { 55 } else { 28 + ((bar + i) % 5) as u8 };
            p.add(o + i as f64 * 0.5 + jit, 42, v);
        }
        p.add(o, 36, 40);
        p.add(o + 2.5, 36, 38);
        p.add(o + 1.0, 37, 35);
        p.add(o + 3.0, 37, 36);
    }
    p.sort();
    p
}

fn at(p: &Pattern, key: u8, beat: f64) -> &band::DrumHit {
    p.hits.iter().filter(|h| h.key == key).min_by(|a, b| (a.beat - beat).abs().partial_cmp(&(b.beat - beat).abs()).unwrap()).unwrap()
}

#[test]
fn softer_scales_accents_too() {
    let mut p = quiet(2);
    p.add(5.0, 37, 120);
    p.sort();
    let s = edit::softer(&p, 0.5);
    let loud = at(&s, 37, 5.0).vel;
    assert!(loud < 80, "accent kept at {loud}");
    // And the ratio to the quiet notes shrinks, not grows.
    let q = at(&s, 37, 1.0).vel as f64;
    assert!((loud as f64 / q) <= 120.0 / 35.0);
}

#[test]
fn a_lone_loud_hit_comes_back_near_its_neighbours() {
    let mut p = quiet(8);
    // A full snare-level hit on the rim in bar 3, and a loud hat 16th.
    p.hits.retain(|h| !(h.key == 37 && (h.beat - 13.0).abs() < 0.1));
    p.add(13.0, 37, 110);
    p.add(17.25, 42, 100);
    p.sort();
    let k = edit::keep_in_range(&p, &[], 0.35);
    let rim = at(&k, 37, 13.0).vel;
    assert!(rim < 70, "rim {rim}");
    assert!(at(&k, 42, 17.25).vel < 60);
    // The spot accent the drummer plays in every bar stays an accent.
    let acc = at(&k, 42, 1.5).vel;
    assert!(acc >= 50, "spot accent flattened to {acc}");
    // Ordinary hits are untouched.
    assert_eq!(at(&k, 36, 8.0).vel, 40);
}

#[test]
fn a_far_late_hit_is_pulled_in_not_removed() {
    let mut p = quiet(8);
    let ms = p.beat_ms();
    p.add(20.5 + 0.5 * 0.25 * 0.9, 36, 39); // ~56 ms late kick on the "and"
    p.sort();
    let before = p.hits.len();
    let k = edit::keep_in_range(&p, &[], 0.5);
    assert_eq!(k.hits.len(), before);
    let h = at(&k, 36, 20.6);
    let off = (h.beat - 20.5) * ms;
    assert!(off > 5.0 && off <= 34.0, "off {off} ms");
    // Hits already inside the drummer's spread do not move at all.
    let same = p.hits.iter().zip(&k.hits).filter(|(a, b)| a.beat.to_bits() == b.beat.to_bits()).count();
    assert!(same >= before - 2);
}

#[test]
fn half_time_keeps_offsets_in_ms() {
    let mut p = Pattern::new(100.0, (4, 4), 1);
    let ms = p.beat_ms();
    p.add(1.0 + 12.0 / ms, 38, 90); // snare 12 ms late on 2
    p.add(0.5 - 8.0 / ms, 36, 90); // kick 8 ms early on the "and" of 1
    p.sort();
    let h = edit::half_time(&p);
    assert_eq!(h.bpm, p.bpm);
    let s = h.hits.iter().find(|x| x.key == 38).unwrap();
    assert!(((s.beat - 2.0) * ms - 12.0).abs() < 0.01, "snare {}", (s.beat - 2.0) * ms);
    let k = h.hits.iter().find(|x| x.key == 36).unwrap();
    assert!(((k.beat - 1.0) * ms + 8.0).abs() < 0.01, "kick {}", (k.beat - 1.0) * ms);
}

#[test]
fn fills_follow_the_groove_level() {
    let p = quiet(4);
    let (q80, top) = edit::groove_level(&p, Some(3)).unwrap();
    let f = edit::add_fill(&p, 3, 2.0, 9);
    let fill: Vec<_> = f.hits.iter().filter(|h| h.beat >= 14.0 - 0.1 && matches!(Inst::of(h.key), Some(Inst::Snare | Inst::Tom))).collect();
    assert!(fill.len() >= 6);
    assert!(fill.iter().all(|h| h.vel as f64 <= top), "fill louder than the groove");
    assert!(fill.iter().all(|h| h.vel as f64 >= q80 * 0.6));
    // No crash dropped on the next downbeat by the fill.
    assert_eq!(f.count(Inst::Crash), 0);
    // A recorded fill twice as loud as the groove is scaled to it.
    let mut r = quiet(4);
    for i in 0..8 {
        r.add(14.0 + i as f64 * 0.25, if i < 4 { 38 } else { 45 }, 110);
    }
    r.sort();
    let k = edit::keep_in_range(&r, &[3], 0.35);
    let loud = k.hits.iter().filter(|h| h.beat >= 14.0 - 0.1 && h.beat < 15.7 && matches!(Inst::of(h.key), Some(Inst::Snare | Inst::Tom))).map(|h| h.vel).max().unwrap();
    assert!((loud as f64) < 2.0 * 40.0, "fill at {loud}");
}
