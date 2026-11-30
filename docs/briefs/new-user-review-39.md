# Round 39: ideas kept after the song has a shape, outros that finish the part, keyboard after clicks

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-11.md` (the reworked
window), `docs/briefs/new-user-review-16.md` (the part editor and runner extras) and
`docs/briefs/new-user-review-30.md` (its runner and disk notes all still apply). Also read
`docs/reviews/new-user-38.md`. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
(refreshed now) and `sj-review` for agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

The disk is nearly full (under 1 GB free at times). Keep scratch small: one `--projects` folder, deleted at the
end. Do not copy the demo projects. Run the runner under `perl -e 'alarm 600; exec @ARGV' ...` so a stuck run
ends. To reopen the same project in a second run, pass `--session "<projects>/projects/<name>.sj"`. Put
`wait 1` between a `play` and the K that keeps it. A reopened window has Listen off unless it was on when the
window closed: click Listen before playing.

Write `docs/reviews/new-user-39.md` (pictures in `docs/reviews/new-user-39/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 38

- Once the song has a shape (a named part, an intro or outro, a part played twice), a newly kept idea is NOT put
  into the song by itself. Its keep message says so, and its card says "Idea D is not in the song yet" with
  "Put it in the song" (it goes in before the outro; Undo takes it out). Looping an idea that is not in the song
  plays that idea alone with the band.
- An outro now plays the source part once through (his playing included), then two more bars: the V chord and
  the home chord (e.g. E | A | D | G | B7 | Em). The menu item says so.
- A phrase played alone whose last bar is only a ringing note is kept one bar shorter (a 4-bar arpeggio should
  be 4 bars, not 5).
- With a key he picked that the parts are not in, the header reads "in E minor (you picked D major)".
- Chord fields and idea lists spell "%" out (E | % reads E | E).
- "Keep at this tempo" always re-keeps, even at the tempo it already has.
- Key moves say "moved up"/"moved down" (no semitones); Energy says "the rest a little louder".
- K says why when it cannot keep (still keeping; the project still opening).
- Space, K, Cmd+Z and Esc work right after clicking any button (only a text field being typed in takes them),
  and Space no longer presses the last clicked button again.

## What to do (about 30 minutes)

1. Check round 38's top items: shape a 3-idea song, keep a fourth idea, read its message and card, loop it,
   then "Put it in the song" and Undo; add an outro and listen for where his playing stops (look at the part's
   takes and chords); keep a 4-bar arpeggio alone and read its length; pick D major for an E-minor song and
   read the header; click Undo, then press Space, then K (does each do what he expects?).
2. A fresh evening: Start jamming, keep three ideas, give the song a shape, an intro, a Big chorus and an
   outro, name the parts, Balance, export. Time every click.
3. Look for any key, chord or part named two ways, any button that does nothing visible, any message that does
   not say what to do next.
4. Say what still confuses him or makes him wait, and what a musician would still miss before calling the
   result a finished song.
