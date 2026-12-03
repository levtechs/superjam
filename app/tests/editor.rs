//! The note editor as a panel: a track the person adds opens in it at once, so the first note is one click away.

use egui_kittest::Harness;
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use superjam_app::{App, Options};

type H = Harness<'static, Option<App>>;

fn session(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("superjam-editortest-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn agent(dir: &PathBuf, tool: &str, args: serde_json::Value) {
    let mut ctx = sj::ctx::Ctx::new(sj::session::Session::open(Some(dir.clone())).unwrap());
    let out = sj::tools::call(&mut ctx, tool, &args, Some("agent".to_string()));
    assert!(!out.is_error, "{tool} failed: {}", out.text);
}

fn wait(h: &mut H, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..1200 {
        h.step();
        if h.state().as_ref().map(&done).unwrap_or(false) {
            h.step();
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("gave up waiting for {what}");
}

#[test]
fn a_new_track_opens_in_the_editor() {
    let dir = session("newtrack");
    agent(&dir, "set_section", json!({ "section": "verse", "bars": 4, "tempo": 100, "chords": "E | A" }));
    let d = dir.clone();
    let mut h: H = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(1.0).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: Some(d.clone()), audio: false, input_wav: None, home: false }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 30.0);
        },
        None,
    );
    wait(&mut h, "the song", |a| a.st.view.as_ref().is_some_and(|v| v.song.is_some()));
    // What "+ Track" does when the person adds "Pad": the track is asked for and remembered by name.
    h.state_mut().as_mut().unwrap().st.tracks_ui.open_new = Some("Pad".into());
    agent(&dir, "add_track", json!({ "name": "Pad", "sound": "keys" }));
    wait(&mut h, "the editor on Pad", |a| a.st.tracks_ui.editor.is_some());
    let a = h.state().as_ref().unwrap();
    let ed = a.st.tracks_ui.editor.as_ref().unwrap();
    assert_eq!(ed.section, "verse");
    assert!(a.st.tracks_ui.open_new.is_none());
}
