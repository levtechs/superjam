//! Recorded drums stay human but never stick out (docs/drum-outliers.md).

use band::Inst;
use song::model::{DrumPart, Section, Song};
use song::perform::{index, section_drums};

fn groove(words: &str) -> String {
    let (c, _) = band::follow::search_words(index().unwrap(), words, 5);
    c.into_iter().find(|c| index().unwrap().find(&c.id).map(|f| f.meter == (4, 4)).unwrap_or(false)).expect("a groove").id
}

fn dp() -> DrumPart {
    serde_json::from_str("{}").unwrap()
}

fn song(style: &str, words: &str, intensity: f32) -> (Song, Section, DrumPart) {
    let mut s = Section::new("verse");
    s.bars = 8;
    s.tempo = 132.0;
    s.chords = "Am | Dm | E | Am".into();
    let part = DrumPart { groove: Some(groove(words)), intensity, ..dp() };
    s.drums = Some(part.clone());
    let song = Song { title: "t".into(), key: "A".into(), style: style.into(), seed: 3, sections: vec![s.clone()], order: vec!["verse".into()], ..Default::default() };
    (song, s, part)
}

fn crash_on_one(p: &band::Pattern) -> bool {
    p.hits.iter().any(|h| h.beat.abs() < 0.15 && Inst::of(h.key) == Some(Inst::Crash))
}

/// Per drum class in the section: hits at 2x the class median or more, and
/// hits more than 35 ms off the sixteenth grid when the class median is under 20 ms.
fn outliers(p: &band::Pattern) -> (usize, usize, usize) {
    let ms = p.beat_ms();
    let med = |mut v: Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    let (mut loud, mut off) = (0, 0);
    for inst in [Inst::Kick, Inst::Snare, Inst::Hat, Inst::Ride, Inst::Tom, Inst::Pedal] {
        let hs: Vec<_> = p.hits.iter().filter(|h| Inst::of(h.key) == Some(inst)).collect();
        if hs.len() < 4 {
            continue;
        }
        let mv = med(hs.iter().map(|h| h.vel as f64).collect());
        let o: Vec<f64> = hs.iter().map(|h| ((h.beat * 4.0 - (h.beat * 4.0).round()) / 4.0 * ms).abs()).collect();
        let mo = med(o.clone());
        loud += hs.iter().filter(|h| h.vel as f64 >= 2.0 * mv).count();
        if mo < 20.0 {
            off += o.iter().filter(|x| **x > 35.0).count();
        }
    }
    (loud, off, p.hits.len())
}

#[test]
fn a_quiet_bossa_starts_without_a_crash() {
    let (s, sec, part) = song("bossa", "bossa", 0.35);
    let (p, _) = section_drums(&s, &sec, &part, 1, false, true, 11).unwrap();
    assert!(!crash_on_one(&p), "soft style at low intensity should not crash");
    // Loud enough and it does, at the groove's level.
    let part = DrumPart { intensity: 0.85, ..part };
    let (p, _) = section_drums(&s, &sec, &part, 1, false, true, 11).unwrap();
    assert!(crash_on_one(&p), "a loud part asks for its crash");
    let c = p.hits.iter().find(|h| h.beat.abs() < 0.15 && Inst::of(h.key) == Some(Inst::Crash)).unwrap();
    let (_, top) = band::edit::groove_level(&p, None).unwrap();
    assert!(c.vel as f64 <= top + 0.5, "crash {} over the groove's loudest {top}", c.vel);
    // And never when the part says no.
    let part = DrumPart { crash: false, ..part };
    let (p, _) = section_drums(&s, &sec, &part, 1, false, true, 11).unwrap();
    assert!(!crash_on_one(&p));
}

#[test]
fn played_sections_have_almost_no_outliers() {
    for (style, words, i) in [("bossa", "bossa", 0.35), ("bossa", "bossa", 0.85), ("rock", "rock 120", 0.6), ("rock", "rock 120", 1.0)] {
        let (s, sec, part) = song(style, words, i);
        let (p, _) = section_drums(&s, &sec, &part, 1, false, true, 5).unwrap();
        let (loud, off, n) = outliers(&p);
        assert!(loud + off <= n / 100 + 1, "{style} {i}: {loud} loud, {off} off of {n}");
        assert!(p.hits.iter().all(|h| h.vel < 127), "{style} {i}: a hit pinned at the top");
    }
}

#[test]
fn intensity_moves_accents_with_the_rest() {
    use song::perform::intensity_vel;
    let (q, a) = (30u8, 90u8);
    let soft = intensity_vel(a, 0.2) as f64 / intensity_vel(q, 0.2) as f64;
    assert!((soft - 3.0).abs() < 0.15, "ratio {soft}");
    assert!(intensity_vel(a, 0.2) < a);
    // Near the top accents round off instead of all reaching 127.
    assert!(intensity_vel(110, 1.0) > intensity_vel(100, 1.0));
    assert!(intensity_vel(120, 1.0) < 127);
}
