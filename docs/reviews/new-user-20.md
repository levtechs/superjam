# New user, round 20: keeping melodies, Undo wording, tempo chips

**Would he turn tonight's ideas into a song with this?** Yes. From a fresh project, he got two ideas, a lead on
top, drummer and bass changes, a reordered song and an exported file in about fifteen clicks. Every one answered
in about a second or less. Undo now names what it took back and leaves the playhead alone, so he can trust it.
The one-click "or: as a new idea" is there. The thing that will still make him frown is the melody kept as a new
idea: it comes back one bar longer than he played, every time it is kept over a playing loop.

SAW = seen on screen; GUESS = my reading. Pictures: `docs/reviews/new-user-20/`. Frozen runner, no sound.

## The five things that slow him down most

1. **A 4-bar melody kept as a new idea is still 5 bars.** (SAW, b1-new-idea, e5-undo-k.)
   - I did this in two projects (110 and 100 bpm), with idea A looping, and got the same result each time.
     Both the new "or: as a new idea" button and Undo then K gave "New idea B/C: kept **5 bars** ... It is a
     single-note line, so the band follows its root notes".
   - The chords are now one per bar, which is better: `E5 | A5 | D5 | D5 | D5`. But the last two bars are the
     same chord, which looks like padding.
   - With the loop stopped and no idea selected, the same kind of line came back right: 4 bars, `A5 | % | E5 | A5`
     (b2-stopped-new). So only the "over a loop" path is wrong.
   - *Change:* when the phrase is kept over a loop, cut it to the bars he played (4, not the playing window's
     4 + 1). If a bar is only a held note, it belongs to the bar before.
2. **The keep messages still send him round the long way, and they don't fit what he just did.** (SAW.)
   - After a lead goes on top: "Meant a new idea? Undo, then K." The new "or: as a new idea" button sits right
     next to Keep, but the message doesn't mention it.
   - After he presses "or: as a new idea" (or Undo then K) on purpose, the message ends "Meant it on top of the
     looping idea? Undo, then K." It offers to undo the very choice he just made.
   - With the loop stopped it still says "the looping idea" (idea D, e5 run).
   - *Change:* after an automatic choice, name the button: "Meant a new idea? Press 'or: as a new idea'." After
     an explicit choice, drop the "Meant..." sentence. Say "idea A", never "the looping idea".
3. **Card Loop right after opening does not start the music.** (SAW, two runs out of five.)
   - The first click after a fresh open was Loop on idea A's card. The button turned to "Looping", the top bar
     read "Looping idea A", and the status line said "Looping idea A. Click its name again to play on through".
     The transport stayed stopped at 0:00 for 3+ seconds. "Open" then said "looping" while it was still stopped.
   - Later in the same runs, and in every other run, card Loop started at once (4-18 ms).
   - GUESS: it's the first play after opening, while sounds are being prepared.
   - The hint "Click its name again" belongs to the Song timeline. On a card there is no name to click.
   - *Change:* start playing on the first Loop after an open, as every later Loop does. On cards, say "Press
     Loop again to stop" or nothing.
4. **Tempo chips: half and double first, but no drummer's tempo, and the button still vanishes.** (SAW, a2-idea-a, e2-cards.)
   - Idea A was played at 110 over a drummer at 117. It offers "55 / 220 / 146". At 100 it offers "50 / 200 / 133".
     The drummer's 117, the obvious other reading, is never offered. The third chip is always 4/3 of his tempo.
   - Ideas made from a single-note line offer only half and double.
   - Once a lead goes on top of idea A, its "Tempo wrong?" row is gone (e2-cards vs a2-idea-a). This was
     round 19's item 4 too.
   - *Change:* make the third chip the drummer's tempo when it differs. Keep the row on every played idea.
5. **Small things that make him guess.** (SAW.)
   - The "or: chords on top of idea A too" button is drawn over the "Band plays" picker and hides its arrow (a2-idea-a, e2-cards).
   - "Getting the sounds ready. It plays as soon as they are." stays on the status line for 9+ seconds while
     the song is already playing (two runs, Space on the song).
   - Double-clicking a chord in the Chords field doesn't select it. Typing C turned `D` into `CD`. A red
     '"CD" is not a chord' appears, but the field's hint covers half of it (c2-typed).
   - The second Undo after "Undo now would take back the last change from before you opened this project"
     removed a whole idea, and only said "Undone: the last change to the song (from before you opened it)." It
     should name it: "Took back idea C."
   - Moving a part and undoing it reads "Undone: Moved Idea B before Idea A." Say "Idea B is back after Idea A."
   - After a keep, the card list sometimes stays scrolled so that the top cards' headings are cut by the tape (e5-undo-k).
   - Export: "(0:26) ... The last 7 seconds are the final notes ringing out." That is still long on a short song.

## Round 19's top items

