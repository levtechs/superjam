# Round 37: one warning per agent change, a chosen key judged evenly, quiet intros, Balance that keeps him on top

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-36.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted at the
end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run
ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. Put
`wait 1` between a `play` and the K that keeps it. A reopened window has Listen off unless it was on when the
window closed: click Listen before playing.

Write `docs/reviews/new-user-37.md` (pictures in `docs/reviews/new-user-37/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 36

- One agent chord change under his playing shows one red clash line (on the Song tab and the idea's card) with
  its two buttons; the draft bar no longer adds a second yellow warning or promises a Move that is not there.
  The idea card offers "Move to <key>" only in its details, and only when it lands the part in key.
- A key he chooses in the Key menu judges every part the same way. When all parts are in one other key the line
  offers "Move the whole song to <key>" and "Make <key> the song's key". "Hear the change" is gone for a key he
  chose himself.
- "An intro: ... drums and bass only" now plays quietly (Energy shows Quiet). The bass Plays menu says
  ", simpler" or ", busier" after an Energy change.
- "Balance it for me" keeps his own recorded parts at least a little above the band, and its message says the
  fader numbers are not loudness.
- Undo then K says which way K now keeps the phrase.

## What to do (about 30 minutes)

1. Check round 36's top items: an agent writes Bb | Eb | F | Db over his kept strum: count the warnings and
   buttons; use the card's buttons. Pick D major for an E-minor song: what is flagged and what do the two
   buttons do. Add a drums-and-bass intro: does it sound and read quiet. Big on a chorus: what the bass menu
   says. Balance with his guitar kept: where it lands, whether the message is clear.
2. A fresh evening: Start jamming, keep three ideas, give the song an intro, a Big chorus and an outro, name the
   parts, Balance, export. Time every click.
3. Look for any key, chord or part named two ways, any button that does nothing visible, any message that does
   not say what to do next.
4. Say what still confuses him or makes him wait, and what a musician would still miss before calling the
   result a finished song.
