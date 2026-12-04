//! The window: a toolbar, and panels that can be rearranged.

pub mod drums;
pub mod home;
mod jam;
mod playit;
mod takes;
mod remote;
mod song;
pub(crate) use song::undo_words;
mod roll;
pub mod tracks;
mod editor;
mod review;
mod blocks;
mod mixer;
mod agents;

use crate::builder::{BlockView, Event, Handle, Job, LogLine, View};
use crate::engine::{self, Core, Input, Msg, Output, Remote};
use crate::widgets::{self, BAD, BRAND, DRAFT, dim, pct, target_colour, target_title};
use egui::{Color32, RichText, Stroke, Ui, vec2};
use egui_dock::{DockArea, DockState, Node, NodeIndex, Style, TabViewer};
use render::mix::Mix;
use render::sources::{DRUM_BUSES, SOURCES, TARGETS};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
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

/// Mute, solo, level and pan of a free track or bus, as the person last set them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FreeEdit {
    pub mute: bool,
    pub solo: bool,
    pub level_db: f32,
    pub pan: f32,
    /// When the person set it (seconds since the program started): one the song never shows (the change failed
    /// or was undone at once) is let go after a while.
    pub at: f64,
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
    /// When the Mac's own choice of output was last looked at, and what it was then.
    out_check: Instant,
    out_seen: Option<String>,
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
    /// The song's own tracks and buses one by one in the newest mixer sent to the engine (see `push_free`).
    free: std::sync::Arc<Vec<render::mix::FreeStem>>,
    /// Mute, solo, level and pan the person set on a free track or bus (by (is a bus, id or name)) that the song
    /// on screen does not show yet: heard at once, until the song catches up.
    pub(crate) free_edits: BTreeMap<(bool, String), FreeEdit>,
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
    /// Space in the Editor: its clip playing alone (or with the band), round its bars.
    pub(crate) clip_play: Option<editor::ClipPlay>,
    /// A panel to bring to the front (or open) after this frame.
    pub(crate) want_panel: Option<Tab>,
    /// A loop choice the person made that the background thread has not shown back yet.
    pub(crate) sel_want: Option<Option<String>>,
    /// Which time the selected part plays in the song is the one looping (0 is its first time).
    pub(crate) sel_copy: usize,
    /// The panels open in the window, for the Panels menu.
    pub(crate) open_tabs: Vec<Tab>,
    /// Whether the Jam panel is the one showing in its group (for the status line's Jam hint).
    pub(crate) jam_front: bool,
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
    /// The start page's lists, read from disk at most once a second rather than every frame.
    home_lists: Option<(std::time::Instant, Vec<sj::session::Project>, Vec<sj::session::Project>)>,
    /// How wide the Blocks column was before the note editor came to the front and narrowed it, to give back
    /// when the editor goes behind or closes.
    blocks_was: Option<f32>,
    /// The split above the Agents panel before choosing what to keep made it taller, to put back after.
    review_was: Option<f32>,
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
            match engine::try_open_output(core, rate, crate::settings::load().output.as_deref()) {
                Ok(o) => (Some(o), None, None),
                // The window drives the engine itself so everything else works; the output is tried again
                // when the Mac's choice of output changes.
                Err((core, e)) => (None, Some(core), Some(format!("No sound: {e:#}"))),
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
            let say = jam::first_time_back(&app.st.project, &file);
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
            if say {
                app.st.say(if was.is_empty() { back } else { format!("{was} {back}") }, false);
            }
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
        // What the last project's renders kept in memory is of no use to this one.
        ::song::track_render::release();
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
        // A window that could not open its output tries again only once the Mac's choice changes.
        let out_seen = output.as_ref().map(|o| o.device.clone()).or_else(|| if audio { engine::default_output_name() } else { None });
        Self {
            dock: layout(crate::settings::load().layout.as_deref().unwrap_or("default")),
            audio,
            styled: false,
            home: false,
            home_ui: home::Home::default(),
            visited: false,
            home_lists: None,
            blocks_was: None,
            review_was: None,
            st: St {
                project,
                want_project: None,
                settings: crate::settings::load(),
                devices: None,
                new_name: String::new(),
                builder,
                remote,
                output,
                out_seen,
                out_check: Instant::now(),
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
                free: Default::default(),
                free_edits: BTreeMap::new(),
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
                clip_play: None,
                want_panel: None,
                sel_want: None,
                sel_copy: 0,
                open_tabs: Vec::new(),
                jam_front: false,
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
                // The note editor takes most of the column (the song keeps ~30%, two or three tracks), and the
                // row under the song (Mixer, Agents) gives way so the notes have room on a small screen.
                let editor = matches!(tab, Tab::Editor);
                if editor && let Some(p) = node.parent() && let Node::Vertical(v) = &mut self.dock[surface][p] && node.is_left() {
                    v.fraction = v.fraction.max(0.8);
                }
                let [_, below] = self.dock[surface].split_below(node, if editor { 0.4 } else { 0.26 }, vec![tab]);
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

    /// While the note editor is in front, a Blocks column beside it is narrowed to about 200 points (the notes
    /// need the width); it gets its width back when the editor goes behind or closes.
    fn fit_blocks(&mut self) {
        const NARROW: f32 = 200.0;
        let front = self.dock.find_tab(&Tab::Editor).is_some_and(|at| self.dock[at.surface][at.node].get_leaf().is_some_and(|l| l.active == at.tab));
        let Some(at) = self.dock.find_tab(&Tab::Blocks) else {
            self.blocks_was = None;
            return;
        };
        let Some(parent) = at.node.parent() else { return };
        let tree = &mut self.dock[at.surface];
        // Only a column of its own, side by side with the rest.
        let alone = tree[at.node].get_leaf().is_some_and(|l| l.tabs.len() == 1);
        let Node::Horizontal(split) = &mut tree[parent] else { return };
        if !alone || split.rect.width() <= NARROW * 2.0 {
            return;
        }
        let w = split.rect.width();
        match (front, self.blocks_was) {
            (true, None) => {
                let was = split.fraction;
                let narrow = if at.node.is_right() { 1.0 - NARROW / w } else { NARROW / w };
                let wider = if at.node.is_right() { narrow > was } else { narrow < was };
                if wider {
                    self.blocks_was = Some(was);
                    split.fraction = narrow;
                }
            }
            (false, Some(was)) => {
                split.fraction = was;
                self.blocks_was = None;
            }
            _ => {}
        }
    }

    /// While the person chooses what to keep, the Agents panel takes most of the height (the list is long and a
    /// short window leaves it two lines); the split goes back when the list closes.
    fn fit_review(&mut self) {
        const SHARE: f32 = 0.7;
        let open = self.st.tracks_ui.review_open && self.st.view.as_ref().is_some_and(|v| v.song_draft.is_some());
        let Some(at) = self.dock.find_tab(&Tab::Agents) else {
            self.review_was = None;
            return;
        };
        // The nearest split above the Agents panel that stacks things on top of each other.
        let tree = &mut self.dock[at.surface];
        let mut node = at.node;
        let (parent, bottom) = loop {
            let Some(p) = node.parent() else { return };
            if matches!(tree[p], Node::Vertical(_)) {
                break (p, node.is_right());
            }
            node = p;
        };
        let Node::Vertical(split) = &mut tree[parent] else { return };
        let taller = if bottom { 1.0 - SHARE } else { SHARE };
        match (open, self.review_was) {
            (true, None) => {
                let was = split.fraction;
                if (bottom && taller < was) || (!bottom && taller > was) {
                    self.review_was = Some(was);
                    split.fraction = taller;
                }
            }
            (false, Some(was)) => {
                split.fraction = was;
                self.review_was = None;
            }
            _ => {}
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
        if self.home_lists.as_ref().is_none_or(|(at, ..)| at.elapsed().as_secs_f32() > 1.0) {
            let (l, u) = sj::listing::split();
            self.home_lists = Some((std::time::Instant::now(), l, u));
        }
        let (listed, unlisted) = self.home_lists.as_ref().map(|(_, l, u)| (l.clone(), u.clone())).unwrap_or_default();
        let current = self.st.project.clone();
        let back = if self.visited { Some(current.as_path()) } else { None };
        self.home_ui.open = Some(current.clone());
        let action = egui::CentralPanel::default().show(ui, |ui| self.home_ui.ui(ui, &listed, &unlisted, back)).inner;
        let ctx = ui.ctx().clone();
        if action.is_some() {
            // Anything done on the page may change the lists: read them again next frame.
            self.home_lists = None;
        }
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
        self.st.jam_front = self.dock.find_tab(&Tab::Jam).is_some_and(|at| self.dock[at.surface][at.node].get_leaf().is_some_and(|l| l.active == at.tab));
        self.st.jam.learning = playit::open_section(&ctx);
        // The start page is quiet: going there stops the sound, a start still waiting for the sounds
        // included, and the project's shortcuts (Space, K, Undo...) do nothing while it shows.
        if std::mem::take(&mut self.st.want_home) {
            self.st.go_quiet();
            self.home = true;
            // The project's tracks need not stay in memory while the start page shows.
            std::thread::spawn(::song::track_render::release);
        }
        if self.home {
            self.home_page(ui);
            return;
        }
        // Shortcuts work unless he is typing. A clicked button keeps egui's focus, so "is any widget
        // focused" would swallow K and Space after every click, and Space would press that button again:
        // take Space before any widget sees it.
        let typing = typing_now(&ctx);
        let space = |m| !typing && ctx.input_mut(|i| i.consume_key(m, egui::Key::Space));
        // Shift first: a plain Space would take Shift+Space too.
        let band = space(egui::Modifiers::SHIFT);
        let plain = !band && space(egui::Modifiers::NONE);
        if plain || band {
            // With the editor in front (or under the pointer), Space plays only the clip it shows; Shift+Space
            // plays it with the band.
            let in_editor = matches!(self.dock.find_active_focused(), Some((_, Tab::Editor)));
            self.st.space(in_editor, band);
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
        self.fit_blocks();
        self.fit_review();
        egui::CentralPanel::default().show(ui, |ui| {
            DockArea::new(&mut self.dock)
                .style({
                    // A panel can be pulled down to a strip (the Mixer under an open note editor on a
                    // small screen), not just to 175 points.
                    let mut s = Style::from_egui(ui.style());
                    s.separator.extra = 70.0;
                    s
                })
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
        if self.audio {
            self.st.follow_output();
            ctx.request_repaint_after(Duration::from_secs(2));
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
    if b - a < rate as usize / 2 || !jam::sounds_like_playing(&x[a..=b], rate) {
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
    if x.is_empty() || !jam::sounds_like_playing(&x, rate) {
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
        if matches!(tab, Tab::Song | Tab::Section(_) | Tab::Editor) { [false, false] } else { [true, true] }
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
                // Name the change: "(Drums became a band row again)", "(your "Don't keep")".
                let w = what.replace(" (from before you opened it)", "");
                let w = w.split_once(": ").map(|(a, _)| a.to_string()).unwrap_or(w);
                self.undo = Some((what, then_loop));
                self.say(format!("Press Undo again to take back the last change from before you opened this project ({}).", w.trim_end_matches('.')), false);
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

    /// The bar (counted from 1 over the whole song) at a place in frames.
    fn bar_number(&self, at: usize) -> Option<u32> {
        let v = self.view.as_ref()?;
        let song = v.song.as_ref()?;
        let t = at as f64 / v.rate.max(1) as f64;
        let mut bars = 0;
        for s in &song.sections {
            if t < s.start_s + s.dur_s {
                let bar_s = s.dur_s / s.bars.max(1) as f64;
                return Some(bars + ((t - s.start_s).max(0.0) / bar_s) as u32 + 1);
            }
            bars += s.bars;
        }
        Some(bars.max(1))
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

    /// Stops the sound and any start still waiting for the sounds to be ready.
    pub fn go_quiet(&mut self) {
        self.play_when_ready = false;
        if self.playing {
            self.playing = false;
        }
        let _ = self.remote.send(Msg::Play(false));
    }

    /// The output's peak meter now (both sides), for timing runs.
    pub fn out_meter(&self) -> f32 {
        self.meter[0].max(self.meter[1])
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
        if self.playing && self.remote.shared.waiting.load(std::sync::atomic::Ordering::Relaxed) {
            if let Some(bar) = self.bar_number(self.playhead()) {
                let m = format!("Getting bar {bar} ready…");
                if self.status != m {
                    self.say(m, false);
                }
            }
        } else if self.status.starts_with("Getting bar ") {
            self.say("", false);
        }
        while let Ok(e) = self.builder.events.try_recv() {
            match e {
                Event::Built { view, mix } => {
                    self.problem = None;
                    if !view.quick && self.status == "Getting the tracks ready…" {
                        self.say("", false);
                    }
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
            let free = mix.free.clone();
            match self.remote.send(Msg::Swap(mix)) {
                Err(Msg::Swap(m)) => self.waiting = Some(m),
                _ => {
                    self.free = free;
                    self.push_free();
                }
            }
        }
    }

    /// A free track's or bus's mute, solo, level or pan as the person just set it: heard at once (the tool call
    /// that keeps it in the song follows).
    pub(crate) fn free_edit(&mut self, bus: bool, id: &str, f: impl FnOnce(&mut FreeEdit)) {
        let cur = self.free_state(bus, id);
        let e = self.free_edits.entry((bus, id.to_string())).or_insert(cur);
        f(e);
        e.at = started().elapsed().as_secs_f64();
        self.push_free();
    }

    /// A set_track or set_bus call about to go out: its mute, solo, level and pan are heard at once.
    pub(crate) fn live_free(&mut self, tool: &str, args: &serde_json::Value) {
        self.say_not_ready();
        let (bus, id) = match tool {
            "set_track" => (false, args.get("track")),
            "set_bus" => (true, args.get("name")),
            _ => return,
        };
        let Some(id) = id.and_then(|v| v.as_str()).map(String::from) else { return };
        let (b, f, n) = (|k: &str| args.get(k).and_then(|v| v.as_bool()), |k: &str| args.get(k).and_then(|v| v.as_f64()).map(|x| x as f32), args.as_object().map(|o| o.len()).unwrap_or(0));
        if n == 0 || !(b("mute").is_some() || b("solo").is_some() || f("level_db").is_some() || f("pan").is_some()) {
            return;
        }
        self.free_edit(bus, &id, |e| {
            if let Some(x) = b("mute") {
                e.mute = x;
            }
            if let Some(x) = b("solo") {
                e.solo = x;
            }
            if let Some(x) = f("level_db") {
                e.level_db = x;
            }
            if let Some(x) = f("pan") {
                e.pan = x;
            }
        });
    }

    /// A free track's or bus's settings as the song on screen has them, with the person's newer ones on top.
    fn free_state(&self, bus: bool, id: &str) -> FreeEdit {
        if let Some(e) = self.free_edits.get(&(bus, id.to_string())) {
            return *e;
        }
        let tv = self.view.as_ref().and_then(|v| v.tracks.as_ref());
        let shown = if bus {
            tv.and_then(|t| t.buses.iter().find(|b| b.name == id)).map(|b| FreeEdit { mute: b.mute, solo: false, level_db: b.level_db, pan: b.pan, at: 0.0 })
        } else {
            tv.and_then(|t| t.tracks.iter().find(|x| x.id == id)).map(|x| FreeEdit { mute: x.mute, solo: x.solo, level_db: x.level_db, pan: x.pan, at: 0.0 })
        };
        shown.unwrap_or_default()
    }

    /// Sends the engine the gain of each free track and bus now (relative to how the newest mixer has them).
    fn push_free(&mut self) {
        // SJ_NO_LIVE=1: the old way (heard only after the re-render), for timing the difference.
        if std::env::var_os("SJ_NO_LIVE").is_some() {
            return;
        }
        // Settings the song on screen now shows are no longer the person's alone.
        let now = started().elapsed().as_secs_f64();
        let shown: Vec<(bool, String)> = self.free_edits.keys().filter(|(b, id)| {
            let e = self.free_edits[&(*b, id.clone())];
            if now - e.at > 30.0 {
                return true;
            }
            let tv = self.view.as_ref().and_then(|v| v.tracks.as_ref());
            if *b {
                tv.and_then(|t| t.buses.iter().find(|x| &x.name == id)).is_some_and(|x| x.mute == e.mute && x.level_db == e.level_db && x.pan == e.pan)
            } else {
                tv.and_then(|t| t.tracks.iter().find(|x| &x.id == id)).is_some_and(|x| x.mute == e.mute && x.solo == e.solo && x.level_db == e.level_db && x.pan == e.pan)
            }
        }).cloned().collect();
        for k in shown {
            self.free_edits.remove(&k);
        }
        if self.free.is_empty() {
            return;
        }
        let any_solo = self.view.as_ref().and_then(|v| v.tracks.as_ref()).map(|t| t.tracks.iter().any(|x| self.free_state(false, &x.id).solo)).unwrap_or(false);
        let mut g = [[0.0f32; 2]; crate::engine::MAX_FREE];
        for (i, f) in self.free.iter().enumerate().take(crate::engine::MAX_FREE) {
            let e = self.free_state(f.bus, &f.id);
            let heard = !e.mute && (f.bus || !any_solo || e.solo) && self.clip_only().is_none_or(|t| f.bus || t == f.id);
            g[i] = f.gain(heard, e.level_db, e.pan);
        }
        let _ = self.remote.send(Msg::FreeGains(g));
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
        self.push_levels_now();
    }

    /// The saved mix plays while the tracks are made: levels, mutes and edits are heard once they are.
    pub fn quick(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.quick)
    }

    fn say_not_ready(&mut self) {
        if self.quick() {
            self.say("Getting the tracks ready…", false);
        }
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
        self.say_not_ready();
        self.push_levels_now();
    }

    fn push_levels_now(&mut self) {
        let Some(mut view) = self.view.clone() else { return };
        for (i, s) in SOURCES.iter().enumerate() {
            if let Some(e) = self.edits.get(&key_gain(s)) {
                view.gains_db[i] = e.value;
            }
        }
        let (gain, mut audible) = view.levels();
        if self.clip_only().is_some() {
            // Space in the Editor: only the clip it shows is heard.
            audible = [false; SOURCES.len()];
        }
        let group = |i: usize, name: &str| pedal::db_to_lin(self.edits.get(&key_gain(name)).map(|e| e.value).unwrap_or(view.group_db[i]));
        let (drums, master) = (group(0, "drums"), group(1, "master"));
        let (pan, drums_pan) = view.pan_gains();
        let _ = self.remote.send(Msg::Levels { gain, audible, drums, master, pan, drums_pan });
        self.push_free();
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

    /// The delay from hearing the loop to having the playing on the tape: measured from the sound card
    /// when it reports it, else the usual guess.
    pub(crate) fn round_trip(&self) -> f64 {
        self.measured_round_trip().unwrap_or(crate::builder::ROUND_TRIP_S)
    }

    fn measured_round_trip(&self) -> Option<f64> {
        let input = self.input.as_ref()?;
        engine::round_trip_s(self.remote.shared.out_latency_us.load(std::sync::atomic::Ordering::Relaxed), input.latency_us.load(std::sync::atomic::Ordering::Relaxed), self.remote.rate)
    }

    /// When SuperJam plays on the Mac's choice of output and the Mac switches (headphones plugged in, AirPods
    /// connected), the sound moves there without stopping the song; an output that could not open is tried again
    /// once the Mac's choice changes. An output picked in the Sound menu stays.
    fn follow_output(&mut self) {
        if self.out_check.elapsed() < Duration::from_millis(1500) {
            return;
        }
        self.out_check = Instant::now();
        if self.output.is_some() && self.settings.output.is_some() {
            return;
        }
        let Some(now) = engine::default_output_name() else { return };
        if self.out_seen.as_deref() == Some(now.as_str()) {
            return;
        }
        self.out_seen = Some(now.clone());
        if self.output.as_ref().is_some_and(|o| o.device == now) {
            return;
        }
        let core = match &self.output {
            Some(o) => o.take_core(),
            None => self.manual.take(),
        };
        let Some(core) = core else { return };
        self.output = None;
        match engine::try_open_output(core, render::RATE, self.settings.output.as_deref()) {
            Ok(o) => {
                let to = o.device.clone();
                self.output = Some(o);
                self.say(format!("The sound now plays on {to}."), false);
            }
            Err((core, e)) => {
                self.manual = Some(core);
                self.last = Instant::now();
                self.say(format!("No sound: {e:#}"), true);
            }
        }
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
            if has_song {
                ui.menu_button("Versions", |ui| self.versions_items(ui));
            }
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
            // Sounds from the shared library play only on a Mac that has that library: copying them in makes the
            // project whole, to send to someone. Shown only when the song plays such a sound.
            let borrowed = self.view.as_ref().and_then(|v| v.tracks.as_ref()).map(|tv| library_sounds(&tv.tracks)).unwrap_or(0);
            if borrowed > 0
                && ui
                    .add_enabled(!self.busy(), egui::Button::new("Gather sounds"))
                    .on_hover_text(format!("The song plays {borrowed} sound{} from your sound library. This copies {} into the project, so it plays the same on another Mac.", if borrowed == 1 { "" } else { "s" }, if borrowed == 1 { "it" } else { "them" }))
                    .clicked()
            {
                self.call_undo("gather_sounds", json!({}), "Copied the library sounds into the project: it plays the same on another Mac now.", None);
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
            0..=3 => widgets::meter(ui, self.meter, 46.0),
            _ => widgets::level_dot(ui, self.meter),
        }
        .on_hover_text("How loud the sound coming out is: green is fine, yellow is loud, red is too loud. Empty while nothing plays.");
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
                let clip = self.clip_play_label();
                let (text, tip) = match &looping {
                    _ if clip.is_some() => (RichText::new(clip.unwrap_or_default()).color(BRAND).strong(), "Space in the Editor plays the clip it shows, round its bars. Space stops."),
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
        let tip = if live { "How loud your instrument is coming in." } else { "How loud your instrument is coming in. Empty while Listen is off." };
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
                        // The Jam hint belongs with the Jam panel or an empty project; a song (band parts or tracks)
                        // gets a quiet line.
                        let song = self.view.as_ref().is_some_and(|v| v.song.is_some() || v.tracks.as_ref().is_some_and(|t| !t.tracks.is_empty()));
                        if self.jam_front || !song {
                            ui.label(RichText::new("Play something and press K to keep it. Your agent can do anything here too: just ask it.").weak());
                        }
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
        .map(|(_, s)| view.tracks.as_ref().and_then(|t| t.lane_names.get(*s)).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| target_title(s).to_lowercase()))
        .collect();
    if muted.is_empty() {
        "Everything can be heard again.".to_string()
    } else {
        format!("The solo is off. Everything can be heard except what is muted: {}.", muted.join(", "))
    }
}

/// Whether a text field (a name, chords, a number being typed) has the keyboard.
fn typing_now(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|f| egui::text_edit::TextEditState::load(ctx, f).is_some())
}

/// When the window started, for timing the person's edits.
fn started() -> &'static std::time::Instant {
    static T: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T.get_or_init(std::time::Instant::now)
}

/// How many different sounds from the shared library the tracks play (as the track's sound or a clip's).
fn library_sounds(tracks: &[::song::tracks::Track]) -> usize {
    let mut v: Vec<&str> = tracks
        .iter()
        .flat_map(|t| std::iter::once(t.sound.as_str()).chain(t.parts.values().flatten().filter_map(|c| match c {
            ::song::tracks::Clip::Notes(n) => Some(n.sound.as_str()),
            _ => None,
        })))
        .map(str::trim)
        .filter(|s| ::song::library::is_lib(s))
        .collect();
    v.sort();
    v.dedup();
    v.len()
}
