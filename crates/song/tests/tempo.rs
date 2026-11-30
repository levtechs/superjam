//! Changing a song's tempo: sequenced parts follow, recorded takes are stretched with their pitch
//! kept, and going back gives back exactly what was there.

use song::model::{BassPart, DrumPart, Section, Song, Take};
use song::perform::{index, perform};
use std::path::{Path, PathBuf};

const RATE: u32 = 48000;
const F0: f64 = 196.0;

fn groove(words: &str) -> String {
    let (c, _) = band::follow::search_words(index().unwrap(), words, 5);
    c.into_iter().find(|c| index().unwrap().find(&c.id).map(|f| f.meter == (4, 4)).unwrap_or(false)).expect("a groove").id
}

/// A plucked note on every beat at `bpm` for `bars` bars of 4/4: a decaying tone on G3 with a
/// few harmonics, a little wider on the right. Stereo.
fn plucks(bpm: f64, bars: usize, rate: u32) -> Vec<Vec<f32>> {
    let beat = 60.0 / bpm;
    let n = (bars as f64 * 4.0 * beat * rate as f64).round() as usize;
    let mut l = vec![0f32; n];
    let mut r = vec![0f32; n];
    for b in 0..bars * 4 {
        let s0 = (b as f64 * beat * rate as f64).round() as usize;
        for i in 0..((beat * rate as f64) as usize).min(n - s0) {
            let t = i as f64 / rate as f64;
            let env = (1.0 - (-t / 0.002).exp()) * (-t / 0.25).exp();
            let ph = 2.0 * std::f64::consts::PI * F0 * t;
            let v = ph.sin() + 0.5 * (2.0 * ph).sin() + 0.25 * (3.0 * ph).sin() + 0.12 * (5.0 * ph).sin();
            l[s0 + i] += (0.3 * env * v) as f32;
            r[s0 + i] += (0.3 * env * (v + 0.2 * (4.0 * ph).sin())) as f32;
        }
    }
    vec![l, r]
}

fn write_wav(p: &Path, ch: &[Vec<f32>], rate: u32) {
    let spec = hound::WavSpec { channels: ch.len() as u16, sample_rate: rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(p, spec).unwrap();
    for i in 0..ch[0].len() {
        for c in ch {
            w.write_sample(c[i]).unwrap();
        }
    }
    w.finalize().unwrap();
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sj-tempo-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("takes")).unwrap();
    d
}

/// Two sections with drums and bass, each with a recorded take played at its tempo.
fn song_with_takes(dir: &Path) -> Song {
    write_wav(&dir.join("takes/a.wav"), &plucks(120.0, 4, 44100), 44100);
    write_wav(&dir.join("takes/b.wav"), &plucks(132.0, 1, RATE), RATE);
    let g = groove("rock 120");
    let dp: DrumPart = serde_json::from_str("{}").unwrap();
    let mut v = Section::new("verse");
    v.bars = 4;
    v.tempo = 120.0;
    v.chords = "E | C#m | A | B".into();
    v.drums = Some(DrumPart { groove: Some(g.clone()), ..dp.clone() });
    v.bass = Some(BassPart::default());
    v.takes.push(Take { id: "gtr".into(), lane: "guitar".into(), file: "takes/a.wav".into(), played_bpm: Some(120.0), ..Default::default() });
    let mut c = Section::new("chorus");
    c.bars = 2;
    c.tempo = 132.0;
    c.chords = "A | E".into();
    c.drums = Some(DrumPart { groove: Some(g), ..dp });
    c.bass = Some(BassPart::default());
    // An old take with no played tempo: it counts as played at the section's tempo.
    c.takes.push(Take { id: "loop".into(), lane: "lead".into(), file: "takes/b.wav".into(), looped: true, ..Default::default() });
    Song { title: "tempo".into(), key: "E".into(), seed: 3, sections: vec![v, c], order: vec!["verse".into(), "chorus".into()], dir: Some(dir.to_path_buf()), ..Default::default() }
}

