//! The start page on its own: three projects (two demo songs and an empty one), the buttons,
//! making a new project by name and opening a card. Pictures go to `target/shots/`.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::{Path, PathBuf};
use std::time::Duration;

// The page is compiled here directly, with the two app modules it uses, so the test
// does not depend on how the window wires it in.
mod brand {
    pub use superjam_app::brand::*;
}
mod widgets {
    pub use superjam_app::widgets::*;
}
mod tracks {
    pub use superjam_app::ui::tracks::*;
}
#[path = "../src/ui/home.rs"]
mod home;
use home::{Home, HomeAction};

struct Page {
    home: Home,
    listed: Vec<sj::session::Project>,
    unlisted: Vec<sj::session::Project>,
    current: Option<PathBuf>,
    last: Option<HomeAction>,
}

type H = Harness<'static, Page>;

fn shot(h: &mut H, name: &str) {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().expect("render").save(d.join(format!("{name}.png"))).unwrap();
}

/// Copies the top-level files of a project (its song and state, not its recordings).
fn copy_project(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        if e.path().is_file() {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

fn projects_folder() -> PathBuf {
    let root = std::env::temp_dir().join(format!("superjam-test-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let projects = root.join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    let demos = dirs_with_songs();
    assert!(demos.len() >= 2, "needs two demo projects with a song.json in the data folder");
    for d in demos.iter().take(2) {
        copy_project(d, &projects.join(d.file_name().unwrap()));
    }
    let own = projects.join("Kitchen riff.sj");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("state.json"), "").unwrap();
    // SAFETY: set before anything else in this test binary reads the environment.
    unsafe {
        std::env::set_var("SJ_PROJECTS", &root);
        std::env::set_var("SJ_DATA", &root);
    }
    root
}

fn dirs_with_songs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap();
    let src = PathBuf::from(home).join("Library/Application Support/superjam/projects");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&src)
        .map(|rd| rd.flatten().map(|e| e.path()).collect::<Vec<PathBuf>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p: &PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Demo - ")) && p.join("song.json").is_file())
        .collect();
    out.sort();
    out
}

fn open(theme: egui::Theme, current: Option<PathBuf>) -> H {
    let (listed, unlisted) = sj::listing::split();
    let page = Page { home: Home::default(), listed, unlisted, current, last: None };
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 800.0)).with_pixels_per_point(2.0).with_theme(theme).wgpu().build_ui_state(
        |ui, p: &mut Page| {
            egui::CentralPanel::default().show(ui, |ui| {
                if let Some(a) = p.home.ui(ui, &p.listed, &p.unlisted, p.current.as_deref()) {
                    p.last = Some(a);
                }
            });
        },
        page,
    );
    // Let the song pictures load off the window's thread.
    for _ in 0..40 {
        h.step();
        std::thread::sleep(Duration::from_millis(25));
    }
    h.run();
    h
}

#[test]
fn the_home_page_lists_projects_and_makes_new_ones() {
    let root = projects_folder();
    let projects = sj::session::projects();
    assert_eq!(projects.len(), 3, "{projects:?}");
    let demo = projects.iter().find(|p| p.name.starts_with("Demo - ")).unwrap().clone();
    let demo_card = demo.name.trim_start_matches("Demo - ").to_string();
    let own = projects.iter().find(|p| p.name == "Kitchen riff").expect("own project listed").dir.clone();

    let mut h = open(egui::Theme::Dark, Some(own.clone()));
    h.get_by_label("Start jamming");
    h.get_by_label("New project…");
    h.get_by_label("Back to Kitchen riff");
    h.get_by_label("Recent");
    h.get_by_label("Songs to look at first");
    h.get_by_label("Kitchen riff");
    h.get_by_label(&demo_card);
    shot(&mut h, "60-home-dark");

    // Start jamming makes a project at once, with a day's name.
    h.get_by_label("Start jamming").click();
    h.run();
    match h.state_mut().last.take() {
        Some(HomeAction::New(name)) => assert!(name.starts_with("Jam on "), "{name}"),
        _ => panic!("Start jamming should ask for a new project at once"),
    }

    // A new project, by name.
    h.get_by_label("New project…").click();
    h.run();
    h.get_by_role(Role::TextInput).type_text("Night bus");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    match h.state_mut().last.take() {
        Some(HomeAction::New(name)) => assert_eq!(name, "Night bus"),
        _ => panic!("Enter in the name box should ask for a new project"),
    }

    // A card opens its project; Back goes back.
    h.get_by_label(&demo_card).click();
    h.run();
    match h.state_mut().last.take() {
        Some(HomeAction::Open(dir)) => assert_eq!(dir, demo.dir),
        _ => panic!("clicking a card should open it"),
    }
    h.get_by_label("Back to Kitchen riff").click();
    h.run();
    assert!(matches!(h.state_mut().last.take(), Some(HomeAction::Back)));

    // Renaming a project that is not open moves its folder.
    let renamed = sj::session::rename_project(&own, "Kitchen riff two").expect("rename");
    assert!(renamed.is_dir() && !own.exists());
    assert!(sj::session::rename_project(&renamed, "").is_err());

    // A project an agent made somewhere else waits under Unlisted until the person lists it.
    let outside = root.join("elsewhere/Agent song.sj");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("state.json"), "").unwrap();
    // (noted() leaves scratch folders out, so the test files it the way noted() would.)
    sj::listing::set_listed(&outside, false);
    let mut h = open(egui::Theme::Dark, None);
    assert!(h.query_by_label("Agent song").is_none(), "not under Recent before it is listed");
    h.get_by_label("Unlisted (1)").click();
    h.run();
    h.get_by_label("Agent song");
    shot(&mut h, "62-home-unlisted");
    // Listing is in the card's right-click menu.
    h.get_by_label("Agent song").click_secondary();
    h.run();
    h.get_by_label("List under Recent").click();
    h.run();
    match h.state_mut().last.take() {
        Some(HomeAction::List(dir, true)) => assert_eq!(dir.canonicalize().unwrap(), outside.canonicalize().unwrap()),
        _ => panic!("List should list the project"),
    }
    sj::listing::set_listed(&outside, true);
    let (listed, unlisted) = sj::listing::split();
    assert!(listed.iter().any(|p| p.name == "Agent song") && unlisted.is_empty());

    // With nothing open there is no Back button; the light theme.
    let mut h = open(egui::Theme::Light, None);
    assert!(h.query_by_label_contains("Back to").is_none());
    shot(&mut h, "61-home-light");
    let _ = std::fs::remove_dir_all(root);
}
