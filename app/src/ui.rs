//! The window: a toolbar, and panels that can be rearranged.

pub mod drums;
pub mod home;
mod jam;
mod playit;
mod takes;
mod remote;
mod song;
mod roll;
pub mod tracks;
mod editor;
mod review;

use crate::builder::{BlockView, Event, Handle, Job, LogLine, View};
use crate::engine::{self, Core, Input, Msg, Output, Remote};
use crate::widgets::{self, BAD, BRAND, DRAFT, dim, pct, target_colour, target_title};
use egui::{Color32, RichText, Stroke, Ui, vec2};
use egui_dock::{DockArea, DockState, NodeIndex, Style, TabViewer};
use render::mix::Mix;
use render::sources::{DRUM_BUSES, SOURCES, TARGETS};
use serde_json::json;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Options {
    /// The session folder. `None` uses the standard one.
    pub session: Option<PathBuf>,
    /// Open the sound card. Off for tests, which drive the engine by hand.
    pub audio: bool,
    /// With no sound card: a recording that stands in for the instrument, so
    /// the whole jam flow can be tried without anyone playing.
    pub input_wav: Option<PathBuf>,
    /// Start on the home page (the app does; tests and the driver go straight to the project).
    pub home: bool,
}

/// A recording that plays the part of the person with the guitar.
pub struct Sim {
    audio: Vec<f32>,
    pos: usize,
    tx: Option<rtrb::Producer<f32>>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Tab {
    Jam,
    Song,
    /// The notes of one track (or the band's drums) in one part.
    Editor,
    Loop,
    Blocks,
    Mixer,
    Agents,
    /// One part of the song opened on its own, to work on it (like a subbuild).
    Section(String),
    /// One of the person's takes in a part: where it starts, how long, how loud.
    Take,
    /// A built-in part written out as chords and tab, to learn and play in its place.
    PlayIt,
}

/// A value the human is changing. The engine hears it at once; the session
/// is written when the hand lets go.
struct Edit {
    value: f32,
    at: Instant,
}

pub struct St {
    /// Play was asked for while the sound was being prepared.
    pub play_when_ready: bool,
    /// The folder of the project that is open.
    pub project: PathBuf,
    /// Set by the project menu; the window opens it after the frame.
    want_project: Option<PathBuf>,
    pub settings: crate::settings::Settings,
    devices: Option<(Instant, engine::Devices)>,
    new_name: String,
    builder: Handle,
    remote: Remote,
    output: Option<Output>,
    /// The engine itself when no sound card is open.
    manual: Option<Core>,
    scratch: Vec<f32>,
    input: Option<Input>,
    pub view: Option<View>,
    activity: Vec<LogLine>,
    pub playing: bool,
    /// Compare: hear the loop without any block.
    pub dry: bool,
    bypassed: BTreeSet<String>,
    edits: HashMap<String, Edit>,
    meter: [f32; 2],
    pub status: String,
    status_bad: bool,
    pub problem: Option<String>,
    audio_note: Option<String>,
    waiting: Option<Box<Mix>>,
    last: Instant,
    load: f32,
    busy: u32,
    pub jam: jam::JamSt,
    pub drums: drums::DrumsSt,
    /// The free tracks: the editor, the review ticks, the new-track form.
    pub tracks_ui: tracks::TracksUi,
    sim: Option<Sim>,
    /// Start from the top when the next mixer arrives.
    rewind: bool,
    /// One entry per tool call under way, oldest first.
    pending: VecDeque<Pending>,
    /// What Undo would take back: how to name it, and the section to loop again afterwards.
    pub undo: Option<(String, Option<String>)>,
    /// Nesting of Mixer changes in progress, so one click is one Undo step.
    pub(crate) mix_depth: u32,
    /// When Undo last asked before reaching back into an earlier sitting.
    undo_asked: Option<std::time::Instant>,
    /// When the status line last said something was refused (Undo right after it asks first).
    refused: Option<std::time::Instant>,
    /// The saved tape file put back on the tape at open; removed at the next save.
    pub(crate) restored: Option<PathBuf>,
    /// The minute-by-minute save of unkept playing: when it last ran, how far the tape was, the one being
    /// written, and this sitting's file.
    autosave_at: Option<std::time::Instant>,
    autosave_hi: u64,
    /// The tape position of the last sound he made (for saving soon after a phrase).
    autosave_loud: u64,
    autosave_rx: Option<std::sync::mpsc::Receiver<TapeOut>>,
    autosaved: Option<PathBuf>,
    /// The last keep put a mark on the tape (a dropped file does not).
    kept_mark: bool,
    /// The newest request of an agent's `transport` tool that has been carried out.
    seq_done: u64,
    /// The loop range the engine was last told, and whether the song stops at its end.
    pub(crate) view_range: (Option<(usize, usize)>, bool),
    /// A panel to bring to the front (or open) after this frame.
    pub(crate) want_panel: Option<Tab>,
    /// A loop choice the person made that the background thread has not shown back yet.
    pub(crate) sel_want: Option<Option<String>>,
    /// Which time the selected part plays in the song is the one looping (0 is its first time).
    pub(crate) sel_copy: usize,
    /// The panels open in the window, for the Panels menu.
    pub(crate) open_tabs: Vec<Tab>,
    /// Panels the person closed this frame, for what closing them means.
    closed_tabs: Vec<Tab>,
    /// The names of the take and "Play it yourself" panels, as they last drew.
    take_name: Option<String>,
    playit_name: Option<String>,
    /// "Back to the song" was pressed in a part's tab.
    pub(crate) want_close_part: bool,
    /// A panel arrangement to switch to after this frame.
    want_layout: Option<String>,
    /// The song timeline's zoom and scroll.
    pub(crate) tl: song::Timeline,
    /// The file the song was last exported to.
    pub(crate) last_export: Option<PathBuf>,
    /// What Redo would bring back.
    pub redo: Option<String>,
    /// What the last Undo took back, and what a Redo is bringing back (to name them).
    undid: Option<String>,
    redoing: Option<String>,
    /// An export waiting for the person to say whether silenced parts go in the file.
    pub(crate) export_ask: Option<(PathBuf, Vec<String>)>,
    /// The song is being saved to a file.
    pub saving: bool,
    /// How many times the engine stopped by itself at the song's end, as last seen.
    ends_seen: u64,
    /// Go to the home page after this frame.
    want_home: bool,
    /// The panels should go back to where they started.
    reset_layout: bool,
    /// The tempo while it is being dragged or typed.
    tempo_edit: Option<f64>,
    /// How far the top bar shrinks to fit the window.
    bar_fit: widgets::Fit,
}

/// What to do when a tool call the person started comes back.
#[derive(Default)]
pub(crate) struct Pending {
    /// What to say, in place of the tool's own answer (which is written for agents).
    say: Option<String>,
    /// Set when the call can be taken back.
    undo: Option<(String, Option<String>)>,
}

/// The panel arrangements: "default" (everything), "jam" (catching ideas) and "song" (arranging).
pub const LAYOUTS: [(&str, &str, &str); 3] = [
    ("default", "Default", "Song and Jam on top, Blocks below, Mixer and Agents on the right."),
    ("jam", "Jam", "For catching ideas: the Jam panel large, Blocks under it, the Mixer on the right."),
    ("song", "Song", "For arranging: the song timeline large, Blocks below, Mixer on the right."),
];

/// Where every panel starts, in one of the arrangements.
fn layout(preset: &str) -> DockState<Tab> {
    match preset {
        "jam" => {
            let mut dock = DockState::new(vec![Tab::Jam, Tab::Song]);
            let surface = dock.main_surface_mut();
            let [main, _] = surface.split_right(NodeIndex::root(), 0.70, vec![Tab::Mixer, Tab::Agents]);
            surface.split_below(main, 0.62, vec![Tab::Blocks]);
            dock
        }
        "song" => {
            let mut dock = DockState::new(vec![Tab::Song, Tab::Jam]);
            let surface = dock.main_surface_mut();
            let [main, _] = surface.split_right(NodeIndex::root(), 0.74, vec![Tab::Mixer, Tab::Agents]);
            surface.split_below(main, 0.60, vec![Tab::Blocks]);
            dock
        }
        _ => {
            // The song across the top left, Mixer and Agents side by side under it, and the blocks
            // in a tall column on the right (a chain of blocks reads top to bottom there).
            let mut dock = DockState::new(vec![Tab::Jam, Tab::Song]);
            let surface = dock.main_surface_mut();
            let [main, _] = surface.split_right(NodeIndex::root(), 0.73, vec![Tab::Blocks]);
            let [_, bottom] = surface.split_below(main, 0.70, vec![Tab::Mixer]);
            surface.split_right(bottom, 0.52, vec![Tab::Agents]);
            dock
        }
    }
}

pub struct App {
    dock: DockState<Tab>,
    pub st: St,
    /// Whether this window opens the sound card (kept for opening another project).
    audio: bool,
    styled: bool,
    /// The home page is showing.
    pub home: bool,
    home_ui: home::Home,
    /// The person has been in a project this time (so "Back to …" means something).
    visited: bool,
}

impl App {
    pub fn new(ctx: &egui::Context, mut opts: Options) -> anyhow::Result<Self> {
        // With no folder named, open the project that was open last; the very
        // first time, make one.
        let project = match &opts.session {
            Some(d) => d.clone(),
            None => match sj::session::current() {
                Some(d) => d,
                None => {
                    let d = sj::session::new_project("First jam")?;
                    sj::session::set_current(&d)?;
                    d
                }
            },
        };
        opts.session = Some(project.clone());
        let audio = opts.audio;
        let wake = ctx.clone();
        let builder = crate::builder::start(opts.session.clone(), move || wake.request_repaint())?;
        let rate = render::RATE;
        let (mut core, remote) = engine::new(rate);
        let restored = restore_tape(&project, &mut core, rate);
        let (output, manual, audio_note) = if opts.audio {
            match engine::open_output(core, rate, crate::settings::load().output.as_deref()) {
                Ok(o) => (Some(o), None, None),
                Err(e) => {
                    // The engine went into the failed stream; start a fresh
                    // one that the window drives so everything else works.
                    return Self::silent(ctx, opts, format!("No sound: {e:#}"));
                }
            }
        } else {
            (None, Some(core), None)
        };
        let mut app = Self::assemble(builder, remote, output, manual, audio_note, project, audio);
        app.home = opts.home;
        if !opts.home && app.st.output.is_some() && app.st.settings.listen == Some(true) {
            // Listening was on last time: catch ideas from the first note.
            app.st.set_live(true);
            if app.st.listening() {
                let was = app.st.status.clone();
                app.st.say(format!("{was} (Listen was on last time, so it is on again.)"), false);
            }
        }
        if let Some((secs, ms, file)) = restored {
            app.st.jam.scan_all = true;
            app.st.jam.restored_end = Some(app.st.remote.tape.available().1);
            app.st.restored = Some(file);
            let was = app.st.status.clone();
            let m = (secs / 60.0).floor() as u64;
            let len = if m > 0 { format!("{m}:{:02}", (secs as u64) % 60) } else { format!("{} s", secs.round() as u64) };
            let back = format!(
                "\"{}\" still had playing you did not keep, from {} ({len}). It is back on the tape: K keeps it, or drag over the tape to pick a part of it.",
                sj::session::project_name(&app.st.project),
                crate::widgets::ago(ms)
            );
            app.st.say(if was.is_empty() { back } else { format!("{was} {back}") }, false);
        }
        if let (Some(path), true) = (&opts.input_wav, app.st.manual.is_some()) {
            let audio = render::sources::load_wav_mono(path, rate)?;
            app.st.sim = Some(Sim { audio, pos: 0, tx: None });
        }
        Ok(app)
    }

    fn silent(ctx: &egui::Context, opts: Options, note: String) -> anyhow::Result<Self> {
        let wake = ctx.clone();
        let project = opts.session.clone().unwrap_or_else(sj::session::standard_dir);
        let builder = crate::builder::start(opts.session, move || wake.request_repaint())?;
        let (core, remote) = engine::new(render::RATE);
        Ok(Self::assemble(builder, remote, None, Some(core), Some(note), project, opts.audio))
    }

    /// Saves what is on the tape and was not kept (for tests; the window does it when it closes).
    pub fn save_tape_now(&mut self) {
        self.st.save_tape();
    }

    /// Closes this project and opens another in the same window.
    fn open_project(&mut self, ctx: &egui::Context, dir: PathBuf) {
        self.st.save_tape();
        let name = sj::session::project_name(&dir);
        match Self::new(ctx, Options { session: Some(dir.clone()), audio: self.audio, input_wav: None, home: false }) {
            Ok(mut new) => {
                sj::listing::opened(&dir);
                if let Err(e) = sj::session::set_current(&dir) {
                    new.st.say(format!("Opened '{name}', but could not note it for the agent: {e:#}"), true);
                } else {
                    // The agent is only mentioned once one has worked with him (here or in the last project).
                    let agent_here = |d: &std::path::Path| {
                        std::fs::read_to_string(d.join("log.jsonl")).is_ok_and(|t| t.lines().any(|l| l.contains("\"by\"") && !l.contains("\"by\":\"human\"") && !l.contains("\"by\":\"window\"")))
                    };
                    if !self.st.activity.is_empty() || agent_here(&dir) {
                        new.st.say(format!("Opened '{name}'. Your agent follows you here: what you ask it next works on this project."), false);
                    } else {
                        new.st.say(format!("Opened '{name}'."), false);
                    }
                }
                // What agents did in this project before is history, not news.
                ctx.data_mut(|d| {
                    d.remove::<u128>(egui::Id::new("agent-fail-seen"));
                    d.remove::<u128>(egui::Id::new("agent-made-seen"));
                });
                // The stand-in player of a test window moves along.
                new.st.sim = self.st.sim.take().map(|mut s| {
                    s.tx = None;
                    s
                });
                *self = new;
            }
            Err(e) => self.st.say(format!("Could not open '{name}': {e:#}"), true),
        }
    }

    fn assemble(builder: Handle, remote: Remote, output: Option<Output>, manual: Option<Core>, audio_note: Option<String>, project: PathBuf, audio: bool) -> Self {
        // A project of ideas opens on Jam, to catch the next one; one with parts beyond the ideas
        // (a song being arranged) opens on the song.
        let ideas: std::collections::BTreeSet<String> = ::jam::load_ideas(&project).into_iter().map(|i| i.section).collect();
        let song_first = ::song::store::load(&project).ok().flatten().is_some_and(|s| s.sections.iter().any(|sec| !ideas.contains(&sec.id)));
        let mut app = Self::assemble_inner(builder, remote, output, manual, audio_note, project, audio);
        if song_first {
            app.show(Tab::Song);
        }
        app
    }

    fn assemble_inner(builder: Handle, remote: Remote, output: Option<Output>, manual: Option<Core>, audio_note: Option<String>, project: PathBuf, audio: bool) -> Self {
        // The project the window has open is the person's: it goes under Recent.
        sj::listing::opened(&project);
        Self {
            dock: layout(crate::settings::load().layout.as_deref().unwrap_or("default")),
            audio,
            styled: false,
            home: false,
            home_ui: home::Home::default(),
            visited: false,
            st: St {
                project,
                want_project: None,
                settings: crate::settings::load(),
                devices: None,
                new_name: String::new(),
                builder,
                remote,
                output,
                manual,
                scratch: vec![0.0; 2 * 4800],
                input: None,
                view: None,
                activity: Vec::new(),
                playing: false,
                dry: false,
                bypassed: BTreeSet::new(),
                edits: HashMap::new(),
                meter: [0.0; 2],
                status: String::new(),
                status_bad: false,
                problem: None,
                audio_note,
                waiting: None,
                last: Instant::now(),
                load: 0.0,
                busy: 0,
                jam: jam::JamSt::default(),
                drums: drums::DrumsSt::default(),
                tracks_ui: tracks::TracksUi::default(),
                sim: None,
                rewind: false,
                pending: VecDeque::new(),
                undo: None,
                mix_depth: 0,
                undo_asked: None,
                refused: None,
            restored: None,
            autosave_at: None,
            autosave_hi: 0,
            autosave_loud: 0,
            autosave_rx: None,
            autosaved: None,
                kept_mark: false,
                seq_done: 0,
                view_range: (None, false),
                want_panel: None,
                sel_want: None,
                sel_copy: 0,
                open_tabs: Vec::new(),
                closed_tabs: Vec::new(),
                take_name: None,
                playit_name: None,
                want_close_part: false,
                want_layout: None,
                tl: song::Timeline::default(),
                last_export: None,
                redo: None,
                play_when_ready: false,
                undid: None,
                redoing: None,
                export_ask: None,
                saving: false,
                ends_seen: 0,
                want_home: false,
                reset_layout: false,
                tempo_edit: None,
                bar_fit: widgets::Fit::default(),
            },
        }
    }

