# New-user review, round 13: one evening, three ideas into a song

**Would he turn tonight's ideas into a song with this? Yes, but he would finish the evening with a wrong export.**
Every round-12 top item is fixed: Undo then K now works both ways, a part click straight after opening takes 11 ms,
"Tempo wrong?" can be undone, a 4-bar riff over a loop stays 4 bars, and Export takes 0.5 s instead of 5 s. Three
ideas, dragging them into order, an agent's intro and ending, and Export all take minutes, not an hour. What hurts
now is the last mile. Mute and solo still contradict each other, and the Mixer rows jump under his mouse, so his
guitar ended up muted. The export left it out, and the only warning was the last sentence of the status line.

I played the guitarist from `docs/briefs/new-user-review.md`, following `-13.md`. I used the frozen `drive-review`
with one scratch `--projects` folder filled by `tools/demo_projects.py`, and deleted it at the end. Pictures are in
`docs/reviews/new-user-13/`. I heard nothing. Quotes are copied from the transcript. The runner reopens the window
on every script, so undo history and Listen start empty each time. I ran each undo test inside one script.

## The five things that slow him down most

1. **The export left out his guitar, and mute and solo still contradict each other.** In the Mixer, I clicked
   Keys M, then Keys S. Keys now shows **M and S both lit**. A new line says *"Only the keys can be heard. [Hear
   everything]"*. But keys is muted, and the song has no keys at all, so that means silence (`28-mute-solo.png`).
   That new line also pushes every Mixer row down by one row. The same S spot now sits on Guitar, so my next
   clicks muted the guitar. Mixer M and S clicks print **no status line** (Song-lane M/S clicks do). Export then
   said: *"The song is saved as "Tuesday night.wav" (0:44). "Show the file" opens its folder. Left out because
   muted: guitar, keys."* He would not read to the end. *Fix:* solo clears that row's mute, or the two buttons
   cannot be lit together. Show the "Only ... can be heard" line where it does not push the rows: in the panel
   header, or in place of the Everything row. If an export leaves out a part he played, ask before writing the file
   ("Your guitar is muted. Export without it? [Export all] [Leave it out]").
2. **K after an Undo stays switched for the next, different phrase, and K while stopped never goes "on top".**
   Undo then K now flips both ways for the same phrase (fixed). But after I kept a riff as new idea F, pressed Undo
   (*"K now keeps it the other way"*), switched "Keep as" to Voice and sang a new phrase while A looped, K made
   *"New idea F ... No chords yet"*. Without that earlier Undo, the same phrase went *"Added on top of idea A: 4
   bars of voice"*. The flip carried over to a phrase it was never meant for. Separately, with A selected ("Looping
   Idea A" in the top bar) but stopped, a lead kept as Lead became *"New idea D ... No chords yet, so only the
   drummer plays along"*. A lead or voice alone as an idea is almost never what he means. These messages are 3 to
   4 sentences long, so the advice part ends in "..." (`05-three-ideas.png`). *Fix:* the flip applies to the
   phrase just undone and expires on the next recording. Lead or voice kept while an idea is selected goes on top
   of it whether or not the transport runs. Say it in one sentence plus a button.
3. **He cannot take back his answer to the agent's draft.** The draft banner is clear: *"SONG DRAFT Your agent: 3
   changes to the song"* with Hear the song, Keep song changes, Undo song changes (`25-agent-draft.png`). But "Undo
   song changes" took **1152 ms** and **666 ms**. After it, the top-bar Undo is **greyed out**: the intro and ending
   are gone, nothing brings them back, and nothing says so (`27-undo-after-reject.png`). The same after "Keep song
   changes": Undo is grey. The Agents panel keeps listing *"agent wrote the section "intro""* with no mark that it
   was thrown away. In the draft, the intro's lead take is also **drawn running past the 2-bar intro into half of
   Idea C** (`25-agent-draft.png`). *Fix:* make Keep and Undo song changes ordinary steps the top-bar Undo can
   reverse ("Undone: you threw away the agent's intro and ending."). Draw (and play) a take only inside its part.
4. **The Jam panel shows one row of cards.** A fourth idea lands below the fold and the panel scrolls to it, so
   idea A, the one he is building on, is out of sight (`08-voice-on-top.png`). "Discard" on row two sits under the
   panel edge. Same as round 12. *Fix:* show the selected idea's card first, or keep it pinned while the rest scroll.
