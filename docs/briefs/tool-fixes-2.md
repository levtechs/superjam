# Brief: second round of tool fixes (from an agent that built a song around the owner's playing)

Same rules as before: `/Users/lev/code/superjam`, owner asleep, no questions, no sound, no commits. Stop by
**05:30** (check `date`). Report half-way and at the end with `oc.sh --tell`.
You own for this job: `crates/sj/src/{tools,song_tools,jam_tools,guide}.rs`, `crates/sj/guide/`, `crates/song/**`,
`crates/band/src/edit.rs`. Do not edit `app/`, `crates/jam`, `crates/render/src/mix.rs`, `crates/analyze`
(another worker is in it). Re-read a file before each edit: I may make small edits in `crates/sj/src/session.rs`
and `main.rs`.

Read `~/Library/Application Support/superjam/songs/fromjam/out/notes.md` (section on tool problems) and
`docs/reviews/new-user-3.md`. Already fixed, leave alone: `keep_phrase` ranges, `set_mix` on drums and master,
the chord warning in `bass_from_take`.

Fix, most useful first:
1. **A new part quietly gets a strange tempo.** In review 3 an agent's new "intro" copied 74 bpm from one idea
   while the rest of the song was at 96 to 124, and had bass only. `set_section` for a new section with no tempo
   must take the tempo of the part it will sit next to in the order (else the most common tempo in the order),
   and its answer must say which tempo it took and from where. After `set_section`, `set_song` and `render_song`,
   add a short "Check" line listing parts in the order that have no drums, no bass, no chords, or nothing at all,
   and parts whose tempo differs from both neighbours by more than 15%. Plain words, one line each.
2. **Chord reads disagree** between `read_recording` and `keep_phrase` and give no confidence per bar. Make both
   use the same reading for the same stretch, and return per-bar confidence in data (and mark unsure bars with a
   `?` in the text).
3. **`set_part` notes**: a chord written without a length is rejected, and two different note counts are
   reported. Give a chord the default length the single notes get, and report one count.
4. **`render_song` picture** draws the lead lane where nothing plays, and names repeats `verse2`. Draw only what
   sounds, and label repeats as "verse (2nd time)".
5. **`set_take`** always answers the file's full length; `get_song` "from bar" wording is unclear. Say the bars
   the take actually covers in the section, and whether it loops.
6. **Intent metrics**: the list of metric names is only shown by an error. Put it in the guide topic for blocks
   and in `get_guide` output, each with one plain sentence and which way is "more"; say there which metrics
   fight a compressor (`range_db`, `crest_db`) and that send-style effects (echo, room) should usually have no
   intent.
7. **`copy_from`** copies part levels without saying. Say what was copied (chords, drums, bass, parts, levels).
8. **Renders pile up**: each full render leaves a 42 MB WAV in `<session>/renders/`. Keep the newest 3 full-song
   WAVs there and delete older ones made by the same tool (never touch a file the caller named with `path`).
9. **"Simpler" removed a hit the person placed by hand** in the Drums tab (review 3), while "Busier" kept it.
   In `crates/band/src/edit.rs`, edits must keep hand-placed hits if the pattern marks them (see
   `crates/band/src/hand.rs` and how `app/src/ui/drums.rs` writes them; read only, do not edit `app/`). If the
   data cannot tell hand-placed hits apart, say so in your report instead of guessing.

For each fix: try it through `./target/debug/sj call ...` on a scratch session (set `SJ_SESSION` to a folder in
your scratchpad), and add or extend a test where the crate has tests. `cargo build -p sj -p app` and
`cargo test -p song -p sj -p band` must pass at the end. Add a section "Fixes after the song built on the owner's
playing" to `docs/song-results.md`: what changed, new data fields, what is left.
Disk is tight: only the workspace `target/`, small scratch files.
