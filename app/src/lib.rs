//! The SuperJam window. A library so tests can drive it without a screen or
//! a sound card.

pub mod brand;
pub mod builder;
pub mod engine;
pub mod open_docs;
pub mod settings;
pub mod ui;
pub mod widgets;

pub use ui::{App, Options, Tab};

/// Opens the window and runs until it is closed.
pub fn run(opts: Options) -> anyhow::Result<()> {
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([760.0, 480.0]).with_title("SuperJam").with_app_id("superjam");
    if let Some(icon) = brand::icon() {
        viewport = viewport.with_icon(icon);
    }
    let native = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    open_docs::install();
    eframe::run_native(
        "SuperJam",
        native,
        Box::new(move |cc| {
            let mut opts = opts;
            cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
            open_docs::set_waker(&cc.egui_ctx);
            // Opened by double-clicking a project in Finder: the Mac has said which one by now.
            if let Some(dir) = open_docs::take().pop() {
                if let Err(e) = sj::session::set_current(&dir) {
                    eprintln!("superjam: could not note {} as the open project: {e:#}", dir.display());
                }
                opts.session = Some(dir);
                opts.home = false;
            }
            Ok(Box::new(App::new(&cc.egui_ctx, opts)?))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
