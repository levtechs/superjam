# New user, round 43

**Could he change an agent's song himself, and finish one of his own, with this?** Yes. Pressing Before right
after opening no longer freezes the window, keeping drums and bass now takes 4 clicks with no scroll, the agent
is told exactly what he kept, and Undo of "Don't keep" brings the draft back. His own evening (two ideas, a shape,
a 4-note Melody line, export) went through without a stall. Three things still cost him. Opening the 27-track
draft takes 25 s. When the agent re-sends a part he left out, the window doesn't tell him. And at the normal window
size the band rows in the Mixer have no Effects button.

Run with the frozen `drive-review` / `sj-review`, one process at a time, at 1600x1000 and 900x600. The projects
were copies of the club remix, the disco remix (an unkept draft), Demo - Rise and a new project "Jam". Pictures are
in `new-user-43/`. Note: pictures are 1.25x at 1600x1000 and 1.5x at 900x600.

## Round-42 check list

| Round-42 item | Now | Verdict |
|---|---|---|
| 1. Agent told it kept none; window said "Your own changes stayed: Cellos's fx, level db" | After he kept Drums and Bass, `get_state` tells the agent: "The person in the window kept this much of your draft: track:Bass (5 changes), track:Clap (11 changes) ... They left out: track:Cellos (3 changes) ... Your version of those stays out, also when your script sends it again." That is correct. When the agent re-sent Violins (left out) and a new Cellos level, the agent was told "track:Violins.level_db: kept theirs (they left your change out of an earlier draft); yours was not written again". **But** the window card said only "happy-remix: 1 track changed". It never told him that Violins stayed out, although the brief promised "the window says so in plain words" (`c5-resend.png`). | PARTLY |
| 2. First Before froze 19 s | Before pressed about 1 s after opening: it showed in 46 ms and said "Getting the song as it was before your agent's changes ready. It starts in a few seconds ... until then you hear the agent's version." Mute and solo still worked and answered at once (18-38 ms). It switched by itself 8-12 s later (`b2`-`b4`). The next four switches while playing took 101 / 97 / 109 / 102 ms (`b5-switched.png`). **But** opening the draft took 24.9 s (round 42: 22.7 s), and "Choose what to keep" right after opening took 3.9 s. | FIXED (open still slow) |
| 3. S replaced the solo; solo line moved rows | Bass S, Guitar S, then the Keys track S in the Song panel: "Only the bass, guitar and keys can be heard. Click S again to take one out." Guitar S again: "Only the bass and the keys can be heard." Every click answered in 13-33 ms. The rows did not move; "Balance" turns into a yellow "Hear all" instead (`d2`, `d3`). Pan on a band row: "The bass sits to the left now. Undo puts it back." (`d4-pan.png`). | FIXED |
| 4. "new playing in 11 places came out"; "Small changes"; 900x600 one header | Status: "Kept Drums and Bass; the other 19 tracks stayed as they were. So new playing in 11 places came out of the song." That names what stayed as it was. The card reads "happy-remix: 27 tracks changed", and the list shows Drums and Bass without scrolling at 1600 (`c1`, `c2`). Not re-checked: the Choose list at 900x600. | FIXED |
| 5. Drums-to-track moved Drum Smash silently; Effects/pan only on Drums | "Drums is a track now ... Drum Smash moved with it: Mixer > Drums > Effects. Undo turns it back." (`d6`). Every row has pan. **But** at 1600x1000 with the default panels, the band rows (All drums, Bass, Guitar, Keys, Lead) have no Effects button and no More button (`d1-rise.png`, `e3`). Effects appears on band rows only when the Mixer is wider (with the editor open, `e8`) or as "More" at 900x600 (`m1`). Track rows always have it (`d7`). | PARTLY |
| Smaller: "Drumsin", "19/24 beat", ids on lanes, log repeats | The parts read "Drums in" and "Bass in". The key reads "Key ⏷" (no "?"). Notes read "Added C#4 at beat 2 of bar 1 (Melody, Idea A)." Not re-checked: the wording of length drags (my drags at the note end did not register). The Agents log in Rise still repeats the same slider lines (`d1`). | PARTLY |
| Undo after reopen, last change "Don't keep" | Undo 1: "Undo now would take back the last change from before you opened this project. Press Undo again to do that." Undo 2: "Undone: your "Don't keep" (from before you opened it): the agent's changes wait for you to choose again." The draft card is back (`c9-undo2.png`). Small oddities: Undo 1 doesn't name the change, and the card now says "your agent" where it said "happy-remix" before. | FIXED |

**Buttons that should not exist (round 42):**
- "Move Intro to F minor" after a keep: FIXED. After Keep these, the header shows only "Key: F minor ⏷" (`c4-kept.png`).
- Effects/pan on only one Mixer row: PARTLY. Pan is on every row. At 1600x1000, Effects is missing from every band row (see item 5).
- "Key: E minor?": FIXED. Rise shows "Key ⏷".
- New this round: the "Its parts are in different keys: most are in F minor; Intro is in Bb major..." line still
  sits on a re-sent draft that only changes one Cellos level (`c5`). It has nothing to do with that change.

## What each side is told (step 2)

