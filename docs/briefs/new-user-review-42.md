# Round 42: round-41 fixes, keeping part of an agent's draft, the editor, the Mixer at 900x600

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then the
"Runner notes learned the hard way" list at the top of `docs/briefs/new-user-review-7.md`, and
`docs/briefs/new-user-review-41.md` (how round 41 was run). Read `docs/reviews/new-user-41.md`: check each of its
top items and its "Buttons that should not exist" again and say FIXED, PARTLY or NOT. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` and `sj-review` for agent calls
(`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points (pictures are 1.5x).
You may edit only `docs/reviews/`. No commits. Never play sound.

HARD RULE (the Mac has 16 GB and parallel renders crashed it three times): run ONE runner or `sj-review` process
at a time, never in a background `&` loop, never two at once. To wait for another process, anchor the pattern so it
cannot match your own command: `while pgrep -f '^(\./)?target/debug/examples/drive ' >/dev/null; do sleep 5; done`.

Keep scratch small: one `--projects` folder, deleted at the end. Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...`. Songs to open (copy into your `--projects` folder's `projects/`, without
their `tmp`, `renders` and `cache` folders; never write to `/Users/lev/projects`): the agent's club remix at
`target/tmp/ui/review41/Happy Club Remix.sj`, the agent's disco remix at `target/tmp/ui/review41/Happy Remix.sj`
(left as an unkept draft), and the demo `~/Library/Application Support/superjam/projects/Demo - Rise.sj`. Run each
part at `--size 900x600` and `--size 1600x1000`.

Write `docs/reviews/new-user-42.md` (pictures in `docs/reviews/new-user-42/`). Lead with one line: "Could he
change an agent's song himself, and finish one of his own, with this?". Then the round-41 check list, then "The
five things that slow him down most", most costly first, each with what to change, then "Buttons that should not
exist", then a table of every timed click (SHOWN and TOOK, as in round 41). Under 140 lines. Tell the parent with
`--tell` when done (one message: verdict and top three).

## What changed since round 41

- "Hearing: Before the changes / Agent's version" no longer freezes: the earlier version is made in the
  background while the draft waits, so switching only swaps the two.
- "Choose what to keep" groups the agent's changes with one tick per group, in plain words; the button and the
  status say what really comes out (parts of the song, or new playing in places).
- The agent is told in a few lines what he kept and what he left out of its draft (and that left-out parts stay
  out), instead of one line per change. It is no longer told he added blocks it added itself.
- Undo of a change from before the project was reopened says what it takes back.
- Editor: every C is named, and the key under the pointer; a click writes a note as long as the "Notes" box says,
  starting on that step; places read "beat 2 of bar 8".
- Song: the band row menu says "Change its notes"; with the Editor open the edited row stays in sight; Jam's Keep
  button stays in one place; the leftover-tape message is said once.
- Mixer: every row has the same controls; usable at 900x600; the solo line names every soloed track.
- Export says where the file is: the project's exports folder (File > Show in Finder).

## What to do (about 40 minutes)

1. Round-41 items: re-check each of the top 3, item 4 (Undo after reopen) and the "Buttons that should not
   exist" list.
2. The disco remix (an unkept draft): switch Before / Agent's version three times while playing (time each),
   then keep only the drums and bass with "Choose what to keep". How many clicks? Is every line in words he uses?
   Then have the agent re-send its song (`sj-review run` of its `song.py` is not available: instead call
   `apply_song_change` with one of the left-out tracks changed) and read what each side is told.
3. Demo - Rise: turn Drums into a track ("Change its notes"), move one snare hit, change a hit's length, name a
   note by pointing at it. Then the Mixer at 900x600: mute, solo two tracks, move a fader.
4. A fresh evening in a new project: Start jamming, keep two ideas, give it a shape, add a track of his own with a
   4-note line, export from the File menu, find the file. Anything that got worse than round 41.
