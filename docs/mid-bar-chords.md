# Chords that change in the middle of a bar

Brief: `docs/briefs/mid-bar-chords.md`. Nothing here was heard; every number comes from simulated takes or from
reading the owner's takes by eye.

## What changed

- **One reader, `crates/jam/src/chords.rs`** (`jam::chords::read(audio, rate, grid, bar_start, bars, home)`):
  - It works out the chroma of each beat, taken from the middle of the beat so the strum attack at the edges is
    left out.
  - It tries every way of cutting the bar into parts (whole bar, halves, any beat).
  - Each part gets the plain chord (major, minor or power) that best fits its beats. A beat fits better when the
    chord's root is the loudest bass note.
  - A cut has to beat the whole bar by a fixed cost per extra part (`Params`: half bar 0.1, other beats 0.1, a
    part of one beat 0.1). This is what keeps strum noise from making changes.
  - A cut into two chords on the same root is refused.
  - A bar with nothing heard carries the previous chord and is marked `silent`.
  - A bar is written in song syntax:
    - `C` is the whole bar.
    - `C G` is half and half.
    - `C . . G` changes on beat 4.
    - `C G . .` changes on beat 2.
    - In 3/4, `C . G` changes on beat 3.
    - `%` repeats the bar before.
- **The window** (`jam::keep`) now uses this reader instead of the old `chords_by_bar`, which is removed. The kept
  `Take` also stores the bar-by-bar reading (`chord_bars`, `#[serde(default)]`, so old takes still load). `app/`
  was not touched.
- **`sj`**:
  - `read_recording` reads with the same function, on the grid it found, and prints "Chords by bar (as the
    window keeps them; ...)". The data has one entry per bar with the chords and the beat they start on. A
    separate line names bars it is not sure of or where nothing was heard (the "?" marks are gone).
  - `keep_phrase` prints the kept take's own chords (`take.chords`), so it shows what the window keeps. It no
    longer reads the take again its own way.

## Test set (`crates/jam/tests/chords.rs`)

The simulated takes are built by a new score builder in the test, because `analyze::sim::make_score` only writes
one chord per bar in 4/4:

- Four cases of 8 bars each:
  - Whole: one chord per bar.
  - Half: a change at half bar in most bars.
  - Beat: changes on beat 2 or beat 4.
  - Waltz: 3/4, with changes on beat 2 or 3.
- Each case is played three ways: strummed quarters, strummed eighths, and an arpeggio.
- Four tempos, each with its own timing wobble: 72 bpm / 20 ms, 96 / 12, 120 / 25, 150 / 15.

That makes 48 takes. A change counts as found when it is in the right place and has the right roots.

| Reader, beat used | half-bar changes found (102 bars) | extra changes in plain bars (181) | other-beat changes found (101) | root right, per beat |
|---|---|---|---|---|
| before, true beat | 80% | 3% | 20% | 89% |
| **now, true beat** | **88%** | **1%** | **77%** | **96%** |
| before, beat the app finds | 81% | 3% | 20% | 89% |
| **now, beat the app finds** | **88%** | **1%** | **77%** | **96%** |
| now, through `jam::keep` (strummed half-bar takes) | 100% of 51 | 0% of 13 | - | 100% |

All pass marks are met: at least 80% of half-bar changes found, at most 10% extra changes, at least 60% of
other-beat changes found. "Before" is a copy of the old window reader, kept in the test.

The arpeggio is the weak case. By style, on the true beat:

| Style | half-bar found | extra changes | other-beat found |
|---|---|---|---|
| strummed quarters | 100% | 0% | 100% |
| strummed eighths | 100% | 0% | 94% |
| arpeggio | 66% | 3% | 30% |

With one note per beat, a single beat often does not hold enough of the chord to name it.

On the beat the app finds (`analyze` with the known tempo), bar one was right in 48 of 48 takes.

Tests:
- `chords_that_change_in_the_middle_of_a_bar_are_read` and `on_the_beat_the_app_finds` assert the pass marks.
- `a_kept_phrase_reads_its_half_bar_changes` goes through `jam::keep`.
- `tune` (ignored) sweeps the costs.
- `owners_takes` (ignored) prints the readings below.

## The owner's takes (`/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.media/*.wav`)

There is no right answer to compare against. Each take is read with the tempo and bar one the app finds. "Before"
lists the roots the old reader would write (it only split a bar into halves); "now" is the new reading.

