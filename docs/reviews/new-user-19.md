# New user, round 19: keep rules, tempo, chords per bar, blocks Off

**Would he turn tonight's ideas into a song with this?** Yes. Round 18's worst problem is gone. A strum at
100 over the drummer at 117 came back as 4 clean bars at 100, and the message said "kept at your tempo and
the drummer follows it" (c1-slow). A fresh project reached an exported song with two ideas, a lead and a
reordered timeline in about fifteen clicks. Reopening lands on Jam, and Loop on a card starts the music.
"Without" now says Off on every card and writes a sentence. The costliest problem left is a single-note
line kept as its own idea. It still comes back as a wall of "5" chords one bar too long, and the message
says the opposite.

SAW = seen on screen; GUESS = my reading. Pictures: `docs/reviews/new-user-19/`. Frozen runner, no sound.

## The five things that slow him down most

1. **A melody kept as its own idea is still garbled.** (SAW, b6-undo-k.)
   - With idea A looping, I played a 4-bar single-note line at 117 and pressed K. It went on top as a lead,
     as promised. Then I did what the message offered ("Meant a new idea? Undo, then K"). Undo (64 ms) said
     "K now keeps it as a new idea". K gave "New idea C: kept 5 bars at 117 bpm ... It is a single-note line,
     so the band follows its root notes."
   - The card's chords were `E5 | A5 B5 C5 E5 | D5 . C5 E5 | D5 . C5 E5 | D5 . C5 D5`: one chord per note,
     not root notes, and 5 bars for a 4-bar phrase.
   - Over a playing loop, a 4-bar line became "a lead: 2 bars. Your second try of 2 was the cleanest ...
     It repeats under the idea's 4 bars" (f1). He played it once. The card then says "lead 4 bars".
     GUESS: the stand-in's line repeats a 2-bar figure, so this may be fair. But "try 2 of 2" for one
     pass will read as a mistake.
   - *Change:* for a single-note idea, write one chord per bar (the bar's root or a guessed triad), keep the
     length he played, and match the message to what was written.
2. **Keep is slow when the loop is stopped.** (SAW, timings below.)
   - Lead on top with the loop stopped took 2334 ms. A new idea with the loop stopped took 1798 ms (shown
     after 708). Over a playing loop the same keeps took 650-740 ms.
   - He presses K and looks at a status line that doesn't change for two seconds.
   - *Change:* show "Keeping..." at once on the K button. Find what the stopped path does that the playing
     path doesn't (GUESS: it renders the mix from cold).
3. **The Keep tag and its "or:" button are hard to read.** (SAW, b4-lead, b5-hover.)
   - The rule sits in small grey text next to Keep: "chords: a new idea · a melody: on top of idea A".
   - The button beside it reads "or: always on top". Its hint says "Adds the phrase to this idea instead, at
     the idea's tempo, whatever it is. Shift+K".
   - "Always" sounds like a setting he switches on for good, not a one-off for this phrase. The brief's
     "or: as a new idea" / "or: on top of X" wording does not appear.
   - There is no one-click "as a new idea" choice. The only route is Undo then K, which the status line
     explains well.
   - *Change:* show two plain buttons after each Keep, "Make it a new idea" and "Put it on top of A", and
     drop "always".
4. **"Tempo wrong?" offers guesses that are never the obvious one.** (SAW, b5-new-idea, c1-slow.)
   - Idea B, kept at 95 bpm, offers "maybe 126 bpm / 190 bpm". The 100-bpm idea offers "133 / 126". Neither
     offers the drummer's 117 or half/double of what was kept.
   - Idea A in "Keep rules" had a "Tempo wrong?" button until a lead was kept on top, then it was gone
     (b2-idea-a vs b4-lead).
   - *Change:* offer the drummer's tempo and the half or double of the kept tempo first. Keep the button on
     every idea that was played.
5. **Small things between ideas and the song.** (SAW unless marked.)
   - Undo keeps the loop, but the playhead jumps back to the loop's first bar. Idea A was at 15.1 s, and
     after Undo it was at 9.1 s, the start of the loop.
   - The Undo message is a riddle: `Undone: Idea A: the bass now plays "Half-time".` He will read it as
     "it is half-time now". Say "The bass is back to Steady eighths."
   - Part messages still open with `"band":`. "The keys now plays written notes" has a grammar slip.
   - Export (256 ms) now explains itself: "(0:24) ... The last 7 seconds are the final notes ringing out."
     That is clear. But 7 seconds is a lot on a 17-second song. GUESS: he would trim it if he could.
   - The Song tab still has no visible way to repeat a part (right-click only, untestable here). Dragging a
     part's name worked at once: "Moved Idea B before Idea A."
   - The mixer still shows "-8.0", "+2.0" beside every slider.

## Round 18's top items

| Round 18 item | Now | What I saw |
|---|---|---|
| 1. Drummer fixed at 117, slower phrase squeezed | FIXED | Strum at 100 over 117: "kept 4 bars at 100 bpm ... kept at your tempo and the drummer follows it", chords `Em \| Am \| D \| G` (c1-slow). Tempo guesses still odd (item 4). |
| 2. Melody with loop stopped comes back wrong | PARTLY | It now goes on top of the selected idea as a lead (b4-lead). As a new idea it is still one "5" chord per note, 5 bars (b6-undo-k). |
| 3. Typed chord label spills, Undo moves loop | FIXED | Am in bar 1 of Rise's "band" keys: chords became `Am \| Em \| C \| D \| Em \| Em \| C \| D`. Bar 5 kept Em. The message says the keys now play written notes. Undo (417 ms) left "Looping band" at 0:48 (d2-am, d2-undo). Still the `"band":` prefix. |
| 4. Without shows "On", no status | FIXED | Every card says "Off" and dims. The status says: "Every block is off: this is the band without them. "With blocks" puts them back." With blocks: "Every block is working again." (e1-without) |
| 5. Small guesses (reopen, card Loop, export, demo agents, ms) | PARTLY | Reopens on Jam (f2-reopen). Card Loop starts playing (4 ms). Export explains the ring-out. The demo Agents list is empty. Mixer numbers remain. Undo playhead: item 5. |

## Keep rules (fresh project "Keep rules", then "Slow one")

- Loop stopped, idea A selected, line, K: "Your melody went on top of idea A as a lead: 4 bars. Meant a new
  idea? Undo, then K." Right, and the card shows "On top lead 4 bars Take off" (b4-lead).
- Loop stopped, new strum at 95, K: "New idea B: kept 4 bars at 95 bpm ... Meant it on top of the looping
  idea? Undo, then K." It is right. But "the looping idea" was stopped, so it should say "idea A".

## Chords per bar (Rise, "band", 8 bars)

- The part panel reads well: Length, Tempo, the chord field, one button per instrument, and "Add a chord ...
  goes in at bar 1". Typing Am + Enter changed only bar 1. The bar labels in the roll read `1 Am 2 Em ... 5 Em`.
- "Loop" in the part panel lit up but did not start the music, unlike Loop on an idea card. These are two
  buttons with one word and two behaviours.

## Blocks

- Clear now: both answer in under 20 ms, every card says Off, and the status line says what happened.

## One short evening ("Evening", fresh)

- Strum at 110 then K gave idea A. A melody over the loop went on top as a lead, and a riff became idea B
  (`E | A5 | B5 | E`). Drummer and bass chips answer in 100-300 ms with plain status lines.
- Song: drag B before A, Export. About fifteen clicks, and the song is 0:17. GUESS: he would want to
  repeat parts next, and the Song tab does not show how.
- On reopen: Jam tab, "Play something and press K to keep it. Your agent can do anything here too: just
  ask it." (f2-reopen). The first Undo asks before reaching past the open.

## Every timed click

| Where | Click | Took | Result |
|---|---|---|---|
| Keep rules | 1. Listen | 3 ms | Listening |
| Keep rules | 2. Play with a drummer | 7 ms | Drummer at 117 |
| Keep rules | 3. Keep it | 705 ms | Idea A, 4 bars, `Em \| Am \| D \| G` |
| Keep rules, stopped | K, single-note line | **2334 ms** | Lead on top of idea A |
| Keep rules, stopped | K, strum at 95 | **1798 ms** (shown 708) | New idea B at 95 |
| Keep rules, looping | K, line | 680 ms | Lead on top of A |
| Keep rules, looping | Undo the lead | 64 ms | "K now keeps it as a new idea." |
| Keep rules, looping | K again | **1283 ms** | Idea C, 5 bars of "5" chords |
| Slow one | 3. Keep it (strum at 100, drummer 117) | **1549 ms** | 4 bars at 100, drummer follows |
| Rise, band | Undo typed Am | 417 ms (shown 128) | Notes back, loop kept |
| Rise, Blocks | Without | 17 ms | Off on every card, status line |
| Rise, Blocks | With blocks | 9 ms | "Every block is working again." |
| Evening, looping | K, melody | 741 ms | Lead on top, "2 bars ... try 2 of 2" |
| Evening, looping | K, riff | 651 ms | Idea B, 4 bars at 110 |
| Evening, reopened | Loop on idea B card | 4 ms | Starts playing |
| Evening | Drummer chip "funk, ghost notes" | 287 ms | Status names it |
| Evening | Bass "Half-time" | 96 ms | Status names it |
| Evening, looping | Undo | 78 ms | Loop kept, playhead back to the loop's start |
| Evening, reopened | First Undo | 11 ms | Asks first |
| Evening, Song | Drag Idea B before A | instant | "Moved Idea B before Idea A." |
| Evening, Song | Export | 256 ms | "Evening.wav" (0:24), ring-out explained |

## Not tested

- Sound, real guitar input, right-click menus, Cmd+Z, agent-made sounds. Create and open-Rise times were lost.
  Nothing got worse than round 18.
