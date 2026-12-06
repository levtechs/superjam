//! Free tracks in the window: one row per track under the band lanes of the Song tab (a cell per part showing
//! its notes, recordings and moving settings), and their strips in the Mixer. Every change goes through the
//! same tools an agent calls (`add_track`, `set_track`, `set_clip`, ...), as the person. See `docs/song-v2.md`.

use super::St;
use crate::builder::{SongView, View};
use crate::widgets::{BRAND, dim};
use egui::{Color32, RichText, Stroke, Ui, vec2};
use serde_json::{Value, json};
use song::tracks::{Bus, Clip, Key, Track};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What the window needs of one part to place a track's clips in it.
#[derive(Clone, Debug, Default)]
pub struct SecInfo {
    pub bars: u32,
    /// Quarter beats in a bar.
    pub bar_q: f64,
    pub tempo: f64,
}

impl SecInfo {
    pub fn ticks(&self) -> i64 {
        (self.bars as f64 * self.bar_q * song::TPQ as f64).round() as i64
    }
    pub fn bar_ticks(&self) -> i64 {
        (self.bar_q * song::TPQ as f64).round() as i64
    }
}

/// A sound a track can play: what `sound` is set to, how to show it, and a kit's rows.
#[derive(Clone, Debug, Default)]
pub struct Sound {
    pub name: String,
    pub label: String,
    pub rows: Vec<String>,
}

/// The free tracks of the song as the window draws them, worked out once per song version.
#[derive(Clone, Default)]
pub struct TracksView {
    pub rev: u64,
    pub tracks: Vec<Track>,
    pub buses: Vec<Bus>,
    pub secs: BTreeMap<String, SecInfo>,
    pub sounds: Vec<Sound>,
    /// The agent's waiting changes as a tree, when there are some and they could be read.
    pub review: Option<Vec<super::review::ReviewNode>>,
    /// The project folder (for the project's own kits and samplers).
    pub dir: std::path::PathBuf,
    /// Names given to the band's lanes ("drums" -> "Beat"); a lane not here keeps its own name.
    pub lane_names: BTreeMap<String, String>,
    /// The recorded playing in the band rows, as the song has it.
    pub takes: Vec<TakeInfo>,
    /// The waveform of every recording the song plays (takes and audio clips), by its file as written.
    pub waves: BTreeMap<String, Arc<Wave>>,
}

/// A take of recorded playing in a band row, with what is needed to move and trim it.
#[derive(Clone, Debug)]
pub struct TakeInfo {
    pub section: String,
    pub take: song::Take,
    /// The section's tempo and one bar in seconds.
    pub tempo: f64,
    pub bar_s: f64,
}

/// The loudness of a recording over time: the peak of each 1/`WAVE_HZ` second, and its length in seconds.
#[derive(Clone, Debug, Default)]
pub struct Wave {
    pub peaks: Vec<f32>,
    pub top: f32,
    pub len_s: f64,
}

pub const WAVE_HZ: f64 = 200.0;

impl Wave {
    pub fn from_samples(x: &[f32], rate: u32) -> Wave {
        let w = ((rate as f64 / WAVE_HZ) as usize).max(1);
        let peaks: Vec<f32> = x.chunks(w).map(|c| c.iter().fold(0.0f32, |m, v| m.max(v.abs()))).collect();
        let top = peaks.iter().fold(0.0f32, |m, v| m.max(*v)).max(1e-4);
        Wave { peaks, top, len_s: x.len() as f64 / rate.max(1) as f64 }
    }

    /// The loudest point between two times in the file, 0..1 of the recording's loudest.
    pub fn peak(&self, a_s: f64, b_s: f64) -> f32 {
        if b_s <= 0.0 || a_s >= self.len_s {
            return 0.0;
        }
        let a = (a_s.max(0.0) * WAVE_HZ) as usize;
        let b = ((b_s * WAVE_HZ) as usize).max(a + 1).min(self.peaks.len());
        self.peaks.get(a..b).map(|w| w.iter().fold(0.0f32, |m, v| m.max(*v))).unwrap_or(0.0) / self.top
    }
}

