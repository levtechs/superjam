# Results: instruments and whole songs

Worker brief: `docs/briefs/song.md`. Crates: `crates/inst`, `crates/song`, `crates/sj/src/song_tools.rs`, guide topic
`## Songs`, plus additive edits to `crates/kit/src/{sfz,player}.rs` and minimal wiring in sj.

## What works

### `crates/inst` (fixed API: `Note`, `Instrument`, `load`, `list`)
- `bass`: the Growlybass sampled electric bass (CC0), loaded through the `kit` SFZ loader. It lives in
  `~/Library/Application Support/superjam/instruments/growlybass` (343 MB; the download worked). It uses the
  `growlybass_dirty.sfz` mapping. Features:
  - 4 velocity layers, with `amp_velcurve_N` honoured.
  - Random round robins that never repeat on the same key, so no machine-gun repeats.
  - Pitch from `pitch_keycenter` with Hermite resampling.
  - Note-off with `ampeg_release`, and release samples (`trigger=release`, `rt_decay`).
  - A 35 ms release for legato, when the next note follows straight on.

  Growlybass is mapped one octave above sounding pitch. `inst` takes real MIDI pitch and shifts it, so the
  range is (24, 67). If the samples are missing, `load("bass")` falls back to `synth-bass` (its name then
  says so).
- Synthesised in code, all dry:
  - `keys`: FM electric piano.
  - `organ`: drawbars, percussion and key click.
  - `guitar`: extended Karplus-Strong clean pluck. Strums are staggered string by string, with down and up
    strokes.
  - `lead`: a monophonic saw and pulse voice with glide, delayed vibrato and breath.

  Aliases: `electric-bass`, `growlybass`, `epiano`, `rhodes`.
- Human timing and loudness spread on every instrument, deterministic for a seed. Notes of one chord move
  together.

### `crates/kit` (additive only)
- `sfz.rs` reads these new opcodes: `pitch_keycenter`, `lorand`/`hirand`, `ampeg_attack`, `ampeg_release`,
  `amp_random`, `rt_decay`, `trigger`, `amp_velcurve_N`.
- `Sfz.release` holds the release regions. They were skipped before, so drum behaviour is unchanged.
- `player.rs`: `Kit::render_straight(&[TimedHit], total_s, out_rate, seed)` is a non-looping render at any
  rate, with the same round-robin and choke logic. `kit::hermite` is exported. `render_loop` is untouched.

### `crates/song`
- Model (JSON in the session folder):
  - A song has a title, key, style, seed, sections, an order (repeats allowed) and an ending (`ring`, `stop`
    or `fade`).
  - A section has an id, bars, tempo, meter, chords as bar text (`"E | A B | % | C#m . . B"`), drums, bass,
    note parts `guitar`/`keys`/`lead`, and takes.
  - Time is whole ticks at 960 per quarter note. Each section has its own tempo and meter.
- Drums. A part is one of:
  - a groove from the band index by id or by words, played as recorded; or
  - a tab, humanized by the feel model.

  On top of that it takes `edits` (half time, ride, busier, ...), `fill` (`end`, `none` or `every N`), `crash`,
  `intensity` (0 to 1) and `tightness`/`dynamics`/`feel`.
  - Recorded grooves tile their non-fill bars. Every repeat of a section continues further into the recording,
    so repeats are not identical.
  - Fill bars come from the drummer's own recorded fills when intensity is 0.45 or more, otherwise from
    `band::edit::add_fill`. They go on the last bar before a different section, with a crash and kick on the
    next downbeat.
- Bass: a `band` style (root8, root5, walking, bossa, funk16, onedrop, halftime, waltz). By default it locks to
  the kick (`follow_kick`). It also takes `busier`, `simpler`, `octave_jumps` and `vel`, or written notes.
- Note parts: written notes (`"3.2.1 E4 1/8 90"`, chords with `+`, triplets `1/8t`) or one of 12 comping
  patterns: `strum8 ballad power8 held halves stabs offbeat pump8 arp8 arp16 bossa charleston`.
  - Guitar uses barre or power voicings. Keys use voice leading.
  - A lane can switch instrument per section, for example keys in the verse and organ in the chorus.
- Takes: recorded WAV files placed in a lane (`guitar`, `lead`, `bass`, `keys`) at a bar of a section.
  - Optional source offset, length in bars, gain and looping. Loop length is the file rounded to whole bars,
    with 12 ms crossfades at the joins.
  - Files can be any rate, mono or stereo.
