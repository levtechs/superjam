# Recorded drums that stay human but never stick out

Brief: `docs/briefs/drum-outliers.md`. The owner said the drums on "Last Tram to Lapa" (bossa, 132 bpm, Groove
MIDI drummer5/session1/1 and /2) were "too human": some notes were far too loud or far off the beat. Nobody
has listened to the result. Everything below was measured.

## How it was measured

`cargo run -q -p song --example drum_outliers -- SONG_DIR [--list] [--steps] [--dump FILE] [--clips DIR TAG]`

- A lane is a drum class from `band::Inst`: kick, snare and rim, hat, pedal, ride, tom, crash. Each section is
  measured separately. A lane with fewer than 4 hits in a section uses the section's median.
- A hit is **loud** when its velocity is at least 2x its lane's median in that section.
- A hit is **off** when it is more than 35 ms from the sixteenth grid and its lane's median distance is under
  20 ms.
- `--steps` takes one section at a time and measures it at each stage: the raw bars, then with fills added,
  then with edits, then with the crash.

## What makes the outliers

Comparing each section with the same bars of the raw take showed where the outliers come from. Before the
fix, the bossa song had 189 outliers: 85 loud and 104 off. The stage-by-stage counts (loud/off) were: raw bars
60/107, with fills 69/119, with edits 82/104, with the crash 85/104. So most of them were already in the raw
recording.

1. **The recording itself.**
   - The TD-11 kick double-triggers at velocity 8 to 11, about 50 ms (half a sixteenth) from the real kick.
     These are most of the "off" hits.
   - In bars 12 to 15 of the take, the drummer switches from rim (key 37, around 35) to full snare (key 38,
     61 to 65). Those bars land in the verse.
   - The hat is accented on the "and"s at 50 to 71 against a median of 27. This happens in most bars, so it
     is a real part of the groove.
   - One verse bar sits about 40 ms early as a whole. `copy_bar_at` moved each bar's mean offset to the
     drummer's lean, but that mean broke when offsets wrapped around half a grid cell.
2. **Fills.** Fill bars were taken from anywhere in the take, including tom rolls at 81 to 112 over a groove
   at about 40. With fills, the chorus went from 5 to 12 loud hits.
3. **Edits.** The ghost notes added by `busier` had fixed velocities of 28 to 41. `add_fill` had fixed
   velocities of 70 to 115 and added a crash at 118 on the next downbeat.
4. **The section-start crash** had a fixed velocity of 100 + 20 x intensity, about 107 in a bossa whose
   cymbals sit near 40.
5. **The gain for intensity** (0.72 + 0.47 x intensity) pushed rock at intensity 0.8 or more up to 127. In
   the "rise" chorus and finale, the median of every lane was 127.
6. **The ring ending** used fixed velocities of 120, 112 and 118.
7. **Half time** was already correct: `remap_kick_snare` keeps each hit's offset in beats at the same tempo,
   so the offset in ms stays the same. There is now a test for it.

## Rules now

These live in `crates/band/src/edit.rs` and `crates/song/src/perform.rs`.

- **Intensity is a gain on every stroke, accents included** (`perform::intensity_vel`). The gain is
  0.72 + 0.47 x intensity, so a soft part has soft accents. Above 104 a soft knee rounds values off, so a loud
  part keeps its accents instead of pinning at 127. `edit::softer` already scaled accents.
- **A lone loud hit comes back near its neighbours** (`edit::keep_in_range`).
  - Each lane's usual level is its median over the ordinary bars. Where the drummer accents the same spot in
    at least half the bars (a backbeat, the accented hat "and"s), that spot's median is the usual level.
  - Above (1.4 + 0.4 x intensity) times the usual level, the excess is cut to a third. Nothing goes past 1.9
    times it.
  - As a final pass, nothing goes past 1.9 times its lane's median over the whole part.
  - A fill's last strong hit is exempt from both caps.
- **A far-off hit is pulled toward the grid, not removed.**
  - The limit is three times the lane's median distance from the grid. When that median is under 20 ms, the
    limit is held between 15 and 30 ms.
  - Past the limit, the excess is cut to a quarter. A tight lane ends at most 4 ms past its limit.
  - Hits inside the limit are not moved.
- **A bar keeps part of its own drift.**
  - The bar's centre is now a circular mean (`perform::mean_offset`), so the wrap-around no longer breaks it.
  - The bar is then shifted to the drummer's lean, plus 70% of its own drift from that lean (at most 14 ms).
    Shifting every bar exactly to the lean made the rock kick spread shrink from 21 to 11 ms.
