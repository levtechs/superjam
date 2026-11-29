# One-control-to-many-parameters mapping, and tone vocabulary grounded in DSP and measurement (state as of Nov 2026)

Source-quality legend used below: **[fetched]** = page/PDF text read in full or in the relevant part; **[snippet]** = seen only in a search-result summary or an abstract page, not verified against full text; **[forum]** = community speculation or reverse-engineering, not manufacturer-documented; **[blog]** = practitioner or vendor blog, rules of thumb. Existing coverage of Waves OneKnob and thin kick/snare EQ ranges is in `commercial_landscape.md` and is not repeated.

## 1a. Documented internals of single-control "character" processors, and which are bipolar

### Takeaway
Only a few single-control tools have documented internals. The SPL Transient Designer (two bipolar controls, level-independent differential envelopes, +-15 dB attack / +-24 dB sustain) is the best-documented bipolar macro. Oxford Inflator pairs a unipolar 0-100% EFFECT with a bipolar -50..+50 CURVE. OTT's Depth is unipolar and works by scaling ratios toward 1:1. Most "amount" macros (Decapitator, Devil-Loc, Sculptor, Yamaha 1-knob COMP) are unipolar, and several expose no numbers at all. A minimal-effort bipolar design that has real precedent is "two opposite-acting processors that share a zero point".