- Render:
  - Drums are one `render_straight` through the whole song, so tails ring across section borders. Each
    instrument is one pass over the whole song.
  - Everything is built into a `render::Loops` the length of the song and goes through `render::mix::render`
    (passes 1) with the session's block chains.
  - Guitar is double-tracked and panned ±0.7; hats are panned -0.3.
  - The `fade` ending is supported. The result is deterministic for a seed.
- Versions: every save writes `song-<rev>.json` and `song.json`. Undo goes to the parent version, and
  `restore(rev)` brings back any version.

### Song tools (`crates/sj/src/song_tools.rs`, 15 tools)
- `get_song`, `set_song`, `set_section`, `find_grooves`, `set_drums`, `set_bass`, `set_part`, `set_take`,
  `remove_from_song`, `undo_song`, `render_song`, `set_song_loop`, `get_song_options`, `get_song_events`,
  `export_song_wav`.
- Wiring in `tools.rs` is 3 lines: the `defs.extend` call, one dispatch arm, and one line in `set_loop` that
  clears the section loop.
- `render_song` answers with:
  - whole-song numbers;
  - one row per section: start time, LUFS, peak, brightness, low end, width, and the dry level of each source;
  - one picture: the spectrogram with section borders and names, one lane per part showing where it plays, a
    LUFS bar per section, and a time axis.

  It writes `renders/<name>.wav` (24-bit, 48 kHz).
- `set_song_loop {section}` makes a song section the loop that blocks are built and checked against.
  `LoopCfg.section` is `serde(default)`, so old sessions load unchanged. The section is played twice, without a
  crash, and the second pass is kept so that tails wrap. `""` returns to the standard loop.
- The guide topic `## Songs` covers the steps, arrangement shapes for rock, jazz and bossa, how drums, bass and
  chords lock together, fills and intensity, how to vary sections, takes, and what to check in the render.

### Data shapes for the lead's `crates/jam` (`sj call --json`)
- `get_song_events {since?: rev}`. Data:
  ```
  {rev, title, end_s, total_s,
   sections: [{id, name, nth, start_s, dur_s, start_bar, bars, tempo, meter: "4/4"}],
   lanes: {kick|snare|hats|cymbals|toms|bass|guitar|keys|lead: [{t_s, dur_s, key, vel, inst?}]},
   instruments: {lane: "keys,organ"},
   takes: [{id, lane, section, nth, name, start_s, dur_s, looped}],
   changed: {since, sections: [ids], removed: [ids], order: bool, song: bool} | null,
   notes: [text]}
  ```
- `export_song_wav {start_s?, len_s?, name?}`. Data: `{path, rev, start_s, len_s, rate}`.
- The field names of `Section`, `DrumPart` and `BassPart` are stable.

## Measured
- Tests: `cargo test -p song -p inst --release` passes everything: song has 6 integration tests and 2 unit tests
  (19.6 s); inst has 4.
  - Same seed gives bit-identical audio, and there is no clipping.
  - Section borders land on the right sample. A tempo change (120 to 132 bpm) is honoured: the chorus hits sit
    on the 132 grid.
  - Drums are off the grid by human amounts: mean -6.0 ms (slightly ahead), sd 20.6 ms, and only 2% of hits are
    within 0.5 ms of the grid.
  - Bass plays the chord root on every bar's downbeat.
  - Takes land within 3 samples of their bar and loop seamlessly.
  - The section loop has the section's length.
  - Bass pitch is within 25 cents, and repeats differ.
  - Strums are staggered.
- Demo song "Open Road" was written entirely with `sj call`, in session
  `/private/tmp/claude-501/-Users-lev-code-superjam/21e31f35-3355-4acc-974c-860fb7f382f8/scratchpad/demo`
  (version 52). WAV: `.../scratchpad/demo/renders/open-road-final.wav`.
  - Rock in E at 122 bpm. Order: intro, verse (16), chorus (8), verse2, chorus, bridge (half time), chorus,
    chorus, outro. 2:28 long.
  - Render time: 7.0 s on an idle machine, 15.7 s while other workers were building (Apple Silicon, release
    build).
  - Whole song: -16.1 LUFS, peak -0.2 dBFS, crest 20 dB, width 0.32, 17 master-limiter catches.
  - Per section: verse -18.2, chorus -14.6 (+3.6 LU), bridge -18.6, outro -15.5.
  - Fixes made from reading the numbers and picture:
    - The mix was mono (width 0.00), fixed with the guitar double-track and hat pan.
    - The chorus lift was only +1.5 LU, fixed with verse intensity and part levels.
    - Organ was silently played as keys, fixed with per-section instruments.
    - Recorded grooves drifted up to 30 ms per bar; each bar is now re-centred on the groove's own lean.

