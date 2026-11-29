# PoC building blocks for an LLM agent that creates, hot-swaps and parameterises audio effects in a running engine via MCP (state as of 2026-11-19)

Method note: repo facts (stars, licence, last push) come from the GitHub API / repo pages; crate versions/dates from the crates.io API; "unverified" marks anything I could not confirm from a primary source. Research ran over the ~15-call budget, so several areas (macro-mapping literature, drum descriptors, scripting benchmarks, compile times) are thin and are listed under Gaps rather than guessed.

---

## 1. Embeddable, hot-reloadable DSP languages / runtimes

### Takeaway
For an LLM-written-DSP PoC, Faust (libfaust JIT or interpreter, or faustwasm) is the most mature "compile a string to a DSP object at runtime" option and is explicitly documented for LLM use by its maintainers, but it has no Rust-native embedding story (C++ libfaust via FFI; Rust crates are stale) and LLMs know it less well than they know generic languages. A WASM-sandboxed DSP module (wasmtime, fuel/epoch limits) or a plain Rust-side scripted/graph approach (FunDSP `Net`) are the realistic Rust-migration paths; Cmajor is technically strong but GPL/commercial-licensed and its Rust binding is stale.

### Cited Findings

**Faust**
- grame-cncm/faust: 3216 stars, last push 2026-11-19; licence in COPYING.txt is LGPL 2.1-or-later (GitHub API reports NOASSERTION). Latest tagged release found: 2.88.0 (2026-09-09); earlier 2.85.9 (2026-07-01), 2.85.5 (2026-03-20). A source file header reads "version 2.94.1", i.e. master is ahead of the last tag (version string discrepancy not resolved). Release notes mention LLVM 23.1.3 static libs for libfaust, wasmtime embedding, and Rust-backend changes. — [Faust releases](https://github.com/grame-cncm/faust/releases), [repo](https://github.com/grame-cncm/faust)
- libfaust LLVM JIT API: `createDSPFactoryFromString` then `createDSPInstance`; factories are cached by SHA key; compiled output can be saved as IR, bitcode or machine code. — [Embedding the Faust compiler](https://faustdoc.grame.fr/manual/embedding/)
- Interpreter backend (FBC bytecode VM, scalar only) was written to allow dynamic compilation on iOS (where LLVM JIT is not allowed) and is "between 3 and more than 10 times slower than LLVM native". Wasm backend can run in wasmtime via `createWasmDSPFactoryFromString` (scalar only). — [Embedding the Faust compiler](https://faustdoc.grame.fr/manual/embedding/)
- The same embedding page gives no compile-time figures, thread-safety or real-time-safety statement. A web search found no published millisecond compile-time numbers for libfaust LLVM vs interpreter (see Gaps). — [Embedding](https://faustdoc.grame.fr/manual/embedding/); search for compile times returned only the same page, [cyfaust-llvm](https://pypi.org/project/cyfaust-llvm/) (interpreter default ~8 MB vs LLVM ~33 MB, LLVM faster to run)
- Rust users of libfaust listed by Grame: fl-tui, faustlive-jack-rs, nih-faust-jit (a CLAP/NIH-plug wrapper that JIT-loads .dsp). DawDreamer also embeds libfaust. — [Embedding](https://faustdoc.grame.fr/manual/embedding/), [nih-faust-jit](https://github.com/YPares/nih-faust-jit)
- Rust crates `faust-types` 0.2.1 and `faust-build` 0.2.1 (both 2024-11-20, low downloads) support the static `faust -lang rust` path, not runtime JIT. Release notes mention Rust backend changes (`-rnlm`). — [crates.io faust-types](https://crates.io/crates/faust-types), [crates.io faust-build](https://crates.io/crates/faust-build), [Faust releases](https://github.com/grame-cncm/faust/releases)
- faustwasm (Faust compiled to WASM, runs libfaust in browser/AudioWorklet): 53 stars, pushed 2026-11-18. — [faustwasm](https://github.com/grame-cncm/faustwasm)
- faust-rs: experimental Rust port of the Faust compiler, created 2026-02-14, 17 stars, pushed 2026-11-16, README says not production ready; builds a faustwasm compiler module and supports `-lang wasm`. This is the potential long-term pure-Rust compile path but is explicitly experimental. — [faust-rs](https://github.com/grame-cncm/faust-rs)
- faust2clap paper (arXiv 2606.13193, submitted 2026-06-11, presented at IFC-26 Lyon): static (AOT) and dynamic (runtime interpretation) modes; dynamic mode lets DSP code change without interrupting the host; focus is preserving parameter identity/automation across structural DSP changes (address-based matching, stable slot allocation); ~2,400 lines C++/Python, integrated in main Faust distribution. No latency numbers or RT-safety findings reported. — [arXiv 2606.13193](https://arxiv.org/abs/2606.13193)
- LLM guidance from Grame: recommended loop is generate, compile, inspect JSON/SVG, measure, correct; lists faustbrowser-mcp, faustcode MCP servers and a Claude Code Faust skill plugin; documented LLM failure modes: invented library names, wrong arity, wrong I/O counts, `~` feedback errors, unsafe ranges, NaN, denormals, self-oscillation; notes LLMs have less Faust training data; no benchmarks given. — [Faust docs: LLM page](https://faustdoc.grame.fr/manual/llm/)
- Academic: arXiv 2409.00856 benchmarks LLM code generation for visual dataflow audio languages; arXiv 2505.20770 (LLM2FX) predicts effect parameters from text. (Details not read; titles/ids only.) — [2409.00856](https://arxiv.org/abs/2409.00856), [2505.20770](https://arxiv.org/abs/2505.20770)

**Cmajor**
- cmajor-lang/cmajor: 762 stars, pushed 2026-11-17; releases 1.0.3268 (2026-11-07), 1.0.3209 (2026-09-24), 1.0.3175 (2026-07-10). — [repo](https://github.com/cmajor-lang/cmajor)
- Licence: dual GPLv3-or-later / commercial. Embedding the engine in a closed-source product needs a commercial licence (Indie tier: GBP 2000 for companies under $300k revenue/funding, up to 5 seats; Pro per-seat quote). The licence page does NOT describe a separate free personal licence (an earlier note of mine saying "free personal tiers" is not supported by this page). — [Cmajor licence](https://cmajor.dev/docs/Licence), [LICENSE.md](https://github.com/cmajor-lang/cmajor/blob/main/LICENSE.md)
- `cmajor` crate: "Rust bindings for the Cmajor JIT engine", v0.7.0, last updated 2024-12-14, very few downloads; no repository link in crates.io metadata. — [crates.io cmajor](https://crates.io/crates/cmajor)
- No source found for Cmajor JIT compile time or LLM reliability (Gaps).

**JSFX / EEL2**
- ysfx (JSFX hosting library + plugin): Apache-2.0, 263 stars, last push 2024-07-02 (stale). README: "Cockos announced the release of JSFX as open source under the LGPL" (secondhand; I did not find the Cockos announcement itself); ysfx itself is a clean rewrite using liberally licensed WDL parts. — [ysfx README](https://github.com/jpcima/ysfx)
- WDL (home of EEL2): 492 stars, pushed 2026-11-17; GitHub did not detect a licence and a `WDL/LICENSE.txt` fetch returned 404 (unverified). No Rust crate for ysfx found. — [WDL](https://github.com/justinfrankel/WDL)

**SuperCollider / Csound / libpd / Elementary / Glicol**
- SuperCollider: GPL-3.0, 6845 stars, pushed 2026-11-19. Driven over OSC (scsynth is a separate process; SynthDefs loaded via /d_recv). GPL is a migration constraint for a non-GPL Rust DAW. — [supercollider](https://github.com/supercollider/supercollider)
- Csound: LGPL-2.1, 1532 stars, pushed 2026-11-17. — [csound](https://github.com/csound/csound)
- libpd: standard improved BSD licence (LICENSE.txt text confirmed), 1256 stars, pushed 2026-09-20. Rust bindings `libpd-rs` 0.2.0, `libpd-sys` 0.3.4 (2024-11). — [libpd](https://github.com/libpd/libpd), [LICENSE.txt](https://github.com/libpd/libpd/blob/master/LICENSE.txt), [libpd-rs](https://crates.io/crates/libpd-rs)
- Elementary Audio: MIT, 521 stars, last push 2026-01-19; latest npm release `@elemaudio/core@4.0.0` (2024-12-08). JS/declarative graph with C++ runtime; low recent activity. — [elementary](https://github.com/elemaudio/elementary)
- Glicol: MIT, 3023 stars, last push 2025-04-06; crate `glicol` 0.13.5 (2024-04-23). Live-coding graph language in Rust; stale-ish. — [glicol](https://github.com/chaosprint/glicol), [crates.io glicol](https://crates.io/crates/glicol)
- mimium-lang 4.1.1 (2026-05-07): Rust audio language with a wasmtime runtime; `rill-lang` 0.6.0-M2 (2026-08-02): Faust-style DSL in Rust. Both actively released; maturity/adoption unverified. — [mimium-lang](https://crates.io/crates/mimium-lang), [rill-lang](https://crates.io/crates/rill-lang)

**FunDSP (runtime graphs)**
- fundsp 0.23.0 (2026-01-07), Apache-2.0, 1233 stars. Two component systems: static `AudioNode` and dynamic heap-based `AudioUnit`; the `Net` frontend builds graphs at runtime (arity decided at runtime). — [FunDSP README](https://github.com/SamiPerttu/fundsp), [crates.io](https://crates.io/crates/fundsp)
- The 0.23.0 `network.rs` example shows editing a `Net` on one thread and committing to a real-time backend for the audio thread; commit requires same input/output counts; `allocate` preallocates memory and should be called last before sending to the real-time context. — [network.rs example](https://docs.rs/crate/fundsp/0.23.0/source/examples/network.rs), [net.rs](https://docs.rs/crate/fundsp/0.23.0/source/src/net.rs)
- Caveat: FunDSP composes pre-built nodes; an LLM "writing new DSP" would have to compose existing primitives (or write a Rust closure node), not arbitrary per-sample code.

**WASM as sandboxed DSP**
- wasmtime 50.0.3 (2026-11-19), Apache-2.0, 18.9k stars; wasmer 7.5.0 (2026-10-01), MIT, 21k stars. — [wasmtime](https://github.com/bytecodealliance/wasmtime), [wasmer](https://github.com/wasmerio/wasmer)
- wasmtime `consume_fuel` instruments code to count instructions and traps when fuel runs out (deterministic infinite-loop stop; "somewhat expensive"); `epoch_interruption` is lighter (cited as up to 2-3x faster than fuel in some measurements) and traps at a deadline when the host increments the epoch; bulk-memory ops check epoch only at the start; neither helps while blocked in host calls; heap size can be bounded with a `ResourceLimiter`. — [wasmtime Config docs](https://docs.rs/wasmtime/latest/wasmtime/struct.Config.html)
- Audio-thread evidence: mimium's wasmtime engine hands replaced engines to a non-real-time thread to avoid drop in the audio callback and reuses argument buffers. — [mimium wasm engine.rs](https://docs.rs/crate/mimium-lang/4.1.1/source/src/runtime/wasm/engine.rs)
- WAC 2022 paper argues AOT-compiled wasm avoids JIT-induced dropouts in audio. — [WAC 2022 paper 56](https://zenodo.org/record/6767578/files/WAC_2022_paper_56.pdf)
- No direct wasmtime per-call latency / jitter benchmark in an audio callback was found.

**Embedded scripting (Lua / LuaJIT / Rhai)**
- mlua 0.12.2 (2026-10-03) supports Lua 5.5 to 5.1, LuaJIT and Luau; rhai 1.27.0 (2026-10-21), Apache-2.0. — [mlua](https://crates.io/crates/mlua), [rhai](https://crates.io/crates/rhai)
- A 2026 arXiv study: best plain Lua interpreter ~7x slower than best LuaJIT, ~55x slower than C. A LuaJIT audio-synthesis post measured ~4x slower than C (single offline render). Ardour docs warn per-sample Lua maths is not efficient vs vectorised C++ functions. No Rhai benchmark found. — [arXiv 2601.16670](https://arxiv.org/pdf/2601.16670v2), [LuaJIT audio synthesis thread](https://freelists.org/post/luajit/Audio-synthesis-with-LuaJIT-and-performance)
- Inference: interpreters need per-block (not per-sample) host calls or bytecode/vectorised ops to be viable; instruction-budget abort is possible for Rhai/Lua via hooks but I did not verify specific APIs.

**CLAP/VST3 hosting and dynamic-library reload**
- clack-host / clack-plugin 0.2.0 (2026-09-12), Apache-2.0, 244 stars; clap-wrapper (MIT, 300 stars); nih-plug (ISC, 3037 stars, pushed 2026-09-03). Hosting a compiled plugin lets an agent generate e.g. Faust->CLAP, but compile-to-native needs a toolchain at runtime and in-process plugin crashes are not sandboxed. — [clack](https://github.com/prokopyl/clack), [clap-wrapper](https://github.com/free-audio/clap-wrapper), [nih-plug](https://github.com/robbert-vdh/nih-plug)
- hot-lib-reloader 0.8.2 (2025-08-11): dylib reload for Rust dev workflows; not designed for sandboxing untrusted code. — [crates.io](https://crates.io/crates/hot-lib-reloader)

### Inferences
- Trade-off summary (my judgement): Faust JIT = fastest path to "agent writes real DSP, engine compiles in-process" with a documented LLM workflow; weakness = C++/LLVM dependency and no memory/time sandbox (a JIT'd Faust program is native code in-process, so infinite loops are unlikely in Faust's dataflow semantics but NaN/feedback blow-up are real and must be guarded in the host). WASM (wasmtime) gives the only true sandbox (fuel/epoch, memory limits) and fits a pure-Rust codebase; cost = needing a source-to-wasm toolchain (Faust `-lang wasm`, or AssemblyScript/Rust) and per-call overhead. Epoch interruption is the right fit for a callback deadline; fuel is deterministic but slower.
- For a quick PoC on macOS: Python/Node sidecar + faust (faustwasm or `faust` CLI to wasm/native) + offline render is faster than Rust-native; for migration, define the effect interface as "block process(in,out), N params" so the backend (Faust->wasm in wasmtime) is swappable.
- Faust's version count discrepancy (tag 2.88.0 vs header 2.94.1) means pin to a released tag in the PoC.

### Gaps
- No compile-time (ms) benchmarks for libfaust LLVM/interpreter, faustwasm, Cmajor JIT, wasmtime Cranelift on small DSP.
- No empirical evidence on how reliably LLMs write Cmajor, JSFX, Csound, SuperCollider, or Glicol vs Faust (only Grame's qualitative statement for Faust).
- ysfx/WDL licence status and Cockos' LGPL announcement unverified; elementary latest release after 2024-12 not seen.
- Rhai/mlua per-block cost and instruction-limit APIs not verified.
- Real-time safety (allocation, locks) of libfaust-compiled DSP objects not documented in sources I read.

---

## 2. Guardrails for LLM-written DSP in a live engine

### Takeaway
No single source prescribes this stack; it is assembled from the runtime features found (wasmtime fuel/epoch, `assert_no_alloc`, offline-render-first) plus standard DSP practice. Treat the limiter/NaN-scrub/DC-block/crossfade chain as a mandatory host-side wrapper independent of the effect language.

### Cited Findings
- Grame's LLM page lists exactly the failure modes to guard against: unsafe ranges, NaN, denormals, self-oscillation, invented library calls, I/O count mismatches; and recommends a compile-then-measure loop. — [Faust LLM page](https://faustdoc.grame.fr/manual/llm/)
- wasmtime fuel/epoch/memory limits provide a time and memory budget for untrusted code, with the stated caveats (bulk memory ops; blocking host calls). — [wasmtime Config](https://docs.rs/wasmtime/latest/wasmtime/struct.Config.html)
- `assert_no_alloc` provides a global allocator wrapper that aborts or warns on (de)allocation inside a marked region, for audio callbacks; crate v1.1.2 (2021-08-03), repo last pushed 2023-08-09, 60 stars (low activity but small and stable). — [README](https://github.com/Windfisch/rust-assert-no-alloc), [crates.io](https://crates.io/crates/assert_no_alloc)
- faust2clap's dynamic mode preserves parameter identity across DSP structure changes, relevant to keeping slider values when an effect is regenerated. — [arXiv 2606.13193](https://arxiv.org/abs/2606.13193)
- Blender MCP precedent for gating code execution: `execute_blender_code` runs arbitrary Python, no auth/encryption on the local socket, and an optional "safe mode" pre-checks scripts and returns the block reason to the AI. — [blender-mcp](https://github.com/ahujasid/blender-mcp)

### Inferences
- Recommended guard stack (engineering judgement, not cited): (1) validate offline in a throwaway instance: render N seconds of test signals (impulse, noise burst, drum loop, full-scale sine) at extremes of slider and options, reject if NaN/inf, |peak| above threshold, DC offset, RMS runaway, or CPU time > budget; (2) at runtime run effect inside a wrapper that does flush-to-zero/denormal scrub, NaN/inf-to-0 replacement, DC blocker, soft-clip/limiter at the end of each effect and master; (3) per-block time watchdog (epoch deadline if WASM; otherwise measure and bypass effect if over budget N blocks in a row); (4) equal-power 10-50 ms crossfade between old and new effect instances on swap; (5) auto-bypass and report error to the agent through MCP `isError`.
- Native-JIT (libfaust/Cmajor) offers no hard memory-safety or time sandbox; only WASM (or out-of-process) does.

### Gaps
- No published reference implementation of this guard stack for LLM-generated DSP was found.
- No source on denormal handling specifics for Apple Silicon (ARM FTZ via FPCR is general knowledge, not cited here).

---

## 3. Neutral base tone: synthesised drums/keys/guitar vs dry samples

### Takeaway
Plaits drum models (MIT) are the best open reference for parameterised synthetic drums; CC0 dry electronic/acoustic one-shots exist (Meadowlark library, some Karoryfer kits). Synthesis exposes per-hit parameters (pitch env, decay, noise mix) that effects could modulate, whereas samples keep the PoC simpler and more "real"; I found no empirical study of this trade-off.

### Cited Findings
- Mutable Instruments eurorack repo (author Emilie Gillet): AVR projects GPL3, STM32F projects MIT, stmlib MIT; has a "Guidelines for derivative works" section. The Plaits drum directory (`plaits/dsp/drums/`) has analog_bass_drum.h, analog_snare_drum.h, hi_hat.h, synthetic_bass_drum.h, synthetic_snare_drum.h, with MIT headers (copyright 2016). — [pichenettes/eurorack](https://github.com/pichenettes/eurorack), [plaits drums dir](https://github.com/pichenettes/eurorack/tree/master/plaits/dsp/drums)
- Rust Plaits ports on crates.io found only for FM (`dx7` 0.0.4, `fundx7` 0.0.1); no Rust port of the drum models found. — [dx7](https://crates.io/crates/dx7), [fundx7](https://crates.io/crates/fundx7)
- Meadowlark factory library: "All samples and presets ... licensed under CC0"; categories include electronic and acoustic one-shot drums (kicks, snares, claps, hats, cymbals, percussion). Folder contents and whether samples are dry were not visible on the page. — [meadowlark-factory-library](https://github.com/BillyDM/meadowlark-factory-library)
- SFZ Instruments drum index lists several Karoryfer kits as CC0-1.0, SM Drums as Public Domain, DRS Kit as CC-BY-4.0. — [sfzinstruments drums](https://sfzinstruments.github.io/drums)
- Other candidates (licence not individually verified): oramics/sampled, danigb/samples (per-folder licences), Renoise forum kits "Acoustic Kit Two Handed" and "Korg Electribe ER-1 mkII Drumkit" listed as CC0/public domain by the host pages. — [oramics/sampled](https://github.com/oramics/sampled), [danigb/samples](https://github.com/danigb/samples), [Two Handed](https://files.renoise.com/forum/downloads/Instruments/Crash_noise_division-Acoustic_Kit_Two_Handed/description.html), [ER-1 kit](https://files.renoise.com/forum/downloads/Instruments/Remsky-Korg_Electribe_ER-1_mkII_Drumkit/description.html)
- Free-but-not-confirmed-CC0 packs (licences differ; check): BPB Cassette 909/808, Samples From Mars 808, That Sound Free, LABS Vintage Drums. — [MusicRadar 808 pack](https://www.musicradar.com/news/free-hybrid-drum-samples-324-roland-808-kick-snare-clap-tom-and-percussion-hits), [BPB free 909](https://bedroomproducersblog.com/2014/04/24/free-909-samples/)
- FunDSP (Rust) and Faust libraries (e.g. oscillators/filters; not individually verified here) can express sine+pitch-envelope kick, noise+resonant snare, metallic hats; DrumGAN is related work on timbral-feature-conditioned drum synthesis (not needed for PoC; no training allowed). — [FunDSP](https://github.com/SamiPerttu/fundsp), [DrumGAN](https://arxiv.org/pdf/2008.12073)

### Inferences
- Synthesis gives the effect agent hooks the sample route cannot: a "kick juiciness" effect could, if the engine exposes a per-voice parameter bus, adjust pitch-sweep depth, decay, click level before the signal exists. But that pushes the effect from "pedal on audio" to "voice-level control" and complicates the chain-of-pedals metaphor; a hybrid (synth drums with fixed neutral defaults + audio-domain pedals) is the cheapest. Samples work with pure audio-domain pedals, and a transient-shaper/EQ/saturator achieves most "juicier" asks.
- Plaits drums (MIT) are portable C++ (port to Rust feasible; none exists); simplest PoC is 808-style recipes in Faust/FunDSP.
- Guitar DI and polyphonic keyboard: I found no dedicated open sources for DI guitar or neutral poly synth tones in this research (see Gaps).

### Gaps
- No specific CC0 dry guitar DI source verified; no neutral poly-synth open implementation researched (Faust `synth` examples, Plaits engines would be candidates; unverified).
- Meadowlark sample format/dryness unverified; no check of Plaits "guidelines for derivative works" text.
- No study comparing synthesised vs sampled bases for effect flexibility.

---

## 4. Macro-control design: one bipolar strength slider

### Takeaway
Practitioner sources confirm the mechanics (one macro driving many parameters with per-parameter response curves), and the semantic-control literature (Audealize, SAFE, SocialEQ, embedding-based EQ) supports word-to-parameter mapping; I did not retrieve primary literature on perceptual scaling or auto-gain for bipolar macros, so those design choices below are labelled as inference.

### Cited Findings
- Macros either map 1:1 to a parameter's full range or to many parameters in varying amounts; Logic Smart Controls allow custom per-parameter response curves (e.g. an effect only entering below halfway, or changing direction at the midpoint). — [Massive X manual](https://native-instruments.com/ni-tech-manuals/massive-x-manual/en/macros), [MusicRadar macro assignments](https://www.musicradar.com/how-to/how-to-make-macro-assignments-that-matter)
- Macros with smoothing/interpolation options exist (Homage macro shaper curve). — [Homage manual](https://www.native-instruments.com/ni-tech-manuals/homage-manual/en/macro-editor)
- Loudness bias: an AES paper on hyper-compression states "louder is better" underlies the loudness war and that earlier preference studies normalised loudness to remove the bias (with inconclusive, varied results); a Sound On Sound blind test found a louder jazz track rated higher than one 3 dB quieter, with the effect reversed for electronica. Sub-1 dB claim from a forum is unsourced; do not rely on it. — [AES E-Library](https://www.aes.org/e-lib/browse.cfm?elib=19791), [Sound On Sound](https://www.soundonsound.com/techniques/loud-music-better), [AES 5539](https://www.aes.org/e-lib/browse.cfm?elib=5539)
- Semantic control research: Audealize is a 2-D crowdsourced word map for effects (study with 432 non-experts; PDF fetched as binary so details not extracted); SAFE is a plug-in descriptor dataset (QMUL/BCU); SocialEQ is a crowdsourced EQ descriptor map; arXiv 2202.08898 uses word embeddings to generate EQ for unseen descriptors. — [Audealize JAES](https://pseeth.github.io/public/papers/seetharaman_pardo_audealize_jaes.pdf), [SAFE](https://qmro.qmul.ac.uk/xmlui/bitstream/handle/123456789/12589/De%20Man%20SAFE%20A%20SYSTEM%20FOR%202014%20Published.pdf?sequence=2), [arXiv 2202.08898](https://arxiv.org/pdf/2202.08898)
- LLM2FX (arXiv 2505.20770) predicts audio-effect parameters from text prompts (zero-shot LLM approach; not read in detail). — [arXiv 2505.20770](https://arxiv.org/abs/2505.20770)

### Inferences (design suggestions, uncited)
- Use a bipolar macro as two curves meeting at 0 = identity (neutral): positive side = "more X" (e.g. more pitch-sweep, saturation), negative side = the opposite or "less X" (softer, duller), each parameter with its own monotonic curve in perceptual units (dB, semitones, log-frequency), not linear raw values. Make 0 bit-exact bypass.
- Parameter morphing is generally preferable to dry/wet for effects with a natural opposite (negative side); dry/wet suits additive effects (saturation, reverb) on one side only.
- Auto gain-match (e.g. ITU-R BS.1770 / EBU R128 loudness via the `ebur128` crate or pyloudnorm) on the effect's output to remove the louder-is-better bias, ideally computed offline per macro position and stored as a compensation curve instead of live.
- Have the agent supply (value at -100, 0, +100) triplets per parameter plus a curve shape, then interpolate; cheap and agent-friendly.

### Gaps
- No primary literature retrieved on perceptual scaling of macro mappings, preset interpolation/morphing (e.g. barycentric/latent-space), or published bipolar-macro practice; search returned only practitioner magazine articles.
- Audealize paper internals (study design, axes) not extracted; SAFE/SocialEQ details not read.

---

## 5. Offline render-and-measure feedback loop

### Takeaway
Python has the richest ready-made stack (pedalboard, librosa, pyloudnorm, timbral_models), with licence caveats (GPL pedalboard/DawDreamer, AGPL Essentia); in Rust the primitives (ebur128, rustfft/realfft, symphonia) exist but there is no high-level descriptor library comparable to librosa. Descriptors for drum perception are only partially supported by sources found.

### Cited Findings
- spotify/pedalboard: GPL-3.0, 6490 stars, pushed 2026-11-09. DawDreamer: GPL-3.0, 1359 stars, pushed 2026-11-01 (supports Faust). librosa: ISC, pushed 2026-11-19. Essentia: AGPL-3.0; essentia.js AGPL-3.0, last push 2025-12-10. Meyda: MIT, last push 2024-07-15. — [pedalboard](https://github.com/spotify/pedalboard), [DawDreamer](https://github.com/DBraun/DawDreamer), [librosa](https://github.com/librosa/librosa), [essentia](https://github.com/MTG/essentia), [essentia.js](https://github.com/MTG/essentia.js), [Meyda](https://github.com/meyda/meyda)
- Rust crates: ebur128 0.1.11 (2026-10-26), rustfft 6.4.1 (2025-09-18), realfft 3.5.1 (2026-10-26), aubio-rs 0.2.0 (2021, stale), mel_spec 0.5.0, symphonia 0.6.1. — [ebur128](https://crates.io/crates/ebur128), [rustfft](https://crates.io/crates/rustfft), [realfft](https://crates.io/crates/realfft), [aubio-rs](https://crates.io/crates/aubio-rs), [symphonia](https://crates.io/crates/symphonia)
- Audio Commons `timbral_models` (Python, PyPI; v0.4.0 tied to deliverable D5.8): models for hardness, depth, brightness, roughness, warmth, sharpness, booming, reverberation; depends on numpy, soundfile, librosa, sklearn, scipy; outputs nominally on 0-100 but can exceed; hardness model from a 2019 Applied Sciences paper using attack-segment spectral/temporal features. — [PyPI timbral_models](https://pypi.org/project/timbral_models), [AC D5.8](https://audiocommons.github.io/assets/files/AC-WP5-SURREY-D5.8%20Release%20of%20timbral%20characterisation%20tools%20for%20semantically%20annotating%20non-musical%20content.pdf)
- Percussion perception: a UCSD dissertation (30 percussion timbres) found spectral centroid and attack duration key predictors of perceived dimensions, proposing "dryness" and "noisiness" (noisiness harder to predict). Standard features such as log attack time/temporal centroid may miss subtle drum-technique differences. — [Brent dissertation (eScholarship)](https://escholarship.org/uc/item/5bx4j1fj), [Bigoni et al. Timbre 2020](https://vbn.aau.dk/en/publications/characterizing-subtle-timbre-effects-of-drum-strokes-played-with-)
- Faust docs recommend inspecting JSON/SVG and measuring in the loop. — [Faust LLM page](https://faustdoc.grame.fr/manual/llm/)
- laion-clap / msclap cost on Apple Silicon: no source retrieved (Gaps).

### Inferences (uncited, engineering judgement)
- Candidate descriptor mapping: punch = attack-window energy ratio / short-time crest factor and transient-to-sustain ratio; weight/sub = energy 30-80 Hz relative to total (from realfft/librosa STFT); snap = spectral flux / HF energy in first 10 ms and log attack time; body = 80-250 Hz energy and decay time; brightness = spectral centroid/rolloff (also `timbral_models` brightness); tightness = RT60-like envelope decay (time to -20/-40 dB); grit = THD/spectral flatness change or high-order harmonic energy for sine input; width = L/R correlation, mid/side energy. Pair every metric with loudness-matched (LUFS) comparisons against the neutral render, and return numbers (deltas vs baseline) as text to a text-only agent.
- A cheap trick for text-only agents: also return a small spectrogram/waveform PNG (see Section 6 on image passing).

### Gaps
- No evaluation of CLAP embedding cost on Apple Silicon; no validated mapping from descriptors to "punch/weight/snap" etc. found beyond the percussion-timbre dissertation; DawDreamer's Faust and pedalboard's plugin-hosting details not re-verified in this pass.

---

## 6. MCP server design for a real-time creative app

### Takeaway
All three official SDKs are active; for a Rust DAW, `rmcp` 3.x supports stdio and Streamable HTTP, and image/audio content blocks exist in the spec. In practice, Claude's SDK/Code pass PNG/JPEG/GIF/WebP images to the model, but audio blocks are written to disk (TypeScript) or dropped (Python), so a text-only agent should rely on numeric text results plus optionally images.

### Cited Findings
- `rmcp` (official Rust SDK) 3.11.0 (2026-11-17), ~52M downloads, 4.1k stars; README: stdio, Streamable HTTP server/client, worker transport; no legacy HTTP+SSE; targets spec 2026-07-28 and compatible with 2025-11-25; image/audio via `base64` feature. — [rust-sdk](https://github.com/modelcontextprotocol/rust-sdk), [crates.io rmcp](https://crates.io/crates/rmcp)
- TypeScript SDK 13.8k stars; Python SDK 24.9k stars, MIT; both pushed Nov 2026. — [typescript-sdk](https://github.com/modelcontextprotocol/typescript-sdk), [python-sdk](https://github.com/modelcontextprotocol/python-sdk)
- Spec 2025-11-25 tool results: content types text, image (base64+mimeType), audio, resource_link, embedded resource; `structuredContent` and `outputSchema`; `isError` for model self-correction; SHOULD keep a human in the loop. — [MCP tools spec](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)
- Claude Agent SDK custom tools docs: PNG/JPEG/GIF/WebP image blocks reach Claude as visual input; other image types saved to disk and path given as text; in TypeScript, audio blocks saved to disk and path given as text; in Python audio is dropped with a warning; in TS when `structuredContent` is set, `content` text blocks do not reach Claude; Python `@tool` forwards only `content` and `is_error`. — [Claude Agent SDK custom tools](https://code.claude.com/docs/en/agent-sdk/custom-tools.md)
- Claude Code/Desktop issue reports (user-filed, not official docs; unverified against changelogs): unsupported image MIME types once caused 400s; images dropped when `structuredContent` also present (reported fixed in v2.1.128); SVG falls back to file path (~v2.1.144); VS Code extension does not show MCP images in transcript (July 2026); Claude Desktop collapses images in the tool accordion and has ~1 MB result limit per a third-party guide; a July 2026 report says images were not visible to the model in the same turn on Claude Desktop for Windows. — [claude-code #53256](https://github.com/anthropics/claude-code/issues/53256), [#54737](https://claudeissues.com/issue/54737-bug-mcp-tool-results-image-content-blocks-dropped-when-structuredcontent-is-also), [#77338](https://claudeissues.com/issue/77338-bug-mcp-tool-result-images-are-not-visible-to-the-model-on-the-same-turn-as-the), [#60408](https://claudeissues.com/issue/60408-docs-custom-tools-docs-do-not-explain-unsupported-mcp-image-mime-fallback), [client compatibility guide](https://pvliesdonk.github.io/image-generation-mcp/guides/client-compatibility)
- No reliable data found on which clients pass audio blocks to the model.
- Blender MCP: 35k stars, MIT, pushed 2026-11-18; architecture = Blender addon running a socket server (JSON over TCP, localhost by default) + separate MCP server process that connects to it; no auth/encryption; `execute_blender_code` arbitrary Python with optional safe mode; known problems: timeouts on complex operations, main-thread blocking during downloads, GUI clients not inheriting PATH for `uvx`; has a `look` tool returning viewport/camera images so the AI checks its work. — [blender-mcp](https://github.com/ahujasid/blender-mcp)
- Other servers (stars/licence only): Ableton MCP 3.4k stars MIT (pushed 2026-09-22); Unity MCP (CoplayDev) 16k stars MIT; TouchDesigner MCP (8beeeaaat) 638 stars MIT. Their internals were not examined. — [Ableton MCP](https://github.com/ahujasid/ableton-mcp), [Unity MCP](https://github.com/CoplayDev/unity-mcp), [TouchDesigner MCP](https://github.com/8beeeaaat/touchdesigner-mcp)

### Inferences
- Sidecar-over-socket (Blender pattern) is the fastest PoC pattern: engine (or DAW) listens on localhost socket/OSC; MCP server (TS/Python, stdio) translates. For the Rust DAW home, hosting `rmcp` Streamable HTTP inside the app removes the extra process; keep tools coarse (create_effect, set_macro, render_and_measure, accept/reject) since MCP calls are slow relative to audio and long renders may time out.
- Return measurement as structured text and a PNG spectrogram; avoid depending on audio content reaching the model.

### Gaps
- Did not verify Ableton/Unity/TouchDesigner/Figma MCP architecture lessons; Claude Code's current changelog on image handling not checked; no official statement on Claude Desktop's model-side image handling.

---

## 7. Rust audio stack for the eventual home (swap pattern)

### Takeaway
Versions below are current and Apache/MIT licensed. The standard swap pattern is: build and validate the new DSP node on a non-RT thread, send it through a wait-free queue (rtrb) or atomic pointer (arc-swap/triple_buffer) to the callback, and return the old node to a non-RT thread for dropping (basedrop). I did not find a single authoritative write-up of the full pattern (Gaps).

### Cited Findings
| Crate | Version | Updated |
|---|---|---|
| cpal | 0.18.2 | 2026-08-16 |
| rodio | 0.23.0 | 2026-10-11 |
| kira | 0.12.6 | 2026-10-28 |
| fundsp | 0.23.0 | 2026-01-07 |
| dasp | 0.11.0 | 2020-05-29 |
| rtrb | 0.4.1 | 2026-10-25 |
| ringbuf | 0.6.0 | 2026-10-30 |
| basedrop | 0.1.3 | 2025-10-29 |
| assert_no_alloc | 1.1.2 | 2021-08-03 |
| triple_buffer | 9.0.1 | 2026-11-07 |
| arc-swap | 1.9.5 | 2026-11-09 |
| hot-lib-reloader | 0.8.2 | 2025-08-11 |
| rubato | 5.1.0 | 2026-11-12 |
(crates.io: e.g. [cpal](https://crates.io/crates/cpal), [rtrb](https://crates.io/crates/rtrb), [basedrop](https://crates.io/crates/basedrop), [arc-swap](https://crates.io/crates/arc-swap), [kira](https://crates.io/crates/kira))
- Licences: cpal, rodio, kira, fundsp, rtrb, basedrop Apache-2.0 (basedrop README states MIT or Apache-2.0); dasp licence not detected by GitHub. Stars: cpal 4027, rodio 2520, kira 1078, fundsp 1233. dasp last release 2020 (stale). — [cpal](https://github.com/RustAudio/cpal), [rodio](https://github.com/RustAudio/rodio), [kira](https://github.com/tesselode/kira), [basedrop README](https://github.com/micahrj/basedrop)
- basedrop: smart pointers analogous to `Box`/`Arc` that mark their contents for deferred collection on another thread, making them safe to drop on a real-time thread. — [basedrop README](https://github.com/micahrj/basedrop)
- assert_no_alloc: custom allocator that aborts/warns on (de)allocation while disabled for a thread; thread-local flag. — [README](https://github.com/Windfisch/rust-assert-no-alloc)
- Other engines: knyst 0.5.1 (2024-11-25), oddio 0.7.4 (2023-10), dasp_graph 0.11.0 (2020); firewheel-graph (0.7.x seen on docs.rs) and aetherdsp-core are additional graph crates seen in search (maturity unverified). — [knyst](https://crates.io/crates/knyst), [firewheel-graph](https://docs.rs/firewheel-graph/0.7.2/src/firewheel_graph/context.rs.html)
- Examples in the wild: rust-synth keeps its master graph behind a mutex and replaces it wholesale (callback holds the lock for about one buffer; state of old graph lost; small glitch); aetherdsp-core README recommends `arc_swap::ArcSwap` or lock-free structures instead of mutexes; audio-graph-bsd uses rtrb as a wait-free bridge. These are small hobby crates (self-published, unverified quality). — [rust-synth engine.rs](https://docs.rs/crate/rust-synth/0.22.1/source/src/audio/engine.rs), [aetherdsp-core README](https://docs.rs/crate/aetherdsp-core/0.1.4/source/README.md), [audio-graph-bsd README](https://docs.rs/crate/audio-graph-bsd/0.3.0/source/README.md)
- FunDSP `Net` has a real-time-safe backend with commit, the most direct "swap in place" API among surveyed crates. — [fundsp network.rs](https://docs.rs/crate/fundsp/0.23.0/source/examples/network.rs)

### Inferences
- Standard pattern (engineering practice, composite of the above): control thread creates `Box<dyn Effect>` (or basedrop `Owned`), prepares/warms state, pushes a command through rtrb SPSC; the callback pops, starts an equal-power crossfade between old and new, then on completion pushes the old node into a "garbage" queue (or relies on basedrop `Collector::collect()` on a housekeeping thread). Wrap the callback in `assert_no_alloc` in debug builds.
- cpal is maintained (0.18.2, Aug 2026) and is the cross-platform base; kira/rodio are higher-level and may not expose per-effect hot-swap hooks (not verified).

### Gaps
- No single authoritative article on the swap pattern found; kira/rodio effect-swap APIs not checked; cpal 0.18 API changes vs earlier tutorials not checked; Apple Silicon-specific audio-thread priority/time-constraint notes not researched.

---

## Cross-cutting recommendation sketch (inference)
- Fastest PoC: Python or TS MCP sidecar + Faust (CLI/faustwasm) effect compile + offline render/measure loop (pedalboard/librosa/pyloudnorm) + engine process (e.g. Rust cpal+FunDSP, or Web Audio AudioWorklet with faustwasm) with host-side limiter/NaN-scrub/crossfade.
- Rust-migration-friendly: keep effect ABI = WASM module (Faust `-lang wasm` or faust-rs) in wasmtime with epoch deadlines, `rmcp` in-process server, rtrb+basedrop swap. Weigh against Faust LLVM FFI (fast but C++/LLVM weight) and Cmajor (licence cost).
- Unverified items summarised: Faust version/tag discrepancy; Cmajor/Faust compile times; ysfx/WDL licensing; LLM reliability per language; audio-in-MCP client support; CLAP cost on M-series; macro/loudness literature depth.