thread_local! {
    static WAVES: std::cell::RefCell<BTreeMap<std::path::PathBuf, (String, Arc<Wave>)>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// The waveform of one file, read once while the file stays the same. Run on the builder thread.
fn wave_of(path: &std::path::Path) -> Option<Arc<Wave>> {
    let stamp = std::fs::metadata(path).ok().map(|m| format!("{:?}{}", m.modified().ok(), m.len()))?;
    if let Some(w) = WAVES.with(|c| c.borrow().get(path).filter(|(s, _)| *s == stamp).map(|(_, w)| w.clone())) {
        return Some(w);
    }
    let snd = kit::sound_file::read(path).ok()?;
    let w = Arc::new(Wave::from_samples(&snd.mono(), snd.rate));
    WAVES.with(|c| c.borrow_mut().insert(path.to_path_buf(), (stamp, w.clone())));
    Some(w)
}

/// Where a kit row comes in its kit: the order of the kit's own file for the built-in kits (the list of rows
/// arrives sorted by name), and drums-first for the others.
pub fn kit_rank(sound: &str, row: &str) -> usize {
    let list: &[&str] = match sound {
        "kit:naked-drums" => &sj::track_check::NAKED_ROWS,
        "kit:club" => &sj::track_check::CLUB_ROWS,
        _ => &["kick", "snare", "clap", "rim", "snap", "hat", "open-hat", "shaker", "ride", "crash", "tom"],
    };
    if let Some(i) = list.iter().position(|x| *x == row) {
        return i;
    }
    list.iter().position(|x| row.starts_with(x)).map(|i| i + list.len()).unwrap_or(usize::MAX / 2)
}

/// The rows the editor shows before anything is written: the plain drum rows the kit has, else its first four.
pub fn core_rows(rows: &[String]) -> Vec<String> {
    let core: Vec<String> = ["kick", "snare", "clap", "hat", "open-hat"].iter().filter(|c| rows.iter().any(|r| r == *c)).map(|c| c.to_string()).collect();
    if core.is_empty() { rows.iter().take(4).cloned().collect() } else { core }
}

impl TracksView {
    pub fn track(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    /// The named rows a track plays: its kit's rows in the kit's own order (kick first), then any other row
    /// its notes use.
    pub fn rows_of(&self, t: &Track) -> Vec<String> {
        let mut rows: Vec<String> = self.sounds.iter().find(|s| s.name == t.sound).map(|s| s.rows.clone()).unwrap_or_default();
        rows.sort_by_key(|r| kit_rank(&t.sound, r));
        for clips in t.parts.values() {
            for c in clips {
                if let Clip::Notes(n) = c {
                    for note in &n.notes {
                        if let Key::Row(r) = &note.key {
                            if !rows.contains(r) {
                                rows.push(r.clone());
                            }
                        }
                    }
                }
            }
        }
        rows
    }

    /// True when the track plays named rows (a kit) rather than pitches.
    pub fn is_kit(&self, t: &Track) -> bool {
        t.sound.starts_with("kit:") || t.parts.values().flatten().any(|c| matches!(c, Clip::Notes(n) if n.notes.iter().any(|x| matches!(x.key, Key::Row(_)))))
    }

    pub fn sound_label(&self, name: &str) -> String {
        if name.is_empty() {
            return "no sound".into();
        }
        self.sounds.iter().find(|s| s.name == name).map(|s| s.label.clone()).unwrap_or_else(|| name.trim_start_matches("custom:").to_string())
    }
}

thread_local! {
    static CACHE: std::cell::RefCell<Option<(String, Arc<TracksView>)>> = const { std::cell::RefCell::new(None) };
}

/// The free tracks of `song` for the window (None when there is no song). Run on the builder thread.
pub fn view_for(ctx: &mut sj::ctx::Ctx, song: Option<&song::Song>, draft: bool) -> Option<Arc<TracksView>> {
    let song = song?;
    let dir = ctx.session.dir.clone();
    let draft_stamp = if draft { std::fs::metadata(song::draft::path(&dir)).and_then(|m| m.modified()).map(|t| format!("{t:?}")).unwrap_or_default() } else { String::new() };
    let lib_stamp = std::fs::metadata(song::tracks::Library::path(&dir)).and_then(|m| m.modified()).map(|t| format!("{t:?}")).unwrap_or_default();
    let key = format!("{}|{}|{draft}|{draft_stamp}|{lib_stamp}", dir.display(), song.rev);
    if let Some(v) = CACHE.with(|c| c.borrow().as_ref().filter(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
        return Some(v);
    }
    let secs = song.sections.iter().map(|s| (s.id.clone(), SecInfo { bars: s.bars, bar_q: s.meter[0] as f64 * 4.0 / s.meter[1].max(1) as f64, tempo: s.tempo })).collect();
    let mut sounds = vec![];
    let out = sj::tools::call(ctx, "list_sounds", &json!({}), Some("window".to_string()));
    if !out.is_error {
        if let Some(d) = &out.data {
            sounds = parse_sounds(d);
        }
    }
    if sounds.is_empty() {
        // Before the sound list exists: the built-in instruments and this project's own.
        sounds = super::song::lane_instruments("keys", &dir).into_iter().map(|(n, about)| Sound { label: super::song::sound_label(&n, &about), name: n, rows: vec![] }).collect();
    }
    let lib = song::tracks::Library::load(&dir);
    for (id, k) in &lib.kits {
        let name = format!("kit:{id}");
        if !sounds.iter().any(|s| s.name == name) {
            sounds.push(Sound { label: format!("{id} (kit)"), name, rows: k.rows.keys().cloned().collect() });
        }
    }
    for id in lib.samplers.keys() {
        let name = format!("sampler:{id}");
        if !sounds.iter().any(|s| s.name == name) {
            sounds.push(Sound { label: format!("{id} (sampler)"), name, rows: vec![] });
        }
    }
    let review = if draft {
        let out = sj::tools::call(ctx, "review_draft", &json!({}), Some("window".to_string()));
        if out.is_error { None } else { out.data.as_ref().map(super::review::parse_review).filter(|v| !v.is_empty()) }
    } else {
        None
    };
    let mut takes = vec![];
    let mut waves = BTreeMap::new();
    for sec in &song.sections {
        for t in &sec.takes {
            takes.push(TakeInfo { section: sec.id.clone(), take: t.clone(), tempo: sec.tempo, bar_s: sec.bar_ticks() as f64 * sec.tick_s() });
            if !waves.contains_key(&t.file) {
                if let Some(w) = wave_of(&song::takes::resolve(Some(&dir), &t.file)) {
                    waves.insert(t.file.clone(), w);
                }
            }
        }
    }
    for c in song.tracks.iter().flat_map(|t| t.parts.values()).flatten() {
        if let Clip::Audio(a) = c {
            if !waves.contains_key(&a.file) {
                if let Some(w) = wave_of(&song::takes::resolve(Some(&dir), &a.file)) {
                    waves.insert(a.file.clone(), w);
                }
            }
        }
    }
    let v = Arc::new(TracksView { rev: song.rev, tracks: song.tracks.clone(), buses: song.buses.clone(), secs, sounds, review, dir: ctx.session.dir.clone(), lane_names: song.lane_names.clone(), takes, waves });
    CACHE.with(|c| *c.borrow_mut() = Some((key, v.clone())));
    Some(v)
}

/// Reads the answer of `list_sounds` loosely: lists of names or of objects with a name or id, by kind.
pub fn parse_sounds(d: &Value) -> Vec<Sound> {
    let mut out: Vec<Sound> = vec![];
    let Some(obj) = d.as_object() else { return out };
    for (kind, list) in obj {
        let Some(items) = list.as_array() else { continue };
        let prefix = if kind.contains("kit") {
            "kit:"
        } else if kind.contains("sampler") {
            "sampler:"
        } else if kind.contains("custom") {
            "custom:"
        } else {
            ""
        };
        for it in items {
            let field = |k: &str| it.get(k).and_then(|x| x.as_str()).map(|s| s.to_string());
            let Some(raw) = it.as_str().map(|s| s.to_string()).or_else(|| field("sound")).or_else(|| field("name")).or_else(|| field("id")) else { continue };
            let name = if prefix.is_empty() || raw.contains(':') { raw.clone() } else { format!("{prefix}{raw}") };
            let rows: Vec<String> = match it.get("rows") {
                Some(Value::Array(a)) => a.iter().filter_map(|r| r.as_str().map(|s| s.to_string()).or_else(|| r.get("name").and_then(|x| x.as_str()).map(|s| s.to_string()))).collect(),
                Some(Value::Object(m)) => m.keys().cloned().collect(),
                _ => vec![],
            };
            let title = field("title").or_else(|| field("label")).unwrap_or_else(|| {
                let bare = name.split_once(':').map(|x| x.1).unwrap_or(&name).to_string();
                match prefix {
                    "kit:" => format!("{} (drum kit)", super::song::cap_first(&bare.replace(['-', '_'], " "))),
                    "sampler:" => format!("{} (sampler)", super::song::cap_first(&bare.replace(['-', '_'], " "))),
                    _ => super::song::inst_title(&bare),
                }
            });
            if !out.iter().any(|s| s.name == name) {
                out.push(Sound { name, label: title, rows });
            }
        }
    }
    out
}

/// The band lane a track was made from ("Change its notes"), if it was: it plays that lane's role and
/// its clips carry the lane's name ("drums-verse"). Such a track is drawn where the band row was, in its colour.
pub fn from_lane(t: &Track) -> Option<&'static str> {
    let lane = song::model::BAND_LANES.iter().find(|l| **l == t.role)?;
    let prefix = format!("{lane}-");
    t.parts.values().flatten().any(|c| match c {
        Clip::Notes(n) => n.id.starts_with(&prefix),
        // A voice lane made into a track carries its takes as audio clips.
        Clip::Audio(a) => *lane == "voice" && a.id.starts_with("take-"),
    })
    .then_some(*lane)
}

/// A track's colour: its own, else its band lane's (a track made from one), else one picked from its name.
pub fn track_colour(t: &Track) -> Color32 {
    if let Some(hex) = t.color.strip_prefix('#').filter(|h| h.len() == 6) {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    if let Some(lane) = from_lane(t) {
        return crate::widgets::target_colour(lane);
    }
    const PALETTE: [Color32; 8] = [
        Color32::from_rgb(110, 170, 255),
        Color32::from_rgb(120, 210, 150),
        Color32::from_rgb(230, 150, 220),
        Color32::from_rgb(240, 200, 90),
        Color32::from_rgb(140, 220, 230),
        Color32::from_rgb(250, 140, 120),
        Color32::from_rgb(180, 160, 250),
        Color32::from_rgb(200, 220, 110),
    ];
    let h = t.name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    PALETTE[(h % PALETTE.len() as u32) as usize]
}

pub const COLOURS: [(&str, &str); 8] = [("blue", "#6eaaff"), ("green", "#78d296"), ("pink", "#e696dc"), ("yellow", "#f0c85a"), ("cyan", "#8cdce6"), ("red", "#fa8c78"), ("violet", "#b4a0fa"), ("lime", "#c8dc6e")];

/// Length of an audio clip in ticks at a section's tempo.
pub fn audio_ticks(a: &song::tracks::AudioClip, sec: &SecInfo, file_s: Option<f64>) -> i64 {
    let secs = a.len_s.or(file_s.map(|f| (f - a.src_start_s).max(0.0)));
    match (secs, a.loop_bars) {
        (_, Some(bars)) => (bars * sec.bar_q * song::TPQ as f64) as i64,
        (Some(s), _) => {
            // Stretched to the section's tempo when it was played at another; else it plays as it is.
            let speed = a.speed.map(|[a, b]| ((a + b) / 2.0).max(0.05) as f64).unwrap_or(1.0);
            let beats = match a.played_bpm {
                Some(bpm) => s * bpm / 60.0,
                None => s * sec.tempo / 60.0 / speed,
            };
            (beats * song::TPQ as f64) as i64
        }
        _ => sec.ticks() - a.at,
    }
}

/// Where the Song timeline's lanes are: the left and right edge of the lanes, the time at the left and the zoom.
#[derive(Clone, Copy)]
pub struct Geom {
    pub left: f32,
    pub right: f32,
    pub left_s: f64,
    pub pps: f32,
    /// Where the playhead is, in seconds.
    pub play_s: f64,
    /// One row's height.
    pub row_h: f32,
}

pub const GEOM_ID: &str = "song-tl-geom";

/// What the person is doing with the tracks: the editor, the review ticks, the new-track form.
#[derive(Default)]
pub struct TracksUi {
    pub editor: Option<super::editor::Editor>,
    pub review_open: bool,
    pub ticks: BTreeMap<String, bool>,
    /// The draft the ticks were made for.
    pub ticks_for: u64,
    add_name: String,
    pub(super) rename: String,
    /// Band parts the person brought back with "+ Track" while they are still empty (this session only).
    pub band_shown: std::collections::BTreeSet<String>,
    /// What a sound file dropped now would go to: the track (and row or key) under the pointer this frame.
    pub under_ptr: Option<(String, FileTo)>,
    /// A track the person just added, by name: the editor opens on it once it is there.
    pub open_new: Option<String>,
    /// The song's earlier versions (number, what changed, when), read for this version of the song.
    versions: Option<(u64, Vec<(u64, String, Option<std::time::SystemTime>)>)>,
}

/// Where a sound file goes in a track.
#[derive(Clone, Debug, PartialEq)]
pub enum FileTo {
    /// It replaces the sound of this kit row.
    Row(String),
    /// It becomes a new kit row, named from the file.
    NewRow,
    /// It becomes a zone of the track's sampler, from this key (or the note in its name, or middle C).
    Zone(Option<u8>),
}

/// The name a sound file is shown by: "sounds/drums-1d9502c0.wav" -> "drums". Files copied into a project
/// get "-" and eight hex digits added to keep them apart; that and the folder and extension are not his.
pub fn sound_name(file: &str) -> String {
    // A file in the shared library's store is named by its content: show the name it was brought in with.
    let label;
    let file = if file.starts_with(::song::library::STORE) {
        label = ::song::library::store_label(file);
        label.as_str()
    } else {
        file
    };
    let stem = std::path::Path::new(file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    match stem.rsplit_once('-') {
        Some((head, tail)) if !head.is_empty() && tail.len() == 8 && tail.chars().all(|c| c.is_ascii_hexdigit()) => head.to_string(),
        _ => stem,
    }
}

/// "Kick 01.wav" -> "kick-01", not one of `taken`.
pub fn row_name(path: &std::path::Path, taken: &[String]) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("sound");
    let mut name: String = stem.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    while name.contains("--") {
        name = name.replace("--", "-");
    }
    let base = match name.trim_matches('-') {
        "" => "sound".to_string(),
        b => b.to_string(),
    };
    let mut name = base.clone();
    let mut n = 2;
    while taken.contains(&name) {
        name = format!("{base}-{n}");
        n += 1;
    }
    name
}

/// The project kit or sampler a track's own sounds go into: its name as an id, not one already used.
fn own_id(t: &Track, taken: &[String]) -> String {
    row_name(std::path::Path::new(&format!("{}.x", t.name)), taken)
}

impl St {
    /// A change to the free tracks, made as the person: said in `say`, taken back by Undo as `label`.
    pub(crate) fn track_call(&mut self, name: &str, args: Value, say: impl Into<String>, label: impl Into<String>) {
        self.call_with(name, args, super::Pending { say: Some(say.into()), undo: Some((label.into(), None)) });
    }

    /// The free tracks' rows on the Song tab, lined up with the section tabs above and carrying on its list
    /// of rows (`above` band rows come first). The caller holds them in its scrolling list.
    /// `skip`: tracks already drawn among the band rows (made from a band lane, in its place).
    pub(super) fn track_rows(&mut self, ui: &mut Ui, view: &View, song: &SongView, above: usize, g: &Geom, skip: &[usize]) {
        let Some(tv) = view.tracks.clone().filter(|t| !t.tracks.is_empty()) else {
            if above == 0 {
                ui.label(RichText::new("Nothing plays yet. Add a track with + Track below, or ask your agent.").weak());
            }
            return;
        };
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut k = above;
        for i in (0..tv.tracks.len()).filter(|i| !skip.contains(i)) {
            self.track_row(ui, view, song, &tv, i, k, Some(*g));
            k += 1;
        }
    }

    /// "+ Track": a new empty track, a hidden band part brought back, or a whole lineup.
    pub(super) fn add_track_menu(&mut self, ui: &mut Ui, tv: Option<&TracksView>, hidden: &[&str]) {
        let stay = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        egui::containers::menu::MenuButton::new("+ Track").config(stay).ui(ui, |ui| {
            ui.set_min_width(260.0);
            ui.label(RichText::new("A new track, empty: write its notes or have your agent fill it.").weak().small());
            // With no name typed it is called "Track 1" (or the next free number); the name can be changed later.
            let names: Vec<String> = tv.map(|t| t.tracks.iter().map(|x| x.name.clone()).collect()).unwrap_or_default();
            let fallback = default_track_name(&names);
            let r = ui.add(egui::TextEdit::singleline(&mut self.tracks_ui.add_name).hint_text(format!("{fallback}, or a name like Pad")).desired_width(240.0));
            let typed = self.tracks_ui.add_name.trim().to_string();
            let name = if typed.is_empty() { fallback } else { typed };
            let taken = names.iter().any(|x| x.eq_ignore_ascii_case(&name));
            if taken {
                ui.label(RichText::new("There is already a track with that name.").color(crate::widgets::BAD).small());
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(!taken, egui::Button::new("Add the track")).clicked() || (enter && !taken) {
                // Its sound is picked in the Editor, which opens on it next.
                self.track_call("add_track", json!({ "name": name }), format!("Added the track {name}. Pick its sound in the Editor, then click to write a note."), format!("adding the track {name}"));
                self.tracks_ui.open_new = Some(name.clone());
                self.tracks_ui.add_name.clear();
                ui.close();
            }
            if !hidden.is_empty() {
                ui.separator();
                ui.label(RichText::new("Band part: plays what you and the jam write for it").weak().small());
                ui.horizontal_wrapped(|ui| {
                    for p in hidden {
                        if ui.button(super::song::cap_first(p)).clicked() {
                            self.tracks_ui.band_shown.insert(p.to_string());
                            self.say(format!("{} is back on the list.", super::song::cap_first(p)), false);
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            ui.label(RichText::new("Start from a lineup: a set of empty tracks with their sounds").weak().small());
            ui.horizontal_wrapped(|ui| {
                for l in song::lineups::lineups() {
                    let names: Vec<&str> = l.tracks.iter().map(|t| t.0).collect();
                    let have = tv.map(|t| names.iter().filter(|n| t.tracks.iter().any(|x| x.name.eq_ignore_ascii_case(n))).count()).unwrap_or(0);
                    let b = ui.add_enabled(have < names.len(), egui::Button::new(l.name)).on_hover_text(names.join(", "));
                    if b.clicked() {
                        self.track_call(
                            "add_lineup",
                            json!({ "lineup": l.id }),
                            format!("Added the {} lineup. Double-click a track in a part to write its notes.", l.name),
                            format!("adding the {} lineup", l.name),
                        );
                        ui.close();
                    }
                }
            });
        });
    }

    /// One free track's row; `stripe` is its place in the whole list (for the alternating shade).
    pub(super) fn track_row(&mut self, ui: &mut Ui, view: &View, song: &SongView, tv: &Arc<TracksView>, i: usize, stripe: usize, geom: Option<Geom>) {
        let t = &tv.tracks[i];
        let row_h = geom.map(|g| g.row_h).unwrap_or(super::song::ROW_DEFAULT);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), egui::Sense::hover());
        self.keep_in_sight(ui, rect, &t.id);
        if !ui.is_rect_visible(rect) {
            return;
        }
        let v = ui.visuals().clone();
        let total = song.total_s.max(0.1);
        let g = geom.unwrap_or(Geom { left: rect.left() + 92.0, right: rect.right(), left_s: 0.0, pps: (rect.width() - 92.0).max(1.0) / total as f32, play_s: 0.0, row_h });
        let lanes = egui::Rect::from_min_max(egui::pos2(g.left, rect.top()), egui::pos2(g.right.min(rect.right()), rect.bottom()));
        let label = egui::Rect::from_min_max(rect.min, egui::pos2(lanes.left(), rect.bottom()));
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, if stripe % 2 == 0 { v.extreme_bg_color } else { v.extreme_bg_color.gamma_multiply(0.9) });
        p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, v.faint_bg_color));
        let colour = track_colour(t);
        let soloing = tv.tracks.iter().any(|x| x.solo);
        let quiet = t.mute || (soloing && !t.solo);
        p.rect_filled(egui::Rect::from_min_size(label.min + vec2(2.0, 4.0), vec2(4.0, row_h - 8.0)), 1.0, colour);
        let name_r = egui::Rect::from_min_max(label.min + vec2(10.0, 0.0), egui::pos2(label.right() - 44.0, label.bottom()));
        // What the last play of the whole song found wrong with this track (a sound that is missing, ...).
        let trouble = track_trouble(&view.track_notes, &t.name);
        let mut name_txt = t.name.clone();
        let mut name_col = if quiet { v.weak_text_color() } else { colour };
        if let Some((silent, _)) = &trouble {
            name_txt = if *silent { format!("! {}  no sound", t.name) } else { format!("! {}", t.name) };
            name_col = v.warn_fg_color;
        }
        p.with_clip_rect(name_r).text(name_r.left_center(), egui::Align2::LEFT_CENTER, &name_txt, egui::FontId::proportional(11.5), name_col);
        let mut tip = format!("{}: {}{}. Right-click for its sound, name, colour and place; double-click a part to write its notes.", t.name, tv.sound_label(&t.sound), if t.role.is_empty() { String::new() } else { format!(", plays the {}", t.role) });
        if let Some((_, words)) = &trouble {
            tip = format!("{words}\n\n{tip}");
        }
        let name_resp = ui.interact(name_r, ui.id().with(("track-name", &t.id)), egui::Sense::click()).on_hover_text(tip);
        let row_key = format!("track:{}", t.id);
        if name_resp.clicked() {
            super::song::select_row(ui.ctx(), &row_key);
        }
        if super::song::row_selected(ui.ctx(), &row_key) {
            p.rect_stroke(name_r.expand2(vec2(4.0, -3.0)), 3.0, Stroke::new(1.0, colour), egui::StrokeKind::Inside);
        }
        let sr = egui::Rect::from_center_size(egui::pos2(label.right() - 12.0, rect.center().y), vec2(18.0, 16.0));
        let mr = sr.translate(vec2(-21.0, 0.0));
        let (id, name) = (t.id.clone(), t.name.clone());
        if ui.put(mr, egui::Button::selectable(t.mute, RichText::new("M").small())).on_hover_text(format!("Mute: silence {name}. Click again to bring it back.")).clicked() {
            let on = !t.mute;
            self.free_edit(false, &id, |e| e.mute = on);
            self.track_call("set_track", json!({ "track": id, "mute": on }), if on { format!("Muted: {name}.") } else { format!("Back: {name}.") }, format!("muting {name}"));
        }
        if ui.put(sr, egui::Button::selectable(t.solo, RichText::new("S").small())).on_hover_text(format!("Solo: hear only {name} (and other soloed tracks). Click again to hear everything.")).clicked() {
            let on = !t.solo;
            self.free_edit(false, &id, |e| e.solo = on);
            self.track_call("set_track", json!({ "track": id, "solo": on }), if on { format!("Only {name} (and other soloed tracks) can be heard.") } else { format!("{name} is not soloed any more.") }, format!("soloing {name}"));
        }
        // The cells: one per part in playing order.
        let lp = ui.painter_at(lanes);
        let x_of = |s: f64| lanes.left() + ((s - g.left_s) as f32) * g.pps;
        let alpha = if quiet { 0.35 } else { 1.0 };
        let is_kit = tv.is_kit(t);
        let rows = if is_kit { tv.rows_of(t) } else { vec![] };
        let (lo, hi) = t.parts.values().flatten().filter_map(|c| if let Clip::Notes(n) = c { Some(n) } else { None }).flat_map(|n| n.notes.iter()).fold((127u8, 0u8), |m, n| match n.key {
            Key::Pitch(k) => (m.0.min(k), m.1.max(k)),
            _ => m,
        });
        let range = (hi.saturating_sub(lo)).max(6) as f32;
        let mut cells: Vec<(egui::Rect, String)> = vec![];
        let mut spans: Vec<super::song::Span> = vec![];
        let mut waves = vec![];
        for s in &song.sections {
            let (x0, x1) = (x_of(s.start_s), x_of(s.start_s + s.dur_s));
            if x1 < lanes.left() || x0 > lanes.right() {
                continue;
            }
            let cell = egui::Rect::from_min_max(egui::pos2(x0 + 1.0, rect.top() + 2.0), egui::pos2(x1 - 1.0, rect.bottom() - 2.0));
            cells.push((cell, s.id.clone()));
            let clips = t.parts.get(&s.id).map(|c| c.as_slice()).unwrap_or(&[]);
            let curves = t.curves.get(&s.id).map(|c| c.as_slice()).unwrap_or(&[]);
            let editing = self.editor_open().is_some_and(|e| e.track == t.id && e.section == s.id);
            lp.rect_filled(cell, 2.0, if clips.is_empty() && curves.is_empty() { Color32::from_white_alpha(4) } else { dim(colour, 0.10 * alpha) });
            if editing {
                lp.rect_stroke(cell, 2.0, Stroke::new(1.5, BRAND), egui::StrokeKind::Inside);
            }
            let Some(info) = tv.secs.get(&s.id) else { continue };
            let ticks = info.ticks().max(1) as f32;
            let tx = |tick: i64| cell.left() + (tick as f32 / ticks) * cell.width();
            let cp = lp.with_clip_rect(cell);
            for c in clips {
                match c {
                    Clip::Notes(n) => {
                        for note in &n.notes {
                            let y = match &note.key {
                                Key::Pitch(k) => cell.bottom() - 3.0 - ((k.saturating_sub(lo)) as f32 / range) * (cell.height() - 6.0),
                                Key::Row(r) => {
                                    let k = rows.iter().position(|x| x == r).unwrap_or(0) as f32;
                                    cell.top() + 3.0 + (k + 0.5) / rows.len().max(1) as f32 * (cell.height() - 6.0)
                                }
                            };
                            let (xa, xb) = (tx(note.at), tx(note.at + note.len));
                            let a = (0.45 + 0.55 * note.vel as f32 / 127.0) * alpha;
                            if is_kit {
                                cp.line_segment([egui::pos2(xa, y - 2.0), egui::pos2(xa, y + 2.0)], Stroke::new(1.2, dim(colour, a)));
                            } else {
                                cp.line_segment([egui::pos2(xa, y), egui::pos2(xb.max(xa + 1.5), y)], Stroke::new(1.6, dim(colour, a)));
                            }
                        }
                    }
                    Clip::Audio(a) => {
                        // Drawn, moved and trimmed with the band rows' recordings (below).
                        let wave = tv.waves.get(&a.file).cloned();
                        let file_s = wave.as_ref().map(|w| w.len_s).unwrap_or(a.src_start_s + a.len_s.unwrap_or(4.0));
                        spans.push(super::song::clip_span(&t.id, &s.id, a, info, s.start_s, file_s));
                        waves.push(wave);
                    }
                }
            }
            for cv in curves {
                let (mn, mx) = cv.points.iter().map(|p| p.value).chain(cv.lfos.iter().flat_map(|l| [l.lo, l.hi])).fold((f32::MAX, f32::MIN), |m, v| (m.0.min(v), m.1.max(v)));
                let span = (mx - mn).max(1e-6);
                let y = |val: f32| if mx - mn < 1e-6 { cell.center().y } else { cell.bottom() - 3.0 - (val - mn) / span * (cell.height() - 6.0) };
                let mut pts: Vec<egui::Pos2> = vec![];
                for (k, pt) in cv.points.iter().enumerate() {
                    if let (Some(prev), Some(last)) = (k.checked_sub(1).map(|j| cv.points[j]), pts.last().copied()) {
                        if prev.shape == song::tracks::Shape::Step {
                            pts.push(egui::pos2(tx(pt.at), last.y));
                        }
                    }
                    pts.push(egui::pos2(tx(pt.at), y(pt.value)));
                }
                if pts.len() == 1 {
                    pts.push(egui::pos2(cell.right(), pts[0].y));
                }
                if !cv.lfos.is_empty() {
                    // A wobble: read the curve every pixel across the cell.
                    pts = (0..=cell.width() as usize)
                        .filter_map(|k| {
                            let x = cell.left() + k as f32;
                            cv.value_at(((x - cell.left()) / cell.width() * ticks) as f64).map(|val| egui::pos2(x, y(val)))
                        })
                        .collect();
                }
                cp.add(egui::Shape::line(pts, Stroke::new(1.0, Color32::from_white_alpha((150.0 * alpha) as u8))));
            }
        }
        // Parts still being made: dimmed, so the ready ones stand out as the song fills in.
        if let Some(ready) = view.ready {
            let x = x_of(ready as f64 / view.rate.max(1) as f64).max(lanes.left());
            if x < lanes.right() {
                lp.rect_filled(egui::Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(lanes.right(), rect.bottom())), 0.0, Color32::from_black_alpha(110));
            }
        }
        let px = x_of(g.play_s);
        if px >= lanes.left() && px <= lanes.right() {
            lp.line_segment([egui::pos2(px, rect.top()), egui::pos2(px, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
        }
        let cells_resp = ui.interact(lanes, ui.id().with(("track-cells", &t.id)), egui::Sense::click());
        let on_piece = self.pieces(ui, lanes, (rect.top() + 4.0, rect.bottom() - 4.0), &g, &spans, &waves, colour, quiet, "");
        if ui.rect_contains_pointer(name_resp.rect.union(lanes)) {
            // A sound file dropped on the row goes into its kit or sampler.
            let to = if view.tracks.as_ref().is_some_and(|tv| tv.is_kit(t)) { FileTo::NewRow } else { FileTo::Zone(None) };
            self.tracks_ui.under_ptr = Some((t.id.clone(), to));
        }
        let hover_cell = cells_resp.hover_pos().and_then(|p| cells.iter().find(|(r, _)| r.contains(p)).map(|c| c.1.clone()));
        if let Some(sec) = &hover_cell {
            let what = summary(t, sec);
            cells_resp.clone().on_hover_text(format!("{} in {}: {what}. Double-click to write its notes.", t.name, super::song::section_label(view, sec)));
            // An empty part says how to start, right where the pointer is.
            if t.parts.get(sec).is_none_or(|c| c.is_empty()) && t.curves.get(sec).is_none_or(|c| c.is_empty()) {
                if let Some((cell, _)) = cells.iter().find(|(_, s)| s == sec) {
                    empty_hint(&lp, *cell, v.weak_text_color());
                }
            }
        }
        if cells_resp.clicked() && !on_piece {
            match hover_cell.clone().filter(|sec| second_click(ui, &cells_resp, &format!("{}/{sec}", t.id))) {
                // A double-click opens the editor and leaves the playhead where it was.
                Some(sec) => {
                    self.cell_seek_back(ui.ctx());
                    self.open_editor(&t.id, &sec);
                }
                // One click moves the playhead there.
                None => {
                    if let Some(p) = cells_resp.interact_pointer_pos() {
                        self.cell_seek(ui.ctx(), g.left_s + ((p.x - lanes.left()) / g.pps.max(1e-3)) as f64);
                    }
                }
            }
        }
        // The track's own menu, from its name or any of its parts.
        let menu_sec = hover_cell.clone();
        let mut act: Option<(String, Value, String, String)> = None;
        let mut open: Option<String> = None;
        let menu = |ui: &mut Ui, st: &mut St, act: &mut Option<(String, Value, String, String)>, open: &mut Option<String>| {
            ui.label(RichText::new(&t.name).strong());
            if let Some(sec) = &menu_sec {
                if ui.button(format!("Write its notes in {}", super::song::section_label(view, sec))).clicked() {
                    *open = Some(sec.clone());
                    ui.close();
                }
            }
            ui.menu_button("Sound", |ui| {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for s in &tv.sounds {
                        if ui.add(egui::Button::new(&s.label).selected(s.name == t.sound)).clicked() {
                            *act = Some(("set_track".into(), json!({ "track": t.id, "sound": s.name }), format!("{} now plays {}.", t.name, s.label), format!("the sound of {}", t.name)));
                            ui.close();
                        }
                    }
                });
            });
            ui.menu_button("What it plays", |ui| {
                for r in song::tracks::ROLES {
                    if ui.add(egui::Button::new(r).selected(t.role == r)).clicked() {
                        *act = Some(("set_track".into(), json!({ "track": t.id, "role": r }), format!("{} plays the {r} now.", t.name), format!("what {} plays", t.name)));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Colour", |ui| {
                for (word, hex) in COLOURS {
                    if ui.button(word).clicked() {
                        *act = Some(("set_track".into(), json!({ "track": t.id, "color": hex }), format!("{} is {word} now.", t.name), format!("the colour of {}", t.name)));
                        ui.close();
                    }
                }
            });
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut st.tracks_ui.rename).hint_text("a new name").desired_width(120.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let new = st.tracks_ui.rename.trim().to_string();
                if (ui.button("Rename").clicked() || enter) && !new.is_empty() && new != t.name {
                    if tv.tracks.iter().any(|x| x.name.eq_ignore_ascii_case(&new)) {
                        st.say(format!("There is already a track called {new}. Pick another name."), true);
                    } else {
                        *act = Some(("set_track".into(), json!({ "track": t.id, "name": new }), format!("{} is now called {new}.", t.name), format!("renaming {}", t.name)));
                        st.tracks_ui.rename.clear();
                        ui.close();
                    }
                }
            });
            ui.separator();
            if i > 0 && ui.button("Move up").clicked() {
                *act = Some(("set_track".into(), json!({ "track": t.id, "index": i - 1 }), format!("Moved {} up.", t.name), format!("moving {}", t.name)));
                ui.close();
            }
            if i + 1 < tv.tracks.len() && ui.button("Move down").clicked() {
                *act = Some(("set_track".into(), json!({ "track": t.id, "index": i + 1 }), format!("Moved {} down.", t.name), format!("moving {}", t.name)));
                ui.close();
            }
            if ui.button("Remove the track").on_hover_text("Takes the track and everything on it out of the song. Undo brings it back.").clicked() {
                *act = Some(("remove_track".into(), json!({ "track": t.id }), format!("Removed the track {}. Undo brings it back.", t.name), format!("removing the track {}", t.name)));
                ui.close();
            }
        };
        // Closes only on a click outside, so the rename field can be clicked into.
        egui::Popup::context_menu(&name_resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| menu(ui, self, &mut act, &mut open));
        egui::Popup::context_menu(&cells_resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| menu(ui, self, &mut act, &mut open));
        if let Some(sec) = open {
            self.open_editor(&t.id, &sec);
        }
        if let Some((tool, args, say, label)) = act {
            self.track_call(&tool, args, say, label);
        }
    }

    /// Opens the editor on one track in one part.
    pub(crate) fn open_editor(&mut self, track: &str, section: &str) {
        self.tracks_ui.editor = Some(super::editor::Editor::new(track, section));
    }
}

/// A slider that answers once, when the person lets go (one version per move, not per frame).
pub(super) fn held_slider(ui: &mut Ui, key: &str, now: f32, range: std::ops::RangeInclusive<f32>, tip: &str, fmt: impl Fn(f64) -> String + 'static) -> Option<f32> {
    let id = egui::Id::new(key);
    let mut v: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(now);
    let r = ui.add(egui::Slider::new(&mut v, range).show_value(true).custom_formatter(move |x, _| fmt(x))).on_hover_text(tip);
    if r.dragged() || r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, v));
    } else {
        ui.data_mut(|d| d.remove::<f32>(id));
    }
    let done = r.drag_stopped() || (r.changed() && !r.dragged());
    (done && (v - now).abs() > 1e-3).then_some(v)
}

pub fn pan_short(v: f32) -> String {
    if v.abs() < 0.02 {
        "mid".into()
    } else if v < 0.0 {
        format!("L{:.0}", -v * 100.0)
    } else {
        format!("R{:.0}", v * 100.0)
    }
}

pub(super) fn pan_words(v: f32) -> &'static str {
    match v {
        x if x < -0.6 => "far left",
        x if x < -0.15 => "to the left",
        x if x > 0.6 => "far right",
        x if x > 0.15 => "to the right",
        _ => "in the middle",
    }
}