## Decisions
- Grooves play as recorded, not re-quantized. Each copied bar is moved so its mean offset equals the drummer's
  overall lean, clamped to -8 to +4 ms. This keeps the per-hit feel and removes bar-to-bar drift, which
  sounded like a sloppy edit at tempo changes.
- The drum crash and fill go only where the section changes, and only if the part asks for them (the default
  is `fill: "end", crash: true`).
- Chords are bar text, not tick lists. Several chords in a bar split it evenly, and `.` holds the previous
  chord for a beat. This is easier for agents to write; ticks are used internally.
- Guitar double-tracking happens in the song render, not in `inst`, so the instrument stays a dry mono-ish
  source.
- The song is stored in the session root (`song.json`, `song-<rev>.json`). There is one song per session.
- `bass` uses the "dirty" Growlybass articulation: it is the most live-rock tone, and the amp blocks shape it
  further.

## Not done / not verified
- Not listened to by a human. "Sounds like a band" is judged only by the numbers and pictures.
- The level trims (`trim_db` in `song/src/render.rs`) are 0 dB. Balancing relies on the parts' `vel` and the
  session gains.
- In the demo, the verse kick is weak (-36 dB dry vs -24 dB in the chorus). That comes from that drummer's
  playing in the chosen groove; a different groove or edit would fix it.
- Requests to other crates (not done because they are not my files):
  - `band::follow::search_words("rock ...")` often ranks sparse or shuffle grooves first. A backbeat-aware
    ranking would help. Known good straight rock grooves: drummer7/session2/1, drummer3/session1/12 and 13,
    drummer1/session3/18.
  - `pedal` has no pan block, so stereo placement is hard-coded in the song render.
- Takes assume the file was recorded at the section's tempo; there is no time-stretching.
- No MCP-level tests for the song tools. They were exercised by hand through `sj call` (see the demo).
- `crates/song/tests/debug.rs` holds two ignored diagnostic tests (`straight_rock` groove scanner, `stem_widths`).
  They were kept as tools.

## Fixes after the first songs

Brief: `docs/briefs/tool-fixes.md`. The fixes come from the "Tool problems" notes of the funk, bossa and rise
agents. Tests: `cargo test -p song -p inst -p sj -p render` passes. The new tests are `crates/sj/tests/song_tools.rs`
(`song_tool_fixes`, `song_drafts`) and `crates/sj/tests/recordings.rs`. Every fix was also tried through `sj call` on
a copy of the demo session.

Changed (only additions to names and data fields):
- **Levels.**
  - `level_db` (-40..+12; out of range is an error) is added on `set_drums`, `set_bass` and `set_part`. It applies to
    everything the part plays, written notes included.
  - `vel` scales written notes by vel/90 and says so.
  - `get_song` shows vel, level, follow_kick, busier, simpler, octave_jumps and octave.
  - `set_bass` has a new `octave`.
  - The pulse styles root8, root5, walking and waltz fall back to a steady pulse when follow_kick would leave fewer
    than 3 notes a bar.
- **Heard levels.**
  - `render_song`'s per-section part levels are now the part as heard: after its own blocks and mixer level, before
    the drum group and master. Data: `sections[].heard_db`.
  - A part reads "silent (no notes)", "not used by this groove" or "muted" instead of a tail level.
- **Short answers.**
  - A `set_*` call answers with one line and the changed section.
  - `get_song {section}` shows that section only, with its drum tab.
  - `sj call … | head` exits quietly.
- **Grid.** `get_song {section, grid: true, bars: "1-4"}` gives a sixteenth grid per bar with rows for kick, snare,
  hats, cymbals, toms, bass, guitar, keys, lead and takes.
- **Messages.**
  - `get_song_events` text says the events are in `--json` and explains the ring ending's double crash.
  - `create_block` on a target that is silent in the loop points to `set_song_loop`.
  - Check failures state the pass mark and a likely cause: compressor attack or make-up gain, or the wet level of a
    send effect.
  - Written notes are echoed as read, out-of-range ones are named, and unreadable ones are an error that names them.
  - The guide says to aim a bus compressor at `range_db`, not `crest_db`.
- **Tool options.**
  - `set_option` accepts the option's id, its label, the Faust name or a unique prefix of it.
  - `export_wav` and `export_song_wav` take `path` and `bypass` (play with blocks off, without touching the
    sliders).
  - `set_mix` mute on `drums` mutes all six kit buses.
  - `accept` says the human decides.
