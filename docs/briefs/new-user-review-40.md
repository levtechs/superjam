# Round 40: the free-track song, the note editor panel, the new home page, an agent re-running its script

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md`, the "Runner notes learned the hard way" list at the top of
`docs/briefs/new-user-review-7.md`, `docs/briefs/new-user-review-16.md` and `docs/briefs/new-user-review-30.md`
(runner and disk notes still apply). Skim `docs/reviews/new-user-38.md`. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now; it gained `--size WxH`,
`swipe X Y DX DY [shift|alt|cmd]` and `rclick-at X Y`) and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`; `sj-review run script.py` runs a song script).
Coordinates are logical points (pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play
sound.

Keep scratch small: one `--projects` folder, deleted at the end. Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...`. A finished agent-made song to open is at
`target/tmp/ui/review40/Happy Club Remix.sj` (copy it into your `--projects` folder's `projects/`; never write to
`/Users/lev/projects`). Run each part at two sizes, `--size 900x600` and `--size 1600x1000`.

Write `docs/reviews/new-user-40.md` (pictures in `docs/reviews/new-user-40/`). Lead with one line: "Could he
change an agent's song himself, and finish one of his own, with this?". Then "The five things that slow him
down most", most costly first, each with what to change. Then "Buttons that should not exist" (anything a
natural key, a drag, a double-click or another panel already does). Then a table of every timed click. Under
140 lines. Tell the parent with `--tell` when done (one message: verdict and top three).

## What changed since round 39

- A song has any number of named tracks (the Song tab lists them, one row each, over the parts across the
  top). Each track holds notes (a synth or sampled sound), drum hits (a kit), or recorded audio, per part.
- The Song tab: swipe sideways or shift+wheel to scroll, pinch or cmd+wheel to zoom, Option+swipe or
  Option+pinch for row height. Click anywhere on the ruler, chords or lanes to put the playhead there. Click a
  part's tab to select it, drag it to move, Delete/Backspace takes it out, double-click opens it; a small "loop"
  pill loops it; right-click has the rest. The "+" tab after the last part adds an intro, outro, a part not
  played yet or an empty 4-bar part. "+ Track" sits under the track names.
- The note editor is a docked panel, not a window: double-click a cell (an empty cell writes new notes). A
  note sounds when placed or edited, a key on the left sounds when clicked, and Space plays only that clip.
  The band's drums open in the same panel.
- The home page lists projects under Recent and Unlisted (projects an agent or the command line made start
  unlisted); right-click lists or unlists them.
- File menu: Export the song, Versions. The song-draft bar lives at the top of the Agents panel. The top bar
  shrinks its meters to a dot in a narrow window.
- When the person changes something while an agent's draft waits, and the agent then re-runs its script, the
  person's change stays and the agent is told what he changed.
- Projects are small: caches live outside the project; sounds are stored as FLAC.

## What to do (about 40 minutes)

1. Home page: find the Happy project (it starts Unlisted), list it, open it. Read every button there.
2. Find your way around the agent's song: scroll to the second drop, zoom in on 4 bars, make the rows taller,
   put the playhead on the drop's first bar and start playing from there. Time each.
3. Change it himself: move one kick hit in Drop 1, lengthen a bass note, take out a part and Undo, move the
   Outro before the last Chorus, add an outro to a part that has none. Does each take one obvious gesture?
4. Add a track of his own: "+ Track", pick a sound, double-click an empty cell, write a 4-note line, press
   Space (does only the clip play?), set its level and a send in the Mixer.
5. Agent round trip: with `sj-review`, have the agent change a part (apply_song_change, or a short script with
   `sj-review run`); in the window use "Choose what to keep" to keep only some of it; then change a note of the
   agent's yourself, have the agent send the same change again, and read what each side is told.
6. A fresh evening in a new project: Start jamming, keep two ideas, give it a shape, export from the File
   menu, find the file. Note anything that got worse than round 38.
7. At 900x600: anything cut off, overlapping or unreachable.
