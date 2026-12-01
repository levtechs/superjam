// 808: the long booming bass of hip-hop and trap: a sine that drops in pitch at the hit, driven for grit,
// fading over a long decay while the note is held; mono, so a note played over the last one slides to it.
// Controls a curve can move: decay (seconds to fade 40 dB), punch (how far the pitch drops at the hit),
// drive (0-1), cutoff (Hz), glide (seconds of a slide).
import("stdfaust.lib");
freq = hslider("freq", 44, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
glide = hslider("glide", 0.08, 0, 1, 0.001);
legato = hslider("legato", 0, 0, 1, 1);
decay = hslider("decay", 2.5, 0.1, 6, 0.01);
punch = hslider("punch", 0.5, 0, 1, 0.01);
drive = hslider("drive", 0.3, 0, 1, 0.01) : si.smoo;
cutoff = hslider("cutoff", 2500, 40, 20000, 1) : si.smoo;
// Seconds since the key went down (a slide keeps the key down, so it keeps fading).
rise = gate > gate';
t = (+(1) : *(1 - rise)) ~ _ : /(ma.SR);
drop = exp(0 - t / 0.03) * punch * 12;
f = freq : si.smooth(ba.tau2pole(glide * legato)) : *(ba.semi2ratio(drop));
k = 1 + 6 * drive;
body = os.osc(f) : *(k) : ma.tanh : /(ma.tanh(k));
click = os.osc(f * 4) * exp(0 - t / 0.004) * 0.15 * punch;
fade = exp(0 - t * 4.6 / decay);
amp = fade * en.adsr(0.001, 0, 1, 0.07, gate) * (0.35 + 0.65 * gain) * 0.75;
process = body + click : fi.svf.lp(max(30, min(ma.SR * 0.45, cutoff)), 0.707) : fi.dcblocker : *(amp);
