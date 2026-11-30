# Round 15: instruments, the horn demo, and the round-14 fixes

Read `docs/briefs/new-user-review.md` first (who you play, how the runner works, the report format), then
`docs/briefs/new-user-review-3.md` (runner commands added later), the "Runner notes learned the hard way"
list at the top of `docs/briefs/new-user-review-7.md`, and `docs/briefs/new-user-review-11.md` (the reworked
window). Also read `docs/reviews/new-user-14.md` to know what was found last time. Use the frozen runner
`~/Library/Application Support/superjam/bin/drive-review` (refreshed now) and `sj-review` for agent calls.
Runner extras: `tab part ID` opens a part's own tab; `measure LABEL` / `measure-at X Y` time a click;
`--home` starts on the start page. You may edit only `docs/reviews/`. No commits. Never play sound. Keep
scratch small (about 5 GB free): one `--projects` folder, deleted at the end. Run the runner under
`perl -e 'alarm 600; exec @ARGV' …` so a stuck run ends.

Write `docs/reviews/new-user-15.md` (pictures in `docs/reviews/new-user-15/`). Lead with one line: "Would he
turn tonight's ideas into a song with this?". Then "The five things that slow him down most", most costly
first (each with what to change). Then a table of every timed click. Keep it under 130 lines. Tell the parent
with `--tell` when done (one message: verdict and top three).

## What changed since round 14

- A part's own tab has an instrument picker for each guitar, keys and lead part (guitar, nylon/acoustic,
  electric piano, organ, synth lead, trumpet, flugelhorn, tenor and alto sax, ...). Undo works on it.
- Bass chips in a part's tab show short names (full text on hover).
- The default layout gives Jam and Song more height (Mixer and Agents are shorter).
- Idea letters are never reused after Discard; Discard says "Undo brings it back".
- After a solo is cleared the line names what is still muted.
- Top Undo after "Undo song changes" brings the agent's draft back as a draft (with its Keep/Undo bar).
- "Tempo wrong?" says one short line and the card's chords match it; a fast single-note line read at twice
  the speed says which slower tempo to click.
- A new example song: "Tres Vozes (horns trade solos)", a jazz bossa where trumpet, guitar and tenor sax
  take turns. It is in the start page's examples (copy it with `python3 tools/demo_projects.py <folder>`).

## What to do (about 35 minutes)

1. **Check round 14's top five** (arpeggio tempo, cramped Jam, Discard letters, crash/fill on the grid,
   messages that don't match), and say for each: FIXED, PARTLY or NOT FIXED.
2. **Instruments**: open the horn demo, open a part's tab, change an instrument (e.g. the lead to alto sax),
   undo it. In your own project, after the agent writes a part, change its instrument. Is it findable? Does
   he understand that a lane holds one instrument per part?
3. **One evening, start to song** (the main thing): fresh `--projects` folder, three ideas, a lead on top of
   one, drummers and bass by chips, discard one and keep another (check the letters), order on the Song
   timeline, ask the agent for an intro with a horn line, change that line's instrument, mute and solo,
   export. Note every moment he would wait, guess or give up.
4. **Speed**: time Listen, K, a drummer chip, a part click right after opening, Undo, Export.
