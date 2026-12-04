# Brief: fourth first-time-user review (check the round-3 fixes, then new ground)

Read `docs/briefs/new-user-review.md` first: same persona (a guitarist with some music theory and no production
experience), same runner, same report style, same rules (edit only `docs/reviews/`, no sound, no questions, no
commits). Runner: `~/Library/Application Support/superjam/bin/drive-review SCRIPT --projects DIR --out DIR`
(use an absolute folder in your scratchpad for `--projects`; `wait N` now takes real time, so `wait 2` is enough
after most actions; new commands: `tab NAME` to switch panels, `drop PATH` to drop a sound file on the window).
A combo box shows in `look` as `menu X,Y = value`: click it with `click-at X Y`. Agent calls:
`agent TOOL {json}` in the script, or `~/Library/Application Support/superjam/bin/sj-review call TOOL '{json}' --session DIR`.

Stop by **04:55** (check `date`). Report with `oc.sh --tell` half-way and at the end.
Write `docs/reviews/new-user-4.md`, pictures in `docs/reviews/new-user-4/`.

## Part 1: were round 3's five things fixed? (20 minutes)
Read `docs/reviews/new-user-3.md`. For each of its "five things to fix first" and each smaller item, try it again
and mark FIXED / PARTLY / NOT FIXED with one line of evidence. In particular:
- Drop `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/rocky-groove.media/track-1-take-1.wav` (really 116 bpm). Is the right
  tempo now one click away and easy to see? (The first reading may still be wrong: another worker is on that.)
- An agent adds a part with only bass: does the draft banner say what the part lacks?
- An agent's failed sound: is it said in the status line?
- Export: is the path it shows the real one?
- Reopen a project with three ideas: is the selected idea in view, three cards across?
- Mixer rows staying put; the "what plays" picker in the top bar (the button that reads "Stopped: ..." or
  "Playing: ..."); "Loop this part" in the Order row of the Song tab.

## Part 2: new ground (25 minutes)
- **Voice**: "Keep as" now has Voice. Use `play line 100 4` as a stand-in for humming a melody (it is a single
  line), keep it as a new idea on Voice, then put a guitar part on top. Does the app treat a voice sensibly
  (words on the card, the Song tab's voice row, the Mixer's Voice row, which ready-made blocks are offered)?
- **Sound menu** ("Sound v" in the top bar): does a newcomer understand what to pick and what "Hear myself" is?
  (Do not expect sound: the runner has no sound card.)
- **Levels**: the Mixer now has a fader on "Drums" and an "Everything" row. Clear?
- **A whole evening in ten minutes**: one pass from an empty project to an exported song with two ideas, a voice
  line, an agent-made sound, an agent-written extra part, and a changed order. Count every moment the person
  would not know what to do next.

## Report
Lead with: "Is it ready to hand to the owner at 8:30?" in one sentence, then the fix table, then at most five
things to fix first (most damaging first, each with what you saw and what you expected), then smaller things,
then what is good and must not be undone. Plain words.
