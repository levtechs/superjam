# Round 41: round-40 fixes, band lanes as tracks, the Hear-it switch, the disco remix

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then the
"Runner notes learned the hard way" list at the top of `docs/briefs/new-user-review-7.md`, and
`docs/briefs/new-user-review-40.md` (how round 40 was run). Read `docs/reviews/new-user-40.md`: check each of its
top items again and say FIXED, PARTLY or NOT. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are 1.5x).
You may edit only `docs/reviews/`. No commits. Never play sound.

HARD RULE (the Mac has 16 GB and parallel renders crashed it three times): run ONE runner or `sj-review` process
at a time, never in a background `&` loop, never two at once. Renders now wait for each other anyway.

Keep scratch small: one `--projects` folder, deleted at the end. Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...`. Songs to open (copy into your `--projects` folder's `projects/`; never write
to `/Users/lev/projects`): the agent's club remix at `target/tmp/ui/review41/Happy Club Remix.sj`, the agent's disco
remix at `target/tmp/ui/review41/Happy Remix.sj` (left as an unkept draft), and the demo
`~/Library/Application Support/superjam/projects/Demo - Rise.sj` (a band song: drums, bass, guitar lanes). Run
each part at `--size 900x600` and `--size 1600x1000`.

Write `docs/reviews/new-user-41.md` (pictures in `docs/reviews/new-user-41/`). Lead with one line: "Could he
change an agent's song himself, and finish one of his own, with this?". Then the round-40 check list, then "The
five things that slow him down most", most costly first, each with what to change, then "Buttons that should not
exist", then a table of every timed click. Under 140 lines. Tell the parent with `--tell` when done (one message:
verdict and top three).

## What changed since round 40

- Space in the note editor plays only that clip, looping (Shift+Space with the band). A click writes a quarter
  note. "+ Track" stays visible under the track names; picking its sound happens in the Editor.
- "Choose what to keep" on a song nobody kept yet lists only the agent's latest changes; a part he leaves out
  stays out when the agent re-runs; the draft card says when his own changes stayed.
- "Hearing: Agent's version / Before the changes" in the Agents panel switches what plays without moving the
  playhead.
- Band rows (Drums, Bass, Guitar ...) can be renamed, removed, and turned into a track he edits note by note
  (right-click the row name). A drum track keeps the band's drum balance.
- Mute and solo of tracks are heard at once. The top bar's meters are outlines when silent.

## What to do (about 40 minutes)

1. Round-40 items: re-check each of the top 3 and the "Buttons that should not exist" list.
2. Demo - Rise: rename the Guitar row, turn Drums into a track, move one snare hit in the editor, Undo twice.
   Is it obvious that band rows and tracks are the same kind of thing now? Anything that still says "lane"?
3. The disco remix (an unkept draft): find what the agent changed, hear before/after with the switch, keep only
   the drums and bass with "Choose what to keep". Read every line each side is told.
4. Mute and solo three tracks quickly while playing (status line: what plays), then the Mixer at 900x600.
5. Add a track of his own and write a 4-note line; press Space: only the clip?
6. A fresh evening in a new project: Start jamming, keep two ideas, give it a shape, export from the File menu,
   find the file. Anything that got worse than round 40.
