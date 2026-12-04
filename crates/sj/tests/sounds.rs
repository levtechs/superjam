//! create_sound: a one-shot Faust program becomes a row of a project kit when its checks pass,
//! and answers with a reason when it does not end, has no trigger, sits off centre or clips.

use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::Session;

/// The sounds go into a sound library of the tests' own, never the person's.
fn own_library() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let root = std::env::temp_dir().join(format!("sj-sound-lib-{}", std::process::id()));
        // SAFETY: set once, before any test of this file reads the environment.
        unsafe { std::env::set_var("SJ_LIBRARY", root) };
    });
}

fn session(name: &str) -> (Ctx, std::path::PathBuf) {
    own_library();
    let dir = std::env::temp_dir().join(format!("sj-sound-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    (Ctx::new(Session::open(Some(dir.clone())).unwrap()), dir)
}

fn call(ctx: &mut Ctx, a: Value) -> sj::tools::Out {
    sj::tools::call(ctx, "create_sound", &a, None)
}

const BOOM: &str = r#"import("stdfaust.lib");
gate = button("gate");
tune = hslider("tune", 50, 30, 90, 1);
env = en.ar(0.001, 0.9, gate);
pe = en.ar(0.0005, 0.06, gate);
process = os.osc(tune * (1 + 3 * pe)) * env * 0.8 : ma.tanh;"#;

const RISER: &str = r#"import("stdfaust.lib");
gate = button("gate");
length = hslider("length", 4, 0.05, 12, 0.01);
up = en.ar(length * 0.95, 0.02, gate);
process = no.noise : fi.resonbp(300 + 6000 * up * up, 2, 1) : *(up * 0.5) <: _, _;"#;

#[test]
fn a_sound_becomes_a_kit_row() {
    let (mut ctx, dir) = session("ok");
    let o = call(&mut ctx, json!({"name": "Big boom", "code": BOOM, "length": 1.5, "controls": {"tune": 45}}));
    assert!(!o.is_error, "{}", o.text);
    assert!(o.text.contains("row \"big-boom\" of kit:sounds"), "{}", o.text);
    // The program stays in the project; the sound is in the library's store, named by its content.
    assert!(dir.join("programs/sounds/big-boom.dsp").is_file());
    assert!(!dir.join("sounds").exists(), "nothing written into the project's sounds/");
    let lib = song::tracks::Library::load(&dir);
    let file = &lib.kits["sounds"].rows["big-boom"].file;
    assert!(file.starts_with("store:"), "{file}");
    let wav = song::tracks::resolve_file(Some(&dir), file);
    assert!(wav.is_file() && std::fs::metadata(&wav).unwrap().len() > 1000, "{}", wav.display());
    assert!(o.text.contains("1.5 s"), "{}", o.text);

    // The riser fills its length: still rising near the end, silent at the very end.
    let o = call(&mut ctx, json!({"name": "Riser", "code": RISER, "length": 4, "kit": "fx"}));
    assert!(!o.is_error, "{}", o.text);
    let lib = song::tracks::Library::load(&dir);
    assert!(lib.kits["fx"].rows.contains_key("riser"));
    let starts = o.data.as_ref().unwrap()["checks"]["sounds_until_s"].as_f64().unwrap();
    assert!(starts > 3.5, "the riser stops early: {starts}");

    // The same name again replaces the row.
    let o = call(&mut ctx, json!({"name": "Big boom", "code": BOOM, "controls": {"tune": 60}}));
    assert!(o.text.starts_with("Replaced"), "{}", o.text);
}

#[test]
fn bad_sounds_say_why() {
    let (mut ctx, dir) = session("bad");
    let cases = [
        (json!({"name": "drone", "length": 0.5, "code": "import(\"stdfaust.lib\");\ngate=button(\"gate\");\nprocess = os.osc(220)*0.5*en.ar(0.001,5,gate);"}), "does not end"),
        (json!({"name": "no trigger", "code": "import(\"stdfaust.lib\");\nprocess = no.noise*0.1;"}), "no `gate`"),
        (json!({"name": "offset", "length": 0.5, "code": "import(\"stdfaust.lib\");\ngate=button(\"gate\");\nprocess = 0.5*en.ar(0.001,0.1,gate);"}), "DC offset"),
        (json!({"name": "loud", "length": 0.5, "code": "import(\"stdfaust.lib\");\ngate=button(\"gate\");\nprocess = os.osc(100)*1.5*en.ar(0.001,0.2,gate);"}), "over -0.3"),
        (json!({"name": "input", "code": "import(\"stdfaust.lib\");\nprocess = _;"}), "no input"),
        (json!({"name": "knob", "code": BOOM, "controls": {"pitch": 3}}), "Controls: tune"),
        (json!({"name": "ours", "code": BOOM, "kit": "club"}), "built-in kit"),
        (json!({"name": "broken", "code": "process = nope;"}), "does not compile"),
    ];
    for (a, want) in cases {
        let o = call(&mut ctx, a.clone());
        assert!(o.is_error, "{a} was kept: {}", o.text);
        assert!(o.text.contains(want), "{a}: expected '{want}' in: {}", o.text);
    }
    let lib = song::tracks::Library::load(&dir);
    assert!(lib.kits.is_empty(), "a failed sound left a kit behind");
    let left: Vec<_> = std::fs::read_dir(dir.join("sounds")).map(|d| d.flatten().flat_map(|k| std::fs::read_dir(k.path()).into_iter().flatten().flatten()).map(|e| e.file_name()).collect()).unwrap_or_default();
    assert!(left.is_empty(), "files left behind: {left:?}");
}
