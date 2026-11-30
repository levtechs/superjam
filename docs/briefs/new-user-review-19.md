# Round 19: keep rules, tempo, chords per bar, blocks Off

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-18.md`. Also read `docs/reviews/new-user-18.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are
1.5x). You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small: one `--projects`
folder, deleted at the end (the disk is nearly full: 3 GB free). Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends. A menu item may not be clickable by its label; use
`click-at` on its position from `look`. Leave a gap (`wait 3`) between two `play` commands, or the two
phrases run together into one.

Write `docs/reviews/new-user-19.md` (pictures in `docs/reviews/new-user-19/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 18

- A phrase played at its own tempo over the practice drummer is kept at that tempo, and the drummer follows it.
- With the loop stopped and an idea with guitar selected, a single-note melody goes on top of it as a lead
  (at its tempo); strummed chords become a new idea at their own tempo. The small option buttons now read
  "or: as a new idea" / "or: on top of X".
- A chord typed into one bar of a part whose chord list is shorter than the part changes only that bar. The
  message says when the lane switched from its pattern to written notes.
- Undo leaves the loop and the playhead where they are.
- "Without" (blocks bypassed) shows "Off" on every card and says what it did.
- A project that holds only ideas reopens on Jam; one with arranged parts reopens on Song.
- "Loop" on an idea card also starts playback when stopped.
- The export message explains the seconds of ring-out at the end.
- New copies of the example songs start with an empty Agents list.

## What to do (about 35 minutes)

1. **Check round 18's top items** and say for each: FIXED, PARTLY or NOT FIXED.
2. **Keep rules**: on a fresh project keep a strummed idea; then, with the loop stopped and that idea selected,
   play a single-note line and press K (expect: on top as a lead); then strum something new and press K
   (expect: a new idea). Then play at 100 over the practice drummer at 117 on another fresh project.
3. **Chords per bar**: in the Rise demo's "band" part (8 bars), type a chord in bar 1 of the keys and check
   that bar 5 keeps its old label, and that Undo leaves the loop where it was.
4. **Blocks**: switch "Without" and back; is it clear?
5. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural.
   Time each click with `measure`. Note anything that makes him wait or guess.
