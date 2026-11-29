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

/// A level meter: two thin bars from -48 dB to 0, red above -1 dB.
pub fn meter(ui: &mut Ui, level: [f32; 2], width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 14.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        for (i, v) in level.iter().enumerate() {
            let y = rect.top() + 1.0 + i as f32 * 7.0;
            let bar = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 5.0));
            p.rect_filled(bar, 2.0, ui.visuals().extreme_bg_color);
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