| Take | tempo | before (roots) | now |
|---|---|---|---|
| rocky-groove track 1 | 116 | C \| F \| C \| F \| C \| F \| C \| F \| E \| D \| E \| G | C5 . . Am \| F \| C . . Am \| F \| C . . F \| F \| C . . Am \| F \| E \| D5 \| Em \| G |
| rocky-groove track 2 | 115 | F \| C \| A F \| C \| F \| C \| F \| E \| D \| E \| G | A5 F . . \| C \| Am F \| C \| A5 F \| C . . F \| F \| E5 \| Dm \| E \| G |
| jam-5 track 1 | 121 | C \| G \| C \| G \| C \| G \| C \| A C \| C \| G | Em \| G F# \| Em \| G F# \| Em \| G F# \| E5 \| A C \| Em \| G F# |
| jam-5 track 2 | 121 | E \| D \| E \| D E \| C \| G D \| C \| D | E5 \| G5 F#m \| Em \| G5 D . E \| Em \| G5 F#m \| E5 \| G5 F#m |
| jam-6 track 2 | 140 | Eb \| Eb \| Ab \| Ab \| F \| E \| Eb \| E \| Eb \| Eb \| Ab \| Ab \| A F \| E \| Eb \| E | Gm \| Eb \| Ab \| Fm C#m \| Fm \| E5 \| Bb \| Abm E5 \| Eb5 \| Eb \| Ab5 \| % \| A Fm \| Abm E5 \| Eb E5 Eb Em \| Em . . Bb |
| jam-7 take 1 | 93 | C# \| C# \| C# \| C# \| C# \| C \| C# \| C# Bb | E \| C# Cm E . \| E \| % \| C# \| Bbm C . C# \| C# \| E . C C# |
| jam-7 take 2 | 94 | C \| E \| E \| E B \| E \| E \| E \| E | Em \| % \| % \| Em . . Ebm \| Em \| % \| % \| Em . . Ebm |
| jam-7 take 3 | 94 | G \| G D \| E \| E G | Gm \| Gm F#m \| Abm \| Ab5 D |
| jam-7 track 2 | 152 | A \| Bb \| Eb \| Eb \| Eb Bb \| Bb A \| A E | Eb \| Gm \| Eb Cm \| Eb \| % \| Gm Am \| C G |
| jam-3 take 4 | 149 | B A \| C B \| B A \| G B | Em Am \| C Bb5 \| B5 A5 \| Gm . . B5 |
| bassa track 3 | 93 | G \| G F | C5 \| G F5 |

The short takes (jam-3 takes 1 and 5, jam-4, jam-6 track 1) are one to three bars: "E5 A | Em | %", "A",
"Bbm C", "F#m F", "C". jam-2 and jam-4 track 2 come out as 0 whole bars on the beat the app finds, so there is
nothing to read.

Judgement, by eye:

- **Readings that look right:**
  - rocky-groove now has a C to Am change on beat 4 every other bar. That is a common riff and repeats steadily
    (the old reader wrote plain C).
  - jam-5 reads as a steady two-bar loop "Em | G F#". That fits a key of E minor better than the old
    "C | G", which read the bass notes as roots.
  - jam-7 take 2 reads as "Em" with something on beat 4 of every fourth bar, written "Ebm". That is probably a B
    (a passing chord or a lead note): the root sits a semitone from E, which is the usual confusion.
- **Readings that look wrong:**
  - Semitone flicker in jam-6 bars 15–16 ("Eb E5 Eb Em") and jam-7 take 1 ("C# Cm"). These takes seem to be
    tuned a little off concert pitch, or to bend, and the reader names both neighbours. The bars are still
    named on their own beats, so an Em next to an Eb is a reading of the chroma, not strum noise. Still, they
    are the most likely wrong readings among the owner's takes.
  - jam-3 take 4 and jam-7 track 2 change roots in almost every bar, before and after. Their tempo readings
    (149 and 152 bpm) may be double the real tempo, in which case each "bar" is half a bar and the halves are
    real.

## Not done or not checked

- Arpeggios with a change on a single beat are mostly missed (30%).
- Tuning off concert pitch is not corrected for. That is the likely cause of the semitone flicker in the owner's
  takes.
- The window's display of `chord_bars` was not touched (`app/` was out of bounds). The window keeps `take.chords`
  as before, now in the new syntax, which the Song timeline already draws.
- Nothing was listened to.
