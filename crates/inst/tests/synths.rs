//! The built-in club synths: compiled files up to date, pitch, level, controls that move, mono glide.

use inst::faust::{cents, fundamental};
use inst::synths::SYNTHS;
use inst::{Instrument, Move, Note, midi_hz};
use std::path::PathBuf;

const RATE: u32 = 48000;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("synths")
}

fn note(start_s: f64, dur_s: f64, key: u8) -> Note {
    Note { start_s, dur_s, key, vel: 100 }
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |a, b| a.max(b.abs()))
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Energy above `hz` as a share of all (three one-pole highpasses, 18 dB an octave: rough but steady).
fn bright(x: &[f32], hz: f32) -> f32 {
    let a = (-2.0 * std::f32::consts::PI * hz / RATE as f32).exp();
    let (mut lp, mut hi, mut all) = ([0.0f32; 3], 0.0f32, 0.0f32);
    for &v in x {
        let mut h = v;
        for l in lp.iter_mut() {
            *l = *l * a + h * (1.0 - a);
            h -= *l;
        }
        hi += h * h;
        all += v * v;
    }
    hi / all.max(1e-12)
}

/// Rebuilds the compiled programs with `SJ_REBUILD_SYNTHS=1`; otherwise checks they match the sources
/// (needs Node and the Faust compiler; skipped without them).
#[test]
fn compiled_files_match_the_sources() {
    let rebuild = std::env::var("SJ_REBUILD_SYNTHS").is_ok();
    let tmp = std::env::temp_dir().join(format!("inst-synths-{}", std::process::id()));
    for s in SYNTHS.iter() {
        let out = if rebuild { dir() } else { tmp.clone() };
        let code = std::fs::read_to_string(dir().join(format!("{}.dsp", s.name))).unwrap();
        match pedal::faust::compile(&code, s.name, &out) {
            Ok(c) => {
                if !rebuild {
                    assert!(c.json == s.json, "{}: the compiled program is older than {}.dsp; run SJ_REBUILD_SYNTHS=1 cargo test -p inst --test synths", s.name, s.name);
                }
            }
            Err(e) if e.message.contains("Node") => {
                eprintln!("skipped: {e}");
                return;
            }
            Err(e) => panic!("{} does not compile: {e}", s.name),
        }
        let info = pedal::FaustInfo::parse(s.json).unwrap();
        for (what, lic) in &info.licences {
            let l = lic.to_ascii_uppercase();
            assert!(!(l.contains("GPL") && !l.contains("EXCEPTION")), "{} uses {what} under {lic}; a built-in synth must not", s.name);
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn every_synth_plays_in_tune_and_at_a_sane_level() {
    for s in SYNTHS.iter() {
        let mut c = s.instrument().unwrap();
        c.human = false;
        let key = ((s.range.0 as u16 + s.range.1 as u16) / 2) as u8;
        let key = if s.mono { key.min(40) } else { key.min(64) };
        let (st, stats) = c.render_with(&[note(0.0, 1.0, key)], RATE, 4.0, 1, false);
        assert_eq!(stats.non_finite, 0, "{}", s.name);
        assert!(!stats.trapped, "{}", s.name);
        let p = peak(&st.l).max(peak(&st.r));
        let r = rms(&st.l[2400..36000]);
        eprintln!("{:<11} key {key} peak {:.2} rms {:.3} bright(2k) {:.3} release {:.2}s", s.name, p, r, bright(&st.l[2400..36000], 2000.0), stats.longest_release_s);
        assert!(p > 0.1 && p < 0.9, "{}: peak {p} for one note", s.name);
        let want = midi_hz(key as f64);
        // Pitch read with the filter nearly shut, so a moving resonance does not fool it. (Noise has no pitch.)
        if s.name != "noise" {
            let dark = c.render_moving(&[note(0.0, 1.0, key)], RATE, 1.0, 1, &[Move { control: "cutoff".into(), points: vec![(0.0, 400.0)] }]).unwrap();
            let got = fundamental(&dark.l[9600..9600 + 8192], RATE, want).unwrap_or(0.0);
            // The note or an octave under it (the supersaw has a sine an octave down).
            let off = cents(got, want).rem_euclid(1200.0);
            assert!(off < 30.0 || off > 1170.0, "{}: asked {want:.1} Hz, got {got:.1}", s.name);
        }
        // The release ends well inside the tail cap.
        assert!(rms(&st.l[st.l.len() - 12000..]) < 1e-3, "{}: still sounding 2.75 s after the note", s.name);
        // Chords stay under full scale.
        if !s.mono {
            let ch = [note(0.0, 1.0, key), note(0.0, 1.0, key + 4), note(0.0, 1.0, key + 7), note(0.0, 1.0, key + 12)];
            let (st, _) = c.render_with(&ch, RATE, 1.2, 1, false);
            let p = peak(&st.l).max(peak(&st.r));
            assert!(p < 1.0, "{}: a four-note chord peaks at {p}", s.name);
        }
    }
}

#[test]
fn every_synth_has_a_cutoff_that_darkens_it() {
    for s in SYNTHS.iter() {
        let c = s.instrument().unwrap();
        let names: Vec<String> = c.controls().iter().map(|c| c.name.clone()).collect();
        assert!(names.contains(&"cutoff".to_string()), "{}: controls {names:?}", s.name);
        // A low note for the basses, judged above 300 Hz; middle C for the rest, above 1 kHz.
        let (key, low, hz) = if s.mono { (36, 90.0, 300.0) } else { (60, 200.0, 1000.0) };
        let n = [note(0.0, 1.0, key)];
        let open = c.render_moving(&n, RATE, 1.0, 1, &[Move { control: "cutoff".into(), points: vec![(0.0, 12000.0)] }]).unwrap();
        let shut = c.render_moving(&n, RATE, 1.0, 1, &[Move { control: "cutoff".into(), points: vec![(0.0, low)] }]).unwrap();
        let (a, b) = (bright(&open.l[4800..40000], hz), bright(&shut.l[4800..40000], hz));
        eprintln!("{:<11} above 1 kHz open {a:.3} shut {b:.3}", s.name);
        assert!(b < a * 0.5, "{}: cutoff barely changes it ({a:.3} vs {b:.3})", s.name);
    }
}

#[test]
fn a_cutoff_sweep_brightens_over_time_and_unknown_controls_are_refused() {
    let c = inst::load("supersaw").unwrap();
    let mv = Move { control: "cutoff".into(), points: vec![(0.0, 150.0), (2.0, 15000.0)] };
    let st = c.render_moving(&[note(0.0, 2.0, 57)], RATE, 2.0, 1, &[mv]).unwrap();
    let early = bright(&st.l[2400..12000], 1000.0);
    let late = bright(&st.l[76800..91200], 1000.0);
    assert!(late > early * 3.0, "early {early:.3} late {late:.3}");
    let e = c.render_moving(&[note(0.0, 1.0, 57)], RATE, 1.0, 1, &[Move { control: "wobble".into(), points: vec![(0.0, 1.0)] }]).err().unwrap();
    assert!(e.to_string().contains("cutoff"), "{e}");
    let e = inst::load("organ").unwrap().render_moving(&[], RATE, 1.0, 1, &[Move { control: "cutoff".into(), points: vec![] }]).err().unwrap();
    assert!(e.to_string().contains("no control"), "{e}");
}

#[test]
fn wobble_rate_sets_how_often_it_wobbles() {
    let c = inst::load("wobble").unwrap();
    // Loudness of the filtered part, in 10 ms frames, counted as peaks.
    let wobbles = |rate: f32| {
        let st = c.render_moving(&[note(0.0, 4.0, 36)], RATE, 4.0, 1, &[Move { control: "rate".into(), points: vec![(0.0, rate)] }]).unwrap();
        let hp: Vec<f32> = {
            let a = (-2.0 * std::f32::consts::PI * 400.0 / RATE as f32).exp();
            let mut lp = 0.0f32;
            st.l.iter().map(|&v| {
                lp = lp * a + v * (1.0 - a);
                v - lp
            }).collect()
        };
        let env: Vec<f32> = hp[4800..187200].chunks(960).map(rms).collect();
        let mean = env.iter().sum::<f32>() / env.len() as f32;
        // Rises from under 0.7 of the mean to over 1.3 of it.
        let (mut low, mut n) = (false, 0);
        for &e in &env {
            if e < mean * 0.7 {
                low = true;
            } else if e > mean * 1.3 && low {
                low = false;
                n += 1;
            }
        }
        n
    };
    let (slow, fast) = (wobbles(1.0), wobbles(4.0));
    eprintln!("wobbles in 3.8 s: rate 1 -> {slow}, rate 4 -> {fast}");
    assert!((3..=5).contains(&slow), "{slow}");
    assert!((11..=17).contains(&fast), "{fast}");
}

#[test]
fn a_mono_bass_glides_between_overlapping_notes() {
    let c = inst::load("reese").unwrap();
    // Overlapping: glides; the pitch passes between the two notes.
    let notes = [note(0.0, 0.55, 36), note(0.5, 0.5, 43)];
    let mut sub = inst::synths::find("sub").unwrap().instrument().unwrap();
    sub.human = false;
    let (st, stats) = sub.render_with(&notes, RATE, 1.2, 1, false);
    assert_eq!(stats.most_voices, 1);
    let early = hz_at(&st.l, 24000 + 960);
    let late = hz_at(&st.l, 40000);
    assert!(early > midi_hz(36.5) && early < midi_hz(42.5), "{early}");
    assert!(cents(late, midi_hz(43.0)).abs() < 20.0, "{late}");
    // Back to back: no glide, the new pitch at once.
    let (st, _) = sub.render_with(&[note(0.0, 0.5, 36), note(0.5, 0.5, 43)], RATE, 1.2, 1, false);
    let at_once = hz_at(&st.l, 24000 + 960);
    assert!(cents(at_once, midi_hz(43.0)).abs() < 20.0, "{at_once}");
    assert_eq!(c.controls().iter().filter(|c| c.name == "glide").count(), 1);
}

/// Hz from the one cycle between the first two rising zero crossings after `i` (for a near-sine).
fn hz_at(x: &[f32], i: usize) -> f64 {
    let mut ups = Vec::new();
    for k in i..x.len() - 1 {
        if x[k] <= 0.0 && x[k + 1] > 0.0 {
            ups.push(k as f64 + (-x[k] / (x[k + 1] - x[k])) as f64);
            if ups.len() == 2 {
                break;
            }
        }
    }
    RATE as f64 / (ups[1] - ups[0])
}

#[test]
fn an_808_drops_into_its_note_fades_while_held_and_slides() {
    let mut b = inst::synths::find("808").unwrap().instrument().unwrap();
    b.human = false;
    let (st, _) = b.render_with(&[note(0.0, 3.0, 33)], RATE, 3.5, 1, false);
    let at = |s: f64| rms(&st.l[(s * RATE as f64) as usize..((s + 0.1) * RATE as f64) as usize]);
    // Long: still sounding after a second, but well down by two and a half.
    let (early, mid, late) = (at(0.05), at(1.0), at(2.5));
    assert!(mid > early * 0.1, "fades too fast: {early} -> {mid}");
    assert!(late < early * 0.1, "does not fade while held: {early} -> {late}");
    // The hit starts above the note and lands on it.
    let start = hz_at(&st.l, 48);
    let settled = hz_at(&st.l, (0.3 * RATE as f64) as usize);
    assert!(start > midi_hz(33.0) * 1.12, "no pitch drop at the hit: {start}");
    assert!(cents(settled, midi_hz(33.0)).abs() < 25.0, "{settled}");
    // Overlapping notes slide (one voice, the pitch passes between them).
    let (st, stats) = b.render_with(&[note(0.0, 0.55, 33), note(0.5, 0.5, 40)], RATE, 1.2, 1, false);
    assert_eq!(stats.most_voices, 1);
    let between = hz_at(&st.l, 24000 + 1500);
    assert!(between > midi_hz(33.5) && between < midi_hz(39.8), "{between}");
}

#[test]
fn pitch_bends_every_note_that_sounds() {
    // A siren on the sub: two octaves up over 2 s, then back down to the note.
    let c = inst::load("sub").unwrap();
    assert!(c.controls().iter().any(|k| k.name == "pitch" && k.min == -48.0 && k.max == 48.0));
    let mv = Move { control: "pitch".into(), points: vec![(0.0, 0.0), (2.0, 24.0), (3.0, 0.0)] };
    let st = c.render_moving(&[note(0.0, 3.0, 45)], RATE, 3.0, 1, &[mv]).unwrap();
    let base = midi_hz(45.0);
    let at = |s: f64| hz_at(&st.l, (s * RATE as f64) as usize);
    for (s, semis) in [(0.25, 3.0), (1.0, 12.0), (1.95, 23.4), (2.5, 12.0)] {
        let want = base * 2f64.powf(semis / 12.0);
        let got = at(s);
        assert!((got / want - 1.0).abs() < 0.06, "at {s} s: {got:.1} Hz, want about {want:.1}");
    }
    // A note that starts during a bend starts bent.
    let mv = Move { control: "pitch".into(), points: vec![(0.0, 12.0)] };
    let st = c.render_moving(&[note(0.5, 1.0, 45)], RATE, 1.5, 1, &[mv]).unwrap();
    let got = hz_at(&st.l, (1.0 * RATE as f64) as usize);
    assert!((got / (base * 2.0) - 1.0).abs() < 0.04, "{got:.1} Hz, want {:.1}", base * 2.0);
}

#[test]
fn noise_rises_when_its_cutoff_opens_and_is_wide() {
    let c = inst::load("noise").unwrap();
    let mv = Move { control: "cutoff".into(), points: vec![(0.0, 200.0), (4.0, 16000.0)] };
    let st = c.render_moving(&[note(0.0, 4.0, 72)], RATE, 4.0, 1, &[mv]).unwrap();
    let (early, late) = (bright(&st.l[4800..24000], 2000.0), bright(&st.l[168000..187200], 2000.0));
    assert!(late > early * 4.0, "early {early:.3} late {late:.3}");
    // Left and right differ (width), but not completely.
    let (l, r) = (&st.l[96000..144000], &st.r[96000..144000]);
    let corr = l.iter().zip(r).map(|(a, b)| a * b).sum::<f32>() / (rms(l) * rms(r) * l.len() as f32);
    assert!(corr > 0.1 && corr < 0.9, "left-right correlation {corr:.2}");
}
