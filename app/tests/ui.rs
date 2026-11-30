//! Drives the real window without a screen or a sound card: a session with
//! agent-made blocks, then the clicks and drags a person would make.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use superjam_app::{App, Options};

type H = Harness<'static, Option<App>>;

fn shot(h: &mut H, name: &str) {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().expect("render").save(d.join(format!("{name}.png"))).unwrap();
}

fn session(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("superjam-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn agent(dir: &PathBuf, tool: &str, args: serde_json::Value) -> String {
    let mut ctx = sj::ctx::Ctx::new(sj::session::Session::open(Some(dir.clone())).unwrap());
    let out = sj::tools::call(&mut ctx, tool, &args, Some("agent".to_string()));
    assert!(!out.is_error, "{tool} failed: {}", out.text);
    out.text
}

fn state(dir: &PathBuf) -> sj::session::State {
    sj::session::Session::open(Some(dir.clone())).unwrap().load().unwrap()
}

fn open(dir: &PathBuf) -> H {
    let dir = dir.clone();
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(2.0).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: Some(dir.clone()), audio: false, input_wav: None, home: false }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 30.0);
        },
        None,
    );
    wait(&mut h, "the loop to load", |a| a.st.view.is_some());
    h
}

fn app(h: &H) -> &App {
    h.state().as_ref().unwrap()
}

/// Steps the window until `done`, as a person waiting would see it.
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

fn drafts(a: &App) -> usize {
    a.st.view.as_ref().map(|v| v.blocks().filter(|(_, _, b)| b.draft).count()).unwrap_or(0)
}

fn blocks(a: &App) -> usize {
    a.st.view.as_ref().map(|v| v.blocks().count()).unwrap_or(0)
}

#[test]
fn a_person_can_work_with_agent_made_blocks() {
    let dir = session("blocks");
    agent(&dir, "create_block", json!({ "recipe": "transient-shaper" }));
    agent(&dir, "accept", json!({ "block": "transient-shaper" }));
    agent(&dir, "create_block", json!({ "recipe": "body-lift" }));
    agent(&dir, "create_block", json!({ "recipe": "glue-compress" }));
    agent(&dir, "accept", json!({ "block": "glue-compress" }));
    agent(&dir, "create_block", json!({ "recipe": "amp-crunch" }));
    let mut h = open(&dir);
    assert_eq!(blocks(app(&h)), 4);
    assert_eq!(drafts(app(&h)), 2);
    shot(&mut h, "01-opened");

    // Play: the playhead moves and the meter shows sound.
    h.get_by_label("Play").click();
    h.step();
    assert!(app(&h).st.playing);
    h.run_steps(40);
    assert!(app(&h).st.playhead() > 20_000, "playhead did not move: {}", app(&h).st.playhead());
    assert!(app(&h).st.level()[0] > 0.01, "no level: {:?}", app(&h).st.level());
    shot(&mut h, "02-playing");

    // Space stops and starts.
    h.key_press(egui::Key::Space);
    h.step();
    assert!(!app(&h).st.playing);
    h.key_press(egui::Key::Space);
    h.step();
    assert!(app(&h).st.playing);

    // Keep one draft.
    h.get_all_by_label("Keep").next().expect("a Keep button").click();
    wait(&mut h, "the draft to be kept", |a| drafts(a) == 1);

    // Drag the kick block's slider to the right end and let go.
    let name = app(&h).st.view.as_ref().unwrap().chains[0].blocks[0].name.clone();
    let slider = h.get_by(|n| n.role() == egui::accesskit::Role::Slider && n.label().map(|l| l.starts_with(&name)).unwrap_or(false)).rect();
    h.drag_at(slider.left_center() + egui::vec2(40.0, 0.0));
    h.step();
    h.drag_at(slider.center());
    h.step();
    h.drop_at(slider.right_center() - egui::vec2(11.0, 0.0));
    h.step();
    wait(&mut h, "the slider to be saved", |a| !a.st.busy());
    let v = state(&dir).chains["kick"][0].slider;
    assert!(v > 0.95, "the slider was saved as {v}");

    // Compare without blocks, and back.
    h.get_by_label("Without").click();
    h.run_steps(6);
    assert!(app(&h).st.dry);
    shot(&mut h, "03-without");
    h.get_by_label("With blocks").click();
    h.run_steps(3);

    // An agent adds a block while the window is open: it appears as a draft.
    agent(&dir, "create_block", json!({ "recipe": "room" }));
    wait(&mut h, "the agent's block to appear", |a| blocks(a) == 5);
    assert_eq!(drafts(app(&h)), 2);
    h.run_steps(4);
    shot(&mut h, "04-agent-added");

    // Discard a draft: it goes away.
    h.get_all_by_label("Discard").next().expect("a Discard button").click();
    wait(&mut h, "the draft to be discarded", |a| blocks(a) == 4);

    // The mixer: the first M is the whole kit's (it mutes every drum).
    let before = state(&dir).mute.len();
    h.get_all_by_label("M").next().expect("a mute button").click();
    wait(&mut h, "the mute to be saved", |a| !a.st.busy());
    h.run_steps(20);
    assert!(state(&dir).mute.len() > before, "the kit's mute was saved");
    h.run_steps(3);
    shot(&mut h, "05-end");
}

#[test]
fn an_empty_session_explains_itself() {
    let dir = session("empty");
    let mut h = open(&dir);
    assert_eq!(blocks(app(&h)), 0);
    h.get_by_label("No blocks yet");
    h.get_by_label("No agent has worked here yet.");
    shot(&mut h, "00-empty");
    // Add a ready-made block by hand.
    h.get_by_label("+  Add block").click();
    h.run_steps(3);
    shot(&mut h, "00-add-menu");
}
