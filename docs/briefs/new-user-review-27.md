# Round 27: typed chords one way everywhere, sound names, playing kept across closing, a fresh evening

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-26.md` (its runner notes all still apply). Also read `docs/reviews/new-user-26.md`.
Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and
`sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are
logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play sound.

The disk is nearly full (about 2 GB free). Keep scratch small: one `--projects` folder, deleted at the end.
Copy the demo projects at most once (`python3 tools/demo_projects.py <folder>`), and only if a step needs
them. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends. A runner `close`
command saves the window as if the person quit it (needed for step 4); a second run with
`--session "<projects folder>/<name>.sj"` reopens it.

Write `docs/reviews/new-user-27.md` (pictures in `docs/reviews/new-user-27/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 26

- Typed chords are read the same way in the roll's "Add a chord", an idea's Chords and the part panel's
  Chords: words without `|` are one bar each, `|` marks bars (several chords in a bar share it), `%` repeats
  the bar before, `.` lets the chord before ring on.
- An entry that cannot be read is refused with the reason ("Nothing changed: ...") and its text is selected,
  so typing again replaces it. An entry where most chords would fall past the part's end is refused instead
  of half put in. After an entry of several chords the orange line goes back to where it started.
- Mixer messages say "louder" / "quieter" instead of dB figures. The "more chords than bars" message is short.
- Typed numbers (tempo, length, levels) take effect when Enter is pressed, not while typing.
- The song timeline and the Mixer name a part's sound when it is not the usual one (for example "tenor sax"
  on the keys lane in the horn demo).
- Playing on the tape that was not kept is saved when the window closes or another project opens, and is
  back on the tape (and can be kept) when the project opens again.

## What to do (about 35 minutes)

1. **Check round 26's top items** (`.` refused, `%` without bar lines refused with a wrong reason, a refused
   entry appended to, the insert line left at the end, dB in Mixer messages, the long more-chords message,
   the practice tempo not taking a typed 96) and say for each: FIXED, PARTLY or NOT FIXED.
2. **Typed chords**: in the roll and in both Chords fields, try `Em . Am .`, `C G % Am`, `C | G Am | F | %`,
   a typo, a correction right after the typo, and more chords than bars. Does what he sees (roll, bar labels,
   the field) and the message match what he typed? Undo each.
3. **Sound names**: open the horn demo (copy the demos once). Can he tell from the Song timeline and the
   Mixer which instrument plays where, without opening parts?
4. **Closing without keeping**: in a fresh project, play two phrases, keep neither, `close`, reopen with
   `--session`. Is the playing back on the tape, does the status line say so, and can K keep it?
5. **One short evening** (15 minutes) from a fresh project (Start jamming) to an exported song, using
   whatever feels natural. Time each click with `measure`. Note anything that makes him wait or guess.
