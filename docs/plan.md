# SuperJam: what gets built and how

## Context

Lupe is to become a jam-first app where you play and sing rough ideas, and an agent does the production work a studio engineer would. It follows SuperBrick's model: one project file, agent changes arrive as drafts you accept or reject, an MCP server that can do everything the GUI can, picture feedback for the agent, and an opencode plugin for launch.

This version of the plan adds your answers from four rounds of questions and a concrete technical design for each feature. Three research reports back the library choices (drum kits and instruments; guitar tone and vocals; reading and fixing recordings).

## What you decided

| Topic | Decision |
|---|---|
| What you play | Mainly electric guitar through an interface, and voice by mic. Computer keys sometimes. MIDI is low priority. You do not own a bass, so bass is made from your guitar or played by the app. |
| Vocals | Your own singing. No AI vocals. |
| Sound | Rock first, then other band music (jazz, bossa). Recorded-band sound, not sequenced or synth music. |
| Plugins | None. Free downloads are fine. Sounds are made in the app by the agent and by built-in code. |
| Capture | One smooth always-listening flow. Good phrases are kept, the rest fades. You can roughly select a phrase, the app suggests the best pass, one key keeps it. |
| Timing | Works with or without a click. The app tightens loose playing and helps you re-record. |
| Rough takes | Per take: keep your audio and clean it, or turn it into notes for an instrument. |
| Drums | Real-drummer grooves and tap-in. Faster to use, and easy to change after a groove is placed. They must sound human and recorded, never sequenced, even when the sample pack is small. |
| Jam helpers (no agent, instant) | Find tempo and key, tighten what you keep, a drummer that follows you, a bass that follows your chords. Each helper has styles by genre (drum feels, several bass styles), and the app suggests ones that fit. |
| Prompting | In the opencode or Claude Code window only. |
| Review | Drafts in place on the timeline, with a with/without toggle. |
| Judging sound | Reference songs (including cloning a guitar tone) and a listening model as a second opinion. |
| Parts you did not play | Built-in instruments play them, or the agent writes a part for you to play, or it rebuilds from your takes. |
| Release | Probably open source, possibly commercial later. Not a constraint yet: use what works now, and write our own version of anything whose licence would block a release. |
| Layout | Dockable panels as in SuperBrick (`egui_dock`): Tape, Scratchpad, Band, Sound, Song, Agents, Inspector, Sequencer. Two presets: Jam and Song. |
| Order | Two tests first (sound, then capture), then the rebuild. |
| Testing | You do not know yet what the perfect app is, so I test it myself with simulated users and iterate before asking for your time. |

## Verdict: new repo on SuperBrick's skeleton, salvage pieces of lupe

Unchanged from the earlier assessment. Lupe's core lacks what every new feature needs: no command type (about 159 methods on a 3,341-line `App` in `src/app.rs`), no undo, no drafts, a mono per-sample engine whose callback locks and allocates, one pedal chain on live input only, `f32` beat positions, one global tempo, no offline render.

**Salvage from lupe**
- cpal stream setup (`src/audio/router.rs:425-682`, `:1753-1785`)
- lock-free input ring buffer (`:1672-1727`) and input resampler (`:788-862`)
- `drum_event_hash` humanization, `DrumSequence` and pattern helpers (`src/app.rs:2751-2870`)
- the Groove MIDI import (`src/content/mod.rs:260-310`, 1,150 real-drummer grooves already downloaded under `~/Library/Application Support/lupe/patterns/core-grooves`)
- MIDI pattern import (`src/content/mod.rs:448`)
- the pedal DSP in `src/pedals/` as reference for Faust ports

**Copy from SuperBrick** (`/Users/lev/code/lego/cad`)
1. Draft engine (`crates/engine/src/drafts.rs`): read-before-edit, stale detection by content hash, dependent accepts, reject notes returned to the agent.
2. Project store (`crates/store`): SQLite in WAL mode, editing lease, change feed, content-addressed blobs.
3. MCP front end (`crates/ops/src/front.rs`, `Session` and `human_news` in `ops/src/lib.rs`).
4. GUI-to-store link (`app/src/project.rs`, `project_tick`), the Agents panel (`app/src/panels.rs:820-945`), and the `egui_dock` shell with its `Tab` enum (`app/src/app.rs:15`).
5. The reply pattern: short text plus pictures chosen for the change.
6. The opencode plugin scaffold and the shape of `skills/lego-design/SKILL.md`.
7. Smoke-test scripts (`tools/smoke.py`) as the model for scenario tests.

