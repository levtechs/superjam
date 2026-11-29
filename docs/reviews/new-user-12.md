# New-user review, round 12: speed and clarity after the round-11 fixes

**Would he use this every time he has an idea? Yes, nearly.** Keeping, looping, Discard, Undo, M/S and part clicks
all react in well under a second, and nothing starts by itself. Two things still trip him up. First, the window's
own advice ("Meant a new idea? Press Undo, then K.") does not work. Second, the first clicks right after he opens a
project still take 2 to 2.6 seconds.

I played the guitarist from `docs/briefs/new-user-review.md`, following `-12.md`, `-11.md`, `-3.md` and the `-7.md`
runner notes. I used the frozen `drive-review` (15:48 build) with one scratch `--projects` folder filled by
`tools/demo_projects.py`, and deleted that folder at the end. Pictures are in `docs/reviews/new-user-12/`. I heard
nothing. Quotes are copied from the transcript.

## The five things that slow him down most

1. **"Press Undo, then K" does not do what it says (CONFUSING, close to BLOCKER).** Idea A was looping, "Keep as"
   was Lead, and I pressed K: *"Added on top of idea A: 4 bars of lead. "Keep as" is back on Guitar. Meant a new
   idea? Press Undo, then K."* I pressed Undo: *"Undone: the lead you just kept. "Keep as" is on Lead again."* Then
   K put the lead **on top of idea A again**, with the same message. Idea A now lists "On top, 1 lead" and "On top,
   2 lead" (`26-b-changed.png`). The other way does not work either. A guitar phrase kept while A looped became
   *"New idea E"*. Undo and K made "New idea E" again, not a take on top (`24-undo-k.png`). The one escape the app
   offers leaves him stuck. *Fix:* K right after an Undo of a keep goes the other way, whatever "Keep as" says.
   Or put the switch in the message itself: "Added on top of idea A. [Make it a new idea]" as a button.
2. **The first seconds after opening a project are slow.** From the start page, Rise was **shown after 109 ms** (a
   real improvement) but **finished after 2738 ms**. Clicking a part name in that window took **2041 ms** and
   **2588 ms**. After `wait 4`, the same clicks took **5 to 18 ms**. Opening Rise a second time took **21 ms**. So
   the owner's "3 seconds to select a section" now hits only when he clicks straight after opening, which is
   exactly what an impatient person does. *Fix:* let a part-name click change the loop at once and let the sound
   catch up, the way opening does now. At least do not block the click behind the loading.
3. **"Tempo wrong?" cannot be undone and quietly changes other things.** On idea B, I clicked rock 2, then
   Steady eighths, then "133 bpm". The message said: *"Kept 5 bars at 133 bpm in D major: E | C5 | C5 G7 | D | %.
   Timing tightened by 12 ms on average, 24 ms at most. Your drummer and bass stayed as you set them."* But the
   drummer row now reads "rock 1, rock 2, funk 3, rock 4, **rock 5**", with rock 5 lit. The 4-bar idea became 5
   bars. Undo and Redo were greyed out and did nothing (`26-b-changed.png`). One click on a guessed tempo is the
   easiest wrong click in the app, and he cannot take it back. *Fix:* make it undoable through `St::call_undo`,
   keep the chip he chose lit, and drop the "ms" sentence.
4. **The idea he is working on drops out of sight.** After the third K, the Jam panel scrolled to the newest card.
   Idea A's card (the one looping, which had just got the lead) was cut off at the top, with only "On top, 1 lead"
   still showing (`24-undo-k.png`). The project also reopens on the Song tab, where "Keep as" is not shown. My
   first try at a lead (Keep as menu, then Lead, while the Song tab was in front) silently kept a plain new guitar
   idea. *Fix:* scroll to the card the take went into, not always the newest. Show "Keep as" in the top bar next to
   Keep, so it can be reached from any tab.
5. **Drum buttons still take up to a second, and the Drums tab is empty while the song plays through.** On the
   chorus: Busier **1056 ms**, Swing **693**, Half time **626**, "every 4 bars" **661**. On idea cards, rock 2 took
   **331** and **649 ms**. When nothing loops, Drums says only *"Nothing of your song is looping. Keep a phrase in
   Jam, or click a section in Song, and its drummer shows here."* (`08-drums.png`). That is clear, but it is one
   more step. *Fix:* when nothing loops, show the drums of the part under the playhead. For speed, light the button
   at once and show "changing..." until the sound swaps.

## Every timed click (`measure`, no sound; "took" = until the screen showed the result)

| Action | Time | | Action | Time |
|---|---|---|---|---|
| Open Rise from start page (first time) | shown 109, done **2738** | | Open Rise again | 21 |
| Part name, straight after opening | **2041 / 2588** | | Part name after 4 s (loop / off) | 5-18 |
| Top bar "Looping chorus" (play on through) | 18 | | Create new project | 40 |
| Keep, new idea A / B | 358 / 445 | | Keep, lead on top of A | 482 |
| Keep, new idea while A loops | 737 / 416 | | Keep, guitar line as new idea | 831 |
| Loop on a card | 8 | | Discard idea C | 70 |
| Undo (keep / discard / drummer) | 45-61 | | Undo / Redo (song change) | 149 / 164 |
| Card drummer rock 2 | 331 / 649 | | Card bass "Steady eighths" | 165 |
| "Tempo wrong?" 133 bpm | 733 (no Undo) | | Drag a part to a new place / Undo | instant / 160 |
| Drums: Busier | **1056** | | Drums: Half time / Swing | 626 / 693 |
| Drums: fill every 4 bars | 661 | | M / S on a row | 2-7 |
| Export Rise (2:06) | **5005** (was 10766) | | | |

