# Sound quality pass (2026-11-29)

**Nobody has listened to any of this.** Every judgement below comes from measurements: octave bands against
pink noise, band-energy comparisons, Goertzel pitch checks and integrated LUFS. Before trusting any of it,
listen to the songs in `out2/` next to the ones in `out/`.

How it was measured:
- `crates/inst/examples/render_one.rs` renders one instrument alone: `render_one <inst> <line|chords|melody> <out.wav>`.
- `crates/song/examples/balance.rs` renders an 8-bar rock chorus and prints each source's level and how the mix
  compares with pink.
- Pink comparison: octave bands with lower edges 31.5 … 8000 Hz. Each band is given relative to the mean of the
  63 Hz … 4 kHz bands.

## 1. Bass (`crates/inst/src/bass.rs`)

The Growlybass samples were all recorded direct, with both pickups and every knob on 10. They have almost no
fundamental: on a low note the fundamental was 13 to 21 dB below the 2nd harmonic. No cleaner version of the
samples exists, so the fundamental is added in synthesis:

- `full_bottom` renders each note into its own buffer and adds a band-passed copy of it centred on the note's own
  fundamental (two band-passes, Q 1.6). The added layer therefore follows the note's pitch, envelope, release
  and round-robin variation exactly. It is not a separate oscillator, so there is no phase drift and no extra click.
- How much is added depends on the key (`bottom_db`): +17 dB at E1–D♭2, +24 at E♭1–E1 (keys 27–28, the
  thinnest samples), +8 to F1–G1, +5 up to C♯2, and nothing above that.
- **Tuning:** the E1 samples were 13 to 45 cents sharp and the `db2_ff` set 15 to 30 cents sharp. Each sample now
  has a `fix_cents` correction (the `OUT_OF_TUNE` table, matched by file name) that is applied on top of the sfz
  tune.
- The 650–1300 Hz band sits 7 dB under 120–300 Hz, so it was left alone and needed no cut.

Results on an E1..G2 line:

| | before | after | target |
|---|---|---|---|
| 40–120 Hz vs 120–300 Hz | −4.7 dB | **+1.0 dB** | within ±3 |
| fundamental vs 2nd harmonic (low notes) | −13 to −21 dB | > −3 dB | |
| pitch | up to +45 c | within 15 c | |

Tests in `crates/inst/tests/bass_bottom.rs` check the level, that the fundamental leads, the pitch, and that the
attack is unchanged. `bass::tests::bottom_layer_has_no_clicks` checks for clicks. The tests skip themselves if
the samples are not installed.

**Listen for:** whether the low notes now have weight without turning into a sine-wave "sub", whether the growl
on the attack is still there, and whether the E1 notes now sound in tune with the guitar.

## 2. The other instruments, each on its own

| instrument | before | change | after |
|---|---|---|---|
| guitar, lead, acoustic | within normal range | none | — |
| keys (EP) | dull: chords 2k −18, 4k −53 | brighter, quicker-decaying FM index; tine louder (0.16) | chords 2k −13.5; melody 2k −0.3, 4k −14 |
| organ | dull, heavy low end: chords 2k −27 | drawbar set rebalanced and given more upper bars (2, 3, 4, 6, 8) | chords 2k −10.5, less 63–250 |
| voice | boxy: 250/500 about +30 against 1k | formants moved up (OO 800/2400, AH 1150/2600); glottal low-pass 1200→2000 | only slightly better (500 is still about +32 against 2k +2) |

Not fixed: the voice. Its fundamental sits right on the first formant of a soft "oo", which is what that vowel
does, so it stays dark and boxy. Making it truly open would mean a different vowel model. The keys on their own
are still a soft EP on purpose: they were not made bright.

## 3. Default song balance (`crates/song/src/render.rs` `trim_db`)

The default levels are set by trims inside the song renderer, on top of the source defaults:

| kick | snare | hats | toms | overheads | room | bass | guitar | keys | lead |
|---|---|---|---|---|---|---|---|---|---|
| +2.5 | −2 | +9 | −3 | +7 | −5 | −4.5 | −10 | −7 | −5 |

`render::sources::default_gain_db` was deliberately left unchanged, so the tone workbench's loops keep the levels
they already have. Recorded takes are not trimmed: the trim is applied before the takes are mixed in.

Results on the rock chorus (drums, bass, guitar strum, keys):

| octave band | 31 | 63 | 125 | 250 | 500 | 1k | 2k | 4k | 8k |
|---|---|---|---|---|---|---|---|---|---|
| before | | −5.2 | | | | | | | −15.7 |
| after | | −1.5 | +4.1 | +3.4 | +0.1 | −1.9 | −1.2 | −3.0 | −4.8 |

- Bass vs kick below 120 Hz: before, the bass was 4.6 dB over the kick; after, it is 2.4 dB under.
- The guitar no longer dominates the mix.
- The test `crates/song/tests/balance.rs` checks 63–4k within ±4 dB (with a little slack, to 4.25), 8k no lower
  than −8, kick and bass within ±4 dB, and that the cymbals carry the 8–16 kHz octave.
- The 125 Hz band is the highest. Most of it comes from the kick and toms.

## 4. New fields in `render` and `export` (`crates/sj/src/song_tools.rs`)

Both tools now print a balance block with these lines:
- octave bands against pink, plus a plain-words line for any band more than 6 dB off ("The mix is dull (the 8k
  band is −9 dB against pink).");
- bass against kick below 120 Hz, mentioned when the gap is over 6 dB;
- loudness per section, with a line for any join that jumps more than 4 LU.

