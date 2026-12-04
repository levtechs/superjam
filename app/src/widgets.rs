//! Colours and the few widgets egui does not have.

use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};

/// The brand colour: buttons that start things, the playhead, the wordmark.
pub const BRAND: Color32 = Color32::from_rgb(255, 122, 47);
pub const DRAFT: Color32 = Color32::from_rgb(240, 196, 60);
pub const BAD: Color32 = Color32::from_rgb(235, 87, 87);
pub const GOOD: Color32 = Color32::from_rgb(104, 200, 132);

/// One colour per target, so a block's place is clear at a glance.
pub fn target_colour(target: &str) -> Color32 {
    match target {
        "kick" => Color32::from_rgb(255, 122, 47),
        "snare" => Color32::from_rgb(255, 170, 60),
        "hats" => Color32::from_rgb(245, 208, 80),
        "toms" => Color32::from_rgb(232, 138, 92),
        "overheads" => Color32::from_rgb(214, 180, 120),
        "room" => Color32::from_rgb(190, 150, 120),
        "drums" => Color32::from_rgb(255, 146, 84),
        "bass" => Color32::from_rgb(168, 124, 255),
        "guitar" => Color32::from_rgb(80, 204, 160),
        "keys" => Color32::from_rgb(92, 168, 255),
        "lead" => Color32::from_rgb(255, 120, 190),
        "voice" => Color32::from_rgb(120, 222, 236),
        _ => Color32::from_rgb(200, 204, 212),
    }
}

pub fn target_title(target: &str) -> &'static str {
    match target {
        "kick" => "Kick",
        "snare" => "Snare",
        "hats" => "Hi-hat",
        "toms" => "Toms",
        "overheads" => "Cymbals",
        "room" => "Room",
        "drums" => "All drums",
        "bass" => "Bass",
        "guitar" => "Guitar",
        "keys" => "Keys",
        "lead" => "Lead",
        "voice" => "Voice",
        "master" => "Whole mix",
        _ => "Other",
    }
}

pub fn dim(c: Color32, k: f32) -> Color32 {
    Color32::from_rgb((c.r() as f32 * k) as u8, (c.g() as f32 * k) as u8, (c.b() as f32 * k) as u8)
}

pub fn pct(v: f32) -> String {
    let p = (v * 100.0).round() as i32;
    if p > 0 { format!("+{p}%") } else { format!("{p}%") }
}

/// The strength slider of a block. Bipolar ones rest in the middle. Dragging
/// near the middle snaps to off; a double click turns the block off.
pub fn strength(ui: &mut Ui, value: &mut f32, bipolar: bool, accent: Color32, label: &str, live: bool) -> Response {
    let w = ui.available_width();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click_and_drag());
    let lo = if bipolar { -1.0 } else { 0.0 };
    let track = Rect::from_min_max(pos2(rect.left() + 10.0, rect.center().y - 3.0), pos2(rect.right() - 10.0, rect.center().y + 3.0));
    let to_x = |v: f32| track.left() + (v - lo) / (1.0 - lo) * track.width();
    let before = *value;
    if let Some(p) = resp.interact_pointer_pos() {
        let mut v = lo + ((p.x - track.left()) / track.width()).clamp(0.0, 1.0) * (1.0 - lo);
        if v.abs() < 0.04 {
            v = 0.0;
        }
        *value = (v * 100.0).round() / 100.0;
    }
    if resp.double_clicked() {
        *value = 0.0;
    }
    if resp.has_focus() {
        let step = ui.input(|i| {
            let mut s = 0.0;
            if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
                s += 0.05;
            }
            if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
                s -= 0.05;
            }
            s
        });
        if step != 0.0 {
            *value = ((*value + step).clamp(lo, 1.0) * 100.0).round() / 100.0;
        }
    }
    if *value != before {
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let v = ui.visuals();
        p.rect_filled(track, 3.0, v.extreme_bg_color);
        let (a, b) = (to_x(0.0), to_x(*value));
        let fill = if live { accent } else { dim(accent, 0.45) };
        if (a - b).abs() > 0.5 {
            p.rect_filled(Rect::from_min_max(pos2(a.min(b), track.top()), pos2(a.max(b), track.bottom())), 3.0, fill);
        }
        if bipolar {
            p.line_segment([pos2(a, track.top() - 4.0), pos2(a, track.bottom() + 4.0)], Stroke::new(1.0, v.weak_text_color()));
        }
        let knob = Pos2::new(b, track.center().y);
        let r = if resp.dragged() { 9.0 } else if resp.hovered() { 8.5 } else { 7.5 };
        p.circle_filled(knob, r, if live { Color32::from_gray(238) } else { Color32::from_gray(150) });
        p.circle_stroke(knob, r, Stroke::new(2.0, fill));
        if resp.has_focus() {
            p.circle_stroke(knob, r + 3.0, Stroke::new(1.0, v.selection.stroke.color));
        }
    }
    let now = *value;
    resp.widget_info(|| {
        let mut info = WidgetInfo::labeled(WidgetType::Slider, true, label);
        info.value = Some(now as f64 * 100.0);
        info
    });
    resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
}

