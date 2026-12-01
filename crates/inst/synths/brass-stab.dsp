// brass-stab: a short, punchy synth brass for stabs and riffs: detuned saws with a scoop up into the note and a filter that blooms.
// Controls a curve can move: cutoff (Hz at the top of the bloom), detune (semitones).
import("stdfaust.lib");
// Four poles: two state-variable lowpasses, the resonance on the second.
lp4(fc, q) = fi.svf.lp(fc, 0.54) : fi.svf.lp(fc, q);
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
cutoff = hslider("cutoff", 4000, 40, 20000, 1) : si.smoo;
detune = hslider("detune", 0.08, 0, 1, 0.001) : si.smoo;
scoop = 1 - 0.03 * (1 - en.adsr(0.05, 0.01, 1, 0.01, gate));
fr = freq * scoop;
saw(d) = os.sawtooth(fr * pow(2, d / 12));
l = saw(0 - detune) + saw(detune * 0.6) * 0.8 + os.square(fr) * 0.3;
r = saw(detune) + saw(0 - detune * 0.6) * 0.8 + os.square(fr) * 0.3;
fenv = en.adsr(0.02, 0.18, 0.35, 0.12, gate);
fc = max(30, min(ma.SR * 0.45, 200 + cutoff * fenv * (0.5 + 0.5 * gain)));
lp = lp4(fc, 1.2);
env = en.adsr(0.006, 0.2, 0.55, 0.12, gate);
amp = env * (0.3 + 0.7 * gain) * 0.13;
process = l, r : lp, lp : *(amp), *(amp);