## The owner's complaints, one by one

| | Complaint | Verdict | Evidence |
|---|---|---|---|
| a | Zoom and scroll the timeline | FIXED (as far as the runner can tell) | `zoom` and `swipe` work, Fit appears (`06-swipe.png`). When scrolled, the part cut off at the left loses its name ("8 bars" with no name). I could not feel a real trackpad. |
| b | Too many buttons in Song | FIXED | Song header: name, key, length, one hint line, Fit, Export. Each row has only M and S (`02-rise-open.png`). The Drums tab is still busy (13 buttons, F/J/H keys, 3 sliders; `09-drums-chorus.png`). |
| c | Slow groove, section click, Discard | PARTLY | Discard 70 ms; section click 5-18 ms, but 2-2.6 s right after opening; drum buttons 0.6-1.1 s. The runner times the screen, not when the new sound starts. |
| d | Play button out of place | FIXED | Back-to-start and Play icons sit together in the toolbar, with bar and time beside them (`04-chorus-loop.png`). |
| e | Tabs close like SuperBrick | FIXED | Jam, Drums and "Part: chorus" have an x. A closed Drums came back from Panels (`29-panels.png`). |
| f | "Show project's folder" errored | NOT CHECKED | I did not click it: it would open Finder. The hint shows the right path to `Tuesday.sj` (`30-finder-hover.png`). |
| g | Ideas start by themselves | FIXED | No keep, open or loop started or switched the music. Music started only when I pressed Space. Reopening a project drops the loop ("Song", not "Looping Idea A"), which is fine. |
| h | Select a section to loop, else Play continues; M/S per track | FIXED | *"Looping "chorus". Click its name again to play on through."*; the orange name says "· looping"; the top bar says "Looping chorus" or "Song" (`04-chorus-loop.png`). M/S work on every row. |
| i | "What Play plays" menu | FIXED | It is gone. |
| j | Work on one section alone | FIXED | "Part: chorus" opens as a tab with x, "Back to the song", Loop, Drums, "Play a part myself", and M/S on every row (`11-part-tab.png`). |

## Capture fast (step 3)

New project, Listen, strum, K: *"New idea A: kept 4 bars at 100 bpm in G major: Em | Am | D | G."* Nothing
started. A riff and K made *"New idea B ... Press Loop on its card (or click it in Song) to hear idea B with the
band."* That is clear (`18-two-ideas.png`). Lead on top of a looping A: the message is clear and "Keep as" goes
back to Guitar. A guitar phrase played while A looped became a new idea, as the K rule says; the button "on top of
idea A" sits next to it. Where each idea went is clear in Song (`27-song-ideas.png`). The problems are item 1 (the
Undo-then-K advice) and item 4 (the card goes out of view).

**Mute and solo on the same row contradict each other.** With guitar M on, I pressed guitar S. The window said
*"Only the guitar can be heard"*, but the guitar was muted, so he would hear nothing (`28-mute-solo.png`). *Fix:*
solo turns off that row's mute, or the message says "Nothing can be heard: guitar is muted."

## Labels that still read like a programmer wrote them

- Chords as he never writes them: *"E | C5 | D | %"*, *"A5 C5 | A5 C5 | A5 C5 | %"*, *"E5 | C5 | G5 D5 | D5 D5"*.
- *"Timing tightened by 12 ms on average, 24 ms at most."*
- *"Redone: the song change."* (Undo now says *"Idea C is back."*, which is good.)
- *"Drums of section chorus"*; *""chorus": drummer is now busier."*; *""chorus": fill every 4 bars."*
- Top bar *"Looping Idea A"* while everything else says "idea A".
- Panels: *"Open panels are ticked"*, but the boxes show empty squares and are only highlighted (`29-panels.png`).
- Agents on Rise: *"listened to the song by its measurements"*, *"1 try did not work (nothing was changed by it).
  Show it"*, and a long repeated list of "12 h ago" entries.
- Mixer numbers "-8.0", "+2.0" with no meaning for him; demo part names "drumsin", "bassin".
- Start page Recent shows "First jam - No song yet", a project he never made (`31-home-again.png`).

## Could not test

Sound (whether a new groove is heard at once, and what the export sounds like), real guitar input, Show in Finder
(it would open Finder), right-click, and Cmd+Z. The runner times the screen, not the audio.

## Anything that got worse than round 11

- **New:** the Undo-then-K advice sends the take to the same place again (item 1).
- "Tempo wrong?" has no Undo. I did not check this in round 11, so it may not be new.

Better than round 11: export is twice as fast (5.0 s, down from 10.8 s); the project is shown in 0.1 s; dragging a
part works and Undo takes it back (*"Moved chorus before bassin."*, `14-dragged.png`); orange means looping only;
the part opens as its own tab.
