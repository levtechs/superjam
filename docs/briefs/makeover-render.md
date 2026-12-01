# Worker: track renderer (playback, render_song and export hear the free tracks)

Read `makeover-common.md` first.

You own: new `crates/song/src/track_render.rs` (and more new files under `crates/song/src/` if you want),
`crates/song/src/render.rs`, `crates/render/src/{mix,sources}.rs`, `crates/inst/` and `crates/kit/` where you need
them. Small hook edits in `app/src/builder.rs` (~line 1762, where the window builds the song's stems) and
`crates/sj/src/song_tools.rs` (render/export) are allowed; tell the parent.

Build, in this order:
1. **Render every free track of a `Song` to stereo**, per section occurrence from `perform::perform(song).placed`
   (start_s, len_s, tempo, meter). Ticks are from the occurrence's start (`model::TPQ` = 960 per quarter); negative
   ticks play before it (pickups); tails ring past it. Sounds by `Track.sound` / `NoteClip.sound`:
   - built-in names and `custom:<id>` through `inst::load`-style lookup (`crates/inst/src/lib.rs`, `inst::Instrument::render`);
   - `kit:<id>` from `tracks::Library::load(song dir)` (`KitDef`: rows played as recorded, round robins, start/len cut,
     gain, pan, semitones, choke groups, velocity) and `sampler:<id>` (`SamplerDef`: zones moved from root,
     velocity ranges, attack/release, oneshot). Read files with the existing loaders (`render::sources::load_sound_mono`
     or better a stereo loader; resample to `render::RATE`). Cache decoded files by path+mtime.
   - built-in kits: `kit:naked-drums` (rows kick, snare, hat, open-hat, ride, crash, tom-hi, tom-mid, tom-lo, rim or
     what the kit has; map onto `crates/kit`) and `kit:club` (the sounds worker puts WAVs in `assets/kits/club/` with
     a `kit.json` in the `KitDef` shape; load it from the app bundle's Resources or the repo, like other assets).
   - Audio clips (`AudioClip`): file cut (src_start_s, len_s), gain, fades (None = 5 ms guard, 0 = no fade),
     reverse, semitones (keep length; reuse `crates/song/src/stretch.rs` or the takes code in `takes.rs`), played_bpm
     stretch to the section tempo, speed ramp [from, to] (varispeed; pitch moves), loop_bars, gain_points.
2. **Per track, after the notes and clips:** curves (`tracks::Curve::value_at`) for `level` (dB), `pan`, `send:<bus>`,
   `fx:<name>` (slider) and `fx:<name>.<option>`; the `fx` chain using the existing block runtime (`crates/pedal`
   `BlockRt`, `set_slider`/`set_option`, the way `render::mix` builds a `Chain` from library blocks) updated every
   64 samples from curves; `duck` (gain dips at each note start of the `by` track: depth, release in beats at the
   section's tempo); level and pan; `out` to master or a bus; `sends` to buses. Then buses (their own fx, curves,
   level, pan, out, duck), then everything summed. Mute/solo.
3. **Hook it in** so every path hears it: `render_song` (song_tools `render_song`, `export_song_wav`) and the window's
   song playback (builder.rs). Suggested: put the summed free-track stereo as an extra entry after the `SOURCES`
   entries in `Loops.tracks`, and have `Mix` add it into the master sum (before the master chain). Keep v1 songs
   (no tracks) bit-identical: test it.
4. **Speed:** cache each track's render by a hash of (its content, the sections it plays, the library entries and
   files it uses, its fx and curves). A change to one track re-renders only it. Target: a 5-minute song with 20
   tracks renders in a few seconds the first time and a one-note change in under ~300 ms.
5. **Measure per track:** give `song_tools` a function returning each track's loudness per section and its peak, so
   `render_song` can answer per track (`song_tools` owner formats it; just provide the data and tell the parent).

Test with a song made in a test: a kit track (write short WAVs in a temp dir), a sampler track, an audio clip with
reverse/semitones/speed ramp, a level curve, a duck, a bus with a send. Check sample-level facts (a hit lands at the
right frame, the duck dips, the curve moves the level). Check a v1 song renders the same as before.