5. **Changing a part's drums leaves the part, and the drum page does not say what is on.** In "Part: Idea B",
   **Drums** (13-19 ms) opens the separate Drums tab. Its header says *"Drummer: a real drummer's rock groove
   (recorded at 130 bpm), playing at 132 bpm."* while the card says "funk, on the ride". **"Crash at the start"**
   looks like plain text with no lit state. I clicked it to add a crash and got *"Idea B: no crash at the start."*:
   it took one away (`23-drums-edited.png`). "Fill: at the end" was already lit, so clicking it said nothing.
   *Fix:* open the drum grid inside the part tab, name the drummer the way the chip does, and draw toggles as lit
   or unlit buttons.

Smaller things:
- After "Tempo wrong? 76", the message says *"Kept 4 bars at 76 bpm in E minor: Em | Am | Bm | Em"*, but the card's
  chords read *"E5 | A5 A5 E5 A5 | B5 | E5 B5"*.
- A 4-bar arpeggio at 76 was first read as 152 bpm, 8 bars.
- Typing in the chord field with the cursor at the start and pressing Enter changed nothing and said nothing. A typo
  ("DEm") got a good red message and a "Put the old chords back" button.
- The agent sees the song as *'Jam'*, not "Tuesday night". The agent's checks print *"99.89186542345908 bpm"*.

## Every timed click

| Click | Time | Note |
|---|---|---|
| Open Rise from the start page | 2712, 2534 ms | one number now; screen and sound arrive together |
| Part name (chorus) right after opening | 11 ms | round 12: 2041/2588 ms. Fixed |
| Part name later | 9-11 ms | |
| New project (start page) | **2991 ms** | only to show the name box |
| Create | 47 ms | |
| Listen | 3 ms | |
| K, guitar idea (A, B, C) | 582, 476, 816 ms | |
| K, guitar again | 437, 449, 424 ms | |
| K, lead | 848, 612, 517 ms | |
| K, voice | 673 ms | |
| K, 4-bar riff over a loop | 908 ms | kept as 4 bars. Fixed |
| Undo of a keep | 45-91 ms | |
| Discard | 63-135 ms | |
| Drummer chip on a card | 777, 321, 460, 427 ms | |
| Drummer chip in part tab | 528, 415 ms | round 12: 0.6-1.1 s |
| Bass chip | 70-74 ms | |
| Tempo wrong? then 76 bpm | 571, 436 ms | |
| Undo (any) | 47-65 ms | |
| Redo | 46-51 ms | |
| Drag Idea C before Idea A | instant | *"Moved Idea C before Idea A."* |
| Drums (part tab) | 13-19 ms | |
| Busier | 307 ms | |
| Half time | 265 ms | |
| Crash at the start | 55 ms | removed the crash |
| Fill: at the end | 17 ms | already on; no message |
| Undo song changes | **1152, 666 ms** | then cannot be undone |
| Keep song changes | 21 ms | then cannot be undone |
| Mixer M / S | 5-17 ms | no status line |
| Song-lane S | 8, 19 ms | |
| Export | 783, 527, 521 ms | round 12: 5005 ms |

## Labels that read like a programmer wrote them

- *"Drummer: a real drummer's rock groove (recorded at 130 bpm), playing at 132 bpm."*
- *"Timing tightened by 9 ms on average, 30 ms at most."* (still)
- *"Redone: the song change."* (still; Undo says *"Undone: Moved Idea C before Idea A."*, so Redo can too)
- *"Undone: Idea C: the bass now plays "Root and fifth"."*: two colons, and it tells what is undone, not what
  plays now.
- *"Looping Idea A"* in the top bar; elsewhere "idea A".
- Chord rows like *"E5 | % | A5"* and *"A5 A5 E5 A5"*.
- Drummer chips *"rock, sparse 4"*, *"rock, steady 3"*.
- *"agent removed something from "intro""* in the Agents panel.
- *"Idea B: no drummer."*
- Start page "Recent" still lists *"First jam"*, which he never made.
- While the agent's draft was showing, the status line read *"Ask your agent for a sound, or add a block yourself."*

## Anything that got worse than round 12

- The Undo-then-K flip, now that it works, **outlives its phrase** and sends the next, different phrase the
  other way (item 2).
- A take in a short part is **drawn past the part's end** into the next one (intro into Idea C). The last commit
  trimmed this kind of spill, so it may be a regression (`25-agent-draft.png`).
- The rest is the same or better.
