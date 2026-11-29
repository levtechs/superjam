//! An agent presses Play in the window: it starts, jumps to a bar, stops, and
//! is told plainly when no window is open.

use egui_kittest::Harness;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;
use superjam_app::{App, Options};

type H = Harness<'static, Option<App>>;

fn app(h: &H) -> &App {
    h.state().as_ref().unwrap()
}

/// An agent's call, made beside the window as a real one is: the window keeps drawing while the tool waits for it.
fn agent(h: &mut H, session: &PathBuf, name: &str, args: Value) -> sj::tools::Out {
    let (dir, name) = (session.clone(), name.to_string());
    let job = std::thread::spawn(move || {
        let mut ctx = sj::ctx::Ctx::new(sj::session::Session::open(Some(dir)).unwrap());
        sj::tools::call(&mut ctx, &name, &args, Some("test".into()))
    });
    while !job.is_finished() {
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    job.join().unwrap()
}

#[test]
fn an_agent_can_press_play_and_move_the_playhead() {
    let session = std::env::temp_dir().join(format!("superjam-remote-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session);
    std::fs::create_dir_all(&session).unwrap();

    // With no window, the agent is told so and nothing is left waiting.
    {
        let mut ctx = sj::ctx::Ctx::new(sj::session::Session::open(Some(session.clone())).unwrap());
        let o = sj::tools::call(&mut ctx, "transport", &json!({"play": true}), Some("test".into()));
        assert!(o.is_error && o.text.contains("not open"), "{}", o.text);
        assert!(sj::transport::read_request(&session).is_none(), "a request was left for a window that is not there");
    }

    let dir = session.clone();
    let mut h: H = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: Some(dir.clone()), audio: false, input_wav: None, home: false }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 60.0);
        },
        None,
    );
    for _ in 0..2400 {
        h.step();
        if app(&h).st.view.is_some() && sj::transport::window_open(&session).is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(app(&h).st.view.is_some(), "the practice loop never loaded");

    // Looking changes nothing.
    let o = agent(&mut h, &session, "transport", json!({}));
    assert!(!o.is_error && o.text.contains("stopped on the practice loop"), "{}", o.text);
    assert!(!app(&h).st.playing);

    // Play.
    let o = agent(&mut h, &session, "transport", json!({"play": true}));
    assert!(!o.is_error && o.text.contains("is playing the practice loop"), "{}", o.text);
    assert!(app(&h).st.playing);
    assert_eq!(app(&h).st.status, "Your agent pressed Play.");

    // Stop on bar 3 of the four: the playhead is half-way and stays there.
    let o = agent(&mut h, &session, "transport", json!({"play": false, "bar": 3}));
    assert!(!o.is_error && o.text.contains("stopped on the practice loop, at bar 3 of 4"), "{}", o.text);
    let v = app(&h).st.view.clone().unwrap();
    let at = app(&h).st.playhead() as f64 / v.frames as f64;
    assert!((at - 0.5).abs() < 0.01, "playhead at {at} of the loop");
    assert_eq!(app(&h).st.status, "Your agent moved to bar 3 and pressed Stop.");
    assert_eq!(o.data.as_ref().unwrap()["window"]["playing"], json!(false));

    // A loop wraps: bar 6 of four bars is bar 2.
    agent(&mut h, &session, "transport", json!({"bar": 6}));
    assert_eq!(app(&h).st.status, "Your agent moved to bar 2.");

    // What it cannot do, it says without touching the window.
    let o = agent(&mut h, &session, "transport", json!({"what": "song"}));
    assert!(o.is_error && o.text.contains("no song to play yet"), "{}", o.text);
    let o = agent(&mut h, &session, "transport", json!({"bar": 0}));
    assert!(o.is_error, "{}", o.text);
    assert_eq!(app(&h).st.status, "Your agent moved to bar 2.");

    // get_state says the window is there.
    let o = agent(&mut h, &session, "get_state", json!({}));
    assert!(o.text.contains("Window: The window is stopped on the practice loop"), "{}", o.text);

    // Once the window is gone, the agent hears that instead of silence.
    drop(h);
    std::thread::sleep(Duration::from_millis(sj::transport::STALE_MS + 400));
    let mut ctx = sj::ctx::Ctx::new(sj::session::Session::open(Some(session.clone())).unwrap());
    let o = sj::tools::call(&mut ctx, "transport", &json!({"play": true}), Some("test".into()));
    assert!(o.is_error && o.text.contains("not open"), "{}", o.text);
    let o = sj::tools::call(&mut ctx, "get_state", &json!({}), Some("test".into()));
    assert!(o.text.contains("Window: not open"), "{}", o.text);
    let _ = std::fs::remove_dir_all(&session);
}
