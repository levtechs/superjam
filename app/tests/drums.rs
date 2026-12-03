//! The Drums panel with a stand-in guitarist and no sound card: keep a phrase,
//! see its drummer, click a hit in, make a one-click change, set a searched
//! groove, tap kick and snare in while the loop plays, and undo.

use analyze::key::{Key, Mode};
use analyze::sim::{Rng, Style, Timing, make_score, progressions, render};
use band::hand::{Level, ROWS, row_of, step_of};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;
use std::time::Duration;
use superjam_app::ui::drums::{DrumsView, TAP_LATE_S};
use superjam_app::{App, Options, Tab};

type H = Harness<'static, Option<App>>;

const LEAD_IN: f64 = 1.0;
const BPM: f64 = 104.0;
const KICK: usize = 5;
const SNARE: usize = 4;

fn shot(h: &mut H, name: &str) {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().expect("render").save(d.join(format!("{name}.png"))).unwrap();
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("superjam-drumstest-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Four bars of strummed chords at 104 bpm, a little unsteady, as a file.
fn guitarist(dir: &PathBuf) -> PathBuf {
    let key = Key { tonic: 4, mode: Mode::Minor };
    let progs = progressions(key);
    let (_, prog) = &progs[3 % progs.len()];
    let mut rng = Rng::new(3);
    let score = make_score(Style::StrumEighths, key, prog, BPM, 4, &mut rng);
    let (mut audio, _) = render(&score, &Timing::human(3, 18.0), 48000, LEAD_IN);
    audio.extend(std::iter::repeat(0.0).take(48000 * 5 / 2));
    let path = dir.join("guitarist.wav");
    let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(&path, spec).unwrap();
    for s in &audio {
        w.write_sample(*s).unwrap();
    }
    w.finalize().unwrap();
    path
}

fn open(dir: &PathBuf, wav: &PathBuf) -> H {
    let (dir, wav) = (dir.clone(), wav.clone());
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(2.0).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: Some(dir.clone()), audio: false, input_wav: Some(wav.clone()), home: false }).unwrap());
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

