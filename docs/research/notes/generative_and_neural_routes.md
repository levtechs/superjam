# Generative and neural routes to text-driven instrument tone (state of the art as of Nov 2026)

Conventions: "(recent)" = 2025-2026 item. "(search-only)" = seen in a search result snippet but not opened on a primary page; treat as lower confidence. Items I could not verify are in Gaps.

## 1. Text-to-audio models for one-shot / loop generation (Stable Audio family, AudioLDM2, MusicGen, Tango, 2025-26 models)

### Takeaway
Open text-to-audio models are now fast enough (sub-10 s on laptop/phone for short clips, ~1-3 s for 2026 Stable Audio 3 small models) to generate one-shot candidates offline, but none of the official model cards claim drum-one-shot quality, none documents a continuous "strength" re-timbre mode on a given kick, and the output is a static audio file, not a playable parameterised effect. Licences are mostly non-commercial or Stability Community License, which is acceptable for a PoC.

### Cited Findings
- Stable Audio Open Small (SAO Small): 0.5B params, up to 11 s stereo at 44.1 kHz, Stability AI Community License (commercial use needs a separate agreement per the card), "better at generating sound effects and field recordings than music"; card gives no latency figures and lists text-to-audio only. — [HF card](https://huggingface.co/stabilityai/stable-audio-open-small)
- SAO Small speed provenance: Adversarial Relativistic-Contrastive (ARC) post-training of Stable Audio Open yields ~75 ms for ~12 s of 44.1 kHz stereo on an H100 and ~7 s on a mobile edge device; abstract page gives no quality metrics. — [arXiv 2505.08175](https://arxiv.org/abs/2505.08175) (recent, 2025)
- Stable Audio Open 1.0: ~1B params, up to 47 s stereo 44.1 kHz, Community License; trained on 486,492 recordings (472,618 Freesound + 13,874 FMA; CC0/CC-BY/CC-Sampling+), T5-base text encoder; weaker on music than SFX; card says nothing on drums. — [HF card](https://huggingface.co/stabilityai/stable-audio-open-1.0)
- Apple-silicon ports of SAO Small: Core ML package 1.41 GB, ~1200 MB peak RAM, DiT on `cpuOnly`, text-to-audio only, no timings on card — [Core ML port](https://huggingface.co/mlboydaisuke/Stable-Audio-Open-Small-CoreML). MLX port: ~4-6 GB RAM, defaults 5 s / 8 steps, options are prompt/duration/steps/CFG/seed/sampler only (no audio input documented), no timings — [stable-audio-mlx](https://github.com/sandst1/stable-audio-mlx). A search summary attributed "12 s in ~1 s on iPhone 17 Pro" to the Core ML port's author (demo claim, not independent; search-only).
- Stable Audio 3 (recent, May 2026): Small SFX, Small and Medium are open weights, Large is API/enterprise only; Stability says Community License (outputs owned by user; organisations above $1M annual revenue need Enterprise licence); Small 459M params up to 2 min, Medium 1.4B up to 6:20, Large 2.7B (the 2.7B/1.4B/459M figures are from a Stability researcher's post). — [Stability announcement](https://stability.ai/news-updates/meet-stable-audio-3-the-model-family-built-for-artistic-experimentation-with-open-weight-models); [paper arXiv 2605.17991](https://arxiv.org/abs/2605.17991); [author post](https://artintech.substack.com/p/stable-audio-3-explained-in-5-figures)
- Stable Audio 3 speed: <2 s on H200 and "less than a few seconds on a MacBook Pro M4" for the family; author post says Small makes 120 s of audio in 5.92 s on a MacBook Pro M4 (~3 s with CoreML). — [paper](https://arxiv.org/abs/2605.17991); [model card](https://huggingface.co/stabilityai/stable-audio-3-small-sfx); [author post](https://artintech.substack.com/p/stable-audio-3-explained-in-5-figures)
- Stable Audio 3 Small SFX card: 0.6B params (F32 safetensors; other sources say 459M, a discrepancy), gated, includes components under Gemma Terms of Use; supports text-to-audio and inpainting ("targeted audio editing and continuation of short recordings"); card does not mention audio-to-audio, init audio, drums or one-shots. Variable-length output means short sounds avoid the cost of full-length generation. — [HF card](https://huggingface.co/stabilityai/stable-audio-3-small-sfx); [paper](https://arxiv.org/abs/2605.17991)
- Stable Audio 3: LoRA fine-tuning documentation is published for Small and Medium (so a small drum-sample LoRA is possible, but the requester has no training data/time). — [Stability announcement](https://stability.ai/news-updates/meet-stable-audio-3-the-model-family-built-for-artistic-experimentation-with-open-weight-models)
- An MLX port of SA3 Small SFX shows `ref_audio="path_to_audio.wav"` in its example; the page does not explain what it does, so audio-conditioned generation is unconfirmed. — [mlx-community port](https://huggingface.co/mlx-community/stable-audio-3-small-sfx)
- stable-audio-tools training/inference code is MIT; model types include `diffusion_cond_inpaint` and `diffusion_autoencoder`; the README page does not mention init_audio or MPS. — [repo](https://github.com/Stability-AI/stable-audio-tools)
- MusicGen small: code MIT, weights CC-BY-NC 4.0; 0.6B (family 300M/1.5B/3.3B), 32 kHz mono; a melody-conditioned variant exists (chroma conditioning, not timbre control); no percussion-specific statement. — [HF card](https://huggingface.co/facebook/musicgen-small)
- TangoFlux: "non-commercial research use only", also bound by SAO, WavCaps and dataset licences; up to 30 s at 44.1 kHz; default 25 steps; no timing on card. — [HF card](https://huggingface.co/declare-lab/TangoFlux)
- AudioLDM2: cc-by-nc-sa-4.0; 1.1B total (350M UNet); examples at 16 kHz, 200 steps; card documents only text-to-audio. — [HF card](https://huggingface.co/cvssp/audioldm2)
- Drum quality evidence: a search for direct SAO kick/snare one-shot evaluations found none. A May 2026 paper fine-tunes a pre-trained text-to-audio model (base not named in abstract) so that drum MIDI is rendered with the timbre of a reference clip; it needs training on a paired dataset and the abstract doesn't say loops vs one-shots. — [Break-the-Beat, arXiv 2605.14555](https://arxiv.org/abs/2605.14555) (recent)
- Related drum-accompaniment work reports poor audio quality/artefacts from its own dataset, i.e. drum generation is not a solved problem for general T2A models (search-only). — [DARC, arXiv 2601.02357](https://arxiv.org/pdf/2601.02357)

### Inferences
- For "generate from scratch" one-shots, the practical 2026 candidates are Stable Audio 3 Small/Small SFX (best speed, SFX-oriented, Community Licence) and SAO Small; MusicGen/AudioLDM2/TangoFlux add non-commercial constraints and offer no advantage for drum one-shots.
- Generation time (seconds) means "type a description, get a new kick sample" is plausible; "slider that morphs the sound while I play" is not, because each slider position would be a fresh multi-second generation and results are stochastic (seed-dependent) rather than deterministic.
- Because the output is an audio file, it can be loaded into a sampler as a one-shot (determinism restored after generation) but is not a reusable parameterised effect.

### Gaps
- No primary-source benchmark of drum one-shot quality for SAO / SAO Small / SA3 (kick/snare FAD or listening test).
- No clean measured M-series timing for SAO Small specifically (only vendor/community claims and the SA3 family figure).
- AudioGen and MAGNeT (named in the brief) were not researched in this pass; their licences/latency are unverified here.
- Whether SA3 or SAO Small officially supports init-audio/audio-to-audio with a noise-level (strength) parameter was not confirmed on any model card; SA3 documents inpainting/continuation only.

## 2. Text-guided audio editing (keep the performance, change the timbre)

### Takeaway
Zero-training editors exist (ZETA/DDPM-inversion, MusicMagus, SDEdit-style, 2026 inversion-free methods) and several expose a strength-like parameter (start timestep), but they are built on AudioLDM2-class backbones, take tens of seconds per 30 s of audio, and reliably preserve only coarse structure. The trained instruction editors (AUDIT, InstructME, RFM-Editing, SonicMaster) need training and (where stated) expose no strength slider. None is real-time or yields a reusable effect.

### Cited Findings
- ZETA (zero-shot text-based editing via edit-friendly DDPM inversion; ICML 2024): uses AudioLDM2 (music and large checkpoints) only. Strength control is T_start (T=200 steps): later start preserves more source but weakens adherence to the edit prompt (text edits used ~70-100). — [Manor & Michaeli, arXiv 2402.10009](https://arxiv.org/html/2402.10009v4)
- ZETA runtime: ~123 ms per network evaluation for a 30 s signal; ~37 s for a 30 s edit (D=200, T_start=100), about the same as MusicGen's 35.5 s; noise tensors 0.65 GB. Lower T_start gave less coherent beats; rhythm preservation was not directly evaluated. SDEdit shows a severe tradeoff between text-adherence and source fidelity, which ZETA improves (lower LPAPS at any CLAP level). Limits: capped by the pretrained model; unsupervised directions are uncontrollable in advance. — [same paper](https://arxiv.org/html/2402.10009v4)
- MusicMagus (IJCAI 2024): training-free text edits via latent manipulation with a consistency constraint on pretrained AudioLDM2; intra-stem edits (instrument, genre, mood), e.g. piano -> acoustic guitar; mainly demonstrated on generated clips, with DDIM inversion discussed for real recordings. — [arXiv 2402.06178](https://arxiv.org/abs/2402.06178); [IJCAI](https://www.ijcai.org/proceedings/2024/864)
- MusRec (rectified-flow / DiT zero-shot timbre transfer, fewer sampling steps) (recent, search-only): [arXiv 2511.04376](https://arxiv.org/pdf/2511.04376)
- DirectAudioEdit (recent, June 2026): training-free, inversion-free text-guided audio editing for diffusion audio models; reported up to 64.5% editing speedup vs inversion-based methods; related AudEdit/EchoEdit target rectified-flow models (search-only on numbers/related). — [arXiv 2606.07356](https://arxiv.org/abs/2606.07356); [AudEdit/EchoEdit 2606.15149](https://arxiv.org/abs/2606.15149)
- AUDIT (NeurIPS 2023): trained latent-diffusion instruction editor on generated (instruction, input, output) triplets; add/drop/replace/inpaint (search-only). — [arXiv 2304.00830](https://arxiv.org/pdf/2304.00830). InstructME (IJCAI 2024): trained instruction-guided music edit/remix (add/remove/extract/replace/remix), uses chord-progression conditioning (search-only). — [arXiv 2308.14360](https://arxiv.org/abs/2308.14360v3)
- RFM-Editing (recent, 2025): end-to-end rectified-flow instruction-guided editing, trained with LoRA-tuned Flan-T5 (search-only). — [arXiv 2509.14003](https://arxiv.org/html/2509.14003v1)
- SonicMaster (recent, 2025): single flow-matching model for restoration/mastering with natural-language instructions (EQ, dynamics, reverb, amplitude, stereo); trained on pairs made by 19 degradation functions in five groups; abstract page states no model size, speed, or strength control. This is the closest thing found to an end-to-end "text-driven effect" model, but it is a fixed-purpose trained mastering model on full mixes, not a stackable per-instrument effect. — [arXiv 2508.03448](https://arxiv.org/abs/2508.03448)
- Music ControlNet (fine-tuned diffusion with time-varying melody/dynamics/rhythm controls): controls are not timbre, and it requires training (paired data + fine-tuning). — [arXiv 2311.07069](https://arxiv.org/abs/2311.07069)
- Demerlé et al. (ISMIR 2024): diffusion autoencoder combining explicit structure control with audio-reference timbre transfer; two-stage trained, audio (not text) conditioned; abstract mentions no text conditioning or strength control. — [arXiv 2408.00196](https://arxiv.org/abs/2408.00196)

### Inferences
- The SDEdit-style / ZETA T_start knob is the only genuinely continuous "strength" found among text-driven audio-to-audio methods, but its response is nonlinear/stochastic and at +/-100% bipolar semantics is undefined (it interpolates between source and edit target, not between opposite attributes).
- Even best-case ~30 s per 30 s edit on a GPU backbone cannot be used in the live signal path; at best it is an offline "bake" step for a sample.
- Timing preservation of a short transient (kick) is not evaluated in any paper found; ZETA's own beat-coherence caveat suggests risk.

### Gaps
- No evidence found of a Stable Audio / SA3 SDEdit-style or DDPM-inversion study (ZETA used AudioLDM2 only); I could not confirm an official init-audio strength parameter.
- AUDIT/InstructME/RFM-Editing/MusRec details are from search snippets only; no strength parameters or latency verified.
- No 2025-26 diffusion model found that applies a *named, text-described effect chain* end-to-end with an adjustable amount (SonicMaster is nearest; no strength control stated).

## 3. Text-to-synth-patch / sound matching (AI sets parameters of a real-time-playable synth)

### Takeaway
This is the family that best matches the "playable live" constraint, because the AI only chooses parameters and a deterministic synth does the audio. Zero-training options are (a) gradient-free CLAP-guided search (CTAG), minutes per sound and "abstract" results, and (b) an LLM emitting parameters/JSON (LLM2Fx shows zero-shot works for EQ/reverb). Fast, high-quality commercial products rely on training on their own synth.

### Cited Findings
- CTAG (ICML 2024): text -> sound by optimising a 78-parameter virtual modular synth (SynthAX, JAX; adapted from torchsynth Voice: 2 LFOs, 6 ADSRs, sine and square-saw VCOs, noise) against LAION-CLAP (HTSAT/RoBERTa, audioset-best) with gradient-free evolution strategies (Evosax; LES best; synth gradients were unstable). 2-s sounds at 48 kHz. — [arXiv 2406.00294 (HTML)](https://arxiv.org/html/2406.00294v1); [project](https://ctag.media.mit.edu); [code](https://github.com/papayaresearch/ctag)
- CTAG cost: ~50 to 300+ iterations per prompt; on one V100, 50 iterations/pop 25 = 5.49 s and 300 iterations/pop 100 = 97.23 s. Starts from random initialisation each prompt; paper states no real-time claim and lists caching, a predictive prompt-to-parameter mapping and a UI as future work. — [same](https://arxiv.org/html/2406.00294v1)
- CTAG quality: sounds are "more abstract", capturing concept over fine acoustic detail; CTAG's CLAP score (0.585) exceeded real ESC-50 recordings (0.416), which the authors attribute to optimising CLAP directly, hence they add classifier/listener evaluation. — [abstract](https://arxiv.org/abs/2406.00294); [HTML](https://arxiv.org/html/2406.00294v1)
- LLM2Fx (recent, WASPAA 2025): LLMs predict EQ and reverb parameters from text with no training/fine-tuning, improved by in-context DSP features, DSP function code and few-shot examples; authors report it outperforms optimisation-based approaches. The abstract page does not state which LLMs or give numbers. — [arXiv 2505.20770](https://arxiv.org/abs/2505.20770)
- LLM4FM (recent, ICML 2026 workshop invited talk): LLMs generate Yamaha DX7 patches from text/audio; introduces DX7Caps (first DX7 patch-caption dataset); uses a distillation method, i.e. training is involved. — [ICML talk page](https://icml.cc/virtual/2026/77367)
- AutoSynth (recent, 7 Oct 2026): autoregressive model predicting a synth program (MIDI events, fixed params, modulation routes) from audio; text route uses a pretrained text-to-audio model then converts audio to a program; two-stage training (supervised + GRPO); synth not named; no numbers in abstract. — [arXiv 2610.10774](https://arxiv.org/abs/2610.10774)
- Synplant 2 Genopatch: audio -> patch for Synplant's own engine; networks trained on semi-random sounds from the synth to learn output->parameters mapping; runs locally on CPU; up to 2 s reference; less accurate on non-synthetic sounds; $149. — [MusicRadar](https://musicradar.com/news/sonic-charge-synplant2-ai) (author statements); [CDM](https://cdm.link/2023/10/the-road-to-synplant-2/)
- Synplant 2 PhenoType: text -> Synplant patch via a local "algorithmic text parser" with a specialised neural network over hundreds of internal tags + synonyms; explicitly "not built on a large language model"; falls back to a random patch for unparsed input; gives a confidence score; no latency or training data disclosed. — [MusicRadar](https://www.musicradar.com/music-tech/is-synplant-2s-new-prompt-based-patch-generator-the-future-of-synthesis)
- SynthGPT (Fadr): cloud service ("after a few seconds" generation; prompt sent to Fadr's AI engine); output shaped with ADSR/filters; whether output is presets or generated samples is unclear (early version matched prompts to presets; v2 reportedly generates samples from scratch per a third-party blog). — [Fadr docs](https://fadr.com/docs/synthgpt-plugin); [AudioCipher](https://www.audiocipher.com/post/text-to-instrument)
- Vital presets are JSON; anecdotal reports show an LLM editing a working JSON template succeeds where generating from scratch is unreliable (forum + vendor article, not rigorous). — [KVR thread](https://www.kvraudio.com/forum/viewtopic.php?p=9071444); [Sound Radix article](https://www.soundradix.com/articles/synth-presets-ai-generation-radical1/)
- TokenSynth (ICASSP 2025): decoder-only transformer from MIDI tokens + CLAP embedding to codec tokens; instrument cloning, text-to-instrument and text-guided timbre manipulation "without fine-tuning"; pretrained weights via PyPI/GitHub; it is a neural audio generator (not a parametric synth), so it is trained and non-parametric. — [arXiv 2502.08939](https://arxiv.org/abs/2502.08939); [PyPI](https://pypi.org/project/tokensynth/)

### Inferences
- For a "kick" or key tone, an existing deterministic synth (808-style kick, subtractive keys) plus parameter search/LLM mapping retains full live playability and determinism; the AI cost is paid once when the named effect is created.
- CTAG-style search is too slow (seconds to minutes) to run per slider move, but is acceptable at effect-creation time; the slider could then interpolate between two cached parameter vectors (default vs optimised), giving a continuous, deterministic strength control. This interpolation is my inference, not a result reported by CTAG.

### Gaps
- DiffMoog, InverSynth, Syntheon, and a Vital/Serum+CLAP-evolutionary text-to-preset paper were not verified in this pass (a search found no paper that generates Vital presets from text).
- No quality evaluation of CTAG on drum one-shots (kicks); its test set was ESC-50 environmental sounds.
- SynthGPT's internal method and Synplant's training data are undisclosed.

## 4. Differentiable DSP (DDSP, drum synthesis, differentiable FX), and inference-time optimisation against CLAP

### Takeaway
Differentiable FX chains can be optimised per request against a CLAP text embedding with no training (Text2FX does exactly this for EQ and reverb), and the result is a stackable, parameterised, deterministic effect. Trained DDSP synths (DDSP, Shier percussion models) need training data and are not text-driven.

### Cited Findings
- Text2FX (ICASSP 2025): optimises differentiable FX parameters so the processed audio's CLAP embedding approaches a text embedding (cosine) or moves along a text-difference direction (directional). Adam lr 1e-2, 600 iterations (converges in 300-400), 3 restarts keeping the lowest loss, random shifts up to 1.5 s; effects from dasp-pytorch: 6-band parametric EQ (18 params) and NoiseShapedReverb (23 params). — [arXiv 2409.18847 v2](https://arxiv.org/html/2409.18847v2); [project page](https://anniejchu.github.io/text2fx)
- Text2FX listener study (167 participants, 924 evaluations): fraction rated positive: cosine EQ 48.26%, reverb 51.61%, EQ->reverb 47.24%; directional 45.49/53.23/50.61; random 22.22/49.03/30.37; best-of-both 67.01/74.19/68.10; both variants positive on only 26.74/30.65/29.75%; directional won 10 of 12 prompt categories vs 5 for cosine; the two methods' ratings were negatively correlated (about -0.22 to -0.25). Reverb random baseline is already 49%, i.e. reverb results are barely above chance. No wall-clock timing, no mention of adversarial artefacts, CLAP checkpoint unspecified, no explicit strength control (users edit parameters afterwards); non-differentiable effects by gradient-free optimiser proposed but untested. — [same paper](https://arxiv.org/html/2409.18847v2)
- LLM2Fx claims the zero-shot LLM route beats optimisation approaches for EQ/reverb. — [arXiv 2505.20770](https://arxiv.org/abs/2505.20770)
- DDSP (Engel et al., ICLR 2020): library combining classical DSP blocks with deep learning; demonstrates pitch/loudness control, dereverberation, timbre transformation; abstract states no model size or real-time claim. A follow-up "Real-time Timbre Transfer and Sound Synthesis using DDSP" states that most such techniques are generally not applicable under real-time constraints and focuses on a real-time variant (search-only). — [arXiv 2001.04643](https://arxiv.org/abs/2001.04643); [arXiv 2103.07220](https://arxiv.org/pdf/2103.07220)
- Differentiable percussive modelling (Shier et al.): sinusoidal modelling + modulated TCN transient generator, noise and transient encoders trained jointly on drumset sounds, improved onset reconstruction for membranophones; trained, real-time use not stated on the abstract. — [arXiv 2309.06649](https://arxiv.org/abs/2309.06649)
- Real-time timbre remapping with DDSP (NIME 2024): maps timbral differences in an acoustic snare performance to parameters of a differentiable TR-808-style synth using a feature-difference loss; open-source plug-in and training scripts released; a NIME 2025 follow-up notes real-time low-latency neural network analysis uses longer windows (~250 ms) (search-only). — [arXiv 2407.04547](https://arxiv.org/abs/2407.04547); [NIME](https://nime.org/proc/nime2024_55/)
- GRAFX (DAFx 2024, Sony): PyTorch library for differentiable audio-processing graphs (no feedback loops), batched node processing, demo optimises all processor parameters in a large mixing graph by gradient descent. — [arXiv 2408.03204](https://arxiv.org/abs/2408.03204)
- NablAFx (Feb 2025, QMUL): PyTorch framework for black-box (TCN, GCN with FiLM-type conditioning) and gray-box (differentiable DSP chains) effect modelling, for training/evaluating, with code at mcomunita/nablafx. — [arXiv 2502.11668](https://arxiv.org/abs/2502.11668)
- dasp-pytorch: confirmed only indirectly as the library Text2FX used for EQ/reverb. — [Text2FX paper](https://arxiv.org/html/2409.18847v2)

### Inferences
- Zero-training candidates are Text2FX-style optimisation (dasp-pytorch, GRAFX) and gradient-free search over non-differentiable plug-in/DSP parameters (CTAG-style). Output is a parameter vector, so it can be stored, interpolated for a strength slider, and stacked; runtime audio is conventional DSP and deterministic.
- Text2FX's reported success rate (~45-53% positive for each variant) and ~49% for random reverb suggests this approach is noisy for a single shot; a candidate-generation + user choice or an LLM proposal + CLAP re-ranking loop is more reliable (my inference).
- Differentiable sets so far cover EQ and reverb in the evidence; distortion/saturation/transient shaper/compression (key for "juicier kick") were not evaluated with CLAP guidance in any source found.

### Gaps
- No source found evaluating CLAP-guided optimisation on drums/transient shapers/saturation.
- torchfx and dasp-pytorch's own repos (licence, effect list) were not opened.
- Text2FX wall-clock time unreported.

## 5. Neural timbre transfer and neural amp/effect modelling in real time (RAVE/BRAVE, Neutone, NAM, GuitarML, DDSP/MIDI-DDSP, Mawf)

### Takeaway
Confirmed: these systems are trained per timbre/device (no text conditioning in any stock release found). RAVE-family low-latency variants reach ~10 ms in research but the standard RAVE v1 is 245-440 ms. NAM-style captures train in about 10-20 minutes on a free Colab GPU but need a recorded input/output pair from a real device. Text-conditioned real-time variants: none found with primary evidence.

### Cited Findings
- RAVE repo: model configs need 8 GB (v1), 16 GB (v2), 8 GB (v2_small), 32 GB (v3), 18 GB (discrete), 6 GB (onnx) GPU memory for training; augmentations "strongly recommended" with under ~1 hour of audio; streaming export needed for nn~ (Max/Pd); Raspberry Pi 4 compatible config; pretrained streaming models and a beta VST are offered; no text conditioning mentioned (style transfer via AdaIN attributes). Training hours not stated on the page. — [RAVE GitHub](https://github.com/acids-ircam/RAVE)
- Measured latency on M1 Pro (MacBook, 16 GB): RAVE v1 non-causal ~245 ms (Filosax)/~440 ms (Drumset); causal c2048_r10 ~144/131 ms; c128_r10 ~20.5/18.5 ms; BRAVE ~10.1/9.8 ms (jitter ~2.5-8 ms). BRAVE real-time factor with TorchScript: 1.18 at block 128 (not real-time), 0.65 at 256, 0.37 at 512; 0.29 at block 128 with RTNeural. Conclusion: RAVE v1 unsuitable for instrument interaction, BRAVE approx. meets a 10 ms target; results are best-case on synthetic signals. — [Designing Neural Synthesizers for Low-Latency Interaction, arXiv 2503.11562](https://arxiv.org/html/2503.11562v2) (recent, 2025)
- Per-timbre training for DDSP and RAVE stated in an APSIPA 2025 paper co-authored with Neutone AI, which proposes a multi-instrument model to avoid retraining (search-only). — [APSIPA 2025 P071](https://webdev.apsipa.org/proceedings/2025/papers/APSIPA2025_P071.pdf)
- Neutone SDK: wraps PyTorch models for real-time or offline DAW use; parameter types are continuous (0-1), categorical, and *text* (non-realtime models only); Neutone FX exposes four custom knobs plus wet/dry/in/out gain (VST/AU, macOS/Windows, JUCE, CPU); the paper reports no latency numbers. — [arXiv 2508.09126](https://arxiv.org/html/2508.09126v1) (recent, 2025)
- NAM: official docs say a one-click Colab training run takes about 10 minutes; community estimates 12-20 min for ~100 epochs and about 1 h 9 min for eight files at 750 epochs; capture is a separate recording step and NAM is not designed for time-based/modulation effects. — [NAM Colab docs](https://neural-amp-modeler.readthedocs.io/en/latest/_sources/tutorials/colab.rst.txt); [Nail The Mix](https://www.nailthemix.com/?p=13666); [forum](https://thegearforum.com/threads/nam-neural-amp-modeler.1698/page-47)
- One-to-many amp modelling via a reference-audio tone embedding (contrastive encoder + FiLM gated conv net; zero-shot cloning of unseen amps from a reference clip); a follow-up demo swaps FiLM for a hypernetwork-generated GCN. Conditioning is audio, not text (search-only). — [arXiv 2407.10646](https://arxiv.org/html/2407.10646v1); [arXiv 2410.04702](https://arxiv.org/abs/2410.04702)
- Commercial "Text-to-Tone" in BIAS X (Positive Grid): creates tones from descriptive prompts; Sound On Sound's coverage doesn't state where it runs, how it works, or latency. Plausibly selects/sets parameters of a modelled amp/FX chain, but that is not stated. — [Sound On Sound](https://www.soundonsound.com/news/project-bias-x-positive-grid)

### Inferences
- A text -> "which pretrained NAM/AIDA-X/GuitarML capture + which EQ/gain settings" selector is feasible without training but only chooses among existing captures; it cannot invent new tones.
- Latency/jitter claims for these runtimes are for fixed captures; any strength control would be a wet/dry or parameter-morph knob rather than something text-conditioned.

### Gaps
- Typical RAVE training time (hours/days) was not given in any source I opened; Mawf, MIDI-DDSP, AIDA-X and GuitarML were not independently verified in this pass (a search returned nothing on Mawf/MIDI-DDSP specifics).
- No primary source for "Text2Tone"-style academic work or a hypernetwork-from-text effect model; none found.

## 6. Drum-specific generators

### Takeaway
Dedicated drum generators (DrumGAN, CRASH, StyleWaveGAN) are trained on large one-shot corpora (~300k for CRASH), are small, and expose class/feature conditioning rather than free text; usable pretrained weights are scarce. Commercial text-to-drum tools show feasibility only.

### Cited Findings
- CRASH (ISMIR 2021): score-based diffusion on raw audio, trained on ~300,000 kick/snare/cymbal one-shots; repo provides PyTorch code, weights (Google Drive), classifier for class-conditional generation; weights expect 21,000-sample drum sounds at 44.1 kHz; a real drum sound can be encoded with the forward ODE and manipulated in latent space; repo shows no licence and no strength parameter on the page. — [CRASH GitHub](https://github.com/simonrouard/CRASH); [paper](https://arxiv.org/pdf/2106.07431)
- DrumGAN (timbral-feature conditioning GAN, Sony CSL): paper on arXiv; DrumGAN VST (autoencoding GAN, 44.1 kHz) exists and was integrated into Steinberg Backbone; no public repo/weights found in the search. — [arXiv 2008.12073](https://arxiv.org/pdf/2008.12073); [DrumGAN VST 2206.14723](https://ar5iv.arxiv.org/html/2206.14723); [Steinberg](https://steinberg.help/backbone/v1/en/halion/topics/backbone/drumgan_drum_resynthesis_c.html)
- StyleWaveGAN (style-based GAN with extensive controls, per-class FAD for kick/snare), a template for evaluating per-class quality. (search-only) — [arXiv 2204.00907](https://arxiv.org/pdf/2204.00907)
- Break-the-Beat! (May 2026, Sony and collaborators): drum MIDI + reference-audio timbre -> drum audio, fine-tuned from a pre-trained text-to-audio model on a paired dataset. — [arXiv 2605.14555](https://arxiv.org/abs/2605.14555) (recent)
- TokenSynth (above) and Fadr DrumGPT (an AudioCipher article title listed in search results; not opened) indicate commercial/academic text-to-instrument feasibility. — [AudioCipher](https://www.audiocipher.com/post/fadr-drumgpt-ai-drum-generator) (not opened; search-only)

### Inferences
- A CRASH-style latent edit of an existing kick is the only drum-specific "re-timbre while preserving the hit" path found, but the repo exposes no text conditioning or strength knob and the weights (Drive link) have unclear licensing.

### Gaps
- "Drumnet", "Kick diffusion", StemGen were not verified and are omitted. No 2025-26 open drum-one-shot-specific diffusion model with text conditioning was found.

## 7. CLAP as a zero-training objective: sensitivity and failure modes

### Takeaway
LAION-CLAP carries usable but modest and uneven signal for timbre/EQ descriptors, weaker for reverb, and 2026 work shows contrastive music-text models behave like bag-of-words and miss fine-grained attributes. Directly optimising CLAP is known to overfit the metric; subtle processing (small saturation or compression changes) is not shown to be captured.

### Cited Findings
- Comparing MS-CLAP, LAION-CLAP and MuQ-MuLan to human timbre ratings: LAION-CLAP most reliable; instrument descriptors 12 of 16 positively correlated (best r=0.35 for "vigorous") vs 7 for each other model; on DSP-manipulated audio, LAION-CLAP showed monotonic increase with EQ intensity for 14 of 20 descriptors (MuQ 9, MS-CLAP weakest) and 12 of 20 for reverb (others mostly inconsistent). Correlations modest; only 3 intensity levels and one reference track. — [Deng, Pardo, Pappas, arXiv 2510.14249](https://arxiv.org/html/2510.14249v1) (recent)
- CLAP timbre directions exist in both text and audio embedding spaces, change monotonically, are more linear in audio space, and align with spectral features only in some cases. — [Hebbar & McFee, PMLR v303 (2026)](https://proceedings.mlr.press/v303/hebbar26a.html) (recent)
- Attribute-swap test on four contrastive music-text models: none reliably distinguishes original from perturbed captions (timbre swapped between instruments); authors conclude representations behave like bag-of-words and CLAP score misses fine-grained attribute binding. — [Don't CLAP, arXiv 2609.30540, 24 Sep 2026](https://arxiv.org/abs/2609.30540) (recent)
- CLAP models tend to capture coarse, dominant content and overlook fine acoustic details. — [BRACE, arXiv 2512.10403](https://arxiv.org/pdf/2512.10403) (search-only, recent)
- A DAFx 2026 paper (paper 19) reportedly notes that low-level acoustic attributes are under-studied in joint embeddings and that Text2FX implicitly assumes high alignment (search summary; the PDF could not be text-extracted, title unconfirmed). — [DAFx26 paper 19](https://dafx.de/paper-archive/2026/papers/DAFx26_paper_19.pdf)
- Metric-gaming signal in practice: CTAG's CLAP score beat real recordings (0.585 vs 0.416) and Text2FX's cosine variant gives "polarising" outputs with negatively correlated ratings versus the directional variant. — [CTAG](https://arxiv.org/html/2406.00294v1); [Text2FX](https://arxiv.org/html/2409.18847v2)

### Inferences
- Use CLAP as a coarse re-ranker, not as the sole objective: use LAION-CLAP (best evidence), a directional (target-minus-source prompt) formulation, bounded parameter ranges, and a hand-written feature check (spectral centroid, low-band energy, crest factor) to guard against artefacts. These mitigations are my suggestions, not tested in sources.
- "Juicier kick" likely maps poorly to CLAP; concrete descriptors ("punchy", "boomy", "bright", "distorted") are better supported by the EQ evidence than abstract or relational prompts.

### Gaps
- No quantitative study of CLAP sensitivity to saturation/compression/transient-shaping amounts; no direct measurement of adversarial artefact rates when optimising against CLAP beyond the CTAG score anecdote.

## 8. Bottom line per family

### Takeaway
The suspicion that "generate from scratch or use a neural net" is the only route to 100% flexibility is not supported by the evidence: the most flexible results come from (i) AI choosing parameters for deterministic DSP/synth blocks (Text2FX, LLM2Fx, CTAG) and (ii) offline generation of samples. The truly neural routes either need training (RAVE, NAM, CRASH, trained editors) or are offline and stochastic (diffusion editing/generation).

### Cited Findings
| Family | Needs training? | Runs live? | Reusable, parameterised, stackable effect? |
|---|---|---|---|
| Text-to-audio (SAO Small, Stable Audio 3 small, MusicGen, TangoFlux, AudioLDM2) | No (pretrained; LoRA optional) | No: ~1-8 s per clip even on 2026 models, stochastic | No; gives a sample file (could be loaded into a sampler) — [SA3](https://stability.ai/news-updates/meet-stable-audio-3-the-model-family-built-for-artistic-experimentation-with-open-weight-models), [SAO Small](https://arxiv.org/abs/2505.08175) |
| Zero-shot editing (ZETA, MusicMagus, SDEdit, DirectAudioEdit) | No | No: ~37 s per 30 s on a GPU for ZETA | Partial: T_start strength exists but yields a baked file, not an effect — [ZETA](https://arxiv.org/html/2402.10009v4) |
| Trained editors (AUDIT, InstructME, RFM-Editing, SonicMaster) | Yes (already trained; no published open recipe for the requester's case) | No (speed unreported) | No strength control reported — [SonicMaster](https://arxiv.org/abs/2508.03448) |
| Text-to-synth-patch (CTAG, LLM2Fx-style, PhenoType, SynthGPT, AutoSynth) | CTAG/LLM-prompting: no. Synplant/AutoSynth/LLM4FM: yes (vendor/paper trained) | Yes for the synth once patched; the search/LLM runs offline (CTAG 5-97 s on V100) | Yes: parameter vector, storable, interpolable — [CTAG](https://arxiv.org/html/2406.00294v1) |
| Differentiable FX + CLAP (Text2FX, dasp-pytorch, GRAFX) | No | Yes for resulting DSP; optimisation offline (600 Adam its x3 restarts) | Yes: parameterised and stackable; about 45-53% positive ratings per variant — [Text2FX](https://arxiv.org/html/2409.18847v2) |
| DDSP / percussion differentiable synths | Yes (per dataset) | Possible (plug-in released for 808 remapping) | Parametric but not text-driven — [Shier et al.](https://arxiv.org/abs/2407.04547) |
| RAVE/BRAVE/Neutone | Yes, per timbre | ~10 ms best case BRAVE; RAVE v1 245-440 ms | Knobs only; text parameters non-realtime in Neutone SDK — [2503.11562](https://arxiv.org/html/2503.11562v2); [Neutone](https://arxiv.org/html/2508.09126v1) |
| NAM / GuitarML / AIDA-X captures | Yes, per device (NAM ~10-20 min on Colab, needs a capture) | Yes | A fixed model plus conventional controls; no text conditioning found — [NAM docs](https://neural-amp-modeler.readthedocs.io/en/latest/_sources/tutorials/colab.rst.txt) |
| Drum generators (CRASH, DrumGAN) | Yes (pretrained weights exist for CRASH) | No (diffusion) / unclear | One-shot samples; no text — [CRASH](https://github.com/simonrouard/CRASH) |

### Inferences
- Fit to (a) one-shot drum samples: text-to-audio and CRASH-style latent edits can make new files offline; CTAG-like search on a drum synth gives a playable kick.
- Fit to (b) sustained keys/guitar tone: parametric synth patches (CTAG-style or LLM-written JSON presets) or per-timbre trained RAVE/NAM models; zero-training text-to-sustained-tone from diffusion is a sample, not a playable instrument (TokenSynth is the exception but trained and not verified for latency).
- Fit to (c) live input processing: only DSP-based effects (hand-built or differentiable chains with AI-chosen parameters) and pre-trained neural capture models are viable; no zero-training text-driven neural processor with ~10 ms latency was found.
- An LLM agent that emits a named effect = {DSP chain template, parameter ranges, mapping from slider to parameters}, optionally refined by CLAP-guided optimisation or A/B listening, is the zero-training architecture best supported by the evidence (Text2FX + LLM2Fx + CTAG). This is a synthesis of cited findings, not a result any single paper demonstrates for drums/distortion.

### Gaps
- No source evaluates the whole LLM-chooses-DSP-chain approach on drum transient/saturation effects.
- Items in the brief I could not verify from a primary source and therefore excluded: "Text2Tone"-style text-conditioned amp models, hypernetwork-from-text effects, AIDA-X, GuitarML, Mawf, MIDI-DDSP, Syntheon, DiffMoog, InverSynth, MAGNeT/AudioGen details, DrumNet, Kick diffusion, StemGen.