pub(super) fn louder_words(before: f32, after: f32) -> &'static str {
    if after > before { "louder" } else { "quieter" }
}

/// One line about what a track has in a part: "12 notes, a recording, 1 moving setting".
pub fn summary(t: &Track, sec: &str) -> String {
    let clips = t.parts.get(sec).map(|c| c.as_slice()).unwrap_or(&[]);
    let notes: usize = clips.iter().map(|c| if let Clip::Notes(n) = c { n.notes.len() } else { 0 }).sum();
    let audio = clips.iter().filter(|c| matches!(c, Clip::Audio(_))).count();
    let curves = t.curves.get(sec).map(|c| c.len()).unwrap_or(0);
    let mut w = vec![];
    if notes > 0 {
        w.push(if notes == 1 { "1 note".to_string() } else { format!("{notes} notes") });
    }
    if audio > 0 {
        w.push(if audio == 1 { "a recording".to_string() } else { format!("{audio} recordings") });
    }
    if curves > 0 {
        w.push(if curves == 1 { "1 setting that moves".to_string() } else { format!("{curves} settings that move") });
    }
    if w.is_empty() { "nothing yet".into() } else { w.join(", ") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_files_are_shown_by_their_own_name() {
        assert_eq!(sound_name("sounds/drums-1d9502c0.wav"), "drums");
        assert_eq!(sound_name("vocals_up-8c20039c.flac"), "vocals_up");
        assert_eq!(sound_name("takes/riff-take.wav"), "riff-take");
        assert_eq!(sound_name("kick-01.wav"), "kick-01");
        assert_eq!(sound_name("-8c20039c.wav"), "-8c20039c");
    }

    #[test]
    fn a_track_made_from_a_band_row_knows_its_row() {
        use song::tracks::NoteClip;
        let clip = |id: &str| Clip::Notes(NoteClip { id: id.into(), notes: vec![], sound: String::new(), gain_db: 0.0 });
        let mut t = Track { role: "drums".into(), ..Default::default() };
        t.parts.insert("verse".into(), vec![clip("drums-verse")]);
        assert_eq!(from_lane(&t), Some("drums"));
        // Its own colour unless it was given one.
        assert_eq!(track_colour(&t), crate::widgets::target_colour("drums"));
        // A drum track the person made is not one.
        t.parts.insert("verse".into(), vec![clip("c1")]);
        assert_eq!(from_lane(&t), None);
    }

    #[test]
    fn names_from_files_and_versions_in_words() {
        let p = std::path::Path::new("/x/Kick 01.wav");
        assert_eq!(row_name(p, &[]), "kick-01");
        assert_eq!(row_name(p, &["kick-01".into()]), "kick-01-2");
        assert_eq!(row_name(std::path::Path::new("/x/__.wav"), &[]), "sound");
        assert_eq!(version_words("replaced clip main in Kick verse"), "replaced notes in Kick verse");
        assert_eq!(version_words("loop test (/tmp/a/club.py)"), "loop test");
        assert_eq!(version_words(""), "a change");
    }

    #[test]
    fn sound_lists_are_read_loosely() {
        let d = json!({
            "instruments": [{"name": "keys", "title": "Electric piano"}, "organ"],
            "kits": [{"id": "hits", "rows": ["kick", "clap"]}, {"sound": "kit:other", "rows": {"a": {}, "b": {}}}],
            "samplers": [{"id": "stab"}],
            "custom": [{"id": "wobble"}]
        });
        let s = parse_sounds(&d);
        let names: Vec<&str> = s.iter().map(|x| x.name.as_str()).collect();
        assert!(names.contains(&"keys") && names.contains(&"organ") && names.contains(&"kit:hits") && names.contains(&"kit:other") && names.contains(&"sampler:stab") && names.contains(&"custom:wobble"));
        assert_eq!(s.iter().find(|x| x.name == "kit:hits").unwrap().rows, vec!["kick", "clap"]);
        assert_eq!(s.iter().find(|x| x.name == "keys").unwrap().label, "Electric piano");
    }

    #[test]
    fn a_track_says_what_it_has() {
        let t: Track = serde_json::from_value(json!({"id": "t1", "name": "Kick", "parts": {"a": [{"kind": "notes", "id": "main", "notes": [[0, 240, "kick", 100], [960, 240, "kick", 100]]}, {"kind": "audio", "id": "x", "file": "a.wav"}]}, "curves": {"a": [{"param": "level", "points": [[0, 0]]}]}})).unwrap();
        assert_eq!(summary(&t, "a"), "2 notes, a recording, 1 setting that moves");
        assert_eq!(summary(&t, "b"), "nothing yet");
    }
}

/// True on the second of two clicks close together on the same thing. egui's own double click is missed
/// when a frame is slow, so the Song tab counts its own (as its part names do).
/// The faint words in an empty part under the pointer: how to start writing in it (shorter when narrow).
pub(super) fn empty_hint(p: &egui::Painter, cell: egui::Rect, colour: Color32) {
    let font = egui::FontId::proportional(10.5);
    for text in ["double-click to write notes", "double-click", "write"] {
        let g = p.layout_no_wrap(text.to_string(), font.clone(), colour);
        if g.size().x + 8.0 <= cell.width() && g.size().y <= cell.height() {
            p.with_clip_rect(cell).galley(cell.center() - g.size() * 0.5, g, colour);
            return;
        }
    }
}

pub(super) fn second_click(ui: &Ui, resp: &egui::Response, what: &str) -> bool {
    let Some(p) = resp.interact_pointer_pos() else { return false };
    let now = ui.input(|i| i.time);
    let key = egui::Id::new("track-second-click");
    let last: Option<(f64, egui::Pos2, String)> = ui.data(|d| d.get_temp(key));
    if resp.double_clicked() || last.as_ref().is_some_and(|(t0, p0, w0)| now - t0 < 0.55 && p0.distance(p) < 8.0 && w0 == what) {
        ui.data_mut(|d| d.remove::<(f64, egui::Pos2, String)>(key));
        return true;
    }
    ui.data_mut(|d| d.insert_temp(key, (now, p, what.to_string())));
    false
}

impl St {
    /// Puts a sound file into a track: a kit row (its sound replaced, or a new row) or a sampler zone. The kit or
    /// sampler is the project's own; a built-in kit is copied into one first and the track switched to the copy.
    pub(super) fn file_to_track(&mut self, track: &str, to: FileTo, path: &std::path::Path) {
        let Some(tv) = self.view.as_ref().and_then(|v| v.tracks.clone()) else { return };
        let Some(t) = tv.track(track).cloned() else { return };
        if !sj::convert::is_audio(path) {
            self.say("That is not a sound file SuperJam can read (WAV, MP3, M4A, AIFF or FLAC).", true);
            return;
        }
        let file = path.to_string_lossy().into_owned();
        let shown = path.file_name().and_then(|n| n.to_str()).unwrap_or("the file").to_string();
        let lib = song::tracks::Library::load(&tv.dir);
        let builtin = sj::track_check::builtin_kits();
        let mut taken: Vec<String> = lib.kits.keys().chain(lib.samplers.keys()).cloned().collect();
        taken.extend(builtin.iter().map(|k| k.id.clone()));
        let kit_track = tv.is_kit(&t) || (t.sound.is_empty() && !matches!(to, FileTo::Zone(_)));
        if kit_track {
            let (id, mut rows, switch) = match t.sound.strip_prefix("kit:") {
                Some(id) if lib.kits.contains_key(id) => (id.to_string(), lib.kits[id].rows.clone(), false),
                Some(id) => {
                    let Some(b) = builtin.iter().find(|k| k.id == id) else {
                        self.say(&format!("{} plays a kit SuperJam cannot find, so the file has nowhere to go.", t.name), true);
                        return;
                    };
                    let Some(d) = sj::track_check::kit_dirs().into_iter().map(|d| d.join(id)).find(|d| d.join("kit.json").is_file()) else {
                        self.say(&format!("The sounds of {}'s kit are made inside SuperJam, so a file cannot go into it. Give the file to a track of its own (+ Track, then drop it on the new track).", t.name), true);
                        return;
                    };
                    let mut rows = b.rows.clone();
                    for r in rows.values_mut() {
                        for f in std::iter::once(&mut r.file).chain(r.alt.iter_mut()) {
                            if !f.is_empty() && std::path::Path::new(f.as_str()).is_relative() {
                                *f = d.join(&*f).to_string_lossy().into_owned();
                            }
                        }
                    }
                    (own_id(&t, &taken), rows, true)
                }
                None => (own_id(&t, &taken), Default::default(), true),
            };
            let row = match &to {
                FileTo::Row(r) => r.clone(),
                _ => row_name(path, &rows.keys().cloned().collect::<Vec<_>>()),
            };
            match rows.get_mut(&row) {
                Some(r) => {
                    r.file = file;
                    r.alt.clear();
                    r.start_s = 0.0;
                    r.len_s = None;
                }
                None => {
                    rows.insert(row.clone(), song::tracks::KitRow { file, vel_amount: 1.0, ..Default::default() });
                }
            }
            let said = match &to {
                FileTo::Row(_) => format!("{} in {} plays {shown} now.", super::song::cap_first(&row), t.name),
                _ => format!("{} has a new sound, {row}, from {shown}. Click in its row to play it.", t.name),
            };
            self.track_call("add_kit", json!({ "id": id, "rows": rows }), if switch { "Putting the sound in.".to_string() } else { said.clone() }, &format!("{}'s kit", t.name));
            if switch {
                self.track_call("set_track", json!({ "track": t.id, "sound": format!("kit:{id}") }), format!("{said} (Its kit is a copy of its own now, so the change stays with this song.)"), &format!("{}'s kit", t.name));
            }
            return;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let root = match to {
            FileTo::Zone(Some(k)) => k,
            _ => sj::convert::note_in_name(stem).unwrap_or(60),
        };
        let note = song::tracks::Key::Pitch(root).label();
        let (id, def, switch) = match t.sound.strip_prefix("sampler:").and_then(|id| lib.samplers.get(id).map(|d| (id.to_string(), d.clone()))) {
            Some((id, d)) => (id, Some(d), false),
            None => (own_id(&t, &taken), None, true),
        };
        let mut zones: Vec<Value> = def.as_ref().map(|d| d.zones.iter().filter_map(|z| serde_json::to_value(z).ok()).collect()).unwrap_or_default();
        let (lo, hi) = if zones.is_empty() { (0u8, 127u8) } else { (root.saturating_sub(6), root.saturating_add(5).min(127)) };
        zones.push(json!({ "file": file, "root": root, "lo": lo, "hi": hi }));
        let mut args = json!({ "id": id, "zones": zones });
        if let Some(d) = &def {
            args["release_s"] = json!(d.release_s);
            args["attack_s"] = json!(d.attack_s);
            args["oneshot"] = json!(d.oneshot);
        }
        let said = if zones.len() == 1 { format!("{} plays {shown} now, on every key ({note} sounds as recorded).", t.name) } else { format!("{} plays {shown} around {note} now.", t.name) };
        self.track_call("add_sampler", args, if switch { "Putting the sound in.".to_string() } else { said.clone() }, &format!("{}'s sounds", t.name));
        if switch {
            self.track_call("set_track", json!({ "track": t.id, "sound": format!("sampler:{id}") }), said, &format!("{}'s sounds", t.name));
        }
    }
}

/// A version's note in words for the screen: "replaced clip main in Kick verse" -> "replaced notes in Kick verse".
pub fn version_words(note: &str) -> String {
    // A script's own path (in brackets) says nothing to the person.
    let mut n = match note.find(" (/") {
        Some(i) => note[..i].to_string(),
        None => note.to_string(),
    };
    for (a, b) in [("clip main", "notes"), ("replaced clip", "replaced a clip"), ("_", " ")] {
        n = n.replace(a, b);
    }
    let n = n.trim();
    if n.is_empty() { "a change".into() } else { n.to_string() }
}

/// "just now", "5 minutes ago", "2 hours ago", "3 days ago".
fn ago(t: Option<std::time::SystemTime>) -> String {
    let Some(s) = t.and_then(|t| t.elapsed().ok()).map(|d| d.as_secs()) else { return String::new() };
    match s {
        0..=59 => "just now".into(),
        60..=119 => "a minute ago".into(),
        120..=3599 => format!("{} minutes ago", s / 60),
        3600..=7199 => "an hour ago".into(),
        7200..=86399 => format!("{} hours ago", s / 3600),
        _ => format!("{} days ago", s / 86400),
    }
}

impl St {
    /// The song's earlier versions, one button each, inside a menu that is open (the File
    /// menu's Versions). Says so when there are none yet.
    pub(crate) fn versions_items(&mut self, ui: &mut Ui) {
        let Some(view) = self.view.clone() else { return };
        let Some(dir) = view.tracks.as_ref().map(|t| t.dir.clone()) else { return };
        let rev = view.song.as_ref().map(|s| s.rev).unwrap_or(0);
        let mut go: Option<(u64, String)> = None;
        if self.tracks_ui.versions.as_ref().is_none_or(|v| v.0 != rev) {
            let mut list = vec![];
            // Every kept version but the one playing: older ones, and newer ones after going back.
            let mut revs: Vec<u64> = song::store::versions(&dir).into_iter().filter(|r| *r != rev).collect();
            revs.sort_unstable_by(|a, b| b.cmp(a));
            for r in revs.into_iter().take(40) {
                let Some(f) = song::store::version_file(&dir, r) else { continue };
                let Ok(b) = song::store::read_version_text(&dir, r) else { continue };
                let note = serde_json::from_str::<Value>(&b).ok().and_then(|v| v.get("note").and_then(|n| n.as_str()).map(String::from)).unwrap_or_default();
                list.push((r, version_words(&note), std::fs::metadata(&f).and_then(|m| m.modified()).ok()));
            }
            self.tracks_ui.versions = Some((rev, list));
        }
        let list = self.tracks_ui.versions.as_ref().map(|v| v.1.clone()).unwrap_or_default();
        if list.is_empty() {
            ui.label(RichText::new("No earlier versions yet.").weak());
            return;
        }
        ui.label(RichText::new("Make the song as it was after:").weak());
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for (r, what, when) in list {
                let when = ago(when);
                let text = if when.is_empty() { what.clone() } else { format!("{what}   {when}") };
                if ui.button(text).on_hover_text(format!("Version {r}{}. Every version stays in this list, so you can come back.", if r > rev { ", newer than the one playing" } else { "" })).clicked() {
                    go = Some((r, what));
                    ui.close();
                }
            }
        });
        if let Some((r, what)) = go {
            self.track_call("undo_song", json!({ "rev": r }), format!("The song is back to how it was after: {what}. The other versions are still under Versions."), "going to another version");
        }
    }
}

