# Making blocks clearly audible

The owner on "Tres Vozes": "the blocks modifying the instruments are very subtle, too subtle ... it barely does
anything." This note covers what made them weak, what changed, and the numbers before and after.

All numbers come from `tools/exp/block_strength.py`. They compare a block's own target with the block on and off,
loudness-matched the same way the app does. Each number is the change from on to off, as follows:

- band: the largest octave-band change, in dB, with the band named;
- crest and punch: in dB;
- width: 0 to 1;
- sustain: as a percentage;
- range: in dB.

`tools/exp/block_strength_wav.py OFF.wav ON.wav` compares two renders of the whole mix in the same way. A
change in the sub band alone (under 60 Hz) is not counted as audible.

## What made them weak

1. **Small EQ moves, partly cancelled by loudness matching.**
   - Most demo blocks were 3 to 5 dB bells and shelves.
   - Because every comparison and every installed block is loudness-matched, a "+5 dB at 750 Hz, -5 dB lows" move
     came out as a 1 to 3 dB change.
   - Switching off all six Tres Vozes blocks changed the whole mix by under 1.5 dB in every octave below 16 kHz.
     Crest moved +0.4 and width +0.11.
2. **A `mix` that tops out at 1 in front of a quiet wet path.**
   - Reverbs and parallel compressors are quiet on their own.
   - horn-room's hslider was 0..1, so 0.6 and 1.0 sounded the same (width +0.07).
   - brush-glue, night-echo, lead-air and brush-room had the same problem.
3. **Low defaults.**
   - Several blocks sat at 0.14 to 0.45 on curves that only bite near 1. Examples: keys-spread 0.14, night-echo 0.3,
     brush-room 0.35, tenor-warmth 0.35, late-glue 0.42 and mix-finish 0.45.
   - The recipes defaulted to 0.4 to 0.5, which on the practice loop gave crack +1.9 dB, chorus width +0.11 and
     glue range -0.5.
4. **Loudness compensation itself is fine.** It removes level only, which is what it should do.
   - It hides blocks whose main effect is a level change. Examples: a compressor with no make-up gain, or an
     exciter that only adds level.
   - The intent check already catches those blocks at the end of the slider, but never at the default position.

The check (`crates/render/src/check.rs`) still checks only the end of the slider. I did not change it. The
guide now tells agents to measure at the default.

## What changed

- **Recipes** (`crates/sj/recipes/`). All still pass `create_block`, slider 0 is unchanged, and the
  descriptions are unchanged.
  - crack: ±12 range, points ±10, default 0.75.
  - chorus-wide: full depth (it was ×0.7), default 0.6.
  - tilt: points ±8, default 0.5.
  - glue-compress: ratio 1..6, threshold -18..-32, default 0.6.
  - tape-juice: default 0.75.
  - transient-shaper: points ±12, default 0.6.
  - slap-echo: mix up to 0.8, default 0.5.
  - The others were already clear and are unchanged: body-lift, weight, room, tighten, amp-crunch, air and
    bass-octave.
- **Guide** (`crates/sj/guide/guide.md`): a new section, "How big a change is obvious". At the default position
  on the block's own target, a block should reach at least one of these:
  - a band moves ≥ 4 dB, or the largest third-octave band moves ≥ 6 dB;
  - crest or punch moves ≥ 3;
  - width moves ≥ 0.2;
  - sustain moves ≥ 30%;
  - harmonics above -30 for a drive.

  The section also lists the three causes above. Workflow step 4 now says to run `render_and_measure` at the
  default.
- **Demo songs.** Changes were made as agent with `revise_block`, `set_slider` and `accept`. They went into both
  the installed projects and the source sessions (`songs/trade/session`, `songs/{bossa,fromjam,rise}/session-v2`).
  - `tools/demo_projects.py` was not re-run, because it never updates existing projects.
  - The song itself and `accepted-song.json` were not touched.
  - Dorian Sauce was left alone: all six of its blocks already moved clearly. The other strong blocks were also
    left alone: kit-glue, jam-amp, take-spread, bass-growl, drum-smash, riff-amp, lead-echo and upright-thump.
  - Two blocks failed the intent check on the installed projects' loop, although they passed on the song
    section. late-glue had crest as its intent and mix-glue (Rise) had range. Their intents are now centroid
    down and air up.

## Before and after, per block (at the slider the person hears)

Tres Vozes. Each block was measured on its own target over the `head` section.

