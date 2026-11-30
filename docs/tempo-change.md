# Changing a song's tempo without losing anything

Brief: `docs/briefs/tempo-change.md`. Owner's update during the work: leave written parts and the existing
`set_section {tempo}` flow as they are, and focus on (1) stretching recorded takes without loss and (2)
the delay before a tempo change is heard.

## What changed

- **A take remembers the tempo it was played at.** `Take.played_bpm: Option<f64>` (`crates/song/src/model.rs`,
  serde default, left out of the file when unset). `Song::fill_played_bpm` fills it from the section tempo for
  old projects. It runs in `store::load`, `undo` and `restore`, so an old project's takes count as played at
  the tempo they sit in, which is how they always sounded. `set_take` fills it for a new take: from the old
  take of that id, then from another take of the same file, then from the section tempo. A copied take keeps
  the tempo of the recording. `jam` sets it from the jam take's bpm (`section()`) or the section tempo
  (`layer()`). `keep_phrase`'s drift warning now names the `set_take {played_bpm}` call that stretches the take
  to fit. `Section::check` keeps it within 20 to 400 bpm.
- **Takes are stretched, pitch kept** (`crates/song/src/stretch.rs`, new). The stretcher is our own WSOLA:
  - Frames are about 40 ms, at half overlap.
  - The 12 ms search is an FFT cross-correlation normalised by energy.
  - All channels share frame positions, so the stereo image stays put.
  - Attacks keep their timing. The sound is cut 4 ms before each attack, the first 15 ms of each attack is
    copied unchanged to its new time `round(t*k)`, and only the part between attacks is stretched. The first
    and last frames of each stretched part are pinned to the original samples, so the joins have no seam and
    no crossfade.
  - The parts between attacks are stretched on several threads, and the result does not depend on the
    thread count.
  - `signalsmith-stretch` was not usable: it needs bindgen 0.70 and libclang, which are not here. The WSOLA in
    `crates/capture` is mono.
- **Placing** (`crates/song/src/takes.rs`):
  - `stretch_of(take, section)` = `played_bpm / tempo`. It is 1 when the two are equal or no tempo is known.
  - `place` scales the start offset, the length available and the loop length by it.
  - `render_into` reads the untouched original file and stretches it in memory through `stretch::cached`.
    That cache holds 12 entries keyed by file path, size, modification time and ratio. The file on disk is
    never written to, and a stretched file is never stretched again.
  - At ratio 1 the original samples are read as before, so the result is bit-identical to the old path.
- `render.rs` (another worker's file): one line. The take piece's cache hash now includes the ratio.
- **`set_tempo` tool** (`crates/sj/src/song_tools.rs`):
  - `set_tempo {bpm}` scales every section so the first section in the order gets exactly `bpm`, and the others
    keep their ratio to it. `set_tempo {section, bpm}` sets one section.
  - The range is 40 to 260 bpm, as in `set_section`.
  - It is a song change like the others: `store::save`, a draft when an agent does it, and undone by `undo_song`.
  - Its answer is plain: "Tempo changed: 'verse' 120 to 125 bpm, ...; 2 recorded takes stretched to fit,
    pitch unchanged". Saying the same tempo again is refused with "the tempo is already 120 bpm; nothing
    changed".
  - The tool is in the guide (Recorded takes, Changing the tempo) and in `opencode-superjam/src/model.ts`.
- `take_cover` and the loop check in `set_take` measure the take at its played tempo, stretched.

## No information loss

- The song file stores only the tempos and each take's `played_bpm`. A take's sound is always computed from
  its original file and the ratio, so 120 to 125 to 120 brings back exactly the original samples: at the
  played tempo the stretch is skipped.
- Scaling the whole song by 125/120 and back can leave a tempo one rounding step off (93.75 is fine, 97.3 can
  come back as 97.29999999999998). `set_tempo` snaps a tempo to the nearest millionth of a bpm when it is within
  1e-9 of it (`model::snap_tempo`). So songs whose tempos are written to six decimals or fewer, which is every
  song made with the tools, come back byte-identical. A tempo with more decimals than that could still come back
  one rounding step off.
- Written parts were already computed from the tempo, and they are untouched.

## Measures

Tests: `crates/song/tests/tempo.rs` (run with `--nocapture` to see the measures) and
`crates/sj/tests/song_tools.rs::set_tempo_round_trip`.

| What | Result |
|---|---|
| 120 to 125 to 120, song file | identical, apart from rev/parent/note (sj test and song test) |
| 120 to 125 to 120, audio of every lane (takes, drums, bass, notes) | bit-identical |
| Lengths | output is `round(len * k)` samples; takes end on the section's bar line |
| Attack timing, plucks moved from 120 to 125/110/100/140 bpm | worst pluck 0.19 / 0.45 / 0.98 / 0.70 ms off its new beat (limit 1 ms) |
| Pitch, plucked G3 inside single notes | 0.00 cents at 110 to 130; -0.17 at 90; +0.17 at 160 |
| Pitch, real take (fromjam t1.wav, 116 bpm) at 100/121/136, 250 ms windows at matched times | median shift +0.95 / -0.09 / -2.19 cents. Single windows spread more (median 3 to 6 cents) because a window can fall on a note change. |
| Clicks: worst 1 ms peak of the second difference against the 50 ms around it | steady chord 7.5 to 8.3 dB against 7.5 original; plucks 18.1 to 18.5 against 18.5 original; a deliberate click scores 30.9 (so the measure does see one) |
| Looped take stretched from 132 to 125 | joins 30.8 dB against 31.8 at its played tempo (the hard pluck attacks set this figure; it does not get worse) |

## Speed

The window's path is `perform` then `stems_cached`, measured with
`cargo run -p song --example tempo_speed -- "<project>"`. Each run renders once warm, moves the section with a
take from 116 to 121 bpm, then moves it back. The project was `songs/fromjam/session`, whose takes are 25 s
files. The machine was loaded (load average about 20, with other workers building), so the figures vary by
about 2x from run to run.

| | before | after |
|---|---|---|
| Stretching one 25 s take alone | 0.29 s (one thread) | 0.09 s (threads) |
| Tempo change, from setting it to the stems being ready (perform + stems) | 0.72 s (first version) | 0.25 to 0.55 s |
| Changing back (takes play as recorded, nothing stretched) | 0.36 s | 0.20 to 0.35 s |

- perform takes 0.005 s.
- The written parts of the changed section are re-rendered (only that section, through the stem cache).
- The rest of the time is the assemble and finish passes in `render.rs`, 0.03 to 0.5 s depending on the load.
  Those belong to the open-speed worker.
- The 1 to 2 s the owner hears in the window also includes the builder's polling (50 ms), the mixer being
  rebuilt, and the song view (`get_song_events`). I did not measure those, because `app/` was not mine to
  change.

## Not done / open

- Nobody has listened. The listening files are in
  `~/Library/Application Support/superjam/testdata/tempo-change/` (README there).
- `app/` was not edited, and still needs these changes:
  - `set_tempo` added to the lists of song tools in `app/src/builder.rs` (the song tool matches, about line 562,
    and the tool description, about line 1649);
  - `set_tempo` added to `can_undo` in `app/src/ui.rs` (about line 861);
  - the Tempo control could call `set_tempo` instead of `set_section {tempo}` when the person means the whole
    song. The window keeps `bpm.round()`, which is fine: the round trip holds for whole numbers.
- The stretch cache is in memory only. The first stretch after the window opens costs about 0.1 s per take
  file.
- On slow stretches of long ringing chords (more than about 15% slower), WSOLA can sound slightly chorused.
  That case has been measured but nobody has listened to it.
