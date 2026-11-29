# Prompt-to-plugin / prompt-to-effect: primary-source verification (as of 19 Nov 2026)

Scope note: this file deepens `commercial_landscape.md` and does not repeat what it already established (Suno help article 13670785 basics, Chaos help page basics, Amorph/ChatDSP/Pluginmaker basics, BIAS X, Reactor, Fukkaudio, Cryo Mix, OneKnob, Waves). "SNIPPET" = only seen as a search-result summary, page not read. "403" = fetch blocked. Pages without a visible date are marked "undated".

---

## 1. Suno Studio 2.0 custom plugin generation

### Takeaway
Feature is called "plugins", built from the Studio Chat bar (beta) via a plan-then-"Build it" flow, and plugins have real knobs, presets, automation and MIDI Learn. No technical disclosure found about the implementation (code vs module graph), and no independent hands-on test was found; all detailed walkthroughs are derived from Suno's own demos. The one documented failure is an inverted width knob in Suno's own demo.

### Cited Findings
- Launch post (13 Aug 2026, by the Studio PM) introduces Studio 2.0 and the chat bar (labelled beta) and describes creating your own plugins from scratch via chat. It gives no implementation detail. — [Suno blog: Introducing Studio 2.0](https://suno.com/blog/studio-2); release notes, same date, also no technical detail — [Suno release notes](https://suno.com/release-notes/studio-2)
- Studio Chat help article (undated, "Edited" only): chat can read the project, edit tracks/clips, compose MIDI, make alternate takes, build effects and ask clarifying questions with tappable answers; it uses the same operations as manual edits and every change is undoable (Cmd+Z); an **Add to track** button appears when an effect is built; longer plugin builds continue in the background; conversation history persists per project. — [Suno help: Studio Chat](https://help.suno.com/en/articles/13670721)
- Plugin help article (undated): section "Design your own plugins"; example prompts "a warm tape delay that wobbles slightly" and "a filter that opens up on loud drum hits". — [Suno help: Audio Effects and Plugins in Suno Studio](https://help.suno.com/en/articles/13670785)
- Flow as described by a third-party tutorial (19 Aug 2026; derived from Suno's announcement/help/launch video, NOT the author's own testing): open chat (Enter or sparkles icon); prompt naming effect, sonic goal and controls; Studio proposes a build plan (signal chain plus what each knob does); click "Build it"; Studio names the plugin and puts it in My Plugins; drag onto a track; iterate in chat (revisions update the existing plugin). Plugins support presets, automation, MIDI Learn; Option-click on a knob types an exact value. — [aimusicpreneur: how to create plugins in Suno Studio](https://www.aimusicpreneur.com/ai-tools-news/how-to-create-plugins-in-suno-studio/)
- Generated-plugin shape in the launch demo: "Rotor Glow" had 4 knobs (speed, depth, warmth, mix) plus a slow/fast toggle; a stereo doubler + saturation had 4 knobs (width, warmth, mix, crunch). — [aimusicpreneur, 19 Aug 2026](https://www.aimusicpreneur.com/ai-tools-news/how-to-create-plugins-in-suno-studio/)
- Documented failure: in Suno's own launch video the chat-built stereo doubler's width control shipped reversed (0% wide, 100% mono); the tutorial author advises testing knobs at extremes and calls the feature "beta-grade". Secondhand (from a video), not verified against the video itself. — [aimusicpreneur, 19 Aug 2026](https://www.aimusicpreneur.com/ai-tools-news/how-to-create-plugins-in-suno-studio/); same detail repeated at [aimusicpreneur, 14 Aug 2026](https://www.aimusicpreneur.com/ai-tools-news/suno-studio-2-0-midi-chat-bar-custom-plugins/), which also states the author's details come from Suno's announcement/help centre/launch walkthrough, not own tests.
- Limits: no VST/AU support (plugins live in the account, no export); no pitch/vocal tuning plugin; free at launch with a possible credit system later; Premier subscribers only ($24/mo per Gearnews); needs desktop/laptop/tablet with SIMD CPU and 4 GB RAM. — [aimusicpreneur, 14 Aug 2026](https://www.aimusicpreneur.com/ai-tools-news/suno-studio-2-0-midi-chat-bar-custom-plugins/); [Gearnews, 14 Aug 2026](https://www.gearnews.com/suno-studio-2-0-ai-tech/)
- Gearnews (14 Aug 2026, Marcus Schmahl) calls it "vibe-coding" effects; author is sceptical that typing into a chat bar is the same creative act. Opinion piece, no hands-on plugin test reported. — [Gearnews](https://www.gearnews.com/suno-studio-2-0-ai-tech/)
- Sharing: stated intent only (users sharing/trading plugins "someday"), not shipped. SNIPPET (search summary of tutorial) — [aimusicpreneur](https://www.aimusicpreneur.com/ai-tools-news/how-to-create-plugins-in-suno-studio/)
- A MusicTech review of Suno Studio (rated 6/10, "technically still in Beta", Safari bugs) exists but covers the DAW, not plugin generation; SNIPPET only (page 403) — [MusicTech review](https://musictech.com/reviews/digital-audio-workstations/suno-studio-review/)
- Video "Creating plugins in Suno Studio 2.0" exists; page fetch returned no transcript or description, so content is unverified. — [YouTube](https://www.youtube.com/watch?v=lGvyrEkZ6ZU)
- Other launch coverage exists as SNIPPETS only: [Billboard](https://www.billboard.com/pro/ai-music-company-suno-launches-daw-rival-logic-ableton/), [Digital Music News, 13 Aug 2026](https://www.digitalmusicnews.com/2026/08/13/suno-is-getting-closer-to-an-actual-daw-with-studio-2-0/). The product manager's remark about hearing a knob change in real time is from the launch post as summarised in search; the post itself was read in an earlier pass.
- Job listings: Suno posts Studio engineering roles (DSP/JUCE "a plus", a song-creation-agent backend role calling "audio tools"). No listing mentions plugin generation, Faust, Cmajor, WebAudio or WavTool. SNIPPET (search summary) — [Suno careers](https://suno.com/careers); example [Software Engineer, Digital Audio Workstation (Studio)](https://resumegeni.com/jobs/software-engineer-digital-audio-workstation-studio-suno-0a60b400b6)

### Inferences
- Because Studio runs in the browser (SIMD CPU requirement, Safari/Chrome notes) and the plan step lists "signal chain", the artefact is probably a chain/graph of DSP blocks executed in-browser; whether it is generated code or parameters on fixed modules is NOT disclosed. Treat as unknown.
- The inverted-knob failure suggests the AI chooses and wires the knobs itself (user does not define the mapping), and that no automated check of direction/extremes exists. Inference only.
- Controls are small in number (4 knobs + 1 toggle in both demos), chosen by the AI in the plan step; whether users can rename/remap them is not documented.

### Gaps
- Official feature name beyond "plugins"/"Design your own plugins": nothing more found.
- Implementation (code gen vs module graph), WavTool engine relation, engineering blog, interviews: not found.
- Real-time vs rendered: launch post/PM statement implies real-time knob response, but whether plugins can process live input (vs tracks only) is not documented anywhere read.
- Independent hands-on tests, Reddit/KVR/Gearspace threads: none found (two searches). Rename/remap of controls: not found.

---

## 2. Chaos Audio AI FX Builder (Stratus)

### Takeaway
Confirmed from the vendor blog: the AI writes FAUST, iterating up to 15 times to debug; a separate NAM-to-Faust route handles amp/pedal prompts; the full web builder has a Faust code editor and control customisation. Knob naming/count by the AI is not disclosed in the blog (help page says up to 10 knobs per earlier notes). Independent reports are thin and mixed.

### Cited Findings
- Launch blog (13 Mar 2026): AI writes a new FAUST algorithm and iterates up to 15 times to debug/refine; "NAM to FAUST" pipeline finds a matching NAM model via TONE3000, converts to Faust, then applies requested changes; full builder at build.chaosaudio.com has a Faust code editor and "Control customization". Example prompts: warm tape delay with subtle modulation; gritty fuzz that cleans up when rolling back the volume knob; tremolo/phaser responding to playing dynamics; Dumble-style overdrive with more mids and tighter lows. — [Chaos Audio blog](https://chaosaudio.com/blogs/whats-new/introducing-ai-fx-builder-create-any-effect-you-can-imagine)
- Blog states 30 free builds/month for Stratus owners. Conflicts with the 115 free builds on the undated help page noted in the earlier file. App Store listing also says 30 free builds/month (SNIPPET). Paid tiers $9.99/mo for 20 builds and $29.99/mo for 80 (SNIPPET from Guitar.com, page 403). — [Chaos blog](https://chaosaudio.com/blogs/whats-new/introducing-ai-fx-builder-create-any-effect-you-can-imagine); [App Store listing](https://apps.apple.com/us/app/chaos-audio/id1522790206)
- Help article flow (undated): Pedalboard tab, Add Effect, "Create My Own Effect", describe, "Generate Effect"; result lands in My Created Effects; Get then Install over Bluetooth to the pedal; for complex effects refine in Advanced mode. Who names the knobs is not stated. — [Chaos help: AI FX Builder](https://app.commslayer.com/hc/support-center/articles/1782866713-ai-fx-builder)
- User sentiment: a TalkBass poster (April 2026) called AI creation "cool, but imo mostly useless in a practical setting", said getting a desired sound took longer than dialling manually, and objected to the paywall (15 free prompts at the time); a LinkedMusicians user said they had used it daily for months. SNIPPET only (TalkBass page 403) — [TalkBass thread](https://www.talkbass.com/threads/npd-chaos-audio-stratus-ai-fx-pedal-yes-the-one-that%E2%80%99s-been-all-over-your-social-media-feeds.1686123/); [LinkedMusicians](https://linkedmusicians.com/forums/topic/chaos-audio-%E2%9C%A8-your-ideas-are-now-effects-ai-fx-builder-is-here/)
- Guitar.com Stratus review reports lag with more than two effects running (general, not about the AI builder). SNIPPET — [Guitar.com review](https://guitar.com/reviews/effects-pedal/hands-on-chaos-audio-stratus-review/)

### Inferences
- The 15-iteration debug loop is a compile-and-repair loop (compile errors fed back), consistent with Faust's own recommended workflow in section 4.
- The two different free-build numbers likely reflect pricing changes over time; the undated help page cannot be ordered against the March blog.

### Gaps
- Knob count/naming by AI, CPU limit handling on the pedal, clipping guards, failed-build behaviour: not disclosed in anything read.
- Whether users can see/edit code in the app (vs only on build.chaosaudio.com): the blog says the full builder has a Faust editor; the app flow is not confirmed.
- No independent hands-on review of the AI builder found; only forum snippets.

---

## 3. Other prompt-to-plugin tools

### Takeaway
Many exist; the DSP target differs (Faust JIT, Cmajor, C++ to WASM, C++/JUCE, Max). The best-documented compile-and-test loops are in open-source Incant Audio (Faust, compiler errors fed back up to 3 times, offline render oracle) and in Audio Plugin Coder (validation gates). Nearly all press coverage is not hands-on; the only genuinely hands-on piece (Amorph) reports a painful error loop.

### Cited Findings
**Amorph (Artists in DSP)**
- Hands-on review (5 Mar 2026): flow is describe in the LAB box, "Copy AI Prompt", paste into an external chatbot, paste code back, COMPILE, paste errors back to chatbot; up to four parameters exposed; Gemini free tier fell into "a loop of errors", even with Pro "a lot of back-and-forth"; instrument sounded "pretty digital"; no built-in LLM. — [We Rave You review](https://weraveyou.com/2026/03/amorph-review-build-your-own-plugins-with-ai/)
- v0.9.9 beta (3 Apr 2026) added custom UI engine, MIDI variant, The Hub, sample-accurate MIDI. — [Rekkerd](https://rekkerd.org/amorph-text-to-dsp-plugin-gets-custom-user-interfaces-midi-plugin-generation/)
- MusicRadar (26 Jun 2026): prompt becomes a "pre-optimized payload" pasted into an AI agent and back; in-plugin agent with user's own API key planned; this article does not name the language. Cmajor is named in search summaries (open-beta launch coverage: [Rekkerd launch](https://rekkerd.org/artists-in-dsp-launches-amorph-free-text-to-dsp-plugin-open-beta/), SNIPPET). — [MusicRadar roundup](https://www.musicradar.com/music-tech/we-strongly-believe-that-in-the-coming-years-writing-code-manually-wont-be-a-thing-what-will-be-left-is-the-fun-stuff-inside-the-new-wave-of-ai-tools-turning-prompts-into-plugins)
- Correction to the brief's "LLM writes Cmajor compiled inside a plugin": true only in the manual copy/paste sense; no built-in LLM as of Mar-Jun 2026.

**ChatDSP (Max for Live)**
- Three versions (synth, audio effect, MIDI effect); prompts go to Anthropic/OpenAI via user's account; up to 48 parameters; follow-ups refine; presets; creator says output "doesn't do as good as we do (yet at least)". Generated language not stated; no hands-on test. — [MusicRadar, 17 Mar 2026](https://www.musicradar.com/music-tech/of-course-i-knew-this-device-would-be-controversial-chatdsp-generates-instruments-and-effects-in-max-for-live-from-text-prompts-but-now-even-its-creator-is-asking-if-he-should-take-it-down)
- MusicRadar roundup: setup (credits, API key) is hardest, then "things work as advertised"; effects get a dry/wet mix; $10; needs Live Suite. — [MusicRadar, 26 Jun 2026](https://www.musicradar.com/music-tech/ai-prompt-plugins)

**Pluginmaker.ai**
- Pricing page (undated): free 50 one-time credits, browser preview; Hobby $30/mo (VST3/AU export); Pro $100/mo plus 25% revenue; top-ups $1/100 credits. Page does not state the DSP language; the FAQ lists "Can I export the Faust DSP code?" (answer not rendered), which suggests Faust but is unconfirmed. Faust's own LLM page lists pluginmaker.ai as a project using LLMs with Faust. — [Pluginmaker pricing](https://www.pluginmaker.ai/pricing); [Faust LLM page](https://faustdoc.grame.fr/manual/llm/)
- MusicRadar: browser tool, test with MIDI/on-screen keyboard/sequencer, iterate, beta, 10% marketplace cut; not tested by the author. — [MusicRadar roundup](https://www.musicradar.com/music-tech/ai-prompt-plugins)

**Sonorie (new find)**
- 8 Sep 2026: chat to plugin; writes C++ DSP, compiles to WebAssembly for in-browser audition, exports VST3/AU/CLAP; in-house models S1/S1 Pro/S1 Mini; $19.99/mo, no free tier; revisions edit existing DSP; article is based on company description, no hands-on testing reported; a search summary says one review found the marketplace empty on launch day (SNIPPET). — [We Rave You, 8 Sep 2026](https://weraveyou.com/2026/09/sonorie-ai-generated-audio-plugins-vst3/)

**Incant Audio (open source, new find)**
- README (fetched 19 Nov 2026): prompt to Faust DSL via LLM (Gemini/Groq/OpenRouter/Ollama/Claude), compiled with libfaust/LLVM JIT in a JUCE VST3 host, hot-swapped without dropouts; compiler stderr fed back for up to 3 repair retries; fixed 64-slot parameter pool mapped to physical units; code inspector and "Refine" toggle preserve parameter settings; offline render oracle test checks NaN/DC/runaway gain. Licence: Proprietary (README badge; GitHub API earlier gave NOASSERTION). Own known limitation: a generated noise gate compiled but rendered silence (threshold converted from dB twice), "compile success alone does not establish audible output". — [Losera/incant-audio](https://github.com/Losera/incant-audio)

**Audio Plugin Coder (APC)**
- Repo (fetched 19 Nov 2026): MIT, JUCE C++ vibe-coding framework for coding agents; phases dream/plan/design/impl/ship; `apc audio` validation gates (pluginval, clap-validator, null/block-size tests, NaN/denormal, CPU bench, realtime-safety scan). Developer workflow, not end-user text-to-effect. — [Noizefield/audio-plugin-coder](https://github.com/Noizefield/audio-plugin-coder)

**Polyend Endless (new find; hardware)**
- Playground (beta) turns a description into an effect file loaded over USB-C; announced 23 Jan 2026; $299; Polyend avoids the word "AI". — [MusicRadar, 23 Jan 2026](https://www.musicradar.com/music-tech/if-you-can-describe-the-effect-you-can-make-your-own-polyend-endless-is-a-customisable-stompbox-with-a-text-to-effect-generator)
- 20 Mar 2026: several agents; first search Polyend's DSP library, then chain existing effects, only then generate DSP code from scratch; offers three effect options each with suggested parameters assigned to knobs/switches, user picks one and requests changes; vague adjectives ("glitchy") work poorly; "expect weird things to happen"; 2,000 free tokens ~10-15 patches, ~$20 per 2,000 more. The C++ language for generated code comes from a search summary (SNIPPET) and the hand-written SDK. (The Jan article says $20 in tokens included, simple delay $1-2, complex looper up to $5.) — [MusicRadar, 20 Mar 2026](https://www.musicradar.com/music-tech/we-hate-ai-slop-we-dont-want-the-fun-to-be-taken-out-of-music-making-we-tried-to-vibe-code-a-custom-looper-pedal-with-polyend-endless-heres-what-happened)
- Hardware: 5 physical controls, one fixed bypass, four user-assignable (left footswitch + 3 rotaries); 720 MHz Cortex-M7, 48 kHz. — [MusicRadar, 23 Jan 2026](https://www.musicradar.com/music-tech/if-you-can-describe-the-effect-you-can-make-your-own-polyend-endless-is-a-customisable-stompbox-with-a-text-to-effect-generator)
- Reviews exist (Guitar World, Gearnews 3.4/5, Synthanatomy) as SNIPPETS only — [Guitar World](https://www.guitarworld.com/gear/effects-pedals/polyend-endless-review), [Synthanatomy, Jan 2026](https://synthanatomy.com/2026/01/polyend-endless-prompt-or-code-your-favorite-fx-pedal.html)

**Open projects seen via the Faust LLM page / README**
- MAGDA (magda-core, GPL-3.0): open-source DAW; AI chat generates and executes a custom DSL in-app (BYOAK); 16 macro knobs per device/rack; chat generates DAW commands, not DSP. — [magda-core README](https://github.com/Conceptual-Machines/magda-core)
- faustcode (MIT): browser Faust workbench with an optional MCP bridge, live scope/spectrum. — [orlarey/faustcode](https://github.com/orlarey/faustcode)
- Pulp, faustwave.io, radium.dog, kageproduction.com: listed on the Faust LLM page; not examined. — [Faust LLM page](https://faustdoc.grame.fr/manual/llm/)

### Inferences
- Faust is the most common target for compile-and-test loops (Chaos, Incant, probably Pluginmaker); Cmajor/C++ appear in Amorph/Sonorie; Max in ChatDSP.
- Polyend's "search library, then chain, then generate" tiering is the closest disclosed design to a hybrid of fixed modules and generated code.

### Gaps
- Pluginmaker's DSP language and test loop: not confirmed from a primary page. ChatDSP's generated format: not stated. Sonorie/Pluginmaker quality: no hands-on reports found. Reddit/KVR threads (KVR thread for Amorph: [KVR](https://www.kvraudio.com/forum/viewtopic.php?p=9224107)) were SNIPPET only.
- Other "vibe-coded plugin" items seen only as search titles, not verified: MaxPy Studio ([Cycling74 forum](https://cycling74.com/forums/maxpy-studio-generate-max-for-live-devices-from-prompts)), vroomai/vst, Mozart AI Studio.

---

## 4. Faust MCP servers and Faust's page on LLMs

### Takeaway
Faust's own page prescribes a generate-compile-inspect-measure-audition-correct loop and lists concrete LLM failure modes. At least four MCP/tool repos exist; the most complete audio-analysis surface is sletz/faust-mcp (RMS/peak/NaN/clipping plus spectral features in the DawDreamer variant).

### Cited Findings
**Faust page (undated page, fetched 19 Nov 2026)** — [faustdoc LLM page](https://faustdoc.grame.fr/manual/llm/)
- Workflow: prompt, generated Faust, compile, inspect JSON/SVG, listen/measure, targeted correction, repeat.
- Give constraints: I/O counts, control names and ranges, stdfaust.lib import, MIDI/polyphony, readability vs optimisation. Ask for minimal edits (keep UI paths and ranges).
- Verify: compile to C++, JSON, SVG; check arity, UI ranges, silence, clipping, NaNs, runaway feedback, extreme parameter values, CPU cost. Feed compiler errors back; use retrieved library docs and exact signatures; ask the model to explain the graph with the five composition operators and compare with the block diagram.
- Key quotes: "Generated DSP code must still be compiled, inspected, measured, and auditioned." and "Current LLMs also have less Faust training data than Python, JavaScript, or C++."
- Failure modes: missing `import("stdfaust.lib");`; invented library names or wrong arity; wrong I/O counts; misused `: , <: :> ~`; wrong delay/feedback topology; unsafe UI ranges/defaults; code that compiles but clips, self-oscillates, denormalises or is silent; argument-order/unit errors. Syntax traps: `~` adds an implicit one-sample delay (N-sample loop needs `@(N-1)`); `-(x)` as an argument is a section not negation (write `0 - x`); `waveform{}` carries its own size so `rdtable` takes no n.
- Tooling listed: llms.txt at https://faustlibraries.grame.fr/llms.txt, doc-index make targets and scripts/faust_doc_api.py, a `/faust` Claude Code skill by Julius O. Smith, MCP tools (syntax check, compile, start audio, list/set params, audio metrics, library doc search), faustbrowser-mcp, faustcode. Projects using LLMs with Faust: Chaos Audio AI FX Builder, pluginmaker.ai, magda.land, Pulp, incant-audio, faustwave.io, radium.dog, kageproduction.com.

**Repositories (GitHub metadata fetched 19 Nov 2026)**

| Repo | Author | Licence | Stars | Created | Last push |
|---|---|---|---|---|---|
| [sletz/faust-mcp](https://github.com/sletz/faust-mcp) | sletz | none reported | 13 | 31 Dec 2025 | 19 Jan 2026 |
| [grame-cncm/faustbrowser-mcp](https://github.com/grame-cncm/faustbrowser-mcp) | grame-cncm | NOASSERTION (Licence.txt present) | 25 | 13 Jan 2026 | 6 Mar 2026 |
| [orlarey/mcpfaustdocker](https://github.com/orlarey/mcpfaustdocker) | orlarey | MIT | 0 | 12 Aug 2025 | 12 Jan 2026 |
| [orlarey/faustcode](https://github.com/orlarey/faustcode) | orlarey | MIT | 1 | 28 May 2026 | 18 Nov 2026 |

- sletz/faust-mcp has four servers. `faust_server.py`: CLI + g++ pipeline, tool `compile_and_analyze(faust_code)`, renders 2 s at 44.1 kHz, returns status, max_amplitude, rms, is_silent (max amp below 0.0001), 60-char waveform_ascii, num_outputs and per-channel metrics. `faust_server_daw.py`: DawDreamer offline render with optional input_source (none/sine/noise/file), returns dc_offset, zero_crossing_rate, crest_factor, clipping_ratio, spectral centroid/bandwidth/rolloff/flatness/flux. `faust_node_server.py`: real-time via node-web-audio-api + Faust WASM. `faust_browser_server.py`: browser runtime proxy. Real-time tool set: compile_and_start, compile, start, check_syntax, get_status, get_params, get_dsp_json, get_param(_values), set_param(_values), get_audio_metrics, save/load_wasm_module, MIDI tools, stop, destroy. `get_audio_metrics` returns input/output RMS and peak per channel, a `hasNaN` flag, `[probe:N]` values from debug.lib, optional scope/spectrum; linear meters where >1.0 means clipping; schema `faust-mcp-rt/1`. — [sletz/faust-mcp](https://github.com/sletz/faust-mcp)
- faustbrowser-mcp: similar tools plus `search_faust_lib`, `get_faust_symbol`, `list_faust_module`, `get_faust_examples`, `explain_faust_symbol_for_goal`; Python proxy with browser UI at 127.0.0.1:8010, audio in the browser, local trusted use. — [grame-cncm/faustbrowser-mcp](https://github.com/grame-cncm/faustbrowser-mcp)
- mcpfaustdocker tools: FaustVersionTool, FaustCompileTool (returns C++), FaustSVGTool (block diagram), FaustSpectrogramTool (mel spectrogram PNG; DSP must expose gate/freq/gain), FaustHelpTool. — [orlarey/mcpfaustdocker](https://github.com/orlarey/mcpfaustdocker)

### Inferences
- The sletz/faust-mcp metric set (silence, clip, NaN, RMS/peak, DC, centroid) closely mirrors the Faust page's verification checklist, so these servers operationalise it. Metrics are descriptive: none compares output against an intent such as "juicier".

### Gaps
- Activity beyond last-push dates, issues and real-world usage reports not examined. Licence of sletz/faust-mcp: none reported by API (treat as all rights reserved unless a file says otherwise).

---

## 5. Chain-assembling tools for comparison

### Takeaway
These tools pick and configure existing effects; none was found that exposes a single semantic "amount" macro for the whole result. Playhead exposes AI-chosen named macro knobs (e.g. Mojo, Thump, Bite, Trim), which is the closest.

### Cited Findings
- Playhead (13 Oct 2026, based on vendor/demo, author did not test): text description plus analysis of your stem builds a "Treatment" (a chain of its own DSP effects); says it does not generate audio with AI; three control levels: macro knobs on top, every DSP parameter, and the chain itself; demo macros Mojo/Thump/Bite/Trim; $16/mo, macOS public beta. — [aimusicpreneur](https://www.aimusicpreneur.com/ai-tools-news/playhead-ai-plugin-text-prompt-effects-chain-daw/)
- Meaw:Chain (Safari Audio, 10 Jun 2026): text and/or recorded audio describe what you want; builds a chain from plugins you own after scanning your plugin folder; powered by Safari's own "Meaw model"; no macro/amount control or control list mentioned; $59.99 intro, VST3/AU/AAX. — [Rekkerd](https://rekkerd.org/safari-audio-releases-meawchain-ai-powered-chain-builder-plugin/). (Gearnews page I tried was about the separate Meaw:Assist chat product, not Chain. — [Gearnews](https://www.gearnews.com/?p=246421))
- Splice Create / Rheo (5 Nov 2026 beta, Mac): chat or voice acts in the DAW (search sounds, MIDI, synth patches, arrangements, "polish your mix with EQ and compression"); Point and Assist modes; cannot access third-party plugins; Rheo units $10 per 1,000; article does not say whether it builds effect chains and mentions no macro/amount sliders. Reviewer: sliced and reversed a vocal loop "nailed it on the first try". — [MusicRadar, 5 Nov 2026](https://www.musicradar.com/music-tech/splices-new-ai-daw-feels-like-a-cheat-code-for-music-production-but-it-left-us-with-one-big-question)
- BIAS X: AI assistant builds an amp/cab/effects chain from a text prompt, follow-up prompts adjust, blocks editable afterwards; one user review reports poor memory between prompts and that a fizz problem could not be fixed by uploading a sample. SNIPPET. — [Guitar.com hands-on feature](https://guitar.com/features/i-tried-using-an-ai-powered-amp-and-effects-suite-to-create-my-guitar-sound-for-me-heres-what-happened/); [Rekkerd review](https://rekkerd.org/review-bias-x-ai-powered-guitar-tone-creation-platform-by-positive-grid/)
- BandLab AI Fx Preset Generator help page returned 403; not verified beyond the earlier file. Cryo Mix Nova: not re-checked this pass.

### Inferences
- The disclosed pattern is: LLM or proprietary model selects modules and settings; the user then refines with per-parameter controls. The exceptions are Playhead's AI-labelled macros and Polyend's per-patch knob assignment.

### Gaps
- Internal text-to-chain mechanics (LLM vs classifier) are undisclosed for Meaw, Playhead, Rheo and BIAS X beyond marketing statements.

---

## 6. Any AI effect deliberately reduced to ONE (bipolar) semantic strength control?

### Takeaway
Not found. No shipping product or open-source project was found in which the generated effect is deliberately limited to a single semantic strength slider, bipolar or otherwise.

### Cited Findings
- Closest: Suno plugins have about 4 knobs plus a toggle chosen by the AI (demos) — [aimusicpreneur](https://www.aimusicpreneur.com/ai-tools-news/how-to-create-plugins-in-suno-studio/); Playhead has several named macros — [aimusicpreneur](https://www.aimusicpreneur.com/ai-tools-news/playhead-ai-plugin-text-prompt-effects-chain-daw/); Amorph up to four parameters — [We Rave You](https://weraveyou.com/2026/03/amorph-review-build-your-own-plugins-with-ai/); ChatDSP up to 48 plus dry/wet — [MusicRadar](https://www.musicradar.com/music-tech/ai-prompt-plugins); Chaos up to 10 knobs (earlier file); Polyend 4 assignable controls — [MusicRadar](https://www.musicradar.com/music-tech/if-you-can-describe-the-effect-you-can-make-your-own-polyend-endless-is-a-customisable-stompbox-with-a-text-to-effect-generator).
- MusicRadar's roundup explicitly found no one-knob/macro control in ChatDSP, Amorph or Pluginmaker. — [MusicRadar, 26 Jun 2026](https://www.musicradar.com/music-tech/ai-prompt-plugins)
- A broad search on "single macro slider / one knob AI-generated effect" returned only text-to-sound-effect generators, nothing relevant. — search 19 Nov 2026 (no single URL)

### Inferences
- The single-bipolar-slider idea appears unoccupied in what was found, though absence in search is not proof (hobby projects and unindexed pages may exist).

### Gaps
- Not searched exhaustively: GitHub topic searches for single-parameter generated effects; academic work is covered in other notes.

---

Source-quality notes: most press coverage (aimusicpreneur, We Rave You on Sonorie, MusicRadar roundups, Rekkerd) restates vendor material; only the Amorph review and the Incant/APC READMEs report actual tool behaviour or known failures. One fetched MusicRadar page contained text addressed to the summariser asking for a formatted extract; it was ignored as page content.
