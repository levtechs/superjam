# Simulated first-time user, round 10 (a short last check of the final build)

Read `docs/briefs/new-user-review-8.md` first: the person you play, the runner (`drive-review`, `sj-review`
in `~/Library/Application Support/superjam/bin/`, both refreshed at 07:24), the rules (edit only
`docs/reviews/`, no sound, no commits, small scratch use) and the report format are the same.

This is a short check. Write `docs/reviews/new-user-10.md` (pictures in `docs/reviews/new-user-10/`) by
**08:00 at the very latest**, even if you have not finished every step; say which steps you skipped. Tell
the parent with `--tell` when done (one message, with the verdict and anything that got worse). Lead with
"Ready at 8:30?" in one line. Keep the report under 80 lines.

## Part 1: check these fixes (FIXED / PARTLY / NOT FIXED with what you saw)

Rows E1 to E4 in `docs/reviews/fix-list.md`, section "Round 9":

1. Undo right after keeping a lead on top of an idea ("Keep as" Lead, play, K, Undo): the status must say
   what was undone and that "Keep as" is on Lead again, and K must then put the lead on top of the idea
   again. Then the same for a second idea kept with the small "as a new idea" button: after Undo, K must
   make a new idea again.
2. An agent's new part with chords, drums and bass but no guitar or keys (`agent set_section`,
   `agent set_drums`, `agent set_bass`): the song draft bar must say that nobody plays its chords yet.
3. The idea card's small note line, the export status line, and the Add block menu (click "+  Add block",
   then a sound's row, e.g. `click-at 90 585` for Guitar when the Blocks panel is empty): do they read in
   plain words?
4. Song tab on the "Rise" demo (first screen of a fresh `--projects` folder offers it only when the demos
   are in that folder: run `python3 /Users/lev/code/superjam/tools/demo_projects.py DIR` on your scratch
   projects folder first): each bar's chord should be readable under the part names.

## Part 2: fifteen minutes, start to finish

New `--projects` folder. Practice drummer, an idea, a lead on top, one agent sound, an agent song draft,
keep it, Song tab, export, reopen. Use `wait` between steps (it is real time). Report only what is
broken or got worse since `docs/reviews/new-user-9.md`; do not repeat items the fix list marks "left".

End with "Anything that got worse" (or "Nothing got worse").
