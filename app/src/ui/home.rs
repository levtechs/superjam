//! The start page: the wordmark, the big buttons, then the projects as cards with a painted
//! picture of each song's shape, under two tabs: Recent (listed) and Unlisted (projects an agent
//! or `sj` made somewhere else, until the person lists or opens one; see `sj::listing`).
//! It only draws and returns what the person asked for; the app does the work.

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What the start page asks the app to do.
pub enum HomeAction {
    /// Make a new project with this name and open it.
    New(String),
    /// Open this project folder.
    Open(PathBuf),
    /// Go back to the project that is open.
    Back,
    /// Rename this project (never the open one) to this name.
    Rename(PathBuf, String),
    /// List this project under Recent (true) or unlist it (false).
    List(PathBuf, bool),
    /// Take this project made elsewhere off both lists (its folder stays).
    Forget(PathBuf),
}

/// The lanes a song picture shows, top to bottom.
const LANES: [&str; 6] = ["drums", "bass", "guitar", "keys", "lead", "voice"];
const DEMO: &str = "Demo - ";
const CARD: Vec2 = Vec2::new(220.0, 214.0);
const TILE: Color32 = Color32::from_rgb(22, 25, 32);
const COLUMN: Color32 = Color32::from_rgb(36, 41, 52);

/// When `song.json` was last written (None: there is no song).
type Stamp = Option<SystemTime>;

/// What a card shows about a song, read once off the window's thread.
#[derive(Clone, Debug)]
struct Thumb {
    blocks: Vec<Placed>,
    /// Which of `LANES` play anywhere in the song.
    used: u8,
    /// Free tracks (what agents make), busiest first, at most `TRACK_ROWS`; drawn under the band lanes.
    tracks: Vec<TrackRow>,
    seconds: f64,
}

/// One free track in the picture: its colour, and whether it plays in each placed section.
#[derive(Clone, Debug)]
struct TrackRow {
    colour: Color32,
    on: Vec<bool>,
}

/// Rows in a song picture, band lanes and tracks together: more would be too thin to read.
const TRACK_ROWS: usize = 8;

#[derive(Clone, Debug)]
struct Placed {
    name: String,
    seconds: f64,
    /// Bit i set: `LANES[i]` plays in this section.
    lanes: u8,
}

#[derive(Default)]
pub struct Home {
    /// A line shown under the buttons (for example why a project could not be opened). The app sets it.
    pub notice: String,
    /// The new-project name box, when it is open.
    naming: Option<String>,
    /// The project the window has open (it cannot be renamed while open). The app sets it.
    pub open: Option<PathBuf>,
    /// The rename box: which project and the name being typed.
    renaming: Option<(PathBuf, String, bool)>,
    focus_name: bool,
    /// Showing the Unlisted tab.
    unlisted: bool,
    stamps: HashMap<PathBuf, Stamp>,
    stamped: Option<Instant>,
    /// None inside: no song (or it could not be read).
    thumbs: HashMap<PathBuf, (Stamp, Option<Thumb>)>,
    requested: HashSet<(PathBuf, Stamp)>,
    rx: Option<Receiver<(PathBuf, Stamp, Option<Thumb>)>>,
}

