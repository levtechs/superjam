# New-user review, round 14

Played as the guitarist from `docs/briefs/new-user-review.md`: knows theory, has no studio habits, and gives up
on anything that makes him wait or guess. Driven with the frozen `drive-review` runner, with stand-in playing
only and no sound. Pictures are in `docs/reviews/new-user-14/`.

## Would he turn tonight's ideas into a song with this?

**Yes.** In one sitting he recorded five ideas, put a lead and a voice on top of idea A, picked drummers and
bass, fixed a chord, dragged the parts into order, set a crash and a fill, let the agent add an intro and an
outro, muted his voice, and saved a WAV. Every round-13 item works now: mute and solo agree, export asks about
muted parts, Undo then K, a lead kept while stopped goes on top, the intro's lead stays inside the intro, and
Undo song changes can itself be undone. What still costs him is the tempo guess on arpeggios, a cramped Jam
panel in the default layout, and a few places where the screen says something that isn't true.

## The five things that slow him down most

1. **An arpeggio is still read at double tempo, and the fix is hard to reach.** Played at 76 it came out as
   "8 bars · 152 bpm" (and at 80 as 160), the same as round 13. The "Tempo wrong?" row with "76 bpm" sits under
   the Mixer, so he has to scroll the Jam panel to find it. After he clicks it, the status names different
   chords from the card: it says "Em | Am | Bm | Em", the card shows "E5 | A5 A5 E5 A5 | B5 | E5 B5", and it
   adds "Your chords and drummer stayed as you set them", although he never typed chords.
   *Fix:* when a single-note line reads as fast and the half-speed reading fits, offer the slower one first.
   Make the message quote the chords the card shows.
2. **The Jam panel is cramped in the default layout.** Mixer and Agents take about 40% of the height. Only two
   rows of cards fit, the third row is out of reach, and after each K the panel scrolls so the top card is cut
   off (03-three-ideas.png). The cards also use only two thirds of the width. Layout > Jam fixes all of this
   (32-layout-jam.png), but nobody tells him it exists. *Fix:* open new projects in the Jam layout, or start
   with the Mixer folded to its "Everything" row.
3. **Discard is risky, and discarded ideas come back twice.** One click with no question (237 ms). It says
   "Discarded idea A." without mentioning Undo, and after reopening Undo can't bring it back. The next idea
   reuses the letter. After discarding D and E and recording again, the Jam panel showed **two "Idea E" cards**
   and the window counted 7 ideas, while the song has 5. `ideas.json` lists d and e twice (13-after-flip.png).
   *Fix:* remove the entry from `ideas.json` on Discard, never reuse a letter, and add "Undo brings it back" to
   the message.
4. **The drum grid doesn't show the crash and fill he just switched on.** In the part's drums, "Crash at the
   start" and "Fill: at the end" turn filled orange and are saved (`crash: true, fill: end`), but the Crash row
   stays empty and bar 4 looks the same (22-crash-fill.png). He will think the button did nothing. The fill
   took 1.4 s and a drummer chip 1.2 s. The part tab's "Drums" button also jumps to the shared Drums tab
   instead of staying on the part. *Fix:* draw the crash and fill on the grid (even as faint added hits), and
   keep the drums editor inside the part tab.
5. **Some messages don't match what happened.**
   - After a solo is cleared it says "Everything can be heard again." while his voice is still muted.
   - In one of two tries, Undo after a drag said "Undone: Moved Idea C before Idea A." but the saved order
     stayed moved (`song-21.json` is c,a,b with parent 19). On reopen, C was still first. The second try
     undid correctly.
   - Top Undo after "Undo song changes" brings the agent's changes back as **already kept** (accepted
     rev = 28) with no Keep/Undo bar, so he never gets to choose again (26-top-undo.png).
   - K messages are too long for the status line and get cut off with "...".

   *Fix:* say "Everything except the voice"; save the order when undoing a drag; bring the draft bar back on
   that Undo; keep K messages to one sentence and put the rest on the card.

## Every timed click

