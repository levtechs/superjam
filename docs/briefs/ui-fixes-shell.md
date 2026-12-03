# UI fixes: the window shell and start page (worker "shell")

Read `docs/briefs/ui-fixes-common.md` first. You own `app/src/ui.rs`, `app/src/ui/home.rs`, `app/src/ui/review.rs`,
`app/src/widgets.rs`, `app/src/ui/takes.rs`, `app/src/ui/playit.rs`, and any new file you make for the start page.
The seq worker will make two small changes in `ui.rs` (adding an Editor dock tab and removing the Drums tab): leave
those to it. Your project copy: `target/tmp/ui/shell/projects/`.

1. Start page: "look at superbrick and how it lists/unlists project. copy that behavior. i want to be able to list
   song 1 etc" and "copy superbrick home page with the buttons at the top and the listed/unlisted". SuperBrick is in
   `/Users/lev/code/lego/cad`: `app/src/home.rs` (big buttons on top, Recent/Unlisted tabs, a List button,
   right-click: Show in Finder / List under Recent / Unlist from Recent / Remove from list) and
   `crates/ops/src/recent.rs` (recent and unlisted lists in prefs, `set_listed`, projects made outside the app start
   unlisted). Do the same in SuperJam: projects an agent or the `sj` CLI made (any project outside the projects
   folder the window has not opened yet, e.g. /Users/lev/projects/happy3) show under Unlisted until listed; the person
   can list, unlist and rename. Keep what the current start page does that still matters (new project, recent
   projects, demos) and drop the rest.
2. Top bar at any width: "the volume sliders in top right overlap with layout/panels button if the window too narrow.
   if not enough space then shrink them until they become dots where their color represents state
   (green/yellow/red/etc), they aren't super important however the theme button can also overlap with the other
   buttons. make sure to consider all edge cases of this stuff." Nothing in the top bar may overlap at any width
   (try 640, 800, 1000, 1400 wide; long project names; a draft pending; recording on). Shrink in order of importance.
3. The draft bar (`draft_bar`, the long "SONG DRAFT / your agent ... / Hear it before / with changes / Choose what to
   keep ..." strip): "move ... to the agents panel, but keep it stuck to the top/pinned somewhere". It goes to the top
   of the Agents panel, pinned there. Elsewhere only a small sign that a draft waits (e.g. a dot or count on the Agents
   tab, or one small button in the top bar that opens the Agents panel). Keep/Undo/Hear-it must stay one click away
   from the Agents panel.
4. Export: "move export button to file menu". The File menu already has "Export the song"; make it the place (with
   "every track as its own file" if that exists in the builder's Export job). The song worker removes the Song-tab
   button.
5. "should reduce the number of popup windows. each would be better as a panel": turn the take editor
   (`takes.rs`, "Your X in Y") and "Play it yourself" (`playit.rs`) into panels (dock tabs or panels inside the
   panel they belong to). Find any other `egui::Window` in your files and do the same.
6. Anything else in your files that a natural key, a drag or a better place already covers: remove it.
