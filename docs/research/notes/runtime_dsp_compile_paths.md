# Runtime compilation of LLM-written DSP code: concrete paths for a browser/Node PoC and a native Rust (macOS arm64) host (as of 2026-11-19)

Scope: complements `poc_building_blocks.md` (not repeated: Faust 2.88.0 release, embedding-page backend ranking, faust-types/faust-build static only, nih-faust-jit existence, wasmtime fuel/epoch existence, Cmajor licence, mimium 4.1.1 / Glicol / FunDSP / mlua / rhai names, rtrb/basedrop swap pattern).
Convention: "Cited" = stated by the fetched primary source; "Inference" = my own reasoning; "Gap" = not found / not verified.

---

## 1. libfaust embedding APIs (LLVM / interpreter / wasm), link size, licence, Rust FFI, Rust port

### Takeaway
Three runtime backends exist in libfaust; for a Rust host the realistic options are (1) libfaust-wasm output run in wasmtime, (2) libfaust interpreter or LLVM via a C FFI you write yourself (no ready-made crate exists), or (3) the experimental Rust port `faust-rs`, which already offers a safe `Factory::from_source` API with Interp and Cranelift backends but is not on crates.io and is explicitly experimental. Published compile latency exists only for the interpreter (5-60 ms, M2) from the faust2clap paper; no published LLVM compile-time figures were found.