| Click | Time | Round 13 |
|---|---|---|
| New project (start page) | 1 ms | 2991 ms |
| Create "Sunday night" | 38 ms | |
| Listen on | **1076 ms** | |
| K, first idea | about 600 ms (A: 592 ms) | 0.4-0.9 s |
| Undo a lead kept on top | 58 ms | |
| Card Loop | 10 ms | |
| Discard | 237 ms | |
| Drummer chip "rock, busy" | **1212 ms** | |
| Bass chip "Steady eighths" / "Half-time" | 254 / 128 ms | |
| Undo a drag | 96 ms | |
| Crash at the start | 513 ms | |
| Fill: at the end | **1375 ms** | |
| Undo song changes | 453 ms | 1152 / 666 ms |
| Export (opens the question) | 4 ms | |
| Save it as I hear it | **1090 ms** for a 1:01 song | 0.5 s (shorter song) |
| Panels / Layout menus | 3 / 4 ms | |

Not timed: the chord fix (Enter), "76 bpm" under Tempo wrong?, the drag itself. All three felt instant.

## Labels that read like a programmer wrote them

- Drummer chips: "rock, sparse 4", "rock, steady 4", "rock, steady 3" (left over from round 13).
- Top bar: "Looping Idea A" (capital I), while the status says "Looping idea A".
- Status on every open: "Ask your agent for a sound, or add a block yourself." followed by "Updating…".
- Start page: a "First jam" card in Recent that he never made (left over from round 13).
- After Tempo wrong?: "Timing tightened by 9 ms on average, 30 ms at most."
- Drums header: "Drummer: a real drummer's rock, indie groove (recorded at 104 bpm), playing at 100 bpm."
- Drums header in Layout Jam: "Drums of section intro". Everywhere else it is a "part".
- Agents panel: "sj mcp", "MCP server", in tiny grey text.
- K message: "(a single-note line, so the band follows its root notes)", and "If the tempo is wrong, it
  may be 107." (107 is neither 76 nor 152).
- Card footer: "timing tidied a little · key is a guess". Part tab: "On top, 1 voice".
- Song lane names are lower case ("drums", "bass", "voice"), while the Mixer says "Drums", "Bass", "Voice".
- Export question: "Your voice is silenced ... Should the file have **them** anyway?" (one part, plural).
- Keys "G major" for Em | Am | D | G and "D major" for E | C5 | D | %. A theory player will frown at both.

## Layout

- **First screen** (02-first-screen.png): Jam, Song and Drums are on the left, Blocks is a right column that
  is mostly empty text, and Mixer and Agents are below. The Mixer is squeezed: the drum rows are cut off and
  it lists Keys, Lead and Voice before any are used. "Keep as new idea (K)" is easy to see and well placed.
- Closing Blocks and Mixer with their X gives the song the full width (30-closed.png). Panels > Blocks and
  Panels > Mixer put both back where they were. Good.
- **Layout > Jam** (32-layout-jam.png) is the best screen in the app: big cards, the Mixer on the right with
  every row visible, Drums below. **Layout > Song** (33-layout-song.png) puts an empty Blocks panel under the
  song, filling half the screen. Put Drums or the part's tab there instead.
- The Mixer's "Everything" level read -12.5, though it was +0.0 at the start and he never touched it. Not
  traced.

## Round-13 checks

- Mute and solo on one row: **fixed.** M on the Mixer's Voice lights the song lane's M too (27-voice-muted.png).
- Export with a part muted: **fixed.** It asks "Save everything / Save it as I hear it / Cancel", and the result
  says "Left out because muted: voice." (28-export-ask.png).
- Undo then K: **fixed.** "Undone: the lead you just kept. ... K now keeps it the other way." and K made a new
  idea. The next phrase went the usual way, but only because "Keep as" had reset to Guitar. Not proven for a
  lead phrase. With nothing selected, Undo also said "K now keeps it the other way", yet K made a new idea.
- Lead kept while stopped with an idea selected: **fixed.** It goes on top (13-lead-stopped.png).
- Agent draft, Undo song changes, top Undo: Undo song changes is **faster and undoable**, but see item 5: the
  changes come back as kept.
- Intro's lead drawn inside the intro only: **fixed** (24-agent-draft.png).

## Anything that got worse than round 13

- **Duplicate idea cards after Discard** (item 3). New this round.
- **Top Undo after "Undo song changes" keeps the agent's changes** without asking (item 5). In round 13 this
  Undo didn't exist, so it is new behaviour rather than a regression, but it skips his decision.
- Export took 1090 ms against 0.5 s, but the song is longer (1:01 with 7 parts). Probably not a regression.
- Not verified: the failed drag Undo happened once in two tries, so it may be a timing race.