impl Home {
    /// Draws the whole page into `ui` (it fills the central area). `listed` and `unlisted` are
    /// newest first (from `sj::listing::split()`); `current` is the open project, if any.
    pub fn ui(&mut self, ui: &mut egui::Ui, listed: &[sj::session::Project], unlisted: &[sj::session::Project], current: Option<&Path>) -> Option<HomeAction> {
        let all: Vec<sj::session::Project> = listed.iter().chain(unlisted).cloned().collect();
        self.poll(ui.ctx(), &all);
        let mut action = None;
        if unlisted.is_empty() {
            self.unlisted = false;
        }
        let (demos, own): (Vec<&sj::session::Project>, Vec<&sj::session::Project>) = listed.iter().partition(|p| p.name.starts_with(DEMO));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width().min(1180.0);
            let margin = ((ui.available_width() - width) * 0.5).max(16.0);
            ui.add_space(36.0);
            ui.horizontal(|ui| {
                ui.add_space(margin);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    crate::brand::wordmark(ui, 72.0);
                    ui.add_space(22.0);
                    self.buttons(ui, &all, current, &mut action);
                    if !self.notice.is_empty() {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new(&self.notice).color(ui.visuals().warn_fg_color));
                    }
                    ui.add_space(30.0);
                    ui.horizontal(|ui| {
                        let tab = |ui: &mut egui::Ui, on: bool, text: String| ui.selectable_label(on, egui::RichText::new(text).size(18.0).strong()).clicked();
                        if tab(ui, !self.unlisted, "Recent".into()) {
                            self.unlisted = false;
                        }
                        if !unlisted.is_empty() && tab(ui, self.unlisted, format!("Unlisted ({})", unlisted.len())) {
                            self.unlisted = true;
                        }
                    });
                    ui.add_space(8.0);
                    if self.unlisted {
                        ui.label(egui::RichText::new("Projects put aside, by you or an agent. Right-click one to list it under Recent.").weak());
                        ui.add_space(8.0);
                        let unlisted: Vec<&sj::session::Project> = unlisted.iter().collect();
                        self.grid(ui, &unlisted, false, &mut action);
                        ui.add_space(24.0);
                        return;
                    }
                    if own.is_empty() {
                        ui.label(egui::RichText::new("Songs you start will show up here. Press Start jamming to begin.").weak());
                    }
                    self.grid(ui, &own, true, &mut action);
                    if !demos.is_empty() {
                        ui.add_space(30.0);
                        ui.label(egui::RichText::new("Songs to look at first").size(18.0).strong());
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new("Finished examples: open one to hear how a whole song is put together.").weak());
                        ui.add_space(8.0);
                        self.grid(ui, &demos, true, &mut action);
                    }
                    ui.add_space(24.0);
                });
            });
        });
        action
    }

    fn buttons(&mut self, ui: &mut egui::Ui, projects: &[sj::session::Project], current: Option<&Path>, action: &mut Option<HomeAction>) {
        let big = |t: &str| egui::Button::new(egui::RichText::new(t).size(15.0)).min_size(Vec2::new(150.0, 36.0));
        ui.horizontal(|ui| {
            let go = egui::Button::new(egui::RichText::new("Start jamming").size(15.0).color(Color32::BLACK)).fill(crate::widgets::BRAND).min_size(Vec2::new(150.0, 36.0));
            if ui.add(go).on_hover_text("Opens a new project at once: play, and press K to keep what was good. You can name it later (right-click its card here).").clicked() {
                *action = Some(HomeAction::New(default_name()));
            }
            if ui.add(big("New project…")).on_hover_text("Start a new song with a name of your choice").clicked() {
                if self.naming.is_none() {
                    self.naming = Some(String::new());
                    self.focus_name = true;
                } else {
                    self.naming = None;
                }
            }
            if let Some(dir) = current {
                let name = projects
                    .iter()
                    .find(|p| p.dir == dir || (p.dir.file_name().is_some() && p.dir.file_name() == dir.file_name()))
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| dir.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
                let name = name.strip_prefix(DEMO).unwrap_or(&name).to_string();
                if ui.add(big(&format!("Back to {name}"))).clicked() {
                    *action = Some(HomeAction::Back);
                }
            }
        });
        self.rename_row(ui, action);
        let Some(name) = self.naming.as_mut() else { return };
        let suggested = default_name();
        ui.add_space(10.0);
        let mut create = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.label("Name:");
            let edit = ui.add(
                egui::TextEdit::singleline(name)
                    .hint_text(&suggested)
                    .font(FontId::proportional(15.0))
                    .desired_width(280.0)
                    .margin(Vec2::new(8.0, 6.0)),
            );
            if std::mem::take(&mut self.focus_name) {
                edit.request_focus();
            }
            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                create = true;
            }
            if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
            if ui.add(egui::Button::new(egui::RichText::new("Create").size(14.0)).min_size(Vec2::new(80.0, 30.0))).clicked() {
                create = true;
            }
            if ui.add(egui::Button::new(egui::RichText::new("Cancel").size(14.0)).min_size(Vec2::new(80.0, 30.0))).clicked() {
                cancel = true;
            }
        });
        if create {
            let typed = name.trim().to_string();
            *action = Some(HomeAction::New(if typed.is_empty() { suggested } else { typed }));
            self.naming = None;
        } else if cancel {
            self.naming = None;
        }
    }

    fn rename_row(&mut self, ui: &mut egui::Ui, action: &mut Option<HomeAction>) {
        let Some((dir, name, focus)) = self.renaming.as_mut() else { return };
        let old = dir.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        ui.add_space(10.0);
        let mut done = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.label(format!("Rename \"{old}\" to:"));
            let edit = ui.add(egui::TextEdit::singleline(name).font(FontId::proportional(15.0)).desired_width(280.0).margin(Vec2::new(8.0, 6.0)));
            if std::mem::take(focus) {
                edit.request_focus();
            }
            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                done = true;
            }
            if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
            if ui.button("Rename").clicked() {
                done = true;
            }
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
        });
        if done && !name.trim().is_empty() {
            *action = Some(HomeAction::Rename(dir.clone(), name.trim().to_string()));
            self.renaming = None;
        } else if cancel {
            self.renaming = None;
        }
    }

    fn grid(&mut self, ui: &mut egui::Ui, projects: &[&sj::session::Project], listed: bool, action: &mut Option<HomeAction>) {
        // Rows of cards laid out here, each row top-aligned, so no card can sit lower than its neighbour.
        let gap = 14.0;
        let per_row = (((ui.available_width() + gap) / (CARD.x + gap)).floor() as usize).max(1);
        ui.spacing_mut().item_spacing.y = gap;
        for row in projects.chunks(per_row) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for p in row {
                    if let Some(a) = self.card(ui, p, listed) {
                        *action = Some(a);
                    }
                }
            });
        }
    }

    fn card(&mut self, ui: &mut egui::Ui, p: &sj::session::Project, listed: bool) -> Option<HomeAction> {
        let (rect, resp) = ui.allocate_exact_size(CARD, Sense::click());
        let name = p.name.strip_prefix(DEMO).unwrap_or(&p.name).to_string();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let visuals = ui.visuals().clone();
        let painter = ui.painter_at(rect);
        let hovered = resp.hovered();
        let fill = if hovered { visuals.widgets.hovered.weak_bg_fill } else { visuals.faint_bg_color };
        let stroke = if hovered { visuals.widgets.hovered.bg_stroke } else { Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color) };
        painter.rect(rect, 8.0, fill, stroke, StrokeKind::Inside);

        let tile = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::new(CARD.x - 16.0, 140.0));
        painter.rect_filled(tile, 6.0, TILE);
        let thumb = self.thumbs.get(&p.dir);
        match thumb {
            Some((_, Some(t))) => paint_song(&painter, tile, t),
            Some((_, None)) => {
                painter.text(tile.center(), Align2::CENTER_CENTER, "No song yet", FontId::proportional(14.0), Color32::from_gray(130));
            }
            None => {}
        }

        let x = rect.min.x + 10.0;
        let width = CARD.x - 20.0;
        let title = one_line(&painter, &name, FontId::proportional(15.0), visuals.strong_text_color(), width);
        painter.galley(Pos2::new(x, tile.max.y + 10.0), title, visuals.strong_text_color());
        let ms = p.changed.duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        // An example song is not the person's work: when it was touched means nothing to them.
        let demo = p.dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(DEMO));
        let mut meta = if demo { "example song".to_string() } else { crate::widgets::ago(ms) };
        if let Some((_, Some(t))) = thumb {
            let n = t.blocks.len();
            let s = t.seconds.round() as u64;
            meta = format!("{meta} · {n} {} · {}:{:02}", if n == 1 { "part" } else { "parts" }, s / 60, s % 60);
        }
        let meta = one_line(&painter, &meta, FontId::proportional(12.0), visuals.weak_text_color(), width);
        painter.galley(Pos2::new(x, tile.max.y + 31.0), meta, visuals.weak_text_color());

        let mut action = None;
        if resp.clicked() && action.is_none() {
            action = Some(HomeAction::Open(p.dir.clone()));
        }
        resp.context_menu(|ui| {
            if ui.button("Open").clicked() {
                action = Some(HomeAction::Open(p.dir.clone()));
                ui.close();
            }
            let is_open = self.open.as_deref() == Some(p.dir.as_path());
            let r = ui.add_enabled(!is_open, egui::Button::new("Rename…"));
            let r = if is_open { r.on_disabled_hover_text("This project is open. Open another one first, then rename this one here.") } else { r };
            if r.clicked() {
                self.renaming = Some((p.dir.clone(), name.clone(), true));
                ui.close();
            }
            if ui.button("Show in Finder").clicked() {
                // -R reveals the folder; plain `open` on a .sj package shows an error.
                let _ = std::process::Command::new("open").arg("-R").arg(&p.dir).spawn();
                ui.close();
            }
            ui.separator();
            let (label, on) = if listed { ("Unlist from Recent", false) } else { ("List under Recent", true) };
            if ui.button(label).clicked() {
                action = Some(HomeAction::List(p.dir.clone(), on));
                ui.close();
            }
            if sj::listing::outside(&p.dir)
                && !is_open
                && ui.button("Remove from list").on_hover_text("The project stays where it is on disk.").clicked()
            {
                action = Some(HomeAction::Forget(p.dir.clone()));
                ui.close();
            }
        });
        action
    }

    /// Picks up finished pictures and asks for the ones that are missing or out of date.
    fn poll(&mut self, ctx: &egui::Context, projects: &[sj::session::Project]) {
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok((dir, stamp, thumb)) => {
                        self.thumbs.insert(dir, (stamp, thumb));
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.rx = None;
                        break;
                    }
                }
            }
        }
        let stale = self.stamped.is_none_or(|t| t.elapsed() > Duration::from_secs(1));
        if stale || projects.iter().any(|p| !self.stamps.contains_key(&p.dir)) {
            self.stamps = projects.iter().map(|p| (p.dir.clone(), song_stamp(&p.dir))).collect();
            self.stamped = Some(Instant::now());
        }
        if self.rx.is_some() {
            return;
        }
        let want: Vec<(PathBuf, Stamp)> = projects
            .iter()
            .map(|p| (p.dir.clone(), self.stamps.get(&p.dir).copied().flatten()))
            .filter(|(dir, stamp)| self.thumbs.get(dir).is_none_or(|(s, _)| s != stamp))
            .filter(|k| !self.requested.contains(k))
            .collect();
        if want.is_empty() {
            return;
        }
        self.requested.extend(want.iter().cloned());
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("sj-home-thumbs".into()).spawn(move || {
            for (dir, stamp) in want {
                let thumb = read_thumb(&dir);
                if tx.send((dir, stamp, thumb)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        if spawned.is_ok() {
            self.rx = Some(rx);
        }
    }
}

fn song_stamp(dir: &Path) -> Stamp {
    std::fs::metadata(song::store::current_path(dir)).and_then(|m| m.modified()).ok()
}

fn read_thumb(dir: &Path) -> Option<Thumb> {
    let s = song::store::load(dir).ok()??;
    let mut blocks = Vec::new();
    let mut used = 0u8;
    for id in &s.order {
        let Some(sec) = s.sections.iter().find(|x| &x.id == id) else { continue };
        let mut lanes = 0u8;
        let mut on = |lane: &str| {
            if let Some(i) = LANES.iter().position(|l| *l == lane) {
                lanes |= 1 << i;
            }
        };
        if sec.drums.is_some() {
            on("drums");
        }
        if sec.bass.is_some() {
            on("bass");
        }
        for k in sec.parts.keys() {
            on(k);
        }
        for t in &sec.takes {
            on(&t.lane);
        }
        used |= lanes;
        let quarters = sec.meter[0].max(1) as f64 * 4.0 / sec.meter[1].max(1) as f64;
        let seconds = sec.bars as f64 * quarters * 60.0 / sec.tempo.max(1.0);
        blocks.push(Placed { name: sec.id.clone(), seconds, lanes });
    }
    if blocks.is_empty() {
        return None;
    }
    let seconds = blocks.iter().map(|b| b.seconds).sum();
    Some(Thumb { tracks: track_rows(&s, used.count_ones() as usize), blocks, used, seconds })
}

/// The busiest free tracks (the most placed sections with something in them), in the song's own order.
fn track_rows(s: &song::Song, band_rows: usize) -> Vec<TrackRow> {
    let plays = |t: &song::tracks::Track, id: &str| {
        t.parts.get(id).is_some_and(|clips| {
            clips.iter().any(|c| match c {
                song::tracks::Clip::Notes(n) => !n.notes.is_empty(),
                song::tracks::Clip::Audio(_) => true,
            })
        })
    };
    let placed: Vec<&str> = s.order.iter().filter(|id| s.sections.iter().any(|x| &x.id == *id)).map(|id| id.as_str()).collect();
    let mut rows: Vec<(usize, usize, TrackRow)> = s
        .tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let on: Vec<bool> = placed.iter().map(|id| plays(t, id)).collect();
            (i, on.iter().filter(|x| **x).count(), TrackRow { colour: super::tracks::track_colour(t), on })
        })
        .filter(|(_, n, _)| *n > 0)
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    rows.truncate(TRACK_ROWS.saturating_sub(band_rows));
    rows.sort_by_key(|r| r.0);
    rows.into_iter().map(|r| r.2).collect()
}