    /// Opens the editor for one of the person's takes, as a click on it in the Song timeline does.
    pub fn edit_take(&mut self, ctx: &egui::Context, section: &str, take: &str) {
        self.st.take_open(ctx, section, take);
    }

    /// Brings a panel to the front.
    pub fn show(&mut self, tab: Tab) {
        if let Some(at) = self.dock.find_tab(&tab) {
            let _ = self.dock.set_active_tab(at);
        }
    }

    /// Brings a panel to the front, or opens it if it was closed. A part opened
    /// on its own goes below the song, as a subbuild does in SuperBrick.
    pub fn open_panel(&mut self, tab: Tab) {
        if let Some(at) = self.dock.find_tab(&tab) {
            let _ = self.dock.set_active_tab(at);
            return;
        }
        if matches!(tab, Tab::Section(_) | Tab::Editor | Tab::Take | Tab::PlayIt) {
            // As in SuperBrick: a part opens in a panel of its own under the song, so the whole song
            // stays in view above while the part is worked on. Parts opened later join that panel.
            let open_part = self.dock.iter_all_tabs().find(|(_, t)| matches!(t, Tab::Section(_) | Tab::Editor | Tab::Take | Tab::PlayIt)).map(|(_, t)| t.clone());
            if let Some(at) = open_part.and_then(|t| self.dock.find_tab(&t)) {
                let (surface, node) = (at.surface, at.node);
                if let Some(leaf) = self.dock[surface][node].get_leaf_mut() {
                    leaf.tabs.push(tab);
                    leaf.active = egui_dock::TabIndex(leaf.tabs.len() - 1);
                }
                self.dock.set_focused_node_and_surface(egui_dock::NodePath { surface, node });
                return;
            }
            if let Some(at) = self.dock.find_tab(&Tab::Song) {
                let _ = self.dock.set_active_tab(at);
                let (surface, node) = (at.surface, at.node);
                let [_, below] = self.dock[surface].split_below(node, 0.26, vec![tab]);
                self.dock.set_focused_node_and_surface(egui_dock::NodePath { surface, node: below });
                return;
            }
        }
        // Back where it belongs: beside a panel of its own group (the top: Song, Jam; the
        // bottom: Blocks; the side: Mixer, Agents), not over whatever had the focus.
        let group: &[Tab] = match tab {
            Tab::Song | Tab::Jam | Tab::Loop | Tab::Section(_) | Tab::Editor | Tab::Take | Tab::PlayIt => &[Tab::Song, Tab::Jam, Tab::Loop],
            Tab::Blocks => &[Tab::Blocks],
            Tab::Mixer | Tab::Agents => &[Tab::Mixer, Tab::Agents],
        };
        for g in group {
            if let Some(at) = self.dock.find_tab(g) {
                let (surface, node) = (at.surface, at.node);
                if let Some(leaf) = self.dock[surface][node].get_leaf_mut() {
                    leaf.tabs.push(tab);
                    leaf.active = egui_dock::TabIndex(leaf.tabs.len() - 1);
                }
                self.dock.set_focused_node_and_surface(egui_dock::NodePath { surface, node });
                return;
            }
        }
        // None of its group is open: give it its own area.
        let root = egui_dock::NodeIndex::root();
        match tab {
            Tab::Song | Tab::Jam | Tab::Loop | Tab::Section(_) | Tab::Editor | Tab::Take | Tab::PlayIt => {
                self.dock.main_surface_mut().split_above(root, 0.55, vec![tab]);
            }
            Tab::Blocks => {
                self.dock.main_surface_mut().split_right(root, 0.73, vec![tab]);
            }
            Tab::Mixer | Tab::Agents => {
                self.dock.main_surface_mut().split_below(root, 0.62, vec![tab]);
            }
        }
    }

    /// Opens or closes a panel that shows something only while it is open.
    fn follow(&mut self, tab: Tab, open: bool) {
        match (open, self.dock.find_tab(&tab)) {
            (true, None) => self.open_panel(tab),
            (false, Some(at)) => {
                let _ = self.dock.remove_tab(at);
            }
            _ => {}
        }
    }

    /// Closes the open part tab, if there is one, and shows the Song.
    fn close_part(&mut self) {
        let open: Vec<Tab> = self.dock.iter_all_tabs().map(|(_, t)| t.clone()).filter(|t| matches!(t, Tab::Section(_))).collect();
        for t in open {
            if let Some(at) = self.dock.find_tab(&t) {
                let _ = self.dock.remove_tab(at);
            }
        }
        if let Some(at) = self.dock.find_tab(&Tab::Song) {
            let _ = self.dock.set_active_tab(at);
        }
    }

    /// The start page: new project, the open one, and every project as a card.
    fn home_page(&mut self, ui: &mut Ui) {
        let (listed, unlisted) = sj::listing::split();
        let current = self.st.project.clone();
        let back = if self.visited { Some(current.as_path()) } else { None };
        self.home_ui.open = Some(current.clone());
        let action = egui::CentralPanel::default().show(ui, |ui| self.home_ui.ui(ui, &listed, &unlisted, back)).inner;
        let ctx = ui.ctx().clone();
        match action {
            Some(home::HomeAction::Back) => {
                self.home = false;
                self.visited = true;
            }
            Some(home::HomeAction::Open(dir)) => {
                self.visited = true;
                if dir == self.st.project {
                    self.home = false;
                } else {
                    self.open_project(&ctx, dir);
                }
            }
            Some(home::HomeAction::List(dir, on)) => {
                sj::listing::set_listed(&dir, on);
                let name = sj::session::project_name(&dir);
                self.home_ui.notice = if on { format!("\"{name}\" is under Recent now.") } else { format!("\"{name}\" is under Unlisted now.") };
            }
            Some(home::HomeAction::Forget(dir)) => {
                sj::listing::forget(&dir);
                self.home_ui.notice = format!("Took \"{}\" off the list. Its folder is still there.", sj::session::project_name(&dir));
            }
            Some(home::HomeAction::Rename(dir, name)) => match sj::session::rename_project(&dir, &name) {
                Ok(to) => {
                    sj::listing::renamed(&dir, &to);
                    self.home_ui.notice = format!("Renamed it to \"{name}\".");
                }
                Err(e) => self.home_ui.notice = format!("Could not rename it: {e:#}"),
            },
            Some(home::HomeAction::New(name)) => match sj::session::new_project(&name) {
                Ok(dir) => {
                    self.visited = true;
                    self.open_project(&ctx, dir)
                }
                Err(e) => self.home_ui.notice = format!("Could not make the project: {e:#}"),
            },
            None => {}
        }
    }

    /// One frame.
    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.st.tick(&ctx, None);
        self.frame(ui);
    }

    /// One frame for tests: time moves by `dt` seconds instead of by the clock.
    pub fn draw_step(&mut self, ui: &mut Ui, dt: f32) {
        let ctx = ui.ctx().clone();
        self.st.tick(&ctx, Some(dt));
        self.frame(ui);
    }

    fn frame(&mut self, ui: &mut Ui) {
        // A sound file dropped on the window is kept as an idea, like a phrase from the tape.
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        // On a track (its row on the Song tab or its editor) it goes into the track's kit or sampler instead.
        let target = self.st.tracks_ui.under_ptr.take();
        for p in dropped {
            match &target {
                Some((track, to)) if sj::convert::is_audio(&p) => self.st.file_to_track(track, to.clone(), &p),
                _ => self.st.import_file(&p),
            }
        }
        let ctx = ui.ctx().clone();
        self.st.open_tabs = self.dock.iter_all_tabs().map(|(_, t)| t.clone()).collect();
        self.st.jam.learning = playit::open_section(&ctx);
        // Shortcuts work unless he is typing. A clicked button keeps egui's focus, so "is any widget
        // focused" would swallow K and Space after every click, and Space would press that button again:
        // take Space before any widget sees it.
        let typing = typing_now(&ctx);
        if !typing && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
            // With the editor in front (or under the pointer), Space loops the part it shows.
            let in_editor = matches!(self.dock.find_active_focused(), Some((_, Tab::Editor)));
            self.st.space(in_editor);
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::Home)) {
            // Home goes back to the start, as in a DAW (the toolbar button goes first when room is short).
            let _ = self.st.remote.send(Msg::Seek(self.st.view_range.0.map(|r| r.0).unwrap_or(0)));
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::K)) {
            // Shift+K keeps the other way: as a new idea when K would add on top, and the reverse.
            let other = ctx.input(|i| i.modifiers.shift);
            self.st.keep_as(other);
        }
        if !typing && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
            if ctx.input(|i| i.modifiers.shift) {
                self.st.redo_now();
            } else {
                self.st.undo_now();
            }
        }
        if !self.styled {
            // Scroll bars that can be seen, so nothing is cut off without a sign.
            self.styled = true;
            ctx.all_styles_mut(|s| s.spacing.scroll = egui::style::ScrollStyle::solid());
        }
        if std::mem::take(&mut self.st.reset_layout) {
            self.dock = layout(self.st.settings.layout.as_deref().unwrap_or("default"));
        }
        if let Some(name) = self.st.want_layout.take() {
            self.dock = layout(&name);
            self.st.settings.layout = Some(name);
            crate::settings::save(&self.st.settings);
        }
        if std::mem::take(&mut self.st.want_close_part) {
            self.close_part();
        }
        if let Some(tab) = self.st.want_panel.take() {
            self.open_panel(tab);
        }
        if std::mem::take(&mut self.st.want_home) {
            if self.st.playing {
                self.st.toggle_play();
            }
            self.home = true;
        }
        if self.home {
            self.home_page(ui);
            return;
        }
        egui::Panel::top("toolbar").show(ui, |ui| self.st.toolbar(ui));
        if self.st.jam.replace_take.is_some() {
            if !typing_now(&ctx) && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.st.cancel_record_again();
            } else {
                egui::Panel::top("record-again").show(ui, |ui| self.st.record_again_bar(ui));
            }
        }
        egui::Panel::bottom("status").show(ui, |ui| self.st.status_bar(ui));
        // The take and "Play it yourself" are panels that come and go with what they show.
        self.follow(Tab::Take, takes::is_open(&ctx));
        self.follow(Tab::PlayIt, playit::is_open(&ctx));
        egui::CentralPanel::default().show(ui, |ui| {
            DockArea::new(&mut self.dock)
                .style(Style::from_egui(ui.style()))
                .show_leaf_collapse_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_inside(ui, &mut Viewer { st: &mut self.st });
        });
        // Drum clicks are sent and tapping ends even when the editor is not shown.
        self.st.drums_after_frame(&ctx);
        self.st.autosave_tick();
        for tab in std::mem::take(&mut self.st.closed_tabs) {
            match tab {
                Tab::Take => takes::close(&ctx),
                Tab::PlayIt => self.st.playit_close(&ctx),
                _ => {}
            }
        }
        self.st.export_window(&ctx);
        self.st.editor_window(&ctx);
        if self.st.playing || self.st.listening() {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.st.busy > 0 || !self.st.edits.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(dir) = self.st.want_project.take() {
            self.open_project(&ctx, dir);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // A project double-clicked in Finder (or dropped on the Dock icon) while SuperJam is open.
        if let Some(dir) = crate::open_docs::take().pop() {
            let ctx = ui.ctx().clone();
            self.open_project(&ctx, dir);
        }
        self.draw(ui);
    }

    fn on_exit(&mut self) {
        // Playing nobody kept is not thrown away when SuperJam closes: it is back on the tape next time.
        self.st.save_tape();
    }
}

/// Where a project keeps playing that was on the tape, not kept, when it closed.
fn tape_dir(project: &std::path::Path) -> PathBuf {
    project.join("tape")
}

/// The saved tapes of a project, newest first: (file, saved at in ms since 1970).
fn saved_tapes(project: &std::path::Path) -> Vec<(PathBuf, u128)> {
    let mut v: Vec<(PathBuf, u128)> = std::fs::read_dir(tape_dir(project))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let ms = p.file_stem()?.to_str()?.parse::<u128>().ok()?;
            (p.extension()? == "wav").then_some((p, ms))
        })
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

/// What is written when the tape is saved.
pub(crate) struct TapeSnap {
    x: Vec<f32>,
    /// Tape index of `x[0]`.
    from: u64,
    rate: u32,
    /// Where the playing brought back from last time ends on the tape, while its file is still there.
    restored_end: Option<u64>,
    /// When last time's file was saved (its name).
    old_ms: Option<u128>,
    dir: PathBuf,
}

pub(crate) enum TapeOut {
    /// Nothing worth keeping: an older saved file is not needed either.
    Nothing,
    /// Only last time's playing, untouched: its file stays as it is.
    KeepOld,
    Wrote(PathBuf),
    Failed,
}

/// Writes the unkept playing, long silences shortened, as `<ms>.wav` in the project's tape folder.
fn write_tape(snap: TapeSnap) -> TapeOut {
    let TapeSnap { x, from, rate, restored_end, old_ms, dir } = snap;
    let loud = |v: &f32| v.abs() >= 0.01;
    let (Some(a), Some(b)) = (x.iter().position(loud), x.iter().rposition(loud)) else { return TapeOut::Nothing };
    if b - a < rate as usize / 2 {
        return TapeOut::Nothing;
    }
    // What is left is all from last time: leave its file as it is.
    if restored_end.is_some_and(|e| from + (b as u64) <= e + rate as u64 / 2) {
        return TapeOut::KeepOld;
    }
    let first_at = from + a as u64;
    // Long silences between phrases are shortened to one second, so a long evening stays small.
    let pad = rate as usize / 2;
    let block = (rate / 100).max(1) as usize;
    let (a, b) = (a.saturating_sub(pad), (b + pad).min(x.len()));
    // Per 10 ms block: is there sound in it? Then: is there sound within half a second of it?
    let blocks: Vec<bool> = x[a..b].chunks(block).map(|c| c.iter().any(loud)).collect();
    let reach = pad / block + 1;
    let mut sum = vec![0usize; blocks.len() + 1];
    for (i, l) in blocks.iter().enumerate() {
        sum[i + 1] = sum[i] + *l as usize;
    }
    let mut out: Vec<f32> = Vec::with_capacity(b - a);
    let mut quiet = 0usize;
    for (i, c) in x[a..b].chunks(block).enumerate() {
        let near = sum[(i + reach + 1).min(blocks.len())] > sum[i.saturating_sub(reach)];
        if near {
            quiet = 0;
            out.extend_from_slice(c);
        } else {
            quiet += c.len();
            if quiet <= rate as usize {
                out.extend_from_slice(c);
            }
        }
    }
    if std::fs::create_dir_all(&dir).is_err() {
        return TapeOut::Failed;
    }
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    // When it starts in last time's playing, it keeps last time's date.
    let ms = match (restored_end, old_ms) {
        (Some(e), Some(m)) if first_at < e => m,
        _ => now_ms,
    };
    let spec = hound::WavSpec { channels: 1, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let path = dir.join(format!("{ms}.wav"));
    let tmp = dir.join(format!("{ms}.wav.tmp"));
    let ok = hound::WavWriter::create(&tmp, spec).ok().and_then(|mut w| {
        for v in &out {
            w.write_sample((v.clamp(-1.0, 1.0) * 32767.0) as i16).ok()?;
        }
        w.finalize().ok()
    });
    if ok.is_some() && std::fs::rename(&tmp, &path).is_ok() {
        TapeOut::Wrote(path)
    } else {
        let _ = std::fs::remove_file(&tmp);
        TapeOut::Failed
    }
}

/// Puts the newest saved tape of a project back on the tape: how long it is and when it was saved.
fn restore_tape(project: &std::path::Path, core: &mut Core, rate: u32) -> Option<(f64, u128, PathBuf)> {
    let all = saved_tapes(project);
    let (file, ms) = all.first().cloned()?;

    let mut r = hound::WavReader::open(&file).ok()?;
    if r.spec().sample_rate != rate || r.spec().channels != 1 {
        return None;
    }
    let x: Vec<f32> = match r.spec().sample_format {
        hound::SampleFormat::Int => r.samples::<i16>().flatten().map(|v| v as f32 / 32768.0).collect(),
        hound::SampleFormat::Float => r.samples::<f32>().flatten().collect(),
    };
    if x.is_empty() {
        return None;
    }
    let keep = (crate::engine::TAPE_SECONDS * rate as f64) as usize;
    let x = if x.len() > keep { &x[x.len() - keep..] } else { &x[..] };
    core.prefill_tape(x);
    // Each sitting saves what it brought back, so the older files are already inside this one.
    for (old, _) in all.iter().skip(1) {
        let _ = std::fs::remove_file(old);
    }
    Some((x.len() as f64 / rate as f64, ms, file))
}

struct Viewer<'a> {
    st: &'a mut St,
}

