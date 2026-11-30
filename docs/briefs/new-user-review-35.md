# Round 35: keys read from chords everywhere, a Key menu, play-again for changed chords, better intros and outros

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-34.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted at the
end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run
ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. Put
`wait 1` between a `play` and the K that keeps it. A reopened window has Listen off unless it was on when the
window closed: click Listen before playing.

Write `docs/reviews/new-user-35.md` (pictures in `docs/reviews/new-user-35/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 34

- A part's key is read from its chords everywhere: idea cards, the keep line, the Song tab and the agent's
  SONG DRAFT bar. A riff E5 | Am | B5 | E is "E minor"; E | A | D | G is "E minor" or "G major", not "A major".
- An agent's new or changed chords in a key far from the rest of the song are flagged in the SONG DRAFT bar and
  on the Song tab, with "Move ... to <key>".
- The Song tab has a Key menu: "Key: E minor?" is a guess until he picks one; then every part is judged against
  that key. Undo puts the guess back.
- When an agent changes chords under his recorded guitar, the SONG DRAFT bar offers "Play your guitar again over
  the new chords" (it loops the part and the next K replaces that take), or "Undo song changes".
- "Add an intro or outro": an intro can be drums and bass only or the whole band; an outro ends on the home
  chord. The source is never another intro or outro.
- Names chosen with "Name it" are capitalised in menus and messages ("Verse").
- A very long kept idea (e.g. a dropped file) gets a note on how to shorten it with Length.

## What to do (about 30 minutes)

1. Check round 34's top items: an agent writes Bb | Eb | F | Db into a part of an E-minor song (flag, Move, Keep);
   the idea cards' keys for his riffs; the "may clash" note and its play-again button (press it, play, K, then
   check the take was replaced and Undo brings the old one back).
2. A fresh evening: Start jamming, keep three ideas (one in another key), pick the song's key in the Key menu,
   build a song with a quiet intro and an outro, name the parts, Move the odd part into key, Balance, export.
   Time every click.
3. Look at every message, menu and card for a key named two different ways, or a key that does not match what he
   played.
4. Say what still confuses him or makes him wait, and what a musician would still miss before calling the
   result a finished song.
