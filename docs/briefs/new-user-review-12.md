# Round 12: speed and clarity again, after the round-11 fixes

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, and `docs/briefs/new-user-review-11.md` (the reworked
window). Also read `docs/reviews/new-user-11.md` to know what was found last time. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls.
You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small (about 6 GB free): one
`--projects` folder, deleted at the end.

Write `docs/reviews/new-user-12.md` (pictures in `docs/reviews/new-user-12/`). Lead with one line: "Would he
use this every time he has an idea?". Then "The five things that slow him down most", most costly first (each
with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent with
`--tell` when done (one message: verdict and top three).

## What changed since round 11

- K: when an idea is looping and it already has his guitar, the next guitar phrase becomes a NEW idea (at the
  loop's tempo). It goes on top only when that lane is empty there, or when "Keep as" is Lead/Voice/Bass. The
  message says where it went and "Meant a new idea? Press Undo, then K." Undo then K goes the other way.
- Opening a project shows the song at once (sound follows a moment later). Export renders from what is
  already playing.
- Orange on the Song timeline means looping only ("intro 8 bars · looping"); the top bar says "Looping X"
  (click it to play on through) or "Song". A song of several parts opens playing through, nothing looped.
- A part opens as a tab beside Song (not squeezed below it), with "Back to the song" and "Play a part myself"
  always there.
- Drag a part's name on the Song timeline to move it in the order (runner: `drag X1 Y1 X2 Y2` on the name
  row). Undo takes it back.
- Panels menu highlights the open panels. "Back to ..." on the start page only after visiting a project.

## What to do (about 35 minutes)

1. **The owner's own complaints, one by one** (these are what matter most). For each say FIXED / PARTLY /
   NOT FIXED with evidence:
   a. can't zoom in on the timeline or scroll around it (should feel native on a trackpad);
   b. too many buttons, badly organised, especially in the Song section;
   c. slowness: switching a drum groove takes seconds before it plays; clicking a section header takes about
      3 s to select it; discarding ideas is slow;
   d. the play button looked out of place;
   e. tabs should close like in SuperBrick;
   f. "show project's folder" gave an error;
   g. ideas start playing by themselves and are confusing to stop;
   h. "play whole song" / "practice loop" / "play part yourself" buttons were confusing; he wants: select a
      section to loop it, otherwise Play just continues; mute and solo per track;
   i. a "What Play plays" menu was redundant;
   j. working on one section on its own, like SuperBrick's subbuilds.
2. **Speed**: `measure` every button that changes the music and that he would press often; list the times.
   Over 1 s is worth naming; over 2 s is a top item. Time opening a project from the start page too.
3. **Capture fast**: Listen, two ideas, a lead on top of the first, a third idea while the first loops. Is it
   obvious where each went and what is playing? Anything started or switched without asking?
4. Quote every label or message that still reads like a programmer wrote it.

End with "Anything that got worse than round 11" (or "Nothing got worse").
