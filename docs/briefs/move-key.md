# Move a part to another key, as easily as the tempo fix

You are working in the SuperJam repository (`/Users/lev/code/superjam`, Rust workspace). Read `AGENTS.md` first.
Never play sound. No commits. The disk is nearly full: keep scratch tiny, no release builds, delete anything
you make outside the repo when done.

## Why

The owner jams ideas on guitar; ideas often come out in different keys (one in E minor, the next in A major).
The window already says so ("Idea C is in A major, the rest in E minor") and offers "Hear the change". For a
tempo mismatch it also offers a one-click fix ("Play Idea B at 104", tool `set_tempo`, lossless: recorded takes
are stretched from their untouched original files, `played_bpm` on `song::Take`, `crates/song/src/stretch.rs`,
`takes::stretch_of`, `takes::audio_at`, `stretch::cached`). The key needs the same.

## What to build

1. **Model**: `song::Take` gains `semitones: f32` (serde default 0, skipped when 0): how far the take is moved
   from how it was played. Rendering pitch-shifts the take from the untouched original (stretch by the pitch
   ratio with the existing WSOLA, then resample back to length, or a better method if you have one), cached like
   the tempo stretch and combined with it (one stretch for both). Moving +2 then -2 must give back exactly the
   original song file and bit-identical audio, like the tempo round trip.
2. **Tool `set_key {section, semitones | key}`** in `crates/sj/src/song_tools.rs` (beside `set_tempo`): moves
   one part (or with no section, the whole song). It shifts the section's chords (spelling sensibly: prefer the
   flats/sharps of the target key), written notes of note parts and the bass (`WNote.key`), and each take's
   `semitones`. Drum parts are untouched. With `key` ("E minor", "G major", ...), work out the smallest shift
   (-6..+6) that makes the part's key signature match (E minor and G major count as one key; the window's
   `key_sig` in `app/src/builder.rs` shows the rule). The answer says what moved, by how much ("2 semitones
   down"), and that recorded playing was pitch-shifted. It is one song version (one Undo). Add it to the guide
   (`crates/sj/guide/guide.md`, "Songs" topic) in one or two lines.
3. **Idea key**: when a section that is an idea moves, its `jam::Idea.take.key` in `<project>/ideas.json`
   should say the new key (see `jam::load_ideas` / `save_ideas`). Do this in the tool (the tool can read and
   write `ideas.json` in the session folder).
4. **Tests**: round trip exactness (+2 then -2, and a key move and back), a pitch check on a shifted take
   (a sine or a simulated guitar from `analyze::sim`: the measured pitch moves by the semitones within 10
   cents), chords spelled right ("Em | C | G | D" up 2 is "F#m | D | A | E"), and the song still renders.
   Put them in `crates/song/tests/move_key.rs` and/or `crates/sj` tests.
5. **Speed**: moving a 4-bar idea with one take must be ready to hear in well under a second on this machine
   (debug build is fine to measure; say what you measured).

## Files you own

`crates/song/src/{model.rs,takes.rs,stretch.rs,theory.rs}` (additive changes), `crates/song/tests/`,
`crates/sj/src/song_tools.rs` (the new tool and its registration), `crates/sj/guide/guide.md`. Do not edit
anything in `app/`; tell me (the parent) in your final message the exact tool name and arguments so I can add
the button in the window, and whether the answer text is good to show to the person as is.

## Done means

`cargo test -p song -p sj` passes, `cargo build -p app -p sj` builds, and `docs/move-key.md` says what was
done, what was measured, and what nobody has listened to yet. Report to the parent with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."` when done (one message).
