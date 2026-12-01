//! The blocks for club music (filter, delay, reverb, drive, width, limit,
//! bitcrush, gate): each installs from its recipe with every check passing, and
//! a gentle block on the whole mix passes where the same block on one part does not. The EQ blocks (lowcut,
//! highcut, bell, shelf) are measured: -3 dB at their frequency and the slope they promise.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;

const MOVEMENT: [&str; 8] = ["filter", "delay", "reverb", "drive", "width", "limit", "bitcrush", "gate"];

fn session(name: &str) -> Ctx {
    let dir = std::env::temp_dir().join(format!("sj-move-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Ctx::new(Session::open(Some(dir)).unwrap())
}

fn create(ctx: &mut Ctx, a: Value) -> sj::tools::Out {
    sj::tools::call(ctx, "create_block", &a, None)
}

#[test]
fn movement_recipes_pass_every_check() {
    let mut ctx = session("recipes");
    for r in MOVEMENT {
        assert!(sj::guide::recipe(r).is_some(), "{r} is not a recipe");
        let o = create(&mut ctx, json!({ "recipe": r }));
        assert!(!o.is_error, "{r} failed: {}", o.text);
        assert!(o.text.contains("All checks passed"), "{r} installed only leniently: {}", o.text);
    }
}

#[test]
fn filter_has_cutoff_resonance_and_mode() {
    let m: Value = serde_json::from_str(sj::guide::recipe("filter").unwrap().manifest).unwrap();
    let ids: Vec<&str> = m["options"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["cutoff", "resonance", "mode"]);
    assert_eq!(m["options"][2]["choices"].as_array().unwrap().len(), 3);
}

/// A high shelf of about 1.8 dB: too gentle for one part, enough for the whole mix.
const GENTLE: &str = r#"import("stdfaust.lib");
amount = hslider("amount", 0, 0, 1, 0.001);
process = par(i, 2, fi.high_shelf(amount * 2.2, 3000));
"#;

fn gentle(target: &str) -> Value {
    json!({
        "code": GENTLE,
        "manifest": {
            "id": format!("gentle-{target}"), "name": "Gentle Air", "description": "A touch more air.", "target": target,
            "slider": { "bipolar": false, "pos_label": "airier", "default": 0.5 },
            "params": [{ "param": "amount", "points": [[0, 0], [1, 1]] }]
        }
    })
}

#[test]
fn gentle_block_passes_on_master_only() {
    let mut ctx = session("gentle");
    let on_part = create(&mut ctx, gentle("overheads"));
    assert!(on_part.is_error && on_part.text.contains("barely changes"), "a gentle block on one part should fail: {}", on_part.text);
    let on_mix = create(&mut ctx, gentle("master"));
    assert!(!on_mix.is_error, "a gentle block on the whole mix should pass: {}", on_mix.text);
    assert!(on_mix.text.contains("the change is gentle"), "expected the gentle warning: {}", on_mix.text);
}

#[test]
fn club_kit_reads_and_every_row_has_its_sound() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/kits/club");
    let text = std::fs::read_to_string(dir.join("kit.json")).unwrap();
    let kit: song::tracks::KitDef = serde_json::from_str(&text).unwrap();
    assert_eq!(kit.id, "club");
    for row in ["kick", "kick-hard", "kick-sub", "clap", "snare", "snare-tight", "rim", "hat", "open-hat", "ride", "crash", "impact", "riser-2s", "riser-4s", "riser-8s", "downlifter", "noise-sweep", "siren", "air-horn", "reverse-cymbal", "snap", "shaker", "tom-lo", "tom-hi"] {
        let r = kit.rows.get(row).unwrap_or_else(|| panic!("no row {row}"));
        assert!(dir.join(&r.file).is_file(), "{row}: {} is missing", r.file);
    }
    assert_eq!(kit.rows["hat"].choke, kit.rows["open-hat"].choke);
}

// ---------------------------------------------------------------- EQ blocks with exact points and slopes

const EQ: [&str; 4] = ["lowcut", "highcut", "bell", "shelf"];

#[test]
fn eq_recipes_pass_every_check() {
    let mut ctx = session("eq");
    for r in EQ {
        let o = create(&mut ctx, json!({ "recipe": r }));
        assert!(!o.is_error, "{r} failed: {}", o.text);
        assert!(o.text.contains("All checks passed"), "{r} installed only leniently: {}", o.text);
    }
}

/// Compiles a recipe as it ships, to measure it with steady sine tones.
fn recipe_module(id: &str) -> std::sync::Arc<pedal::DspModule> {
    let dir = std::env::temp_dir().join(format!("sj-eq-{id}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let c = pedal::faust::compile(sj::guide::recipe(id).unwrap().code, id, &dir).unwrap_or_else(|e| panic!("{id}: {}", e.message));
    let _ = std::fs::remove_dir_all(&dir);
    pedal::DspModule::load(&c.wasm, &c.json).unwrap()
}

/// The gain in dB of the block at `hz`, with its controls set as given (control name, value).
fn gain_db(m: &pedal::DspModule, set: &[(&str, f32)], hz: f64) -> f64 {
    const RATE: u32 = 48000;
    let mut d = pedal::Dsp::new(m, RATE).unwrap();
    for (k, v) in set {
        let p = m.info.find(k).unwrap_or_else(|| panic!("no control {k}"));
        assert!(d.set_param(p.index, *v));
    }
    let total = (RATE as f64 * 0.8) as usize;
    let x: Vec<f32> = (0..total).map(|i| (0.25 * (std::f64::consts::TAU * hz * i as f64 / RATE as f64).sin()) as f32).collect();
    let (mut l, mut r) = (vec![0f32; total], vec![0f32; total]);
    for at in (0..total).step_by(512) {
        let e = (at + 512).min(total);
        assert!(d.process(&[&x[at..e], &x[at..e]], &mut [&mut l[at..e], &mut r[at..e]]));
    }
    let from = total / 2;
    let p = |v: &[f32]| v[from..].iter().map(|s| (*s as f64).powi(2)).sum::<f64>();
    let g = 10.0 * (p(&l) / p(&x)).log10();
    assert!((g - 10.0 * (p(&r) / p(&x)).log10()).abs() < 0.01, "left and right differ");
    g
}

fn near(what: &str, got: f64, want: f64, tol: f64) {
    eprintln!("{what}: {got:.2} dB (want {want:.1})");
    assert!((got - want).abs() <= tol, "{what}: {got:.2} dB, want {want:.1} +- {tol}");
}

#[test]
fn cuts_are_minus_3_db_at_freq_with_the_chosen_slope() {
    for (id, f, below, above) in [("lowcut", 100.0, 0.5, 2.0), ("highcut", 1000.0, 2.0, 0.5)] {
        let m = recipe_module(id);
        for (slope, per_oct) in [(0.0, 12.0), (1.0, 24.0), (2.0, 48.0)] {
            let set = [("amount", 1.0), ("freq", f as f32), ("slope", slope)];
            near(&format!("{id} {per_oct} dB/oct at freq"), gain_db(&m, &set, f), -3.01, 0.25);
            // One octave into the cut, then the next: the drop between them is the slope.
            let a = gain_db(&m, &set, f * below);
            let b = gain_db(&m, &set, f * below * below);
            // A digital low-pass falls faster near the top of the range (nothing passes at half the sample rate), so
            // the high cut's slope is "at least".
            let steeper = if id == "highcut" { 2.0 } else { 1.0 };
            eprintln!("{id} {per_oct} dB/oct, the second octave: {:.2} dB", a - b);
            assert!(a - b >= per_oct - 1.0 && a - b <= per_oct + steeper, "{id} {per_oct} dB/oct: the second octave drops {:.2} dB", a - b);
            // Well inside the pass band nothing changes.
            near(&format!("{id} {per_oct} dB/oct pass band"), gain_db(&m, &set, f * above * above * above), 0.0, 0.1);
        }
        // At slider 0 it is the dry sound.
        near(&format!("{id} at slider 0"), gain_db(&m, &[("amount", 0.0), ("freq", f as f32)], f), 0.0, 0.01);
    }
}

#[test]
fn bell_and_shelf_reach_their_gain_at_freq() {
    let bell = recipe_module("bell");
    for g in [-12.0f32, 6.0, 12.0] {
        let set = [("gain", g), ("freq", 1000.0), ("q", 4.0)];
        near(&format!("bell {g} at freq"), gain_db(&bell, &set, 1000.0), g as f64, 0.2);
        near(&format!("bell {g} two octaves off"), gain_db(&bell, &set, 4000.0), 0.0, 0.5);
    }
    let shelf = recipe_module("shelf");
    for (kind, inside, outside) in [(0.0f32, 30.0, 3000.0), (1.0, 3000.0, 30.0)] {
        let set = [("gain", 12.0f32), ("freq", 300.0), ("kind", kind)];
        near(&format!("shelf {kind} inside"), gain_db(&shelf, &set, inside), 12.0, 0.5);
        near(&format!("shelf {kind} at freq"), gain_db(&shelf, &set, 300.0), 6.0, 0.5);
        near(&format!("shelf {kind} outside"), gain_db(&shelf, &set, outside), 0.0, 0.5);
    }
}

#[test]
fn choice_options_take_their_number_and_say_the_list_otherwise() {
    use sj::track_check::option_value;
    for v in [0.0, 1.0, 2.0] {
        assert!(option_value("lowcut", "slope", v).is_ok());
    }
    let e = option_value("lowcut", "slope", 24.0).unwrap_err().to_string();
    assert!(e.contains("0 = 12 dB, 1 = 24 dB, 2 = 48 dB"), "{e}");
    assert!(option_value("shelf", "kind", 1.0).is_ok() && option_value("shelf", "kind", 0.5).is_err());
    let e = option_value("highcut", "freq", 40.0).unwrap_err().to_string();
    assert!(e.contains("1000 to 20000 Hz"), "{e}");
}