impl TabViewer for Viewer<'_> {
    type Tab = Tab;

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::new(("panel", tab.clone()))
    }

    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        match tab {
            Tab::Jam => "Jam",
            Tab::Song => "Song",
            Tab::Editor => return self.st.editor_title().into(),
            Tab::Loop => "Loop",
            Tab::Blocks => "Blocks",
            Tab::Mixer => "Mixer",
            Tab::Agents if self.st.view.as_ref().is_some_and(|v| v.song_draft.is_some()) => {
                return RichText::new("Agents").color(DRAFT).strong().into();
            }
            Tab::Agents => "Agents",
            Tab::Section(id) => {
                let name = self.st.view.as_ref().map(|v| song::section_label(v, id)).unwrap_or_else(|| id.clone());
                return format!("Part: {name}").into();
            }
            Tab::Take => return self.st.take_title().into(),
            Tab::PlayIt => return self.st.playit_title().into(),
        }
        .into()
    }

    // Every panel can be closed (the Panels menu brings it back) except the song itself.
    fn is_closeable(&self, tab: &Tab) -> bool {
        !matches!(tab, Tab::Song)
    }

    fn on_close(&mut self, tab: &mut Tab) -> egui_dock::widgets::tab_viewer::OnCloseResponse {
        self.st.closed_tabs.push(tab.clone());
        egui_dock::widgets::tab_viewer::OnCloseResponse::Close
    }

    // The timelines scroll and zoom themselves, with the trackpad.
    fn scroll_bars(&self, tab: &Tab) -> [bool; 2] {
        if matches!(tab, Tab::Song | Tab::Section(_)) { [false, false] } else { [true, true] }
    }

    // Panels stay in the window: a dragged tab moves, it does not tear off.
    fn allowed_in_windows(&self, _tab: &mut Tab) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Tab) {
        match tab {
            Tab::Jam => self.st.jam_panel(ui),
            Tab::Song => self.st.song_panel(ui),
            Tab::Editor => self.st.editor_panel(ui),
            Tab::Loop => self.st.loop_panel(ui),
            Tab::Blocks => self.st.blocks_panel(ui),
            Tab::Mixer => self.st.mixer_panel(ui),
            Tab::Agents => self.st.agents_panel(ui),
            Tab::Section(id) => {
                let id = id.clone();
                self.st.section_panel(ui, &id);
            }
            Tab::Take => self.st.take_panel(ui),
            Tab::PlayIt => self.st.playit_panel(ui),
        }
    }
}

fn key_slider(block: &str) -> String {
    format!("s:{block}")
}

fn key_option(block: &str, option: &str) -> String {
    format!("o:{block}:{option}")
}

fn key_gain(source: &str) -> String {
    format!("g:{source}")
}

impl St {
    fn call(&mut self, name: &str, args: serde_json::Value) {
        self.call_with(name, args, Pending::default());
    }

    /// Runs a tool for the person and, when it is done, says `say` in place
    /// of the tool's own answer (which is written for agents).
    pub(crate) fn call_say(&mut self, name: &str, args: serde_json::Value, say: impl Into<String>) {
        self.call_with(name, args, Pending { say: Some(say.into()), undo: None });
    }

    /// The same, for something that can be taken back with Undo. `then_loop`
    /// is the section to loop again after undoing.
    pub(crate) fn call_undo(&mut self, name: &str, args: serde_json::Value, say: impl Into<String>, then_loop: Option<String>) {
        let say = say.into();
        let label = self.undo_words(name, &args).unwrap_or_else(|| say.clone());
        self.call_with(name, args, Pending { say: Some(say), undo: Some((label, then_loop)) });
    }

    /// What Undo calls a change: "the bass change in Idea A", not the sentence that announced it
    /// ("Undone: Idea A: the bass now plays Half-time" reads as if it plays half-time now).
    fn undo_words(&self, name: &str, args: &serde_json::Value) -> Option<String> {
        if name == "set_key" && args.get("section").is_none() {
            return Some("moving the whole song to another key".into());
        }
        let sec = args.get("section").and_then(|v| v.as_str())?;
        let part = self.view.as_ref().map(|v| Self::section_title(v, sec)).unwrap_or_else(|| crate::builder::part_title(sec));
        let has = |k: &str| args.get(k).is_some();
        Some(match name {
            "set_bass" if has("notes") && !has("style") && !has("follow_kick") => format!("the bass notes in {part}"),
            "set_bass" => format!("the bass change in {part}"),
            "set_drums" => format!("the drum change in {part}"),
            "set_part" => {
                let lane = args.get("part").and_then(|v| v.as_str()).unwrap_or("part");
                if has("instrument") { format!("the {lane} sound in {part}") } else { format!("the {lane} change in {part}") }
            }
            "set_section" if has("chords") => format!("the chord change in {part}"),
            "set_section" if has("bars") => format!("the length change of {part}"),
            "set_section" if has("tempo") => format!("the tempo change of {part}"),
            "set_tempo" => format!("the tempo change of {part}"),
            "set_key" => format!("the key change of {part}"),
            "set_section" if has("rename") => format!("the new name of {part}"),
            "remove_from_song" if has("take") => format!("taking off that take in {part}"),
            "remove_from_song" if has("part") => format!("taking that part out of {part}"),
            _ => return None,
        })
    }

    pub(crate) fn call_with(&mut self, name: &str, args: serde_json::Value, pending: Pending) {
        if self.builder.jobs.send(Job::Call { name: name.to_string(), args, undo: pending.undo.clone() }).is_ok() {
            self.busy += 1;
            self.pending.push_back(pending);
        }
    }

    /// Brings back what Undo just took away.
    pub fn redo_now(&mut self) {
        self.edits.retain(|k, _| !k.starts_with("g:"));
        let Some(what) = self.redo.clone() else {
            self.say("There is nothing to redo.", false);
            return;
        };
        if self.builder.jobs.send(Job::Redo).is_ok() {
            self.busy += 1;
            self.redoing = Some(what.clone());
            self.say(format!("Bringing back: {what}…"), false);
        }
    }

    /// Tells the engine the loop range the view has (after the view changed).
    fn sync_range(&mut self) {
        // A click the background thread has not caught up with yet stays on screen and in the engine.
        if let Some(want) = self.sel_want.clone() {
            let caught_up = self.view.as_ref().map(|v| v.section == want).unwrap_or(true);
            if caught_up {
                self.sel_want = None;
            } else if let Some(v) = self.view.as_mut() {
                let rate = v.rate.max(1) as f64;
                let found = match (&want, &v.song) {
                    (Some(id), Some(song)) => song::copy_of(song, id, self.sel_copy).cloned(),
                    _ => None,
                };
                if want.is_none() || found.is_some() {
                    v.range = found.as_ref().map(|s| ((s.start_s * rate) as usize, (((s.start_s + s.dur_s) * rate) as usize).min(v.frames)));
                    v.section = want;
                    if let Some(s) = &found {
                        v.bpm = s.tempo;
                    }
                } else {
                    self.sel_want = None;
                }
            }
        }
        // The background thread loops a part's first time; a later copy chosen here wins.
        if self.sel_copy > 0 {
            let nth = self.sel_copy;
            if let Some(v) = self.view.as_mut() {
                let rate = v.rate.max(1) as f64;
                let frames = v.frames;
                let r = match (&v.section, &v.song) {
                    (Some(id), Some(song)) => song::copy_of(song, id, nth).map(|s| ((s.start_s * rate) as usize, (((s.start_s + s.dur_s) * rate) as usize).min(frames))),
                    _ => None,
                };
                if r.is_some() {
                    v.range = r;
                }
            }
        }
        let Some(v) = self.view.as_ref() else { return };
        let want = (v.range, v.whole);
        if want != self.view_range {
            self.view_range = want;
            let _ = self.remote.send(Msg::Range { range: v.range, stop_at_end: v.whole });
            if let Some((a, b)) = v.range {
                let at = self.playhead();
                if at < a || at >= b {
                    let _ = self.remote.send(Msg::Seek(a));
                }
            }
        }
    }

    /// Runs a tool for the person and says nothing when it is done (the window already shows it).
    pub(crate) fn call_quiet(&mut self, name: &str, args: serde_json::Value) {
        let _ = self.builder.jobs.send(Job::Call { name: name.to_string(), args, undo: None });
    }

    /// Takes back the last thing that can be taken back.
    pub fn undo_now(&mut self) {
        if self.jam.replace_take.is_some() {
            self.jam.replace_take = None;
            self.say("Not recording it again: the old take stays. Press Undo again to take back an earlier step.", false);
            return;
        }
        self.edits.retain(|k, _| !k.starts_with("g:"));
        let Some((what, then_loop)) = self.undo.take() else {
            self.say("Nothing to undo.", false);
            return;
        };
        // Right after something was refused, Undo would take back an older step the person may not mean.
        if self.refused.take().is_some_and(|t| t.elapsed().as_secs_f32() < 90.0) {
            self.undo = Some((what.clone(), then_loop));
            self.say(format!("Nothing to undo there: that was not put in, so nothing changed. Press Undo again to take back {}.", what.trim_end_matches('.')), false);
            return;
        }
        // A change from an earlier sitting: say what it is first, and do it on the second press.
        if what.contains("before you opened it") {
            let asked = self.undo_asked.is_some_and(|t| t.elapsed().as_secs_f32() < 15.0);
            if !asked {
                self.undo_asked = Some(std::time::Instant::now());
                self.undo = Some((what, then_loop));
                self.say("Undo now would take back the last change from before you opened this project. Press Undo again to do that.", false);
                return;
            }
        }
        self.undo_asked = None;
        if self.builder.jobs.send(Job::Undo { then_loop }).is_ok() {
            self.undid = Some(what.trim_end_matches('.').to_string());
            self.say(format!("Taking back: {what}…"), false);
            self.busy += 1;
            // The playhead stays where it is (a loop that changed is caught by `sync_range`).
        }
    }

    /// What a section of the song is called on screen.
    pub(crate) fn section_title(view: &View, id: &str) -> String {
        let _ = view;
        crate::builder::part_title(id)
    }

