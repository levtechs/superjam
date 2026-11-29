# Brief: "Play it yourself" (parts the agent wrote, handed to the person to play)

You are a subagent working in `/Users/lev/code/superjam` (Rust workspace, egui 0.36 window in `app/`, agent
tools in `crates/sj`). Other workers and the coordinator are editing this tree at the same time. No commits.
Never play sound, never open the microphone, never change system settings, no installs. Stop by **05:40**
local time (run `date` to see it) and report with `--tell` half-way and at the end.

## Why

The owner plays guitar and sings. When his agent writes a part he did not play (a bass line, a second guitar,
a lead, keys), a built-in instrument plays it. He asked for one more choice: **the agent writes the part and he
plays it himself**. Today there is no way to see what a written part is, so he cannot learn it. Build that.

## What to build

1. **`crates/song/src/playtab.rs`** (new, exported from `crates/song/src/lib.rs`): turn what a section plays
   on one lane into something a guitarist can read.
   - Input: a `Song`, a section id, a lane (`bass`, `guitar`, `keys`, `lead`). Use the performed notes
     (`song::perform`, as `get_song_events` in `crates/sj/src/song_tools.rs` does), limited to the first pass
     of that section, so generated bass styles work as well as written notes.
   - Output, as text in a fixed-width layout:
     - a **chord chart**: one cell per bar with the section's chords;
     - **tab**: 6 lines for guitar (standard tuning E A D G B E), 4 for bass (E A D G), one bar per group,
       16 columns per 4/4 bar (use the section's meter), fret numbers placed on the lowest sensible position
       (prefer frets 0 to 7, keep neighbouring notes on nearby frets; chords put notes on separate strings;
       notes too low for the instrument go up an octave and the header says so). A part for bass is shown as
       bass tab; guitar, lead and keys as guitar tab (keys: say "arranged for guitar", top notes if a chord
       has more than 6 notes or cannot be fingered);
     - a plain **one-line summary**: "8 bars at 116 bpm, mostly eighth notes, lowest note E, highest B".
   - Notes between grid lines go to the nearest column. Long lists wrap at 4 bars per row.
   - Tests in the same file: a known scale comes out on the expected strings and frets; a bass root-and-fifth
     line in E is `0` and `2` on the right strings; deterministic.
2. **Tool `part_for_playing {section, lane}`** in `crates/sj/src/song_tools.rs` (wire it where the other song
   tools are listed and dispatched; add one line to the "Songs" guide topic in `crates/sj/guide/`): returns
   the text above, so an agent can hand it to the person in chat too. Read-only.
3. **Window: `app/src/ui/playit.rs`** (new child module of `ui`; add `mod playit;` and at most a few hook
   lines in `app/src/ui.rs` and `app/src/ui/song.rs`, re-reading those files right before each edit because
   the coordinator edits them too).
   - In the Song tab header row, when a section (not the practice loop, not the whole song) is looping, a
     button **"Play a part myself"**. It opens a window or popup (not a dock tab) titled
     `Play it yourself: <part name>`.
   - It lists the lanes that have something written or generated in that section (Bass, Guitar, Keys, Lead),
     skipping lanes that only hold the person's own takes. Picking one shows the chord chart, the tab and the
     summary in a monospace font, scrollable.
   - Three steps as buttons, in plain words, each going through the existing helpers on `St` (`call_undo`,
     `call_say`, `set_live`), never around them:
     1. **"Silence the built-in <lane> while I play"**: mutes that lane (`set_mix {target, mute: true}`), and
        back.
     2. **"Listen"**: the same as the top bar's Listen (only on the person's click; in tests there is no
        sound card and a stand-in player is used). Set the Jam tab's "Keep as" to the matching lane (Bass is
        "Bass, from my guitar" there; look at `LANES` and `JamSt.lane` in `app/src/ui/jam.rs`) and say that
        K keeps the take on this part.
     3. **"Use my take instead of the built-in one"**: enabled once the section has a take of the person's on
        that lane; removes the written or generated part (`remove_from_song {section, part: <lane>}`, check
        the tool's real argument for each lane in `song_tools.rs`) and unmutes the lane. Undo must bring the
        part back (use `call_undo`).
   - Text the tool cannot produce (for example a lane with nothing) is said plainly, not as an error code.
4. **Test `app/tests/playit.rs`** in the style of `app/tests/jam.rs` and `app/tests/projects.rs` (kittest,
   no sound card, own temp folder): an agent writes a section with a bass style and a written lead through
   `sj::tools::call`; the window loops it; "Play a part myself" shows tab text containing fret numbers for
   Bass and for Lead; silence it; a stand-in phrase is played and kept; "Use my take instead" removes the
   built-in part; Undo brings it back. Save pictures to `target/shots/40-playit-*.png` and look at them.
5. **`docs/play-it-yourself.md`**: what it does, what the tab cannot show (rhythm is only as fine as the
   grid, no bends or slides, fingering is a guess), what you tried and what passed, what is left.

## Rules

- Files you own: the three new files, the new test, the new doc. Elsewhere only the small additive edits
  named above. Do not touch `crates/jam`, `crates/render`, `crates/pedal`, `app/src/engine.rs`,
  `app/src/builder.rs` (ask the coordinator with `--tell` if you need something from the builder).
- Build with `cargo build -p app -p sj`; test with `cargo test -p song -p sj` and
  `cargo test -p app --test playit`. Before you finish, `cargo test -p app --no-fail-fast` must pass. If the
  workspace does not build because someone else is mid-edit, wait a minute and retry.
- The disk is nearly full (about 11 GB free). Do not create other build folders, do not copy the kit or the
  songs, keep scratch files small.
- Words on screen are for a guitarist who has never used music software: no "lane", "part id", "MIDI",
  "mute target". Say "the built-in bass", "your take".
- In your final message give: what works, each check you ran with its result, what you did not finish.