Their data adds `balance: {pink_db, pink_words, bass_under_kick_db, section_lufs, jumps}`.

`export` also adds:
- `loudness`: target LUFS (default −16), measured over the whole song. `"as is"` turns this off. Reaching the
  target uses gain plus a look-ahead peak limiter (`song::balance::to_loudness`, ceiling −1 dBFS sample peak), and
  the text reports the before and after values and how much the limiter took off.
- `gain_db`: a fixed gain followed by the −1 dB limiter. This is how stage files keep the levels they have
  relative to the final mix.

The data includes `loudness: {target_lufs, before_lufs, gain_db, after_lufs, limited_db}`, or `"as is"`. The code is in
`crates/song/src/balance.rs`.

## 5. The three songs (`songs/<name>/session-v2` → `out2/song.wav`)

Only mixer levels and one block parameter were changed. Sections, notes, tempo and length were not. `session/`
and `out/` were not touched.

| song | mixer changes in session-v2 |
|---|---|
| rise | bass +2, kick −7, hats −4, overheads −5, guitar −2 |
| funk | bass −6, overheads −3, guitar −6 |
| bossa | bass −7, overheads −2, hats 0, guitar −5, keys −10, lead −10, nylon-body cut at 260 Hz |

Pink deviation of the full song (dB):

| song | | 63 | 125 | 250 | 500 | 1k | 2k | 4k | 8k | LUFS | bass under kick |
|---|---|---|---|---|---|---|---|---|---|---|---|
| rise | out | −1.1 | | | +2.9 | | | −5.7 | −14.2 | −16.8 | |
| rise | out2 | −0.6 | +1.7 | +0.2 | +2.6 | −0.3 | −1.4 | −2.2 | −6.8 | −16.0 | 4.9 dB |
| funk | out | −5.1 | | | +4.6 | | | −6.6 | −10.2 | −20.1 | |
| funk | out2 | −2.2 | +4.1 | | | | | −4.1 | −0.1 | −16.0 | 2.4 dB |
| bossa | out | −7.3 | | +6.5 | +5.6 | | | −7.5 | −17.1 | −19.5 | |
| bossa | out2 | −4.1 | +3.4 | +5.0 | | | | −4.2 | −4.6 | −16.0 | 0.4 dB |

(The blank `out` cells were within ±4 dB.)

Loudness: every `out2/song.wav` is at −16.0 LUFS with peaks at −1.0 dBFS. For rise, that took only +1.2 dB of
gain and the limiter takes off at most 2.1 dB. Funk and bossa were quiet mixes (about −22 LUFS), so they needed
+7.2 dB and the limiter takes off up to **8.2 dB** on the biggest peaks.

Rise stages (`out2/stage1-riff.wav` … `stage5-final.wav`): each has the same length as the original
(6,072,000 frames), and all were made with the final's gain (+1.2 dB) so they keep their relative levels.
`stage5-final.wav` is byte-identical to `song.wav`.

| stage | out | out2 |
|---|---|---|
| 1 riff | −22.2 | −25.0 |
| 2 drums | −20.5 | −18.6 |
| 3 bass | −19.2 | −16.6 |
| 4 band | −18.3 | −16.4 |
| 5 final | −16.8 | −16.0 |

The rise stages now start much quieter and then build quickly: the drums bring the biggest jump, and the steps
after that are small.

## What could not be fixed, and what to listen for

- **Funk and bossa limiting (8 dB):** listen for snare and kick hits that sound softened or squashed. If they
  do, export with `loudness: -18` or `"as is"`, or raise the mix inside the session instead.
- **Voice** stays boxy (see above).
- **Bossa** still has 250 Hz about +5 dB, which comes from the EP and the lead. With the keys and lead turned
  down by 10 dB, check that they are still heard.
- **Rise bass** sits 4.9 dB under the kick below 120 Hz. That is intentional for a riff song, but check that the
  low notes still come through.
- **Rise stage 1** (guitar alone) is now 9 LU under the final, where it used to be 5.4 LU under. That is the
  honest relative level, but it may feel too quiet as a standalone file.
- **8k:** rise is still −6.8 dB at 8 kHz, which is within the −8 target but on the darker side. The cymbals are
  there, though less bright than a modern rock mix.
- The new bass bottom and EP brightness change *every* song that uses them, not only these three.

## Extra: a "voice" lane

The lead asked for this one. There is a new mono source and target, `voice`, after `lead`, and it is for takes
only (it has no instrument):
- `render::sources`: added to `SOURCES`, `TARGETS` and `mono_target`, with a default level of −6 dB. The test
  loop gives it a silent stem.
- song: `TAKE_LANES` now includes it, and the grid and lane lists have it.
- sj: added to the take `lane` options in `song_tools.rs` and `jam_tools.rs`, the `get_song_events` lanes, the
  target texts in `tools.rs`, and the grid rows. The loop cache key went up to `v5`.
- `app/` and `crates/jam` were not touched. The app's own lane list for its grid (`app/src/builder.rs:584`)
  doesn't show `voice` yet.

The `out2` exports were made before this change. They are unaffected, because no song has a voice take.

## Tests

`cargo test -p inst -p song -p sj -p render` passes, and `cargo build -p app` builds.
New tests:
- `crates/inst/tests/bass_bottom.rs` (3 tests);
- `bass::tests::bottom_layer_has_no_clicks`;
- `crates/song/tests/balance.rs`: the rock balance, and loudness/limiter reaching −16 LUFS with the peak held
  and no added steps.
- `crates/song/tests/song.rs`: `a_take_on_the_voice_lane_sounds_only_there`.
