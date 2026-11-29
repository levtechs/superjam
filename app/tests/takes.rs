//! Changing a recorded take from the Song timeline: an agent places the
//! person's recording in a verse; the person opens the take, makes it repeat,
//! takes that back, copies it to the outro, takes it off the verse and takes
//! that back too. Each step is checked in the stored song.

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

fn agent(session: &PathBuf, name: &str, args: serde_json::Value) -> String {
    let s = sj::session::Session::open(Some(session.clone())).unwrap();
    let mut ctx = sj::ctx::Ctx::new(s);
    let o = sj::tools::call(&mut ctx, name, &args, Some("test".into()));
    assert!(!o.is_error, "{name}: {}", o.text);
    o.text
}

fn app(h: &H) -> &App {
    h.state().as_ref().unwrap()
}

fn wait(h: &mut H, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..2400 {
        h.step();
        if h.state().as_ref().map(&done).unwrap_or(false) {
            h.step();
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("gave up waiting for {what}; status: {}", app(h).st.status);
}

/// Waits until the stored song says so, and the window is idle again.
fn until(h: &mut H, session: &PathBuf, what: &str, ok: impl Fn(&song::Song) -> bool) {
    for _ in 0..2400 {
        h.step();
        let song = song::store::load(session).unwrap().expect("a song");
        if ok(&song) && !app(h).st.busy() {
            for _ in 0..4 {
                h.step();
            }
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("gave up waiting for {what}; status: {}", app(h).st.status);
}

fn takes(song: &song::Song, section: &str) -> Vec<(String, bool)> {
    song.section(section).map(|s| s.takes.iter().map(|t| (t.id.clone(), t.looped)).collect()).unwrap_or_default()
}

#[test]
fn a_take_can_be_changed_copied_and_taken_off() {
    let dir = std::env::temp_dir().join(format!("superjam-takes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let session = dir.join("session");
    std::fs::create_dir_all(session.join("takes")).unwrap();

    // The person's recording: two bars of a plucked note at 120 bpm.
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(session.join("takes/t1.wav"), spec).unwrap();
    for i in 0..48000 * 4 {
        let t = i as f32 / 48000.0;
        let since = t % 0.5;
        w.write_sample(((t * 196.0 * std::f32::consts::TAU).sin() * (-since * 6.0).exp() * 12000.0) as i16).unwrap();
    }
    w.finalize().unwrap();

    agent(&session, "set_section", json!({"section": "verse", "bars": 4, "tempo": 120, "chords": "G | C | G | D"}));
    agent(&session, "set_section", json!({"section": "outro", "bars": 2, "tempo": 120, "chords": "G | G"}));
    agent(&session, "set_take", json!({"section": "verse", "take": "t1", "file": "takes/t1.wav", "lane": "guitar", "looped": false}));
    agent(&session, "set_song_loop", json!({"section": "verse"}));

    let dir2 = session.clone();
    let mut h: H = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(2.0).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: Some(dir2.clone()), audio: false, input_wav: None, home: false }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 30.0);
        },
        None,
    );
    // A song of several parts opens playing through (no part looped).
    wait(&mut h, "the song to show", |a| a.st.view.as_ref().map(|v| v.song.as_ref().is_some_and(|s| !s.take_ids.is_empty())).unwrap_or(false));
    h.state_mut().as_mut().unwrap().show(Tab::Song);
    h.step();

    // The take is on the timeline with its place in the song.
    let v = app(&h).st.view.clone().unwrap();
    let song = v.song.clone().unwrap();
    assert_eq!(song.take_ids, vec![("verse".to_string(), "t1".to_string())]);

    let ctx = h.ctx.clone();
    h.state_mut().as_mut().unwrap().edit_take(&ctx, "verse", "t1");
    h.step();
    h.step();
    h.get_by_label("Take off");
    shot(&mut h, "50-take-editor");

    // Repeat it, and take that back.
    h.get_by_label("again and again, as a loop of whole bars").click();
    until(&mut h, &session, "the take to repeat", |s| takes(s, "verse") == vec![("t1".to_string(), true)]);
    assert!(app(&h).st.status.contains("now repeats until the part ends"), "{}", app(&h).st.status);
    h.get_by_label("Undo").click();
    until(&mut h, &session, "the repeat to be undone", |s| takes(s, "verse") == vec![("t1".to_string(), false)]);

    // The same recording in the outro as well.
    h.get_by_label("Copy to another part").click();
    h.step();
    h.step();
    h.query_all_by_label("outro").last().expect("the outro in the menu").click();
    until(&mut h, &session, "the copy in the outro", |s| takes(s, "outro").len() == 1);
    let stored = song::store::load(&session).unwrap().unwrap();
    let copy = &stored.section("outro").unwrap().takes[0];
    assert_eq!((copy.file.as_str(), copy.lane.as_str()), ("takes/t1.wav", "guitar"));
    assert_eq!(takes(&stored, "verse").len(), 1, "the verse keeps its take");

    // Off the verse, and back.
    h.get_by_label("Take off").click();
    until(&mut h, &session, "the take to come off", |s| takes(s, "verse").is_empty());
    assert!(h.query_by_label("Take off").is_none(), "the editor closes when its take is gone");
    h.get_by_label("Undo").click();
    until(&mut h, &session, "the take to come back", |s| takes(s, "verse").len() == 1);
    shot(&mut h, "51-take-back");
}