- **Agent after the keep:** a correct list of what was kept and what was left out, plus the promise that left-out
  parts stay out. This is good.
- **Agent re-sends Violins (left out) and a new Cellos level:** Cellos applies. Violins is refused with the reason.
  The refusal appears under the heading "The person edited these themselves", which is wrong: he only left it out.
- **He sees:** "SONG DRAFT happy-remix: 1 track changed", with Keep/Don't keep and no "Choose". Nothing tells him
  that the agent tried to bring Violins back, or that his choice held.
- **Don't keep** (114 / 1285 ms): "Song changes undone. The song is as it was before." Plain and right.

## The five things that slow him down most

1. **Opening a big draft takes 25 s, and the first Choose takes 4 s.** Happy Remix took 24.9 s to open (round 42:
   22.7 s). For that long the window shows the song but the card's buttons answer slowly. Change: show the song
   and the draft card at once and build the "before" version and the Choose list in the background, as Before
   now does. Say "Getting the agent's changes ready to choose from" if he presses Choose too early.
2. **The window doesn't say that a left-out part stayed out.** The agent is told, he isn't. Change: add a line to
   the re-sent draft card: "Your agent sent Violins again; you left it out before, so it stays as you had it."
   Under the card, offer "Take the agent's Violins after all".
3. **The Mixer's band rows have no Effects at the normal size.** At 1600x1000 the All drums, Bass, Guitar, Keys
   and Lead rows stop after the pan knob. Drum Smash, Bass Growl and Riff Amp can't be reached from the Mixer
   until he turns a part into a track or opens the editor. Change: let these rows use the same layout as track
   rows (Effects after pan). If space is short, narrow the fader rather than dropping the button.
4. **Agents log repeats itself.** Rise's log lists "moved the slider of Mix Glue / Keys Spread / Drum Smash ..."
   over and over (`d1`). Change: fold runs of the same action ("moved 4 sliders, 12 times").
5. **The key line on drafts is noise.** "Its parts are in different keys..." shows on every draft of a song that is
   already mixed-key, even a level-only re-send. Change: show it only when the draft changes notes or chords.

Also seen, smaller: after reopening Jam, Listen was off and the numbered start steps were gone, so playing went
unheard ("nothing hears the guitar: Listen is off" in the runner) with no hint on screen. Idea A says "D major"
over chords "E | A | D | G" (the card says the key is a guess). "Talkbox: no instrument custom:talkbox-2" is
printed to stderr when the club/disco remix renders. The person is never told that a track is silent.

## Fresh evening (step 4)

New project from File > New project > Create (49 ms). Listen, Play with a drummer, play, Keep it: "New idea A:
kept 8 bars at 117 bpm in D major." Second idea: "New idea B ... Meant it on top of Idea A? Undo, then K." "Give it
a song shape" (47 / 362 ms): "The song now goes Idea A, Idea B, Idea A, Idea B (1:06)." + Track needs a name
before "Add the track" does anything. With an empty name it did nothing and said nothing (`e6`). This is a
small trap: say "Give it a name first". The sound picker shows up under the song. Four clicks gave four notes,
each said by name and place. File > Export the song (337 ms): "The song is saved as "Jam.wav" (1:08), in the
project's exports folder (File > Show in Finder)." The file is there (19.8 MB). Nothing got worse than round 42,
except that export took 337 ms against 246 ms.

## Timed clicks

| Click | SHOWN (ms) | TOOK (ms) | Round 42 |
|---|---|---|---|
| Open Happy Remix (File > Open recent) | 249 | 24918 | 22716 |
| Before, ~1 s after opening | 46 | switch came 8-12 s later, window usable | 18746 frozen |
| Mute/solo while Before was being made | 18-38 | 18-38 | - |
| Agent's / Before / Agent's / Before, playing | 101 / 97 / 109 / 102 | same | 80-113 |
| Choose what to keep, right after open / later | 3894 / 29-38 | same | - |
| Keep these (Drums + Bass) | 287 | 3938 | 185 / 4089 |
| Don't keep (re-sent draft) | 114 | 1285 | 118 / 861 |
| Undo 1 after reopen | 31 | 31 | 30 / 812 |
| Undo 2 after reopen | 106 | 1065 | - |
| Open Demo - Rise | - | 2193 | 1614 |
| S on Bass / Guitar (Mixer) / Keys (Song) | - | 33 / 32 / 24 | - |
| S again on Guitar | - | 13 | - |
| Change its notes (Drums) | 56 | 3004 | 71 / 2374 |
| File > New project > Create | - | 49 | - |
| Listen / Play with a drummer | - | 8-11 | - |
| Keep it (idea A) / Keep (idea B) | 695 / 569 | 695 / 908 | 497 / 385 |
| Give it a song shape | 47 | 362 | 40 / 250 |
| Add the track (named Melody) | 52 | 166 | 81 |
| Synth lead (sound for Melody) | 40 | 92 | - |
| Four note clicks | 45-51 | 90-119 | 121-191 |
| File > Export the song | - | 337 | 246 |

Got worse: opening the draft (+2.2 s), Rise open (+0.6 s), Change its notes (+0.6 s), Keep idea (+200-500 ms),
shape (+110 ms), export (+90 ms). All are single runs, so take them as hints, not proof.
