# Round 38: naming the key a move lands in, Undo that brings an agent draft back, cleaner cards

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-37.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted at the
end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run
ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. Put
`wait 1` between a `play` and the K that keeps it. A reopened window has Listen off unless it was on when the
window closed: click Listen before playing.

Write `docs/reviews/new-user-38.md` (pictures in `docs/reviews/new-user-38/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 37

- "Move the whole song" names the key it lands in: an E-minor song moved onto D major's notes reads "Move the
  whole song to B minor (the notes of D major)", and the header and message say B minor.
- Undo of a new idea no longer claims K will keep on top of a looping idea when nothing loops.
- Balance's message is short ("the bass came up ... Your guitar stays on top"); why fader numbers differ is in
  the button's hover text.
- Go back (on a clash) then Undo brings the agent's SONG DRAFT bar back with its chords.
- While RECORDING AGAIN is up, Undo cancels the recording first.
- One drummer chip per sound (takes that read the same are left out).
- After he picks a tempo for an idea ("Tempo wrong?" or a chip), no more "maybe" tempo guesses on its card.
- The Song header always names the key; chords typed in the roll are written out (no "%").
- A part with no recorded playing in another key always gets "Move <part> to <key>".
- Export says "The last chord rings out a little after the end."

## What to do (about 30 minutes)

1. Check round 37's top items: pick D major for an E-minor song with two parts and use the move button; Undo a
   new idea and read the line; Balance with his guitar kept; an agent writes Bb | Eb | F | Db over his strum,
   then Go back, then Undo; Play it again, then Undo; drummer chips on the cards; set a tempo with "Tempo
   wrong?" and look for leftover guesses; let the agent add a new part in Bb major and look for its Move.
2. A fresh evening: Start jamming, keep three ideas, give the song a shape, an intro, a Big chorus and an
   outro, name the parts, Balance, export. Time every click.
3. Look for any key, chord or part named two ways, any button that does nothing visible, any message that does
   not say what to do next.
4. Say what still confuses him or makes him wait, and what a musician would still miss before calling the
   result a finished song.
