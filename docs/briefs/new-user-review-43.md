# Round 43: round-42 fixes, several solos and pan, Before right after opening, Undo of "Don't keep"

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then the
"Runner notes learned the hard way" list at the top of `docs/briefs/new-user-review-7.md`, and
`docs/briefs/new-user-review-42.md` (how round 42 was run). Read `docs/reviews/new-user-42.md`: check each of its
top items, "The five things that slow him down most" and its "Buttons that should not exist" again and say FIXED,
PARTLY or NOT. Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review` and `sj-review` for
agent calls (`SJ_SESSION=<project folder> SJ_AS=agent sj-review call ...`). Coordinates are logical points
(pictures are 1.5x). You may edit only `docs/reviews/`. No commits. Never play sound.

HARD RULE (the Mac has 16 GB and parallel renders crashed it three times): run ONE runner or `sj-review` process
at a time, never in a background `&` loop, never two at once. To wait for another process, anchor the pattern so it
cannot match your own command: `while pgrep -f '^(\./)?target/debug/examples/drive ' >/dev/null; do sleep 5; done`.

Keep scratch small: one `--projects` folder, deleted at the end. Run the runner under
`perl -e 'alarm 600; exec @ARGV' ...`. Songs to open (copy into your `--projects` folder's `projects/`, without
their `tmp`, `renders` and `cache` folders; never write to `/Users/lev/projects`): the agent's club remix at
`target/tmp/ui/review43/Happy Club Remix.sj`, the agent's disco remix at `target/tmp/ui/review43/Happy Remix.sj`
(an unkept draft), and the demo `~/Library/Application Support/superjam/projects/Demo - Rise.sj`. Run each part at
`--size 900x600` and `--size 1600x1000`.

Write `docs/reviews/new-user-43.md` (pictures in `docs/reviews/new-user-43/`). Lead with one line: "Could he
change an agent's song himself, and finish one of his own, with this?". Then the round-42 check list, then "The
five things that slow him down most", most costly first, each with what to change, then "Buttons that should not
exist", then a table of every timed click (SHOWN and TOOK). Under 140 lines. Tell the parent with `--tell` when
done (one message: verdict and top three).

## What changed since round 42

- "Before the changes" pressed soon after opening no longer freezes the window: it says the earlier version is
  being made, the song keeps playing, and it switches by itself once ready. Later switches only swap.
- After he keeps part of a draft, the agent is told what he kept and what he left out; a part he left out stays
  out when the agent re-sends, and the window says so in plain words.
- Undo after reopening, when his last change was "Don't keep", brings the agent's changes back as a draft to
  choose from again (not quietly kept).
- Several solos at once (a second S adds, a lit S takes that one out), on tracks and band parts; the solo line no
  longer moves the rows. Band parts can be panned.
- Mixer rows all have the same controls, band rows included (Effects lists their blocks).
- A band row turned into a track says where its blocks went.
- Rise's parts read "Drums in" and "Bass in"; the editor says lengths and places in plain words.
- No retune button after a keep, and no question mark on the key.
- Leaving a project (start page, or opening another) frees its sound from memory.

## What to do (about 40 minutes)

1. Round-42 items: re-check each of the top 3 and the five slow things, and the "Buttons that should not exist".
2. The disco remix (an unkept draft): open it and press "Before the changes" within five seconds. Is the window
   still usable meanwhile, and does it switch by itself? Then switch three more times while playing (time each).
   Keep only drums and bass, have the agent re-send (`apply_song_change` with one left-out track changed) and read
   what each side is told. Then "Don't keep" the re-sent draft, reopen the project and press Undo twice: what
   comes back, and is it said plainly?
3. Demo - Rise: solo two band parts and one track at once, take one solo off, pan the bass a little left, turn
   Drums into a track and see where its blocks went. Mixer at 900x600.
4. A fresh evening in a new project: Start jamming, keep two ideas, give it a shape, add a track of his own with a
   4-note line, export from the File menu, find the file. Anything that got worse than round 42.
