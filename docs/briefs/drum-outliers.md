# Brief: recorded drums that stay human but never stick out

You work in `/Users/lev/code/superjam` (Rust workspace). Read `AGENTS.md` first. No sound may be played,
no commits. You may edit `crates/song/src/perform.rs`, `crates/band/src/{feel,edit,pattern}.rs`, and add
tests and examples in those two crates. Do NOT edit `crates/song/src/render.rs` (another worker owns it) or
anything under `app/`. If `cargo build` fails in a file you do not own, wait a minute and retry.

## What the owner heard

On the demo song "Last Tram to Lapa" (bossa, A minor, 132 bpm; project copy at
`~/Library/Application Support/superjam/songs/bossa/session-v2`, read-only: copy it before writing) the
owner said the drums "sound human" but "too human, where some notes are played out of place entirely, like
way too loudly or too off beat."

The drum part is a real drummer's recording from the Groove MIDI Dataset (drummer5/session1/1 and
session1/2, latin/brazilian-bossa, 127 bpm, Roland TD-11 electronic kit), played through the Naked Drums
sample kit. `song::perform::section_drums` cuts the recording into bars, re-tiles them per section
(`start_bar`), shifts each bar's mean timing to the drummer's overall lean, takes fill bars from elsewhere
in the take at section ends (intensity ≥ 0.45), adds a crash after another section when `crash` is set, and
then applies edits ("busier", "simpler", "softer", "half time", ...).

Measured on the 1,769 drum hits of the song: 41 hits at velocity ≥ 100 while the lanes sit at medians of
24 to 46; 17 of them in section-end fill bars, 3 at section-start crashes, 21 inside ordinary bars (full
snare hits on key 38 in a rim-click groove, loud hi-hat pedal 44, ride bell 53). Kick and hi-hat sit about
17 ms (median) off the sixteenth grid, rim clicks about 9 ms.

## What to do

1. Find out which steps make the outliers: compare the performed hits of each section with the same bars
   in the raw recording (velocity and timing per hit). Write down what you find.
2. Fix them at the source, keeping the drummer's feel:
   - softer intensity must scale accents too, not only the quiet notes;
   - a hit far louder than its neighbours on the same drum in the same bar (and not a deliberate accent
     the style relies on, such as a backbeat or a fill's last hit) is brought back near them;
   - a hit far off the grid compared with that drummer's own spread is pulled toward it, not removed;
   - "half time" must keep each hit's timing offset in milliseconds, not double it;
   - fills come from the drummer's own phrase-end bars of the same groove, scaled to the section's
     intensity; nothing generated lands louder than the groove around it;
   - crashes only where the part asks for one; consider whether a soft style (bossa, jazz, latin,
     intensity under 0.5) should default to no crash, and say what you chose and why.
3. Measure before and after on the bossa song and on one rock demo
   (`~/Library/Application Support/superjam/songs/rise/session-v2`): outliers (velocity ≥ 2x its lane's
   median in that section, or more than 35 ms off the sixteenth grid when the drummer's median is under
   20 ms) must drop by at least 80%, while each lane's median timing spread stays within 20% of before
   (the human feel stays).
4. Render short before/after clips of the bossa verse and chorus to
   `~/Library/Application Support/superjam/testdata/drum-outliers/` (WAV, never played) with a README.
5. `cargo test -p band -p song` passes; add tests for the rules above.
6. Write `docs/drum-outliers.md`: causes found, rules, numbers before and after, what is left.
7. Tell the parent when done: `~/.claude/skills/opencode-subagents/oc.sh --tell "..."`.