    /// What is still being done for the person, if anything.
    pub fn working(&self) -> Option<&'static str> {
        if self.jam.keeping {
            Some("Keeping…")
        } else if self.saving {
            Some("Saving the song…")
        } else if self.busy > 0 {
            Some("Working…")
        } else if self.builder.working.load(std::sync::atomic::Ordering::Relaxed) {
            Some("Getting the sound ready…")
        } else {
            None
        }
    }

    fn say(&mut self, text: impl Into<String>, bad: bool) {
        self.status = text.into();
        self.status_bad = bad;
        self.refused = bad.then(std::time::Instant::now);
    }

    /// Where the loop is, in frames.
    pub fn playhead(&self) -> usize {
        self.remote.shared.pos.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The output level the meter shows, left and right, 0 to 1.
    pub fn level(&self) -> [f32; 2] {
        self.meter
    }

    /// True while a human action is still being carried out.
    pub fn busy(&self) -> bool {
        self.busy > 0 || self.builder.working.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Writes the playing on the tape since the last keep to the project's `tape/` folder (newest three kept),
    /// when there is any sound in it.
    pub(crate) fn save_tape(&mut self) {
        // Playing brought back from last time and not touched since keeps its file (and its date).
        if self.save_tape_inner() {
            if let Some(old) = self.restored.take() {
                let _ = std::fs::remove_file(old);
            }
        }
    }

    /// Lets go of the playing brought back from last time: it is not saved again and will not come back.
    pub(crate) fn let_go_of_restored(&mut self) {
        if let Some(old) = self.restored.take() {
            let _ = std::fs::remove_file(old);
        }
        self.jam.forget_before = self.jam.restored_end.take();
        self.say("Let go: that playing will not come back next time (it stays on the tape until you close the project).", false);
    }

    /// The unkept playing on the tape, ready to be written (what was kept already silenced). None: nothing.
    fn tape_snapshot(&self) -> Option<TapeSnap> {
        let tape = &self.remote.tape;
        let rate = self.remote.rate;
        let (lo, hi) = tape.available();
        let from = lo.max(self.jam.forget_before.unwrap_or(0));
        if hi <= from + rate as u64 {
            return None;
        }
        let mut x = tape.read(from, hi)?;
        // Everything on the tape that was not kept: what he kept is silenced here, the rest stays.
        // (A little before and the ring after go with it, so no scrap of a kept phrase comes back.)
        let (before, after) = (rate as u64 / 5, rate as u64 * 4 / 5);
        for (a, b, _) in &self.jam.kept {
            let (a, b) = (a.saturating_sub(before), b + after);
            let (a, b) = (a.max(from) - from, b.min(hi).max(from) - from);
            let n = x.len();
            for v in &mut x[(a as usize).min(n)..(b as usize).min(n)] {
                *v = 0.0;
            }
        }
        let restored_end = self.jam.restored_end.filter(|_| self.restored.is_some());
        let old_ms = self.restored.as_ref().and_then(|f| f.file_stem()?.to_str()?.parse::<u128>().ok());
        Some(TapeSnap { x, from, rate, restored_end, old_ms, dir: tape_dir(&self.project) })
    }

    /// True when the old saved playing (if any) is replaced or no longer needed.
    fn save_tape_inner(&mut self) -> bool {
        let Some(snap) = self.tape_snapshot() else {
            if let Some(old) = self.autosaved.take() {
                let _ = std::fs::remove_file(old);
            }
            return true;
        };
        match write_tape(snap) {
            TapeOut::Nothing => {
                if let Some(old) = self.autosaved.take() {
                    let _ = std::fs::remove_file(old);
                }
                true
            }
            TapeOut::KeepOld | TapeOut::Failed => false,
            TapeOut::Wrote(path) => {
                // The restored file may have the same name (same date): it was just replaced, not removed.
                if self.restored.as_ref() == Some(&path) {
                    self.restored = None;
                }
                // This sitting's minute-by-minute copy is replaced by this one.
                if let Some(old) = self.autosaved.take().filter(|p| *p != path) {
                    let _ = std::fs::remove_file(old);
                }
                for (old, _) in saved_tapes(&self.project).into_iter().skip(3) {
                    let _ = std::fs::remove_file(old);
                }
                true
            }
        }
    }

    /// Soon after each phrase, and every minute during long playing: the unkept playing is saved, so a
    /// crash or a power cut does not lose it. Written on its own thread; the window does not wait for it.
    pub(crate) fn autosave_tick(&mut self) {
        if let Some(rx) = &self.autosave_rx {
            match rx.try_recv() {
                Ok(TapeOut::Wrote(path)) => {
                    if let Some(old) = self.autosaved.replace(path.clone()).filter(|p| *p != path) {
                        let _ = std::fs::remove_file(old);
                    }
                    self.autosave_rx = None;
                }
                Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.autosave_rx = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
            }
        }
        let rate = self.remote.rate as u64;
        let hi = self.remote.tape.available().1;
        // Where on the tape he last made a sound.
        if self.listening() && self.input_level() > 0.02 {
            self.autosave_loud = hi;
        }
        // Nothing played since the last save: nothing to do.
        if self.autosave_loud <= self.autosave_hi {
            return;
        }
        // Saved soon after each phrase (when he stops for a moment), and every minute while he keeps playing.
        let every = std::env::var("SJ_AUTOSAVE_S").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(60.0);
        let paused = hi >= self.autosave_loud + rate * 3 / 2 && hi >= self.autosave_hi + 3 * rate;
        let long = self.autosave_at.is_none_or(|t| t.elapsed().as_secs_f32() >= every);
        if !(paused || long) {
            return;
        }
        self.autosave_at = Some(std::time::Instant::now());
        self.autosave_hi = hi;
        let Some(snap) = self.tape_snapshot() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        self.autosave_rx = Some(rx);
        let _ = std::thread::Builder::new().name("superjam-tape-save".into()).spawn(move || {
            let _ = tx.send(write_tape(snap));
        });
    }

    pub fn toggle_play(&mut self) {
        if self.preparing() {
            // Not ready yet: play as soon as it is (pressing again cancels).
            self.play_when_ready = !self.play_when_ready;
            self.say(if self.play_when_ready { "Getting the sounds ready. It plays as soon as they are." } else { "It will not start by itself." }, false);
            return;
        }
        self.playing = !self.playing;
        let _ = self.remote.send(Msg::Play(self.playing));
        if self.playing && self.status.contains("Press Space to hear it") {
            let what = match self.view.as_ref().and_then(|v| v.section.clone()) {
                Some(id) => format!("Playing {} with the band.", self.part_name(&id)),
                None => "Playing.".to_string(),
            };
            self.say(what, false);
        }
    }

    /// The song is on screen but its sound is not ready yet.
    pub fn preparing(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.preparing)
    }

    fn tick(&mut self, ctx: &egui::Context, step: Option<f32>) {
        self.remote.empty_trash();
        while let Ok(e) = self.builder.events.try_recv() {
            match e {
                Event::Built { view, mix } => {
                    self.problem = None;
                    self.waiting = Some(mix);
                    self.view = Some(view);
                    self.send_waiting();
                    self.sync_range();
                    if std::mem::take(&mut self.play_when_ready) && !self.playing {
                        self.playing = true;
                        let _ = self.remote.send(Msg::Play(true));
                        // Replace "it plays as soon as the sounds are ready" now that it does.
                        if self.status.contains("as soon as") {
                            self.say("Playing.", false);
                        }
                    }
                    if std::mem::take(&mut self.rewind) {
                        let _ = self.remote.send(Msg::Seek(self.view_range.0.map(|r| r.0).unwrap_or(0)));
                    }
                    self.push_all();
                }
                Event::Updated { view } => {
                    self.view = Some(view);
                    self.sync_range();
                    self.push_all();
                }
                Event::CanRedo(what) => {
                    self.redo = what;
                }
                Event::CanUndo(what) => {
                    self.undo = what.map(|w| (w, None));
                }
                Event::Kept { section, from, to } => {
                    let fresh = !self.jam.kept.iter().any(|k| k.2 == section);
                    self.jam.reveal = Some(section.clone());
                    self.kept_mark = from != u64::MAX;
                    if from != u64::MAX {
                        self.jam.kept.push((from, to, section));
                    }
                    // Nothing starts or stops by itself: what plays is the person's choice.
                    let _ = fresh;
                }
                Event::Called { name, text, is_error } => {
                    self.busy = self.busy.saturating_sub(1);
                    let mut back_to_guitar = false;
                    if name == "keep" {
                        self.jam.keeping = false;
                        if !is_error {
                            self.save_tape();
                        }
                        self.jam.last_lead_auto = !is_error && text.contains("as a lead:");
                        self.jam.last_replaced = !is_error && text.starts_with("Recorded your");
                        // A lead, a voice or a bass is the exception: the next thing kept is guitar
                        // again unless the person says otherwise.
                        if !is_error && self.jam.lane != 0 && !playit::is_open(ctx) {
                            self.jam.lane = 0;
                            back_to_guitar = true;
                        }
                    }
                    if name == "export" {
                        self.saving = false;
                    }
                    let own = matches!(name.as_str(), "keep" | "undo" | "redo" | "put_part" | "export" | "balance" | "everywhere" | "energy" | "before");
                    let pending = if own { Pending::default() } else { self.pending.pop_front().unwrap_or_default() };
                    if !is_error {
                        // What Undo and Redo would do next is told by the background thread
                        // (CanUndo / CanRedo), which keeps the steps.
                    }
                    // Slider and level writes are routine; only say so when they fail.
                    let routine = matches!(name.as_str(), "set_slider" | "set_option" | "set_mix") && pending.say.is_none();
                    if is_error || !routine {
                        let first = text.lines().find(|l| !l.starts_with("Since your last call") && !l.trim().is_empty()).unwrap_or("").to_string();
                        // Tool answers are written for agents; say these two the way a person would.
                        let first = match (name.as_str(), is_error, self.redoing.take()) {
                            ("redo", false, Some(w)) => format!("Redone: {}.", w.split(" (back to ").next().unwrap_or(&w)),
                            _ => first,
                        };
                        let first = match (name.as_str(), is_error) {
                            ("accept_song", false) => "Kept the song changes.".to_string(),
                            ("reject_song", false) => "Song changes undone. The song is as it was before.".to_string(),
                            ("undo", false) => match self.status.strip_prefix("Taking back: ") {
                                Some(w) => {
                                    let w = w.trim_end_matches('…').trim_end_matches('.').to_string();
                                    // A keep that was taken back: its stretch of the tape can be kept again.
                                    let mut more = String::new();
                                    if w.ends_with("you just kept") && std::mem::take(&mut self.jam.last_replaced) {
                                        // A take recorded again, taken back: the old one is back; nothing to flip.
                                        if self.kept_mark {
                                            self.jam.again_for = self.jam.kept.pop().map(|(a, b, _)| (a, b));
                                            self.kept_mark = false;
                                        }
                                        self.jam.last_keep = None;
                                        more = " The old take is back.".to_string();
                                    } else if w.starts_with("the new idea ") || w.ends_with("you just kept") {
                                        if self.kept_mark {
                                            self.jam.again_for = self.jam.kept.pop().map(|(a, b, _)| (a, b));
                                            self.kept_mark = false;
                                        }
                                        // "Keep as" goes back to what it was, and K now keeps it the other way:
                                        // on top if it had become a new idea, a new idea if it had gone on top.
                                        if let Some((lane, other)) = self.jam.last_keep.take() {
                                            if self.jam.lane != lane && lane < jam::LANES.len() {
                                                self.jam.lane = lane;
                                                more = format!(" \"Keep as\" is on {} again.", jam::LANES[lane].1);
                                            }
                                            if std::mem::take(&mut self.jam.last_lead_auto) {
                                                self.jam.again_new = true;
                                                more.push_str(" K now keeps it as a new idea.");
                                            } else {
                                                self.jam.again_other = !other;
                                                // The undone keep went on top when it was not "the new idea".
                                                if w.starts_with("the new idea ") {
                                                    // Only when an idea was looping can K put it on top; otherwise K makes the new idea again.
                                                    match self.jam.keep_over.clone() {
                                                        Some(over) => more.push_str(&format!(" K now keeps that phrase on top of {}.", self.part_name(&over))),
                                                        None => self.jam.again_other = false,
                                                    }
                                                } else {
                                                    more.push_str(" K now keeps that phrase as a new idea.");
                                                }
                                            }
                                        }
                                    }
                                    match w.strip_prefix("Discarded ").or_else(|| w.strip_prefix("discarded ")) {
                                        Some(rest) => {
                                            let mut c = rest.chars();
                                            let rest = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
                                            format!("{} is back.{more}", rest.trim_end_matches('.'))
                                        }
                                        None => format!("Undone: {}.{more}", w.trim_end_matches('.')),
                                    }
                                }
                                None => first,
                            },
                            ("create_block", true) if first.contains("did not pass the checks") => "That block does not suit this sound as it is here, so nothing was added. Try another one, or ask your agent to make one for it.".to_string(),
                            _ => first,
                        };
                        let first = match (pending.say, is_error) {
                            (Some(s), false) => s,
                            _ => first,
                        };
                        let first = if back_to_guitar { format!("{first} \"Keep as\" is back on Guitar.") } else { first };
                        // The first idea is what Play plays now; say so while nothing sounds.
                        let first = if name == "keep" && !is_error && !self.playing && first.starts_with("New idea ") && !first.contains("Press Loop") {
                            format!("{first} Press Space to hear it with the band.")
                        } else {
                            first
                        };
                        // Either way can be swapped straight after: Undo, then K goes the other way.
                        // Only after K's own pick; a choice the person made is not questioned.
                        let auto = name == "keep" && !is_error && !self.jam.keep_explicit;
                        let first = if auto && (first.starts_with("Added on top of") || first.starts_with("Kept your") || first.starts_with("Your melody went on top")) {
                            format!("{first} Meant a new idea? Undo, then K.")
                        } else if let (true, true, Some(over)) = (auto, first.starts_with("New idea") && !first.contains("your own tempo"), self.jam.keep_over.clone()) {
                            let title = self.view.as_ref().map(|v| Self::section_title(v, &over)).unwrap_or_else(|| over.clone());
                            format!("{first} Meant it on top of {title}? Undo, then K.")
                        } else {
                            first
                        };
                        self.say(first, is_error);
                    }
                }
                Event::Activity(lines) => {
                    // A failed try by an agent is said in the status line, not only listed.
                    let key = egui::Id::new("agent-fail-seen");
                    let newest = lines.iter().filter(|l| l.bad).map(|l| l.t_ms).max().unwrap_or(0);
                    let seen: Option<u128> = ctx.data(|d| d.get_temp(key));
                    if let (Some(seen), Some(l)) = (seen, lines.iter().find(|l| l.bad && l.t_ms == newest)) {
                        if newest > seen {
                            let what = l.text.trim_end_matches('.').trim_end_matches(" (failed)");
                            // "changed a track, but it did not work: <the tool's reason>"
                            let split = what.split_once(", but it did not work: ");
                            if let Some((did, why)) = split {
                                let tried = tried_words(did).unwrap_or_else(|| did.to_string());
                                self.say(format!("Your agent tried to {tried}, but {why}. Nothing was changed by it; it can try again if you ask."), true);
                            } else if what.starts_with("tried ") {
                                self.say(format!("Your agent {what}. It can try again if you ask."), true);
                            } else {
                                // The log line is worded as done ("changed the bass"); it was not, so say what was tried.
                                let said = match tried_words(what) {
                                    Some(t) => format!("Your agent tried to {t}, and that did not work. Nothing was changed by it; it can try again if you ask."),
                                    None => format!("Something your agent tried did not work ({what}). Nothing was changed by it; it can try again if you ask."),
                                };
                                self.say(said, true);
                            }
                        }
                    }
                    ctx.data_mut(|d| d.insert_temp(key, newest.max(seen.unwrap_or(0))));
                    // So is a sound it made: a draft is waiting.
                    let key = egui::Id::new("agent-made-seen");
                    let made = |l: &&crate::builder::LogLine| !l.bad && l.text.starts_with("made \"");
                    let newest = lines.iter().filter(made).map(|l| l.t_ms).max().unwrap_or(0);
                    let seen: Option<u128> = ctx.data(|d| d.get_temp(key));
                    if let (Some(seen), Some(l)) = (seen, lines.iter().filter(made).find(|l| l.t_ms == newest)) {
                        if newest > seen {
                            self.say(format!("Your agent {}. It is a draft in Blocks: try the slider, then Keep or Discard.", l.text.trim_end_matches('.')), false);
                        }
                    }
                    ctx.data_mut(|d| d.insert_temp(key, newest.max(seen.unwrap_or(0))));
                    self.activity = lines;
                }
                Event::Transport(r) => self.transport(r),
                Event::Problem(text) => {
                    self.problem = Some(text);
                }
            }
        }
        self.send_waiting();
        // The song played to its end and stopped by itself.
        let ends = self.remote.shared.ends.load(std::sync::atomic::Ordering::Relaxed);
        if ends != self.ends_seen {
            self.ends_seen = ends;
            if self.playing {
                self.playing = false;
                let _ = self.remote.send(Msg::Seek(0));
            }
        }
        // Forget edits once the session has had time to catch up.
        self.edits.retain(|_, e| e.at.elapsed() < Duration::from_millis(1500));
        // With no sound card, the window moves time forward itself.
        let dt = step.unwrap_or_else(|| self.last.elapsed().as_secs_f32().min(0.1));
        self.last = Instant::now();
        if let Some(core) = self.manual.as_mut() {
            // In small steps, as a sound card would ask, with the stand-in
            // player's sound arriving just ahead of each one.
            let mut left = ((dt * self.remote.rate as f32) as usize).min(self.scratch.len() / 2);
            while left > 0 {
                let n = left.min(128);
                if let Some(sim) = self.sim.as_mut() {
                    if let Some(tx) = sim.tx.as_mut() {
                        for _ in 0..n {
                            let x = sim.audio.get(sim.pos).copied().unwrap_or(0.0);
                            sim.pos += 1;
                            let _ = tx.push(x);
                        }
                    }
                }
                core.fill(&mut self.scratch[..n * 2], 2);
                left -= n;
            }
        }
        self.jam_tick();
        let peak = self.remote.shared.take_peak();
        for i in 0..2 {
            self.meter[i] = peak[i].max(self.meter[i] * 0.86);
        }
        let l = f32::from_bits(self.remote.shared.callback_load.swap(0, std::sync::atomic::Ordering::Relaxed));
        self.load = l.max(self.load * 0.97);
        self.pulse();
        let _ = ctx;
    }

    fn send_waiting(&mut self) {
        if let Some(mix) = self.waiting.take() {
            if let Err(Msg::Swap(m)) = self.remote.send(Msg::Swap(mix)) {
                self.waiting = Some(m);
            }
        }
    }

    fn slider_value(&self, b: &BlockView) -> f32 {
        self.edits.get(&key_slider(&b.id)).map(|e| e.value).unwrap_or(b.slider)
    }

    /// What the engine should play for this block right now.
    fn heard(&self, b: &BlockView) -> f32 {
        if self.dry || self.bypassed.contains(&b.id) { 0.0 } else { self.slider_value(b) }
    }

    /// Sends every slider, option and level to the engine.
    fn push_all(&mut self) {
        let Some(view) = self.view.clone() else { return };
        for (c, b, block) in view.blocks() {
            let _ = self.remote.send(Msg::Slider { chain: c as u8, block: b as u8, value: self.heard(block) });
            for (o, opt) in block.options.iter().enumerate() {
                let v = self.edits.get(&key_option(&block.id, &opt.spec.id)).map(|e| e.value).unwrap_or(opt.value);
                let _ = self.remote.send(Msg::Opt { chain: c as u8, block: b as u8, option: o as u8, value: v });
            }
        }
        self.push_levels();
    }

    /// Runs a change to levels, mutes or solo so that Undo takes all of it back as one step.
    pub(crate) fn mix_change(&mut self, label: String, f: impl FnOnce(&mut Self)) {
        if self.mix_depth == 0 {
            let _ = self.builder.jobs.send(Job::MixMark);
        }
        self.mix_depth += 1;
        f(self);
        self.mix_depth -= 1;
        if self.mix_depth == 0 {
            let _ = self.builder.jobs.send(Job::MixRecord { label });
        }
    }

    fn push_levels(&mut self) {
        let Some(mut view) = self.view.clone() else { return };
        for (i, s) in SOURCES.iter().enumerate() {
            if let Some(e) = self.edits.get(&key_gain(s)) {
                view.gains_db[i] = e.value;
            }
        }
        let (gain, audible) = view.levels();
        let group = |i: usize, name: &str| pedal::db_to_lin(self.edits.get(&key_gain(name)).map(|e| e.value).unwrap_or(view.group_db[i]));
        let (drums, master) = (group(0, "drums"), group(1, "master"));
        let _ = self.remote.send(Msg::Levels { gain, audible, drums, master });
    }

    /// A strip under the toolbar while an agent's song changes wait for a decision.
    /// Shown while "Record it again" waits for the new take: what K will do, and a way out.
    fn record_again_bar(&mut self, ui: &mut Ui) {
        let Some((sec, _)) = self.jam.replace_take.clone() else { return };
        let lane = jam::LANES[self.jam.lane.min(jam::LANES.len() - 1)].0;
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(" RECORDING AGAIN ").strong().color(Color32::from_gray(20)).background_color(BRAND));
            ui.label(format!("Play your {lane} for {} and press K: it replaces the old take.", self.keep_name(&sec)));
            if ui.button("Cancel  (Esc)").on_hover_text("Stop waiting for a new take. The old one stays.").clicked() {
                self.cancel_record_again();
            }
        });
        ui.add_space(2.0);
    }

    pub(crate) fn cancel_record_again(&mut self) {
        if self.jam.replace_take.take().is_some() {
            self.say("Not recording it again: the old take stays.", false);
        }
    }

    /// The song draft, pinned at the top of the Agents panel: what the agent changed, Hear it
    /// with and without the changes, Keep or Undo them, and the list to keep some of them.
    fn draft_card(&mut self, ui: &mut Ui) {
        let Some(d) = self.view.as_ref().and_then(|v| v.song_draft.clone()) else { return };
        let who = if d.by == "agent" || d.by.is_empty() { "Your agent".to_string() } else { d.by.clone() };
        let frame = egui::Frame::new()
            .fill(DRAFT.gamma_multiply(0.12))
            .stroke(Stroke::new(1.0, DRAFT.gamma_multiply(0.6)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                widgets::tag(ui, "SONG DRAFT", DRAFT);
                let what = match d.changes.len() {
                    0 => "changed the song".to_string(),
                    1 => "made 1 change".to_string(),
                    n => format!("made {n} changes"),
                };
                ui.label(RichText::new(format!("{who} {what}")).strong());
            });
            let shown: Vec<String> = d.changes.iter().take(6).map(|s| crate::ui::song::cap_first(s)).collect();
            if !shown.is_empty() {
                let more = d.changes.len().saturating_sub(shown.len());
                let mut text = shown.join(" · ");
                if more > 0 {
                    text = format!("{text} · and {more} more");
                }
                ui.add(egui::Label::new(RichText::new(text).small().weak()).wrap()).on_hover_text(d.changes.join("\n"));
            }
            ui.add_space(2.0);
            let before = self.view.as_ref().is_some_and(|v| v.hearing_before);
            // From two bars before the first part that changed, so the comparison comes at once.
            let from = self
                .view
                .as_ref()
                .and_then(|v| {
                    let song = v.song.as_ref()?;
                    let sec = song.sections.iter().find(|s| d.sections.contains(&s.id))?;
                    let prev = song.sections.iter().take_while(|s| s.start_s < sec.start_s).last();
                    let back = prev.map(|b| (b.dur_s / b.bars.max(1) as f64 * 2.0).min(sec.start_s - b.start_s)).unwrap_or(0.0);
                    Some(((sec.start_s - back).max(0.0) * v.rate as f64) as usize)
                })
                .unwrap_or(0);
            let hear = |st: &mut Self, want_before: bool| {
                st.select(None);
                if want_before != before && st.builder.jobs.send(crate::builder::Job::HearBefore(want_before)).is_ok() {
                    st.busy += 1;
                }
                let _ = st.remote.send(Msg::Seek(from));
                if !st.playing {
                    st.toggle_play();
                }
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Hear it:").weak());
                if ui.selectable_label(!before, "With the changes").on_hover_text("Plays the changed song from just before the first change, so you can judge it.").clicked() {
                    hear(self, false);
                }
                if ui.selectable_label(before, "Before").on_hover_text("Plays the song as it was before your agent's changes, from just before the first change, to compare.").clicked() {
                    hear(self, true);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let keep = egui::Button::new(RichText::new("Keep song changes").strong().color(Color32::from_gray(20))).fill(DRAFT);
                if ui.add(keep).on_hover_text("The changed song is what plays now. This says you are happy with it.").clicked() {
                    self.call("accept_song", json!({}));
                }
                if d.can_go_back && ui.button("Undo song changes").on_hover_text("Puts the song back to how it was before these changes. Nothing is lost: your agent can bring them back.").clicked() {
                    self.call_with("reject_song", json!({}), Pending { say: None, undo: Some(("the \"Undo song changes\" (your agent's changes are back)".to_string(), None)) });
                }
                self.review_button(ui);
            });
            // Chords changed under something he played: say what he can do about it, right here.
            let red = |sec: &str| {
                self.view.as_ref().is_some_and(|v| v.song.as_ref().is_some_and(|s| song::take_clashes(v, s).iter().any(|c| c.id == sec)))
            };
            if let Some((sec, take, lane)) = d.clash.clone().filter(|c| !red(&c.0)) {
                let title = crate::builder::part_title(&sec);
                let word = if lane == "voice" { "singing".to_string() } else { lane.clone() };
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new(format!("Your {word} in {title} was played over the old chords.")).color(DRAFT)).wrap());
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!self.busy(), egui::Button::new(format!("Play your {word} again")).small())
                        .on_hover_text("Loops that part with the new chords so you can play it again. Press K when you have it: the new take replaces the old one (Undo brings the old one back).")
                        .clicked()
                    {
                        self.record_again(&sec, &take, &lane);
                    }
                    ui.label(RichText::new("or Undo to keep the old chords.").weak().small());
                });
            }
            self.review_list(ui);
        });
        ui.add_space(6.0);
    }

    /// The project's name; behind it, making a new project and opening another.
    /// Which devices the sound goes out of and comes in on.
    /// The delay from hearing the loop to having the playing on the tape: measured from the sound card
    /// when it reports it, else the usual guess.
    pub(crate) fn round_trip(&self) -> f64 {
        self.measured_round_trip().unwrap_or(crate::builder::ROUND_TRIP_S)
    }

    fn measured_round_trip(&self) -> Option<f64> {
        let input = self.input.as_ref()?;
        engine::round_trip_s(self.remote.shared.out_latency_us.load(std::sync::atomic::Ordering::Relaxed), input.latency_us.load(std::sync::atomic::Ordering::Relaxed), self.remote.rate)
    }

    fn sound_menu(&mut self, ui: &mut Ui) {
        let delay_note = self.measured_round_trip().map(|rt| {
            format!("What you play reaches SuperJam {:.0} ms after you hear the beat (as the sound card reports it). Kept takes are moved back by that much, so they sit where you played them.", rt * 1000.0)
        });
        let stay = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        let r = egui::containers::menu::MenuButton::new(RichText::new("Sound  v")).config(stay).ui(ui, |ui| {
            ui.set_min_width(300.0);
            // The list is read when the menu opens and every two seconds while it stays open.
            if self.devices.as_ref().map(|(t, _)| t.elapsed() > Duration::from_secs(2)).unwrap_or(true) {
                self.devices = Some((Instant::now(), engine::devices()));
            }
            let d = self.devices.as_ref().map(|(_, d)| d.clone()).unwrap_or_default();
            let mut s = self.settings.clone();
            ui.label(RichText::new("You hear SuperJam on").weak());
            let mac = |name: &Option<String>| match name {
                Some(n) => format!("The Mac's choice ({n})"),
                None => "The Mac's choice".to_string(),
            };
            if ui.radio(s.output.is_none(), mac(&d.default_output)).clicked() {
                s.output = None;
            }
            for name in &d.outputs {
                if ui.radio(s.output.as_deref() == Some(name.as_str()), name).clicked() {
                    s.output = Some(name.clone());
                }
            }
            ui.separator();
            ui.label(RichText::new("Your guitar or microphone comes in on").weak());
            if ui.radio(s.input.is_none(), mac(&d.default_input)).clicked() {
                s.input = None;
                s.input_channel = 0;
            }
            for (name, _) in &d.inputs {
                if ui.radio(s.input.as_deref() == Some(name.as_str()), name).clicked() {
                    s.input = Some(name.clone());
                    s.input_channel = 0;
                }
            }
            let using = s.input.clone().or(d.default_input.clone());
            let channels = d.inputs.iter().find(|(n, _)| Some(n) == using.as_ref()).map(|(_, c)| *c).unwrap_or(1);
            if channels > 1 {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Plugged into").weak());
                    for c in 0..channels.min(8) {
                        if ui.selectable_label(s.input_channel == c, format!("input {}", c + 1)).clicked() {
                            s.input_channel = c;
                        }
                    }
                });
            }
            if let Some(note) = &delay_note {
                ui.label(RichText::new(note).weak().small());
            }
            ui.separator();
            let out_name = s.output.clone().or(d.default_output.clone()).unwrap_or_default();
            let howl = crate::settings::would_howl(&using.clone().unwrap_or_default(), &out_name);
            let mut hear = s.hear_myself.unwrap_or(!howl);
            if ui.checkbox(&mut hear, "Hear myself").on_hover_text("While Listen is on, your instrument plays back to you through its blocks. What you play is remembered either way.").changed() {
                s.hear_myself = Some(hear);
            }
            ui.label(RichText::new("Plays your guitar or voice back to you through SuperJam while Listen is on.").weak().small());
            if howl {
                ui.label(RichText::new("These speakers sit next to that microphone. Hearing yourself through them howls: plug in headphones or an audio interface first.").small().color(DRAFT));
            }
            ui.label(RichText::new("No sound? Pick another output above, or check the Mac's own sound settings.").weak().small());
            if s != self.settings {
                let new_output = s.output != self.settings.output;
                let new_input = s.input != self.settings.input || s.input_channel != self.settings.input_channel;
                let new_hear = s.hear_myself != self.settings.hear_myself;
                self.settings = s;
                crate::settings::save(&self.settings);
                if new_output {
                    // The output owns the engine: start the sound again on the new device.
                    self.want_project = Some(self.project.clone());
                } else if new_input && self.input.is_some() {
                    self.set_live(false);
                    self.set_live(true);
                } else if new_hear && self.input.is_some() {
                    let _ = self.remote.send(Msg::Hear(hear));
                    self.say(if hear { "You now hear yourself." } else { "You no longer hear yourself. What you play is still remembered." }, false);
                }
            }
        });
        r.0.on_hover_text("Choose the speakers or headphones, and where your guitar or microphone is plugged in.");
    }

    /// The File menu: projects, export, the start page.
    fn file_menu(&mut self, ui: &mut Ui) {
        let name = sj::session::project_name(&self.project);
        // Stays open while typing a name; closes on a choice or a click elsewhere.
        let stay = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        egui::containers::menu::MenuButton::new("File").config(stay).ui(ui, |ui| {
            ui.set_min_width(250.0);
            ui.label(RichText::new(format!("Project: {name}")).strong());
            ui.label(RichText::new("Everything you keep is saved as you go.").weak().small());
            ui.separator();
            ui.label(RichText::new("New project").weak());
            ui.horizontal(|ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("its name").desired_width(160.0));
                let go = ui.button("Create").clicked() || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if go {
                    match sj::session::new_project(&self.new_name) {
                        Ok(dir) => {
                            self.want_project = Some(dir);
                            self.new_name.clear();
                        }
                        Err(e) => self.say(format!("Could not make the project: {e:#}"), true),
                    }
                    ui.close();
                }
            });
            let others: Vec<_> = sj::session::projects().into_iter().filter(|p| p.dir != self.project).collect();
            if !others.is_empty() {
                ui.menu_button("Open recent", |ui| {
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for p in others.iter().take(20) {
                            let when = p.changed.duration_since(std::time::UNIX_EPOCH).map(|d| widgets::ago(d.as_millis())).unwrap_or_default();
                            if ui.button(format!("{}   ({when})", p.name)).clicked() {
                                self.want_project = Some(p.dir.clone());
                                ui.close();
                            }
                        }
                    });
                });
            }
            if ui.button("Start page").clicked() {
                self.want_home = true;
                ui.close();
            }
            ui.separator();
            let has_song = self.view.as_ref().is_some_and(|v| v.whole);
            if ui.add_enabled(has_song, egui::Button::new("Export the song")).on_hover_text("Saves the song as a WAV file in the project's exports folder.").clicked() {
                self.export_song();
                ui.close();
            }
            // Songs made of tracks can also be saved one file per track, to mix elsewhere.
            let has_tracks = has_song && self.view.as_ref().is_some_and(|v| v.tracks.is_some());
            if has_tracks
                && ui.add_enabled(!self.busy(), egui::Button::new("Export every track")).on_hover_text("Saves the song and each track as its own WAV file, in the project's renders folder.").clicked()
            {
                let name = format!("{} tracks", sj::session::project_name(&self.project));
                self.call_with("render_song", json!({ "stems": true, "name": name }), Pending { say: Some("Saved every track as its own file (File > Show in Finder, then the renders folder).".into()), undo: None });
                ui.close();
            }
            if ui.button("Show in Finder").on_hover_text(self.project.display().to_string()).clicked() {
                // The project is a package to Finder: show it in its folder rather than open it.
                let _ = std::process::Command::new("open").arg("-R").arg(&self.project).spawn();
                ui.close();
            }
        });
    }

    /// The top bar. Nothing in it may overlap at any width: the right end (draft, warnings, the
    /// output level) is drawn first, the rest gets the room left and gives things up in order of
    /// importance as the window narrows (`bar_fit` picks how far).
    fn toolbar(&mut self, ui: &mut Ui) {
        ui.add_space(3.0);
        let h = ui.spacing().interact_size.y.max(22.0);
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), egui::Sense::hover());
        let lv = self.bar_fit.begin(row.width());
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        self.toolbar_right(&mut right, lv);
        let rw = right.min_rect().width();
        let gap = 10.0;
        let left_rect = egui::Rect::from_min_max(row.min, egui::pos2((row.max.x - rw - gap).max(row.min.x), row.max.y));
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(left_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        left.set_clip_rect(left_rect.intersect(ui.clip_rect()));
        self.toolbar_left(&mut left, lv);
        let need = left.min_rect().width() + rw + gap;
        self.bar_fit.end(ui.ctx(), need, row.width());
        ui.add_space(3.0);
    }

    /// The right end of the top bar, right to left: the output level, warnings, a waiting draft.
    fn toolbar_right(&mut self, ui: &mut Ui, lv: u8) {
        match lv {
            0 => widgets::meter(ui, self.meter, 110.0),
            1..=3 => widgets::meter(ui, self.meter, 46.0),
            _ => widgets::level_dot(ui, self.meter),
        }
        .on_hover_text("Output level");
        let dropouts = self.remote.shared.xruns.load(std::sync::atomic::Ordering::Relaxed);
        if dropouts > 0 {
            let text = format!("{dropouts} dropout{}", if dropouts == 1 { "" } else { "s" });
            let tip = "Times the sound card ran dry: a click or a gap was heard. If this keeps counting, close other heavy programs or remove a block.";
            if lv == 0 {
                ui.label(RichText::new(text).color(BAD).small()).on_hover_text(tip);
            } else {
                widgets::warn_dot(ui, &format!("{text}. {tip}"));
            }
        }
        if self.load > 0.7 && self.output.is_some() {
            let tip = format!("The sound engine is using {:.0}% of the time it has. Remove a block or close other heavy programs.", (self.load * 100.0).min(999.0));
            if lv == 0 {
                ui.label(RichText::new("The computer is struggling").color(BAD).small()).on_hover_text(tip);
            } else {
                widgets::warn_dot(ui, &format!("The computer is struggling. {tip}"));
            }
        }
        // The draft itself is in the Agents panel; here only a sign that one waits.
        if let Some(d) = self.view.as_ref().and_then(|v| v.song_draft.as_ref()) {
            let n = d.changes.len();
            let text = if lv <= 2 { "Song draft" } else { "Draft" };
            let b = egui::Button::new(RichText::new(text).strong().color(Color32::from_gray(20))).fill(DRAFT);
            let tip = format!("Your agent changed the song ({n} change{}). Hear it, keep it or undo it in the Agents panel.", if n == 1 { "" } else { "s" });
            if ui.add(b).on_hover_text(tip).clicked() {
                self.want_panel = Some(Tab::Agents);
            }
        }
    }

    /// The left of the top bar. `lv` 0 shows everything; higher levels shrink or drop the less
    /// important things: first the long labels, then the meters become dots, then the name goes.
    fn toolbar_left(&mut self, ui: &mut Ui, lv: u8) {
        // At the narrowest the name goes and only the mark is left.
        let logo = if lv >= 7 { crate::brand::mark(ui, 22.0) } else { crate::brand::toolbar(ui, 22.0) };
        if ui.interact(logo.rect, egui::Id::new("logo-home"), egui::Sense::click()).on_hover_text("Go to the start page").clicked() {
            self.want_home = true;
        }
        ui.add_space(4.0);
        self.file_menu(ui);
        let name_room = match lv {
            0 => 170.0,
            1 => 120.0,
            2 | 3 => 80.0,
            _ => 0.0,
        };
        if name_room > 0.0 {
            // A long name is cut; the whole name is on hover (and in the File menu).
            let full = sj::session::project_name(&self.project);
            ui.scope(|ui| {
                ui.set_max_width(name_room);
                ui.add(egui::Label::new(RichText::new(&full).weak()).truncate()).on_hover_text(&full);
            });
        }
        let sep = |ui: &mut Ui| {
            if lv < 5 {
                ui.separator();
            }
        };
        sep(ui);
        // Undo and Redo, as in SuperBrick.
        let tip = |what: Option<&String>, verb: &str, key: &str| match what {
            Some(w) => format!("{verb} · {key}\nTakes back: {w}"),
            None => format!("{verb} · {key}\nNothing to take back yet."),
        };
        let undo_tip = tip(self.undo.as_ref().map(|u| &u.0), "Undo", "⌘Z");
        if widgets::icon_button(ui, widgets::Icon::Undo, &undo_tip, self.undo.is_some()).clicked() {
            self.undo_now();
        }
        let redo_tip = tip(self.redo.as_ref(), "Redo", "⇧⌘Z").replace("Takes back:", "Brings back:").replace("Nothing to take back yet.", "Nothing to bring back.");
        // Redo is also Shift+Cmd+Z, so it goes when room is short.
        if lv < 7 && widgets::icon_button(ui, widgets::Icon::Redo, &redo_tip, self.redo.is_some()).clicked() {
            self.redo_now();
        }
        sep(ui);
        // The transport: back to the start of what plays, Play or Pause, and where it is.
        if lv < 8 && widgets::icon_button(ui, widgets::Icon::ToStart, "Back to the start · Home", true).clicked() {
            let _ = self.remote.send(Msg::Seek(self.view_range.0.map(|r| r.0).unwrap_or(0)));
        }
        if self.preparing() {
            // The song shows at once; its sound takes a moment. Play waits for it.
            ui.add_sized([22.0, 22.0], egui::Spinner::new().size(15.0)).on_hover_text("Getting the song's sounds ready. Play works in a moment (Space now plays as soon as it is ready).");
        } else {
            let (icon, tip) = if self.playing { (widgets::Icon::Pause, "Pause · Space") } else { (widgets::Icon::Play, "Play · Space") };
            if widgets::icon_button(ui, icon, tip, true).clicked() {
                self.toggle_play();
            }
        }
        if let Some(v) = &self.view {
            let at = self.playhead() as f64 / v.rate.max(1) as f64;
            let (bar, _) = self.bar_at(at);
            let t = at.max(0.0) as u64;
            let text = if lv < 3 { format!("bar {:<3} {}:{:02}", bar.floor() as i64, t / 60, t % 60) } else { format!("bar {:<3}", bar.floor() as i64) };
            ui.label(RichText::new(text).monospace()).on_hover_text(format!("Where the playhead is: {}:{:02}.", t / 60, t % 60));
            // What Play does, in one word or two; while looping, a click plays the song on through.
            // It keeps its room at full width so nothing after it moves when a loop starts.
            let (room, pad) = match lv {
                0 | 1 => (150.0, true),
                2..=4 => (100.0, false),
                5..=7 => (64.0, false),
                _ => (44.0, false),
            };
            if v.whole {
                let looping = v.section.as_ref().map(|id| song::section_label(v, id));
                let (text, tip) = match &looping {
                    Some(name) => (RichText::new(format!("Looping {name}")).color(BRAND).strong(), "Play goes round this part. Click to play the song on through instead."),
                    None => (RichText::new("Song").weak(), "Play plays the song through. Click a part's name in Song (or Loop on an idea) to loop it."),
                };
                let r = ui.scope(|ui| {
                    ui.set_max_width(room);
                    ui.add(egui::Button::new(text).frame(false).truncate())
                }).inner;
                if pad && r.rect.width() < room {
                    ui.add_space(room - r.rect.width());
                }
                if r.on_hover_text(tip).clicked() {
                    if looping.is_some() {
                        self.select(None);
                        self.say("Playing the song on through (the loop is off).", false);
                    } else {
                        self.want_panel = Some(Tab::Song);
                        self.say("Play plays the song through. Click a part's name in Song to loop it.", false);
                    }
                }
            } else {
                // The same room before there is a song, so nothing after it moves on the first keep.
                let r = ui.scope(|ui| {
                    ui.set_max_width(room);
                    ui.add(egui::Label::new(RichText::new("Practice").weak()).truncate())
                }).inner;
                if pad && r.rect.width() < room {
                    ui.add_space(room - r.rect.width());
                }
                r.on_hover_text("The practice drummer plays. Keep something and it becomes your first idea.");
            }
        }
        let mut tempo_note: Option<String> = None;
        let tempo_w = if lv < 4 { 74.0 } else { 60.0 };
        if let Some(v) = &self.view {
            if !v.whole {
                // Before there is a song, the practice drummer plays at any tempo.
                let mut t = self.tempo_edit.unwrap_or(v.bpm.round());
                let r = ui.add_sized([tempo_w, ui.spacing().interact_size.y], egui::DragValue::new(&mut t).update_while_editing(false).range(40.0..=240.0).speed(0.4).fixed_decimals(0).suffix(" bpm")).on_hover_text("The practice drummer's tempo. Drag it, or click it and type a number.");
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, true, "Tempo"));
                let now = v.bpm.round();
                if r.dragged() || r.has_focus() {
                    self.tempo_edit = Some(t);
                }
                if (r.drag_stopped() || r.lost_focus()) && self.tempo_edit.is_some() {
                    self.tempo_edit = None;
                    if (t - now).abs() >= 0.5 {
                        let edge = if t >= 239.5 { " (240 is the fastest)" } else if t <= 40.5 { " (40 is the slowest)" } else { "" };
                        self.call_say("set_loop", json!({ "bpm": t }), format!("The practice drummer now plays at {t:.0} bpm{edge}."));
                    }
                }
            } else {
                let how = match &v.section {
                    Some(id) if v.ideas.iter().any(|i| &i.idea.section == id) => format!("{} plays at the tempo you played it, {:.0} bpm. If that was read wrong, use \"Tempo wrong?\" on its card.", Self::section_title(v, id), v.bpm),
                    Some(id) => format!("{} is at {:.0} bpm. Ask your agent to change it.", Self::section_title(v, id), v.bpm),
                    None => format!("The song starts at {:.0} bpm. Each part has its own tempo.", v.bpm),
                };
                let r = ui.add_sized([tempo_w, ui.spacing().interact_size.y], egui::Button::new(format!("{:.0} bpm", v.bpm)).frame(false)).on_hover_text(&how);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Tempo"));
                if r.clicked() {
                    tempo_note = Some(how);
                }
            }
        }
        if let Some(n) = tempo_note {
            self.say(n, false);
        }
        sep(ui);
        // Catching ideas: Listen, and Keep.
        let live = self.listening();
        if ui.add(egui::Button::new("Listen").selected(live)).on_hover_text("Hears your instrument through the blocks. Everything you play is remembered for ten minutes, so a good phrase can be kept with K.\nIt stays on next time you open SuperJam.\nmacOS asks for microphone permission the first time. Use headphones.").clicked() {
            self.listen_switch(!live);
        }
        // The meter always takes its room, so switching Listen on does not push the buttons after it.
        let level = if live { self.jam_level() } else { 0.0 };
        let tip = if live { "Input level" } else { "Input level (Listen is off)" };
        if lv < 3 { widgets::meter(ui, [level, level], 46.0) } else { widgets::level_dot(ui, [level, level]) }.on_hover_text(tip);
        let keep_tip = if live { "Keeps the phrase you just played (K). Shift+K keeps it the other way: as a new idea, or on the idea that loops." } else { "Switch on Listen and play: then K keeps the phrase you just played." };
        // The Jam panel has its own Keep button, which says where the phrase goes; this one is
        // only for when Jam is closed. K does the same, so it is the first to go when room is short.
        if lv < 6 && !self.open_tabs.contains(&Tab::Jam) && ui.add_enabled(live && !self.jam.keeping, egui::Button::new("Keep  K")).on_hover_text(keep_tip).clicked() {
            self.keep_as(false);
        }
        self.sound_menu(ui);
        sep(ui);
        self.panels_menu(ui);
    }

    /// Which panels are open, how they are laid out, and the colours.
    fn panels_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Panels", |ui| {
            ui.label(RichText::new("Open panels are highlighted. Click one to bring it forward or open it.").weak().small());
            for (tab, label) in [(Tab::Song, "Song"), (Tab::Jam, "Jam"), (Tab::Blocks, "Blocks"), (Tab::Mixer, "Mixer"), (Tab::Agents, "Agents")] {
                let open = self.open_tabs.contains(&tab);
                if ui.selectable_label(open, label).clicked() {
                    self.want_panel = Some(tab);
                    ui.close();
                }
            }
            ui.separator();
            ui.label(RichText::new("Layout").weak());
            let now = self.settings.layout.clone().unwrap_or_else(|| "default".into());
            for (id, label, hint) in LAYOUTS {
                if ui.selectable_label(now == id, label).on_hover_text(hint).clicked() {
                    self.want_layout = Some(id.to_string());
                    ui.close();
                }
            }
            if ui.button("Put the panels back").on_hover_text("Moves every panel back to where this layout has it.").clicked() {
                self.reset_layout = true;
                ui.close();
            }
            ui.separator();
            ui.label(RichText::new("Colours").weak());
            let mut pref = ui.ctx().options(|o| o.theme_preference);
            let before = pref;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut pref, egui::ThemePreference::Dark, "Dark");
                ui.selectable_value(&mut pref, egui::ThemePreference::Light, "Light");
                ui.selectable_value(&mut pref, egui::ThemePreference::System, "Same as the Mac");
            });
            if pref != before {
                ui.ctx().set_theme(pref);
            }
        });
    }

    /// The input level for the meter.
    fn jam_level(&self) -> f32 {
        self.input_level()
    }

    /// Gives the stand-in player something else to play, from its start.
    pub fn sim_set(&mut self, audio: Vec<f32>) {
        match self.sim.as_mut() {
            Some(s) => {
                s.audio = audio;
                s.pos = 0;
            }
            None if self.manual.is_some() => self.sim = Some(Sim { audio, pos: 0, tx: None }),
            None => {}
        }
    }

    /// Restarts the stand-in player from the top of its recording.
    pub fn sim_restart(&mut self) {
        if let Some(s) = self.sim.as_mut() {
            s.pos = 0;
        }
    }

    /// True when the stand-in player has played its whole recording.
    pub fn sim_done(&self) -> bool {
        self.sim.as_ref().map(|s| s.pos >= s.audio.len()).unwrap_or(true)
    }

    /// Listen switched by the person: remembered, so the next time a project
    /// opens it is already listening.
    pub(crate) fn listen_switch(&mut self, on: bool) {
        self.set_live(on);
        if self.output.is_some() {
            self.settings.listen = Some(self.listening());
            crate::settings::save(&self.settings);
        }
    }

    pub fn set_live(&mut self, on: bool) {
        if !on {
            let _ = self.remote.send(Msg::LiveOff);
            self.input = None;
            if let Some(s) = self.sim.as_mut() {
                s.tx = None;
            }
            self.say("Not listening.", false);
            return;
        }
        if let Some(sim) = self.sim.as_mut() {
            let (tx, rx) = rtrb::RingBuffer::<f32>::new(4096);
            if self.remote.send(Msg::LiveOn(rx)).is_ok() {
                sim.tx = Some(tx);
                sim.pos = 0;
                self.say("Listening to the stand-in player.", false);
            }
            return;
        }
        if self.output.is_none() {
            self.say("Listening needs the sound card, and this window is running without one.", true);
            return;
        }
        match engine::open_input(self.remote.rate, self.settings.input.as_deref(), self.settings.input_channel) {
            Ok((input, rx)) => {
                let name = input.device.clone();
                let converted = (input.device_rate != self.remote.rate).then_some(input.device_rate);
                let out = self.output.as_ref().map(|o| o.device.clone()).unwrap_or_default();
                let howl = crate::settings::would_howl(&name, &out);
                let hear = self.settings.hear_myself.unwrap_or(!howl);
                if self.remote.send(Msg::LiveOn(rx)).is_ok() {
                    let _ = self.remote.send(Msg::Hear(hear));
                    self.input = Some(input);
                    if hear && howl {
                        self.say(format!("Listening to {name}. The speakers are right next to that microphone: use headphones, or it will howl."), false);
                    } else if hear {
                        self.say(format!("Listening to {name}."), false);
                    } else if howl {
                        self.say(format!("Listening to {name}. You will not hear yourself, because these speakers would howl into that microphone. Everything you play is still remembered. With headphones on, turn on \"Hear myself\" under Sound."), false);
                    } else {
                        self.say(format!("Listening to {name}, without playing it back to you (\"Hear myself\" is off under Sound)."), false);
                    }
                    if let Some(r) = converted {
                        let was = self.status.clone();
                        self.say(format!("{was} (That device runs at {r} Hz, so its sound is converted as it comes in.)"), false);
                    }
                }
            }
            Err(e) => self.say(format!("{e:#}"), true),
        }
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let hits = self.remote.shared.limiter_hits.load(std::sync::atomic::Ordering::Relaxed);
                if hits > 0 {
                    ui.label(RichText::new("Too loud right now, so it is being turned down. Lower a level in the Mixer.").color(DRAFT).small());
                }
                if let Some(what) = self.working() {
                    ui.spinner();
                    ui.label(RichText::new(what).weak().small());
                }
                // What just happened takes the room that is left; the whole text shows on hover.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if let Some(p) = &self.problem {
                        ui.add(egui::Label::new(RichText::new(p).color(BAD)).truncate()).on_hover_text(p);
                    } else if let Some(n) = &self.audio_note {
                        ui.add(egui::Label::new(RichText::new(n).color(DRAFT)).truncate()).on_hover_text(n);
                    } else if !self.status.is_empty() {
                        let c = if self.status_bad { BAD } else { ui.visuals().text_color() };
                        ui.add(egui::Label::new(RichText::new(&self.status).color(c)).truncate()).on_hover_text(&self.status);
                    } else {
                        ui.label(RichText::new("Play something and press K to keep it. Your agent can do anything here too: just ask it.").weak());
                    }
                });
            });
        });
    }

    /// Shown while a project's sound is being got ready.
    pub(crate) fn opening(&self) -> String {
        format!("Opening \"{}\"…", sj::session::project_name(&self.project))
    }

    fn loop_panel(&mut self, ui: &mut Ui) {
        let Some(view) = &self.view else {
            ui.centered_and_justified(|ui| {
                let text = if self.problem.is_some() { "The loop could not be loaded.".to_string() } else { self.opening() };
                ui.label(RichText::new(text).weak());
            });
            return;
        };
        ui.label(RichText::new("What is playing now, as a picture of its loudness from start to end. The numbers are bars. Click to jump.").weak().small());
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let p = ui.painter_at(rect);
        let v = ui.visuals();
        p.rect_filled(rect, 4.0, v.extreme_bg_color);
        let beats = view.beats.max(1.0) as f32;
        let n = beats.round() as usize;
        for b in 0..=n {
            let x = rect.left() + rect.width() * b as f32 / beats;
            let bar = b % 4 == 0;
            p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], Stroke::new(1.0, if bar { v.widgets.noninteractive.bg_stroke.color } else { v.faint_bg_color }));
            if bar && b < n {
                p.text(egui::pos2(x + 4.0, rect.top() + 3.0), egui::Align2::LEFT_TOP, format!("{}", b / 4 + 1), egui::FontId::proportional(10.0), v.weak_text_color());
            }
        }
        let cols = view.overview.len().max(1);
        let peak = view.overview.iter().fold(1e-3f32, |m, c| m.max(c[1]).max(-c[0]));
        let mid = rect.center().y;
        let half = rect.height() * 0.44;
        let px = rect.width().max(1.0) as usize;
        let wave = if self.dry { v.weak_text_color() } else { dim(BRAND, 0.85) };
        for x in 0..px {
            let (a, b) = (x * cols / px, (((x + 1) * cols / px).max(x * cols / px + 1)).min(cols));
            let (mut lo, mut hi) = (0.0f32, 0.0f32);
            for c in &view.overview[a..b] {
                lo = lo.min(c[0]);
                hi = hi.max(c[1]);
            }
            let xx = rect.left() + x as f32 + 0.5;
            p.line_segment([egui::pos2(xx, mid - hi / peak * half), egui::pos2(xx, mid - lo / peak * half + 1.0)], Stroke::new(1.0, wave));
        }
        let frames = view.frames.max(1);
        let pos = self.remote.shared.pos.load(std::sync::atomic::Ordering::Relaxed) % frames;
        let x = rect.left() + rect.width() * pos as f32 / frames as f32;
        p.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
        if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
            let t = ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let _ = self.remote.send(Msg::Seek((t * frames as f32) as usize));
        }
        resp.on_hover_text(format!("{}\nClick to jump there.", view.about));
    }

    fn blocks_panel(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else {
            let text = self.opening();
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(text).weak());
            });
            return;
        };
        ui.horizontal(|ui| {
            self.add_menu(ui, &view);
            if view.chains.iter().any(|c| !c.blocks.is_empty()) || self.dry {
                ui.separator();
                let mut changed = false;
                changed |= ui.selectable_value(&mut self.dry, false, "With blocks").on_hover_text("Everything with every block working").changed();
                changed |= ui.selectable_value(&mut self.dry, true, "Without").on_hover_text("The same with every block off, to compare").changed();
                if changed {
                    self.push_all();
                    self.say(if self.dry { "Every block is off: this is the band without them. \"With blocks\" puts them back." } else { "Every block is working again." }, false);
                }
            }
            let drafts = view.blocks().filter(|(_, _, b)| b.draft).count();
            if drafts > 0 {
                ui.add_space(8.0);
                widgets::tag(ui, &format!("{drafts} draft{}", if drafts == 1 { "" } else { "s" }), DRAFT);
                ui.label(RichText::new("waiting for you: Keep or Discard on each yellow card").weak().small());
            }
        });
        ui.add_space(4.0);
        if view.blocks().next().is_none() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No blocks yet").heading());
                ui.add_space(6.0);
                ui.label(RichText::new("A block changes one sound in one way and gives you one slider for how much.").weak());
                ui.label(RichText::new("Ask your agent for one in plain words, for example \"make the kick punchier\",").weak());
                ui.label(RichText::new("or pick a ready-made one with Add block.").weak());
            });
            return;
        }
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            for (c, chain) in view.chains.iter().enumerate() {
                if chain.blocks.is_empty() {
                    continue;
                }
                let colour = target_colour(chain.target);
                // A narrow panel (the column on the right) stacks a chain top to bottom; a wide one
                // lays it out left to right.
                if ui.available_width() < 640.0 {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(target_title(chain.target)).strong().color(colour));
                        ui.label(RichText::new(match chain.blocks.len() {
                            1 => "1 block".to_string(),
                            n => format!("{n} blocks, top to bottom"),
                        }).small().weak());
                    });
                    for (b, block) in chain.blocks.iter().enumerate() {
                        if b > 0 {
                            let (r, _) = ui.allocate_exact_size(vec2(60.0, 14.0), egui::Sense::hover());
                            let col = ui.visuals().weak_text_color();
                            ui.painter().arrow(r.center_top() + vec2(0.0, 1.0), vec2(0.0, 12.0), Stroke::new(1.5, col));
                        }
                        self.card(ui, &view, c, b, block, colour, chain.blocks.len());
                    }
                    ui.add_space(12.0);
                    continue;
                }
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(78.0, 60.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(78.0);
                        ui.add_space(10.0);
                        ui.label(RichText::new(target_title(chain.target)).strong().color(colour));
                        ui.label(RichText::new(match chain.blocks.len() {
                            1 => "1 block".to_string(),
                            n => format!("{n} blocks"),
                        }).small().weak());
                    });
                    for (b, block) in chain.blocks.iter().enumerate() {
                        if b > 0 {
                            // The sound goes from each block into the next.
                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 60.0), egui::Sense::hover());
                            let col = ui.visuals().weak_text_color();
                            ui.painter().arrow(r.left_center() + vec2(1.0, 8.0), vec2(12.0, 0.0), Stroke::new(1.5, col));
                        }
                        self.card(ui, &view, c, b, block, colour, chain.blocks.len());
                    }
                });
                ui.add_space(8.0);
            }
        });
    }

    fn add_menu(&mut self, ui: &mut Ui, view: &View) {
        let mut pick: Option<(&'static str, &'static str)> = None;
        ui.menu_button(RichText::new("+  Add block").strong(), |ui| {
            ui.label(RichText::new("Which sound should it change?").weak().small());
            for (i, t) in TARGETS.iter().enumerate() {
                if i < SOURCES.len() && view.silent[i] {
                    continue;
                }
                ui.menu_button(RichText::new(target_title(t)).color(target_colour(t)), |ui| {
                    for r in sj::guide::RECIPES.iter().filter(|r| suits(r.id, t)) {
                        let m = r.parsed();
                        ui.set_min_width(300.0);
                        if ui.button(RichText::new(&m.name).strong()).on_hover_text(&m.description).clicked() {
                            pick = Some((r.id, t));
                            ui.close();
                        }
                        // What it does, under its name: "Juice" or "Glue" alone tells a newcomer nothing.
                        ui.add(egui::Label::new(RichText::new(&m.description).small().weak()).wrap());
                        ui.add_space(3.0);
                    }
                });
            }
        });
        if let Some((recipe, target)) = pick {
            let m = sj::guide::recipe(recipe).map(|r| r.parsed());
            let (default_target, name) = m.map(|m| (m.target, m.name)).unwrap_or_default();
            let mut over = json!({ "target": target });
            if default_target != target {
                over["id"] = json!(format!("{recipe}-{target}"));
            }
            self.say(format!("Adding {name} to {}…", target_title(target).to_lowercase()), false);
            self.call_say("create_block", json!({ "recipe": recipe, "manifest": over }), format!("Added {name} to the {}. Its slider says how much; Remove is behind its \"…\" button.", target_title(target).to_lowercase()));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn card(&mut self, ui: &mut Ui, view: &View, c: usize, b: usize, block: &BlockView, colour: Color32, count: usize) {
        let off = self.bypassed.contains(&block.id);
        let live = !off && !self.dry;
        let slot = view.slot_of(c, b);
        let shared = self.remote.shared.clone();
        let relaxed = std::sync::atomic::Ordering::Relaxed;
        let fault = if slot < engine::MAX_BLOCKS { shared.fault[slot].load(relaxed) } else { 0 };
        let stroke = if fault != 0 {
            Stroke::new(1.5, BAD)
        } else if block.draft {
            Stroke::new(1.5, DRAFT)
        } else {
            Stroke::new(1.0, dim(colour, if live { 0.55 } else { 0.3 }))
        };
        let frame = egui::Frame::new().fill(ui.visuals().faint_bg_color).stroke(stroke).corner_radius(8).inner_margin(egui::Margin::same(10));
        frame.show(ui, |ui| { ui.vertical(|ui| {
            ui.set_width(232.0);
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(&block.name).strong().size(14.5).color(if live { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() })).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("…", |ui| {
                        if b > 0 && ui.button("Move earlier").clicked() {
                            self.call_undo("move_block", json!({ "block": block.id, "position": b }), format!("Moved {} earlier.", block.name), None);
                            ui.close();
                        }
                        if b + 1 < count && ui.button("Move later").clicked() {
                            self.call_undo("move_block", json!({ "block": block.id, "position": b + 2 }), format!("Moved {} later.", block.name), None);
                            ui.close();
                        }
                        if ui.button("Remove").clicked() {
                            self.call_undo("remove_block", json!({ "block": block.id }), format!("Removed {}.", block.name), None);
                            ui.close();
                        }
                    });
                    let mut on = !off;
                    let toggle = if self.dry {
                        ui.add_enabled(false, egui::Button::new("Off")).on_disabled_hover_text("All blocks are off (\"Without\" at the top of this panel).")
                    } else {
                        ui.toggle_value(&mut on, if off { "Off" } else { "On" }).on_hover_text("Switch this block off to hear the difference. This is not saved.")
                    };
                    if toggle.changed() {
                        if on {
                            self.bypassed.remove(&block.id);
                        } else {
                            self.bypassed.insert(block.id.clone());
                        }
                        let v = if on && !self.dry { self.slider_value(block) } else { 0.0 };
                        let _ = self.remote.send(Msg::Slider { chain: c as u8, block: b as u8, value: v });
                    }
                });
            });
            let short: String = if block.description.chars().count() > 150 {
                // Cut between words, never inside one.
                let cut: String = block.description.chars().take(148).collect();
                let cut = cut.rsplit_once(' ').map(|(a, _)| a.to_string()).unwrap_or(cut);
                format!("{cut}…")
            } else {
                block.description.clone()
            };
            ui.add(egui::Label::new(RichText::new(short).small().weak()).wrap()).on_hover_text(&block.description);
            ui.add_space(4.0);

            // The slider.
            let mut v = self.slider_value(block);
            let label = format!("{} {}", block.name, block.spec.label);
            let r = widgets::strength(ui, &mut v, block.spec.bipolar, colour, &label, live);
            if r.changed() {
                self.edits.insert(key_slider(&block.id), Edit { value: v, at: Instant::now() });
                let heard = if live { v } else { 0.0 };
                let _ = self.remote.send(Msg::Slider { chain: c as u8, block: b as u8, value: heard });
            }
            if r.drag_stopped() || r.clicked() || r.double_clicked() || (r.changed() && !r.dragged() && r.has_focus()) {
                self.call("set_slider", json!({ "block": block.id, "value": v }));
            }
            ui.horizontal(|ui| {
                let (neg, pos) = (&block.spec.neg_label, &block.spec.pos_label);
                let left = if block.spec.bipolar { if neg.is_empty() { "less" } else { neg.as_str() } } else { "off" };
                let right = if pos.is_empty() { "more" } else { pos.as_str() };
                ui.label(RichText::new(left).small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(right).small().weak());
                    ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                        let text = if v == 0.0 { "off".to_string() } else if block.spec.bipolar { pct(v) } else { format!("{}%", (v * 100.0).round() as i32) };
                        ui.label(RichText::new(text).small().strong());
                    });
                });
            });

            // Options.
            for (o, opt) in block.options.iter().enumerate() {
                let key = key_option(&block.id, &opt.spec.id);
                let mut val = self.edits.get(&key).map(|e| e.value).unwrap_or(opt.value);
                let before = val;
                let mut commit = false;
                ui.horizontal(|ui| {
                    let unit = if opt.spec.unit.is_empty() { String::new() } else { format!(" {}", opt.spec.unit) };
                    // A person reads "how far along", not decibels or hertz: the exact figure is in the hint.
                    let span = (opt.max - opt.min).abs().max(1e-9);
                    let along = (((val - opt.min) / span) * 100.0).round().clamp(0.0, 100.0) as i32;
                    let exact = if (val - val.round()).abs() < 0.005 { format!("{}", val.round() as i64) } else { format!("{val:.2}") };
                    let hint = if opt.spec.choices.is_empty() { format!("{}: {along}% of the way up. Exactly {exact}{unit}; it goes from {} to {}{unit}.", opt.spec.label, opt.min, opt.max) } else { format!("{}: {}", opt.spec.label, opt.spec.choices.join(", ")) };
                    ui.label(RichText::new(&opt.spec.label).small()).on_hover_text(hint);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if opt.spec.choices.is_empty() {
                            ui.spacing_mut().slider_width = 96.0;
                            ui.add_sized([36.0, ui.spacing().interact_size.y], egui::Label::new(RichText::new(format!("{along}%")).small().weak())).on_hover_text(format!("Exactly {exact}{unit}"));
                            let s = egui::Slider::new(&mut val, opt.min..=opt.max).show_value(false);
                            let r = ui.add(s).on_hover_text(format!("Exactly {exact}{unit}"));
                            commit = r.drag_stopped() || (r.changed() && !r.dragged());
                        } else {
                            let cur = (val.round() as usize).min(opt.spec.choices.len() - 1);
                            egui::ComboBox::from_id_salt(("opt", &block.id, &opt.spec.id)).selected_text(&opt.spec.choices[cur]).width(110.0).show_ui(ui, |ui| {
                                for (i, name) in opt.spec.choices.iter().enumerate() {
                                    if ui.selectable_label(i == cur, name).clicked() {
                                        val = i as f32;
                                        commit = true;
                                    }
                                }
                            });
                        }
                    });
                });
                if val != before {
                    self.edits.insert(key.clone(), Edit { value: val, at: Instant::now() });
                    let _ = self.remote.send(Msg::Opt { chain: c as u8, block: b as u8, option: o as u8, value: val });
                }
                if commit {
                    let value = if opt.spec.choices.is_empty() { json!(val) } else { json!(opt.spec.choices[(val.round() as usize).min(opt.spec.choices.len() - 1)]) };
                    self.call("set_option", json!({ "block": block.id, "option": opt.spec.id, "value": value }));
                }
            }

            // Draft, problems, cost.
            if block.draft {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    widgets::tag(ui, "DRAFT", DRAFT);
                    let who = if block.by.is_empty() { "an agent" } else { block.by.as_str() };
                    let text = match block.accepted {
                        Some(a) => format!("version {} by {who}; you kept version {a}", block.version),
                        None => format!("by {who}"),
                    };
                    ui.add(egui::Label::new(RichText::new(text).small().weak()).truncate());
                });
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Keep").strong().color(Color32::from_gray(20))).fill(DRAFT)).clicked() {
                        self.call_say("accept", json!({ "block": block.id }), format!("Kept {}.", block.name));
                    }
                    let no = if block.accepted.is_some() { "Go back" } else { "Discard" };
                    if ui.button(no).clicked() {
                        let say = if block.accepted.is_some() { format!("{} is back to the version you kept.", block.name) } else { format!("Discarded {}.", block.name) };
                        self.call_undo("reject", json!({ "block": block.id }), say, None);
                    }
                });
            }
            if fault != 0 {
                let why = match fault {
                    1 => "Switched off: it produced a broken signal.",
                    2 => "Switched off: its code crashed.",
                    _ => "Switched off: it was too slow to keep up.",
                };
                ui.label(RichText::new(why).small().color(BAD));
            } else if slot < engine::MAX_BLOCKS {
                let load = f32::from_bits(shared.load[slot].load(relaxed));
                if load > 0.1 {
                    ui.label(RichText::new(format!("heavy: {:.0}% of the sound engine's time", load * 100.0)).small().color(DRAFT));
                }
            }
        }); });
    }

    fn mixer_panel(&mut self, ui: &mut Ui) {
        // A mixer reads as rows of faders; in a wide panel it stays compact on the left.
        let size = egui::vec2(ui.available_width().min(460.0), ui.available_height());
        ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| self.mixer_body(ui));
    }

    fn mixer_body(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else { return };
        // Always in view, above the rows that scroll.
        ui.horizontal(|ui| {
            ui.add_sized([62.0, 18.0], egui::Label::new(RichText::new("Everything").strong()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(56.0);
                self.group_fader(ui, &view, 1, "master", "How loud everything together is. Turn it down when the top bar says it is too loud.");
            });
        });
        // One line that is always there (so the rows below never move under the mouse): what
        // solo is doing, or what M and S are for.
        ui.horizontal(|ui| {
            ui.set_min_height(20.0);
            if let Some(solo) = view.solo.clone().filter(|s| !s.is_empty()) {
                ui.label(RichText::new(format!("Only the {} can be heard.", if solo == "drums" { "drums".to_string() } else { target_title(&solo).to_lowercase() })).color(DRAFT).small());
                if ui.small_button("Hear everything").clicked() {
                    self.set_solo("");
                    let t = after_solo_text(&view);
                    self.say(t, false);
                }
            } else {
                ui.label(RichText::new("M silences a part. S hears only that part.").weak().small());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy = self.busy();
                if ui.add_enabled(!busy, egui::Button::new("Balance it for me").small()).on_hover_text("Sets each instrument's level the way a band is usually mixed: bass just under the drums, guitar close to them, keys further back, a lead or a voice on top. Your own recorded playing always ends up on top. The numbers are how far each part is turned from how it came in, not how loud it sounds. Undo puts the levels back.").clicked() && self.builder.jobs.send(crate::builder::Job::Balance).is_ok() {
                    self.busy += 1;
                }
            });
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // In a song made of free tracks, the tracks and buses come first; of the band's parts only the ones
            // that play somewhere are shown, the rest folded into one closed row.
            let free = view.tracks.as_ref().is_some_and(|t| !t.tracks.is_empty());
            let used: Option<Vec<&str>> = if free { view.song.as_ref().map(|song| self.band_rows(&view, song).iter().flat_map(|(_, srcs)| srcs.iter().copied()).collect()) } else { None };
            match used {
                None => {
                    self.band_strips(ui, &view, None, true);
                    self.track_strips(ui, &view);
                }
                Some(used) => {
                    self.track_strips(ui, &view);
                    let drums = DRUM_BUSES.iter().any(|d| used.contains(d));
                    if drums || SOURCES.iter().any(|s| !DRUM_BUSES.contains(s) && used.contains(s)) {
                        ui.add_space(6.0);
                        ui.label(RichText::new("The band").strong());
                        self.band_strips(ui, &view, Some(&used), drums);
                    }
                    let empty: Vec<&str> = SOURCES.iter().copied().filter(|s| !DRUM_BUSES.contains(s) && !used.contains(s)).collect();
                    if !empty.is_empty() || !drums {
                        ui.add_space(6.0);
                        egui::CollapsingHeader::new(RichText::new("Band parts with nothing to play").weak()).id_salt("mixer-band-empty").default_open(false).show(ui, |ui| {
                            ui.label(RichText::new("They come in when a part of the song gives them something to play.").weak().small());
                            self.band_strips(ui, &view, Some(&empty), !drums);
                        });
                    }
                }
            }
        });
    }

    /// The band's strips: the drums as one row (its single drums open below it), then the instruments in `only`
    /// (all of them when None).
    fn band_strips(&mut self, ui: &mut Ui, view: &View, only: Option<&[&str]>, with_drums: bool) {
        let drums_solo = view.solo.as_deref() == Some("drums");
        // The kit is one row; its six drums open below it on a click (most of the time the drums are one thing).
        let open_id = egui::Id::new("mixer-drums-open");
        let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        let drum_buses: Vec<&'static str> = SOURCES.iter().copied().filter(|s| DRUM_BUSES.contains(s)).collect();
        let all_muted = SOURCES.iter().enumerate().filter(|(_, s)| DRUM_BUSES.contains(s)).all(|(i, _)| view.mute.get(i).copied().unwrap_or(false));
        if with_drums {
            ui.horizontal(|ui| {
                let arrow = if open { "Drums  ⏷" } else { "Drums  ⏵" };
                if ui
                    .add_sized([62.0, 18.0], egui::Button::new(RichText::new(arrow).strong().color(target_colour("drums"))).frame(false))
                    .on_hover_text(if open { "Hide the single drums." } else { "Show each drum (kick, snare, hi-hat, …) with its own level." })
                    .clicked()
                {
                    open = !open;
                    if open {
                        self.say("The single drums are at the end of the Mixer, under the instruments.", false);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.selectable_label(drums_solo, "S").on_hover_text("Solo: hear only the drums. Click again to hear everything.").clicked() {
                        self.set_solo(if drums_solo { "" } else { "drums" });
                        self.say(if drums_solo { after_solo_text(view) } else { "Only the drums can be heard. Click S again to hear everything.".to_string() }, false);
                    }
                    if ui.selectable_label(all_muted, "M").on_hover_text("Mute: silence the whole kit. Click again to bring it back.").clicked() {
                        self.set_mute(&drum_buses, !all_muted);
                        self.say(if all_muted { "Back: the drums." } else { "Muted: the drums. Click M again to bring them back." }, false);
                    }
                    self.group_fader(ui, view, 0, "drums", "All the drums together, after their blocks. 0 means as the single drums set them.");
                });
            });
            ui.data_mut(|d| d.insert_temp(open_id, open));
        }
        // The instruments stay right under the kit whether or not its drums are open, so opening the drums
        // never pushes them out from under the mouse; the single drums go at the end.
        ui.add_space(4.0);
        ui.separator();
        for (i, s) in SOURCES.iter().enumerate() {
            if DRUM_BUSES.contains(s) || !only.is_none_or(|o| o.contains(s)) {
                continue;
            }
            self.mixer_row(ui, view, i, s);
        }
        if open && with_drums {
            ui.add_space(4.0);
            ui.separator();
            ui.label(RichText::new("The single drums").color(target_colour("drums")).small());
            for (i, s) in SOURCES.iter().enumerate() {
                if !DRUM_BUSES.contains(s) {
                    continue;
                }
                self.mixer_row(ui, view, i, s);
            }
        }
    }

    /// The level of the whole kit (0) or of everything (1).
    fn group_fader(&mut self, ui: &mut Ui, view: &View, i: usize, name: &'static str, hint: &str) {
        let key = key_gain(name);
        let mut db = self.edits.get(&key).map(|e| e.value).unwrap_or(view.group_db[i]);
        let before = db;
        ui.spacing_mut().slider_width = (ui.available_width() - 84.0).max(40.0);
        let r = ui.add(egui::Slider::new(&mut db, -24.0..=6.0).custom_formatter(|v, _| format!("{v:+.1} dB")).custom_parser(parse_db).max_decimals(1).update_while_editing(false)).on_hover_text(hint);
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            let new = (db * 10.0).round() / 10.0;
            let old = view.group_db[i];
            let what = if name == "master" { "everything" } else { name };
            self.mix_change(format!("making {what} {}", if new > old { "louder" } else { "quieter" }), |me| { me.call("set_mix", json!({ "target": name, "level_db": new })); });
            if (new - old).abs() >= 0.05 {
                self.say(format!("{} is {} now. Undo puts it back.", song::cap_first(what), if new > old { "louder" } else { "quieter" }), false);
            }
        }
        if db != before {
            self.edits.insert(key, Edit { value: db, at: Instant::now() });
            self.push_levels();
        }
    }

    fn mixer_row(&mut self, ui: &mut Ui, view: &View, i: usize, s: &'static str) {
        fn row_hint(s: &str, silent: bool) -> String {
            let what = match s {
                "kick" => "The microphones on the kick drum.",
                "snare" => "The microphones on the snare drum.",
                "hats" => "The microphone on the hi-hat. A hi-hat closed with the foot is heard on Cymbals and Room, not here.",
                "toms" => "The microphones on the toms.",
                "overheads" => "The microphones above the kit: cymbals, and the kit as a whole.",
                "room" => "The microphones out in the room: the kit from a distance.",
                "bass" => "The bass.",
                "guitar" => "The guitar: your playing, or a written part.",
                "keys" => "Keys, or a second guitar part.",
                "lead" => "The lead line.",
                "voice" => "Your voice: singing or humming you kept, or a written vocal line.",
                _ => "",
            };
            if silent { format!("{what} Nothing plays here in what is selected now.") } else { what.to_string() }
        }
        let key = key_gain(s);
        let mut db = self.edits.get(&key).map(|e| e.value).unwrap_or(view.gains_db[i]);
        let before = db;
        let muted = view.mute[i];
        let solo = view.solo.as_deref() == Some(s);
        // Silent right now: muted, or something else is soloed.
        let quiet = muted
            || view.silent[i]
            || match view.solo.as_deref() {
                None | Some("") => false,
                Some("drums") => !DRUM_BUSES.contains(&s),
                Some(x) => x != s,
            };
        ui.horizontal(|ui| {
            let (one, played) = song::lane_label(view.song.as_deref(), s);
            let title = one.unwrap_or_else(|| target_title(s).to_string());
            let hint = if played.is_empty() { row_hint(s, view.silent[i]) } else { format!("{} {played}", row_hint(s, view.silent[i])) };
            ui.add_sized([62.0, 18.0], egui::Label::new(RichText::new(title).color(if quiet { ui.visuals().weak_text_color() } else { target_colour(s) })).truncate()).on_hover_text(hint.clone());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let name = target_title(s).to_lowercase();
                if ui.selectable_label(solo, "S").on_hover_text("Solo: hear only this. Click again to hear everything.").clicked() {
                    self.set_solo(if solo { "" } else { s });
                    self.say(if solo { after_solo_text(view) } else { format!("Only the {name} can be heard. Click S again to hear everything.") }, false);
                }
                if ui.selectable_label(muted, "M").on_hover_text("Mute: silence this. Click again to bring it back.").clicked() {
                    self.set_mute(&[s], !muted);
                    self.say(if muted { format!("Back: {name}.") } else { format!("Muted: {name}.") }, false);
                }
                ui.spacing_mut().slider_width = (ui.available_width() - 84.0).max(40.0);
                let r = ui.add(egui::Slider::new(&mut db, -24.0..=6.0).custom_formatter(|v, _| format!("{v:+.1} dB")).custom_parser(parse_db).max_decimals(1).update_while_editing(false)).on_hover_text("How loud this is. Higher is louder; 6 more is about twice as loud.");
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    let new = (db * 10.0).round() / 10.0;
                    let old = view.gains_db[i];
                    self.mix_change(format!("making the {name} {}", if new > old { "louder" } else { "quieter" }), |me| { me.call("set_mix", json!({ "target": s, "level_db": new })); });
                    if (new - old).abs() >= 0.05 {
                        self.say(format!("{} is {} now. Undo puts it back.", target_title(s), if new > old { "louder" } else { "quieter" }), false);
                    }
                }
            });
        });
        if let Some(song) = view.song.as_deref() {
            let sounds = song::lane_sounds(song, s);
            if sounds.len() > 1 {
                let names: Vec<String> = sounds.iter().map(|n| song::inst_title(n)).collect();
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(RichText::new(format!("plays: {}", names.join(", "))).small().weak()).truncate());
                });
            }
        }
        if db != before {
            self.edits.insert(key, Edit { value: db, at: Instant::now() });
            self.push_levels();
        }
    }

    fn agents_panel(&mut self, ui: &mut Ui) {
        // A song draft stays pinned on top while the history scrolls under it.
        self.draft_card(ui);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.activity.is_empty() {
                ui.label(RichText::new("No agent has worked here yet.").strong());
                ui.add_space(4.0);
                ui.label(RichText::new("An agent is the AI you chat with in opencode or Claude Code. Connected to this project, it can make sounds, write drums and bass, and build the song when you ask, and you keep or undo what it did.").weak().small());
                ui.add_space(4.0);
                ui.label(RichText::new("To connect it: in opencode, add the SuperJam plugin (the folder opencode-superjam has the steps). In any other agent app, add this command where it asks for an \"MCP server\":").weak().small());
                let cmd = connect_command_for(&self.project);
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("sj mcp").monospace().small()).on_hover_text(&cmd);
                    ui.label(RichText::new("(Copy gives the whole command, with this project in it)").weak().small());
                });
                if ui.small_button("Copy").clicked() {
                    ui.ctx().copy_text(cmd);
                    self.say("Copied.", false);
                }
                ui.add_space(6.0);
                ui.label(RichText::new("Then ask it in plain words, for example \"make the snare fatter\" or \"turn my idea into a song\".").weak().small());
                return;
            }
            // Tries that did not work are the agent's own business: one line says how many, and shows them when asked.
            let failed = self.activity.iter().filter(|l| l.bad).count();
            let show_id = egui::Id::new("agents-show-failed");
            let mut show = ui.data(|d| d.get_temp::<bool>(show_id)).unwrap_or(false);
            if failed > 0 {
                let label = if show { format!("Hide the {failed} tries that did not work") } else if failed == 1 { "1 try did not work (nothing was changed by it). Show it".to_string() } else { format!("{failed} tries did not work (nothing was changed by them). Show them") };
                if ui.add(egui::Button::new(RichText::new(label).small().weak()).frame(false)).on_hover_text("When your agent makes a sound, SuperJam tests it first. One that fails the test is thrown away and the agent tries again.").clicked() {
                    show = !show;
                    ui.data_mut(|d| d.insert_temp(show_id, show));
                }
            }
            for l in self.activity.iter().filter(|l| show || !l.bad) {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let who = if l.by == "human" { RichText::new("you").small().strong() } else { RichText::new(&l.by).small().strong().color(BRAND) };
                    ui.label(who);
                    ui.label(RichText::new(&l.text).small().color(if l.bad { DRAFT } else { ui.visuals().text_color() }));
                    ui.label(RichText::new(widgets::ago(l.t_ms)).small().weak());
                });
            }
        });
    }
}

