// noise: filtered noise for risers, sweeps, whooshes and the air behind a drop. The note places a resonant band
// in it, so the key and a `pitch` curve move that band; ramp `cutoff` up for a riser, `highpass` up for a sweep
// that thins out, `band` up for a whistle that sings the note.
// Controls a curve can move: cutoff (Hz), highpass (Hz), resonance (0-1), band (0-1), width (0-1), attack (s),
// release (s).
import("stdfaust.lib");
freq = hslider("freq", 440, 20, 20000, 0.01);
gain = hslider("gain", 0.8, 0, 1, 0.01);
gate = button("gate");
cutoff = hslider("cutoff", 12000, 40, 20000, 1) : si.smoo;
highpass = hslider("highpass", 20, 20, 12000, 1) : si.smoo;
resonance = hslider("resonance", 0.3, 0, 1, 0.01) : si.smoo;
band = hslider("band", 0.25, 0, 1, 0.01) : si.smoo;
width = hslider("width", 0.7, 0, 1, 0.01) : si.smoo;
attack = hslider("attack", 0.01, 0.001, 8, 0.001);
release = hslider("release", 0.3, 0.01, 8, 0.01);
f = freq : si.smoo;
lim(x) = max(30, min(ma.SR * 0.45, x));
q = 0.8 + resonance * 10;
// Two noises that do not match: their sum is the middle, their difference the sides.
mid = no.noises(2, 0);
sides = no.noises(2, 1) * width;
// Plain noise through the highpass and the lowpass, with the note's band mixed in.
shape(x) = x : fi.svf.hp(lim(highpass), 0.707) : fi.svf.lp(lim(cutoff), 0.707) <: *(1 - band), (fi.svf.bp(lim(f), q) : *(band * 1.6)) :> _;
env = en.asr(attack, 1, release, gate);
amp = env * (0.4 + 0.6 * gain) * 0.45;
process = (mid + sides) / (1 + width * 0.5), (mid - sides) / (1 + width * 0.5) : shape, shape : *(amp), *(amp);
