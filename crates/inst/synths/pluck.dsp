// pluck: a short bright synth pluck for chords and arpeggios: detuned saws through a lowpass that snaps shut.
// Controls a curve can move: cutoff (Hz at the start of each note), decay (seconds), detune (semitones).
import("stdfaust.lib");
// Four poles: two state-variable lowpasses, the resonance on the second.
lp4(fc, q) = fi.svf.lp(fc, 0.54) : fi.svf.lp(fc, q);
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
cutoff = hslider("cutoff", 7000, 40, 20000, 1) : si.smoo;
decay = hslider("decay", 0.25, 0.02, 3, 0.001) : si.smoo;
detune = hslider("detune", 0.12, 0, 1, 0.001) : si.smoo;
saw(d) = os.sawtooth(freq * pow(2, d / 12));
l = saw(0 - detune) + saw(detune * 0.5) * 0.7 + os.triangle(freq * 2) * 0.25;
r = saw(detune) + saw(0 - detune * 0.5) * 0.7 + os.triangle(freq * 2) * 0.25;
fenv = en.adsr(0.001, decay, 0, 0.1, gate);
top = cutoff * (0.5 + 0.5 * gain);
fc = max(30, min(ma.SR * 0.45, 120 * pow(max(top, 120) / 120, fenv)));
lp = lp4(fc, 1.4);
env = en.adsr(0.001, decay * 3, 0, 0.12, gate);
amp = env * (0.3 + 0.7 * gain) * 0.16;
process = l, r : lp, lp : *(amp), *(amp);
