//! Instruments written in Faust: pitch, voices, release tails, determinism, and
//! finding one by name in a project.

use inst::faust::{Custom, Manifest, cents, fundamental, version_dir, write_manifest};
use inst::{Instrument, Note, midi_hz};

const RATE: u32 = 48000;

/// The three starting programs the guide offers (kept identical to it).
pub const SYNTH: &str = r#"import("stdfaust.lib");
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
env = en.adsr(0.01, 0.25, 0.7, 0.3, gate);
saws = (os.sawtooth(freq) + os.sawtooth(freq * 1.004)) * 0.5;
cutoff = min(16000, freq * (1.5 + 5 * env * gain));
process = saws : fi.lowpass(2, cutoff) : *(env * gain * 0.2);
"#;

pub const PLUCK: &str = r#"import("stdfaust.lib");
freq = hslider("freq", 220, 20, 4000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
burst = no.noise * en.ar(0.0005, 0.006, gate) : fi.lowpass(1, 1500 + 8000 * gain);
fb = select2(gate > 0, 0.9, 0.997) : si.smooth(0.995);
avg(x) = (x + x') * 0.5;
string = (+ : de.fdelay(4096, ma.SR / freq - 1.5)) ~ (avg : *(fb));
process = burst * gain : string : *(0.6);
"#;

pub const EPIANO: &str = r#"import("stdfaust.lib");
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
amp = en.adsre(0.002, 4.0, 0.0, 0.4, gate);
index = en.adsre(0.001, 0.8, 0.2, 0.4, gate) * (0.5 + 2.5 * gain);
body = os.osc(freq + index * freq * os.osc(freq));
tine = os.osc(freq * 7.0) * en.adsre(0.001, 0.08, 0.0, 0.05, gate) * 0.15 * gain;
process = (body + tine) * amp * gain * 0.2;
"#;

fn make(code: &str, id: &str) -> (std::path::PathBuf, Custom) {
    let project = std::env::temp_dir().join(format!("inst-custom-{}-{id}", std::process::id()));
    let dir = version_dir(&project, id, 1);
    let _ = std::fs::remove_dir_all(&dir);
    pedal::faust::compile(code, inst::faust::FILE, &dir).unwrap_or_else(|e| panic!("{id} does not compile: {e}"));
    let m = Manifest { id: id.into(), name: id.into(), description: String::new(), range: [36, 84], by: "test".into(), accepted: true };
    write_manifest(&dir, &m).unwrap();
    let c = Custom::load_dir(&dir).unwrap();
    (project, c)
}

fn note(start_s: f64, dur_s: f64, key: u8) -> Note {
    Note { start_s, dur_s, key, vel: 100 }
}

#[test]
fn pitch_is_the_asked_note() {
    for (id, code) in [("synth", SYNTH), ("pluck", PLUCK), ("epiano", EPIANO)] {
        let (_, c) = make(code, id);
        for key in [40u8, 57, 76] {
            let (s, st) = c.render_with(&[note(0.0, 1.0, key)], RATE, 1.2, 1, false);
            assert_eq!(st.non_finite, 0);
            let a = (0.2 * RATE as f64) as usize;
            let f = fundamental(&s.l[a..a + 16384], RATE, midi_hz(key as f64)).unwrap_or_else(|| panic!("{id} {key}: no pitch"));
            let c_ = cents(f, midi_hz(key as f64));
            assert!(c_.abs() < 25.0, "{id} key {key}: {f:.2} Hz is {c_:+.1} cents off");
        }
    }
}

#[test]
fn voices_release_and_steal() {
    let (_, c) = make(SYNTH, "voices");
    // Twenty notes at once: sixteen sound, four take over.
    let notes: Vec<Note> = (0..20).map(|i| note(0.0, 0.5, 40 + i as u8)).collect();
    let (_, st) = c.render_with(&notes, RATE, 2.0, 1, false);
    assert_eq!(st.most_voices, 16, "{st:?}");
    assert_eq!(st.stolen, 4, "{st:?}");
    // A 0.3 s release: the voice stops well inside a second and was not cut by the cap.
    let (s, st) = c.render_with(&[note(0.0, 0.5, 60)], RATE, 3.0, 1, false);
    assert!(st.longest_release_s > 0.2 && st.longest_release_s < 1.0, "{st:?}");
    assert_eq!(st.cut_releases, 0);
    let tail = &s.l[(1.5 * RATE as f64) as usize..];
    assert!(tail.iter().all(|v| v.abs() < 1e-4), "sound after the voice stopped");
    // A note that never stops ringing is cut 4 s after it ends.
    let drone = r#"import("stdfaust.lib");
freq = hslider("freq", 440, 20, 20000, 0.01);
gate = button("gate");
process = os.osc(freq) * (0.1 + 0.0001 * gate);
"#;
    let (_, d) = make(drone, "drone");
    let (_, st) = d.render_with(&[note(0.0, 0.2, 60)], RATE, 6.0, 1, false);
    assert_eq!(st.cut_releases, 1, "{st:?}");
    assert!((st.longest_release_s - 4.0).abs() < 0.05, "{st:?}");
    // Two notes on the same key strike the same voice again.
    let (_, st) = c.render_with(&[note(0.0, 0.6, 60), note(0.3, 0.6, 60)], RATE, 2.0, 1, false);
    assert_eq!(st.most_voices, 1, "{st:?}");
}

#[test]
fn same_seed_same_sound() {
    let (_, c) = make(EPIANO, "det");
    let notes = vec![note(0.1, 0.4, 60), note(0.5, 0.4, 64), note(0.9, 0.8, 67), note(0.9, 0.8, 72)];
    let a = c.render(&notes, RATE, 3.0, 7);
    let b = c.render(&notes, RATE, 3.0, 7);
    assert_eq!(a.l, b.l);
    assert_eq!(a.r, b.r);
    assert!(a.l.iter().any(|v| v.abs() > 0.01));
    let other = c.render(&notes, RATE, 3.0, 8);
    assert_ne!(a.l, other.l, "the human spread does not follow the seed");
}

#[test]
fn found_by_name_in_the_project() {
    let (project, _) = make(PLUCK, "my-pluck");
    inst::set_project(Some(project.clone()));
    let i = inst::load("custom:my-pluck").unwrap();
    assert_eq!(i.name(), "custom:my-pluck");
    assert_eq!(i.range(), (36, 84));
    assert!(inst::list_for(&project).iter().any(|(n, _)| n == "custom:my-pluck"));
    assert!(inst::cache_key("custom:my-pluck").contains("/v1/"));
    assert!(inst::load("custom:nothing").is_err());
}