## How each thing gets built

### 1. What a sound is: blocks in a chain

A chain is a list of blocks. A chain can sit on the live input, a track, a clip, a drum microphone channel, a bus or the master.

- **Generated block.** The agent writes a small Faust program. Faust is a language for audio processing; the `faust` compiler turns it into WebAssembly (wasm), a sandboxed format the app runs with the `wasmtime` crate. This is the "custom effect from a prompt".
- **Host block.** Built-in Rust code for jobs generated code cannot do well, because they need FFTs, large files or trained models:
  - impulse-response convolver (speaker cabinets, rooms): `fft-convolver` crate (MIT, zero added latency)
  - amp capture player: `nam-rs` (MIT) for Neural Amp Modeler files
  - sampler (drum kits, sampled instruments)
  - time-stretch and pitch-shift: `signalsmith-stretch` (MIT)
  - match EQ (see tone cloning)
- **One contract for both kinds.** Each block has a name, one strength slider (two-sided, or one-sided when the word has no opposite), up to two options, and internal settings in physical units with values at −100, 0 and +100. The host owns the slider: exact bypass at 0, interpolation in dB and log-frequency, smoothing, loudness compensation.
- **Guards on generated blocks.** Replace NaN and infinity with silence, block DC, limit output, bypass a block that exceeds its time budget, compile off the audio thread, crossfade on swap.
- **Instruments are blocks too.** A sampler, or a generated Faust synth with the usual frequency, gain and gate inputs. The host handles voices.
- **Faust library pieces the agent composes first**, before writing free-form code: antialiased saturators (`aanl.lib`, MIT), compressors and limiters (`co.`), filters (`fi.`), reverbs (`re.`), amp tone stacks (`tonestacks.lib`, LGPL; has `jtm45` and `jcm800`, no Plexi).

### 2. Guitar tone and cloning a tone from a song

- **Signal path:** guitar input, then pedals before the amp (generated), then amp, then cabinet, then pedals after (generated).
- **Amp, two routes:**
  - Generated: gain stages from the antialiased saturators plus a tone stack. Fully made in the app.
  - Captured: a free Neural Amp Modeler file of a real amp, played by `nam-rs`. Captures are hosted on TONE3000, each under its uploader's licence, and its API needs a user login. So you download files yourself into a folder the app reads. None are bundled.
- **Cabinet:** the convolver with an impulse-response file. I found no verified open Marshall 4x12 pack, so the fallbacks are your own downloaded files, a generated cabinet filter, or the match filter below.
- **Tone clone (`match_tone`)**, the "Eddie Van Halen tone" case:
  1. You pick a passage of the reference song where the guitar is alone or dominant.
  2. The agent picks the starting chain from what it knows about the player's gear.
  3. Match EQ: the app averages the spectrum of the reference and of your guitar through the chain, smooths the difference, and loads it into the convolver as a short filter. Commercial tone-match features work this way.
  4. A search then adjusts a few chain settings (gain, tone stack, presence) to bring measurable features closer: band balance, how dense the distortion is, how much sustain.
  5. The agent gets before/after numbers and spectrograms. You A/B it.
- **Limits.** The tonal balance will match well. The feel of the distortion is approximate. Pickups and playing are not matched.
- **Separating the guitar from a full mix** is optional and later. The open separation models have unclear weight licences and a mediocre guitar stem.

### 2b. Bass without a bass

You play the bass line on the guitar's low strings and the app turns it into a bass. This replaces lupe's `bassify` pedal with one "Bass from guitar" block that has three ways of working:

- **Live (so you can hear it while playing):** a low-delay octave-down for single notes. It follows each cycle of the string's vibration, drops it an octave, then shapes it like a bass: fewer high harmonics, a longer and rounder note, bass-pickup filtering, compression. Approximate, but playable with no noticeable lag.
- **Shifted (after you keep the take):** your own audio is moved down an octave offline with the high-quality pitch shifter, then given the same bass shaping. It keeps every detail of how you played.
- **Replayed (after you keep the take):** the app reads your notes, timing, loudness and slides, and a sampled real bass (Growlybass, CC0) plays them. It sounds most like a real bass because it is one, but it follows your playing less exactly.
- You or the agent A/B the shifted and replayed versions per take.
- Test B compares all three blind.

