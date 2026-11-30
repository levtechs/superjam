# Round 24: Record it again, a steady Song tab, the Mixer in dB, a fresh evening

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-23.md`. Also read `docs/reviews/new-user-23.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are
1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small: one `--projects`
folder, deleted at the end (the disk is nearly full: copy the demo projects at most once, with
`python3 tools/demo_projects.py <folder>`). Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a
stuck run ends. A menu item may not be clickable by its label; use `click-at` on its position from `look`. To
reopen the same project in a second run, pass `--session "<projects folder>/<name>.sj"`. `take PART TAKEID`
opens the take editor (take ids look like `t1`). `key Escape` presses Escape.

Write `docs/reviews/new-user-24.md` (pictures in `docs/reviews/new-user-24/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 23

- "Record it again" shows an orange strip under the top bar ("RECORDING AGAIN … press K: it replaces the old
  take") with "Cancel (Esc)"; Escape cancels too. The Keep button reads "Keep as the new take (K)" and the
  other-place buttons are hidden while it waits.
- The Song tab's arranging row (Repeat it, Move earlier/later, Take out, Open it) always takes the same room,
  so the part names no longer move down when a part starts looping. When nothing loops it holds a hint.
- Mixer and take levels read in dB ("-8.0 dB") and accept a typed number.
- Redo leaves the loop where it is (it moves only if the looped part is gone).
- The own-tempo message is short: "… That is your own tempo (the loop is 130)."
- The practice tempo box says "(240 is the fastest)" when a typed number is clamped.
- A chord the app cannot read, typed on an idea card, is said in the status line too.
- The part editor's Chords field sits on the Length/Tempo row; the song timeline hides the voice row when
  nobody sings.

## What to do (about 35 minutes)

1. **Check round 23's top items** (Record it again overwrite, no way out, arranging row shift, long own-tempo
   message, card headings) and say for each: FIXED, PARTLY or NOT FIXED.
2. **Record it again**: start it, cancel with Escape, start again, cancel with the button, start again and
   keep a new take. Then Undo. Is it clear at every moment what K will do?
3. **The Song tab**: on the Rise demo click a part's name, then click the same name again, then a different
   part's name, timing each with `measure`. Did anything move under the pointer?
4. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural,
   including the Mixer (type a level) and the part editor (type chords, change a sound). Time each click with
   `measure`. Note anything that makes him wait or guess.
