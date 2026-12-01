// growl: a mono FM bass pushed through moving vowel filters ("oh" to "ah" and back), over a clean sine.
// Controls a curve can move: rate (vowel movement in Hz), cutoff (Hz), index (FM depth 0-1), glide.
import("stdfaust.lib");
freq = hslider("freq", 55, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
glide = hslider("glide", 0.05, 0, 1, 0.001);
legato = hslider("legato", 0, 0, 1, 1);
f = freq : si.smooth(ba.tau2pole(glide * legato));
rate = hslider("rate", 3, 0.05, 32, 0.01) : si.smoo;
cutoff = hslider("cutoff", 7000, 40, 20000, 1) : si.smoo;
index = hslider("index", 0.5, 0, 1, 0.01) : si.smoo;
trig = gate > gate';
ph = (+(rate / ma.SR) : ma.frac) ~ *(1 - trig);
lfo = 0.5 - 0.5 * cos(2 * ma.PI * ph);
idx = 1 + 6 * index * (0.4 + 0.6 * lfo);
fm = os.osc(f + idx * f * os.osc(f)) : *(2.5) : ma.tanh;
mix(a, b) = a + (b - a) * lfo;
formant(lo, hi, q) = fi.resonbp(mix(lo, hi), q, 1);
voc = fm <: formant(420, 780, 5), formant(820, 1200, 6) * 0.8, formant(2500, 2650, 8) * 0.4 :> _;
grit = voc : *(2) : ma.tanh : fi.svf.lp(max(30, min(ma.SR * 0.45, cutoff)), 0.8) : fi.svf.hp(80, 0.707);
sub = os.osc(f) * 0.5;
env = en.adsr(0.004, 0.1, 1, 0.08, gate);
amp = env * (0.4 + 0.6 * gain) * 0.6;
process = (grit * 0.6 + sub) * amp;