### 3. Drums that sound recorded

- **Why they sound fake today:** the kit is overhead microphones only, it is mixed down to mono, and nothing processes the kit as a whole.
- **Kits** (downloaded on first use into a shared library, not into each project):
  - Rock: Naked Drums. CC-BY 4.0, 16 separate microphone channels, up to 5 loudness layers and 10 alternates per hit, 1.3 GB.
  - Jazz with sticks: Virtuosity Drums (CC0, 6 microphone positions).
  - Brushes: Swirly Drums (CC0). Its microphone layout and suitability are not verified yet.
- **Sampler:** in-house, reading the subset of the SFZ format these kits use (about 35 to 50 keywords). Each microphone becomes a mixer channel (kick, snare top and bottom, toms, hats, overheads, room). Each channel and the drum bus has its own chain, so "punchier kick" and "bigger room" are separate pedals.
- **Realistic playing:** hits are picked near the wanted loudness but never the one just played. Layers crossfade. Hi-hats choke.
- **Human feel, made in code** so it works even with a small sample pack:
  - **Timing:** not random jitter. Each limb drifts slowly and stays related to the others, with a per-drum lean (snare a touch late for a laid-back feel, hats pushing ahead). The amounts per style are measured from the 1,150 real grooves.
  - **Loudness:** accents by position in the bar, ghost notes, alternating strong and weak hands on fast hats, building into fills. Also measured from the real grooves.
  - **Sample variation:** each hit gets a tiny change in pitch, level, start point and brightness. Soft hits are duller, as on a real drum. This hides repeats when a pack has few alternates.
  - **Kit behaviour:** snare wires buzz when the kick or toms hit, cymbal tails overlap instead of cutting off, hi-hat openness is continuous, and every hit leaks a little into the other microphones.
  - **Controls:** Tightness, Dynamics and Feel (behind or ahead of the beat), plus the style.
  - **Check:** take a real drummer's groove, flatten it to a rigid grid, re-humanize it, and compare with the original by numbers and in a blind listen.
- **Grooves:** lupe already has the 1,150 real-drummer grooves. The gaps are finding one and changing it.
  - **Drummer follows you:** the app scores every groove against your phrase (tempo, and how well kick and snare line up with your accents) and starts the best one. Two keys step through the next candidates.
  - **Tap it in:** computer keys for kick, snare and hat, captured and tightened like any other take.
  - **Editing after placing:** each hit keeps its human timing offset and loudness. The grid edits hits without flattening them. One-click changes: half time, double time, hats to ride, simpler, busier, swing, add a fill, play softer.
  - **Agent:** reads and writes patterns as drum-tab text, searches grooves by description.
- **Gap:** the groove set has 341 rock and 101 jazz files but only 2 bossa and no brushes. Jazz and bossa patterns will be written by the agent and saved to your library.

### 4. Capture: the tape

One flow replaces separate record, loop and overdub modes.

- **Tape.** The input is always recorded into a rolling buffer of the last few minutes, stamped with the transport position.
- **Phrases.** The tape is cut where you stop playing. The Tape panel shows the phrases. Unkept ones fade out with age.
- **Keep.** One key keeps the last phrase. Or drag roughly across the tape; the selection snaps to phrase edges, and to bar lines once a tempo exists.
- **Best pass.** When you repeat a phrase, the app compares the passes (steadiness, how well they match each other, clipping) and marks the best one. Keep takes that one.
- **With a beat playing**, each loop cycle is a pass, and kept passes stack as layers. This gives looper-style layering without a looper mode.
- **Without a beat**, the app works out tempo and where bar one is from your playing, then the drummer joins.
- **Retake.** The phrase loops with your earlier take quiet underneath. Every pass is captured and the best is offered.
- **A kept phrase becomes a scratch:** the audio plus what the app read from it (tempo, key, chords, note onsets, notes when it is a single line).

### 4b. The band: styles and suggestions

- The drummer and the bassist each have a **style** and a few options (busier or simpler, follow the kick, octave jumps, walking).
- A style is data, not code: a rhythm template plus rules for choosing notes. Bass styles to start with: steady eighths on the root, root and fifth, walking (chord notes with approach notes), bossa.
- **Suggestions:** the Band panel shows the three styles that best fit the tempo and feel it heard. Two keys step through them while you keep playing.
- The agent can write a new style on request and save it to your library.

