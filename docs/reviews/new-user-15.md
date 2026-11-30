# New-user review, round 15

Played as the guitarist from `docs/briefs/new-user-review.md`, with the frozen `drive-review` runner, stand-in
playing only and no sound. Pictures are in `docs/reviews/new-user-15/`. SAW means seen on screen or in the
runner's output. GUESS means my reading of how he would react.

## Would he turn tonight's ideas into a song with this?

**Yes, and faster than in round 14.** In one fresh project he kept three ideas (then two more), fixed the
arpeggio's tempo in one click, put a lead on top of idea A, and picked a drummer and a bass. He discarded one
idea, dragged the parts into order, and let the agent write a trumpet intro. Then he undid the agent's changes
and brought them back, muted and soloed, and saved a WAV. The Jam panel now has room, and letters are never
reused. What still costs him: the instrument picker (some instruments can't be reached, and nothing on the
timeline shows which instrument a lane plays), Undo after reopening, the slow horn demo, and the crash and
fill that still aren't drawn.

## Round 14's top five

| Round 14 item | Now | What I saw |
|---|---|---|
| 1. Arpeggio read at double tempo | **PARTLY** | 76 still reads as "8 bars at 152". The K message does not name a slower tempo. But "Tempo wrong?" sits on the card, lists "Half as fast: 76 bpm" first, and one click (2.2 s) gives "Idea B: read again at 76 bpm, 4 bars in G major", with matching card chords (13, 14). |
| 2. Cramped Jam | **FIXED** | Three cards fit with room to spare (12-three-ideas.png). |
| 3. Discard reused letters | **FIXED** | "Discarded idea C. Undo brings it back." The next ideas were D, E, F (16-discard-C.png). |
| 4. Crash/fill not drawn; Drums button jumps | **NOT FIXED** | "Idea A: crash at the start." and "fill every 4 bars" are lit, but the Crash row is empty and no fill is drawn (30-crash-fill.png). The part tab's Drums button still opens the shared Drums tab. Its title does say "Drums of idea A". |
| 5. Messages that don't match | **PARTLY** | The solo message is fixed: "The solo is off. Everything can be heard except what is muted: bass." Top Undo after "Undo song changes" in the same sitting is fixed: "your agent's changes are back" with the SONG DRAFT bar (23). But after reopening, the same Undo brings the intro back with no draft bar, as if kept (22). K messages still run past the status line. |

## The five things that slow him down most

1. **The instrument picker hides instruments and offers wrong ones.** The Lead menu shows 11 items: Bass,
   Synth bass, Electric piano, Organ, Guitar, Synth lead, Acoustic guitar, Nylon guitar, Voice, Trumpet,
   Tenor sax (05-lead-menu.png). Alto sax and flugelhorn, both named in the brief, are below the end of the
   list. A swipe scrolled the panel behind instead (GUESS: a real trackpad might scroll the list; not
   verified). In his own project, choosing "Tenor sax", the last visible row, changed nothing: no message and
   still "Trumpet" (25-intro-tenor.png). "Organ" and "Synth lead" worked (196 ms and 1.3 s). Bass and Synth
   bass are offered for a *lead*. *Fix:* size the list to fit, or open it upward. Make the last row
   clickable. For the lead, offer only lead voices (horns first in a jazz song).
2. **A lane's name doesn't say what it plays.** In the horn demo, the "keys" lane plays tenor sax and the
   "lead" lane plays trumpet. The lanes say "keys" and "lead" (08-song-after-change.png). The block card says
   "the tenor sax (and the electric piano on the same lane)". After he switched the lead to synth lead, the
   "Horn Room" card still said "Puts the trumpet in a warm club room". The demo's part names are code ids:
   "solo_tp", "tr8_gt", "tr4_sx", "headout". The Agents panel says `wrote a part for "tr4_gt"`. GUESS: he
   reads "one instrument per lane" as false here, because one lane plays different instruments in different
   parts. *Fix:* write the instrument under each part on the timeline ("trumpet") and in the Mixer row, and
   give demo parts readable names ("Trumpet solo").
