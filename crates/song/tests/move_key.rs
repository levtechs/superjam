//! Moving a part to another key: chords respelled, written notes moved, recorded takes pitch-
//! shifted from the original file with their timing kept, and moving back gives back exactly
//! what was there.

use song::model::{BassPart, DrumPart, NotePart, Section, Song, Take, WNote};
use song::perform::{index, perform};
use song::theory::{key_sig, shift_between, sig_flats};
use std::path::{Path, PathBuf};

const RATE: u32 = 48000;

fn groove(words: &str) -> String {
    let (c, _) = band::follow::search_words(index().unwrap(), words, 5);
    c.into_iter().find(|c| index().unwrap().find(&c.id).map(|f| f.meter == (4, 4)).unwrap_or(false)).expect("a groove").id
}

/// A plucked G3 with a few harmonics on every beat at `bpm`, `bars` bars of 4/4, stereo.
fn plucks(bpm: f64, bars: usize, rate: u32, f0: f64) -> Vec<Vec<f32>> {
    let beat = 60.0 / bpm;
    let n = (bars as f64 * 4.0 * beat * rate as f64).round() as usize;
    let mut l = vec![0f32; n];
    let mut r = vec![0f32; n];
    for b in 0..bars * 4 {
        let s0 = (b as f64 * beat * rate as f64).round() as usize;
        for i in 0..((beat * rate as f64) as usize).min(n - s0) {
            let t = i as f64 / rate as f64;
            let env = (1.0 - (-t / 0.002).exp()) * (-t / 0.25).exp();
            let ph = std::f64::consts::TAU * f0 * t;
            let v = ph.sin() + 0.5 * (2.0 * ph).sin() + 0.25 * (3.0 * ph).sin();
            l[s0 + i] += (0.3 * env * v) as f32;
            r[s0 + i] += (0.3 * env * (v + 0.2 * (4.0 * ph).sin())) as f32;
        }
    }
    vec![l, r]
}

fn sine(f: f64, secs: f64, rate: u32) -> Vec<f32> {
    (0..(secs * rate as f64) as usize).map(|i| (std::f64::consts::TAU * f * i as f64 / rate as f64).sin() as f32 * 0.5).collect()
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
    let d = std::env::temp_dir().join(format!("sj-key-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("takes")).unwrap();
    d
}

/// Two sections: drums, bass (a style in one, written notes in the other), a written lead, and
/// a recorded take in each (one played at another tempo, so the tempo stretch and the key move
/// meet).
fn song_with_takes(dir: &Path) -> Song {
    write_wav(&dir.join("takes/a.wav"), &plucks(120.0, 4, 44100, 196.0), 44100);
    write_wav(&dir.join("takes/b.wav"), &plucks(126.0, 2, RATE, 220.0), RATE);
    let g = groove("rock 120");
    let dp: DrumPart = serde_json::from_str("{}").unwrap();
    let mut v = Section::new("verse");
    v.bars = 4;
    v.tempo = 120.0;
    v.chords = "Em | C | G | D".into();
    v.drums = Some(DrumPart { groove: Some(g.clone()), ..dp.clone() });
    v.bass = Some(BassPart::default());
    let lead: NotePart = serde_json::from_value(serde_json::json!({"instrument": "voice", "notes": [{"at": 0, "len": 960, "key": 64, "vel": 90}, {"at": 1920, "len": 960, "key": 67, "vel": 90}]})).unwrap();
    v.parts.insert("lead".into(), lead);
    v.takes.push(Take { id: "gtr".into(), lane: "guitar".into(), file: "takes/a.wav".into(), played_bpm: Some(120.0), ..Default::default() });
    let mut c = Section::new("chorus");
    c.bars = 2;
    c.tempo = 120.0;
    c.chords = "A | E".into();
    c.drums = Some(DrumPart { groove: Some(g), ..dp });
    c.bass = Some(BassPart { style: None, notes: vec![WNote { at: 0, len: 3840, key: 33, vel: 90 }, WNote { at: 3840, len: 3840, key: 40, vel: 90 }], ..Default::default() });
    c.takes.push(Take { id: "lick".into(), lane: "lead".into(), file: "takes/b.wav".into(), played_bpm: Some(126.0), ..Default::default() });
    Song { title: "keys".into(), key: "E minor".into(), seed: 3, sections: vec![v, c], order: vec!["verse".into(), "chorus".into()], dir: Some(dir.to_path_buf()), ..Default::default() }
}

fn stems(s: &Song) -> Vec<kit::Stem> {
    song::render::stems(s, &perform(s).unwrap(), RATE).unwrap()
}

fn lane<'a>(st: &'a [kit::Stem], name: &str) -> &'a kit::Stem {
    &st[render::sources::SOURCES.iter().position(|x| *x == name).unwrap()]
}