fn stems(s: &Song) -> Vec<kit::Stem> {
    song::render::stems(s, &perform(s).unwrap(), RATE).unwrap()
}

fn lane<'a>(st: &'a [kit::Stem], name: &str) -> &'a kit::Stem {
    &st[render::sources::SOURCES.iter().position(|x| *x == name).unwrap()]
}

#[test]
fn tempo_round_trip_is_lossless() {
    let dir = scratch("rt");
    let mut s = song_with_takes(&dir);
    s.fill_played_bpm();
    let before = serde_json::to_string_pretty(&s).unwrap();
    let a = stems(&s);
    let saved = song::store::save(&dir, s.clone(), "start").unwrap();

    // 120 to 125 and back, the whole song (the chorus keeps its ratio).
    s.set_tempo(125.0, None).unwrap();
    assert_eq!(s.section("verse").unwrap().tempo, 125.0);
    assert!((s.section("chorus").unwrap().tempo - 137.5).abs() < 1e-9);
    let mid = stems(&s);
    // The take really is stretched: its lane changed, and it is shorter by 120/125.
    let g = lane(&mid, "guitar");
    assert_ne!(lane(&a, "guitar").l[..g.l.len().min(a[0].l.len())], g.l[..g.l.len().min(a[0].l.len())]);
    let saved_mid = song::store::save(&dir, s.clone(), "faster").unwrap();
    s.set_tempo(120.0, None).unwrap();
    let after = serde_json::to_string_pretty(&s).unwrap();
    assert_eq!(before, after, "the song after 120 to 125 to 120 differs");
    let b = stems(&s);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!(x.l == y.l && x.r == y.r, "audio after the round trip is not bit-identical");
    }

    // One section only, through the store as the tools do: the saved file matches.
    let mut t = song::store::load(&dir).unwrap().unwrap();
    assert_eq!(t.rev, saved_mid.rev);
    t.set_tempo(120.0, Some("verse")).unwrap();
    t.set_tempo(132.0, Some("chorus")).unwrap();
    let back = song::store::save(&dir, t, "slower").unwrap();
    let strip = |mut x: Song| {
        x.rev = 0;
        x.parent = 0;
        x.note.clear();
        serde_json::to_string_pretty(&x).unwrap()
    };
    assert_eq!(strip(saved), strip(song::store::load(&dir).unwrap().unwrap()));
    let c = stems(&back);
    for (x, y) in a.iter().zip(&c) {
        assert!(x.l == y.l && x.r == y.r, "audio after a saved round trip is not bit-identical");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn stretched_take_lands_on_the_new_beats() {
    // The verse take has a pluck on every beat at 120. At 125 (and at 110) each pluck must start
    // on the new beat, and the take must end where the 4 bars end.
    let dir = scratch("beats");
    let mut s = song_with_takes(&dir);
    s.sections[0].drums = None;
    s.sections[0].bass = None;
    s.order = vec!["verse".into()];
    // Where each attack rises most steeply, relative to its beat: 1 ms of level after a point
    // against 1 ms before it, within 25 ms of the beat. At the played tempo this gives each
    // pluck's own offset; after a stretch every pluck must keep it.
    let attacks = |g: &kit::Stem, bpm: f64| -> Vec<f64> {
        let beat = 60.0 / bpm * RATE as f64;
        let ms = (RATE / 1000) as usize;
        let e: Vec<f64> = g.l.iter().map(|v| (*v as f64).powi(2)).collect();
        let lvl = |a: usize, b: usize| e[a.min(e.len())..b.min(e.len())].iter().sum::<f64>();
        (0..16)
            .map(|b| {
                let want = b as f64 * beat;
                let from = (want - 25.0 * ms as f64).max(ms as f64) as usize;
                let to = (want + 25.0 * ms as f64) as usize;
                let on = (from..to).max_by(|&x, &y| (lvl(x, x + ms) - lvl(x - ms, x)).total_cmp(&(lvl(y, y + ms) - lvl(y - ms, y)))).unwrap();
                (on as f64 - want) / RATE as f64
            })
            .collect()
    };
    let own = attacks(lane(&stems(&s), "guitar"), 120.0);
    for bpm in [125.0, 110.0, 100.0, 140.0] {
        s.set_tempo(bpm, Some("verse")).unwrap();
        let st = stems(&s);
        let g = lane(&st, "guitar");
        let beat = 60.0 / bpm * RATE as f64;
        let worst = attacks(g, bpm).iter().zip(&own).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        eprintln!("measure: at {bpm} bpm the worst pluck is {:.3} ms off its new beat", worst * 1e3);
        assert!(worst < 0.001, "at {bpm} bpm a pluck starts {:.2} ms off its beat", worst * 1e3);
        // Silent after the section's 4 bars (allowing for the edge fade).
        let end = (16.0 * beat) as usize + (0.01 * RATE as f64) as usize;
        let tail: f32 = g.l[end.min(g.l.len())..].iter().map(|v| v.abs()).fold(0.0, f32::max);
        assert!(tail < 1e-4, "at {bpm} bpm the take sounds past the section's end ({tail})");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// The strongest frequency near `f`, by scanning a fine grid with the Goertzel recurrence.
fn peak_near(x: &[f32], rate: f64, f: f64) -> f64 {
    let mut best = (0.0, f);
    let mut g = f * 0.97;
    while g < f * 1.03 {
        let w = 2.0 * std::f64::consts::PI * g / rate;
        let (c, mut s1, mut s2) = (2.0 * w.cos(), 0.0f64, 0.0f64);
        for v in x {
            let s0 = *v as f64 + c * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let p = s1 * s1 + s2 * s2 - c * s1 * s2;
        if p > best.0 {
            best = (p, g);
        }
        g += f * 0.0001;
    }
    best.1
}

#[test]
fn stretch_keeps_pitch_and_length() {
    let src = plucks(120.0, 2, RATE);
    // Inside single notes (after the attack, a Hann window over 300 ms), so the repeat rate of
    // the plucks does not show up as lines of its own.
    let note_pitch = |x: &[f32], bpm: f64, f: f64| -> f64 {
        let beat = 60.0 / bpm * RATE as f64;
        let mut sum = 0.0;
        for b in 1..4 {
            let a = (b as f64 * beat + 0.02 * RATE as f64) as usize;
            let n = (0.3 * RATE as f64) as usize;
            let w: Vec<f32> = (0..n).map(|i| x[a + i] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())).collect();
            sum += peak_near(&w, RATE as f64, f);
        }
        sum / 3.0
    };
    let f_in = note_pitch(&src[0], 120.0, F0);
    for bpm in [90.0, 110.0, 115.0, 125.0, 130.0, 160.0] {
        let k = 120.0 / bpm;
        let out = song::stretch::stretch(&src, k, RATE as f64);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].len(), (src[0].len() as f64 * k).round() as usize, "length at {bpm}");
        assert_eq!(out[1].len(), out[0].len());
        let f = note_pitch(&out[0], bpm, F0);
        let cents = 1200.0 * (f / f_in).log2();
        eprintln!("measure: at {bpm} bpm pitch {f:.2} Hz against {f_in:.2} Hz ({cents:+.2} cents)");
        assert!(cents.abs() < 3.0, "at {bpm} bpm the pitch moved {cents:.1} cents ({f_in:.2} to {f:.2})");
        // The fifth harmonic too, so it is not only the fundamental that stays.
        let f5 = note_pitch(&out[0], bpm, 5.0 * F0);
        let f5_in = note_pitch(&src[0], 120.0, 5.0 * F0);
        assert!((1200.0 * (f5 / f5_in).log2()).abs() < 3.0, "fifth harmonic at {bpm}: {f5:.2}");
    }
    // Exactly the input when nothing changes.
    assert_eq!(song::stretch::stretch(&src, 1.0, RATE as f64), src);
}

/// How much a click sticks out: the second difference of the signal (which leaves little of a
/// tone and all of a jump), its largest value in each millisecond against its level over the
/// 50 ms around, in dB; the worst millisecond. A clean signal stays near its own figure.
fn click_score(x: &[f32], rate: f64) -> f64 {
    let d: Vec<f64> = (1..x.len() - 1).map(|i| x[i + 1] as f64 - 2.0 * x[i] as f64 + x[i - 1] as f64).collect();
    let mut p = vec![0f64; d.len() + 1];
    for i in 0..d.len() {
        p[i + 1] = p[i] + d[i] * d[i];
    }
    let (w, ctx) = ((0.001 * rate) as usize, (0.025 * rate) as usize);
    let mut worst: f64 = -200.0;
    let mut i = ctx;
    while i + w + ctx < d.len() {
        let peak = d[i..i + w].iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let rms = ((p[i + w + ctx] - p[i - ctx]) / (w + 2 * ctx) as f64).sqrt();
        if rms > 1e-7 {
            worst = worst.max(20.0 * (peak / rms).log10());
        }
        i += w;
    }
    worst
}

#[test]
fn stretch_adds_no_clicks() {
    // A steady chord (no attacks of its own) shows any join, and so do the plucks.
    let n = 4 * RATE as usize;
    let steady: Vec<f32> = (0..n).map(|i| {
        let t = i as f64 / RATE as f64;
        (0.2 * ((2.0 * std::f64::consts::PI * 220.0 * t).sin() + 0.6 * (2.0 * std::f64::consts::PI * 277.2 * t).sin() + 0.4 * (2.0 * std::f64::consts::PI * 329.6 * t).sin())) as f32
    }).collect();
    // The measure does catch a click: a jump of a tenth of full scale in the chord.
    let mut bad = steady.clone();
    for v in &mut bad[n / 2..] {
        *v += 0.1;
    }
    let (clean, clicked) = (click_score(&steady, RATE as f64), click_score(&bad, RATE as f64));
    eprintln!("measure: a deliberate click scores {clicked:.1} dB against {clean:.1} dB");
    assert!(clicked > clean + 6.0);
    let plk = plucks(120.0, 2, RATE);
    for (what, src) in [("steady chord", vec![steady.clone(), steady]), ("plucks", plk)] {
        let base = click_score(&src[0], RATE as f64);
        for bpm in [100.0, 115.0, 125.0, 140.0] {
            let out = song::stretch::stretch(&src, 120.0 / bpm, RATE as f64);
            let sc = click_score(&out[0], RATE as f64);
            eprintln!("measure: {what} at {bpm} bpm: worst high-frequency burst {sc:.1} dB, original {base:.1} dB");
            assert!(sc < base + 3.0, "{what} at {bpm} bpm: high-frequency bursts {sc:.1} dB against {base:.1} dB in the original");
        }
    }
}

#[test]
fn looped_take_joins_stay_clean_after_a_stretch() {
    // The one-bar chorus loop stretched to 125/132: the joins between repeats stay crossfaded.
    let dir = scratch("loop");
    let mut s = song_with_takes(&dir);
    s.fill_played_bpm();
    s.sections[1].drums = None;
    s.sections[1].bass = None;
    s.sections[1].bars = 4;
    s.order = vec!["chorus".into()];
    let base = click_score(&lane(&stems(&s), "lead").l, RATE as f64);
    s.set_tempo(125.0, Some("chorus")).unwrap();
    let st = stems(&s);
    let ld = lane(&st, "lead");
    let sc = click_score(&ld.l[..(4.0 * 4.0 * 60.0 / 125.0 * RATE as f64) as usize], RATE as f64);
    eprintln!("measure: looped take at 125: {sc:.1} dB, at 132: {base:.1} dB");
    assert!(sc < base + 3.0, "looped take at 125: {sc:.1} dB against {base:.1} dB");
    std::fs::remove_dir_all(&dir).ok();
}
