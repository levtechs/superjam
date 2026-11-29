//! Projects and song drafts, driven through the real window with no screen
//! and no sound card. This file is its own process, so it may point the
//! projects folder somewhere temporary.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use superjam_app::{App, Options, Tab};

type H = Harness<'static, Option<App>>;

fn shot(h: &mut H, name: &str) {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().expect("render").save(d.join(format!("{name}.png"))).unwrap();
}

fn app(h: &H) -> &App {
    h.state().as_ref().unwrap()
}

fn wait(h: &mut H, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..1600 {
        h.step();
        if h.state().as_ref().map(&done).unwrap_or(false) {
            h.step();
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("gave up waiting for {what}");
}

/// A tool call the way an agent's MCP server makes it: no folder named, so
/// it follows whichever project the window has open.
fn agent(tool: &str, args: serde_json::Value) -> String {
    let mut ctx = sj::ctx::Ctx::new(sj::session::Session::open(None).unwrap());
    let out = sj::tools::call(&mut ctx, tool, &args, Some("agent".to_string()));
    assert!(!out.is_error, "{tool} failed: {}", out.text);
    out.text
}

fn name_of(a: &App) -> String {
    sj::session::project_name(&a.st.project)
}

#[test]
fn projects_are_made_and_switched_and_song_changes_wait_for_a_decision() {
    let home = std::env::temp_dir().join(format!("superjam-projects-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    // Safe here: nothing else runs in this process yet.
    unsafe { std::env::set_var("SJ_PROJECTS", &home) };

    let mut h: H = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(2.0).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: None, audio: false, input_wav: None, home: false }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 30.0);
        },
        None,
    );
    wait(&mut h, "the first project to load", |a| a.st.view.is_some());

    // Opening with nothing named makes a first project and notes it as open.
    assert_eq!(name_of(app(&h)), "First jam");
    let first = app(&h).st.project.clone();
    assert!(first.starts_with(&home), "the project is inside the projects folder");
    assert_eq!(sj::session::current().as_deref(), Some(first.as_path()));
    assert_eq!(sj::session::Session::open(None).unwrap().dir, first, "an agent with no folder named lands in the open project");

    // A new project from the menu.
    h.get_by_label("File").click();
    h.run_steps(4);
    shot(&mut h, "30-project-menu");
    h.get_by_role(egui::accesskit::Role::TextInput).click();
    h.run_steps(2);
    h.event(egui::Event::Text("Second song".into()));
    h.run_steps(2);
    h.get_by_label("Create").click();
    wait(&mut h, "the new project to open", |a| name_of(a) == "Second song" && a.st.view.is_some());
    let second = app(&h).st.project.clone();
    assert_ne!(second, first);
    assert_eq!(sj::session::current().as_deref(), Some(second.as_path()));

    // The agent follows the window into the new project, and what it writes
    // to the song is a draft the person decides on.
    agent("set_section", json!({"section": "verse", "bars": 4, "tempo": 110, "chords": "Em | C | G | D"}));
    agent("set_drums", json!({"section": "verse", "words": "driving rock"}));
    assert!(second.join("song.json").exists(), "the agent wrote into the open project");
    assert!(!first.join("song.json").exists());
    wait(&mut h, "the song draft to show", |a| a.st.view.as_ref().is_some_and(|v| v.song_draft.is_some()));
    h.state_mut().as_mut().unwrap().show(Tab::Song);
    h.run_steps(4);
    shot(&mut h, "31-song-draft");
    {
        let d = app(&h).st.view.as_ref().unwrap().song_draft.clone().unwrap();
        assert!(d.sections.contains(&"verse".to_string()));
        assert!(!d.can_go_back, "there was no song before, so there is nothing to go back to");
    }
    h.get_by_label("Keep song changes").click();
    wait(&mut h, "the draft to be kept", |a| a.st.view.as_ref().is_some_and(|v| v.song_draft.is_none()));

    // A second change can be undone: the song goes back to the kept one.
    agent("set_bass", json!({"section": "verse", "style": "root8"}));
    wait(&mut h, "the second draft to show", |a| a.st.view.as_ref().is_some_and(|v| v.song_draft.is_some()));
    shot(&mut h, "32-song-draft-again");
    assert!(app(&h).st.view.as_ref().unwrap().song_draft.as_ref().unwrap().can_go_back);
    h.get_by_label("Undo song changes").click();
    wait(&mut h, "the draft to be undone", |a| a.st.view.as_ref().is_some_and(|v| v.song_draft.is_none()));
    let song = song::store::load(&second).unwrap().unwrap();
    assert!(song.section("verse").unwrap().bass.is_none(), "the bass the agent added is gone again");
    assert!(song.section("verse").unwrap().drums.is_some(), "the kept drums stay");

    // Back to the first project from the menu.
    h.get_by_label("File").click();
    h.run_steps(4);
    h.get_by_label_contains("Open recent").click();
    h.run_steps(4);
    h.get_by_label_contains("First jam   (").click();
    wait(&mut h, "the first project to open again", |a| name_of(a) == "First jam" && a.st.view.is_some());
    assert_eq!(sj::session::current().as_deref(), Some(first.as_path()));
    assert!(app(&h).st.view.as_ref().unwrap().song.is_none(), "the first project has no song");
    shot(&mut h, "33-back-in-first");

    let _ = std::fs::remove_dir_all(&home);
}