- **find_grooves.**
  - New words: syncopated, driving, laid back, backbeat/"2 and 4", pushing, four on the floor, straight8 and
    half time, scored from the index's profiles.
  - band already understood busy, sparse, shuffle and straight.
  - Song words (chorus, big, crash, hats and others) are ignored and reported as ignored.
- **Grooves.**
  - Near-empty recorded bars (under 35% of the median hits) are left out of the tiling.
  - The section-start crash is skipped when the groove already crashes there.
- **Instruments.** Synthesized `acoustic-guitar` (steel), `nylon-guitar` and `voice` (formant lead with breath) are
  listed in `get_song_options`.
- **Recordings.**
  - New tools in `crates/sj/src/jam_tools.rs`:
    - `read_recording`: phrases, tempo and the other tempo candidates, key, chords by bar, single line, and a
      waveform picture.
    - `keep_phrase`: runs `jam::keep`, then `band_for`, and places the take with `section` and `lane`.
    - `bass_from_take`: way "replayed" or "shifted", with a reason; it writes `takes/<id>-bass.wav` and places it
      on the bass lane with `section`.
  - A "Recordings" guide topic.
- **Song drafts** (the lead's request).
  - A song change by anyone other than `as: "human"` is a draft: it plays at once, and the accepted version is
    kept in `accepted-song.json`.
  - New tools: `accept_song` and `reject_song` (back to the accepted version as a new version; `undo_song`
    brings the draft back).
  - Data: `get_song` `draft` = `{accepted_rev, rev, by, changes}` or null; `get_state` `song_draft` (the same
    shape) and `song_rev`.
  - `log.jsonl` lines carry `block` and `section`.

Left:
- "Half time" in find_grooves ranks by the measured share of half-time feel; some answers are 1-bar grooves.
- There is no snare-on-2-and-4 filter beyond the "backbeat" score.
- The recording tools rely on `jam`'s analysis. On the simulated guitar the chords come out as power chords, and the
  whole-file key can have low confidence. That code is in `crates/jam`, which this job does not touch.
- Bypass is per export; there is still no stored on/off per block.
- Drafts cover the song only. A change by an agent that calls without `as` counts as "agent".
  `keep_phrase`/`bass_from_take` placements use the args' `as`.
- The new instruments were checked by numbers (level, pitch, no clipping), not by ear.

## Fixes after the song built on the owner's playing

Changed (tool texts only grew; no data field was renamed or removed):

- A new section with no `tempo` takes the tempo and meter of the part it sits next to and says so; `copy_from` keeps the source tempo and lists what was copied (chords, drums, bass, parts, takes, part levels). `set_section`, `set_song` and `render_song` end with a "Check:" list (a part with nothing in it, a missing chords/drums/bass, a tempo more than 15% from both neighbours, a part that will be silent because the section has no chords). Tempos in texts have at most one decimal.
- `read_recording` and `keep_phrase` read chords per bar the same way (`bars[{bar, start_s, chord, sure}]` in data; `?` in the text when `sure` < 0.5).
- `set_part` / `set_bass` notes: `BAR.BEAT KEY` alone is a quarter note; the answer counts written notes once and echoes the first four.
- `render_song` picture draws only lanes that sound; repeats are labelled "verse (2nd time)" in the picture and the text.
- `set_take` and `get_song` say which bars a take covers, how many bars of audio it holds, and whether it loops or leaves the end silent.
- Guide: every measurement says which way "more" goes; a compressor wants `range_db` or `crest_db` (not both, they can fight); send effects usually need no intent.
- Automatic WAVs (`song-<rev>-<ms>.wav` from render_song, `export-<rev>-<ms>.wav` from a full export_song_wav) keep the newest 3; files with a chosen `name` or `path` are never deleted.
- A human change on top of a pending draft is carried into the accepted song (sections it already had, and title, key, style, seed, ending, order), so `reject_song` keeps it and the draft lists only the agent's own changes (`song::draft::rebase`; the accepted version gets its own version file).
- A part that cannot be performed (bass or comping on a chordless section, a drum error) is skipped with a note in `get_song_events` data `notes`; the rest of the song plays. `set_bass` on a chordless section saves and says the bass is silent until chords are set.

Left: "simpler" cannot tell hand-placed drum hits from recorded ones (`band::pattern::DrumHit` has only beat, key, vel; `band::hand` stores nothing that marks them), so `edit::simpler` was not changed; it needs a flag on the hit or a list of hand changes passed in. The chord reader still gives power chords for a distorted guitar.
