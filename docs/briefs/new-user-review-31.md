# Round 31: playing brought back, one Keep with a menu, parts that do not match, the drum grid

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-30.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (well under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted
at the end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck
run ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. The
runner's `close` command closes the window the way the app does (it saves unkept playing). Put `wait 1`
between a `play` and the K that keeps it.

Write `docs/reviews/new-user-31.md` (pictures in `docs/reviews/new-user-31/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 30

- Playing brought back from last time: K keeps its longest phrase not kept yet (not a scrap at its end). The
  phrases he kept, and their ring, stay out of what is saved. Marking a stretch that is already an idea says
  which idea it is instead of making a copy.
- One Keep button. The other place (a new idea, or on top of the looping idea) is in a small "Keep somewhere
  else" menu beside it, greyed when there is nothing new to keep; Shift+K still keeps it the other way.
- An idea kept while playing along with the drummer shows no tempo guesses ("maybe ...") on its card; other
  ideas only get half, double, or two-thirds/one-and-a-half guesses.
- The Song tab says, under its title, when a part is at another tempo than the rest ("Play Idea B at 104" fixes
  it in one click, without changing pitch; Undo puts it back) or in another key (E minor and G major count as
  one key).
- The first idea's message says "Press Space to hear it with the band" when nothing plays; Play then says what
  plays.
- The whole row of an idea in the list (3 or more ideas) is a click target.
- The drum grid is wider and taller (bigger steps); the changes sit in one narrow column beside it.
- The tape's "N s ago" times are drawn over the playing, so none hides.

## What to do (about 30 minutes)

1. **Check round 30's top items** (K on brought-back playing keeps a scrap, ideas in different keys and tempos
   joined with no word, the Keep row growing to four controls, silly tempo guesses, small guesses) and say for
   each: FIXED, PARTLY or NOT FIXED.
2. **Brought-back playing**: play a riff, then a strum, keep the strum, `close`, reopen, press K. Is the riff
   kept (not a scrap)? Press K again: does it say there is nothing new? Mark the kept strum on the tape and
   press K: does it say it is already an idea?
3. **Parts that do not match**: keep one idea at 104 with the drummer, then one played alone at about 88 in
   another key. Look at the Song tab. Use the one-click tempo fix, then Undo, then Redo.
4. **The drum grid**: click steps on and off in each row; is any step hard to hit?
5. **One short evening** (15 minutes) from a fresh project (Start jamming) to an exported song: keep two or
   three ideas, change a drummer and a bass, add a keys part, order the song, export. Time each click with
   `measure`.
6. **What would a real musician still miss?** Up to five things, most important first.
