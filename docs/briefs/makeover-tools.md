# Worker: track tools (MCP and `sj call`)

Read `makeover-common.md` first.

You own: new `crates/sj/src/track_tools.rs` (more new files under `crates/sj/src/` are fine), the tool registration
in `crates/sj/src/tools.rs` and `crates/sj/src/mcp.rs`, small edits in `crates/sj/src/song_tools.rs` (get_state,
render_song answer, the draft code) and `crates/song/src/draft.rs`, a new guide topic in `crates/sj/guide/guide.md`.

Build, in this order (the window worker calls your tools from the GUI, so do 1 first and tell the parent when it's in):
1. The tools in `docs/song-v2.md` section 5, except review: `get_tracks`, `add_track`, `set_track`, `remove_track`,
   `set_clip`, `remove_clip`, `set_curve`, `add_bus`, `set_bus`, `remove_bus`, `add_kit`, `add_sampler`,
   `list_sounds`. Follow how `song_tools.rs` tools load the song, make a version (agent = draft), write `log.jsonl`
   and answer. `set_clip` with `text` uses `model::parse_notes` style text ("bar.beat KEY LEN VEL", bars and beats
   from 1, a kit row name instead of a note name for kits); check every note is inside the section (or at most one
   bar before it) and every kit row exists. Check sounds exist (`inst` list, custom instruments, library kits and
   samplers, built-in kits `naked-drums` and `club` from the sounds worker), blocks exist (the library search code),
   files exist, buses exist, curve params are valid for the track (`level`, `pan`, `send:<bus>`, `fx:<name>`,
   `fx:<name>.<option>` with a real option id, `sound:<control>`).
2. `apply_song_change` (section 2 and 3 of the spec): scope rules, `replace_all`, renames, library items saved straight
   to `library.json` (`tracks::Library`), all checks before writing, one version, the answer: per track and section
   a short line ("Kick drop-1: 96 notes (+96)"), warnings, and what of the person's edits since the agent's base it
   would undo (compare with the person's kept song: `accepted-song.json` / draft.rs). It must take 5,000 notes in
   well under 100 ms (measure it).
3. `review_draft` and `keep_draft {paths}`: the tree and partial keep (the kept song = the person's kept song with the
   chosen nodes taken from the draft). Paths as in the spec. Window and agents both use them.
4. `get_state` and the song-draft footer mention the free tracks briefly. `render_song` answers per track using the
   renderer worker's per-track numbers once they exist (ask the parent).
5. Guide topic `Tracks` in `crates/sj/guide/guide.md`: short, for agents: tracks, clips, kits, samplers, curves,
   buses, ducks, the change format and the `superjam` Python package (`sj run script.py`; the parent writes the
   package at `python/superjam/`, with its own README), and the rule: a hit or note is a note; a sound is a kit row,
   sampler or instrument; a piece of a recording is an audio clip with its recipe; baked audio only when nothing else
   holds it, with `made_by`.

Test each tool through `sj call` on a scratch project made with `SJ_SESSION=<scratch dir>` (never the person's
projects) and in Rust tests.
