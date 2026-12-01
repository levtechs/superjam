// wobble: a mono bass whose resonant lowpass opens and closes with an LFO (restarted on each note), over a clean sine.
// Controls a curve can move: rate (LFO in Hz), cutoff (Hz at the top of each wobble), low (Hz at the bottom),
// resonance, glide (seconds between overlapping notes).
import("stdfaust.lib");
// Four poles: two state-variable lowpasses, the resonance on the second.
lp4(fc, q) = fi.svf.lp(fc, 0.54) : fi.svf.lp(fc, q);
freq = hslider("freq", 55, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
glide = hslider("glide", 0.05, 0, 1, 0.001);
legato = hslider("legato", 0, 0, 1, 1);
f = freq : si.smooth(ba.tau2pole(glide * legato));
rate = hslider("rate", 2, 0.05, 32, 0.01) : si.smoo;
cutoff = hslider("cutoff", 2400, 40, 20000, 1) : si.smoo;
low = hslider("low", 70, 20, 2000, 1) : si.smoo;
resonance = hslider("resonance", 3, 0.5, 10, 0.01) : si.smoo;
trig = gate > gate';
ph = (+(rate / ma.SR) : ma.frac) ~ *(1 - trig);
lfo = 0.5 + 0.5 * cos(2 * ma.PI * ph);
fc = max(30, min(ma.SR * 0.45, low * pow(max(cutoff, low) / low, lfo)));
body = os.sawtooth(f) + os.sawtooth(f * 1.007) + os.square(f * 0.5) * 0.6;
growl = body : lp4(fc, resonance) : *(0.45) : ma.tanh : fi.svf.hp(90, 0.707);
sub = os.osc(f) * 0.5;
env = en.adsr(0.004, 0.1, 1, 0.08, gate);
amp = env * (0.4 + 0.6 * gain) * 0.6;
process = (growl + sub) * amp;
