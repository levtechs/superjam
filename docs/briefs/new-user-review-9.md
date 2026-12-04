# Simulated first-time user, round 9 (last check before the owner wakes)

Read `docs/briefs/new-user-review-8.md` first: the person you play, the runner (`drive-review`, `sj-review`
in `~/Library/Application Support/superjam/bin/`, both refreshed at 06:08), the rules (edit only
`docs/reviews/`, no sound, no commits, small scratch use) and the report format are the same.

Write `docs/reviews/new-user-9.md` (pictures in `docs/reviews/new-user-9/`) by 07:00 at the latest, and
tell the parent with `--tell` half-way and when done. Lead with "Ready at 8:30?" in one line.

## Part 1: check these fixes (say FIXED / PARTLY / NOT FIXED with what you saw)

Rows C1 to C4 and D1 in `docs/reviews/fix-list.md`, section "Round 8":

1. Undo right after keeping: a first idea, a lead kept on top of an idea, a second idea. Each Undo must
   take back exactly that keep, say what it took back, and pressing K again must keep the phrase again.
2. "Play a part myself" on the Rise demo: silence, Listen, play, K, "Use my take instead of the built-in
   one". Then run the runner again on the same `--projects` folder (that is a restart), open "Play a part
   myself" again: it must offer "Use the built-in guitar again" and that must work.
3. Effect cards: the small knobs must read as a percent, not dB/Hz/x; hovering is not possible in the
   runner, so judge the card as it looks. Open the Add block menu and read the hints.
4. Drop a sound file that is not a WAV on the window (`drop PATH`): make an m4a with
   `afconvert -f m4af -d aac IN.wav OUT.m4a` from any WAV of the simulated guitarist or a take in
   `/Users/lev/Library/Application Support/superjam/recordings/lupe-takes/*.media/` (read only), and drop a text file too.
5. A 4-bar and an 8-bar phrase played over a looping idea: how many bars does the message say?

## Part 2: one short evening, start to finish, with fresh eyes

New `--projects` folder. First screen, practice drummer, an idea, a second part on top, drums, one
agent sound through `agent create_block` (recipe or own code), an agent song draft (`agent set_section`
etc. or `agent set_song`), Song tab, order, export, reopen. Use `wait` between steps (it is real time now).
Report only what would still stop or mislead a guitarist with no production experience; do not repeat
items the fix list already marks "left" unless they got worse.

End with "The three things I would still fix first".