/// Whether a ready-made block makes sense on a sound: the Add menu offers only these.
fn suits(recipe: &str, target: &str) -> bool {
    let drum_hit = matches!(target, "kick" | "snare" | "toms");
    match recipe {
        "transient-shaper" => drum_hit || target == "drums",
        "body-lift" | "tighten" => drum_hit,
        "weight" => matches!(target, "kick" | "toms" | "bass"),
        "crack" => target == "snare",
        "glue-compress" => matches!(target, "drums" | "master" | "keys" | "guitar" | "bass" | "voice"),
        "amp-crunch" => matches!(target, "guitar" | "keys" | "lead" | "bass"),
        "chorus-wide" => matches!(target, "guitar" | "keys" | "lead" | "voice"),
        "slap-echo" => matches!(target, "guitar" | "keys" | "lead" | "snare" | "voice"),
        "bass-octave" => matches!(target, "guitar" | "lead"),
        "room" => !matches!(target, "master" | "bass"),
        "air" => !matches!(target, "kick" | "bass"),
        _ => true,
    }
}

/// The command an agent's MCP settings need.
pub fn connect_command() -> String {
    let sj = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("sj"))).filter(|p| p.exists());
    match sj {
        Some(p) => format!("{} mcp", p.display()),
        None => "sj mcp".to_string(),
    }
}

