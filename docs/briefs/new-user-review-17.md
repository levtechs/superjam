# Round 17: chords, made sounds, melody on top

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window) and `docs/briefs/new-user-review-16.md` (the part editor and runner extras). Also read
`docs/reviews/new-user-16.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound. Keep scratch small: one `--projects` folder, deleted at the end. Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...` so a stuck run ends. Note: a menu item may not be clickable by its label;
use `click-at` on its position from `look`.

Write `docs/reviews/new-user-17.md` (pictures in `docs/reviews/new-user-17/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 16

- Double-clicking a part's name on the Song timeline opens that part.
- Chords typed into a part's piano roll ("Am F C G", Enter) become the part's chords: the bar labels change and
  the bass follows. Status lines name "Idea A" or the part, not "a".
- "+ Add a part" > Keys switches the panel to the new keys part and says so.
- With an idea looping that already has his guitar chords, a single-note melody played over it goes on top as
  a lead ("It was a single-note line, so it went on top as a lead."); new chords become a new idea. Undo, then
  K, keeps it the other way.
- Sounds the agent makes: ask through `sj-review call create_instrument` (the guide topic "Making instruments",
  `sj-review guide "Making instruments"`, has starting programs). The new sound appears at the top of a part's
  Sound list marked "(new)"; picking it shows "Keep this sound" / "Discard it".

## What to do (about 35 minutes)

1. **Check round 16's top items** and say for each: FIXED, PARTLY or NOT FIXED.
2. **Melody over chords**: strum an idea, loop it, play a single-note line over it with K; then Undo, K. Then
   play new chords over the loop with K. Does each land where he expects, and does the message say so?
3. **Chords by typing**: in a part, type a progression in the roll and check the Song timeline labels and bass.
4. **A made sound**: have the agent make a keys sound for one part and set that part to it, then find it in the
   window, keep one, and on another try discard. Is it clear what is new and what Keep does?
5. **One short evening** (15 minutes) from a fresh project to an exported song, using whatever feels natural.
   Time each click with `measure`. Note anything that makes him wait or guess.
