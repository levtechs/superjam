# Move a part to another key

Brief: `docs/briefs/move-key.md`. Status: built and tested by measurement. **Nobody has listened to it yet.**

## What was done

- **Model** (`crates/song/src/model.rs`). `song::Take` has a new field, `semitones: f32` (serde default 0, skipped
  when 0; a check refuses more than 24). `Section::move_key(semis, flats)` moves three things:
  - the chords (`theory::move_chords`, spelled with the flats or sharps of the target key);
  - the bass and note-part `WNote.key` (it refuses if a note would leave 0..127);
  - each take's `semitones`.

  Drum parts are untouched.
- **Theory** (`crates/song/src/theory.rs`):
  - `key_sig` uses the same rule as the window's `key_sig`: the tonic, plus 3 for minor, so E minor = G major.
  - `shift_between` gives the smallest shift (-6..+5; a tritone goes down).
  - Also new: `move_name`, `move_chords`, `move_key_name` and `chords_sig` (guesses a key signature from chords
    when there is no other source).
- **Sound** (`crates/song/src/stretch.rs`, `takes.rs`). `stretch::shift(ch, k, semis, rate)` works in two steps:
  1. A single WSOLA stretch by `k * r` (the tempo factor times the pitch ratio).
  2. A windowed-sinc resample (Blackman, table-based) by step `r`, which returns the audio to the tempo length.

  Tempo and pitch therefore cost one stretch together. The result is cached like the tempo stretch:
  `cached_moved`, whose key also holds the semitone bits. `takes::audio_moved` and `PlacedTake.semitones` carry
  the amount through to `render_into`. At 0 semitones and the take's own tempo, the file still plays sample for
  sample.
- **Stem cache** (`crates/song/src/render.rs`). The stem cache key now also hashes `t.semitones`. This one-line
  change sits outside the files the brief assigned to me, but without it a moved take would replay the old stem.
- **Tool `set_key`** (`crates/sj/src/song_tools.rs`):
  - Arguments: `{section?, semitones?: integer -12..12 | key?: "E minor"}`. With no section, the whole song
    moves.
  - The part's current key comes from three places, in order: the idea's key, then the chords' key signature,
    then the song's key.
  - The change is one song version, so one Undo.
  - The answer reads, for example: `Moved "c" 2 semitones down, from A major to G major. The recorded playing was
    pitch-shifted to match, its timing unchanged`.
- **Idea key**. After any change to the song's revision (`set_key`, `undo_song`, `reject_song`, ...),
  `sync_idea_keys` compares each idea section's take `semitones` before and after. Where they differ, it moves
  `Idea.take.key`, `chords` and `chord_bars` in `ideas.json` by the difference. Undo therefore puts the idea's
  key back as well.
- **Guide**. The "Songs" section of `crates/sj/guide/guide.md` has a new paragraph, "Changing the key".

## Tests

- `crates/song/tests/move_key.rs` (4 tests):
  - Round trip: +2 then -2, and a key move and back, gives a byte-identical song file and identical rendered
    audio.
  - Pitch of a shifted sine, with and without a tempo stretch, within 10 cents.
  - Pitch of a shifted take rendered through the song.
  - `Em | C | G | D` moved up 2 is `F#m | D | A | E`.
  - The song still renders.
- `crates/sj/tests/move_key.rs`: drives the `set_key` tool on a scratch session. It checks:
  - a move by key name (A major to E minor gives G major, `G | C | D | G`);
  - a move of the whole song, and arguments that are refused;
  - that `ideas.json` follows, and Undo puts it back;
  - that drums are untouched.
- A unit test in `theory.rs` covers spelling and the smallest shift.
- `cargo test -p song -p sj --no-fail-fast`: all pass. `cargo build -p app -p sj`: builds.

## Measured (debug build, which is opt-level 2 here)

- An 8 s stereo take moved +2: 91 ms the first time, 0.01 ms from the cache.
- Rendering a 4-bar idea with one take moved +3: 82 ms. Moved -2: 56 ms.
- A 6-bar song with two moved takes: 167 ms.
- Pitch error on a sine: within 0.17 cents, over shifts from +12 to -7, also combined with a tempo stretch.
- Decaying plucks rendered through the song: +6.9 cents off at +3, -6.2 cents off at -2. Both are within 10 cents;
  the error comes from the WSOLA splices on a decaying sound.

## Not known / not heard

- **Nobody has listened.** The things to listen for:
  - WSOLA smear or doubling on strummed chords at ±4..6 semitones;
  - the dull "chipmunk / slowed tape" timbre (there is no formant correction);
  - attacks blurring when a tempo change and a key change are combined.
- Chords spelled against the key's convention come back respelled after a round trip; for example, Bb in E major
  becomes A#. Takes, notes and the song file still round-trip exactly when the spelling is conventional.
- Real guitar recordings were not tried. Only sines and simulated plucks were.
- The window has no button yet. The parent owns `app/`.