/// A level meter: two thin bars from -48 dB to 0, red above -1 dB. A silent meter is only a faint
/// outline, so it does not read as a broken black box.
pub fn meter(ui: &mut Ui, level: [f32; 2], width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 14.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let faint = egui::Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.35));
        for (i, v) in level.iter().enumerate() {
            let y = rect.top() + 1.0 + i as f32 * 7.0;
            let bar = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 5.0));
            p.rect_stroke(bar, 2.0, faint, egui::StrokeKind::Inside);
            let db = 20.0 * v.max(1e-6).log10();
            let t = ((db + 48.0) / 48.0).clamp(0.0, 1.0);
            if t > 0.0 {
                let c = if db > -1.0 { BAD } else if db > -9.0 { DRAFT } else { GOOD };
                p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * t, bar.height())), 2.0, c);
            }
        }
    }
    resp
}

/// A level meter shrunk to a dot: grey when quiet, then green, yellow, red as it gets louder.
pub fn level_dot(ui: &mut Ui, level: [f32; 2]) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let db = 20.0 * level[0].max(level[1]).max(1e-6).log10();
        let c = if db > -1.0 {
            BAD
        } else if db > -9.0 {
            DRAFT
        } else if db > -48.0 {
            GOOD
        } else {
            ui.visuals().weak_text_color()
        };
        ui.painter().circle_filled(rect.center(), 4.5, c);
    }
    resp
}

/// A red dot standing in for a warning there is no room to write out (its words are on hover).
pub fn warn_dot(ui: &mut Ui, text: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5, BAD);
    resp.on_hover_text(text)
}

/// Picks how much a row of controls has to shrink to fit its width, from what it needed before.
/// Level 0 shows everything; each level up the row gives up something. Call `begin` before
/// drawing and `end` with the width the row needed; a row that did not fit is drawn tighter next frame.
#[derive(Default)]
pub struct Fit {
    level: u8,
    /// The width the row needed at each level, as last measured (0: not measured yet).
    need: [f32; 10],
}

impl Fit {
    pub const MAX: u8 = 9;

    pub fn begin(&mut self, width: f32) -> u8 {
        while self.level > 0 {
            let n = self.need[self.level as usize - 1];
            if n == 0.0 || n <= width {
                self.level -= 1;
            } else {
                break;
            }
        }
        self.level
    }

    pub fn end(&mut self, ctx: &egui::Context, need: f32, width: f32) {
        self.need[self.level as usize] = need;
        if need > width + 0.5 && self.level < Self::MAX {
            self.level += 1;
            ctx.request_repaint();
        }
    }
}

/// A small coloured tag.
pub fn tag(ui: &mut Ui, text: &str, colour: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(10.5), Color32::from_gray(20));
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(10.0, 4.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 4.0, colour);
        ui.painter().galley(rect.min + vec2(5.0, 2.0), galley, Color32::from_gray(20));
    }
    resp
}

/// "SuperJam" in the toolbar.
pub fn wordmark(ui: &mut Ui, size: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(egui::RichText::new("Super").size(size).strong());
        ui.label(egui::RichText::new("Jam").size(size).strong().color(BRAND));
    });
}

/// How long ago, in words.
pub fn ago(t_ms: u128) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let s = now.saturating_sub(t_ms) / 1000;
    match s {
        0..=9 => "just now".to_string(),
        10..=59 => format!("{s} s ago"),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        _ => format!("{} d ago", s / 86400),
    }
}

