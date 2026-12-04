//! How long after clicking M on a free track the sound changes. `cargo run -p app --example mute_lag -- SESSION
//! TRACK OUT`: opens a copy of a project (never the person's), plays, clicks M on TRACK in the Song tab, and prints
//! when the output's level moved and when the song version with the mute was swapped in.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use std::time::{Duration, Instant};
use superjam_app::{App, Options};

type H = Harness<'static, Option<App>>;

fn app(h: &H) -> &App {
    h.state().as_ref().unwrap()
}

fn step(h: &mut H) {
    h.step();
    std::thread::sleep(Duration::from_millis(15));
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let session = std::path::absolute(&a[0]).unwrap();
    let track = a.get(1).cloned().unwrap_or_else(|| "Kick".into());
    let out = std::path::absolute(a.get(2).cloned().unwrap_or_else(|| "mute-lag".into())).unwrap();
    let home = out.join("home");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("SJ_PROJECTS", &home) };
    let dir = session.clone();
    let mut h: H = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).with_pixels_per_point(1.0).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: Some(dir.clone()), audio: false, input_wav: None, home: false }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 60.0);
        },
        None,
    );
    let t0 = Instant::now();
    while app(&h).st.view.is_none() || app(&h).st.busy() {
        step(&mut h);
        if t0.elapsed() > Duration::from_secs(300) {
            panic!("the project did not open");
        }
    }
    println!("opened and built in {:.1} s", t0.elapsed().as_secs_f64());
    h.state_mut().as_mut().unwrap().st.sim_set(Vec::new());
    h.state_mut().as_mut().unwrap().st.toggle_play();
    let mut before = Vec::new();
    let t1 = Instant::now();
    while t1.elapsed() < Duration::from_secs(4) {
        step(&mut h);
        before.push(app(&h).st.out_meter());
    }
    let base = before[before.len() / 2..].iter().sum::<f32>() / (before.len() / 2) as f32;
    // The M beside the track's name: the nearest "M" on the row of a label that says the name.
    let name = h.query_all_by_label(&track).map(|n| n.rect()).find(|r| r.left() < 400.0).expect("the track's name is not on screen");
    let button = std::env::var("BUTTON").unwrap_or_else(|_| "M".into());
    let m = h.query_all_by_label(&button).map(|n| n.rect()).filter(|r| (r.center().y - name.center().y).abs() < 8.0).min_by(|a, b| (a.center().x - name.right()).abs().total_cmp(&(b.center().x - name.right()).abs())).expect("no such button on the track's row");
    let rev0 = app(&h).st.view.as_ref().and_then(|v| v.song.as_ref()).map(|s| s.rev);
    let t2 = Instant::now();
    let p = m.center();
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.drop_at(p);
    let (mut heard, mut swapped) = (None, None);
    let mut win: Vec<f32> = Vec::new();
    while t2.elapsed() < Duration::from_secs(60) && (heard.is_none() || swapped.is_none() || win.len() < 200) {
        step(&mut h);
        win.push(app(&h).st.out_meter());
        let n = win.len();
        if heard.is_none() && n >= 6 {
            let avg = win[n - 6..].iter().sum::<f32>() / 6.0;
            if avg < base * 0.7 {
                heard = Some(t2.elapsed().as_millis());
            }
        }
        let rev = app(&h).st.view.as_ref().and_then(|v| v.song.as_ref()).map(|s| s.rev);
        if swapped.is_none() && rev != rev0 && !app(&h).st.busy() {
            swapped = Some(t2.elapsed().as_millis());
        }
    }
    // Around the swap: two seconds before it and two after, against the level before the click.
    if swapped.is_some() {
        let at = win.len();
        let t3 = Instant::now();
        while t3.elapsed() < Duration::from_secs(2) {
            step(&mut h);
            win.push(app(&h).st.out_meter());
        }
        let around: Vec<String> = win[at.saturating_sub(130)..].chunks(16).map(|c| format!("{:.2}", c.iter().sum::<f32>() / c.len() as f32 / base)).collect();
        println!("level around the swap (it is between the 8th and 9th figure), quarter seconds: {}", around.join(" "));
    }
    // The level after the click in quarter seconds (about 16 frames each), as a share of the level before.
    let bins: Vec<String> = win.chunks(16).take(12).map(|c| format!("{:.2}", c.iter().sum::<f32>() / c.len() as f32 / base)).collect();
    println!("level after the click, quarter seconds, against before: {}", bins.join(" "));
    println!("level before {base:.3}; level fell by a third after {heard:?} ms (measured over 6 frames of about 15 ms each); the muted version was built and swapped in after {swapped:?} ms");
}
