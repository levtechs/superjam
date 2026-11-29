# Play it yourself

When the agent writes a part the person did not play (a bass line, a second guitar, a lead, keys), the person
can now learn it from the screen, play it, and keep their own take in place of the built-in instrument.

## What it does

- **`song::playtab`** (`crates/song/src/playtab.rs`) writes what one section plays on one part as text a
  guitarist can read. It uses the performed notes (`song::perform`, the first time through the section), so a
  generated bass style comes out the same way as written notes do. It gives:
  - a header line saying what this is: "Bass tab, strings E A D G", "Guitar tab in standard tuning",
    "arranged for guitar" for keys, and any octave moves ("3 notes too low for the bass are shown an octave
    up") or "top notes only" for chords that cannot be fingered;
  - a summary line, for example "4 bars at 104 bpm, mostly eighth notes, lowest note G, highest E";
  - a chord chart with one cell per bar, four bars per row;
  - tab: 6 strings for guitar, lead and keys, 4 for bass. Each bar has as many columns as the section's meter
    gives sixteenths (16 in 4/4), with a "1 e + a" count line above and the chord names above that. There are
    four bars per row. Notes between grid lines go to the nearest column.
  - Fingering is chosen by a small search: each note (or chord) gets a string and fret, preferring frets 0 to 7
    and frets close to the previous note's. A chord's notes go on separate strings.
- **Tool `part_for_playing {section, lane}`** (`crates/sj/src/song_tools.rs`, with a line in the Songs topic of
  `crates/sj/guide/guide.md`) returns that text so an agent can paste it into chat. It is read-only.
- **Window** (`app/src/ui/playit.rs`). While a section loops, the Song tab's header has a **Play a part myself**
  button. It opens a window titled `Play it yourself: <section>` that does the following:
  - It lists the parts the built-in band plays in that section (Bass, Guitar, Keys, Lead). Picking one shows
    the summary, the chords and the tab in a monospace font, with scrolling.
  - **1. Silence the built-in bass while I play** (or Bring back) goes through `call_say("set_mix", {target, mute})`.
  - **2. Listen** works like the top bar's Listen. It sets Jam's "Keep as" to the matching choice (bass becomes
    "Bass, from my guitar"; keys become guitar), starts the loop if it is stopped, and says to press K.
  - **3. Use my take instead of the built-in one** is enabled once the section has a take of the person's for
    that part. It runs `remove_from_song {section, part}` through `call_undo`, then unmutes the part. Undo
    brings the built-in part back.
  - A line names the parts where the person's own playing is used ("Your own playing is used for the bass
    here."). A section with nothing to learn, or a part that plays nothing yet, gets a plain sentence instead.
  - The window's state is kept in egui's memory, so `St` has no new fields. The hooks are `mod playit;` and one
    `playit_window` call in `app/src/ui.rs`, and one `playit_button` call in `app/src/ui/song.rs`.

## What the tab cannot show

- The rhythm is only as fine as the sixteenth grid. Triplets and swing are rounded to the nearest column, and
  a note's length is not drawn: you see where it starts, not how long it rings.
- There are no bends, slides, hammer-ons, vibrato or dynamics. Velocity is dropped.
- The fingering is a guess. It is playable, but a player may prefer another position. A lead line above the
  12th fret stays up there.
- Keys are "arranged for guitar": voicings with more than six notes, or that cannot be fingered, keep their
  top notes.
- Only the first pass of the section is shown. A generated part that varies on later passes is not shown.

## What was tried and what passed

- `cargo test -p song playtab`: 5 tests pass. They cover E minor pentatonic in open position on the expected
  strings and frets; C major in first position; a bass root and fifth in E coming out as `0` and `2` on the
  right strings; a chord on separate strings plus the chord chart; and the same text twice from a performed
  song (deterministic).
- `cargo test -p app --test playit` passes. In it, an agent writes "verse" with a root8 bass style and a
  written lead through `sj::tools::call` and loops it. The test then:
  - opens the window and shows the Bass tab (frets on the E string) and the Lead tab, matched exactly against
    `playtab` output;
  - silences the bass (the part stays in the song);
  - checks that "Use my take" is disabled at first;
  - presses the window's Listen (Keep as goes to bass), lets the stand-in play, and presses K, which puts a bass
    take on the verse;
  - uses the take, which removes the built-in bass and unmutes it;
  - runs Undo, which brings the built-in bass back.
  Pictures are in `target/shots/40-playit-*.png`. I looked at them: the bass tab and the lead tab read right,
  and after use only Lead is listed.
- The full checks (`cargo test -p song -p sj`, `cargo test -p app --no-fail-fast`) are listed in the final
  report.

## What is left

- The coordinator could add `part_for_playing` to the read-only list in `app/src/builder.rs` (the filter that
  hides read-only calls from the Agents log). I did not touch the builder.
- Undo brings the built-in part back but leaves it unmuted, so it plays together with the person's take.
  Silence it again (step 1), or remove the take, to hear one of them.
- The stand-in take is 5 bars and only the first 4 are used. That is Jam's existing behaviour, not something
  new here.
- No note lengths or ties in the tab. A rhythm line (or a picture of the notes) would help with sustained
  parts.
