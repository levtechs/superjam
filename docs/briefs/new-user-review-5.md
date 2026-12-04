# Fifth round: a last look before the owner wakes up

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` for the runner commands added later (`tab`, `drop`, `click-at` on pickers,
`--projects DIR`, real-time `wait`). Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
and, for agent calls outside the runner, `sj-review` in the same folder. This file says only what is new.

## What changed since round 4 (04:10 to 04:30)

- A phrase played alone now takes its first note as beat one when the beat was found between the notes, and an
  odd number of bars is re-read as the even number below it when that fits. A single-note line used to come out
  one bar too long (5 for 4).
- A single-note guitar riff keeps only root chords ("A5 C5"), with the words "a single-note line, so the band
  follows its root notes". A sung line or a single-note lead starts with no chords and the drummer only; the first
  strummed guitar on top sets the chords and brings the bass in.
- A dropped recording is read at a better tempo (the owner's own takes: 116, 93, 120, 140 are now read right
  where three of four were wrong). Passes that play different chords are no longer treated as repeats of a short
  phrase: `rocky-groove.media/track-1-take-1.wav` should come in as 12 bars at 116 bpm with a turnaround at the
  end, not as "2 bars, played 6 times".
- The person's own edits no longer show up in the agent's song draft. A half-written part from the agent (bass
  with no chords) no longer blanks the Song tab; the tab shows the parts and says what is wrong.
- The Mixer has an "Everything" fader fixed at the top and a fader on the Drums header. A new agent sound is
  announced in the status line. The Sound menu explains "Hear myself".
- The agent tools accept `name` or `id` for a new section and a take given by its file alone.

## What to do (about 35 minutes)

1. **Check the round-4 list.** For each of the five "fix first" items and each smaller item in
   `docs/reviews/new-user-4.md`, say FIXED, PARTLY or NOT FIXED with the text or picture that shows it.
2. **Phrase lengths and chords.** In a fresh project keep, one at a time as new ideas with the loop stopped:
   `play line 100 4`, `play riff 120 4`, `play strum 90 8`, `play arpeggio 110 4`, `play sparse 80 4`,
   `play line 132 8 25`. Write down bars, tempo and chords for each against what was played. Then with the
   practice drummer playing at its tempo, play `strum` at that tempo and keep: does it land on the bar?
3. **The owner's real takes.** Drop each of these and report what it became and whether "Tempo wrong?" offers
   the right fix when it is wrong (true tempos in brackets):
   `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/rocky-groove.media/track-1-take-1.wav` (116),
   `.../rocky-groove.media/track-2-take-1.wav` (116), `.../jam-7.media/track-1-take-1.wav` (92),
   `.../jam-5.media/track-1-take-1.wav` (120), `.../jam-3.media/track-1-take-1.wav` (140).
4. **One short evening, start to finish**, as the person: first open, practice drummer, a sung line as an idea
   (Keep as Voice), guitar chords on top, a second idea, an agent sound, an agent-written song around the ideas
   (intro, order, ending), keep or undo the drafts, Song tab, export. Stop where he would stop.
5. Look for anything that got **worse** since round 4.

## The report

Write `docs/reviews/new-user-5.md` (pictures in `docs/reviews/new-user-5/`), leading with:

- **Ready to show him at 8:30?** Yes or no, and the one thing most likely to put him off in the first half hour.
- **Fix first** (at most five, in order, each with the exact text or picture and the fix you would make).
- The round-4 check table, the phrase table from step 2, the takes table from step 3.
- What worked well, and what the runner cannot check (sound itself, a real guitar, Cmd+Z, double-click).

You may edit only files under `docs/reviews/`. No commits, no sound. Send a half-way note with `--tell` and
stop by 05:15.
