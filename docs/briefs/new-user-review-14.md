# Round 14: a real evening with ideas, after the round-13 fixes and the new layout

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, and `docs/briefs/new-user-review-11.md` (the reworked
window). Also read `docs/reviews/new-user-13.md` to know what was found last time. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls.
You may edit only `docs/reviews/`. No commits. Never play sound. Keep scratch small (about 5 GB free): one
`--projects` folder, deleted at the end. Close a tab with `click-at` on its X (use `look` to find it).

Write `docs/reviews/new-user-14.md` (pictures in `docs/reviews/new-user-14/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 13

- New default layout: Jam, Song and Drums top left; Blocks is a column on the right (chains stack top to
  bottom when narrow); Mixer and Agents sit side by side under the song.
- Mute and solo agree: muting a soloed part ends the solo; soloing a part unmutes it. The Mixer has a fixed
  line under "Everything" (the solo notice or a short M/S hint), so rows no longer jump. M and S say a line.
- Export asks first when something is muted or soloed: "Save everything", "Save it as I hear it", "Cancel".
- After Undo of a keep, K keeps that same phrase the other way; a new phrase goes the usual way again.
- A lead, voice or bass kept while an idea is selected goes on top of it even with the music stopped.
- "Undo song changes" (on an agent's song draft) can itself be undone with the top Undo.
- A recorded take is drawn only inside its own part on the Song timeline.
- In a part's own tab: chords, tempo, length and bass can be changed; bass styles shown fit the part's meter.
- Drum choices "Crash at the start" and the fill buttons are filled orange when on.

## What to do (about 35 minutes)

1. **Check round 13's top items**: mute + solo on one row; export with a part muted; Undo then K, then a new
   phrase (should go the usual way); a lead kept while stopped with an idea selected; agent song draft,
   "Undo song changes", then top Undo; the intro's lead take inside the intro only.
2. **The layout**: does the first screen make sense? Is anything squeezed or wasting room (Blocks column,
   Mixer, Agents)? Close and reopen Blocks and Mixer from Panels; try Layout > Jam and Layout > Song.
3. **One evening, start to song** (the main thing), as in round 13: fresh `--projects` folder, three ideas,
   a lead and a voice on top of one, drummers and bass by chips, fix a chord, order on the Song timeline
   (drag), open one part as its own tab and change its chords and drums there, ask the agent for an intro
   and an ending, keep or undo its draft, mute and solo while listening, export. Note every moment he would
   stop and wonder, and every wait over 1 s (`measure`).
4. Quote every label or message that still reads like a programmer wrote it.

End with "Anything that got worse than round 13" (or "Nothing got worse").