- **Half time** keeps each offset in ms, as before. A test checks it.
- **Fills** come from the same take.
  - Only the drummer's phrase-end bars count (the bar before every fourth). Among those, only bars about as
    steady as the plain bars are used: their timing spread is at most 1.25 times that of the plain bars. When
    fewer than 2 qualify, the steadier half is used.
  - They are used at any intensity. Under 0.35 only the fill's last beat goes onto the plain bar, under 0.6
    its last two beats, and above that the whole bar.
  - The fill is scaled so its strong strokes are at most 1.1 + 0.4 x intensity times the groove's.
  - `add_fill` is the fallback when a take has no fills. It builds from the groove's level up to the
    groove's loudest stroke and adds no crash. The ghosts from `busier` follow the snare's median.
- **Crashes.**
  - A crash comes only after another section and only when the part's `crash` is on.
  - Its velocity follows the groove: the groove's 80th percentile x (1.05 + 0.25 x intensity), never above the
    groove's loudest stroke. The kick added under it is no louder than the kick's 80th percentile.
  - The ring ending is scaled to the last section's level.
- **Soft styles: no crash under intensity 0.5.** When the song's style, the part's words or the groove's
  style says bossa, jazz, latin or brazil and the intensity is under 0.5, no section-start crash is added.
  - Why: `crash: true` is the serde default, so every part stores it (7 of the 8 parts in this song) whether
    or not anyone asked for a crash.
  - A quiet bossa drummer marks a new section with the groove, not with a cymbal.
  - A soft-style part at 0.5 or more (this song's choruses) still gets its crash at the groove's level, and
    `crash: false` still turns it off everywhere.
  - A better fix would make the field optional so that "asked for" can be told apart from "default", but
    `model.rs` was outside this brief.

## Numbers

| | bossa before | bossa after | rise before | rise after |
|---|---|---|---|---|
| hits | 1769 | 1765 | 658 | 651 |
| loud | 85 | 1 | 12 | 0 |
| off | 104 | 2 | 21 | 3 |
| outliers | 189 | **3 (-98%)** | 33 | **3 (-91%)** |

The brief asked for at least 80% fewer outliers. Both songs meet that.

Median distance from the sixteenth grid per lane, in ms (the human feel):

| lane | bossa before | bossa after | rise before | rise after |
|---|---|---|---|---|
| hat | 9.6 | 10.6 (+10%) | 15.0 | 14.2 (-5%) |
| kick | 14.1 | 12.6 (-11%) | 19.3 | 18.7 (-3%) |
| snare | 8.6 | 8.9 (+3%) | 16.5 | 18.7 (+13%) |
| ride | 6.1 | 6.6 (+8%) | 17.2 | **22.4 (+30%)** |
| pedal | 24.7 | 26.6 (+8%) | 34.0 | **41.8 (+23%)** |
| tom | 12.0 | **18.7 (+56%)** | 32.1 | 29.3 (-9%) |
| crash | none | 8.8 | 20.2 | 17.8 |

The main lanes (hat, kick, snare) stay within 20% on both songs. Three sparse lanes go past it, all toward a
looser feel, not a tighter one:
- Bossa toms only play in fills, so their spread depends on which fills are chosen.
- The rise ride and pedal lanes are a few dozen hits in the sections that use them.

Tightening the fill choice to 1.0 times the plain bars' spread made the ride and snare worse, so I did not
tune further.

Clip peaks (written to `~/Library/Application Support/superjam/testdata/drum-outliers/`, see the README there):

| clip | peak before | peak after |
|---|---|---|
| chorus drums | 1.000 | 0.612 |
| verse drums | 0.506 | 0.576 |

Drum RMS is about half of what it was in the chorus. In the verse it is about two thirds.

## Tests

- `crates/band/tests/outliers.rs` covers:
  - `softer` scaling accents;
  - a lone loud rim or hat hit being limited while a spot accent stays;
  - a far-late kick being pulled in, with every hit kept;
  - half time keeping offsets in ms;
  - `add_fill` and recorded fills staying at the groove's level, with no crash added.
- `crates/song/tests/drum_outliers.rs` covers:
  - a quiet bossa section without a crash, a loud one with a crash at the groove's level, and `crash: false`;
  - outliers at most 1% in bossa and rock sections, with no hit at 127;
  - intensity keeping the accent ratio and rounding off near the top.
- `cargo test -p band -p song` passes.

## What is left

- **No one has listened.** In particular, check the verse for whether the full-snare bars of the take (now
  capped near the rim level) sound odd. A snare hit at rim velocity is still a snare sample, and bars 12 to 15
  might be better skipped when tiling.
- The spread of the sparse lanes noted above.
- The 3 remaining outliers in each song are left as they are. In rise, they are three tom hits of a finale
  fill that rush 35 to 39 ms, just past the line, and they count only because the tom lane there is tight.
- `crash` should become `Option<bool>` in `song::model::DrumPart` so that a real request can be told apart
  from the default.
- The "before" clips also lack other workers' uncommitted render and mix changes, so for this work compare
  the drum clips, not the mix clips.
