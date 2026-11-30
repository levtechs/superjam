# Round 20: keeping melodies, Undo wording, tempo chips

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-18.md`. Also read `docs/reviews/new-user-19.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are
1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small: one `--projects`
folder, deleted at the end. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends.
A menu item may not be clickable by its label; use `click-at` on its position from `look`. The runner's
`play` waits for the loop's real end; put `wait 1` between `play` and `key K`.

Write `docs/reviews/new-user-20.md` (pictures in `docs/reviews/new-user-20/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 19

- A single-note line kept as a new idea gets one root chord per bar (for example `E5 | A5 | E5 | E5`) and keeps
  the length played; a 4-bar line with a repeated figure is no longer cut to one pass.
- A kept idea's bass plays the style shown on its chip (it no longer follows the kick drum unless asked).
- While a guitar idea loops, the Keep tag has a one-click "or: as a new idea" next to "or: chords on top of X
  too". After an automatic "went on top as a lead", Undo then K makes a new idea.
- Undo leaves the playhead where it is, and names the change: "the bass change in Idea A", "the chord change
  in "chorus"", "the keys sound in …".
- The tempo chips next to "Tempo wrong?" offer half and double first, then the drummer's tempo.
- Grammar: "the keys now play …".

## What to do (about 35 minutes)

1. **Check round 19's top items** and say for each: FIXED, PARTLY or NOT FIXED.
2. **Melodies**: with a guitar idea looping, play a single-note line and keep it with K, then with the new
   "or: as a new idea" button. Then with the loop stopped. Are the results what he expected, and do the
   messages match what happened?
3. **Undo**: make three different kinds of change (a bass chip, typed chords, a length change), Undo each, and
   check the words and that the playhead does not jump.
4. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural.
   Time each click with `measure`. Note anything that makes him wait or guess.
