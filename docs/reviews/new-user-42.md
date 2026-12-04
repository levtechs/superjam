# New user, round 42

**Could he change an agent's song himself, and finish one of his own, with this?** Yes. Keeping only the drums and
bass of a 27-track draft now takes 5 clicks and a scroll, and his own evening (two ideas, a shape, a 4-note Pad line,
export) went through without a stall. Three things still trip him: the agent is told the wrong thing, the first
Before/Agent's switch can still freeze for 19 s, and he can't solo two tracks.

Run with the frozen `drive-review` / `sj-review`, one process at a time, at 1600x1000 and 900x600. The projects
were copies of the club remix, the disco remix (an unkept draft) and Demo - Rise, plus a new project "Jam".
Pictures are in `new-user-42/`.

## Round-41 check list

| Round-41 item | Now | Verdict |
|---|---|---|
| 1. Hearing switch froze (Before 11.8 s, Agent's 4.4 s) | After the first switch every switch took 80-113 ms while playing. But the **first** Before, about 4 s after opening, took 18.7 s (`c2-before.png`). After waiting 30 s, Before took 0.4 s and Agent's took 3.9 s. | PARTLY |
| 2. Keep drums+bass took 19 unticks, file words, wrong "3 parts came out" | Untick Everything, tick Drums, scroll, tick Bass, Keep: 5 clicks. Lines are plain: "Bass: effects, loudness, new playing in Breakdown and Verse 1 (5 changes)". The song file shows exactly drums+bass kept and the other 19 tracks as before. But the button and status say "new playing in 11 places came out", and say nothing about the loudness, effects and sounds of 19 tracks that also came out. The card still says "Small changes to the song" over "27 tracks changed". The box shows about 5 lines, and at 900x600 only "Everything" and the Drums header (`s2-small-choose.png`). | PARTLY |
| 3. Band row to track: "Edit notes as a track", Mixer unlike, "Drumsin", "at 1.4" | The menu says "Change its notes" (`d2-menu.png`). It took 2.4 s (was 3.4 s). Places now read "snare at beat 4 of bar 1". Still wrong: "Drumsin" in the editor tab and the status. A length change reads "hat at beat 1 and a bit of bar 1 is 19/24 beat long now". The Mixer still has Effects and pan only on the Drums row, nothing on Bass/Guitar/Keys/Lead (`m1-mixer-small.png`). | PARTLY |
| 4. Undo after reopen said only "the last change ... (from before you opened it)" | The first Undo warns: "Undo now would take back the last change from before you opened this project. Press Undo again to do that." The second says "Undone: Kick sounds as it did, Violins sounds as it did". **But** what it undid was his "Don't keep": the agent's Kick/Violins levels came back as kept, not as a draft. "Sounds as it did" hides that. | PARTLY |
| 5. Own track: new row hid under Lead, only C4 named, "1.1 and a bit" | The new Pad row is in sight above the editor (`f9-notes.png`). The key under the pointer is named ("Eb4"). A click writes a note as long as the Notes box (1 beat), starting on the step: "Added C4 at beat 1 of bar 1 (Pad, Idea A)." | FIXED |
| Fresh evening: Keep jumped, "Show the file", tape message every reopen | Keep stays at one place (the label changes from "Keep it (K)" to "Keep (K)"). Export says "...in the project's exports folder (File > Show in Finder)", which matches the menu. No tape message on reopen. | FIXED |
| Mixer at 900x600: 2.5 rows, 50-point faders | 3 rows visible, faders about 83 points. Soloing adds a line that pushes the rows down to 2 (`m2-mixer-solo.png`). | PARTLY |

**Buttons that should not exist (round 41):**
- "Edit notes as a track": FIXED (now "Change its notes").
- "Move Intro to F minor": PARTLY. On the draft card it is plain text now, but after Keep the song header shows the "Move Intro to F minor" button again (`c6-kept.png`).
- "No ducking" on Pad/Drums only: FIXED (not seen).
- "Hide the list", "List", "Make a setting move": not seen.

## What each side is told when the agent re-sends (step 2)

- **Agent, after he kept drums+bass:** "The person in the window kept **none** of your draft. They left out:
  track:Cellos (3 changes), ... and 7 more." This is wrong: 8 tracks were kept. The agent will think its drums
  and bass were thrown away. The rest is good: "Your version of those stays out, also when your script sends it
  again; leave them be unless they ask."
- **Agent re-sends Cellos unchanged:** correctly refused: his version was kept. But the agent is told "kept theirs
  (they removed it)" and "2 points (was 0)" vs "2 points (was 0)". He never removed anything; he only left the
  agent's change out.
- **Agent sends new Kick and Violins levels:** they apply as a new draft, with no reminder that Violins had been
  left out. That is fair, because it is a new change.
- **Window, on that draft:** "Your own changes stayed: Cellos's fx, Cellos's level db, Cellos in Build 2.
  happy-remix's version of those was not used." (`c8-resend-choose.png`). He never changed Cellos, and "fx" and
  "level db" are not his words. The tick hint "Lines without a tick would undo something you changed yourself" is
  also confusing here.

## The five things that slow him down most

1. **The agent is told he kept none of its draft when he kept 8 tracks.** The next turn starts from a false
   picture, and the window's own line about it ("Your own changes stayed: Cellos's fx, ... level db") is wrong and
   in studio words. *Change:* count the kept paths in the news ("They kept Drums (7 tracks) and Bass; left out:
   ..."). In the window, say "You left out happy-remix's Cellos changes before; they stay out" and drop "fx" and
   "level db".
2. **The first Before switch after opening still freezes for 19 s**, and opening the remix took 22.7 s. Later
   switches are instant, so the fix works only if he waits half a minute without knowing to. *Change:* if the
   earlier version isn't ready, don't block. Say "Getting the earlier version ready..." and switch when it is.
3. **He can't solo two tracks, and the rows jump under his pointer.** A second S replaces the first solo ("Only
   the bass can be heard"). The solo line that appears pushes every row down about 22 points, so the second click
   lands on the row above the one he aimed at. *Change:* let S add to the solo (the line already can name several).
   Put the solo line where it doesn't move the rows (the status line, or the "Everything" row).
4. **"Keep these" tells only part of what it takes out.** "New playing in 11 places came out" while 19 tracks'
   loudness, effects and sounds also went back. The card still says "Small changes" for 27 tracks. At 900x600 the
   list shows one group header. *Change:* "Keeps Drums and Bass; the other 19 tracks stay as they were". Drop
   "Small changes" when many tracks changed. Give the list the card's height at 900x600.
5. **Turning Drums into a track moves its Drum Smash block out of the Blocks panel without a word.** It still plays
   (it is on the Drums track now), but the "All drums" card he knew is gone, and the Mixer rows still differ
   (only Drums has Effects and pan). *Change:* say it in the status ("Drum Smash moved with it: Mixer > Drums >
   Effects"). Also give band rows the same Effects button.

Smaller things:
- "Drumsin"/"Bassin" section names.
- "19/24 beat long" and "beat 1 and a bit".
- Ids on the remix lanes ("drums-1d9502c0", "other-e42aa47e").
- The Agents log repeats the same 17 lines four times.
- Undo after "Don't keep" silently keeps the agent's version.
- Eb4 written in an E minor song gets no hint (fine for now).

## Buttons that should not exist

- "Move Intro to F minor" in the song header after a keep. He never asked about keys, and the draft card had
  already made it plain text.
- "Effects" (and the pan knob) on only one Mixer row out of five, in Rise and in the fresh project ("All drums",
  Bass, Guitar have none). Either every row has it or none does.
- "Key: E minor?" with a question mark on a song whose idea B reads "E | C5 | G | D". It asks him something he
  can't answer.

## Timed clicks

| Step | Action | SHOWN (ms) | TOOK (ms) | Round 41 |
|---|---|---|---|---|
| Disco | Open Happy Remix from File > Open recent | 176 | 22716 | |
| Disco | Before, 4 s after open, playing | 18746 | 18746 | 11769 |
| Disco | Agent's / Before / Agent's / Before / Agent's | | 110 / 88 / 79 / 83 / 113 | 87/4360 |
| Disco | Before, then Agent's, after waiting 30 s | | 385, then 117/3906 | |
| Disco | Choose what to keep | | 33 | |
| Disco | Keep these (drums + bass) | 185 | 4089 | 136/9931 |
| Disco | Don't keep (re-sent draft) | 118 | 861 | |
| Disco | Undo after reopen: 1st (warning) / 2nd | 98 | 30 / 812 | 1021 |
| Rise | Open Demo - Rise | 100 | 1614 | |
| Rise | Change its notes (Drums) | 71 | 2374 | 132/3365 |
| Rise | Mixer: mute Bass / solo Guitar / solo Keys | | 61 / 72 / 21 | ~100/400-2500 |
| Rise | Mixer: drag Bass fader | | did not move in the runner (unverified) | |
| Fresh | File > Create (new project) | | 65 | 71 |
| Fresh | Keep idea A / idea B | 497 / 272 | 497 / 385 | 794 / 660/1047 |
| Fresh | Give it a song shape | 40 | 250 | 57/347 |
| Fresh | Add the track (Pad) / pick sound Pad | 38 / 33 | 81 / 58 | 72/200, 65/173 |
| Fresh | Four note clicks | 22-49 | 121-191 | ~50/220 |
| Fresh | File > Export the song | | 246 | 506 |

**Not verified:**
- Fader drags in the Mixer did not register in the runner at 900x600 (two tries). This may be the runner.
- "Show in Finder" was not clicked, so as not to open Finder.
- The fresh evening was run at 1600x1000 only. The 900x600 runs covered the draft card and the Mixer.
- The solo line naming several tracks could not be reached, because S replaces the solo.
