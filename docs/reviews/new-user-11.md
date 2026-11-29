# New-user review, round 11: the new window, judged on speed and clarity

**Would he use this every time he has an idea? Almost.** Keeping an idea is quick (K takes 0.6 to 0.8 seconds),
and nothing starts or stops unless he asks. Two things would cost him ideas. Once a part is looping, K quietly
adds the next phrase on top of that part. And a project takes 3 seconds to open.

I played the guitarist from `docs/briefs/new-user-review.md`, following `-11.md`, `-3.md` and the `-7.md` runner
notes. I used the frozen `drive-review` with one scratch `--projects` folder filled by `tools/demo_projects.py`.
Pictures are in `docs/reviews/new-user-11/`. I heard nothing; quotes are copied from the transcript.

## The five things that slow him down most

1. **K goes to whatever is looping, not to a new idea (CONFUSING, close to BLOCKER).** I pressed Loop on idea B,
   played a different phrase (arpeggios) and pressed K. *"Added on top of idea B: 4 bars of guitar."* Idea B now
   has a second guitar (`29-keep-on-b.png`). The orange button had already changed to "Keep on idea B (K)", with a
   small grey "as a new idea" next to it (`14-loop-b-jam.png`). But K is a reflex; nobody reads the button first.
   A new idea he plays while listening back to an old one gets buried inside it. *Fix:* K always keeps a new idea
   unless "Keep as" says Lead or Bass, or he picks "on idea B" himself. Or, after keeping on top, say *"Added on
   top of idea B. Meant a new idea? Press N"* and make N move it.
2. **Opening a project takes 3 seconds (over the 2-second line).** From the start page, Rise took **2960 ms**
   until its Song tab showed notes. First jam (2 ideas) took **961 ms**. Export of the 2:00 Rise took **10.8 s**
   (`23-export.png`). Export is rarer, but the runner does not show whether he sees any progress while it runs.
   *Fix:* draw the timeline straight from the song file and load the sounds after. For Export, show a bar that
   fills, with "Saving the song: 40%".
3. **It is unclear whether Play will loop a part or play on.** The orange part name means two things:
   - **Not looping, but orange:** opening Rise shows "intro" orange while Play plays the whole song
     (`15-rise-open.png`). After keeping, idea A's Loop button is lit and its name is orange, yet Space played A
     and then B (`12-loop-b.png`: the playhead is in idea B, A is still orange).
   - **Looping, also orange:** a part that really loops looks the same (`19-song-loop-chorus.png`).

   He cannot tell what Space will do before he presses it. *Fix:* use orange only while a part loops, and write
   "looping" on it. Put the same word next to Play in the top bar: "Song" or "Looping chorus".
4. **A part on its own squeezes everything (CONFUSING).** "Part: chorus" opens under the Song. The Song becomes a
   thin strip with no M or S, and the part's own rows are so short that "voice" is cut off (`20-part-tab.png`).
   "Play a part myself" was missing while the song played and appeared only after I stopped
   (`20-part-tab.png` against `22-part-drums.png`). Pressing Drums on the part then cut the drum grid off at
   Kick (`22-part-drums.png`). *Fix:* show "Play a part myself" all the time. Open the part in place of the Song
   view (with a "Back to the song" button) instead of stacking three panels.
5. **Changing the order is hidden.** The Song tab has no visible way to move a part: no Order row, no arrows, no
   hint. The brief says it is in the right-click menu. The runner cannot right-click, so I could not try it; but
   a guitarist does not look for right-click menus. *Fix:* a one-line hint next to "Pinch to zoom, swipe to
   scroll", for example "right-click a part to move it". Better still, let him drag a part's name.

## Timings (`measure`, window running with no sound)

| Action | Time | | Action | Time |
|---|---|---|---|---|
| Keep, new idea A | 740 ms | | Undo / Redo | 49 / 48 ms |
| Keep, new idea B | 585 ms | | Undo after Discard | 64 ms |
| Keep on top (lead) | 783 ms | | Discard idea | 398 ms |
| Drummer chip "rock 2" | 686 ms | | Loop on a card / on a part tab | 4 / 22 ms |
| Drummer chip "funk 3" | 496 ms | | Drums button on part tab | 35 ms |
| Bass chip "Steady eighths" | 73 ms | | Open First jam from start page | 961 ms |
| Busier / Simpler / Swing | 460 / 327 / 365 ms | | **Open Rise from start page** | **2960 ms** |
| Fill "every 4 bars" | 309 ms | | **Export Rise (2:00)** | **10766 ms** |

