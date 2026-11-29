# Brief: SuperJam's home page

You work in `/Users/lev/code/superjam` (Rust workspace, egui 0.36). Read `AGENTS.md` first. No sound may be
played, no commits. You own only: `app/src/ui/home.rs` (new), `app/tests/home.rs` (new), and you may ADD
functions to `app/src/brand.rs` (do not change existing ones). Do NOT edit `app/src/ui.rs` or other files:
the main session wires your page in. If `cargo build` fails in a file you do not own, wait a minute and retry.

## What it is

SuperJam is getting a start page like SuperBrick's (copy its look and feel closely):
`/Users/lev/code/lego/cad/app/src/home.rs` (read it all; ignore LDraw-specific parts). It shows the
wordmark big (72 pt) with a short tagline under it, a row of big buttons, a notice line, then "Recent" project
cards with thumbnails in a wrapping grid, content width capped at about 1180 and centred, on SuperBrick's
background. Card context menu: "Open", "Show in Finder". The page returns an action; the app does the work.

## The API (keep exactly; the main session codes against it now)

```rust
// app/src/ui/home.rs  (it will be declared as `pub mod home;` inside `mod ui`)
pub enum HomeAction {
    /// Make a new project with this name and open it.
    New(String),
    /// Open this project folder.
    Open(std::path::PathBuf),
    /// Go back to the project that is open.
    Back,
}

#[derive(Default)]
pub struct Home { /* your state: the new-project name box, thumbnail cache, ... */ }

impl Home {
    /// Draws the whole page into `ui` (it fills the central area). `projects` is newest first
    /// (from `sj::session::projects()`); `current` is the open project, if any.
    pub fn ui(&mut self, ui: &mut egui::Ui, projects: &[sj::session::Project], current: Option<&std::path::Path>) -> Option<HomeAction>;
}
```

`sj::session::Project { name: String, dir: PathBuf, changed: SystemTime }`. Demo projects have names starting
"Demo - "; show them in their own row "Songs to look at first" after "Recent" (without the prefix on the card),
or mark them clearly, your choice, but keep the person's own projects first.

## Details

- Buttons: "New project" (opens a small inline name box with Create, Enter creates; default name "Jam on
  <weekday>" or similar, any name the person types), "Back to <name>" when `current` is Some.
  "Show in Finder" uses `open -R <dir>` (reveal; NEVER plain `open <dir>`: a `.sj` folder is a package the
  app cannot open as a document, which shows an error).
- Wordmark: add `pub fn wordmark(ui: &mut egui::Ui, height: f32) -> egui::Response` to `brand.rs`, using
  `app/assets/wordmark.png` (dark theme) and `wordmark-light-bg.png` (light theme), like SuperBrick's.
  Tagline: "Jam first. Keep the good bits. Finish the song with your agent."
- Thumbnail per card, cached by (dir, modification time of `<dir>/song.json`): load the song with
  `song::store::load(dir)` (returns `Result<Option<Song>>`), lay its `order` out left to right, each placed
  section a block as wide as its length (bars × beats per bar / tempo; `Section { id, bars, tempo, meter:
  [u8;2], chords, drums, bass, parts, takes }`), with thin rows showing which lanes play in it (drums if
  `drums`, bass if `bass`, guitar/keys/lead/voice from `parts` keys and `takes` lanes) in the app's lane
  colours (`crate::widgets::target_colour(name)`), on SuperBrick's dark tile look. A project with no song
  shows an empty tile with "No song yet". Paint it with the egui painter (no textures needed). Load songs off
  the UI thread or cache them so the page stays smooth with 50 projects.
- Under the thumbnail: name, then "ago · N parts · m:ss" (use `crate::widgets::ago(ms_since_epoch: u128)`).
- The whole card is the click target; hover highlight like SuperBrick.
- Dark and light theme both look right.

## Test

`app/tests/home.rs` with `egui_kittest` (see `app/tests/ui.rs` for the harness pattern: `Harness::builder()
.with_size(..).wgpu().build_ui_state(..)` and `render()` to a PNG under `target/shots/`): make a temp folder
with three projects (copy two of `~/Library/Application Support/superjam/projects/Demo - *.sj` with their
`song.json`, plus one empty project folder `x.sj` with an empty `state.json` if needed), list them with
`sj::session::projects()` after setting `SJ_PROJECTS` to the temp folder (`unsafe { std::env::set_var }`),
draw the page, check the cards and buttons exist by label, click "New project", type a name, press Enter and
check `HomeAction::New(name)` comes back; click a card and check `Open(dir)`. Save screenshots
`target/shots/60-home-dark.png` and `61-home-light.png`, and look at them yourself.

## Done means

`cargo test -p app --test home` passes, the pictures look as good as SuperBrick's start page, and you tell the
parent: `~/.claude/skills/opencode-subagents/oc.sh --tell "..."`.
