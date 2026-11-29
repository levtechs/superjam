# Academic literature: controlling audio effects from natural-language / semantic descriptions (as of Nov 2026)

Method note: ~30 searches/fetches. Several PDFs (Zheng 2016 ACM MM, DAFx26 CLAP-probing paper, word-embedding EQ paper) came back as undecodable binary, so those are cited only from search-snippet-level information and flagged. Items marked [RECENT] are 2025-2026. Items marked [UNVERIFIED] were not confirmed from a primary source in this session.

## Text2FX (CLAP-guided optimisation of differentiable EQ/reverb) and 2025-26 follow-ups

### Takeaway
Text2FX needs zero training (per-query gradient descent through differentiable DSP against a frozen CLAP), but its listening-test evidence is weak: only about 45-53% of single-variant ratings were "in the intended direction", and it works best on concrete or imagery words, not abstract timbre words. Follow-ups (FxSearcher, InstructFX2FX) move to gradient-free or LLM-plus-CLAP hybrids; none show strong precision on fine descriptors.

### Cited Findings
- Method: optimises differentiable FX parameters so CLAP(processed audio) moves toward CLAP(text). Two losses: Text2FX-cosine (cosine distance to target text embedding) and Text2FX-directional (align embedding change with the difference between target prompt and a contrast prompt such as "NOT warm"). Text prefixed "this sound is". No model is trained. — [Chu et al., arXiv 2409.18847 (ICASSP 2025)](https://arxiv.org/html/2409.18847v2)
- Effects: 6-band parametric EQ (18 params), NoiseShapedReverb (23 params), and EQ→Reverb chain, all from dasp-pytorch. Only EQ and reverb tested. — [arXiv 2409.18847](https://arxiv.org/html/2409.18847v2)
- Optimisation: Adam, lr 1e-2, 600 iterations (convergence in 300-400 in preliminary runs), random time-shift of up to 1500 ms each step, 3 random restarts, best loss kept. Paper does not state the CLAP checkpoint (cites Elizalde et al., MS-CLAP lineage) and reports no runtime. — [arXiv 2409.18847](https://arxiv.org/html/2409.18847v2)
- Runtime measured by a third party on RTX 3090: Text2FX about 197 s per sample (speech) and 166 s (instrumental). — [FxSearcher, arXiv 2511.14138](https://arxiv.org/html/2511.14138v2)
- Listening test: Prolific, 200 recruited, 167 kept (924 evaluations), screened by tone-sensitivity and attention check (noFX must score in [-0.5, 0.5]). Scale -2..+2 ("clearly in intended direction"). 60 prompts (Audealize single words plus hand-written multi-word), 30 source clips (15 speech, 15 music). — [arXiv 2409.18847](https://arxiv.org/html/2409.18847v2)
- Results, % of evaluations positive (EQ / Reverb / EQ→Reverb): cosine 48.3 / 51.6 / 47.2; directional 45.5 / 53.2 / 50.6; Random 22.2 / 49.0 / 30.4; "Best of the two variants per prompt" 67.0 / 74.2 / 68.1. The two variants' per-prompt scores are negatively correlated (r = -0.25, -0.22, -0.24), so neither is uniformly better. Best-variant beats Random by more than 1.0 on the -2..+2 scale for EQ and EQ→Reverb. Reverb barely beats random (51.6 or 53.2 vs 49.0 %). — [arXiv 2409.18847](https://arxiv.org/html/2409.18847v2)
- Failure modes stated: directional fails on single abstract prompts in reverb and EQ→reverb; cosine is polarising (strong on concrete single-word EQ, very poor on concrete single-word EQ→reverb); best on concrete and imagery prompts, linked to CLAP's AudioSet training; results depend on random init. — [arXiv 2409.18847](https://arxiv.org/html/2409.18847v2)
- Code and demos: anniejchu.github.io/text2fx (project page; repo licence not checked). — [project page](https://anniejchu.github.io/text2fx); [IAL project page](https://interactiveaudiolab.github.io/project/text2fx.html)
- [RECENT] FxSearcher (KAIST, arXiv 2511.14138, Nov 2025): gradient-free Bayesian optimisation (GP surrogate) over a 26-parameter Pedalboard chain (EQ, distortion, bitcrush, pitch shift, delay, reverb, fixed order), so non-differentiable effects are allowed. Score = CLAP(target prompt) sim minus CLAP(guiding "artifact" prompt: harsh, distorted, muddy, oversaturated...) sim; uses LAION clap-htsat-unfused. About 71.9 s/sample on RTX 3090 (up to 100 iterations). 16-participant MOS (1-5): speech LLM2FX 1.77, Text2FX 2.28, FxSearcher 3.48; instrumental LLM2FX 2.70, Text2FX 3.19, FxSearcher 3.46. Text2FX had the higher raw CLAP score (0.527/0.561 vs 0.447/0.464), i.e. CLAP score and human preference diverge. 150 prompts (120 GPT-5-generated). No code link found, only demo page hojoonki.github.io/FxSearcher. Limitations: small study, fixed chain order, CLAP as proxy. — [arXiv 2511.14138](https://arxiv.org/html/2511.14138v2)
- [RECENT] InstructFX2FX (arXiv 2606.22005, accepted DAFx26, Jun 2026): multi-turn; an LLM picks effects and initial parameters, then CLAP-guided optimisation refines them and preserves earlier turns' changes. On SocialFX-derived descriptor pairs, CLAP refinement beat an LLM+LLM re-prompt baseline in DSP-feature MMD on 9 of 10 pairs. Evaluation called preliminary; no runtime or user-study numbers in abstract. Code listed at github.com/vaclisinc/InstructFX2FX (not inspected). Authors state CLAP space does not capture all production-relevant properties (per a search summary of the paper; PDF body could not be decoded). — [arXiv abs 2606.22005](https://arxiv.org/abs/2606.22005); [PDF](https://arxiv.org/pdf/2606.22005)

### Inferences
- For a slider-based PoC, Text2FX-style optimisation is the only fully training-free "word to continuous parameter" path with published human evidence, but about 3 minutes/query on GPU and about 50% hit-rate make it unsuitable as the sole mechanism in an interactive tool. The "best-of-two variants" gap (about 67-74% vs about 48-53%) suggests generating several candidates and letting the user (or a judge) pick would help.
- A strength slider maps naturally onto interpolating between dry parameters and the optimised parameters (or scaling the CLAP-directional step); no paper tests this exact design.

### Gaps
- Text2FX runtime per query is not in the paper; only a third-party measurement. Text2FX repo licence not checked.
- No follow-up by the original Text2FX authors in 2025-26 was found (searches surfaced only FxSearcher and InstructFX2FX by other groups).

## LLM2Fx / LLM2Fx-Tools (LLMs predicting effect parameters)

### Takeaway
Zero-shot LLMs predict EQ settings from words clearly better than random and better than Text2FX by distribution-matching (MMD) on SocialFX data, but reverb is hard; adding few-shot examples helped reverb most, and DSP code in context helped EQ but hurt reverb. Evidence is metric-only (no listening test) for LLM2Fx; LLM2Fx-Tools is a trained model (not zero-training) but shows chain-level tool-calling is feasible.

### Cited Findings
- LLM2Fx (Doh, Koo, Martínez-Ramírez, Liao, Nam, Mitsufuji; WASPAA 2025, arXiv 2505.20770): prompts an LLM with an audio-expert system prompt plus optional in-context material and gets JSON parameters for a 6-band parametric EQ (18 params) and noise-shaped reverb (25 params; DASP). No training or fine-tuning. — [arXiv 2505.20770](https://arxiv.org/html/2505.20770v2); [Sony AI page](https://ai.sony/publications/can-large-language-models-predict-audio-effects-parameters-from-natural-language)
- Data: SocialFX-Eval (from SocialEQ/SocialReverb, re-rendered via Audealize) on guitar (10 s), drums (15 s), piano (20 s) dry clips. Vocabulary filtered from 110 to 7 words for EQ and 71 to 19 for reverb (ground truth sets 273 EQ and 3833 reverb parameter sets). — [arXiv 2505.20770](https://arxiv.org/html/2505.20770v2)
- Metric: Maximum Mean Discrepancy in FXencoder embedding space over 50 generations per word (lower is better). No listening test. — [arXiv 2505.20770](https://arxiv.org/html/2505.20770v2)
- MMD (EQ / Reverb): random 0.53 / 0.75; Text2FX-style CLAP optimisation 0.55 / 0.45; GPT-4o zero-shot 0.22 / 0.70; Llama 3.2-1B 0.64 / 0.66; Llama 3.2-3B 0.27 / 0.61; Llama 3.1-8B 0.25 / 0.68; Llama 3.3-70B 0.24 / 0.52; Mistral-7B 0.30 / 0.45; Mistral + DSP features 0.27 / 0.55; + DSP code 0.23 / 0.77; + 5-shot examples 0.23 / 0.28; + all context 0.22 / 0.27; ground truth 0.09 / 0.05. Reading: EQ is near the practical ceiling for large models (0.22-0.25), reverb is not; few-shot human examples were the single most useful trick for reverb; DSP code hurt reverb (authors: reverb implementations vary more); a 1B model is no better than random for EQ. — [arXiv 2505.20770](https://arxiv.org/html/2505.20770v2)
- Stated limitations: single effects only, single-instrument stems, one clip per instrument class, descriptors subjective and many-to-many; rendering mismatch (ground truth JS modules vs DASP predictions). The paper itself has an internal inconsistency in the text about the reverb random baseline. Only a demo page is linked (seungheondoh.github.io/llm2fx-demo); code release not confirmed. A third party's HF collection hosts SocialFX-derived sets (socialfx-original, socialfx-gen-eval, socialfx-cls-eval; licence not confirmed). — [arXiv 2505.20770](https://arxiv.org/html/2505.20770v2); [HF collection](https://huggingface.co/collections/seungheondoh/llm2fx)
- Third-party view: in FxSearcher's human MOS, LLM2FX (text-only, no audio input) was the weakest of three (speech 1.77, instrumental 2.70 on 1-5). — [arXiv 2511.14138](https://arxiv.org/html/2511.14138v2)
- [RECENT] LLM2Fx-Tools (Doh et al., ICLR 2026, arXiv 2512.01559): multimodal tool-calling LLM (Qwen3-4B + LoRA, Fx-Encoder++ audio encoder, two-stage training of 100K + 400K steps) producing reasoning, an ordered effect chain and parameters over 9 non-differentiable modules / 26 params (Pedalboard compressor, distortion, reverb, delay, limiter, gain; custom 3-band EQ, widener, panner). Trained on LP-Fx: about 100.8K synthetic conversations from MedleyDB with random chains and Gemini-written instructions and CoT. Results: tool-call success 99.8% (GPT-5 judge; Qwen3-4B base 73.7%, Gemini 2.5 Flash 100%); reverse-engineering effect-presence accuracy 80% vs Gemini 2.5 Flash 78%; MUSHRA (16 participants) for audio-conditioned style transfer: LLM2Fx-Tools 62.8, Gemini 56.5, DeepAFx-ST 54.8, no-FX 39.1, hidden reference 81.5 (p = 0.020 vs Gemini). Important: this is audio-reference-conditioned, not word-descriptor evaluation; the LLM-judge text evaluation is of instruction following, not perceptual match. Limitations: single-instrument sources, one-to-many mapping, unseen modules untested. Code/weights release not confirmed (demo: seungheondoh.github.io/llm2fx-tools-demo). — [arXiv 2512.01559](https://arxiv.org/html/2512.01559v2); [ICLR page](https://iclr.cc/virtual/2026/poster/10009732)
- [RECENT] RIME (Schaffer and Singh, arXiv 2607.19605): rule-based generator of 15,000 edit-instruction/ground-truth-audio pairs, built on the POEMS toolkit (stem separation, mixing, studio effects) for multimodal agents; reports "persistent limitations" of current multimodal LLMs as post-production agents; SFT on the synthetic data helps. Only the abstract page was readable; numbers not retrieved. — [arXiv abs 2607.19605](https://arxiv.org/abs/2607.19605)
- MixAssist (Clemens and Marasović, COLM 2025, arXiv 2507.06329): 431 audio-grounded conversation turns from 7 live mixing sessions, 12 producers; baseline audio-LLMs (Qwen-Audio-Instruct-7B best of Qwen/LTU/MU-LLaMA) give advice only (text), not effect parameters. Data on Hugging Face/Zenodo. — [arXiv 2507.06329](https://arxiv.org/abs/2507.06329)

### Inferences
- The in-context recipe that worked without training: few-shot (5 human-annotated word to parameter examples) and, for EQ, DSP code; DSP audio features gave modest gains. This supports an LLM-agent design that includes the SocialFX/Audealize word-to-parameter exemplars as few-shot context.
- The MMD metric measures distributional similarity to crowd-sourced settings, not whether a given listener hears "juicier"; zero-shot LLM EQ being "near ceiling" is a statement about popular EQ words only (7 words after filtering).

### Gaps
- No listening-test evidence for zero-shot LLM word to EQ/reverb in LLM2Fx itself. No evidence found for compressor/transient shaper/saturation parameter prediction from words (LLM2Fx-Tools has those modules but is evaluated on reference audio, not descriptors).
- Code/weights availability of LLM2Fx and LLM2Fx-Tools unconfirmed.

## Crowdsourced semantic-descriptor resources (SocialEQ/SocialFX/Audealize, SAFE, Mix Evaluation Dataset)

### Takeaway
Reusable word to parameter data exist: SocialFX (4,297 terms across EQ/reverb/compression, per a 2025 usage), Audealize (open Web Audio API with per-word agreement and counts), SAFE (plugin metadata, LibXtract features) and a 2026 guitar-pedal timbre dataset. All are about EQ/reverb/guitar-pedal style effects; nothing covers drum-specific words like "juicy"/"punchy" with kick processing in a reusable form.

### Cited Findings
- SocialFX (Zheng, Seetharaman, Pardo, ACM MM 2016): crowdsourced folksonomy of terms for EQ, reverb and dynamic range compression gathered from Mechanical Turk workers. — [paper PDF](https://pseeth.github.io/public/papers/zheng_seetharaman_pardo_acmmm.pdf) (full text not machine-readable here; description from search snippet)
- A 2025 study states SocialFX contains 4,297 vocabulary terms linked to effect parameters. — [Deng, Pardo, Pappas, arXiv 2510.14249](https://arxiv.org/html/2510.14249v1)
- Audealize (Seetharaman and Pardo, JAES 64(9), 2016): crowdsourced-vocabulary EQ/reverb interface; user study of 432 non-experts preferred the word-map to traditional interfaces. Open code: `audealize_api` Web Audio node; descriptors carry submission counts and an agreement score; negative amounts apply inverse of the descriptor's effect. SocialEQ had learned 324 words in 731 sessions at the time cited. — [audealize_api GitHub](https://github.com/interactiveaudiolab/audealize_api); [API docs](https://interactiveaudiolab.github.io/audealize_api); [JAES PDF](https://pseeth.github.io/public/papers/seetharaman_pardo_audealize_jaes.pdf)
- LLM2Fx's filtering suggests high noise: of 110 EQ words only 7 survived merging, frequency and classifier-score filtering; of 71 reverb words 19 survived. — [arXiv 2505.20770](https://arxiv.org/html/2505.20770v2)
- SAFE (Stables, De Man, Enderby, Reiss et al., ISMIR 2014/2015): DAW plugins where users type descriptors for their settings; features via LibXtract (about 40 features); shared database; hierarchical clustering showed similarity in descriptor terms. Code at github.com/semanticaudio/SAFE. A 2026 paper says SAFE offers retrieval of descriptors from plugin metadata but no curated dataset suitable for training generative models. "SAFE-DB" name only from a third-party listing (unverified). — [SAFE paper](https://qmro.qmul.ac.uk/xmlui/bitstream/handle/123456789/12589/De%20Man%20SAFE%20A%20SYSTEM%20FOR%202014%20Published.pdf?sequence=2); [GitHub](https://github.com/semanticaudio/SAFE); [Semantic timbre guitar dataset paper](https://arxiv.org/html/2603.16682v1)
- Mix Evaluation Dataset (De Man and Reiss, DAFx 2017): mixes by at least 8 engineers per song with extensive perceptual evaluation (184 mixes, 19 songs per a later study). — [DAFx page](https://dafx.de/paper-archive/details/UnYR1t0GX1zguWmAtrpMFg); [De Man and Reiss 2015](https://joshreiss.github.io/documents/2015/deman2015inmusic.pdf)
- [RECENT] A Semantic Timbre Dataset for the Electric Guitar (Cameron and Blackwell, arXiv 2603.16682, Mar 2026): 275,310 notes processed with Guitar Rig 7 Pro, 19 descriptors with magnitude 0-100, including "Punchy", "Tight", "Fat", "Thin", "Crunchy", "Smooth"; dataset and code on Hugging Face/GitHub (dataset licence not stated in readable text; exact parameter settings per word deferred to a thesis). — [arXiv 2603.16682](https://arxiv.org/html/2603.16682v1)
- Word embeddings for automatic EQ (arXiv 2202.08898, "Word Embeddings for Automatic Equalization in Audio Mixing"): exists, maps text via word embeddings to EQ; PDF unreadable, so method/numbers [UNVERIFIED]. — [arXiv 2202.08898](https://arxiv.org/pdf/2202.08898)

### Inferences
- Practical prior: ship the Audealize descriptor table (word to EQ curve / reverb settings, with its agreement score) as an in-context lookup for the LLM, and fall back to LLM reasoning for words not in the vocabulary.
- Licences of SocialFX/Audealize data were not verified; check before bundling.

### Gaps
- Agreement scores and licences per dataset not confirmed. No descriptor database for compression/transient/saturation suitable for drums found. MixAssist is dialogue, not parameters.

## Computable perceptual models of timbral adjectives (Audio Commons, punch)

### Takeaway
Open Python implementations exist for hardness, depth, brightness, roughness, warmth, sharpness, boominess and reverb, and a punch model with a plugin exists; they can serve as zero-training objective functions or judges for an LLM-agent loop, with project-reported accuracy that is mixed and trained on non-music sounds.

### Cited Findings
- Audio Commons `timbral_models` (Surrey): open-source Python package; functions on a file path predicting hardness, depth, brightness, warmth, sharpness, boominess (booming), roughness (v0.4 adds reverb); regressors trained on 0-100 subjective ratings, outputs can exceed the range. — [PyPI timbral_models](https://pypi.org/project/timbral_models); [D5.8 release report](https://audiocommons.github.io/assets/files/AC-WP5-SURREY-D5.8%20Release%20of%20timbral%20characterisation%20tools%20for%20semantically%20annotating%20non-musical%20content.pdf)
- Project-reported accuracy: early evaluation Spearman rho depth 0.78, brightness 0.74, roughness 0.84; D5.7 calls hardness, depth, brightness, roughness and reverb reasonable but improvable. Designed for annotating non-musical content (sound-effect library material), so validity on mixed music is not established. — [D5.7](https://audiocommons.github.io/assets/files/AC-WP5-Surrey-D5.7%20Evaluation%20report%20on%20the%20second%20prototypes%20of%20the%20timbral%20characterisation%20tools.pdf); [PyPI](https://pypi.org/project/timbral_models/0.2.4/)
- Hardness is estimated from spectral/temporal features of the attack segment (linear regression), as described in DrumGAN, which used these features to condition drum synthesis. — [DrumGAN, arXiv 2008.12073](https://arxiv.org/pdf/2008.12073)
- Punch (Fenton, Lee, Wakefield; Huddersfield): PM95 model = signal separation (transient component) + onset detection + low-level measurements weighted by listening-test regression (onset time, octave band, duration, dynamic range); reported "very strong" correlation with punch perception and outperformed crest factor, inter-band ratio, PLR and loudness dynamic range. A "Perceptual Punch Tool" VST/AU is on Zenodo; no independent replication found. — [Fenton AES 139](https://eprints.hud.ac.uk/id/eprint/26288/9/AES%20139_Perceptual_Punch_Model_Fenton.pdf); [Huddersfield record](https://pure.hud.ac.uk/en/publications/a-perceptual-model-of-punch-based-on-weighted-transient-loudness/)
- Fx-Encoder++ (Sony, ISMIR 2025, arXiv 2507.02273): contrastive effects embedding supporting audio or text queries via pretrained CLAP; code on GitHub and PyPI (`fxencoder-plusplus`), CC BY-NC 4.0 per search summary. — [arXiv 2507.02273](https://arxiv.org/html/2507.02273v1); [GitHub](https://github.com/SonyResearch/Fx-Encoder_PlusPlus)

### Inferences
- These can act as closed-loop critics for "does the change move the intended attribute" checks (e.g., Audio Commons boominess/brightness/hardness before/after; PM95 or a transient-energy ratio for "punch"). "Juicy"/"fat" have no published computable model found.
- Fx-Encoder++ is non-commercial licence, relevant if the PoC is ever commercialised.

### Gaps
- No independent evaluation of Audio Commons models on music/drum stems found. "Juicy" has no published perceptual model.

## Reference-audio style transfer of effects (DeepAFx-ST, ST-ITO, FxNorm-automix, Diff-MST, ITO-Master) and whether text can replace the reference

### Takeaway
Reference-based methods map "sound like this" to effect parameters; the most training-light variant is ST-ITO (gradient-free search over arbitrary plugin chains against a pretrained style embedding). Text can substitute for the reference only through CLAP-like spaces, which are the weak link, so the text-to-reference path is largely unproven except for FxSearcher and ITO-Master's CLAP-based analysis.

### Cited Findings
- ST-ITO (Steinmetz et al., ISMIR 2024, arXiv 2410.21233): inference-time search over parameters of an arbitrary (including non-differentiable) effect chain using a learned production-style metric (AFx-Rep, self-supervised via effects estimation) and a gradient-free optimiser; effects can be added or removed without retraining. Code, datasets and benchmark open at github.com/csteinmetz1/st-ito (licence not checked). Requires a reference audio, not text. — [arXiv 2410.21233](https://arxiv.org/html/2410.21233v1); [project](https://csteinmetz1.github.io/st-ito)
- [RECENT] Improving ITO for vocal effects with a Gaussian prior (arXiv 2505.11315): MAP framing with a differentiable DiffVox model; notes ST-ITO uses a non-differentiable minimum-embedding-distance search. — [arXiv 2505.11315](https://arxiv.org/html/2505.11315v2)
- Diff-MST (Vanka, Steinmetz, Rolland, Reiss, Fazekas; ISMIR 2024, arXiv 2407.08889): reference-song to mixing-console settings; differentiable mixing console + transformer controller + style loss; arbitrary track count without source labels. Needs training. — [arXiv 2407.08889](https://arxiv.org/html/2407.08889v1)
- [RECENT] ITO-Master (Koo, Martínez-Ramírez, Liao, Fabbro, Mancusi, Mitsufuji; arXiv 2506.16889): optimises the reference embedding at inference time with a fixed trained model, for mastering processors (black-box and white-box); reports gains in objective tests, listening tests, and a text-conditioned CLAP analysis. — [arXiv 2506.16889](https://arxiv.org/html/2506.16889v3)
- LLM2Fx-Tools MUSHRA vs DeepAFx-ST for reference style transfer: 62.8 vs 54.8 (see section above); in the same paper DeepAFx-ST is limited to differentiable modules. — [arXiv 2512.01559](https://arxiv.org/html/2512.01559v2)
- Text as reference: Fx-Encoder++ accepts text queries through CLAP; FxSearcher and Text2FX use text vs audio embedding directly. — [arXiv 2507.02273](https://arxiv.org/html/2507.02273v1); [arXiv 2511.14138](https://arxiv.org/html/2511.14138v2)
- Not verified in this session (from memory, no fetch): DeepAFx-ST (Steinmetz, Bryan, Reiss, "Style transfer of audio effects with differentiable signal processing", JAES 2022), FxNorm-automix (Martínez-Ramírez et al., ISMIR/arXiv 2022, "Automatic music mixing with deep learning and out-of-domain data") and the "Music mixing style transfer" paper (Koo et al., ICASSP 2023). [UNVERIFIED]

### Inferences
- A cheap hybrid for the PoC: let the LLM pick an effect and starting parameters, then run a derivative-free optimiser (like FxSearcher's BO or ST-ITO's search) against an objective (CLAP plus an attribute model), which is what InstructFX2FX and FxSearcher essentially do offline in about 70-200 s on a GPU.

### Gaps
- DeepAFx-ST, FxNorm-automix and Koo et al. details not verified; no numbers collected for Diff-MST/ITO-Master listening tests.

## Other text to FX work and CLAP limitations

### Takeaway
There are real, verifiable 2025-2026 papers (FxSearcher, InstructFX2FX, LLM2Fx-Tools, Fx-Encoder++, SonicMaster, RIME, MixAssist), but most use CLAP as the semantic anchor, and independent probes show CLAP encodes fine timbral/effect semantics only partially and unevenly.

### Cited Findings
- SonicMaster (arXiv 2508.03448): single flow-matching model for text-controllable restoration and mastering (EQ, dynamics, reverb, amplitude, stereo); generative (retrains audio, not plugin parameters), requires training and a large model; metrics not collected here. — [arXiv 2508.03448](https://arxiv.org/html/2508.03448v3)
- CLAP timbre probe (Deng, Pardo, Pappas, arXiv 2510.14249, NeurIPS 2025 workshop-listed): tested MS-CLAP, LAION-CLAP, MuQ-MuLan. Instruments (16 descriptors): LAION-CLAP 12/16 positively correlated with human ratings, MS-CLAP and MuQ-MuLan 7/16. Effects (20 EQ and 20 reverb SocialFX descriptors at three intensities): monotonic increase for 14/20 EQ and 12/20 reverb descriptors with LAION-CLAP; MuQ-MuLan 9 EQ; MS-CLAP weakest. Well encoded (LAION, EQ): bright, clear, crisp, dark, hard, heavy, mellow, sharp, smooth, tinny. Poorly encoded: "warm" decreased with reverb in all three models and with EQ in MS and LAION; "clear" decreased with reverb in all three; "cool", "gentle" decreased with EQ. No fine-tuning tested. Important: Text2FX used MS-CLAP-style CLAP, which is the weakest here, so swapping to LAION-CLAP may help (untested). — [arXiv 2510.14249](https://arxiv.org/html/2510.14249v1)
- [RECENT] A 2026 DAFx paper (DAFx26 paper 19, Martel et al. per search summary, probing low-level acoustic attributes in CLAP) reportedly reports conflicting evidence on CLAP and noise/reverberation; PDF unreadable, so [UNVERIFIED]. — [DAFx26 paper 19](https://dafx.de/paper-archive/2026/papers/DAFx26_paper_19.pdf)
- Text2FX, FxSearcher and InstructFX2FX papers each concede CLAP gains do not always match perceptual quality: FxSearcher has Text2FX with the highest CLAP score but the lowest human MOS of the three methods in both domains. — [arXiv 2511.14138](https://arxiv.org/html/2511.14138v2)
- Names I could not verify: "WildFX" (no results found), "PromptFX" and "TextMixer" (not searched/found). Dropped. "FlowEQ" not searched this session [UNVERIFIED].

### Inferences
- Choosing LAION-CLAP (not MS-CLAP) and avoiding the words known to fail (warm with reverb, clear with reverb) is an evidence-based guard; "juicy" is untested in any study.

### Gaps
- No study of CLAP on drum-specific words or on compression/saturation/transient effects. SonicMaster numbers not collected.

## Intelligent music production surveys: solved vs open, drums

### Takeaway
Surveys frame automatic mixing as mostly solved for levels/panning and partially for dynamics/EQ with data-limited ML, while generalisation, audio quality, real-time use and data remain open. I found no drum-specific "solved/open" statement in the sources retrieved.

### Cited Findings
- De Man, Reiss and Stables, decade-of-automatic-mixing reflection: early systems mostly set levels; more recent work automates dynamics and other processors; proposes research directions. — [WIMP 2017 PDF](https://www.open-access.bcu.ac.uk/4968/1/WIMP2017_DeManEtAl.pdf); book: [Intelligent Music Production, Routledge](https://www.routledge.com/Intelligent-Music-Production/DeMan-Stables-Reiss/p/book/9781138055193)
- Moffat and Sandler, "Approaches in Intelligent Music Production" (Arts 2019): survey of decisions and assumptions in IMP system design. — [MDPI](https://mdpi.com/2076-0752/8/4/125)
- Steinmetz et al., MERL report TR2025-116 on ML-powered effects, synths and automated mixing: open challenges are robust generalisation, audio quality, high sample rates, real-time processing; data quality limits results. — [MERL TR2025-116](https://www.merl.com/publications/docs/TR2025-116.pdf)
- Automatic multitrack mixing with a differentiable mixing console (Steinmetz et al., ICASSP 2021): [UNVERIFIED], not retrieved.

### Inferences
- Drum-specific processing (kick/snare chains with parallel compression, transient shaping, saturation) is not a named benchmark task in what I found; the closest evidence is the Fenton punch model and LLM2Fx-Tools stem-level chains (single instruments including drums, not drum-specific evaluation).

### Gaps
- Drum-specific solved/open assessment not found; differentiable mixing console citation unverified.

## Gap between lay descriptors and engineering parameters; listener agreement

### Takeaway
Evidence shows descriptors are many-to-many and agreement is high only for a small core vocabulary (bright, dark, warm-ish EQ words; reverb scene words like hall/church), with experts agreeing on many spectral descriptors but novel/lay terms like "juicy" unstudied.

### Cited Findings
- Moffat, De Man and Reiss (JAES 2022) meta-study of mix-comment datasets: consistent descriptor use across datasets and strong correlations between audio features, effect settings and descriptors; experienced engineers/musicians tend to agree on many spectral descriptors. — [search-derived summary; core.ac.uk PDF](https://core.ac.uk/download/159076804.pdf) (not read in full)
- Caveat: earlier engineer-derived descriptor lists lacked formal validation of whether descriptions were accurate or shared; later PCA reanalysis (Colonel and Reiss) disagrees with some original "width/loudness" axis interpretations of the Mix Evaluation Dataset. — [Reiss group paper](https://joshreiss.github.io/documents/2019/20549.pdf)
- LLM2Fx data filtering (110 to 7 EQ words after term-frequency and classifier-score filtering) shows most crowd words had low consistency; authors call the mapping subjective and many-to-many. — [arXiv 2505.20770](https://arxiv.org/html/2505.20770v2)
- Audealize exposes per-descriptor submission counts and an agreement score. — [audealize_api](https://interactiveaudiolab.github.io/audealize_api)
- Text2FX: crowd raters judging "intended direction" gave only 45-53% positive for single variants, evidence that even the direction of effect for word prompts is hard to achieve. — [arXiv 2409.18847](https://arxiv.org/html/2409.18847v2)

### Inferences
- For "juicy"/"fat"/"crispy" no agreement statistics exist in the sources found; expect low agreement and design the tool to let the user steer (slider + options) rather than assuming a single correct mapping. A listener-in-the-loop slider matches the literature's conclusion that a one-shot mapping is unreliable.

### Gaps
- Moffat et al. and Zheng et al. quantitative agreement figures not extracted (PDFs unreadable or unread). No study of "juicy", "crispy" or similar lay slang found.