### Cited Findings
- C++ API names. LLVM: `createDSPFactoryFromString(...)`, `createDSPFactoryFromFile`, `createDSPInstance`, `deleteDSPFactory`, `getSHAKey`, bitcode/IR/machine-code read/write ([embedding manual](https://faustdoc.grame.fr/manual/embedding/)). Interpreter: `createInterpreterDSPFactoryFromString`, `deleteInterpreterDSPFactory`, bitcode read/write, scalar mode only ([embedding manual](https://faustdoc.grame.fr/manual/embedding/)). Wasm: exact signature `wasm_dsp_factory* createWasmDSPFactoryFromString(const std::string& name_app, const std::string& dsp_content, int argc, const char* argv[], std::string& error_msg, bool internal_memory)`, plus `createWasmDSPFactoryFromFile/Boxes/Signals`, `readWasmDSPFactoryFromBitcode`, factories cached by SHA key ([wasm-dsp.h](https://github.com/grame-cncm/faust/blob/master-dev/architecture/faust/dsp/wasm-dsp.h)).
- The manual says wasm outside the browser is JIT-compiled by wasmtime, with `faustwasmtime.cpp` as reference host ([embedding manual](https://faustdoc.grame.fr/manual/embedding/); [architecture/wasmtime](https://github.com/grame-cncm/faust/tree/master-dev/architecture/wasmtime)). `faustwasmtime.cpp` calls `createWasmDSPFactoryFromFile(file,0,NULL,error_msg,true)` and serves HTTP on 127.0.0.1:5510; `faustbench-wasmtime` prints Mframes/sec per 512-sample buffer ([same directory](https://github.com/grame-cncm/faust/tree/master-dev/architecture/wasmtime)).
- Link size. Faust publishes prebuilt LLVM static-library bundles: tag `llvm-23.1.3-1` (2026-10-19), `faust-llvm-23.1.3-1-macos-arm64.tar.xz` = 43,975,120 bytes (about 44 MB compressed); linux-x86_64 65.7 MB; macos-x86_64 48.8 MB; windows 158 MB ([Faust releases](https://github.com/grame-cncm/faust/releases)). Release 2.88.0 (2026-09-09) ships `Faust-2.88.0-arm64.dmg` (272,753,171 bytes) and `faustgen-1.83-arm64.dmg` (33,293,195 bytes), no standalone macOS libfaust zip ([releases](https://github.com/grame-cncm/faust/releases)).
- Third-party size datapoint: cyfaust's LLVM wheel is about 33 MB versus about 8 MB for the interpreter-only build, and the cyfaust table rates interpreter compile "Fast"/runtime "Good", LLVM compile slower/runtime "Best" ([cyfaust-llvm on PyPI](https://pypi.org/project/cyfaust-llvm/)).
- Interpreter compile latency (only published numbers found). faust2clap (IFC-26, Cannes, June 2026; Apple M2, macOS 26.3, REAPER 7.0): reload compile 6 ms (gain), 13 ms (filter), 12 ms (oscillator), 6 ms (delay), 52 ms (reverb); "all tested DSPs compile within 60ms"; per-256-sample-block processing at 48 kHz: filter 0.008 ms, oscillator 0.010 ms, feedback delay 0.009 ms, `dm.zita_light` reverb 0.27 ms (20x headroom vs 5.33 ms deadline) ([faust2clap PDF](https://arxiv.org/pdf/2606.13193), abstract at [arXiv](https://arxiv.org/abs/2606.13193)). Authors: Franchino, Letz, Chowdhury.
- Licence. The Faust repo's `COPYING.txt` states the compiler is under LGPL v2.1 or later ([COPYING.txt](https://raw.githubusercontent.com/grame-cncm/faust/master-dev/COPYING.txt)); GitHub reports the repo licence as NOASSERTION ([GitHub API](https://api.github.com/repos/grame-cncm/faust)). Faust libraries files carry a "GRAME LICENSE" LGPL header, with a `licenses/` directory for exceptions ([faustlibraries repo](https://github.com/grame-cncm/faustlibraries)). `faustwasm` npm package licence: LGPL-2.1 ([npm registry](https://registry.npmjs.org/@grame/faustwasm/latest)). The embedding manual says libfaust may be linked statically or dynamically ([embedding manual](https://faustdoc.grame.fr/manual/embedding/)).
- Rust FFI. crates.io API search for libfaust, faust-sys, faust-ffi, faust-jit, faust-rs, faust-interp returned zero crates (queried 2026-11-19, [crates.io API](https://crates.io/api/v1/crates?q=libfaust)); `nih-faust-jit` (Rust plugin, 42 stars) links libfaust itself: default static `libfaustwithllvm`, or `FAUST_LIB=faust` for dynamic linking on macOS/Linux; no auto-reload (manual "reload" button); LLVM bitcode cache keyed on script content only; stereo only; no soundfile support ([nih-faust-jit README](https://github.com/YPares/nih-faust-jit)). The embedding manual lists `fl-tui` and `faustlive-jack-rs` as Rust projects using the LLVM C API ([embedding manual](https://faustdoc.grame.fr/manual/embedding/)).
- `faust-rs` (Rust port of the compiler): LGPL-2.1+, 2,304 commits, pushed 2026-11-16, no releases, README says "Experimental - work in progress"; backends via `-lang`: asc, c, cpp, rust, julia, mojo, cmajor, codebox, wasm, wast, interp, cranelift (experimental), fir ([faust-rs](https://github.com/grame-cncm/faust-rs)). Workspace crates include `faust` (safe API), `faust-ffi` (C ABI mirroring libfaust), `wasm-ffi`, `interp-ffi`, `cranelift-ffi` ([crates dir](https://github.com/grame-cncm/faust-rs/tree/main/crates)). The `faust` crate is not on crates.io; path/git dependency. API: `Factory::from_source(name, src, &CompileOptions{backend: Backend::Interp | Backend::Cranelift, args, import_dirs})` -> `create_dsp_instance(rate)` -> `Dsp` with `compute(n,&[&in],&mut [&mut out])`, `params()`, `set_param_value(path)`; `Dsp` is Send+Sync; allocation test for compute exists; parameters by "/group/label" path; known gap: `declare` metadata empty for Interp and Cranelift backends; Cranelift "experimental... serialized factory format not yet final" ([embedding-layers doc](https://github.com/grame-cncm/faust-rs/blob/main/docs/embedding-layers-en.md)). The Faust site news item dated 2026-07-22 describes faust-rs as experimental, built with the help of LLM coding assistants ([faust.grame.fr](https://faust.grame.fr/)).
- Version discrepancy: `COPYING.txt` on `master-dev` reads "FAUST compiler, Version 2.94.1" while the latest release found was 2.88.0 (2026-09-09) ([COPYING.txt](https://raw.githubusercontent.com/grame-cncm/faust/master-dev/COPYING.txt); [releases](https://github.com/grame-cncm/faust/releases)).

### Inferences
- A Rust host calling libfaust interpreter via the C API gives 5-60 ms compile on M2-class hardware (inferred from faust2clap, which uses the C++ interpreter factory; same backend). LLVM would add LLVM link weight (about 44 MB compressed bundle) and slower compile; I have no number, so a "within about a second" budget is plausible but unmeasured.
- LGPL-2.1+ with dynamic linking of `libfaust.dylib` is the conventional safe route for a closed or permissively licensed app; static linking triggers relinking obligations. This is not legal advice and no Faust document I fetched states it explicitly.
- Wasm route sidesteps libfaust in the Rust binary entirely: the compiler runs in Node/JS (faustwasm) or an external process and the Rust app only loads wasm (still, faustwasm/libfaust-wasm remains LGPL, so shipping it has the same obligations as any LGPL artefact).

### Gaps
- No published LLVM-backend compile-time numbers; `faust -time` exists but no figures ([Arch man page](https://man.archlinux.org/man/faust.1.en.txt)).
- `llvm-dsp-c.h` / `interpreter-dsp-c.h` signatures not fetched. Faust official licence page returned 404 (`faustdoc.grame.fr/manual/license/`). libfaust thread-safety / real-time statements not found. LLVM licence terms not fetched.

---

## 2. Faust -> WebAssembly in practice (`@grame/faustwasm`), and hosting the wasm in wasmtime/wasmer

### Takeaway
`@grame/faustwasm` 0.22.0 (2026-11-18) is a mature, actively released string-to-AudioWorklet/Node path. The wasm module Faust emits has a small, fully fixed ABI (11 exports, `env` imports for math), so a Rust host with wasmtime/wasmer can instantiate it without JS, but you must supply the math imports, allocate memory and lay out buffers yourself, and read the JSON from linear memory. One compiler artefact (Faust-generated wasm + JSON) can serve both the browser PoC and the Rust host; no existing Rust-host example was found.

### Cited Findings
- Package: version 0.22.0 published 2026-11-18; recent versions 0.20.0 (11-02), 0.20.1 (11-07), 0.20.2 (11-11), 0.21.0 and 0.21.1 (11-15); LGPL-2.1; unpacked size about 32 MB; only dependency `@types/emscripten` ([npm registry](https://registry.npmjs.org/@grame/faustwasm)). README asks for Node 16+, ships `libfaust-wasm.wasm/.js/.data` (Faust libraries as virtual FS) ([README](https://github.com/grame-cncm/faustwasm)).
- API: `instantiateFaustModuleFromFile`, `LibFaust`, `FaustCompiler` (`createMonoDSPFactory(name, code, args)`, `createPolyDSPFactory`, async, calls `WebAssembly.compile`, caches factories by sha256), `FaustMonoDspGenerator`, `FaustPolyDspGenerator` (poly via `[nvoices:N]`; `keyOn/keyOff/midiMessage/ctrlChange/pitchWheel/setParamValue`), `createFaustNode`, `FaustAudioWorkletNode`, `FaustOfflineProcessor` / `createOfflineProcessor` (`render(inputs, ...)`, `compute(in[], out[])`, `setParamValue(path, v)`, `getParams()`), `createFFTNode`, `FaustSvgDiagrams`, `WavEncoder`; `FaustScriptProcessorNode` deprecated ([README](https://github.com/grame-cncm/faustwasm); sources [FaustCompiler.ts](https://github.com/grame-cncm/faustwasm/blob/master/src/FaustCompiler.ts), [FaustOfflineProcessor.ts](https://github.com/grame-cncm/faustwasm/blob/master/src/FaustOfflineProcessor.ts)). README example compiles `pm.djembe` and renders 192000 frames at 48 kHz offline in Node ([README](https://github.com/grame-cncm/faustwasm)).
- Wasm ABI (from the backend source): internal memory (module exports `memory`; flags `wasm-i`/plain `wasm`, mono) or external memory (imports `env.memory`; `wasm-e`, poly). JSON description string sits in a data segment at offset 0. Exports are exactly 11 functions: `compute, getNumInputs, getNumOutputs, getParamValue, getSampleRate, init, instanceClear, instanceConstants, instanceInit, instanceResetUserInterface, setParamValue`, plus `memory` if internal. Signatures: `init/instanceConstants/instanceInit(dsp:i32, sr:i32)`; `instanceClear/instanceResetUserInterface(dsp)`; `setParamValue(dsp, index:i32, value:f32)`; `getParamValue(dsp, index) -> f32`; `compute(dsp, count:i32, inputs:ptr, outputs:ptr)`. Math is wasm intrinsics or `env` imports ([wasm_code_container.cpp](https://github.com/grame-cncm/faust/blob/master-dev/compiler/generator/wasm/wasm_code_container.cpp); [wasm_instructions.hh](https://github.com/grame-cncm/faust/blob/master-dev/compiler/generator/wasm/wasm_instructions.hh)).
- Imports supplied by faustwasm (module `env`): `memory`, `memoryBase: 0`, and math functions prefixed `_` mapped to `Math.*`: `_sinf, _cosf, _expf, _logf, _log10f, _powf, _sqrtf, _floorf, _ceilf, _roundf, _atan2f, _remainderf, _tanhf` (non-exhaustive), `_max_f/_min_f`, and double variants without the `f` (`_sin, _exp, _pow, _max_, _min_` ...) ([FaustWasmInstantiator.ts](https://github.com/grame-cncm/faustwasm/blob/master/src/FaustWasmInstantiator.ts)). A wasmtime/wasmer host must provide each as a host function.
- Parameter addressing: the JSON `ui` items carry `address` ("/group/label"), and `item.index` (the byte offset in the DSP struct); faustwasm builds `fPathTable[alias] = item.index` and calls `api.setParamValue(dsp, index, value)` ([FaustWebAudioDsp.ts](https://github.com/grame-cncm/faustwasm/blob/master/src/FaustWebAudioDsp.ts), lines ~1011-1032, ~2292). The architectures manual lists the JSON fields `name, filename, version, compile_options, library_list, include_pathnames, inputs, outputs, meta, ui`; items have `type, label, shortname, address, meta, init, min, max, step` and a separate `memory_layout` ([architectures manual](https://faustdoc.grame.fr/manual/architectures/)). The `index` field is used by faustwasm but is not listed in that manual excerpt.
- Mono memory layout used by faustwasm: DSP struct at address 0, size = JSON `size`; then `inputs` pointer array (numInputs x ptrSize), `outputs` pointer array (numOutputs x ptrSize), then input channel buffers then output buffers (`bufferSize * sampleSize` each); ptrSize equals sampleSize; wasm memory initial pages computed as `(size + (in+out)*(ptrSize + bufferSize*sampleSize)) / 65536`, doubled; poly uses at least 4 voices ([FaustWebAudioDsp.ts `initMemory`](https://github.com/grame-cncm/faustwasm/blob/master/src/FaustWebAudioDsp.ts); [FaustWasmInstantiator.ts](https://github.com/grame-cncm/faustwasm/blob/master/src/FaustWasmInstantiator.ts)). The host reads JSON from linear memory at offset 0 before the DSP struct overwrites it (comment in backend source above).
- Native C++ host precedent: `faustwasmtime.cpp` and `faustbench-wasmtime` in the Faust repo, built on `wasm_dsp_factory` ([architecture/wasmtime](https://github.com/grame-cncm/faust/tree/master-dev/architecture/wasmtime)).
- Wasmtime crate versions on crates.io: 51.0.0-rc.1 (2026-11-19, pre-release); wasmer 7.5.0 (2026-10-01) ([crates.io wasmtime](https://crates.io/api/v1/crates/wasmtime); [crates.io wasmer](https://crates.io/api/v1/crates/wasmer)).
- A related alternative inside faustwasm: `FaustCmajor.ts` exists in the repo source tree (Cmajor output path) ([src dir](https://github.com/grame-cncm/faustwasm/tree/master/src)).

### Inferences
- A Rust host implementation outline: `Engine` -> `Module::new(wasm_bytes)` (or `precompile_module` on a worker thread) -> `Linker` defining `env.memory`/`env.memoryBase` and ~40 math host functions (as plain Rust closures; or better, ask the compiler for wasm intrinsics where possible) -> read JSON at offset 0 -> `init` -> per block: write inputs into the input buffers, call `compute`, read outputs. This is feasible from the ABI documented above; I found no existing Rust example.
- Using the identical `(wasm, JSON)` artefact for browser (AudioWorklet via faustwasm) and Rust (wasmtime) is possible because the export surface is the same; the main difference is the host implementing the memory/buffers, imports and parameter writes by hand.
- Latency: `WebAssembly.compile` plus libfaust-wasm compile time is not published; expect it to be dominated by the Faust front-end and library loading in the 100 ms - several hundred ms range for typical effects (guess; not measured).

### Gaps
- No published in-browser compile-latency figure for faustwasm. No known Rust (wasmtime/wasmer) host for Faust wasm found (web searches returned only generic wasmtime embedding material). Exact `index` semantics in JSON are inferred from faustwasm source usage, not from the JSON spec page. `wasmtime-dsp.h` (404) and the details of `faustwasmtime.cpp` imports were not read.

---

## 3. Native hosts doing runtime Faust compilation: swap, state reset, parameters, errors

### Takeaway
Only faust2clap's dynamic mode, nih-faust-jit, and mimium (not Faust) yielded verifiable details on swap behaviour. The faust2clap authors say plainly that their swap is not glitch-free (inline compile on the audio thread, 5-60 ms discontinuity) and propose double buffering as future work; their parameter identity scheme (address-based, not index-based) is the key transferable idea.

### Cited Findings
- faust2clap dynamic mode: uses the libfaust interpreter backend; an `efsw` file watcher sets an atomic flag; the audio thread "performs inline recompilation via the interpreter"; "a brief discontinuity occurs during recompilation, typically lasting 5-60ms"; authors acknowledge this violates real-time constraints and plan background-thread compilation with double-buffered DSP instances; mono only (no poly hot-reload); macOS only; parameter identity is mapped by semantic address, so values and host automation survive a reload if addresses are unchanged, while a renamed address resets to default; instrument/effect classification heuristic by input count with metadata override; 32/64-bit host buffers converted at runtime ([faust2clap PDF](https://arxiv.org/pdf/2606.13193)).
- nih-faust-jit: manual "Set or reload DSP script" button; LLVM bitcode cache keyed on script content only (not imports); GUI parameter changes not persisted; stereo only; some knob/log/exp metadata ignored ([README](https://github.com/YPares/nih-faust-jit)).
- DawDreamer (Python): `set_dsp_string` loads Faust code from a string; stdlib imported automatically; `compile()` available to catch syntax errors early; parameters addressed by path or integer index with `get_parameters_description()`; Faust parameters are not normalised to 0-1; compiles via LLVM JIT and must be imported before JAX/other LLVM users to avoid a crash caused by LLVM global-state conflicts (web-search result summaries only; the docs page https://dbraun.github.io/DawDreamer/user_guide/faust_processor.html redirects to http://dirt.design/DawDreamer/user_guide/faust_processor.html and was not fetched, so secondary).
- faustgen~ (Max/MSP) and `faustgen2~`: use libfaust with LLVM JIT to compile Faust code on the fly inside the host; the Pd version is by agraef/Guillot ([Cycling'74 forum](https://cycling74.com/forums/faustgen-llvm-powered-faust-embedded-compiler-as-an-external-for-maxmsp); [pd-faustgen](https://www.github.com/agraef/pd-faustgen)). The embedding page lists FaustLive, JUCE integration, Faust for Csound, SuperCollider FaustGen, DawDreamer, cyfaust among the projects ([embedding manual](https://faustdoc.grame.fr/manual/embedding/)).

### Inferences
- For an LLM-driven engine: compile on a worker thread, instantiate the new DSP there, swap by atomic pointer in the audio callback, retire the old instance off-thread (same pattern used by mimium below; see section 7), key parameters by `address`/shortname rather than index, and carry parameter values across by address.
- Errors: all libfaust factory functions return an `error_msg` string (wasm signature above), which is directly usable as LLM feedback.

### Gaps
- Not found / not fetched: Zrythm, Radium, Bespoke, plugdata/Pure Data `faust~` details, FaustLive swap semantics, faustgen~ state reset behaviour (no documentation page located; a search for Zrythm + Faust found nothing), JUCE-based Faust hosts beyond the `juce_faustllvm` module name appearing in search results ([JUCE forum](https://forum.juce.com/t/juce-faustllvm-module-jit-compile-faust-dsps-as-audioprocessors/14462), not read).

---

## 4. What Faust expresses well and badly (stdlib coverage)

### Takeaway
The stdlib (faustlibraries repo, HEAD 2026-11-17, `filters.lib` v1.13.6) covers compressors/limiters (including lookahead), envelope followers, loudness meters (LUFS), EQ/shelf filters, ADAA saturators and wavefolders, delays, many reverbs, phaser/flanger and drum voices. Weak spots: no block FFT (only sliding per-sample FFT), no real oversampling library, basic pitch shifting, soundfile handled by an architecture-provided primitive, limited chorus.

### Cited Findings
- Library prefixes: `co` compressors, `an` analyzers, `fi` filters, `ef` misceffects (not "effects"), `de` delays, `re` reverbs, `pf` phaflangers, `pm` physmodels, `sy` synths, `os` oscillators (NOT oversampling), `aa` aanl, `so` soundfiles, `sp` spats, `ve` vaeffects, `en` envelopes, `wd` wdmodels, `fd` fds, `ho` hoa ([libraries index](https://faustlibraries.grame.fr/)).
- Compressors (`co.`): `FFcompressor_N_chan`, `FBcompressor_N_chan`, `FBFFcompressor_N_chan`, `RMS_FBFFcompressor_N_chan`, `compressor_mono/stereo`, `compressor_lad_mono`; limiters `limiter_1176_R4_mono/stereo`, `limiter_lad_N/mono/stereo/quad`, `limiter_lad_bw` (lookahead brickwall); expanders `expander_N_chan`, `expanderSC_N_chan` (strength 100 = gating); multiband `xfer_ott` ([compressors lib](https://faustlibraries.grame.fr/libs/compressors/)).
- `ef.`: `transpose` (two delay lines), `transpose_windowed`, `granular`, `doppler_shift`; saturation `cubicnl`, `cubicnl_nodc`, `softclipQuadratic`, `wavefold`; `echo`, `reverseEchoN`, `tapeStop`; `gate_mono/stereo`; no flanger/phaser/chorus in `ef.` ([misceffects lib](https://faustlibraries.grame.fr/libs/misceffects/); function headings in [misceffects.lib source](https://github.com/grame-cncm/faustlibraries/blob/master/misceffects.lib)).
- `aa.` (ADAA): first/second-order antiderivative saturators (`hardclip`, `cubic1`, `parabolic`, `hyperbolic`, `sinarctan`, `tanh1`, `arctan`, `asinh1`...), wavefolders `triangleFold1/2`, `sineFold1/2`; caveats: half-/one-sample delay, double precision recommended, best combined with low-factor oversampling, wavefolders alias more ([aanl lib](https://faustlibraries.grame.fr/libs/aanl/)).
- Oversampling: grep of the library repo at HEAD (2026-11-17) finds no oversampling function in the standard libraries, only internal oversampled stages in `ve.` effects and a polyphase interpolator in `analyzers.lib` ([faustlibraries source](https://github.com/grame-cncm/faustlibraries)).
- `an.`: `amp_follower`, `amp_follower_ud`, `amp_follower_ar`, `abs/ms/rms_envelope_*`, `zcr`, `pitchTracker`, `spectralCentroid`, octave/third-octave analyzers, `goertzel`, window functions, sliding `an.fft`/`an.ifft` ("Sliding FFTs that compute a rectangularly windowed FFT each sample"), `rfft_analyzer_*`, `spectral_flux`, `loudness_momentary/shortterm/integrated`, `meansquare2lufs` ([analyzers.lib source](https://github.com/grame-cncm/faustlibraries/blob/master/analyzers.lib)).
- `fi.`: `low_shelf`, `high_shelf`, `peak_eq`, `peak_eq_cq`, `peak_eq_rm`, `spectral_tilt` ([filters.lib source](https://github.com/grame-cncm/faustlibraries/blob/master/filters.lib)). `de.`: `delay`, `fdelay`, `sdelay`, `fdelaylti/ltv`, `fdelay[N]`, `fdelay[N]a` ([delays.lib source](https://github.com/grame-cncm/faustlibraries/blob/master/delays.lib)).
- `re.`: `jcrev`, `satrev`, `fdnrev0`, `zita_rev1_stereo`, `zita_rev1_ambi`, `vital_rev`, `mono_freeverb/stereo_freeverb`, `dattorro_rev`, `jpverb`, `greyhole`, `springreverb`, `valhallaSupermassive`, `kb_rom_rev1` ([reverbs.lib source](https://github.com/grame-cncm/faustlibraries/blob/master/reverbs.lib)). `pf.`: `flanger_mono/stereo`, `vibrato2_mono`, `phaser2_mono/stereo` ([phaflangers.lib source](https://github.com/grame-cncm/faustlibraries/blob/master/phaflangers.lib)). `sy.`: `kick`, `clap`, `hat`, `popFilterDrum`, `dubDub`, `sawTrombone`, `combString`, `additiveDrum`, `fm` ([synths.lib source](https://github.com/grame-cncm/faustlibraries/blob/master/synths.lib)). `ve.`: `moogLadder`, `wah4`, `crybaby`, `vocoder` ([vaeffects.lib source](https://github.com/grame-cncm/faustlibraries/blob/master/vaeffects.lib)).
- `soundfile` primitive: reads externally defined resources; returns last sample if index is out of range; unloadable file gives 1-channel 1024-frame silence; a soundfile with C channels gives 2+C outputs ([syntax manual](https://faustdoc.grame.fr/manual/syntax/); [soundfiles lib](https://faustlibraries.grame.fr/libs/soundfiles/)). `rwtable` allows dynamic table updates; `waveform` is a fixed literal list ([syntax manual](https://faustdoc.grame.fr/manual/syntax/)).
- Multirate: `ondemand`, `upsampling`, `downsampling` primitives are experimental; Faust news item (2026-07-22) lists them among faust-rs experiments; IFC 2024 talk ([Ondemand.pdf](https://faust.grame.fr/community/ifc/2024/Ondemand.pdf)). faust-rs: large FFTs expand to scalar butterflies increasing compile time; FFT via `libraries/interleave.lib` ([faust-rs README](https://github.com/grame-cncm/faust-rs)). The interval-analysis safety is "quite imperfect", so bad code may still crash at runtime ([benchmark README](https://github.com/grame-cncm/faust/blob/master-dev/tools/benchmark/README.md)).

### Inferences
- Faust covers essentially every effect in a typical toolbox (comp, limiter, EQ, saturation, delay, reverb, flanger, phaser, gate, de-esser built from filters+followers, LUFS meter). Chorus must be hand-built from `de.fdelay*` + LFO; oversampling must be hand-built (or use `aa.` ADAA).
- Block-based spectral effects (vocoder-type phase vocoder, high-quality pitch shifting) are poorly suited: `an.fft` is sliding per-sample; `ef.transpose` is a delay-line pitch shifter.

### Gaps
- Not verified: whether C++ Faust 2.8x already ships `ondemand/upsampling/downsampling` in a released compiler (found only in faust-rs news and a 2024 talk); MIDI/event handling specifics; quality evaluation of `ef.transpose` (no listening or published measurements found).

---

## 5. Faust parameter metadata for auto-generated UI

### Takeaway
Everything needed for slider UI is in the JSON `ui` tree: widget type, `label`, `shortname`, `address`, `init/min/max/step`, and a `meta` list. Standard metadata keys cover unit, scale, style, tooltip, hidden; there is no built-in "macro/strength" key, so that must be a project convention (e.g. a custom `[macro:1]` key or a reserved label).

### Cited Findings
- Widgets: `hslider/vslider/nentry(label, init, min, max, step)`, `button`, `checkbox`, groups `hgroup/vgroup/tgroup`; continuous controls need declared ranges, and range may affect memory allocation (delay line size) ([syntax manual](https://faustdoc.grame.fr/manual/syntax/)).
- Metadata is written in the label: `"foo[key1: val 1][key2: val 2]"`, stripped from the label and delivered via `UI::declare()` ([syntax manual](https://faustdoc.grame.fr/manual/syntax/)). Documented keys: `[unit:xx]`, `[scale:log|exp]`, `[style:knob]`, `[style:menu{'A':0;'B':1}]`, `[style:radio{...}]`, `[style:led]`, `[style:numerical]`, `[tooltip:xx]`, `[hidden:0|1]`, `[acc: a b c d e]`, `[gyr: ...]` ([syntax manual](https://faustdoc.grame.fr/manual/syntax/)). Stdlib demos use ordering prefixes like `"[0] Amount [style:knob]"` ([demos.lib](https://github.com/grame-cncm/faustlibraries/blob/master/demos.lib)).
- JSON example: `vgroup "Oscillator"` with hslider `freq` (address `/Oscillator/freq`, init 600, min 20, max 2000) and `volume` (unit dB, min -96, max 0); MapUI accepts labels, shortnames or paths and the manual recommends shortnames or paths because labels can collide ([architectures manual](https://faustdoc.grame.fr/manual/architectures/)). Global metadata via `declare name "..."` (JSON `meta`) ([architectures manual](https://faustdoc.grame.fr/manual/architectures/)).
- faustwasm exposes `getParams()` / `setParamValue(path, value)` on the offline processor ([FaustOfflineProcessor.ts](https://github.com/grame-cncm/faustwasm/blob/master/src/FaustOfflineProcessor.ts)). faust-rs `declare` metadata is empty for Interp/Cranelift, but control-level metadata unaffected ([embedding-layers doc](https://github.com/grame-cncm/faust-rs/blob/main/docs/embedding-layers-en.md)).

### Inferences
- Convention for a host: require exactly one control with shortname/label `strength` (or custom `[macro:1]`), and treat remaining `hslider/checkbox/nentry` (<= N) as options; `[style:menu{...}]` gives enum options; `[unit:dB]` and `[scale:log]` drive slider mapping.

### Gaps
- `[midi:..]`, `[osc:..]`, `[nvoices]` metadata semantics were not read in this pass (syntax page excerpt did not include them in fetched range). The syntax-page fetch beyond 100000 chars was read once; earlier parts partly truncated.

---

## 6. Rust-native alternatives that avoid libfaust

### Takeaway
None offers Faust-level LLM familiarity plus a mature stdlib. mimium is the only Rust-native audio DSL with a documented state-preserving hot swap, but it is early-stage with little public code. A small-language Cranelift JIT is a build-it-yourself option; embedded TinyCC has no maintained Rust binding; the wasm-toolchain routes (AssemblyScript) have no published compile times.

### Cited Findings
- mimium-lang 4.1.1 (crates.io, 2026-05-07, MPL-2.0; 15,921 downloads); repository `mimium-org/mimium-rs` 74 stars, "still early stage of the development"; hot reload without audio discontinuity, delay/reverb tails preserved; Rust plugin system; deps include `wasmtime ^27.0`, `wasm-encoder`, `wat`, `wasm-bindgen`, `libloading`, `state-tree` ([crates.io](https://crates.io/api/v1/crates/mimium-lang); [GitHub README](https://github.com/mimium-org/mimium-rs); [deps API](https://crates.io/api/v1/crates/mimium-lang/4.1.1/dependencies)).
- mimium wasm runtime (source of `engine.rs` 4.1.1): `WasmEngine` with `load_module`/`load_precompiled_module`, per-sample `dsp` call, reused arg/result buffers to avoid allocation, `try_hot_swap` swaps the prepared engine with `std::mem::replace` in the RT callback and sends the old engine to a non-RT thread; state migrated using `state_tree::patch::apply_patches`; commit step still allocates (`to_vec`, `clone`, `resize`); no fuel/epoch configuration in that file ([engine.rs](https://docs.rs/crate/mimium-lang/4.1.1/source/src/runtime/wasm/engine.rs); [state-tree README](https://docs.rs/crate/state-tree/4.0.2/source/README.md)).
- Crates.io versions (2026-11-19): rhai 1.27.0 (2026-10-21), mlua 0.12.2 (2026-10-03), `cranelift-jit` 0.138.0-rc.1 (2026-11-19), `tcc` crate 0.1.0 (2019-06-13, stale) ([crates.io API](https://crates.io/api/v1/crates/cranelift-jit)). `cranelift-jit` README calls itself "extremely experimental"; classic tutorial is the SimpleJIT demo ([cranelift-jit README via docs.rs](https://docs.rs/crate/cranelift-jit/0.131.1/source/README.md)). Rust `libtcc` binding last release May 2020 and requires external tcc ([lib.rs/libtcc](https://www.lib.rs/crates/libtcc)); a TinyCC developer reported 1-2 ms to JIT a very basic function (anecdotal) ([tinycc-devel](https://lists.libreplanet.org/archive/html/tinycc-devel/2020-12/msg00128.html)); TinyCC documents `tcc_compile_string` / `TCC_OUTPUT_MEMORY` ([TinyCC docs](https://www.mintlify.com/TinyCC/tinycc/api/overview)).
- AssemblyScript: Node API `asc.main()` and in-memory `compileString`; browser builds exist; no timing data ([asc compiler docs](https://assemblyscript.org/compiler.html); [Node frontend README](https://cdn.jsdelivr.net/npm/@eqlabs/assemblyscript@0.0.0-alpha.1676898497/cli/README.md)).
- LuaJIT audio: Vult comparison reports 1000 s rendering takes 2.77 s (C++11) vs 3.55 s (LuaJIT with FFI arrays) ([Vult blog](https://vult-dsp.github.io/vult/blog/lua)); a LuaJIT list report of 27.7 s vs 7.0 s for per-sample synth code ([freelists](https://freelists.org/post/luajit/Audio-synthesis-with-LuaJIT-and-performance)).
- Wasm genish.js paper (WAC 2022 paper 56): the browser-JIT dropout problem when graphs change; the specific performance figures were NOT verified and are omitted ([WAC 2022 paper 56](https://zenodo.org/record/6767578/files/WAC_2022_paper_56.pdf)). (Note: the earlier search summary tying this URL to "Audio Anywhere" was wrong; the paper is "Dynamic Per-Sample Processing with WebAssembly".)

### Inferences
- LLM familiarity: Faust has large public corpus (stdlib, demos, IFC material) and Grame itself has an LLM guidance page (see `poc_building_blocks.md`); mimium, Glicol and custom DSLs have much less. For safety, embedded interpreters (rhai/Lua) are sandboxable but per-sample slow; Cranelift/wasm JIT with fuel/epoch gives bounded execution.
- A Cranelift JIT for a tiny expression language is feasible but means writing the language, parameter declaration syntax, and a library of DSP blocks yourself.

### Gaps
- No Glicol runtime-embedding detail read in this pass. No published per-sample Lua cost in Rust embedding (mlua), no cold-start timings for AssemblyScript/Zig/Rust-to-wasm. Zig route not researched.

---

## 7. Wasm in a real-time audio callback

### Takeaway
Wasmtime's steady-state cost is roughly 2.4x native on a generic scalar benchmark (x86-64), but fuel costs more than epochs (docs say about 10% for epochs). Pre-compiled `.cwasm` makes loading fast, but dynamic LLM code must still be compiled once per swap, off-thread. No published audio-callback measurements for wasmtime-hosted DSP on Apple Silicon were found.

### Cited Findings
- Wasmtime docs: epoch interruption "has been measured at around a 10% slowdown"; fuel "imposes more overhead ... than epochs do" and is "completely deterministic"; epochs are non-deterministic (wall-time based) ([interrupting Wasm](https://docs.wasmtime.dev/examples-interrupting-wasm.html)). Informal Zulip figures: fuel 15-40% overhead (Zulip anecdotes surfaced via search; secondary, URLs not re-verified), epochs 2-15% from disabling them.
- Cross-runtime benchmark (libsodium suite, x86-64 Ryzen, Linux, 2026-06-23): Wasmtime 46.0.0 geometric-mean 2.41x native (2.67x in 2024 with 22.0.0, 2.54x in 2025 with 34.0.0); 1.46x with `wide_arithmetic`; no aarch64 results, no compile-latency results ([00f.net](https://00f.net/2026/06/23/webassembly-runtimes-2026/)).
- Pre-compilation: `engine.precompile_module` produces `.cwasm`, loaded with `Module::deserialize_file`; `Module::deserialize` is `unsafe` and requires unmodified trusted output; compatibility requires same wasmtime version and CPU features; one third-party datapoint: a 30 MB CPython module about 350 ms to compile vs 4 ms to deserialize ([wasmtime serialize example](https://docs.wasmtime.dev/examples-rust-serialize.html); [pre-compiling](https://docs.wasmtime.dev/examples-pre-compiling-wasm.html); [Erlang wasmtime doc](https://repo.hex.pm/preview/erlang_wasmtime/0.1.1/docs/precompiled.md)).
- Production-style users found: mimium's wasmtime runtime (section 6); Faust's `faustbench-wasmtime` / `faustwasmtime`. Other production audio users of wasmtime: not found.

### Inferences
- Faust wasm is block-based (`compute(dsp, count, in, out)`), so per-call overhead is amortised, unlike mimium's per-sample calls; epoch interruption (a timer thread bumping the engine epoch) is the cheaper guard for a hot audio loop; fuel is better for offline validation where determinism and a hard budget matter. Run validation render offline in a separate `Store` with fuel, and the live instance with epoch deadlines.
- Avoid allocation/locks in the callback: pre-allocate the Store, preresolve typed function handles (as mimium does), no `Linker` instantiation or `Module` compilation on the audio thread; drop the old instance off-thread.

### Gaps
- No measured wasmtime audio-callback overhead on Apple Silicon found; no published fuel-vs-epoch numbers for audio-shaped workloads; wasmtime `cranelift` compile latency for typical Faust modules not found.

---

## 8. Browser/Node PoC: offline rendering and Node-to-browser bridging

### Takeaway
For measurement, the simplest browser-free path is faustwasm's `FaustOfflineProcessor` in Node (same compiler and wasm as the live path). Bridging a Node MCP server to a browser audio page is a well-trodden WebSocket pattern, but no existing example does exactly "MCP -> Web Audio effect chain with measurement".

### Cited Findings
- `FaustOfflineProcessor.render(inputs, ...)` renders in Node; README example renders 192000 frames at 48 kHz for `pm.djembe` ([faustwasm README](https://github.com/grame-cncm/faustwasm)); the processor also provides `compute`, `setParamValue(path, value)`, `getParams()` ([FaustOfflineProcessor.ts](https://github.com/grame-cncm/faustwasm/blob/master/src/FaustOfflineProcessor.ts)).
- Existing MCP bridges: `strudel-mcp-bridge` (MCP server pushes code over WebSocket ws://localhost:3001 to a browser extension running Strudel) ([LobeHub listing](https://lobehub.com/mcp/phildougherty-strudel-mcp-bridge)); `Bifrost` (Node daemon bridging MCP tool calls to browser tabs over WebSocket) ([Bifrost](https://business-maps.github.io/bifrost)); `@mcp-web/bridge` (Node bridge using `ws`) ([socket.dev](https://socket.dev/npm/package/@mcp-web/bridge)); `webear` (MCP server plus browser SDK capturing live AudioContext output via MediaRecorder and HTTP upload, not WebSocket) ([GitHub](https://github.com/asume21/webear)).

### Inferences
- The Node offline processor runs the same Faust wasm as the live worklet and as a Rust host would, so it is a natural measurement harness; OfflineAudioContext suitability for custom worklets was not verified.

### Gaps
- Did not verify OfflineAudioContext + AudioWorklet specifics in this pass; the listed MCP bridges were not inspected for quality or security (only search summaries).

---

## Overall comparison table (summary of the above)

| Path | Runs in | Compile latency (published) | Size / licence | Swap/state evidence | Status |
|---|---|---|---|---|---|
| libfaust interpreter (C API) | Rust via own FFI | 5-60 ms, M2 ([faust2clap](https://arxiv.org/pdf/2606.13193)) | about 8 MB (cyfaust build); LGPL-2.1+ | inline swap with 5-60 ms gap in faust2clap | mature C++; no Rust crate |
| libfaust LLVM | Rust via own FFI (nih-faust-jit as reference) | not found | about 44 MB compressed static bundle ([releases](https://github.com/grame-cncm/faust/releases)); LGPL | nih-faust-jit manual reload | mature; heavy |
| Faust wasm + wasmtime | Rust (wasmtime) / browser (faustwasm) | not found | faustwasm about 32 MB unpacked, LGPL-2.1 | build it (mimium pattern) | ABI documented, no Rust example |
| faust-rs (Interp/Cranelift) | Rust-native | not found | LGPL-2.1+ | n/a | experimental, not on crates.io |
| mimium | Rust-native | not found | MPL-2.0 | state-tree migration, hot swap | early stage, small corpus |
| Cranelift custom JIT / TinyCC / AssemblyScript | Rust | anecdotal only | varies | DIY | build-it-yourself |