| Round 19 item | Now | What I saw |
|---|---|---|
| 1. Melody as a new idea garbled | PARTLY | One chord per bar, and the message matches. Still 5 bars over a loop (item 1). Right when stopped. |
| 2. Keep slow with the loop stopped | PARTLY | New idea at 90 with the loop stopped: 1011 ms (shown 519), was 1798. But over a loop it got slower: lead 1123 ms, new-idea button 1825 ms (r19: 680). |
| 3. Keep tag and "or:" button hard to read | FIXED (mostly) | "or: as a new idea" and "or: chords on top of idea A too" are both there in plain words. "always" is gone. One overlaps the picker, and the messages don't mention it (items 2, 5). |
| 4. Tempo chips never the obvious one | PARTLY | Half and double come first. No drummer's tempo. The row still disappears under a lead. |
| 5. Undo playhead, Undo riddle, grammar | FIXED | Playhead kept in all four Undos I timed. "Undone: the bass change in idea A.", "the chord change in idea A.", "the length change of idea A." No grammar slips seen. Mixer numbers remain. |

## Melodies (task 2)

- Looping idea A, line, K: "Your melody went on top of idea A as a lead: 4 bars." Card: "On top lead 4 bars
  Take off". Right length, right place.
- Undo: "Undone: the lead you just kept. K now keeps it as a new idea." Clear. Then K or "or: as a new idea":
  a new idea, but 5 bars (item 1).
- Loop stopped, no idea selected, the Keep button reads "Keep as new idea (K)". New idea C, 4 bars, correct.

## Undo (task 3)

- Bass chip "Half-time" on idea A gave "Idea A: the bass now plays "Half-time"." (208 ms). Undo (104 ms) gave
  "Undone: the bass change in idea A." He would like "back to Root and fifth", but it reads right.
- Typed chords (G to C) gave "Idea A: chords changed. The bass follows them." Undo (76 ms) gave "Undone: the
  chord change in idea A." The playhead ran on from 7.9 s and wrapped normally (c3-undo-chords).
- Length 4 to 16 in the part panel (484 ms) gave "Idea A is now 16 bars long." Undo (64 ms) gave "Undone: the
  length change of idea A." The loop went back to 0-8.7 s (c5-undo-length).

## One short evening ("First jam", fresh)

- The start area's three steps worked in order. Strum at 100 over the drummer's 117 gave "kept at your tempo and the
  drummer follows it". A riff gave idea B (`E | C5 | D | %`, D major).
- A line over A went on top as a lead. Drummer and bass chips on B answered with plain sentences.
- The Song tab is clear (e3-song): chords over bars, takes drawn as waveforms, a lead row in pink. Dragging B
  before A worked first time. Export answered in 412 ms (e4-export).
- GUESS: next he wants to repeat the chorus. That is still right-click only, which I could not test.

## Every timed click

| Where | Click | Took | Result |
|---|---|---|---|
| First jam (110) | 1. Listen | 2 ms | Listening |
| First jam | 2. Play with a drummer | 7 ms | Drummer at 117 |
| First jam | 3. Keep it | 1230 ms | Idea A, 4 bars at 110, `Em \| Am \| D \| G` |
| looping A | Undo the lead | 61 ms | "K now keeps it as a new idea." |
| looping A | or: as a new idea | **1825 ms** (shown 1279) | Idea B, **5 bars** |
| reopened, stopped | Loop on card A | 132 / 77 ms | Says Looping, **stays stopped** |
| looping A | Bass "Half-time" | 208 ms | Named |
| looping A | Undo bass | 104 ms | "the bass change in idea A" |
| looping A | Undo typed chords | 76 ms | "the chord change in idea A" |
| part panel | Length 16 | 484 ms | "Idea A is now 16 bars long." |
| part panel | Undo length | 64 ms | "the length change of idea A" |
| Evening (100) | 1. Listen / 2. Drummer | 3 / 6 ms | Listening, drummer |
| Evening | 3. Keep it | 1023 ms | Idea A at 100, drummer follows |
| Evening, looping | K, riff | 590 ms | Idea B, 4 bars |
| Evening, stopped | Loop on card A | 17 ms | Plays |
| Evening, looping | K, line | 643 ms | Lead on top of A, 4 bars |
| Evening, looping | Loop on card B | 4 ms | Plays B |
| Evening | Drummer chip on B | 370 ms | Named |
| Evening | Bass "Steady eighths" on B | 116 ms | Named |
| Song | Drag B before A | instant | "Moved Idea B before Idea A." |
| Song | Undo the move | 167 ms | "Undone: Moved Idea B before Idea A." |
| Song | Export | 412 ms | "First jam.wav" (0:26) |
| Evening, looping | K, line | **1123 ms** | Lead on top of A |
| Evening, looping | Undo, then K | 55 ms, **1132 ms** | Idea C, **5 bars** |
| Evening, stopped | Keep as new idea, strum 90 | 1011 ms (shown 519) | Idea D, 4 bars at 90 |

## Not tested

- Sound, real guitar input, right-click (repeat a part), Cmd+Z, agent-made sounds, clicking a tempo chip.
  Nothing got worse than round 19, apart from slower keeps over a playing loop (1.1-1.8 s, was 0.7).