### 5. Reading a recording

The agent cannot hear, so the app turns audio into facts and text.

| Fact | Method | Library |
|---|---|---|
| Note onsets | Spectral change peaks | in-house, on `rustfft` |
| Tempo and beats | Onset pattern analysis, plus a small pretrained beat tracker | `beat-this` crate (MIT, about 8 MB model, pure Rust) |
| Key | Pitch-class profile matched to key templates | in-house |
| Chords | Pitch-class profile per beat matched to chord shapes, smoothed | in-house (no mature Rust library exists) |
| Single-line notes (humming, bass, lead) | Pitch tracking | `pyin` crate (MIT) |
| Chord notes | Basic Pitch model (Apache-2.0, 230 KB) | `basic-pitch-rs` (unofficial port) |

- Models run off the audio thread.
- **Risk:** beat tracking on loose solo guitar has no published evidence. Test B measures it on your playing. Fallbacks: halve and double buttons, and tapping along.

### 6. Fixing timing and reusing takes

- **Tighten.** Each detected onset gets a marker that pulls it toward the nearest grid slot by a strength (default about 75%). Short notes are sliced and crossfaded. Sustained notes are stretched between markers.
- **Non-destructive.** The clip stores the markers. A switch returns to as-played. Stretched audio is rendered ahead of time and cached, never inside the live audio callback.
- **Stretch quality** is best between 0.75x and 1.5x. Timing fixes are far inside that.
- **Rebuild from your takes:** slice at onsets, repeat, move, shift pitch, layer with tiny delays for doubles, shift by scale steps for harmonies.
- **Part for you to play:** the agent writes notes, the app shows them as tab with a guide sound, and Retake captures you playing it.

### 7. The song

- **Sections** have a name, length, tempo, meter and key. The arrangement is a list of section copies. Copies are linked, like SuperBrick subbuilds, until you make one unique.
- **Tracks** are shared across the song. **Clips** live inside sections at whole-number ticks (960 per beat). Clip types: audio (with timing markers), notes, drum pattern.
- **Scratches** are clips not yet placed. Placing one in a section reuses its audio and stretches it if the tempos differ.
- **Mixer:** volume, pan, mute, solo, sends to shared room and reverb buses, a drum sub-mixer, a master chain.
- **Project file (`.sj`):** SuperBrick's store. Your recordings and generated blocks live inside it. Large kits and instruments stay in the shared library and are referenced by content hash, with a "collect into project" option for sharing.

### 8. Engine

- Stereo, processed in blocks, one graph for live playback and offline render, so what the agent measures is what you hear.
- The model is compiled into a render plan off the audio thread and handed over without locks (`rtrb`, `basedrop`).
- **Drafts:** two plans exist, with and without drafts. The toggle crossfades between them at matched loudness. Drafts never interrupt playback.
- Every change goes through one `Cmd` type with undo. The GUI and the agent both use it, so the agent can do everything the GUI can by construction. A test checks every `Cmd` is reachable from the agent's edit language.

### 9. What the agent gets (MCP server `sj mcp`)

- `read`: the project as text. Notes as lists, drums as tab, chords per bar.
- `edit`: a batch of commands that become drafts.
- `look`: pictures and numbers for what changed. Before and after spectrograms with bar lines, a difference spectrogram, a timeline strip, drum grid or piano roll, and measurement changes (loudness, punch, band balance, brightness, stereo width).
- `analyze`: onsets against the grid, tempo, key, chords, notes; comparison to a reference song.
- Sound: `search_library`, `get_faust_doc`, `create_block`, `revise_block`, `match_tone`.
- Drums and timing: `search_grooves`, `tighten`, `stretch`, `tune`.
- Transport (immediate, not a draft): play, stop, loop a region, so the agent can cue what it changed.
- `listen` (optional, off by default): sends a short render of your own song to an audio model for a coarse opinion.
- A `music-production` skill for the agent, and the opencode plugin, both ported from SuperBrick's.

### 10. How the agent judges sound

