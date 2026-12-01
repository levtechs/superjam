//! The blocks for club music (filter, delay, reverb, drive, width, limit,
//! bitcrush, gate): each installs from its recipe with every check passing, and
//! a gentle block on the whole mix passes where the same block on one part does not.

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