fn let_them_play(h: &mut H) {
    for _ in 0..4000 {
        h.step();
        if app(h).st.sim_done() {
            break;
        }
    }
    assert!(app(h).st.sim_done());
    for _ in 0..45 {
        h.step();
    }
    std::thread::sleep(Duration::from_millis(700));
    for _ in 0..3 {
        h.step();
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn drums(h: &H) -> std::sync::Arc<DrumsView> {
    app(h).st.view.as_ref().and_then(|v| v.drums.clone()).expect("the drums of the looping idea")
}

/// The song is settled: nothing is waiting to be sent and the view has caught up.
fn settled(a: &App) -> bool {
    !a.st.busy() && a.st.drums.saved() && a.st.view.as_ref().and_then(|v| v.drums.as_ref()).is_some()
}

fn click_at(h: &mut H, p: egui::Pos2) {
    h.hover_at(p);
    h.step();
    h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.step();
    h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.step();
}

/// The hits of the stored song's drums for `section`, as the loop plays them.
fn stored(session: &PathBuf, section: &str) -> (song::model::DrumPart, band::Pattern) {
    let song = song::store::load(session).unwrap().expect("song.json");
    let sec = song.section(section).unwrap();
    let mut part = sec.drums.clone().unwrap();
    part.crash = false;
    let seed = song::perform::seed_for(song.seed, 1, "drums");
    let p = song::perform::section_drums(&song, sec, &part, 1, false, false, seed).unwrap().0;
    (sec.drums.clone().unwrap(), p)
}

fn has(p: &band::Pattern, row: usize, step: i64, grid: u32, total: i64) -> bool {
    p.hits.iter().any(|x| row_of(x.key) == Some(row) && step_of(x.beat, grid, total) == step)
}

/// The loop's own events (as `get_song_events` gives them) have a hit of `lane` near `t` seconds into the section.
fn in_events(session: &PathBuf, section: &str, row: usize, t: f64) -> bool {
    let s = sj::session::Session::open(Some(session.clone())).unwrap();
    let mut ctx = sj::ctx::Ctx::new(s);
    let o = sj::tools::call(&mut ctx, "get_song_events", &serde_json::json!({}), Some("test".into()));
    assert!(!o.is_error, "{}", o.text);
    let d = o.data.expect("events");
    let starts: Vec<f64> = d["placed"].as_array().or(d["sections"].as_array()).expect("placed sections").iter().filter(|p| p["id"] == section).filter_map(|p| p["start_s"].as_f64()).collect();
    assert!(!starts.is_empty(), "{section} is not in the song's events");
    let mut evs = vec![];
    for l in d["lanes"].as_object().expect("lanes").values() {
        for e in l.as_array().unwrap() {
            if e["key"].as_u64().and_then(|k| row_of(k as u8)) == Some(row) {
                evs.push(e["t_s"].as_f64().unwrap());
            }
        }
    }
    starts.iter().any(|s0| evs.iter().any(|at| (at - s0 - t).abs() < 0.08))
}

#[test]
fn the_drums_panel_changes_the_drummer() {
    let dir = tmp("flow");
    let wav = guitarist(&dir);
    let session = dir.join("session");
    let mut h = open(&session, &wav);

    // Keep a phrase, as in the Jam test.
    h.get_by_label("Listen").click();
    h.step();
    let_them_play(&mut h);
    wait(&mut h, "the phrase", |a| !a.st.jam.phrases.is_empty());
    h.key_press(egui::Key::K);
    h.step();
    wait(&mut h, "the idea", |a| a.st.view.as_ref().map(|v| v.ideas.len() == 1 && v.drums.is_some()).unwrap_or(false));
    if app(&h).st.listening() {
        h.get_by_label("Listen").click();
        h.step();
    }
    // The band's drums open in the editor (a double-click on the drums lane does this).
    {
        let a = h.state_mut().as_mut().unwrap();
        let sec = a.st.view.as_ref().and_then(|v| v.drums.as_ref()).map(|d| d.section.clone()).unwrap();
        a.st.open_band_drums(&sec);
        a.show(Tab::Editor);
    }
    for _ in 0..3 {
        h.step();
    }
    let dv = drums(&h);
    let sec = dv.section.clone();
    let groove = dv.part.groove.clone().expect("the idea starts from a recorded groove");
    assert!(dv.about.contains("real drummer"), "{}", dv.about);
    h.get_by_label_contains("Drummer: a real drummer's");
    assert!(!dv.played.hits.is_empty());
    shot(&mut h, "20-drums-idea");

    // A click on an empty kick step adds a hit, kept in song.json and in the loop.
    let total = dv.steps();
    let cells = dv.cells();
    let step = (0..total).find(|s| s % dv.grid as i64 != 0 && !cells.contains_key(&(KICK, *s))).expect("an empty kick step");
    let p = app(&h).st.drums.cell_center(&dv, KICK, step).unwrap();
    let rev0 = dv.rev;
    click_at(&mut h, p);
    assert!(!app(&h).st.drums.pending.is_empty(), "the click shows at once");
    wait(&mut h, "the hit to be saved", |a| settled(a) && a.st.view.as_ref().unwrap().drums.as_ref().unwrap().rev != rev0);
    let dv = drums(&h);
    assert!(has(&dv.played, KICK, step, dv.grid, total), "the hit is in the grid");
    let (part, played) = stored(&session, &sec);
    assert!(part.tab.is_some() && part.groove.is_none(), "{part:?}");
    assert!(has(&played, KICK, step, dv.grid, total), "the hit is in song.json");
    let beat_s = 60.0 / dv.played.bpm;
    let t = step as f64 / dv.grid as f64 * beat_s;
    // The hand-added hit is placed like a drummer would, near but not on the step.
    let added = played.hits.iter().find(|x| row_of(x.key) == Some(KICK) && step_of(x.beat, dv.grid, total) == step).unwrap();
    assert!((added.beat - step as f64 / dv.grid as f64).abs() < 0.3 / dv.grid as f64, "{added:?}");
    assert!(in_events(&session, &sec, KICK, t), "the hit is in the song's events");
    // The recorded hits kept their timing: at least some are off the grid.
    assert!(!band::feel::off_grid(&dv.played, 0.01).is_empty(), "the drummer's own timing is kept");
    // Clicking again makes it loud.
    click_at(&mut h, p);
    let rev1 = dv.rev;
    wait(&mut h, "loud", |a| settled(a) && a.st.view.as_ref().unwrap().drums.as_ref().unwrap().rev != rev1);
    let dv = drums(&h);
    assert_eq!(dv.cells().get(&(KICK, step)).map(|x| Level::of(x.vel)), Some(Level::Loud));
    shot(&mut h, "20-drums-clicked");

    // One-click change.
    let before = dv.played.hits.len();
    let rev2 = dv.rev;
    h.get_by_label("Simpler").click();
    wait(&mut h, "simpler", |a| settled(a) && a.st.view.as_ref().unwrap().drums.as_ref().unwrap().rev != rev2);
    let dv = drums(&h);
    assert_eq!(dv.part.edits, vec!["simpler".to_string()]);
    assert_ne!(dv.played.hits.len(), before, "simpler changes the pattern");
    assert!(dv.played.hits.len() < before);

    // Undo takes it back.
    let rev3 = dv.rev;
    h.get_by_label("Undo").click();
    wait(&mut h, "undo", |a| settled(a) && a.st.view.as_ref().unwrap().drums.as_ref().unwrap().rev != rev3);
    let dv = drums(&h);
    assert!(dv.part.edits.is_empty(), "{:?}", dv.part.edits);
    assert_eq!(dv.played.hits.len(), before);

    // Search and set a groove.
    h.state_mut().as_mut().unwrap().st.drums.search = "bossa".into();
    h.step();
    h.get_by_label("Find").click();
    wait(&mut h, "grooves", |a| !a.st.drums.searching && !a.st.drums.results.is_empty());
    let found = app(&h).st.drums.results[0].clone();
    assert_ne!(found.id, groove);
    let label = superjam_app::ui::drums::chip_label(&app(&h).st.drums.results, 0);
    shot(&mut h, "20-drums-search");
    let rev4 = dv.rev;
    h.get_by_label(&label).click();
    wait(&mut h, "the bossa groove", |a| settled(a) && a.st.view.as_ref().unwrap().drums.as_ref().unwrap().rev != rev4);
    let dv = drums(&h);
    assert_eq!(dv.part.groove.as_deref(), Some(found.id.as_str()));
    assert!(dv.part.tab.is_none());

    // Tap kick and snare in while the loop plays.
    h.get_by_label("Tap a beat").click();
    h.step();
    if !app(&h).st.playing {
        h.state_mut().as_mut().unwrap().st.toggle_play();
    }
    let dv = drums(&h);
    let total = dv.steps();
    let cells = dv.cells();
    let (frames, rate) = {
        let v = app(&h).st.view.as_ref().unwrap();
        (v.frames, v.rate)
    };
    let late = (TAP_LATE_S * rate as f64) as usize;
    let mut tapped = vec![];
    for (key, row) in [(egui::Key::F, KICK), (egui::Key::J, SNARE)] {
        // Wait for the playhead to reach a step this drum does not play yet, then tap.
        let mut hit = None;
        for _ in 0..2000 {
            h.step();
            let a = app(&h);
            // Where a tap now lands, by the panel's own reckoning (the part's place in the song).
            let Some(s) = a.st.drums_tap_step() else { continue };
            // One frame moves the playhead on by about a quarter of a step: keep the steps around it empty too.
            let free = |x: i64| !cells.contains_key(&(row, x.rem_euclid(total))) && !tapped.iter().any(|(r, t)| *r == row && *t == x.rem_euclid(total));
            if s % 2 == 1 && free(s - 1) && free(s) && free(s + 1) {
                h.key_press(key);
                h.step();
                hit = Some(s);
                break;
            }
        }
        let s = hit.expect("the playhead to reach an empty step");
        let shown = (0..total).filter(|x| app(&h).st.drums.overlay().any(|c| c.row == row && c.step == *x)).collect::<Vec<_>>();
        let a = app(&h);
        assert!(shown.iter().any(|x| (x - s).abs() <= 1), "the tap of {key:?} shows at once, near step {s}: {shown:?}; tap {} playing {} keyboard {} focus {:?}; now {:?} before {:?}; grid {}/{}", a.st.drums.tap, a.st.playing, h.ctx.egui_wants_keyboard_input(), h.ctx.memory(|m| m.focused()), drums(&h).cells().get(&(row, s)), cells.get(&(row, s)), drums(&h).grid, dv.grid);
        tapped.push((row, *shown.last().unwrap()));
    }
    shot(&mut h, "20-drums-tapping");
    assert!(app(&h).st.drums.tap, "still tapping");
    let n = format!("{} tapped", app(&h).st.drums.tapped);
    h.get_by_label(&n);
    // Enter ends tapping; the taps are one change.
    h.key_press(egui::Key::Enter);
    h.step();
    assert!(!app(&h).st.drums.tap, "Enter ends tapping");
    let rev5 = dv.rev;
    wait(&mut h, "the taps to be saved", |a| settled(a) && a.st.view.as_ref().unwrap().drums.as_ref().unwrap().rev != rev5);
    let dv = drums(&h);
    for (row, s) in &tapped {
        let near: Vec<i64> = dv.played.hits.iter().filter(|x| row_of(x.key) == Some(*row)).map(|x| step_of(x.beat, dv.grid, total)).collect();
        assert!(has(&dv.played, *row, *s, dv.grid, total), "tapped {} on step {s}; grid {} total {total}/{}; steps {near:?}; part {:?}", ROWS[*row].0, dv.grid, dv.steps(), dv.part);
    }
    let (_, played) = stored(&session, &sec);
    for (row, s) in &tapped {
        assert!(has(&played, *row, *s, dv.grid, total), "song.json has the tapped {} on step {s}", ROWS[*row].0);
    }
    shot(&mut h, "20-drums-tapped");

    // Undo takes the taps back: the searched groove plays again.
    let rev6 = dv.rev;
    h.get_by_label("Undo").click();
    wait(&mut h, "undo", |a| settled(a) && a.st.view.as_ref().unwrap().drums.as_ref().unwrap().rev != rev6);
    let dv = drums(&h);
    assert_eq!(dv.part.groove.as_deref(), Some(found.id.as_str()));
    for (row, s) in &tapped {
        assert!(!has(&dv.played, *row, *s, dv.grid, total), "undo took the tapped {} out", ROWS[*row].0);
    }
    // The header says so at once: the real drummer's groove again, not "your own version".
    h.step();
    let head = superjam_app::ui::drums::header(&dv, None);
    assert!(head.contains("a real drummer's"), "{head}");
    h.get_by_label_contains("Drummer: a real drummer's");

    // Closing the drums in the Editor ends tapping.
    h.get_by_label("Tap a beat").click();
    h.step();
    assert!(app(&h).st.drums.tap);
    h.state_mut().as_mut().unwrap().st.tracks_ui.editor = None;
    for _ in 0..3 {
        h.step();
    }
    assert!(!app(&h).st.drums.tap, "tapping ends when the drums are no longer shown");
}

#[test]
fn nothing_looping_says_what_to_do() {
    let dir = tmp("empty");
    let wav = guitarist(&dir);
    let mut h = open(&dir.join("session"), &wav);
    h.state_mut().as_mut().unwrap().open_panel(Tab::Editor);
    h.step();
    h.step();
    h.get_by_label_contains("Double-click a track");
    shot(&mut h, "20-drums-empty");
}
