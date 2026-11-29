// words: amp amplifier crunch crunchy drive driven overdrive distortion gritty dirty rock marshall guitar gain
// how: tighten the lows, two soft-clipping stages with a filter between them, a tone stack, then a
// speaker-shaped filter. The mix control brings the amp in over the first part of the slider; gain rises after.
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001);
gain_db = hslider("gain_db", 6, 0, 48, 0.1);
tone = hslider("tone", 0.5, 0, 1, 0.01);
g = ba.db2linear(gain_db);
stage(k) = *(k) : +(0.1) : aa.tanh1 : fi.dcblocker;
pre = fi.highpass(1, 120) : fi.peak_eq(4, 800, 700);
stack = fi.low_shelf(0 - 2, 150) : fi.peak_eq(0 - 4, 500, 400) : fi.high_shelf(10 * tone - 6, 2200);
cab = fi.highpass(2, 85) : fi.peak_eq(3, 110, 60) : fi.peak_eq(4, 2600, 1800) : fi.lowpass(4, 5200);
amp = pre : stage(g * 0.5) : fi.lowpass(1, 6000) : stage(2.0) : stack : cab;
process = _ <: *(1 - mix), (amp : *(mix * 0.5 / (1 + g / 30))) :> _;
