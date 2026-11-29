# The Drums panel

`app/src/ui/drums.rs`, the "Drums" tab next to Jam, Song and Loop. It works on the idea or song section
that is looping (`View.section`). When nothing is looping it says: keep a phrase in Jam, or click a section
in Song.

## What it does

- **Header.** "Drums of idea A" and the groove in plain words: "A rock groove a real drummer played at 100
  bpm, playing here at 104." Once the person has edited it: "Your own version of a latin, brazilian bossa
  groove ... Hits you add are played the way that drummer would."
- **Grid.** One row per drum (Crash, Ride, Hi-hat, Toms, Snare, Kick), one column per step (a 16th, or a
  triplet 8th when the groove swings: `band::pattern::best_grid` on the hits), bar numbers and beats
  marked, white playhead while the loop plays. Loud = big and bright, normal = middle dot, soft (ghost) =
  small dim diamond, open hi-hat = a ring, pedal hi-hat is in the Hi-hat row. The grid shows the pattern
  as it is played (after one-click changes, fills and "How hard").
  - Click a step: empty -> hit -> loud -> soft -> off. Right-click: off. The small "x" at the end of a row
    label is "Clear this drum" (hover says so).
  - A change shows at once and is sent 0.45 s after the last click, so a run of clicks is one change.
- **Tap a beat** switch: shows the keys F kick, J snare, H hi-hat. While the loop plays each tap lands on
  the nearest step (0.02 s taken off for reaction), shows at once and is heard from the next time round.
  Taps only add hits (a tap on an existing hit leaves it alone). K and Space are untouched.
- **Start from a real groove.** A search field ("describe the beat: rock driving, half time, shuffle, ...")
  that runs `find_grooves` off the window's thread and shows chips "brazilian bossa 127 bpm"; hover shows
  why it was found; clicking sets it (`set_drums {groove, words, edits: []}`).
- **One-click changes**: Half time, Double time, Ride instead of hi-hat, Simpler, Busier, Swing, Softer
  (each adds to `edits`, with a hint), Fill: at the end / every 4 bars / none, Crash at the start.
- **Feel sliders** (from `band::feel::Controls`): "How hard" (intensity), "Loose - Tight" (tightness),
  "Pushing - Laid back" (feel). Sent when the slider is let go.
- **Undo**: the window's single Undo (status bar, Cmd+Z). Every drum change is sent with
  `St::call_undo("set_drums", ..)` and a plain sentence ("Idea A: drummer is now simpler", "Idea A: 1 kick
  hit put in"), so Undo takes back the last one. The panel's own Undo button was dropped at the lead's
  request.

## How hand edits are stored, and their feel

A click or tap turns the section's drums into the person's own version: the pattern as played (before
fills and the intensity gain) with the changes in it, written by `band::tab::to_tab(p, true)` with feel
lines for every hit, sent as `set_drums {tab, edits: []}` (the edits are already in the pattern). Built in a
spawned thread (`band::hand::apply`), never in the draw call.

`song::perform` plays a tab with feel lines exactly as written and only humanizes a tab that is all on the
grid. So the feel of hand-added hits has to be in the feel lines; `band::hand::apply` (new, additive, in
`crates/band/src/hand.rs`, with unit tests) does this:

- the recorded drummer's hits keep their exact time and loudness (re-levelling a hit keeps its time);
- a new hit gets the time offset and loudness the feel model (`band::feel::humanize`, song style) gives it
  in the context of the pattern, then corrected toward this drummer: shifted by the drummer's mean offset
  for that drum (at most 0.3 of a step) and scaled by the drummer's loudness for that drum and level
  versus the model's.

The test checks that an added kick lands near but not exactly on its step and that recorded hits keep
their off-grid times.

**Listen for:** hand-added hits sitting slightly differently from the drummer's own (most of all on a
groove with a strong push or drag); taps that are all the same "normal" loudness (they are, apart from the
model's variation); and the Loose - Tight / Pushing - Laid back sliders on the person's own version: there
they re-play every hit from the grid with the model (`band::hand::replay`), so the recorded drummer's own
timing is replaced by the model's. On a recorded groove the sliders work through `song::perform` as before.

## What I checked

`cargo test -p app --test drums` (2 tests, passed 4 runs in a row) and `cargo test -p app` (all pass):
a phrase is kept, the panel shows that idea's groove in plain words; clicking an empty kick step shows a
hit at once, is in `song.json` and in `get_song_events` at that time, with human timing; a second click
makes it loud; Simpler changes the pattern (fewer hits); Undo takes it back; searching "bossa" and clicking
the first chip sets that groove; with Tap a beat on and the loop playing, F and J add kick and snare hits on
the steps under the playhead, in `song.json`; Undo takes the taps back. Nothing looping: the plain
sentence shows. Screenshots `target/shots/20-drums-{idea,clicked,search,tapping,tapped,empty}.png`, looked
at, fine at 1280 x 800.

## Not done / not checked

- Not tested: the fill choices, Crash at the start, the three sliders, H (hi-hat taps), right-click,
  "Clear this drum". They go through the same `set_drums` path, but nobody has clicked them in a test.
- Nothing was heard. The 0.02 s tap correction is a guess; the real output latency is not measured, so
  taps may land one step late on a slow sound card.
- Undo is one step (the window's design). Clicks not yet sent (within 0.45 s) are not covered by Undo.
- The top dock is about 200 px tall, so the right column (search, changes, sliders) scrolls; the sliders
  are below the fold until scrolled. Dragging the dock divider down gives the panel more room.
- The step size is picked from the hits (16ths or triplets); there is no switch for the person to change
  it, and hits between steps (flams, very swung notes) show on their nearest step.
- Once edited, the section's drummer is "your own version": choosing a new groove from the search
  replaces it (Undo brings it back).

## After the second new-user review (03:30)

- A legend under the grid says what the marks mean (size and brightness, diamond, ring, bar, the x after a name).
- Kick, snare and tom hits are drawn lighter and larger, so a kick reads as well as a hi-hat; soft hits keep a
  minimum size.
- Find puts grooves whose style names a typed word first, marks the first as the best match, and says that any
  groove plays at the part's tempo (the hover text gives the recorded tempo too).
- The right column is two narrow columns (grooves | changes and three one-line sliders "Gentle - Hit hard",
  "Loose - Tight", "Pushing - Laid back") and fits without scrolling at 1280 x 800.
- Tapping is a red "Tapping... click or press Enter when done" button with a count. It ends with Enter or Esc,
  when the loop stops, or when the Drums tab is not shown (`St::drums_after_frame`, called once per frame
  from `ui.rs`). A whole tap run is one change.
- The header is always "Drummer: <what>, playing at N bpm." The panel no longer has an Undo of its own. Every
  set_drums (clicks, taps, buttons, sliders, picked grooves) goes through `St::call_undo` with a plain
  sentence, so the window's Undo takes it back. After an Undo the header and grid come from the restored
  song.
- Checked: `cargo test -p app --no-fail-fast` all pass. The drums test now also checks Enter ending tapping,
  the header after Undo, and leaving the tab ending tapping. I looked at `target/shots/20-drums-search.png`.
- Not done: re-ranking only uses style words. The search's own order decides otherwise (sj is not mine).
