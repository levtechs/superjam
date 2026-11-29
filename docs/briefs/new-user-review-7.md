# Seventh round: the last check before he wakes up

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` for the runner commands added later (`tab`, `drop`, `click-at` on pickers,
`--projects DIR`, real-time `wait`). Use the frozen runner `~/Library/Application Support/superjam/bin/drive-review`
and, for agent calls outside the runner, `sj-review` in the same folder. This file says only what is new.
You may edit only `docs/reviews/`. No commits. Never play sound.

Runner notes learned the hard way:

- Put `wait 1` between `play ...` and `key K`.
- Once an idea plays, `click Play` can match the top bar's "Playing: idea A  v" picker. Use `key Space` to start
  and stop.
- Pickers show in `look` as `menu X,Y = <value>`; open them with `click-at X Y`, then `click <choice>`.
- A take on the Song timeline is painted, not a labelled thing. Click it with `click-at X Y` at a point inside
  the coloured band of the guitar (or lead, voice) row; take a `shot` first to find it (in the Two Bars of
  Sunday demo `click-at 190 245` hits the verse's guitar take). A window titled "Your guitar in ..." opens.
- When two things carry the same words (the top bar's Listen and the Listen inside "Play it yourself"), `click`
  takes the first; use `click-at X Y` from `look` for the other.
- With `--projects DIR` the project opened last opens again on the next run. Use a fresh folder to see the very
  first screen.
- The `agent TOOL {json}` command now runs while the window keeps going, so `agent transport {...}` works.

## What changed since round 6 (05:10 to 05:30)

- An empty project shows "Or look at a finished song first:" with a button for each demo. Fill a fresh folder:
  `python3 /Users/lev/code/superjam/tools/demo_projects.py <your scratch dir>`, then `--projects <that dir>`.
- Demo songs open as kept songs: no "SONG DRAFT" banner. Their block cards and knob names are in plain words.
- The Song header says "7 parts, 11 in the order". A repeating take is labelled "your playing, repeating".
- Take editor wording: Instrument; Starts at "bar 2, beat 3"; Plays for "4 bars"; Leaves out "0.00 seconds from
  the start of the recording"; Loudness "as recorded" or "+3.0".
- "Play it yourself" opens under the top bar. While it is open, K keeps the take on the part being learned,
  whether the loop plays or not, and says `Kept your guitar take on "intro": 8 bars.` The Silence button says
  what it did.
- The Agents panel folds failed tries into one line ("6 tries did not work ... Show them").
- **The agent can press Play.** New tool `transport`: `{"play": true}`, `{"play": false}`, `{"bar": 5}`,
  `{"at_s": 30}`, `{"what": "song"}` or `{"what": "loop"}`, alone or together; with no arguments it only says
  what the window is doing. `get_state` has a "Window:" line. The status line in the window says "Your agent
  pressed Play." and the like.

## What to do (about 35 minutes)

1. **Check the round-6 list.** For each "fix first" item and each smaller item in `docs/reviews/new-user-6.md`,
   say FIXED, PARTLY or NOT FIXED with the text or picture that shows it.
2. **The very first screen**, fresh folder: what does he see, does he find the demos, does a demo open in a
   state he understands (no banner asking him to decide something he did not start)?
3. **Play a part myself** in "Demo - Rise": both ways (loop playing, loop stopped), then "Use my take instead",
   then Undo. Is the top bar reachable the whole time?
4. **The agent presses Play**: with a demo open, run `agent transport {}`, `agent transport {"play":true}`,
   `agent transport {"bar":5}`, `agent transport {"what":"song","bar":9,"play":true}`,
   `agent transport {"play":false}`, `agent transport {"what":"loop"}`, with `wait 2` and `status` between. Does
   the window do it, and would he understand from the screen who did what? Try one wrong request (a bar past the
   end, `{"what":"nothing"}`): is the answer to the agent useful, and is the person left alone?
5. **One short evening from an empty project**, as in round 6 step 5, stopping where he would stop.
6. Anything that got **worse** since round 6.

## The report

Write `docs/reviews/new-user-7.md` (pictures in `docs/reviews/new-user-7/`), leading with:

- **Ready to show him at 8:30?** Yes or no, and the one thing most likely to put him off in the first half hour.
- **Fix first** (at most five, in order, each with the exact text or picture and the fix you would make).

Then the round-6 table, then notes per step. Be done by 06:15. Tell me half-way and at the end with
`~/.claude/skills/opencode-subagents/oc.sh --tell "..."`.
