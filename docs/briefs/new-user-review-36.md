# Round 36: a clash line with two ways out, Move only when it lands in key, outros that lead home, Energy

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-35.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted at the
end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run
ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. Put
`wait 1` between a `play` and the K that keeps it. A reopened window has Listen off unless it was on when the
window closed: click Listen before playing.

Write `docs/reviews/new-user-36.md` (pictures in `docs/reviews/new-user-36/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 35

- When a part's chords end up in another key than the one he played it in (an agent's chords, a Move, or an
  Undo that brought an old take back), a red line on the Song tab and on that idea's card says "Your guitar in
  Idea B was played in E minor; its chords are now in Bb major, so they clash." with two buttons: "Go back to
  the chords you played" and "Play it again over these chords". Such a part is no longer offered a Move.
- "Move X to <key>" is offered only when it really lands the part in key (or one chord short, then it says
  "closer to"). A chosen key judges every part by its chords' notes.
- The Key menu counts ideas the way their cards read them, and names minor keys C# and G#. The Song tab header
  shows the key the song is judged in.
- "An outro: 4 bars of X, then B7 leads home to E minor": its last two chords are V and I, and his recorded
  playing in it stops before them.
- The part panel has **Energy: Quiet / Normal / Big** (drums lighter or harder with a crash and fill, bass
  simpler or busier), one Undo.
- Bass styles have one short name on the Jam card and in the part panel.

## What to do (about 30 minutes)

1. Check round 35's top items: an agent writes Bb | Eb | F | Db over his kept E-minor strum (`set_section`):
   read the clash line, press each button and Undo after each; Move on a part with no recorded playing; Key
   menu counts against the cards; pick D major for an E-minor song and see what is flagged; add an outro and
   say whether its ending sounds like an ending (the chords) and whether his playing clashes with it.
2. A fresh evening: Start jamming, keep three ideas, give the song a quiet intro, a Big chorus (Energy) and an
   outro, name the parts, Balance, export. Time every click.
3. Look for any key, chord or part named two ways, any button that does nothing visible, any message that does
   not say what to do next.
4. Say what still confuses him or makes him wait, and what a musician would still miss before calling the
   result a finished song.
