// sub: a mono sine bass with a little warmth from soft drive, for the low end under everything.
// Controls a curve can move: cutoff (Hz), drive (0-1), glide (seconds between overlapping notes).
import("stdfaust.lib");
freq = hslider("freq", 55, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
glide = hslider("glide", 0.04, 0, 1, 0.001);
legato = hslider("legato", 0, 0, 1, 1);
f = freq : si.smooth(ba.tau2pole(glide * legato));
cutoff = hslider("cutoff", 1200, 40, 20000, 1) : si.smoo;
drive = hslider("drive", 0.2, 0, 1, 0.01) : si.smoo;
k = 1 + 4 * drive;
s = os.osc(f) : *(k) : ma.tanh : /(ma.tanh(k));
env = en.adsr(0.004, 0.1, 1, 0.06, gate);
amp = env * (0.4 + 0.6 * gain) * 0.7;
process = s : fi.svf.lp(max(30, min(ma.SR * 0.45, cutoff)), 0.707) : *(amp);
