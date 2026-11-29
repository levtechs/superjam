# Eighth round: the closing check

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later) and the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` and, for agent calls outside the runner, `sj-review`
in the same folder (both refreshed at 05:41). This file says only what is new. You may edit only
`docs/reviews/`. No commits. Never play sound.

One more runner note: inside "Play it yourself" the window's own Listen button moves when the first button's
label changes. Take a `look` and use the coordinates it prints.

## What changed since round 7 (05:35 to 05:45)

- "Play it yourself": after "Use my take instead of the built-in one" the tab stays up as a reference, the
  window says "Your own playing is now the guitar in intro." and offers "Use the built-in guitar again". There
  is a "Learn another part" picker. Closing the window while a built-in part is still silent says so.
- Agent `transport`: a bar or a second past the end is answered with "There is no bar 400: the part "intro" has
  8 bars. ..." and the window's status line names where it really landed. Right after a project opens the tool
  waits for the window instead of answering "0:00 of 0:00". Whole-song switches are credited ("Your agent
  started the whole song from bar 9.", "Your agent went back to the loop."). Each request writes one line in
  the Agents panel ("pressed Play", "moved the playhead and pressed Play").
- An agent calling something that does not exist: "Your agent tried "create song", which is not something
  SuperJam can do. It can try again if you ask."
- Once an idea or a written part loops, the top bar keeps a "120 bpm" button; clicking it says how that tempo
  is changed.
- A take one bar longer than the part with only a landing note past the end counts as the part's length.

## What to do (about 35 minutes)

1. **Check the round-7 list**: each "fix first" item and each smaller item in `docs/reviews/new-user-7.md`:
   FIXED, PARTLY or NOT FIXED, with the text or picture that shows it.
2. **A whole first half hour, fresh folder, no agent at all**: open, look at one demo, go back to his own
   project (project menu), set the practice drummer's style and tempo, Listen, play, keep two ideas, change a
   drummer and the chords, put a lead on top, one Undo, the Drums tab for one change, the Song tab, the Order
   row, Export. Write down every moment he would stop and wonder. This is the part that matters most.
3. **Ten minutes with an agent**: one sound draft kept, one discarded, one song change (a new part with drums
   and bass) kept, `transport` to hear the whole song from bar 1, Stop.
4. Anything that got **worse** since round 7, and anything in the window that still reads like it was written
   by a programmer (quote it exactly).

## The report

Write `docs/reviews/new-user-8.md` (pictures in `docs/reviews/new-user-8/`), leading with:

- **Ready to show him at 8:30?** Yes or no, in one sentence, and the one thing most likely to put him off.
- **Fix first** (at most five, in order, each with the exact text or picture and the fix you would make). If
  there is nothing worth fixing before he wakes, say so plainly; do not pad the list.

Then the round-7 table, then notes per step. Be done by 06:30. Tell me half-way and at the end with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."`.
