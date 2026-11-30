# Round 32: naming parts, intro and ending, balance, key changes, the paged drum grid

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-31.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (well under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted
at the end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck
run ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. The
runner's `close` command closes the window the way the app does (it saves unkept playing). Put `wait 1`
between a `play` and the K that keeps it.

Write `docs/reviews/new-user-32.md` (pictures in `docs/reviews/new-user-32/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 31

- The Song tab has "Add an intro or outro" (a short part made from the first or last part's chords and band),
  "Ending: rings out / stops / fades" and, for the looping part, "Name it" (verse, chorus, bridge, ... or your
  own word). Named ideas keep their card in Jam ("Verse" instead of "Idea A"). All of these undo.
- The Mixer has "Balance it for me": sets the parts' levels against the drums in one step (one Undo).
- Keeping playing marks it kept in the saved tape at once, so after a crash it does not come back as unkept.
- An idea in another key than the others says so when it is kept. The Song tab puts the key note on its own
  line with "Hear the change" (plays from just before that part).
- An idea kept at its own tempo with the practice drummer shows no tempo guesses on its card.
- Export: the last chord rings at most 3 s after the final bar, fading.
- Agents panel shows the short command `sj mcp`; Copy gives the whole one.
- The drum grid shows two bars at a time ("Showing bars 1-2 / bars 3-4") when all bars would make the steps too
  small to click; while playing it follows the playhead. Drum messages say "made louder" / "made softer".

## What to do (about 30 minutes)

1. **Check round 31's top items** (duplicate idea after a crash, small drum steps and wrong messages, key note
   only on the Song tab). FIXED / PARTLY / NOT FIXED each, with what you saw.
2. **Shape a song**: keep two ideas, name them verse and chorus, add an intro and an outro, set the ending to
   fade, Undo and Redo a few of these. Is it clear what each did? Does the Jam card follow the new names?
3. **Balance**: make one part much too loud in the Mixer, press "Balance it for me", then Undo. Clear?
4. **Key change**: keep one idea in E minor, then one in A major (strum chords in A). What is said at keep time
   and on the Song tab? Does "Hear the change" do what it says?
5. **Drum grid**: with the default layout, click steps on both pages; play and watch it follow; does a picked
   page stay while you work?
6. **One short evening** (15 minutes) from a fresh project (Start jamming) to an exported song with an intro,
   verse, chorus and an ending.
7. **What would a real musician still miss?** Up to five things, most important first.
