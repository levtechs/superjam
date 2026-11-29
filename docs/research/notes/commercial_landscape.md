# Commercial and open-source product landscape: text-to-tone, one-knob/macro effects, AI mixing assistants (as of Nov 2026)

Research date: 19 Nov 2026. Dates in each bullet are the date of the source. "Snippet" = only search-result text was seen, page not fetched. "403" = page blocked, content not read.

## 1. Text-to-guitar-tone products (BIAS X, Spark, Reactor, Fukkaudio, Chaos Audio, others)

### Takeaway
Text-to-tone for guitar is shipping: Positive Grid (BIAS X plugin, Reactor amp), Fukkaudio (browser) and Chaos Audio (AI FX Builder) all take a text prompt. Most pick modules and settings from a fixed library of modelled amps/pedals; Chaos Audio is the exception and generates DSP code. Reviewers say broad prompts work and precise or iterative prompts are hit-and-miss.

### Cited Findings
**Positive Grid BIAS X (plugin; launched ~Sep 2025)**
- Modes: text-to-tone and music-to-tone (upload audio clip), with chat follow-ups ("more compression", "less chorus"). Price $149 ($99 upgrade); library of 33 amps, 25 cabs, 63 effects; VST3/AU/AAX — [Guitar World review, 23 Sep 2025](https://www.guitarworld.com/gear/plugins-apps/positive-grid-bias-x); [Guitar World launch](https://www.guitarworld.com/gear/plugins-apps/positive-grid-bias-x-launch)
- Guitar World (4/5): marketed as the "first fully generative guitar tone design software powered by agentic AI". A "djent" prompt initially missed the mark and was fixed with "tighter" follow-ups. Cons: fewer models than the old BIAS, no component-level tweaking — [Guitar World review](https://www.guitarworld.com/gear/plugins-apps/positive-grid-bias-x)
- Gearnews (3.8/5, 23 Sep 2025): AI "trained on over a million guitar sounds" (stated in the article, not independently verified); requires internet for AI; audio clip 10 s to 15 min — [Gearnews](https://www.gearnews.com/?p=230689)
- MusicRadar hands-on (undated): "smooth, driven hard rock tone" returned a Marshall-style amp + overdrive + reverb, close to intent. "Creepy ethereal clean" was thin with too much reverb until follow-ups. Asking for darker/lower gain only partly worked (EQ darkened but gain stayed high until the author turned down the overdrive volume himself). Music-to-tone's first three options lacked mid character. Chain = amp, cab (4 mics + IR), overdrive pedals, EQ, compressor, reverb, delay, mod — [MusicRadar](https://www.musicradar.com/guitars/guitar-plugins/project_bias_x)
- Under the hood: Positive Grid says "agentic AI"; the observable output is a chain of its own modelled amp/cab/pedal modules with settings chosen, i.e. selection+parameterisation of fixed modules. No architecture disclosure found. Sources: above. SOS news page and Rekkerd v1.2 page seen as snippet only — [SOS](https://www.soundonsound.com/news/project-bias-x-positive-grid), [Rekkerd](https://rekkerd.org/positive-grid-updates-bias-x-guitar-tone-platform-to-v1-2/)

**Positive Grid Reactor (hardware amp, 2026) and Spark**
- SOS review (Aug 2026): "Amp Intelligence" takes text, image or audio prompts in Creator Hub, ~1 min, offers a few rig options. Reviewer believes servers choose modules and settings (his belief, not vendor-confirmed). Known tones are "cover band" quality; obscure references get the vibe, not exact effects. A request for six Metal Zones in series failed because there is only one Drive slot (a fixed-slot signal chain limits what the AI can express). Audio prompts with full mixes are inaccurate. Rigs are fully editable; a follow-up prompt removed a chorus. Price £299/£379 (US $349/$449) — [SOS Reactor review](https://www.soundonsound.com/reviews/positive-grid-reactor)
- MusicRadar (Daryl Robertson, 2 Jun 2026): sounds 4/5, usability 3/5. Song prompts most consistent; photo prompts hit-and-miss (one invented a fictional signature model); "relaxing waterfall" text prompt returned three clean ambient amps that fit. "Describe it" and "fix" features are "magic" when they work and frustrating when they miss — [MusicRadar Reactor review](https://www.musicradar.com/guitars/guitar-amps/positive-grid-reactor-review)
- Spark AI / Spark 2 (Smart Jam backing generation, ToneCloud >100k presets): snippet-level only — [Premier Guitar](https://www.premierguitar.com/news/positive-grid-spark-2). Not verified in depth.

**Fukkaudio (browser app, launched ~Apr 2026)**
- Text to amp/FX/IR chain in browser, 3 knobs after generation, free trial, Pro from EUR 6.90/month, "Surprise Me" — [MusicRadar, 21 Apr 2026](https://www.musicradar.com/guitars/fukkaudio-web-app-guitar-rig-modeller)

**Chaos Audio AI FX Builder (Stratus pedal ecosystem) — generates new effects as code**
- Vendor docs: user types a description; "Our AI system writes custom code to match your prompt"; AI creates custom parameters, "up to 10 knobs"; results saved under My Created Effects (private to account); view/edit generated Faust/DSP code in Advanced mode at build.chaosaudio.com; can chain AI effects with Chaos effects, third-party plugins, NAM models, IRs; 115 free builds per Stratus owner — [Chaos Audio help](https://app.commslayer.com/hc/support-center/articles/1782866713-ai-fx-builder)
- Pricing in launch coverage: $9.99/month for 20 builds, $29.99/month for 80 builds; users get access to the Faust code — [Guitar.com (via search summary; page itself returned 403)](https://guitar.com/news/gear-news/chaos-audio-ai-fx-builder/)
- TONE3000 listing says it generates Faust DSP code compiled in minutes, and for amp/gain prompts searches TONE3000 for a best-matching NAM capture as tonal reference, modelling it in Faust — [TONE3000 blog (search summary)](https://www.tone3000.com/blog/chaos-audio-stratus-nimbus-nam-a2); [Faust-and-Chaos PDF, 2024](https://faust.grame.fr/community/ifc/2024/Faust_and_Chaos.pdf)
- I found no independent hands-on review or forum sentiment for the AI FX Builder (searches returned launch coverage only).

**Line 6 / others**
- Third-party custom GPT "Amazing Line 6 Helix Preset Creator" generates .hlx preset files from descriptions; the poster calls it a beta starting point, one post, no replies, year inferred 2026 — [Line 6 forum](https://line6.com/support/topic/71883-finally-%E2%80%94-ai-that-builds-actual-helix-hlx-files/)
- Neural DSP, IK TONEX, Fender Tone Master Pro, Kemper, Boss Tone Studio: searches found no text-to-tone feature. Neural DSP/TONEX/NAM/Kemper "AI" = capture/modelling of existing amps, not text prompting — [Neural DSP tech](https://neuraldsp.com/news/neural-dsp-amplifier-modeling-technology); [Fender Tone Master Pro (GW)](https://www.guitarworld.com/news/fender-tone-master-pro). NAM A2 architecture became standard on TONE3000 in Jun 2026 — [TONE3000](https://www.tone3000.com/blog/a2-next-generation-neural-amp-modeler)
- Tonelib, "ToneGPT"-type named apps, Fender Studio: not found/not researched. Do not treat as verified.

### Inferences
- BIAS X/Reactor/Fukkaudio = "LLM/agent picks among fixed modelled modules + sets parameters"; this is the dominant pattern and matches the requester's "choose settings on fixed modules" design. Failure modes to expect: interpretation drift on negations/relative moves ("less gain"), and slot-limit constraints.
- Reviews consistently say the loop works best with follow-up refinement; relative commands ("tighter", "less chorus") are the most reported-successful and also the most reported-miss. A -100%..+100% slider after generation gives users a deterministic way to do what chat follow-ups do unreliably.
- Chaos Audio is the closest architecture to "new named, parameterised effect from text" (guitar domain, code-generating, up to 10 knobs).

### Gaps
- No technical papers/patents found on BIAS X internals. Spark 2 not verified. Tonelib, ToneGPT, Fender Studio, Line 6 first-party AI: nothing found. Forum sentiment (Reddit/Gearspace/KVR) for BIAS X not collected beyond reviews.

## 2. Text-to-synth-patch, sample and generative-audio products

### Takeaway
Text-to-patch exists for specific synths (Synplant 2 PhenoType, Radix Radical1, community Vital tool); sample products mostly retrieve (Splice, Output Co-Producer) rather than generate; generative one-shot workflows (ElevenLabs, Stable Audio) are documented only loosely. None creates reusable parameterised effects.

### Cited Findings
- Synplant 2 Genopatch (2023): ML generates a patch from a loaded sound — [CDM](https://cdm.link/2023/10/synplant-2-hands-on/)
- Sonic Charge PhenoType (free add-on, 16 Jun 2026): NOT an LLM. Tag-based text parser + small neural net over a few hundred tags/synonyms/misspellings/simple negation; runs locally; random-patch fallback if unparsed; each result is a normal editable patch with a confidence score — [KVR](https://www.kvraudio.com/news/sonic-charge-releases-phenotype---free-text-to-patch-generator-for-synplant-2-67348). MusicRadar (10 Jun 2026): "still in its early stages", basic prompts work, complex/abstract ones don't — [MusicRadar](https://www.musicradar.com/music-tech/is-synplant-2s-new-prompt-based-patch-generator-the-future-of-synthesis)
- Fadr SynthGPT (VST3/AU): text to ~100 sounds server-side, needs internet; architecture undisclosed (v1 reportedly matched presets/one-shots, v2 reportedly generates samples) — [Fadr docs](https://fadr.com/docs/synthgpt-plugin); [AudioCipher](https://www.audiocipher.com/post/fadr-synthgpt-synplant)
- Output Co-Producer: analyses 4/8 bars and recommends Arcade-library samples (retrieval). $9.99/month (SOS, Sep 2025); Bonedo found little stylistic connection; Gearnews scored it low — [SOS](https://www.soundonsound.com/reviews/output-co-producer); [Gearnews](https://www.gearnews.com/output-co-producer-studio)
- Splice: Search with Sound (audio/MIDI to compatible sounds; Ableton 12.3 integration) — [Splice support](https://support.splice.com/en/articles/12066972-how-to-use-search-with-sound-in-ableton-live-12-3). Splice Create/Rheo (Mac beta from 5 Nov 2026): text/voice assistant that searches sounds, generates melodies, designs synth patches, polishes mix with EQ+compression; cannot use third-party plugins; Create free, export needs Pro $9.99/month — [MusicRadar](https://www.musicradar.com/music-tech/splices-new-ai-daw-feels-like-a-cheat-code-for-music-production-but-it-left-us-with-one-big-question)
- Serum/Vital: no built-in text-to-preset found. Community: Vital preset generator on forum (snippet) — [Vital forum](https://forum.vital.audio/t/we-made-an-ai-preset-generator-for-vital/15666); Radix Radical1 sentence-to-preset (snippet) — [Radix](https://www.soundradix.com/articles/synth-presets-ai-generation-radical1/)
- Text-to-sample: free TextToSample VST3 via Meta MusicGen (snippet) — [MusicRadar](https://www.musicradar.com/news/text-to-sample-samplab-meta-ai)
- ElevenLabs SFX: duration trick (short duration yields one-shot, longer yields loop); `eleven_text_to_sound_v2` deprecated with removal 1 Mar 2027 — [ElevenLabs docs](https://elevenlabs.io/docs/overview/capabilities/sound-effects). Stable Audio 3.0 prompt guide uses a "TrackType: SFX" tag — [Stability](https://stability.ai/guides/stable-audio-3-prompt-guide). No documented clean kick one-shot workflow found.
- Suno Studio (launched 25 Sep 2025): browser DAW, stem split and AI stem variations, MIDI/stem export — [Suno](https://suno.com/blog/suno-studio). Suno Studio 2.0 is covered in section 3.

### Inferences
- Retrieval/analysis products (Splice, Output) treat "describe sound" as search, which suits samples but not transformations on a live default sound.
- PhenoType shows a cheap, local, non-LLM text-to-parameter mapping is viable for a closed vocabulary — relevant to a vocabulary-seeded approach.

### Gaps
- Arcade, Roland/NI AI features, Udio stem features not researched. Fadr internals unknown.

## 3. Text/chat-driven effects and DAW assistants; "prompt-to-plugin"

### Takeaway
2026 saw a burst. Suno Studio 2.0 (Aug 2026), Chaos Audio, Amorph and ChatDSP do generate new effects from prompts. DAW assistants (Logic 13, FL Gopher, Waveform 14, Splice Rheo) mostly operate existing controls. Chat mix tools (Meaw:Chain, Cryo Mix Nova, Spike AI) assemble chains of existing plugins.

### Cited Findings
**Generate a new, saved, reusable effect from text**
- Suno Studio 2.0 (13 Aug 2026; Premier plan): describe an effect in the chat bar (example "a warm tape delay that wobbles slightly"); bot may ask about parameters, you choose "Build It!" or "Adjust Something First"; parameters set by conversation, can rename controls and change behaviour; runs on same real-time engine as built-in effects; automatable; save to account library and drag onto any track in any project; no third-party VST/AU loading; no credits at launch, may come later — [Suno help](https://help.suno.com/en/articles/13670785); [Suno release notes](https://suno.com/release-notes/studio-2)
- MusicRadar (14 Aug 2026): Suno's demo built a basic rotary-cabinet tremolo; writer did not test; tech undisclosed; $30/month ($24 annual) — [MusicRadar](https://www.musicradar.com/music-tech/sunos-studio-2-0-adds-an-ai-chatbot-that-can-control-your-project-transform-sounds-and-generate-custom-plugins). Gearnews opinion piece (14 Aug 2026) criticises the chat bar as shifting creativity from playing to typing and calls it "vibe-coding" effects; the 1.6/5 on the page is a reader vote average, not an editorial score — [Gearnews](https://www.gearnews.com/suno-studio-2-0-ai-tech/). No Reddit/hands-on reports found; one analysis says reliability across complex projects is unestablished — [letsdatascience](https://letsdatascience.com/news/suno-studio-20-adds-midi-effects-and-a-production-chat-bar-ed801de2)
- Chaos Audio AI FX Builder: see section 1 (Faust code, up to 10 knobs, saved effects).
- Amorph (Artists in DSP, Feb 2026): free/pay-what-you-like open beta, VST3/AU/CLAP, Cmajor engine; external LLM writes Cmajor, pasted and compiled in-plugin in "Lab Mode", hot-swap without interrupting audio; presets save whole devices or param snapshots; limits: simplified UI, no sample-based processing, no embedded ML — [Rekkerd](https://rekkerd.org/artists-in-dsp-launches-amorph-free-text-to-dsp-plugin-open-beta/); [weraveyou](https://weraveyou.com/2026/02/this-plugin-uses-ai-to-turn-text-prompts-into-custom-audio-plugins/)
- ChatDSP (Max for Live, $10, needs Live Suite + own API key, up to 48 mappable params); Pluginmaker.ai (beta, prompt to VST/AU download, marketplace) — [MusicRadar roundup](https://www.musicradar.com/music-tech/we-strongly-believe-that-in-the-coming-years-writing-code-manually-wont-be-a-thing-what-will-be-left-is-the-fun-stuff-inside-the-new-wave-of-ai-tools-turning-prompts-into-plugins)
- Vibe-coding effects with Claude + Reaper JSFX works for basic effects with whack-a-mole bugs and run-to-run variance — [SOS, Jan 2026](https://www.soundonsound.com/techniques/vibe-coding-how-anyone-can-create-plug-ins?amp). Audio Plugin Coder (open source) — [Rekkerd](https://rekkerd.org/audio-plugin-coder-open-source-tool-brings-ai-powered-vst3-development-to-music-producers/). Claude-to-VST control demo (Jan 2026, unreleased) — [weraveyou](https://weraveyou.com/2026/01/someone-just-made-claude-ai-talk-to-vst-plugins-real-time/)
- Research: LLM2Fx (arXiv 2505.20770) — LLM outputs JSON params for a 6-band parametric EQ and reverb from text; GPT-4o few-shot beat random and approached optimisation baseline on EQ MMD (0.22 vs 0.53 random vs 0.55 optimisation baseline; ground truth ~0.09/0.05); limits: single effects not chains — [arXiv](https://arxiv.org/html/2505.20770v2)

**Text to effect chain / preset (fixed modules)**
- BandLab AI Fx Preset Generator: describe a sound ("bright pop vocals", "distorted guitar tones"); returns effects chain, preset title and description; editable afterwards; Membership feature; track limit 10 effects (20 with Membership) — [BandLab help (via search summary; page 403)](https://help.bandlab.com/hc/en-us/articles/52366901079961-AI-Fx-Preset-Generator)
- Safari Audio Meaw:Chain (10 Jun 2026): type and/or record audio; scans installed plugin folder; own "Meaw model"; builds chains from Safari + ~130 third-party plugins with written rationale; can request individual control changes; $59.99 intro / $89.99 — [Rekkerd](https://rekkerd.org/safari-audio-releases-meawchain-ai-powered-chain-builder-plugin/); MusicTech review (403, snippet only) "paint-by-numbers?" — [MusicTech](https://musictech.com/reviews/plug-ins/meaw-chain-review/); Gearnews 4.0/5 — [Gearnews](https://www.gearnews.com/?p=246421)
- Cryo Mix "Nova": browser, up to 32 stems; plain-English requests translated into per-stem adjustments; paid from ~$19/month (sources conflict $9-$39); independent evidence thin — [AI Musicpreneur](https://www.aimusicpreneur.com/ai-tools-news/nova-cryo-mix-ai-mixing-and-mastering-agent/); [G2](https://www.g2.com/products/cryo-mix)
- Spike AI (chatbot mix plugin based on Spike Stent; beta, Oct 2024) — [MusicRadar](https://musicradar.com/music-tech/this-will-help-artists-and-producers-who-dont-have-the-option-of-hiring-someone-like-me-spike-ai-puts-an-ai-chatbot-based-on-chart-topping-mix-engineer-spike-stent-inside-your-daw)
- Waves StudioVerse (2023): chain preset library, "Musical AI" search from audio scan — [Waves FAQ](https://www.waves.com/support/studioverse-frequently-asked-questions)
- iZotope Neutron 5 Mix Assistant (instrument profile, 5 plugins under macro controls, sometimes wrong instrument ID/over-saturation) and Ozone Master Assistant — [MusicRadar](https://musicradar.com/music-tech/plugins/izotope-updates-neutron-5-with-three-new-plugins-and-makes-its-ai-powered-mix-assistant-faster-and-smarter); [Mix Online](https://www.mixonline.com/technology/reviews/plug-ins/izotope-neutron-5-a-mix-real-world-review)
- Sonible smart: series: content-aware "smart:engine"; user picks instrument profile; smart:EQ creates an analysis-derived correction curve; smart:comp is a spectral compressor; no text interface — [SOS smart:comp 2](https://www.soundonsound.com/reviews/sonible-smartcomp-2); [MusicTech](https://musictech.net/reviews/plug-ins/sonible-smartcomp-2-review-a-flexible-spectro-dynamic-compressor-with-ai-and-new-added-features/)
- RoEx Automix: stem-based, web + desktop beta, up to 32 stems; LANDR and Masterchannel are mastering-only; pricing conflicts across sources — [RoEx comparison (vendor)](https://www.roexaudio.com/blog/best-ai-mixing-and-mastering-services-compared-(2026))

**DAW assistants that operate existing controls**
- FL Studio 2026 (10 Jul 2026): Gopher adjusts track levels, plugin parameters, reorganises mixer; earlier a manual chatbot — [MusicRadar](https://www.musicradar.com/music-tech/you-can-now-control-fl-studio-with-an-ai-chatbot-from-inside-the-daw); [Image-Line manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/gopher/gopher_control.htm)
- Logic Pro 12 (Jan 2026): Synth Player, Chord ID, natural-language sound-library search — [weraveyou](https://weraveyou.com/2026/01/logic-pro-12-launches-ai-synth-player-chord-id-smart-music-tools/). Logic Pro 13 (announced 27 Oct 2026): Assistant beta, macOS 27 + Apple Intelligence Mac, can open plugins and set Mixer levels; effect-parameter control not documented — [MusicRadar](https://www.musicradar.com/music-tech/apple-goes-all-in-on-ai-with-logic-pro-13-introducing-an-intelligent-assistant-that-can-control-your-daw). ChromaGlow/Mastering Assistant predate this — [CDM](https://cdm.link/?p=122631)
- Tracktion Waveform 14 (29 Jun 2026): LLM assistant for manual Q&A, MIDI, clip analysis; no effect control mentioned — [SOS](https://www.soundonsound.com/news/tracktion-unleash-waveform-14-daw)
- WavTool: browser GPT-driven DAW; offline ~Nov 2024; Suno acquired it (announced 26 Jun 2025) — [TechCrunch](https://techcrunch.com/2025/06/26/suno-snaps-up-wavtool-for-its-ai-music-editing-tools-amid-ongoing-dispute-with-music-labels); [Suno](https://about.suno.com/blog/suno-acquires-wavtool). Studio 2.0's chat bar is plausibly its lineage (inference; not stated by Suno in the pages read).
- MAGDA (open-source DAW with natural-language agent), MixRoom, TonaliQ: snippet only — [KVR](https://www.kvraudio.com/forum/viewtopic.php?p=9258766)

### Inferences
- The first shipping examples of "named, parameterised, reusable effect from text" are Suno Studio 2.0 (closed, in-DAW, user-named controls, library) and Chaos Audio (code-generated, up to 10 knobs). Both are very recent (Aug 2026 and ~2026), so evidence on quality is thin.
- Mix-assistant products converge on "inspect audio, pick chain from installed/own plugins, give rationale"; none exposes a per-effect semantic slider.

### Gaps
- BandLab/Chaos help pages partly blocked (403); Suno's underlying DSP technology and any reliability data undisclosed; Studio One/Cubase/Soundtrap AI features, RoEx tech details, LANDR/Masterchannel specifics not researched. No Reddit sentiment gathered for these.

## 4. Neural timbre/effect products

### Takeaway
Neutone, Combobulator and TAIP use neural audio models but are exposed as a few controls; none is steered by text.

### Cited Findings
- Neutone Morpho: real-time timbre transfer via autoencoder, preserves temporal shape; AU/VST3/standalone; Free/$99 tiers; Neutone FX is a free host for community models — [KVR](https://www.kvraudio.com/product/neutone-morpho-by-neutone); [AudioCipher](https://www.audiocipher.com/post/neutone)
- Datamind Combobulator: "Artist Brains" neural resynthesis, encoder-to-latents, Scale and Offset as main controls — [MusicRadar](https://musicradar.com/news/datamind-audio-combobulator); [manual](https://datamindaudio.ai/wp-content/uploads/2024/12/Combobulator-User-Manual.pdf)
- Baby Audio TAIP: neural net trained on dry vs tape-recorded pairs — [MusicTech](https://www.musictech.com/reviews/plug-ins/baby-audio-taip-review/); [MusicRadar](https://www.musicradar.com/news/baby-audio-taip-ai-plugin)

### Inferences
- Neural effects give hard-to-describe character but are opaque and per-model; a parameter-mapped DSP chain is more predictable and editable for a "pedal stack".

### Gaps
- DDSP-VST/Magenta, Mawf not researched.

## 5. One-knob / macro semantic effects as UX precedent

### Takeaway
One-knob plugins typically move several hidden parameters together along a designed curve. Engineers find them fast for loops/DJ use but opaque and limited for mixing. I found no evidence of bipolar one-knob designs in the sources read.

### Cited Findings
- SOS Waves OneKnob review: Brighter = broad treble boost from ~3 kHz moving up as knob rises; Driver = Tube Screamer-like; Filter = low-pass; Louder = peak limiting + low-level compression + auto makeup; Phatter = low-frequency EQ boost (not harmonic generation); Pressure = compressor whose main knob appears to move threshold, ratio and mix together; Wetter changes wet/dry and character together. Verdict: useful for DJing/loops, hard to justify in mixing; $64 each; Louder handy for "punchier" drum loops — [SOS](https://www.soundonsound.com/reviews/waves-oneknob). Pumper is LFO-modulated gain reduction with rate/offset menus — [Waves](https://www.waves.com/plugins/oneknob-pumper)
- Criticism: KVR thread notes most developers of one-knob plugins don't disclose what the knob does — [KVR](https://www.kvraudio.com/forum/viewtopic.php?p=8639149); more commentary — [Gearnews](https://www.gearnews.com/one-knob-rule), [SOS "Plug paralysis"](https://www.soundonsound.com/techniques/plug-paralysis), [Mix Online](https://www.mixonline.com/?p=56431) (snippet)
- Macros: Ableton Rack Macro Controls are a bank of knobs each addressing any number of parameters across devices in a Rack — [Ableton manual](https://www.ableton.com/en/live-manual/12/instrument-drum-and-effect-racks/). UJAM Beatmaker "Amount" knob boosts beat intensity — [UJAM](https://www.ujam.com/drummer/en/manual/) (mapping details not documented in what I read).
- iZotope Neutron 5 Mix Assistant exposes macro controls over five plugins (see section 3).

### Inferences
- Suno's "ask the bot to rename controls/change how a parameter behaves" plus a Rack-style macro mapping is the natural implementation of one strength slider over several hidden params.
- A bipolar slider (-100..+100) with a neutral midpoint would be a differentiator versus the OneKnob series as I found it; unverified that none exist.

### Gaps
- Dada Life Sausage Fattener, Slate/Cymatics/Baby Audio one-knob plugins, XLN, Logic Smart Controls/Drum Machine Designer, NI/Arturia/Output macros: not researched. Per-knob mappings documented only for Waves.

## 6. Drum-tone vocabulary (what engineers mean by punchy/fat/tight etc.)

### Takeaway
Drum adjectives map to repeatable moves: EQ bands at known frequencies, transient shaping, compressor attack time, gating/expansion, saturation and parallel processing. Numbers vary by source and are starting points.

### Cited Findings
**Kick**
- Mike Senior (SOS): high-pass ~20 Hz; avoid low-shelf boosts; add weight with broad peak above ~60 Hz (Q <= 1); click with narrower peak above ~1.5 kHz; notch ringing (e.g. 350 Hz ring, harmonics at 700/1050); compressor attack >= 20 ms, ~2:1, few dB GR to keep the attack through; attack layer via transient enveloper + EQ + exciter blended under; gate/expander to shorten ringing/tighten flabby kicks; multiband with crossover 60-100 Hz — [SOS](https://www.soundonsound.com/techniques/logic-kick-drum-processing-tips)
- NI: click 1-4 kHz — [NI blog](https://www.native-instruments.com/blogs/blog/7-ways-to-improve-your-kick-drums) (NI kick-EQ page redirect not fetched: https://www.native-instruments.com/blogs/blog/kick-drum-eq)
- Parallel compression + EQ on the parallel for punch — [MusicRadar](https://www.musicradar.com/how-to/10-tricks-that-pros-use-to-add-punch-and-power-to-their-mixes)

**Snare (search-summary level; sources listed)**
- Body/fatness ~150-250 Hz (low-shelf/boost 100-250 Hz for fatter) — [emastered](https://emastered.com/blog/snare-eq), [emastered drums](https://emastered.com/blog/how-to-eq-drums)
- Crack/snap ~2-4 kHz (ProSoundWeb 1.5-4.5 kHz; 3-5 kHz for metal snares) — [ProSoundWeb](https://www.prosoundweb.com/the-art-of-the-snare-getting-the-crack-thud-right-part-2-in-the-how-z-does-it-series/), [Nail The Mix](https://www.nailthemix.com/drum-eq-faqs)
- Boxiness 300-600 Hz (others 500-700 Hz) — [Waves](https://waves.com/how-to-fix-a-boxy-snare-sound), [zZounds](https://blog.zzounds.com/?p=38220)
- Air/crispness ~5-10 kHz; high-pass rumble below ~80-120 Hz — [iZotope EQ cheat sheet](https://izotope.com/en/learn/eq-cheat-sheet), [iZotope how to EQ drums](https://www.izotope.com/en/learn/how-to-eq-drums)

### Inferences (seed vocabulary, mine, not from a single source)
- punchy = transient emphasis + 2-4 kHz click + slower compressor attack; fat/juicy = low/low-mid body boost + saturation + parallel compression; tight = shorter decay via gate/expander + ring notch + low-mid cut; boomy = excess ~50-100 Hz (kick) to cut; crisp/snappy = 3-5 kHz and 8-10 kHz boost, transient attack; sub = sub-harmonic layer/generator (sources above mention layering, not sub synthesis recipes specifically).
- Each adjective naturally lends itself to a bipolar macro (tight <-> loose, punch <-> soft).

### Gaps
- Bobby Owsinski, iZotope kick article, sub-harmonic synthesis recipes, and "juicy" (a slang term with no authoritative definition found) not covered. Snare numbers came via search summaries, not full-page reads.

## 7. Where is the gap?

### Takeaway
Two products now generate named, saved, parameterised effects from text: Suno Studio 2.0 (Aug 2026; closed, in-DAW) and Chaos Audio AI FX Builder (hardware ecosystem, Faust code, up to 10 knobs). Amorph and ChatDSP do it as developer-ish tools. I found no product that (a) targets a jam/loop context with a default sound, (b) enforces a single bipolar strength slider with 1-2 options per effect, (c) stacks them like pedals around a semantic vocabulary, and (d) has verified user reception.

### Cited Findings
- See section 3 for Suno, Chaos Audio, Amorph, ChatDSP, Pluginmaker.ai. Mix/amp assistants (BIAS X, Reactor, Fukkaudio, BandLab, Meaw:Chain, Cryo Mix) select and set fixed modules (sections 1, 3).
- DAW agents (FL Gopher, Logic 13, Waveform 14, Splice Rheo) control existing parameters and have no documented custom-effect creation (section 3).
- Suno's gearnews criticism (typing replaces playing) and Reactor's usability 3/5 indicate UX risk for text-first tools — [Gearnews](https://www.gearnews.com/suno-studio-2-0-ai-tech/); [MusicRadar](https://www.musicradar.com/guitars/guitar-amps/positive-grid-reactor-review)

### Inferences
- The requester's concept is novel in its combination (semantic one-slider, bipolar, stackable, jam context) but not in its core capability; Suno Studio 2.0 is the closest competitor to study. Risk: absence of evidence — closed products may have features I couldn't see, and my search was breadth-limited (~25 tool calls).

### Gaps
- No verified hands-on quality data for Suno or Chaos Audio generated effects. Could not verify whether any product exposes a single bipolar semantic slider generated from text. Several named products (Tonelib, ToneGPT, Fender Studio, Arcade, Mawf, DDSP-VST, Sausage Fattener, Studio One/Cubase/Soundtrap AI, Udio) were not verified.