In order of trust:
1. **Correctness checks:** no silence, clipping, NaN or DC; slider at 0 equals the dry sound; the main measurement moves one way across the slider.
2. **Measured targets from your reference song:** loudness, band balance, punch, stereo width.
3. **Pictures:** spectrograms.
4. **Listening model:** Gemini accepts audio but converts it to low-quality mono, and current studies rate audio models as weak on fine production detail. Useful for "bass too loud" or "something is distorting", not for fine tone.
5. **Your ears:** A/B at matched loudness is the final call.

### 11. Vocals

- Chain of generated blocks: de-esser, compressor, EQ, reverb send.
- Tuning: track pitch with `pyin`, pull toward the nearest note of the detected key at a set speed, shift with `signalsmith-stretch`. Its own notes say voice quality is below dedicated single-voice methods, so the WORLD vocoder (BSD) is the fallback to compare.
- Doubles and harmonies from one take.

### 12. Panels

`egui` with `egui_dock`, as SuperBrick. Panels: Tape, Scratchpad, Band, Sound, Song, Agents, Inspector, Sequencer, Mixer. Presets: Jam and Song, one key to switch, and you can save your own. Empty panels say what to do next ("Play something. Space keeps the last phrase.").

### 13. How I test it without you

Testability is built in from the first crate.

- **Simulated guitarist.** The audio input can be fed from a file and the clock can run offline. Test recordings are real guitar and voice with known tempo, chords and notes (GuitarSet, CC BY 4.0 per a secondary source, to confirm), with timing errors added on purpose in known amounts.
- **Scenario scripts.** Whole sessions run headless: play a riff four times with one bad pass, keep, drummer joins, place in a song, agent adds bass, accept, export. Each has numeric pass marks: tempo within 2%, timing error reduced by a set share, best pass correctly chosen, no audio dropouts, time from Keep to looping.
- **Simulated new user.** A debug-only driver lets a script click, type, drag and take screenshots of the real app. A fresh subagent that sees only screenshots is given goals ("capture an idea and make it loop") and I log where it hesitates or goes wrong. This is the same idea as your blind-builder test for LEGO instructions.
- **Simulated agent.** A fresh agent with only the tool descriptions and the skill is given production tasks. Tool errors and retries show where the tool surface is unclear.
- **Loop.** Each phase ends with rounds of: run all three, fix the worst problems, run again, until two rounds in a row pass with no blocking confusion.
- **What this cannot judge:** how it sounds and how it feels to play. Each milestone ends with a 10-minute checklist for you, and only that.

## Licence posture

Probably open source, possibly commercial later. Licences do not limit the tests: use whatever works. Every dependency, sample set and model goes into a ledger (`docs/licences.md`) with its licence. Before any release, each entry that would block the chosen release is replaced by our own implementation. Core audio code (onsets, chords, sampler, humanizer, match EQ) is written in-house from the start.

- The Faust compiler runs as a separate program. Its own licence is unclear in sources (GPL or LGPL); Grame says it does not cover generated code. To read before shipping.
- Faust library code inside a generated block keeps its notice in the block's manifest.
- Would need replacing before a commercial release: Rubber Band, aubio, Chordino (GPL); madmom's models and the jRhodes piano (non-commercial); Demucs weights (unclear). Not used unless nothing else works.
- Attribution needed: Naked Drums, the Groove MIDI Dataset, Salamander Grand Piano (all CC-BY).
- Other free instruments (CC0): Growlybass, Meatbass upright, FreePats organ. No free nylon guitar or Wurlitzer was found.

## Order of work

### Test A: sound (first)

Built as the first crates of the new workspace, so nothing is thrown away.

- `crates/pedal`: Faust to wasm through the `faust` program, the wasmtime host, manifest, host-owned slider, guards. Host blocks: convolver, and the NAM player if time allows.
- `crates/render`: offline render of a drum loop, a recorded dry guitar loop and a chord progression; measurements; before/after spectrograms; correctness checks; loudness compensation.
- Drums use a hand-picked subset of Naked Drums with close, overhead and room channels. The SFZ reader comes later.
- `crates/sj`: minimal MCP server ported from `front.rs` with `get_state`, `search_library`, `get_faust_doc`, `create_block`, `revise_block`, `render_and_measure`, slider and chain tools, `accept`, `reject`.
- `app/`: a small player. Loops play, live guitar runs through the chain, one slider per block, A/B at matched loudness.
- **Experiments:**
  1. Reliability over 20 to 30 prompts: compile rate, repairs needed, share passing checks, seconds from prompt to sound.
  2. Blind direction test: −100, 0, +100 shuffled at matched loudness. Target is clearly above the 45 to 53% in the published work.
  3. Library pieces versus free-form code.
  4. With and without measurement feedback.
  5. Four to six blocks live while moving sliders: CPU, clipping, order effects.
  6. Amp from words ("crunchy British stack") on live guitar.
  7. Tone match to a reference passage (stretch goal).