Clicking a part's name on the Song timeline jumped to that part at once. The frozen runner has no `measure-at`,
so I could not time it, but the next look showed the playhead already inside the chorus.

## Step notes

- **Start page (`01-home.png`).** It is clear: New project, Recent, and "Songs to look at first". On the very
  first visit it says *"Back to First jam"*, a project he never made or saw ("back" to where?). The demo cards say
  "just now".
- **Toolbar.** The icons, bar and time, and the tempo read well. Listen's hint is clear (`03-hover-listen.png`).
  "Sound v" does not say what is inside (the speakers and the microphone). There are two Keep buttons at once:
  the top bar's "Keep K" and the orange "Keep as new idea (K)". The Panels list does not mark which panels are
  open (`07-panels.png`).
- **Capturing.** Listen, play, K worked, and nothing started or switched (`10-idea-a.png`). The second idea's
  line tells him how to hear it: *"Press Loop on its card (or click it in Song) to hear idea B with the band."*
  Good. The lead line says *"2 bars of lead ... repeats under the idea's 4 bars"*, but the card says "lead 4 bars"
  (`11-two-ideas-lead.png`). On a card, Loop is the smallest button, smaller than Open and Discard.
- **Song tab.** Chords under each bar, M and S on every row, Fit after zooming, and Export with "Show the file":
  all clear (`18-zoom.png`). After zooming, the playhead at bar 5 was off screen and the view did not follow.
- **M and S are kept after closing.** Drums muted and guitar soloed were still on the next day's open, and the
  export ran with them on (`23-export.png`). The Mixer does say *"Only the guitar can be heard. Hear
  everything"*, but Export gave no warning. I could not hear whether the file honours the solo. *Fix:* clear
  solo on open, or say "Only the guitar is in this file" when exporting.
- **Panels and layouts.** Closing Blocks made the Mixer stretch across the whole window, with slider bars a full
  screen wide (`25-closed-two.png`). Opening Blocks from Panels brought it back as a tab over the Jam panel, not
  where it was, so his ideas were hidden (`26-panels-back.png`). The Jam and Song layouts both look sensible
  (`27-layout-jam.png`), and "Put the panels back" is a good escape.
- **Undo** does not survive closing the project. After reopening, Undo did nothing and said nothing.

## Labels that still read like a programmer wrote them

- Sound menu: *"No sound? Open the Mac's Audio MIDI Setup and set the device to 48000 Hz."* (`05-sound-menu.png`)
- Drums of a part: *"Drums of section chorus"*. Drums status lines: *"Idea A: drummer is now swing"* and *"Idea A:
  fill every 4 bars"* (no full stop, odd grammar).
- *"Redone: the song change."* It should say what came back, the way Undo does. *"Undone: Discarded idea A."*
  should read "Idea A is back."
- Agents panel on Rise: *"moved the slider of (6 times)"* (the name is missing), *"listened to the song by its
  measurements"*, and a long list of "11 h ago" entries (`15-rise-open.png`).
- The Mixer's bare numbers "-8.0", "+2.0" carry no meaning for him.
- Idea B's drummer chips: *"rock 1, rock 2, funk 3, rock 4"*. One funk among rocks reads like a typo.
- On a Jam card, Loop says *"Click its name again to play on through"*, but on a card the thing to click is the
  Loop button, not the name.
- On the lead line: *"pass 2, the cleanest, is used"*. It is fine but long; "your second try" is plainer.

## What worked well (keep it)

Keeping never starts, stops or switches the music. Card chips change in under 0.7 seconds and every change has a
plain status line. Undo and Redo are instant. Mute and solo explain themselves (*"Only the guitar can be heard.
Click S again to hear everything."*). Clicking a part's name jumps there at once. *"Nothing to keep yet. Switch
on Listen and play something."* handles K with nothing played. The empty Song tab explains itself.

## Could not test

- **Sound itself:** anything that needs hearing, including whether the export honours mute and solo.
- **Real input:** a real guitar and the microphone prompt.
- **Runner gaps:** right-click (order changes, "Open it"), double-click on a part name, Cmd+Z and Shift+Cmd+Z
  (I used the icons), and timing a part-name click (no `measure-at` in the frozen runner).

## Anything that got worse than round 10

- **Order is harder to find.** Round 10 had a visible order line; now it is only in the right-click menu.
- **New problem:** K's target now silently follows the loop (item 1).

Everything round 10 checked still holds (lead-on-top wording, card note line, Export line, timeline chords).
