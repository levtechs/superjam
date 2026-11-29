# Round 13: a real evening with ideas, after the round-12 fixes

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, and `docs/briefs/new-user-review-11.md` (the reworked
window). Also read `docs/reviews/new-user-12.md` to know what was found last time. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls.
You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small (about 7 GB free): one
`--projects` folder, deleted at the end.

Write `docs/reviews/new-user-13.md` (pictures in `docs/reviews/new-user-13/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 12

- Undo right after a keep, then K, keeps the phrase the other way (new idea instead of on top, or on top
  instead of new). The message says "K now keeps it the other way."
- A part clicked right after opening a project stays selected at once (the sound follows when ready).
- "Tempo wrong?" can be undone; the drummer and bass he chose stay first in their chip rows.
- A phrase played along that rings one note into an extra bar is kept at its real length (4 bars, not 5).
- A closed panel reopened from Panels goes back to its own area. The Mixer stays compact when wide.
- Drummer chips have plain names ("rock, sparse", "rock, on the ride", "funk, ghost notes").

## What to do (about 35 minutes)

1. **Check round 12's top items**: Undo then K both ways (lead and guitar); a part click right after opening
   Rise (`measure`); "Tempo wrong?" then Undo; a 4-bar riff kept over a loop (should be 4 bars).
2. **One evening, start to song** (the main thing). Fresh `--projects` folder, start page, new project.
   Three ideas from the stand-in player (different styles and tempos), a lead and a voice line on top of one,
   pick drummers and bass by ear (chips), fix one chord, put the ideas in an order on the Song timeline
   (drag), open one part as its own tab and change its drums there, ask the agent (sj-review, `as` "agent")
   for an intro and an ending, keep or undo its draft, mute and solo while listening, export. Note every
   moment he would stop and wonder what to do next, and every wait over 1 s (`measure`).
3. **Speed**: `measure` the buttons he pressed most; over 1 s is worth naming, over 2 s is a top item.
4. Quote every label or message that still reads like a programmer wrote it.

End with "Anything that got worse than round 12" (or "Nothing got worse").