- **Outcome:** generated blocks become the standard, or the agent is limited to configuring library pieces behind the same slider.

### Test B: capture (second)

- `crates/analyze`: onsets, tempo and beats, key, chords, single-line notes.
- `crates/capture`: tape, phrase cutting, rough selection, best pass, tighten, retake.
- The file-fed input and offline clock from section 13.
- The player gains a Tape panel, a Scratchpad, and the drummer that follows, using lupe's grooves.
- **Pass marks:**
  - tempo right on your own free-played phrases, or the half/double error is one key away
  - you prefer the tightened take to the raw one in a blind A/B most of the time
  - the suggested best pass matches your pick
  - Keep to looping in under a second
  - the drummer's first three candidates include one you would use
  - bass from guitar: you pick which of live, shifted and replayed sounds most like a real bass, blind
  - human drums: a flattened then re-humanized groove is hard to tell from the real drummer's, blind

### Then the rebuild

- **Phase 2, foundation:** `.sj` store, model with sections and ticks, `Cmd` and drafts, the shared engine, `read`/`edit`/`look`, the dock shell with the Agents panel and draft toggle, the UI driver for simulated users.
- **Phase 3, jam surface and drums:** all panels, the SFZ sampler and full kits, the drum mixer, groove editing, tap-in, bass that follows chords, Jam and Song presets.
- **Phase 4, agent music tools:** timeline edits, sections, pattern and part writing, tighten and tune tools, parts for you to play, rebuild from takes, reference songs and `match_tone`, import and export.
- **Phase 5, scratchpad to song:** the agent arranges scratches into sections and fills in bass, keys and background parts as drafts. Vocal chain and tuning.
- **Phase 6, launch:** opencode plugin, the agent skill, DMG, demo video, name.

Each phase gets its own detailed plan and ends with the test loop in section 13.

## Name

Working name `superjam` until you choose. "Supernote" is an existing e-ink tablet brand. Earlier check: SuperBrack is nearly unused, SuperJam collides with a festival event and a live trademark, SuperTrack has a live software trademark.

## Risks, stated plainly

- **Studio quality from an agent that cannot hear is unproven.** The design leans on reference songs, measurements and your A/B. Expect clean and balanced before expecting artistry.
- How well Claude writes Faust is unmeasured. Test A measures it.
- wasm inside the audio callback on Apple Silicon is unmeasured. Test A measures it.
- Tempo detection on loose solo playing is unverified. Test B measures it.
- Tone cloning matches tonal balance, not feel.
- Realistic agent-played guitar parts are weak, which is why "write a part for me to play" exists.
- Jazz and bossa have little open groove data and an unverified brush kit.
- Open vocal tuning may not sound natural.
- Several Rust crates are young ports (`basic-pitch-rs`, `beat-this`, `nam-rs`). Each sits behind a small interface so it can be swapped.

## Verification

- **Tests (`cargo test`):** slider at 0 nulls against dry, guards trip, swaps have no click, slider mapping is monotonic, renders are deterministic, tighten reduces measured timing error on test recordings with known errors.
- **Test A by hand:** start the player, add `sj mcp` to Claude Code, prompt "make the kick punchier", see a draft block with a working slider and a reply with spectrogram and numbers, accept and reject.
- **Test B by hand:** play a riff a few times with no click, press Keep, hear it loop in time with a drummer.
- **Results** for both tests go in `docs/test-results.md` with a go or change-course call.

## First actions on approval

1. Commit lupe's pending work on a branch (I ask first).
2. Create `~/code/superjam` as a new git repo with a Cargo workspace, and move `reports/` and `research_notes/` into its `docs/research/`.
3. `brew install faust` (I ask first), then confirm `faust -lang wasm` produces a module. If not, fall back to Faust's C output compiled to wasm.
4. Start Test A.