/// The name a new track gets when none is typed: "Track 1", or the first number no track has.
pub(super) fn default_track_name(have: &[String]) -> String {
    (1..).map(|k| format!("Track {k}")).find(|n| !have.iter().any(|x| x.eq_ignore_ascii_case(n))).unwrap_or_default()
}

#[cfg(test)]
mod default_name_tests {
    #[test]
    fn a_track_with_no_name_gets_the_next_number() {
        assert_eq!(super::default_track_name(&[]), "Track 1");
        assert_eq!(super::default_track_name(&["track 1".into(), "Pad".into()]), "Track 2");
    }
}

/// What the last whole-song play said about the track `name`, in plain words, and whether it left the track
/// silent. The lines read "Talkbox: no instrument 'custom:talkbox-2' in this project. ...".
pub(crate) fn track_trouble<'a>(lines: &'a [String], name: &str) -> Option<(bool, String)> {
    // "Name: what" for one track; "the song's tracks could not be played: the track 'Name': what" when that
    // track stopped the song's tracks from playing at all.
    let about = |l: &'a String| -> Option<&'a str> {
        if let Some(i) = l.find("the track '") {
            let rest = &l[i + "the track '".len()..];
            let (n, m) = rest.split_once("': ")?;
            return (n == name).then_some(m);
        }
        l.split_once(": ").filter(|(n, _)| *n == name).map(|(_, m)| m)
    };
    let said: Vec<&str> = lines.iter().filter_map(about).collect();
    let first = *said.first()?;
    let silent = said.iter().any(|m| m.starts_with("no instrument") || m.contains("could not be played") || m.contains("no sound file"));
    let all = lines.iter().any(|l| l.contains("could not be played") && l.contains(&format!("the track '{name}'")));
    let words = if all {
        let why = if first.starts_with("no instrument") { "the instrument it was made for is not in this project" } else { first.trim_end_matches('.') };
        format!("None of the song's own tracks play, because of {name}: {why}. Pick another sound for {name} (right-click its name), or ask your agent to fix it.")
    } else if said.iter().any(|m| m.starts_with("no instrument")) {
        format!("{name} plays no sound: the instrument it was made for is not in this project. Pick another sound for it (right-click its name), or ask your agent to make the instrument.")
    } else if silent {
        format!("{name} plays no sound: {first}.")
    } else {
        let more = if said.len() > 1 { format!(" (and {} more)", said.len() - 1) } else { String::new() };
        format!("About {name}: {}{more}.", first.trim_end_matches('.'))
    };
    Some((silent, words))
}

#[cfg(test)]
mod trouble_tests {
    #[test]
    fn a_missing_instrument_marks_its_track_silent() {
        let lines = vec!["Talkbox: no instrument 'custom:talkbox-2' in this project. Project instruments: a, b".to_string(), "Pad: only a synth glides from one note to the next (the glide is left out)".to_string()];
        let (silent, words) = super::track_trouble(&lines, "Talkbox").unwrap();
        assert!(silent && words.starts_with("Talkbox plays no sound") && !words.contains("custom:"));
        let (silent, words) = super::track_trouble(&lines, "Pad").unwrap();
        assert!(!silent && words.contains("glide"));
        assert!(super::track_trouble(&lines, "Bass").is_none());
        let whole = vec!["the song's tracks could not be played: the track 'Talkbox': no instrument 'custom:talkbox-2' in this project. Project instruments: x".to_string()];
        assert!(super::track_trouble(&whole, "Talkbox").is_some_and(|(s, _)| s));
        assert!(super::track_trouble(&whole, "the song's tracks could not be played").is_none());
    }
}
