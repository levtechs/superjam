//! "Play it yourself": an agent writes a section with a bass style and a
//! written lead; the person opens the part as tab, silences the built-in bass,
//! plays it (a stand-in, no sound card), keeps the take, uses it in place of
//! the built-in bass, and Undo brings the built-in bass back.

use analyze::key::{Key, Mode};
use analyze::sim::{Rng, Style, Timing, make_score, progressions, render};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use superjam_app::{App, Options, Tab};

type H = Harness<'static, Option<App>>;

const LEAD_IN: f64 = 1.0;
const BPM: f64 = 104.0;

fn shot(h: &mut H, name: &str) {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().expect("render").save(d.join(format!("{name}.png"))).unwrap();
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("superjam-playit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Four bars of strummed chords at 104 bpm, as a file: the person playing along.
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

fn agent(session: &PathBuf, name: &str, args: serde_json::Value) -> String {
    let s = sj::session::Session::open(Some(session.clone())).unwrap();
    let mut ctx = sj::ctx::Ctx::new(s);
    let o = sj::tools::call(&mut ctx, name, &args, Some("test".into()));
    assert!(!o.is_error, "{name}: {}", o.text);
    o.text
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

fn stored(session: &PathBuf) -> song::Song {
    song::store::load(session).unwrap().expect("a song")
}

fn bass_muted(a: &App) -> bool {
    let i = render::sources::SOURCES.iter().position(|s| *s == "bass").unwrap();
    a.st.view.as_ref().map(|v| v.mute.get(i).copied().unwrap_or(false)).unwrap_or(false)
}

#[test]
fn a_written_part_is_shown_as_tab_and_the_persons_take_replaces_it() {
    let dir = tmp("flow");
    let wav = guitarist(&dir);
    let session = dir.join("session");
    std::fs::create_dir_all(&session).unwrap();

    // The agent writes a verse: a bass style and a written lead.
    agent(&session, "set_section", json!({"section": "verse", "bars": 4, "tempo": BPM, "chords": "Em | C | G | D"}));
    agent(&session, "set_bass", json!({"section": "verse", "style": "root8"}));
    agent(&session, "set_part", json!({"section": "verse", "part": "lead", "notes": "1.1 E4 1/4; 1.2 G4 1/4; 1.3 A4 1/4; 1.4 B4 1/4; 2.1 E5 1/2; 2.3 D5 1/2; 3.1 B4 1/8; 3.1.3 A4 1/8; 3.2 G4 1/4; 4.1 E4 1"}));
    agent(&session, "set_song_loop", json!({"section": "verse"}));

    let mut h = open(&session, &wav);
    h.state_mut().as_mut().unwrap().show(Tab::Song);
    wait(&mut h, "the verse to loop", |a| a.st.view.as_ref().map(|v| v.section.as_deref() == Some("verse") && v.song.is_some()).unwrap_or(false));

    // The verse on its own (Open on the Song tab), and the window, with both parts.
    h.state_mut().as_mut().unwrap().open_panel(Tab::Section("verse".into()));
    h.run_steps(3);
    h.get_by_label("Play a part myself").click();
    h.step();
    h.step();
    shot(&mut h, "40-playit-open");
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Bass").last().unwrap().click(); // the part editor has a "Bass" lane button too; the window's is drawn last
    h.step();
    h.step();
    let bass = song::playtab::part_for_playing(&stored(&session), "verse", "bass").unwrap();
    println!("{}", bass.text());
    assert!(bass.notes > 0);
    assert!(bass.tab.lines().any(|l| l.starts_with('E') && l.chars().any(|c| c.is_ascii_digit())), "bass tab has frets on the E string");
    h.get_by_label(&bass.tab);
    h.get_by_label(&bass.summary);
    shot(&mut h, "40-playit-bass");

    h.get_by_role_and_label(egui::accesskit::Role::Button, "Lead").click();
    h.step();
    h.step();
    let lead = song::playtab::part_for_playing(&stored(&session), "verse", "lead").unwrap();
    println!("{}", lead.text());
    assert_eq!(lead.notes, 10);
    assert!(lead.tab.chars().any(|c| c.is_ascii_digit()));
    h.get_by_label(&lead.tab);
    shot(&mut h, "40-playit-lead");

    // Back to the bass: silence it.
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Bass").last().unwrap().click();
    h.step();
    h.step();
    h.get_by_label("Silence the built-in bass while I play").click();
    h.step();
    wait(&mut h, "the built-in bass to be silent", |a| bass_muted(a) && !a.st.busy());
    assert!(stored(&session).section("verse").unwrap().bass.is_some(), "silencing keeps the part");

    // "Use my take" waits for a take.
    assert!(h.get_by_label("Use my take instead of the built-in one").accesskit_node().is_disabled(), "no take yet");

    // Listen (the window's button), play, and keep with K.
    h.get_all_by_label("Listen").last().unwrap().click();
    h.step();
    assert!(app(&h).st.listening(), "{}", app(&h).st.status);
    assert_eq!(superjam_app_lane(&h), "bass");
    assert!(app(&h).st.status.contains("press K"), "{}", app(&h).st.status);
    h.state_mut().as_mut().unwrap().st.sim_restart();
    let_them_play(&mut h);
    wait(&mut h, "the phrase", |a| !a.st.jam.phrases.is_empty());
    h.key_press(egui::Key::K);
    h.step();
    wait(&mut h, "the take on the verse", |a| !a.st.jam.keeping && !a.st.busy() && stored_has_bass_take(&a.st.project));
    println!("status after K: {}", app(&h).st.status);
    for _ in 0..4 {
        h.step();
    }
    shot(&mut h, "40-playit-kept");

    // Use the take in place of the built-in bass.
    h.get_by_label("Use my take instead of the built-in one").click();
    h.step();
    wait(&mut h, "the built-in bass to go", |a| !a.st.busy() && song::store::load(&a.st.project).ok().flatten().map(|s| s.section("verse").unwrap().bass.is_none()).unwrap_or(false) && !bass_muted(a));
    println!("status after use: {}", app(&h).st.status);
    assert!(stored_has_bass_take(&session), "the take stays");
    for _ in 0..4 {
        h.step();
    }
    shot(&mut h, "40-playit-used");

    // Undo brings the built-in bass back.
    h.state_mut().as_mut().unwrap().st.undo_now();
    h.step();
    wait(&mut h, "the built-in bass to come back", |a| !a.st.busy() && song::store::load(&a.st.project).ok().flatten().map(|s| s.section("verse").unwrap().bass.is_some()).unwrap_or(false));
    println!("status after undo: {}", app(&h).st.status);
    for _ in 0..4 {
        h.step();
    }
    shot(&mut h, "40-playit-undone");
}

fn stored_has_bass_take(project: &std::path::Path) -> bool {
    song::store::load(project).ok().flatten().and_then(|s| s.section("verse").map(|v| v.takes.iter().any(|t| t.lane == "bass"))).unwrap_or(false)
}

fn superjam_app_lane(h: &H) -> &'static str {
    ["guitar", "lead", "bass", "voice"][app(h).st.jam.lane]
}
