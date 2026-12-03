//! SuperJam's logo for the window icon and the top bar, in SuperBrick's style.
//! The artwork lives in `app/assets/` (master: `logo.svg`, `wordmark.svg`; drawn by `tools/icon.py`).

const ICON: &[u8] = include_bytes!("../assets/icon-512.png");
const TOOLBAR: &[u8] = include_bytes!("../assets/toolbar-logo.png");
const WORDMARK_LIGHT: &[u8] = include_bytes!("../assets/wordmark-light-bg.png");

fn decode(bytes: &[u8]) -> Option<([usize; 2], Vec<u8>)> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        png::ColorType::Rgb => buf[..w * h * 3].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf[..w * h * 2].chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf[..w * h].iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => return None,
    };
    Some(([w, h], rgba))
}

/// The application icon for the window and the Dock.
pub fn icon() -> Option<egui::IconData> {
    let ([w, h], rgba) = decode(ICON)?;
    Some(egui::IconData { rgba, width: w as u32, height: h as u32 })
}

fn texture(ctx: &egui::Context, name: &'static str, bytes: &'static [u8]) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(("superjam-brand", name));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let (size, rgba) = decode(bytes)?;
    let img = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
    let t = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// The logo and name for the top bar, `height` points tall.
pub fn toolbar(ui: &mut egui::Ui, height: f32) -> egui::Response {
    let (name, bytes) = if ui.visuals().dark_mode { ("toolbar", TOOLBAR) } else { ("wordmark-light", WORDMARK_LIGHT) };
    match texture(ui.ctx(), name, bytes) {
        Some(t) => {
            let [w, h] = t.size();
            let size = egui::vec2(height * w as f32 / h as f32, height);
            ui.add(egui::Image::new((t.id(), size)).sense(egui::Sense::hover())).on_hover_text("SuperJam")
        }
        None => ui.label(egui::RichText::new("SuperJam").strong()),
    }
}

const MARK: &[u8] = include_bytes!("../assets/icon-64.png");

/// The mark alone, for a top bar with no room for the name.
pub fn mark(ui: &mut egui::Ui, height: f32) -> egui::Response {
    match texture(ui.ctx(), "mark", MARK) {
        Some(t) => ui.add(egui::Image::new((t.id(), egui::vec2(height, height))).sense(egui::Sense::hover())).on_hover_text("SuperJam"),
        None => ui.label(egui::RichText::new("SJ").strong()),
    }
}

const WORDMARK: &[u8] = include_bytes!("../assets/wordmark.png");

/// The full "SuperJam" wordmark (mark plus name) for the start page, `height` points tall.
pub fn wordmark(ui: &mut egui::Ui, height: f32) -> egui::Response {
    let (name, bytes) = if ui.visuals().dark_mode { ("wordmark", WORDMARK) } else { ("wordmark-light", WORDMARK_LIGHT) };
    match texture(ui.ctx(), name, bytes) {
        Some(t) => {
            let [w, h] = t.size();
            let size = egui::vec2(height * w as f32 / h as f32, height);
            ui.add(egui::Image::new((t.id(), size)).sense(egui::Sense::hover()))
        }
        None => ui.label(egui::RichText::new("SuperJam").size(height * 0.6).strong()),
    }
}