3. **Undo reaches back before he opened the project.** In a freshly opened demo, with no change of his own,
   Undo said "Undone: the last change to the song (from before you opened it)." That undid part of the demo.
   In his own project, Undo after reopening brought back the intro he had rejected, already kept (no SONG
   DRAFT bar; 22-top-undo-after-reject.png). GUESS: he would not know what changed. *Fix:* on a fresh open,
   ask before undoing older history. Keep an undone agent draft a draft across reopening.
4. **The horn demo takes 9 to 15 seconds to open.** I saw 15.5, 9.1, 11.1 and 14.1 s from the start-page
   card. The window reacts at once, but the song isn't usable until then. GUESS: he clicks again or thinks it
   hung. *Fix:* show the song as soon as it loads and build the sounds behind it, with a line like "Getting
   the horns ready...".
5. **Small mismatches still cost a guess.**
   - A single-note line played over idea A's loop goes onto the *guitar* lane ("Added on top of idea A: 4
     bars of guitar.") unless he finds "Keep as: Lead".
   - In the part tab, the bass chips show full names ("Steady eighths on the root"), not the short ones the
     change list promises.
   - Clicking a part's name on the Song tab loops it ("Looping "intro". Click its name again...") but does
     not open its tab. "Right-click it for more" is the only hint.
   - The Mixer's Keys slider read -21.4 in his project although nobody touched it (unexplained).
   - Still left over: "rock, sparse 4", "Looping Idea A" (capital I), "Ask your agent for a sound, or add a
     block yourself." after reopening, and get_song naming the song 'Jam'.

   *Fix:* send a single-note line kept on top of a strummed idea to the lead lane. Use the short chip names.
   Open the part's tab on a double click, and say so in the hint.

## Instruments, as asked

SAW in the horn demo: the part tab has "Guitar part", "Keys part" and "Lead part" menus.
- Lead changed to synth lead (1.3 s): `"head": the lead part now plays on synth lead.`
- Undo (1.0 s): `Undone: "head": the lead part now plays on synth lead.` This reads like it was redone. It
  should say "Back to trumpet."

In his own project, the agent's trumpet intro showed the draft bar. It said "new part "intro": 4 bars at 100
bpm with lead", with no mention of trumpet (20-agent-intro.png). Findable: yes, once he is in the part tab.
Understood: GUESS no (see 2).

## Every timed click

| Click | Time | Notes |
|---|---|---|
| Open the horn demo (start page) | 9.1 to 15.5 s | 4 runs. The window reacts in about 230 ms. |
| New project, Create | 52 ms | |
| Listen | 6 ms | |
| K, "Keep as new idea" | 1.8 s | |
| Tempo wrong?, 76 bpm | 2.2 s | |
| Loop on card A | 9 ms | |
| Keep on top of idea A | 0.9 s | Landed on the guitar lane. |
| Drummer chip "rock, busy" | 0.6 s | |
| Bass chip "Steady eighths" | 74 ms | |
| Discard idea C | 0.2 s | |
| Drag idea F before A | instant | "Moved Idea F before Idea A." |
| Part name click right after opening | 6 ms | Loops the part; does not open its tab. |
| Instrument: Synth lead (demo) | 1.3 s | |
| Instrument: Organ (own) | 0.2 s | |
| Instrument: Tenor sax (own) | 23 ms | Did nothing. |
| Undo | 0.09 to 1.0 s | 87, 267, 297, 396 and 984 ms. |
| Undo song changes | 85 to 336 ms | |
| Keep song changes | 8 ms | |
| Mute bass / Solo lead / Solo off | 8 / 15 / 4 ms | |
| Crash at the start / Fill every 4 bars | 0.4 / 0.7 s | Neither is drawn on the grid. |
| Export, then Save everything | 10 ms + 0.7 s | Asked about the muted bass. "Saved as "Sunday night.wav" (1:08)". |

## Not tested

- Sound: no listening, by rule.
- Whether a real trackpad scrolls the instrument list.
- Why the Keys slider sat at -21.4.
- A real microphone; the stand-in player only.