| block | before | after |
|---|---|---|
| upright (bass) | 1.0: sub -6.4, crest -0.1 | 0.75: crest +4.8, punch +5.1, range +6.1 (bigger pluck, -8 dB lows, +8 dB at 800 Hz) |
| brush-glue (drums) | 0.5: band +1.4, punch +0.6 | 0.65: punch +2.1, sustain -21%, presence -2.3, top +7 dB shelf at full |
| nylon-body (guitar) | 0.99: sub only, crest +1.1 | 0.8: air -10.8, body +7 dB at 200 Hz, light drive |
| tenor-warmth (keys) | 0.35: air -2.3 | 0.65: air -7.8, body +6 dB |
| horn-room (lead) | 0.6: width +0.07, crest +1.8 | 0.6: width +0.26, crest +3.0 |
| club-air (master) | 0.72: band +2.7, width +0.04 | 0.75: air +4.6, width +0.19, punch +2.0 |

Whole Tres Vozes mix with every block off against every block on, over 25 s of `head`:

- Before: every octave within ±1.5 dB (16k +3.4), crest +0.4, width +0.11.
- After: 500 Hz -2.3, 4k +2.1, 8k +3.8, 16k +6.9, crest +2.5, width +0.32.

Other demos. Each block was measured on its own target over the `chorus` section.

| song / block | before | after |
|---|---|---|
| Lapa brush-room | 0.35: band +1.1, width +0.08, sustain +15% | 0.6: width +0.40, sustain +83%, crest -5.4 |
| Lapa suitcase-pan | 0.5: width +0.06 | 0.75: width +0.29, crest +3.0 |
| Lapa night-echo | 0.3: width +0.03, crest +1.1 | 0.6: width +0.34, crest +3.6 |
| Lapa late-glue | 0.42: band +0.5, range -2.4 | 0.65: punch +3.1, sustain +41%, range -3.3, top -5 dB shelf |
| Sunday bass-pocket | 0.6: lowmid -1.8 | 0.7: lowmid -3.6, low +9 dB (mostly under 120 Hz) |
| Sunday lead-air | 0.7: air -2.9, width +0.07 | 0.75: air -5.5, width +0.10 (more echo and room; width stays small on this lead) |
| Sunday mix-finish | 0.45: air +1.6 | 0.7: air +5.2, crest +0.8 |
| Rise keys-spread | 0.14: width +0.01 | 0.8: width +0.21 (slider only) |
| Rise mix-glue | 0.3: air +1.1, range -0.7 | 0.65: air +4.0, punch +2.2, crest +1.3 |

Whole mix, every block off against every block on (20 s from 0:20). The after column lists the octaves that
moved most:

| song | before | after |
|---|---|---|
| Last Tram to Lapa | crest -0.6, width +0.07, 125 Hz -2.1, else within ±1 | crest -2.2, width +0.24, 2-4k +0.8, 16k -1.8 |
| Two Bars of Sunday | crest +1.2, width +0.36, 2k +3.6 | crest +2.1, width +0.36, 250 Hz -4.7, 2k +5.4, 4-16k +5 |
| Rise | crest -1.8, width +0.06, 2k +3.4 | crest -0.6, width +0.10, 125-250 Hz -4, 2k +4.6, 4k +3.9 |

Recipes at their default, on the practice loop:

| recipe | before | after |
|---|---|---|
| crack | 0.5: presence +1.9 | 0.75: presence +4.1 |
| chorus-wide | 0.5: width +0.11 | 0.6: width +0.27, air +5.4 |
| tilt | 0.4: band -2.6, width +0.17 | 0.5: band -4.9, width +0.25 |
| glue-compress | 0.5: range -0.5, crest +2.4 | 0.6: range -2.5, crest +3.1 |
| tape-juice | 0.6: crest -2.1 | 0.75: crest -3.4 |
| transient-shaper | 0.5: punch +3.1 | 0.6: punch +3.9 (±12 dB at the ends) |
| slap-echo | 0.4: punch -5.5, sustain -25% | 0.5: punch -6.0 |

At the end of each slider, every recipe stays well inside the checks: no clipping, and tilt ±1 moves about
±12 dB at the ends of the spectrum.

## Listening list

These files are in `~/Library/Application Support/superjam/testdata/audible-blocks/`. Every pass is brought to
-16 LUFS, so compare the off and on files of the same pair:

- `tres-vozes-head-before-all-off.wav`, `tres-vozes-head-before-all-on.wav`: the original blocks.
- `tres-vozes-head-after-all-off.wav`, `tres-vozes-head-after-all-on.wav`: the revised blocks.
- `last-tram-{before,after}-all-{off,on}.wav`
- `two-bars-{before,after}-all-{off,on}.wav`
- `rise-{before,after}-all-{off,on}.wav`

None of this has been heard. Listen for:

- **Tres Vozes:** a darker, fatter nylon guitar and tenor; a plucky upright with less boom; a horn in a room you
  can hear; a brighter, wider master.
- **Lapa:** a brush room and swinging keys you can hear.
- **Sunday:** a scooped bass and an airier master.

Rejecting a revision in the player brings back the previous version.