/// The song laid out left to right: one column per placed section, as wide as it lasts,
/// with a thin bar for each lane that plays in it.
fn paint_song(painter: &egui::Painter, tile: Rect, t: &Thumb) {
    let inner = tile.shrink2(Vec2::new(10.0, 12.0));
    let rows: Vec<usize> = (0..LANES.len()).filter(|i| t.used & (1 << i) != 0).collect();
    let n = (rows.len() + t.tracks.len()).max(1) as f32;
    let gap = if t.blocks.len() > 24 { 1.0 } else { 3.0 };
    let label_h = 14.0;
    let row_gap = if n > 6.0 { 2.0 } else { 3.0 };
    let row_h = ((inner.height() - label_h - 8.0 - (n - 1.0) * row_gap) / n).clamp(3.0, 11.0);
    let col_h = label_h + 4.0 + n * row_h + (n - 1.0) * row_gap + 6.0;
    let top = inner.center().y - col_h * 0.5;
    let free = inner.width() - gap * (t.blocks.len() as f32 - 1.0);
    let total = t.seconds.max(0.001);
    let mut x = inner.min.x;
    for (bi, b) in t.blocks.iter().enumerate() {
        let w = (free * (b.seconds / total) as f32).max(1.5);
        let col = Rect::from_min_size(Pos2::new(x, top), Vec2::new(w, col_h));
        painter.rect_filled(col, CornerRadius::same(3), COLUMN);
        // The name only where it fits whole: a cut name ("drop-") reads worse than none.
        let label = painter.layout_no_wrap(b.name.clone(), FontId::proportional(9.5), Color32::from_gray(150));
        if label.size().x <= w - 8.0 {
            painter.galley(Pos2::new(col.min.x + 4.0, col.min.y + 3.0), label, Color32::from_gray(150));
        }
        let mut y = col.min.y + label_h + 4.0;
        for &i in &rows {
            let bar = Rect::from_min_size(Pos2::new(col.min.x + 2.0, y), Vec2::new((w - 4.0).max(1.0), row_h));
            let c = crate::widgets::target_colour(LANES[i]);
            let c = if b.lanes & (1 << i) != 0 { c } else { c.gamma_multiply(0.10) };
            painter.rect_filled(bar, CornerRadius::same(2), c);
            y += row_h + row_gap;
        }
        for r in &t.tracks {
            let bar = Rect::from_min_size(Pos2::new(col.min.x + 2.0, y), Vec2::new((w - 4.0).max(1.0), row_h));
            let c = if r.on.get(bi).copied().unwrap_or(false) { r.colour } else { r.colour.gamma_multiply(0.10) };
            painter.rect_filled(bar, CornerRadius::same(2), c);
            y += row_h + row_gap;
        }
        x += w + gap;
    }
}

fn one_line(painter: &egui::Painter, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(text.to_string(), TextFormat { font_id: font, color, ..Default::default() });
    job.wrap = TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(job)
}

/// "Jam on Sunday": the name a new project gets when the person types none.
fn default_name() -> String {
    const DAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
    let days = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0);
    format!("Jam on {}", DAYS[(days % 7) as usize])
}
