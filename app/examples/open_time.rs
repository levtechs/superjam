//! How long from opening a project to its first sound. `cargo run -p app --example open_time -- SESSION OUT`:
//! opens a copy of a project (never the person's), presses Play as soon as the window shows the song, and prints
//! when sound first came out and when the whole song's tracks were made. Run it twice: the first time is cold
//! (nothing kept), the second finds the saved mix. Set `SJ_CACHE` to a scratch folder.

use egui_kittest::Harness;
use std::time::{Duration, Instant};
use superjam_app::{App, Options};

type H = Harness<'static, Option<App>>;

fn app(h: &H) -> &App {
    h.state().as_ref().unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let session = std::path::absolute(&a[0]).unwrap();
    let out = std::path::absolute(a.get(1).cloned().unwrap_or_else(|| "open-time".into())).unwrap();
    let home = out.join("home");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("SJ_PROJECTS", &home) };
    let dir = session.clone();
    let t0 = Instant::now();
    let mut h: H = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).with_pixels_per_point(1.0).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: Some(dir.clone()), audio: false, input_wav: None, home: false }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 60.0);
        },
        None,
    );
    let step = |h: &mut H| {
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    };
    while app(&h).st.view.is_none() {
        step(&mut h);
        assert!(t0.elapsed() < Duration::from_secs(300), "the project did not open");
    }
    let shown = t0.elapsed().as_secs_f64();
    h.state_mut().as_mut().unwrap().st.sim_set(Vec::new());
    h.state_mut().as_mut().unwrap().st.toggle_play();
    let (mut sound, mut whole, mut quick, mut part) = (None, None, false, false);
    while t0.elapsed() < Duration::from_secs(300) && (sound.is_none() || whole.is_none()) {
        step(&mut h);
        let st = &app(&h).st;
        let v = st.view.as_ref();
        quick |= v.is_some_and(|v| v.quick);
        part |= v.is_some_and(|v| v.ready.is_some());
        if sound.is_none() && st.out_meter() > 1e-3 {
            sound = Some(t0.elapsed().as_secs_f64());
        }
        if whole.is_none() && v.is_some_and(|v| !v.quick && v.ready.is_none() && !v.preparing) && !st.busy() {
            whole = Some(t0.elapsed().as_secs_f64());
        }
    }
    // The mix for next time is written on its own thread after the song is made: keep the window open until it is.
    let mixes = song::saved_mix::dir(&session);
    let count = || std::fs::read_dir(&mixes).map(|d| d.count()).unwrap_or(0);
    let had = count();
    let t3 = Instant::now();
    while !quick && count() == had && t3.elapsed() < Duration::from_secs(20) {
        step(&mut h);
    }
    if !quick {
        println!("mix saved for next time {:.1} s after the song was made", t3.elapsed().as_secs_f64());
    }
    let f = |x: Option<f64>| x.map(|x| format!("{x:.1} s")).unwrap_or_else(|| "never".into());
    println!(
        "shown {shown:.1} s, first sound {}, whole song made {} (played a saved mix first: {quick}, played the first part first: {part})",
        f(sound),
        f(whole)
    );
}