/// The small painted icons of the toolbar, in the style SuperBrick uses.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Undo,
    Redo,
    Play,
    Pause,
    ToStart,
}

/// A square toolbar button with a painted icon; the hover text names it and its key.
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool) -> Response {
    let h = ui.spacing().interact_size.y.max(22.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(h + 6.0, h), if enabled { Sense::click() } else { Sense::hover() });
    let v = ui.style().interact(&resp);
    if enabled && (resp.hovered() || resp.is_pointer_button_down_on()) {
        ui.painter().rect(rect, v.corner_radius, v.weak_bg_fill, v.bg_stroke, egui::StrokeKind::Inside);
    }
    let col = if enabled { v.fg_stroke.color } else { ui.visuals().weak_text_color() };
    let s = h / 22.0;
    let c = rect.center();
    let p = ui.painter();
    match icon {
        Icon::Undo | Icon::Redo => {
            let flip = if icon == Icon::Undo { 1.0 } else { -1.0 };
            let r = 4.6 * s;
            let c = c + vec2(2.2 * flip * s, 0.8 * s);
            let at = |dx: f32, dy: f32| Pos2::new(c.x + dx * flip, c.y + dy);
            let mut pts = vec![at(-4.0 * s, r)];
            for k in 0..=14 {
                let a = std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * k as f32 / 14.0;
                pts.push(at(r * a.cos(), r * a.sin()));
            }
            pts.push(at(-4.6 * s, -r));
            p.add(egui::Shape::line(pts, Stroke::new(1.9 * s, col)));
            let head = vec![at(-7.4 * s, -r), at(-4.2 * s, -r - 3.3 * s), at(-4.2 * s, -r + 3.3 * s)];
            p.add(egui::Shape::convex_polygon(head, col, Stroke::NONE));
        }
        Icon::Play => {
            let pts = vec![c + vec2(-3.6 * s, -5.5 * s), c + vec2(5.4 * s, 0.0), c + vec2(-3.6 * s, 5.5 * s)];
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        Icon::Pause => {
            for dx in [-2.6, 2.6] {
                p.rect_filled(Rect::from_center_size(c + vec2(dx * s, 0.0), vec2(2.6 * s, 10.5 * s)), 1.0, col);
            }
        }
        Icon::ToStart => {
            p.rect_filled(Rect::from_center_size(c + vec2(-4.6 * s, 0.0), vec2(1.9 * s, 10.0 * s)), 0.5, col);
            let pts = vec![c + vec2(5.0 * s, -5.0 * s), c + vec2(-3.0 * s, 0.0), c + vec2(5.0 * s, 5.0 * s)];
            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
    }
    let name = tip.split('·').next().unwrap_or(tip).trim().to_string();
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &name));
    resp.on_hover_text(tip)
}


/// A text field that is clicked into selects all its text, so typing replaces it
/// (a first click otherwise puts the cursor at the end and typing appends).
pub fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let n = text.chars().count();
    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
    st.store(ctx, id);
}

pub fn select_all_on_focus(ctx: &egui::Context, r: &egui::Response, text: &str) {
    if r.gained_focus() {
        if let Some(mut st) = egui::text_edit::TextEditState::load(ctx, r.id) {
            let n = text.chars().count();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
            st.store(ctx, r.id);
        }
    }
}

/// Chords typed with spaces and no bar lines ("Em C G D") mean one chord per bar.
pub fn chords_by_bar(text: &str) -> String {
    let t = text.trim();
    if t.contains('|') || t.split_whitespace().count() < 2 {
        return t.to_string();
    }
    t.split_whitespace().collect::<Vec<_>>().join(" | ")
}

/// "E | % | Am | %" as he reads it: "E | E | Am | Am" (a bar of "%" plays the bar before it).
pub fn spell_out(chords: &str) -> String {
    if !chords.contains('%') {
        return chords.trim().to_string();
    }
    let mut last = String::new();
    let bars: Vec<String> = chords
        .split('|')
        .map(|b| {
            let b = b.trim();
            if b == "%" && !last.is_empty() {
                last.clone()
            } else {
                last = b.to_string();
                b.to_string()
            }
        })
        .collect();
    bars.join(" | ")
}