/// The same, for one window: names the folder when the window was started on a
/// folder that is not the noted open project (otherwise the agent follows the
/// window by itself).
pub fn connect_command_for(project: &std::path::Path) -> String {
    let base = connect_command();
    let real = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if sj::session::current().is_some_and(|c| real(&c) == real(project)) { base } else { format!("{base} --session '{}'", project.display()) }
}

impl Drop for St {
    fn drop(&mut self) {
        let _ = self.builder.jobs.send(Job::Quit);
    }
}

/// "changed the bass of x" as "change the bass of x", for a step that was tried and failed.
/// None when the line does not start with a verb known here.
fn tried_words(what: &str) -> Option<String> {
    const VERBS: [(&str, &str); 22] = [
        ("changed", "change"), ("made", "make"), ("wrote", "write"), ("moved", "move"), ("set", "set"), ("kept", "keep"),
        ("removed", "remove"), ("added", "add"), ("pressed", "press"), ("switched", "switch"), ("exported", "export"),
        ("picked", "pick"), ("took", "take"), ("put", "put"), ("read", "read"), ("turned", "turn"), ("rendered", "render"),
        ("copied", "copy"), ("renamed", "rename"), ("matched", "match"), ("stepped", "step"), ("discarded", "discard"),
    ];
    let (first, rest) = what.split_once(' ')?;
    let verb = VERBS.iter().find(|(past, _)| *past == first)?.1;
    Some(format!("{verb} {rest}"))
}

/// A drum style's name in plain words ("New Orleans", "hip hop").
pub(crate) fn style_word(style: &str) -> String {
    jam::style_name(style)
}

/// What can be heard once a solo is cleared: everything, or everything but the muted parts.
pub(crate) fn after_solo_text(view: &View) -> String {
    let muted: Vec<String> = render::sources::SOURCES
        .iter()
        .enumerate()
        .filter(|(i, _)| view.mute.get(*i).copied().unwrap_or(false))
        .map(|(_, s)| target_title(s).to_lowercase())
        .collect();
    if muted.is_empty() {
        "Everything can be heard again.".to_string()
    } else {
        format!("The solo is off. Everything can be heard except what is muted: {}.", muted.join(", "))
    }
}

/// Reads a level typed into a fader: "-6", "+3.5", "-6 dB".
fn parse_db(t: &str) -> Option<f64> {
    t.trim().trim_end_matches("dB").trim().trim_start_matches('+').parse::<f64>().ok()
}

/// Whether a text field (a name, chords, a number being typed) has the keyboard.
fn typing_now(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|f| egui::text_edit::TextEditState::load(ctx, f).is_some())
}
