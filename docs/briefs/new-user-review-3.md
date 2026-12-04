# Third round: one whole session, from first open to an exported song

Read `docs/briefs/new-user-review.md` first: it describes who you are playing (a guitarist with some theory, no
music-production experience, who has given up on other studio programs), how the runner works, and the report
format. This file only says what is different in round 3.

## What changed since the earlier rounds

- The runner's `wait N` now takes real time (it used to finish almost at once, which made the app look slower to
  react than it is). Use `wait 2` after anything an agent does and `wait 1` after your own clicks.
- New runner commands: `tab NAME` (jam, song, drums, loop, blocks, mixer, agents) shows a panel;
  `drop PATH` drops a sound file on the window. A picker shows up in `look` as `menu X,Y = value`: open it with
  `click-at X Y`, then `click` the choice.
- Use `--projects DIR` (a new empty folder of your own under `docs/reviews/new-user-3/`), not `--session`.
- New in the window: the practice drummer has a Tempo control in the top bar and follows the "Band plays" style;
  the Keep button says where the phrase goes; "Tempo wrong?" also takes a typed tempo; the Song tab has Export,
  an Order row and section-name clicks; a sound file dropped on the window becomes an idea; Undo is always at the
  right of the status line; the Drums tab was reworked.
- What was fixed is listed in `docs/reviews/fix-list.md` (both tables). Do not re-check each row; just notice
  if something there is still wrong.

## What to do

Play one evening of this person's life with the app, start to finish, and stop where he would stop:

1. Open it for the first time. Set the practice drummer to a style and tempo you like. Turn Listen on, play a
   rhythm part (`play strum ...`), keep it. Fix anything it got wrong (tempo, chords).
2. Choose a drummer and bass for it. Open Drums and change the beat a little by hand.
3. Play a second, different part as a new idea at another tempo or feel. Put a lead line on top of one of them.
   Take one part off again. Undo something.
4. Drop one of these recordings on the window and see what it makes of it (they are real guitar takes at about
   116 bpm): `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/rocky-groove.media/track-1-take-1.wav`.
5. Ask "your agent" for help, by running agent tool calls the way the earlier rounds did
   (`agent TOOL {json}`): a sound for the guitar ("warmer, a bit crunchy"), a punchier kick, then a real song
   out of your ideas (an intro, the ideas as verse and chorus in a sensible order, an ending). Decide on each
   draft the agent leaves: keep or undo.
6. Open Song. Play the whole thing, change the order of parts, loop one part, export the song, find the file.
7. Close, open the project again, and check everything is as you left it.

## The report

Write `docs/reviews/new-user-3.md` (pictures in `docs/reviews/new-user-3/`). Same format as before, but lead
with two short sections:

- **Would he finish a song with this?** Yes or no, and the one thing most likely to stop him.
- **The five things to fix first**, in order, each with the exact text or picture that shows it and the fix you
  would make. Only real problems; if there are fewer than five, list fewer.

Then the full list (blockers, confusing, polish), and a short "what worked well" so it is not undone by later
changes. Say plainly what you could not check with the runner (sound itself, real guitar input, Cmd+Z).
You may edit only files under `docs/reviews/`. Stop by 04:25.