### Cited Findings
**SPL Transient Designer (bipolar, level-independent)**
- Uses "Differential Envelope Technology": two envelope generators for the attack path, one tracking closely and one with a slower attack, and their difference forms the control signal. A similar pair handles release. Gain element is a THAT 2181 VCA. — [Sound On Sound review](https://www.soundonsound.com/reviews/spl-transient-designer) [fetched]
- Ranges: Attack up to +-15 dB, Sustain up to +-24 dB; both centred = no effect. No threshold, ratio or makeup controls; time constants adapt to the input; no millisecond values are published. — [Sound On Sound review](https://www.soundonsound.com/reviews/spl-transient-designer) [fetched]
- Negative side: negative Attack softens the attack "naturally"; extreme negative Sustain gives an "expanded" character that removes drum ring. Positive Attack raises peak level, so headroom is needed. — [Sound On Sound review](https://www.soundonsound.com/reviews/spl-transient-designer)
- Level independence comes from responding to the change in level, not absolute level: a Computer Music piece says it "doesn't react to level directly – there's no threshold" — [Computer Music "Transient processors" via PressReader](https://www.pressreader.com/australia/computer-music/20221228/282097755756669) [snippet]. The "env1 minus env2" reading comes from a forum thread, [forum, unconfirmed](https://www.kvraudio.com/forum/viewtopic.php?p=6509384). No patent number found.
- iZotope's software transient shapers expose recovery/contour modes (fastest to slowest recovery; "fastest and tightest release ... best on short and staccato material such as drums") and a Mix for parallel use. — [iZotope Neutron 4 Transient Shaper docs](https://s3.amazonaws.com/izotopedownloads/docs/neutron4/en/transient-shaper/index.html) [snippet]

**Tilt EQ (bipolar single knob)**
- A tilt control is two shelving filters sharing one turnover frequency: one direction boosts lows and cuts highs, the other the reverse; flat at centre; the pivot is where the curve does not change. Example pivots cited: 440 Hz, 1 kHz, 2 kHz; one hardware unit switches between 160 Hz, 800 Hz, 1.6 kHz. Some plugins (Mixland Tilt) let you set separate frequencies per shelf. — [Full Compass explainer](https://fullcompass.com/gearcast/whats-a-tilt-eq-response), [Mixland Tilt review, SOS](https://www.soundonsound.com/reviews/mixland-tilt), [Tonelux Tilt, Mix](https://www.mixonline.com/technology/tonelux-introduces-tilt-8-channel-tone-control-378648) [all snippet]
- Take: tilt is the canonical "bipolar = opposite spectral tilts" macro, with a pivot that keeps overall level roughly constant. A single control moving two or more filter gains in opposite directions is a one-to-many mapping.

**Sonnox Oxford Inflator (unipolar amount + bipolar shape)**
- EFFECT fader 0-100%; CURVE fader -50..+50 (default 0). At -50 the effect is subtle: little added loudness, harmonics added (suited to drums); toward 0 it adds "fatness" and loudness. Also CLIP 0 dBr, BAND SPLIT (LF/MF/HF) and an IN bypass. — [manual text via Manualsdir, p7/p11](https://www.manualsdir.com/manuals/741873/sonnox-oxford-inflator.html?page=7) [fetched; the UA PDF is a scan](https://media.uaudio.com/support/manuals/dd/Oxford%20Inflator%20Manual.pdf)
- Community reverse-engineering: Effect behaves as a crossfade between y=x and a parabola 1-(1-x)^2 [forum, unverified](https://www.kvraudio.com/forum/viewtopic.php?p=8594541).

**Xfer OTT**
- Three bands, two stages (upward then downward compression), same crossovers. Depth scales all compression: 0% means ratio 1:1 (i.e. neutral). Upward and Downward amounts default to 100%. — [Mixelite relaying Xfer's description](https://mixelite.com/blog/ott-compression/) [blog]. Unipolar; there is no "expander" negative side documented.

**Soundtoys Decapitator / Devil-Loc**
- Decapitator Punish adds roughly +20 dB of extra gain (manual, via search snippet; the manual PDF returned 403 on fetch) — [B&H hosted manual](https://www.bhphotovideo.com/lit_files/89645.pdf) [snippet]. Thump: a few dB of low boost at the low cut. Both unipolar "more = more".
- Devil-Loc: Crush sets how much signal feeds the gain-reduction circuit (hard drive saturates the circuit and changes release time); Crunch sets how hard the output stage is driven; manual says using them in relation to each other is key. Deluxe adds Mix and a Fast release switch that halves release. — [Devil-Loc Deluxe manual (Full Compass copy)](https://www.fullcompass.com/common/files/33652-SoundToysDevilLocDeluxeManual.pdf), [MusicRadar review](https://musicradar.com/reviews/tech/soundtoys-devil-loc-deluxe-469967) [snippet]. Crush is a drive-into-a-fixed-compressor macro, not a ratio control.

**dbx 120A subharmonic synth**
- Synthesises a waveform an octave below the bass; mids and highs are untouched. Spec: 26-56 Hz synthesis from 54-110 Hz input (retailer spec). Crossover points 80 and 120 Hz (manual, snippet). — [zZounds spec](https://www.zzounds.com/pagearea--61/item--DBX120A), [manualslib 120A](https://www.manualslib.com/manual/621048/Dbx-120a.html?page=6) [snippet]; the 120X-DS review describes an octave-divider refinement per filter — [Muzines](https://www.muzines.co.uk/articles/dbx-120x-ds/1379). Exact divider circuit for the 120A not confirmed.

**Aphex Aural Exciter / Big Bottom**
- Exciter dates from 1975, Big Bottom from 1992; both process a sidechain that is summed with the original. The company has been coy about internals, so the high-pass + distortion + phase-shift chain is inference. — [Radio World](https://www.radioworld.com/tech-and-gear/aphex-bigbottomed-excitement), [SOS](https://www.soundonsound.com/node/4918738) [snippet/speculative]

**iZotope Neutron Sculptor**
- Controls: Amount, Target Curve menu, Tone, Speed, Solo; up to 32 bands (vs four for typical multiband); dynamics applied where signal crosses a threshold tied to the target curve; Difference Meter shows gain added or removed. No dB/ms values published. — [Neutron 4 Sculptor docs](https://s3.amazonaws.com/izotopedownloads/docs/neutron4/en/sculptor/index.html) [fetched]. Amount is a single strength macro over a data-driven target; the docs do not call it bipolar.

**Yamaha 1-knob COMP**
- One knob "automatically balances Threshold, Ratio and Out Gain"; turning right increases compression; no numbers or curves published. — [Yamaha DM3 manual](https://manual.yamaha.com/pa/mixers/dm3/rm/en-US/6651644939.html) [fetched]

### Inferences
- Of the processors examined, the bipolar ones (Transient Designer, tilt EQ) put the neutral point at the centre and make each half a different mechanism (attack gain up vs. down; low shelf up/high shelf down). The negative half is not a mirror of the positive half in internals.
- Unipolar macros commonly scale a single "depth" that interpolates toward a neutral setting (OTT: ratio -> 1:1; Inflator: effect 0). This corroborates "0 = identity" as the design norm.
- Manufacturers rarely publish curve shapes; precise macro-to-parameter curves must be designed rather than copied.

### Gaps
- No published ms values for Transient Designer envelopes; no patent number located.
- Decapitator/Waves Vitamin/Slate/UJAM/XLN macro internals not found (UJAM and XLN macros were not found documented at all; Vitamin not found beyond what is in commercial_landscape.md).
- Inflator's actual transfer polynomial is only reverse-engineered on a forum.

## 1b. Academic work on reduced-control effects, semantic controls and interpolation

### Takeaway
Reiss-group automation work uses signal-adaptive time constants (short for transients, long for steady parts) and crest factor as an input; crowd-sourced descriptor-to-EQ/reverb maps (SocialEQ/Audealize) show word-based single controls are preferred by non-experts; NIME mapping literature defines "one-to-many" cleanly and provides interpolation methods (Metasurface) that are predictable. In 2025 "concept slider" work for diffusion (FreeSliders) explicitly addresses the non-linear slider-response problem, including for audio.

### Cited Findings
- Giannoulis, Massberg & Reiss, "Parameter automation in a dynamic range compressor", JAES 61(10):716-726, Oct 2013: analyses automation techniques based on different signal characteristics; subjective evaluation with amateur and professional engineers compared automated vs human-preferred settings. — [AES e-library](https://aes2.org/publications/elibrary-page/?id=16965) [abstract only]. A citing patent describes the approach as a transient/attack detector that selects shorter time constants for transients and longer for quasi-stationary segments — [EP3588776B1](https://patents.google.com/patent/EP3588776B1) [snippet]. Full text not obtained.
- Singh, Bromham, Sheng, Fazekas, "Intelligent Control Method for the Dynamic Range Compressor: A User Study", JAES 2021: neural network estimates compressor settings from a reference; 21 participants; 45.45% of amateurs and 70% of pro-amateurs would use it. — [AES e-library](https://aes2.org/publications/elibrary-page/?id=21125), [AMiner](https://www.aminer.org/pub/628d255f5aee126c0f49af18/intelligent-control-method-for-the-dynamic-range-compressor-a-user-study) [snippet]
- Audealize/SocialEQ: word-map interface for EQ and reverb; study with 432 non-experts preferred the word map with equal or better results; SocialEQ data 4297 words from 1233 users; SocialReverb 513 users, 256 instances, 2861 unique words. An EQ descriptor maps to a gain profile over 40 bands. — [Seetharaman & Pardo, JAES](https://pseeth.github.io/public/papers/seetharaman_pardo_audealize_jaes.pdf) [fetched]; 40-band detail from [SocialFX, ACM MM](https://pseeth.github.io/public/papers/zheng_seetharaman_pardo_acmmm.pdf) [snippet]
- Deng, Pardo & Pappas (arXiv 2025): LAION-CLAP shows relatively strong but limited alignment with human timbre semantics for instruments and descriptor-conditioned effects; reverb-induced semantics encoded more consistently than EQ-induced; e.g. LAION-CLAP mean descriptor-level correlation r = 0.117 (16 descriptors positive), MS-CLAP positive for only 7 of 16. — [arXiv 2510.14249](https://arxiv.org/pdf/2510.14249) [fetched]. Implication: embedding-based checking of "did this sound like warm" is weak and needs signal descriptors alongside.
- Mapping taxonomy: one-to-many means varying one input changes two or more outputs; categories one-to-one, one-to-many, many-to-one (convergent/divergent as alternates); originates with Hunt & Wanderley, Organised Sound 7(2):97-108, 2002. — [Van Nort, Wanderley & Depalle, NIME 2004](https://www.nime.org/proceedings/2004/nime2004_087.pdf) [fetched]
- Bencina's Metasurface: natural-neighbour (Voronoi) interpolation of presets on a 2D surface, "two-to-many", more predictable than global methods. — [NIME 2005](https://nime.org/proc/bencina2005). Star Interpolator uses barycentric weights — [NIME 2020](https://www.nime.org/proceedings/2020/nime2020_paper10.pdf).
- FreeSliders (arXiv 2511.00103, Oct 2025): training-free concept sliders for images, audio and video; identifies that equal slider steps do not give equal semantic changes ("scale selection and non-linear traversals") and proposes a two-stage procedure that detects saturation points and reparameterises the traversal for perceptually uniform edits; benchmark extended to audio. — [arXiv abstract](https://arxiv.org/abs/2511.00103v1) [abstract only; audio metrics not read]. Original Concept Sliders (Gandikota et al., ECCV 2024) are LoRA-based, image-only — [ar5iv 2311.12092](https://ar5iv.labs.arxiv.org/html/2311.12092) [snippet].
- Sutar, Naradowsky & Miyao, "Does it Chug?" (NLP4MusA 2024): crowdsourced guitar-tone adjective dataset made by processing single clips with presets/EQ/effects; notes many adjectives lack obvious opposites; "distorted" and "dirty" co-occur; "full" clips are also "distorted/dirty/thick/often dark"; spectral centroid generally predicts "bright" but with many counter-examples (F0 and harmonic-to-noise ratio may matter). Adjective list includes airy, bell-like, boomy, chimey, crunchy, glassy, jangly, scooped, twangy, warm, thick, thin, punchy, tight, lush, etc. — [arXiv 2412.11769](https://arxiv.org/abs/2412.11769), [PDF](https://arxiv.org/pdf/2412.11769) [fetched]

### Inferences
- A macro that selects a path through a small preset space (Metasurface-style, one parameter vector interpolated along a line) is a legitimate one-to-many mapping with a literature basis; piecewise-linear interpolation through three keyframes (-100%, 0%, +100%) is the one-dimensional special case.
- FreeSliders' finding warns that slider position and perceived change are not linear; this supports numerically checking descriptors at multiple slider positions and remapping.

### Gaps
- Full text of Giannoulis et al. 2013 not obtained; parameter mappings (e.g. attack/release vs crest factor) not extracted. No Reiss-group "one-knob" EQ/reverb paper located; SAFE semantic plugins and Mixploration not retrieved this session.
- FreeSliders audio experiments not read.

## 1c. Mapping design rules (scaling, curves, loudness, bypass, smoothing)

### Takeaway
The evidence base is thin and mostly practitioner knowledge: loudness-matching is standard in listening tests because level biases preference, but no study found gives a clean dB threshold. Smoothing/zipper-noise guidance exists only in developer forums and code. Treat the rules below as engineering practice, flagged accordingly.

### Cited Findings
- Loudness bias: Sound On Sound's test (3 tracks at 0, -3 and -6 dB; 80 SoundOut reviewers per report) found no significant overall rating difference; passion ratings were higher for the loudest version for jazz and pop/rock; electronica market-potential scores ~13% higher at -6 dB; no consistent loudness-preference link. — [SOS "Is loud music better?"](https://www.soundonsound.com/techniques/loud-music-better) [fetched]
- Reviews state that loudness-matched stimuli are normally used in listening tests to remove loudness as a confound; equalising by ear can add experimenter bias; procedure differences change outcomes. — [Edmonds & Culling / Classen etc. results](https://orca.cardiff.ac.uk/13588/1/Edmonds%20and%20Culling%20%2709.pdf), [Inter-Noise 123 Classen](https://author.ioa.org.uk/conference-proceeding/internoise-proceedings-v3/123-classen) [snippet]
- AES e-lib 19791 (hyper-compression) notes prior studies normalised loudness with varying results — [AES](https://www.aes.org/e-lib/browse.cfm?elib=19791) [snippet; fetch blocked 403]. AES elib 14978 and 16252 (loudness/preference) fetches returned 403 and were not read.
- Informal: Microsoft blog "Louder sounds better" — [learn.microsoft.com](https://learn.microsoft.com/en-us/archive/blogs/audiofool/louder-sounds-better) [blog].
- Smoothing: a typical one-pole smoother is y[n] = y[n-1] + coef*(target - y[n-1]), coef = e^(-1/(tau*fs)), tau being the ~63% time; a forum poster argues one-pole smoothers start fast and slow near the target, so linear ramps may reduce zipper noise unless smoothing is heavy; Steinberg thread: stepped values need low-pass/ramping, artefact absent when recorded as automation. — [musicdsp.org one-pole smoother](https://www.musicdsp.org/en/latest/Filters/257-1-pole-lpf-for-smooth-parameter-changes.html), [KVR thread](https://www.kvraudio.com/forum/viewtopic.php?p=8638179), [Steinberg forum](https://forums.steinberg.net/t/zipper-noise-on-channel-and-master-faders/753010) [snippet/forum]. I found no source stating a standard smoothing time (e.g. 20 ms) or log-domain smoothing preference.
- Frequency-like parameters: tilt EQ pivot and Audealize use band gains in dB across log-spaced bands (see 1a/1b). The Audio Commons package outputs 0-100 for hardness/depth/brightness/warmth, so numerical bounds are available for checks (see 2c).
- Level-independent shaping: Transient Designer-style controls need no threshold, which sidesteps the "threshold depends on input level" problem of conventional compressors (1a).
- Dynamics: Soundtoys Devil-Loc says driving Crush hard changes the release time (state-dependent behaviour; not a pure linear map) — [manual](https://www.fullcompass.com/common/files/33652-SoundToysDevilLocDeluxeManual.pdf) [snippet].

### Inferences (design rules, not documented facts)
- Make 0% an identity: all precedent macros (OTT depth->1:1 ratio, Inflator effect 0, Transient Designer centre) reach neutral at zero.
- Use dB for gains, log-frequency for corners, and log-time for attack/release, and interpolate the control in those domains; ramp control values per sample or per short block.
- Add per-effect loudness compensation (output gain from a short-term loudness estimate) and compare the slider range at matched loudness, since level changes of a few dB can change preference ratings (SOS shows effects genre-dependent and inconsistent).
- Where one positive-side stage is order-dependent (e.g. saturate then EQ), gain-stage each stage so that intermediate level stays near constant over the slider range (inference; no source).

### Gaps
- No controlled study with a dB threshold for "louder is better" was retrievable; no peer-reviewed guidance on macro curve shapes; no published numbers on perceptual JND for slider steps.

## 1d. What a negative amount can mean

### Takeaway
Negative halves come in four types: true opposite processing (Transient Designer attack cut, tilt), reduced intensity of the same kind (Inflator CURVE toward subtle), inverse spectral gain (EQ-based descriptors where opposites like bright/dark exist), and "no natural opposite" cases where the sensible choice is a different but related processor. Research confirms that many timbre adjectives have no obvious antonym.

### Cited Findings
- Transient Designer negative Attack smooths onsets; negative Sustain "expanded" tighter tails — [SOS](https://www.soundonsound.com/reviews/spl-transient-designer).
- Tilt EQ: negative = low boost/high cut, positive = reverse — [Full Compass](https://fullcompass.com/gearcast/whats-a-tilt-eq-response) [snippet].
- Sutar et al. note many adjectives have obvious opposites while many others do not; semantic-differential scales suffer polysemy and non-exact antonymy (bright-dull vs bright-dark), and unipolar scales (soft vs not-soft) are a common solution — [arXiv 2412.11769](https://arxiv.org/pdf/2412.11769) [fetched].
- Zacharakis et al. factor poles: luminance (brilliant vs dull/dark), texture (rough/harsh/shrill vs rounded/smooth/soft/warm), mass (thick/dense/full vs light) — [Music Perception 2014](https://joshreiss.github.io/documents/2014/Zacharakis%20Pastiadis%20Reiss%20-%20Music%20Perception.pdf) [fetched]. Gives bipolar axes with opposite ends.
- SOS drum-compression article: slow attack lets transient through, fast attack emphasises sustain; over-compression makes drums "smaller" — [SOS](https://www.soundonsound.com/techniques/drum-compression) [fetched].
- SOS kick tips list negatives of weak kicks: lifeless, limp, woolly, flabby, muddy — [SOS Logic kick tips](https://www.soundonsound.com/techniques/logic-kick-drum-processing-tips) [fetched].

### Inferences (proposal)
- Natural-opposite pairs with measurable axes: punchy<->soft (attack-segment gain), bright<->dark (tilt or HF shelf), tight<->boomy/roomy (sustain/decay gain, expansion vs ring), wide<->narrow (M/S side gain), dry<->roomy (early reflection level).
- Where no opposite exists (juicy, crunchy, glued), a reasonable negative is "less processed than the source" (e.g. gentle expansion, de-saturation by high-pass/EQ, de-compression/transient restoration), or restrict to a unipolar slider; this is an inference.

### Gaps
- No source specifically studying negative halves of macro controls.

## 2a. Drum vocabulary grounded in DSP

### Takeaway
Sources agree on mechanisms (transient shaping for punch/snap, saturation for thickness/juice, parallel compression for fatness, EQ regions for body/click, expansion/gating for tightness, room/early reflections for roominess) but give numbers that disagree between authors; "juicy" has no technical definition in any source found.

### Cited Findings
**Kick**
- Logic-based SOS workflow: low-cut at 20 Hz (6 dB/oct, Q 0.71); peaking boost for weight above ~60 Hz; avoid low-shelf boosts (woolly); beater click via broadband boost, Q about 1 or less, above ~1.5 kHz; ring notches at 350, 700, 1050 Hz; compressor attack at least 20 ms, ratio 2:1, a few dB gain reduction; two-band Multipressor crossover 60-100 Hz with low-band ratio 1.133:1; expander ratio 1.99, 6 dB reduction, ~4 dB per hit; parallel attack layer (boost attack, shorten release); fast gating. — [SOS](https://www.soundonsound.com/techniques/logic-kick-drum-processing-tips) [fetched]
- Secondary ranges (disagree): boom ~50-80 Hz, ringing boom near 100 Hz; punch 80-250 Hz (Sturgis), ~150 Hz (MusicRadar); click 2-5 kHz, 2-7 kHz, 1-3 kHz, 3.5 kHz, 6-8 kHz; mud/boxy 200-500 Hz; mono below 100 Hz. — [Nail the Mix](https://nailthemix.com/kick-drum-eq), [Icon](https://iconcollective.edu/kick-drum-mixing-tips), [Gear4music](https://www.gear4music.com/blog/kick-drum-eq), [eMastered](https://emastered.com/blog/kick-drum-eq), [MusicRadar](https://www.musicradar.com/how-to/how-to-create-the-perfect-kick-drum), [Pause Play Repeat](https://www.pauseplayrepeat.com/blog/unraveling-the-kick-drum-a-guide-to-frequency-ranges) [blog/snippet]
- Subharmonic synthesis: dbx 120A synthesises an octave below; 26-56 Hz from 54-110 Hz input — see 1a.

**Snare / hats / toms**
- Snare body ~120-250 Hz (fatness 120-240 Hz), boost at 200-400 Hz in one guide; crack 2-4 kHz (ProSoundWeb), 3-5 kHz (Nail the Mix), ~5 kHz (eMastered), up to ~8 kHz (zZounds); snap/air/sizzle 10-12 kHz shelf. Hats: clang ~200 Hz, sparkle 6-10 kHz, air ~12 kHz (iZotope example). Toms: body 240-500 Hz, attack/crisp 5-7 kHz, boxiness 400-700 Hz. — [ProSoundWeb](https://www.prosoundweb.com/the-art-of-the-snare-getting-the-crack-thud-right-part-2-in-the-how-z-does-it-series/), [Nail the Mix](https://www.nailthemix.com/drum-eq-faqs), [eMastered snare](https://emastered.com/blog/snare-eq), [eMastered drums](https://emastered.com/blog/how-to-eq-drums), [zZounds](https://blog.zzounds.com/?p=38220), [Produce Like A Pro cheat sheet](https://producelikeapro.com/blog/eq-cheat-sheet/), [iZotope](https://www.izotope.com/en/learn/how-to-eq-drums) [blog/snippet; ranges overlap but disagree]
- Compression in SOS drum-compression article: snare ratio 5:1 with ~4-5 dB gain reduction (fast attack, medium release); close mics layered ~3-4 dB; outside kick mic up to 6 dB (fast attack, medium release); inside kick slow attack fast release; mono room 8:1 with fast attack/release (adds energy, "character"); stereo rooms left uncompressed; sidechain filtering so the compressor reacts less to cymbals; slow attack lets transient through; over-compression makes drums smaller; adjectives: glued together, explosive, weighty, squashed. — [SOS](https://www.soundonsound.com/techniques/drum-compression) [fetched]
- Bus "glue" starting points from blogs: attack 10-30 ms, ratio mostly 4:1 (some 2:1), gain reduction about 2-4 dB, auto release common, SSL-type VCA bus compressor quick and snappy; releases under 20 ms can distort lows. — [Nail the Mix](https://nailthemix.com/andrew-wade-master-bus-compression), [Waves](https://www.waves.com/how-to-use-ssl-bus-compressor-classic-mix-glue), [Sage Audio](https://www.sageaudio.com/articles/4-ways-to-use-drum-bus-compression), [Music Guy Mixing](https://www.musicguymixing.com/?p=4022), [eMastered](https://emastered.com/blog/glue-compressor) [blog/snippet; no consensus]
- "Juicy": not a formal mixing term; used informally for tube/tape-style saturation (NI describes tube saturation as "juicy"; eMastered "juicy goodness"); saturation = soft-knee compression plus added harmonics; on drums it "glues" dynamically and tonally and raises perceived loudness. — [Native Instruments](https://www.native-instruments.com/blogs/blog/saturation-in-music-production), [eMastered](https://emastered.com/blog/audio-saturation), [iZotope glossary](https://www.izotope.com/en/learn/a-glossary-of-common-and-confusing-mixing-terms) [snippet]. Seymour Duncan guitar glossary uses "juicy" as slightly less thick than "creamy" ([see 2b](https://www.seymourduncan.com/blog/latest-updates/dictionary-of-tone-terms)).

**Adjective-to-processing sketch** (each assembled from the sources above; ranges are blog-grade)
| Adjective | Processing | Measurable check |
|---|---|---|
| punchy | slower-attack compression, transient shaper +attack, 80-250 Hz weight, 2-5 kHz click | Fenton & Lee punch model (2c), crest factor, onset slope |
| fat/thick | parallel compression, 150-250 Hz body, saturation, layering | LF energy ratio, Audio Commons depth/warmth |
| tight | expansion/gating, negative sustain, ring notches (350/700/1050 Hz), fast release | shorter decay time, lower temporal centroid |
| boomy | excess 50-100 Hz, long LF decay | Audio Commons boominess, long LF decay |
| crisp/snappy | 3-8 kHz boost, transient emphasis | brightness, spectral centroid |
| airy | 10-12 kHz shelf | HF energy ratio |
| roomy | mono room mic compression, reverb/ambience | decay tail level |
| glued | bus compression 2-4 dB GR, 10-30 ms attack, auto release | reduced crest factor |
| warm | LF/low-mid emphasis, HF roll-off, tape-style saturation | Audio Commons warmth |

### Inferences
- A "juiciness" or similar effect is best defined operationally from a small set of constituent moves (saturation + parallel compression + modest low-mid weight) with the vocabulary treated as non-agreed.
- Treat per-source numeric ranges as search windows; check results with descriptors rather than rely on one range.

### Gaps
- Primary textbooks (Senior "Mixing Secrets", Izhaki "Mixing Audio", Owsinski "Mixing Engineer's Handbook") could not be retrieved in excerpt; claims above rely on SOS and blog sources. Searches for Senior excerpts returned only secondary blogs.
- No source gave time constants for tape/bit-reduction "lo-fi" or specific harmonic-order recipes (even vs odd) for drums.

## 2b. Guitar and keyboard/synth vocabulary

### Takeaway
Guitar terms are defined in gear glossaries by spectral shape and pickup/amp references with few numbers; the only data-driven check (Sutar et al.) shows spectral centroid explains "bright" imperfectly. Synth terms map to waveform harmonic content and chorus/detune processing.

### Cited Findings
- Creamy: usually neck pickup; smooth note flow, little high-end emphasis, push in the mids. Twangy: Telecaster, "scoop in the lower mids and a boost in the highs", slightly nasal. Warm: lots of lows and lower mids. Bright: lots of high end; clarity of note separation. Juicy: slightly less thick than creamy. Quack has a mid dip. No frequency numbers given. — [Seymour Duncan, Dictionary of Tone Terms](https://www.seymourduncan.com/blog/latest-updates/dictionary-of-tone-terms) [fetched]
- Chimey: shimmery high harmonics, associated with 12-strings, single coils, lightly braced acoustics; glassy: high-end heavy with smooth attack (Strat neck); scooped: mid dip with emphasised lows and highs, used in bluegrass/country and metal; creamy defined inconsistently (neck pickup vs good overdrive sustain). Jangly: no definition found in results. Bands: lows 20-200 Hz, mids 200 Hz-2 kHz, highs 2-20 kHz in one source. — [Seymour Duncan 15 words](https://www.seymourduncan.com/?p=81737), [Premier Guitar tone terminology](https://www.premierguitar.com/articles/tone-terminology-1), [Guitar World](https://guitarworld.com/features/guitar-tone-buzz-words-explained), [Audiofanzine](https://en.audiofanzine.com/music-theory/editorial/articles/the-audible-frequency-range.html) [snippet; sources disagree on creamy]
- Dataset evidence: "distorted" and "dirty" apply to the same clips; "full" clips are also distorted/dirty/thick/often dark; higher spectral centroid makes "bright" more likely but with counter-examples. — [Sutar et al.](https://arxiv.org/pdf/2412.11769) [fetched]
- Synth/keyboard: triangle wave (odd harmonics, rounded/soft, warm pads), square wave (odd harmonics, hollow/buzzy/woody), sawtooth warm; detuned oscillators plus low-pass give thicker, warm tone; chorus width by panning voices oppositely; pulse + saw with PWM for chorus-like thickness; FM tends crystalline/metallic (closest to "bell-like"). — [eMastered synth pad](https://emastered.com/blog/synth-pad), [Apple Logic docs](https://help.apple.com/logicpro-instruments/mac/10.1/en.lproj/lgsi7581b8df.html), [NI Choral manual](https://native-instruments.com/ni-tech-manuals/mod-pack-manual/en/choral), [SOS pad article](https://www.soundonsound.com/techniques/creating-using-synth-pad-sounds) [snippet/blog]
- Wallmark: orchestration-treatise corpus analysis of timbre semantics (Psychology of Music 47(4):585-605, 2019); seven classes of descriptor origin (per Sutar et al.). — [Wallmark via search results](https://core.ac.uk/download/491516275.pdf) [snippet]

### Inferences
- Guitar terms with a spectral recipe: scooped (negative 400-1000 Hz bump, positive lows/highs), twangy (lower-mid dip, high boost), glassy/chimey (high-frequency emphasis, soft attack), creamy (mid-forward, rolled-off highs, compressed sustain), crunchy/fuzzy (distortion, with harmonic count increasing); exact corners are not documented in the sources above.

### Gaps
- No source gave Hz ranges for jangly/glassy/chimey/biting; the Sutar paper's full per-adjective results were not mined.
- Keyboard-specific adjective research (bell-like, lush, dreamy) found nothing measured.

## 2c. Timbre-semantics research: descriptors and reported correlations

### Takeaway
Timbre research converges on three semantic axes (luminance, texture, mass) with acoustic correlates spectral centroid/energy distribution, noisiness/flux/roughness, and attack/inharmonicity; Audio Commons provides ready-made 0-100 models with reported r around 0.7-0.9, and Fenton & Lee give a validated punch model (r = 0.849).

### Cited Findings
- Zacharakis, Pastiadis & Reiss, Music Perception 31(4), 2014: 23 tones, 30 adjectives, English and Greek groups; 3-factor solution explained 82% of variance: luminance, texture, mass. Acoustic PCA (4 components, 83.3%): C1 energy distribution of harmonic partials (normalised spectral centroid .96, tristimulus 3 .93, spread .79); C2 spectrotemporal (noisiness .91, spectral flux .88, centroid std .82); C3 centroid variation and inharmonicity (.79 each); C4 temporal (log attack time .83). Correlations: English texture vs C1 .74; English luminance vs C1 .61; English mass vs C3 .70 and vs F0 -.76; Greek texture vs C1 -.75; Greek luminance vs C3 .68 and F0 -.58; Greek mass none. Cross-language Spearman for some adjectives: brilliant .77, bright .80, rough .82, harsh .82, dense .80, warm .73, rounded .86, dirty .77, shrill .85, deep .85, dry .61, cold .50, compact .02. — [paper](https://joshreiss.github.io/documents/2014/Zacharakis%20Pastiadis%20Reiss%20-%20Music%20Perception.pdf) [fetched]
- 2015 follow-up: luminance vs F0 -.74 (Greek), -.63 (English); luminance vs harmonic energy distribution .64/.73; mass weak. — [Music Perception 2015](https://joshreiss.github.io/documents/2015/Zacharakis%20Pastiadis%20Reiss%20-%20Music%20Perception%202015.pdf) [fetched]. 2016 JAES confirmatory — [AES 18372](https://aes2.org/publications/elibrary-page/?id=18372) [snippet].
- Audio Commons timbral models (Pearce, Brookes, Mason): brightness = ratio of high-frequency energy to total plus spectral centroid above cutoff (6th-order filters), r = .86, rho = .83; depth = low-frequency spectral centroid, LF energy proportion, duration, pitch, r = .89, rho = .86; roughness = Vassilakis model, r = .70, rho = .71 (a 15-300 Hz envelope-strength alternative was worse); warmth = multilinear regression, r = .79, rho = .79; sharpness r = .78; hardness = iterative multilinear regression over 15 features (r not extracted); boominess r not extracted. Python package outputs ~0-100 for hardness, depth, brightness, warmth; roughness, sharpness, booming unbounded non-negative. — [D5.7 evaluation report](https://audiocommons.github.io/assets/files/AC-WP5-Surrey-D5.7%20Evaluation%20report%20on%20the%20second%20prototypes%20of%20the%20timbral%20characterisation%20tools.pdf) [fetched], [timbral_models 0.3.0](https://pypi.org/project/timbral_models/0.3.0/), [blog](https://audiocommons.github.io/2018/09/05/timbre-sound.html). Earlier prototype rho: depth .78, brightness .74, roughness .84 [snippet].
- Fenton & Lee, "A perceptual model of punch based on weighted transient loudness", JAES 67(6), 2019: median-filter transient separation; octave-band onset-time weights from shaped noise bursts; PM95 correlation r = 0.849 with listener ratings. — [Huddersfield repository](https://pure.hud.ac.uk/en/publications/a-perceptual-model-of-punch-based-on-weighted-transient-loudness/) [abstract]
- Lakatos 2000: spectral centroid and rise time are principal perceptual dimensions for harmonic and percussive timbres, independent of musical training; percussive spaces more context-dependent. McAdams' three dimensions: log attack time, spectral centroid, spectral flux; percussive descriptors cited: log-attack time, temporal centroid, spectral centroid; Depalle/McAdams/Kazazis found attack temporal centroid more explanatory than attack time. — [Lakatos 2000 (hosted copy)](https://acousticslab.org/RECA293/293Files/293Downloads/Lakatos2000_Timbre.pdf), [McAdams 2019 ch.2](https://www.mcgill.ca/mpcl/files/mpcl/mcadams_2019_timbreacoustperceptcogn_ch2.pdf), [McAdams 2015 handbook](https://www.mcgill.ca/mpcl/files/mpcl/mcadams_2015_oxfordhdbkmuspsychol.pdf), [Depalle et al. catalogue entry](https://katalog.lib.cas.cz/KNAV/EdsRecord/edsair,edsair.doi.dedup.....9340f1e37340c62c0cdfae74b68f2d81) [snippet]
- Saitis & Weinzierl, "The Semantics of Timbre" (Springer HAR vol 69, 2019): brightness relates to spectral centroid; faster attacks sound brighter at equal centroid. — [DepositOnce](https://depositonce.tu-berlin.de/handle/11303/15241) [snippet]; QMUL brightness project — [comma.eecs.qmul.ac.uk](https://comma.eecs.qmul.ac.uk/projects/timbral_brightness/)
- Peeters' Timbre Toolbox descriptor set: not fetched.

### Inferences
- Mapping for numeric checks: luminance/brightness -> spectral centroid / HF-to-total energy ratio; texture/roughness -> noisiness, spectral flux, Vassilakis roughness; mass/depth -> LF energy ratio and LF centroid; punch -> Fenton & Lee model (or onset slope + crest factor); attack feel -> log attack time/temporal centroid.
- Where correlation values differ across languages (Greek mass none) vocabulary should be tested rather than assumed.

### Gaps
- Fenton & Lee onset-weight values (ms and per-octave) not extracted. Peeters toolbox and Pearce boominess/hardness correlations not retrieved. Roughness/inharmonicity values for drums not found.

## 2d. Drum-specific perceptual studies (2015-2026)

### Takeaway
Little dedicated work was found: a Salford study on percussive low-frequency perception in rooms, a punch model, and older drum-sample similarity work.

### Cited Findings
- Howard et al. (Salford), "Modelling the perception of percussive low frequency instruments in rooms": kick drums auralised in rooms, rated on bass-quality attributes, modelled with a random forest on MIR features. — [Salford repository](https://salford-repository.worktribe.com/output/1347011) [snippet; 403 on fetch]
- Pampalk et al., "Content-based organization and visualization of music/drum sample similarity", IEEE TASLP 2008 — [AIST PDF](https://staff.aist.go.jp/m.goto/PAPER/IEEETASLP200802pampalk.pdf) [snippet]
- Fenton & Lee punch model (2c) is the closest validated percussive-quality measure (2015 AES139 conference version abstract only).

### Inferences
- Combined with Lakatos/McAdams results on percussive timbre (spectral centroid, rise time, temporal centroid), these suggest drum checks should use onset/attack descriptors plus LF decay, not centroid alone.

### Gaps
- No kick-attribute or snare-descriptor perceptual study 2015-2026 found beyond the above; no Salford attribute list or correlations accessible.
