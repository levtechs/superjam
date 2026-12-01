// reese: a mono bass of detuned saws that drift against each other, darkened by a lowpass and driven, over a clean sine.
// Controls a curve can move: cutoff (Hz), detune (semitones), drive (0-1), glide (seconds between overlapping notes).
import("stdfaust.lib");
// Four poles: two state-variable lowpasses, the resonance on the second.
lp4(fc, q) = fi.svf.lp(fc, 0.54) : fi.svf.lp(fc, q);
freq = hslider("freq", 55, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
glide = hslider("glide", 0.06, 0, 1, 0.001);
legato = hslider("legato", 0, 0, 1, 1);
f = freq : si.smooth(ba.tau2pole(glide * legato));
cutoff = hslider("cutoff", 900, 40, 20000, 1) : si.smoo;
detune = hslider("detune", 0.14, 0, 1, 0.001) : si.smoo;
drive = hslider("drive", 0.5, 0, 1, 0.01) : si.smoo;
saw(d) = os.sawtooth(f * pow(2, d / 12));
l = saw(0 - detune) + saw(detune * 0.37) * 0.8 + saw(detune * 0.81) * 0.5;
r = saw(detune) + saw(0 - detune * 0.41) * 0.8 + saw(0 - detune * 0.77) * 0.5;
sub = os.osc(f) * 0.7;
lp = lp4(max(30, min(ma.SR * 0.45, cutoff)), 1.1);
k = 1 + 5 * drive;
sat(x) = ma.tanh(x * k) / ma.tanh(k);
env = en.adsr(0.005, 0.2, 0.9, 0.12, gate);
amp = env * (0.4 + 0.6 * gain) * 0.55;
process = l, r : lp, lp : *(0.5) + sub, *(0.5) + sub : sat, sat : *(amp), *(amp);