/// Moves every section by `semis`, spelling each for its new key the way the tool does.
fn move_all(s: &mut Song, semis: i32, sigs: &[u8]) {
    for (sec, sig) in s.sections.iter_mut().zip(sigs) {
        sec.move_key(semis, sig_flats((*sig as i32 + semis).rem_euclid(12) as u8)).unwrap();
    }
}

fn same(a: &[kit::Stem], b: &[kit::Stem]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.l == y.l && x.r == y.r)
}

#[test]
fn key_round_trip_is_lossless() {
    let dir = scratch("rt");
    let mut s = song_with_takes(&dir);
    s.fill_played_bpm();
    let before = serde_json::to_string_pretty(&s).unwrap();
    let a = stems(&s);
    let saved = song::store::save(&dir, s.clone(), "start").unwrap();

    // Up 2 and down 2.
    let sigs = [7u8, 9u8]; // E minor (G major) and A major
    move_all(&mut s, 2, &sigs);
    assert_eq!(s.section("verse").unwrap().chords, "F#m | D | A | E");
    assert_eq!(s.section("chorus").unwrap().chords, "B | F#");
    assert_eq!(s.section("verse").unwrap().parts["lead"].notes[1].key, 69);
    assert_eq!(s.section("chorus").unwrap().bass.as_ref().unwrap().notes[0].key, 35);
    assert_eq!(s.section("verse").unwrap().takes[0].semitones, 2.0);
    assert!(s.section("verse").unwrap().drums == song_with_takes(&dir).section("verse").unwrap().drums, "drums do not move");
    let t0 = std::time::Instant::now();
    let mid = stems(&s);
    eprintln!("measure: the whole 6-bar song with two moved takes rendered in {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    assert!(lane(&mid, "guitar").l.iter().any(|v| v.abs() > 0.01), "the moved take is silent");
    assert_ne!(lane(&a, "guitar").l, lane(&mid, "guitar").l, "the take did not change");
    let moved_sigs = [9u8, 11u8];
    move_all(&mut s, -2, &moved_sigs);
    assert_eq!(before, serde_json::to_string_pretty(&s).unwrap(), "up 2 and down 2 gives another song");
    assert!(same(&a, &stems(&s)), "audio after up 2 and down 2 is not bit-identical");

    // By key name, through the store: E minor to C minor (down 4) and back.
    let mut t = song::store::load(&dir).unwrap().unwrap();
    let d = shift_between(key_sig("E minor").unwrap(), key_sig("C minor").unwrap());
    assert_eq!(d, -4);
    move_all(&mut t, d, &sigs);
    assert_eq!(t.section("verse").unwrap().chords, "Cm | Ab | Eb | Bb", "spelled with the flats of C minor");
    song::store::save(&dir, t, "to C minor").unwrap();
    let mut t = song::store::load(&dir).unwrap().unwrap();
    let back = shift_between(key_sig("C minor").unwrap(), key_sig("E minor").unwrap());
    assert_eq!(back, 4);
    move_all(&mut t, back, &[3u8, 5u8]);
    song::store::save(&dir, t, "back").unwrap();
    let strip = |mut x: Song| {
        x.rev = 0;
        x.parent = 0;
        x.note.clear();
        serde_json::to_string_pretty(&x).unwrap()
    };
    let now = song::store::load(&dir).unwrap().unwrap();
    assert_eq!(strip(saved), strip(now.clone()), "the saved song after a key move and back differs");
    assert!(same(&a, &stems(&now)), "audio after a saved key move and back is not bit-identical");
    std::fs::remove_dir_all(&dir).ok();
}

/// The strongest frequency within 3% of `f`, on a fine grid (Goertzel).
fn peak_near(x: &[f32], rate: f64, f: f64) -> f64 {
    let mut best = (0.0, f);
    let mut g = f * 0.97;
    while g < f * 1.03 {
        let w = std::f64::consts::TAU * g / rate;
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

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

#[test]
fn moved_take_has_the_new_pitch_and_length() {
    let rate = 44100.0;
    let src = vec![sine(220.0, 3.0, 44100)];
    for (semis, k) in [(2.0, 1.0), (-2.0, 1.0), (5.0, 1.0), (-7.0, 1.0), (1.0, 120.0 / 104.0), (-3.0, 0.9), (12.0, 1.0)] {
        let out = song::stretch::shift(&src, k, semis, rate);
        assert_eq!(out[0].len(), (src[0].len() as f64 * k).round() as usize, "length at {semis} st, k {k}");
        let n = out[0].len();
        let mid = &out[0][n / 4..3 * n / 4];
        let want = 220.0 * 2f64.powf(semis / 12.0);
        let got = peak_near(mid, rate, want);
        eprintln!("measure: {semis:+} semitones (k {k:.3}): {got:.2} Hz, want {want:.2} ({:+.2} cents)", cents(got, want));
        assert!(cents(got, want).abs() < 10.0, "{semis:+} semitones: {got:.2} Hz, want {want:.2}");
        // Level kept: no gain or loss over a few percent.
        let rms = |x: &[f32]| (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
        let ratio = rms(mid) / rms(&src[0][src[0].len() / 4..3 * src[0].len() / 4]);
        assert!((0.85..1.15).contains(&ratio), "{semis:+} semitones changes the level by {ratio:.2}");
    }
    assert_eq!(song::stretch::shift(&src, 1.0, 0.0, rate), src, "0 semitones is the file itself");
}

/// A simulated guitar take moved through the song render: the lane's pitch moves by the
/// semitones, and its plucks stay on the beat.
#[test]
fn moved_take_in_the_song() {
    let dir = scratch("pitch");
    write_wav(&dir.join("takes/a.wav"), &plucks(120.0, 4, 44100, 196.0), 44100);
    let mut v = Section::new("verse");
    v.bars = 4;
    v.chords = "G | C | G | D".into();
    v.takes.push(Take { id: "gtr".into(), lane: "guitar".into(), file: "takes/a.wav".into(), played_bpm: Some(120.0), ..Default::default() });
    let mut s = Song { title: "p".into(), key: "G".into(), sections: vec![v], order: vec!["verse".into()], dir: Some(dir.clone()), ..Default::default() };
    let own = stems(&s);
    let g0 = lane(&own, "guitar").l.clone();
    for semis in [3, -2] {
        let mut m = s.clone();
        m.sections[0].move_key(semis, false).unwrap();
        let t0 = std::time::Instant::now();
        let st = stems(&m);
        eprintln!("measure: rendering the 4-bar idea moved {semis:+} took {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
        let g = &lane(&st, "guitar").l;
        // Second beat to the end of the bar, both before and after.
        let (a, b) = (24000usize, 48000 * 2);
        let want = 196.0 * 2f64.powf(semis as f64 / 12.0);
        let got = peak_near(&g[a..b], RATE as f64, want);
        let was = peak_near(&g0[a..b], RATE as f64, 196.0);
        eprintln!("measure: in the song {semis:+} semitones: {got:.2} Hz (as played {was:.2}), want {want:.2} ({:+.2} cents)", cents(got, want));
        assert!(cents(got, was * 2f64.powf(semis as f64 / 12.0)).abs() < 10.0);
        // Silent after the 4 bars, like the tempo stretch.
        let end = 8 * 48000 + 480;
        assert!(g[end.min(g.len())..].iter().all(|v| v.abs() < 1e-4), "sounds past the section's end");
    }
    s.sections[0].move_key(2, false).unwrap();
    assert_eq!(s.sections[0].chords, "A | D | A | E");
    std::fs::remove_dir_all(&dir).ok();
}

/// Speed: moving a 4-bar idea with one take is ready to hear quickly (the take is made once and
/// kept in memory; the render then reads it).
#[test]
fn moving_a_take_is_quick() {
    let dir = scratch("speed");
    let p = dir.join("takes/a.wav");
    write_wav(&p, &plucks(120.0, 4, 48000, 196.0), 48000);
    let t0 = std::time::Instant::now();
    let a = song::takes::audio_moved(&p, 1.0, 2.0).unwrap();
    let first = t0.elapsed().as_secs_f64();
    let t1 = std::time::Instant::now();
    let b = song::takes::audio_moved(&p, 1.0, 2.0).unwrap();
    let again = t1.elapsed().as_secs_f64();
    assert!(std::sync::Arc::ptr_eq(&a, &b));
    eprintln!("measure: 8 s stereo take moved 2 semitones in {:.0} ms ({:.2} ms from the cache)", first * 1e3, again * 1e3);
    assert!(first < 2.0, "moving a 4-bar take took {first:.2} s");
    std::fs::remove_dir_all(&dir).ok();
}
