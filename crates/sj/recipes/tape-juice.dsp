// words: juicy juice tape warm saturation saturate thick analog fat glue
// how: asymmetric soft clipping (even harmonics) on a wet path, with a low bump and a softened top; mix brings it in.
import("stdfaust.lib");
mix = hslider("mix", 0, 0, 1, 0.001);
drive_db = hslider("drive_db", 0, 0, 24, 0.1);
bump_db = hslider("bump_db", 0, 0, 6, 0.1);
top_hz = hslider("top_hz", 9000, 3000, 16000, 1);
g = ba.db2linear(drive_db);
bias = 0.12;
sat = *(g) : +(bias) : ma.tanh : -(ma.tanh(bias)) : /(pow(g, 0.7));
wet = sat : fi.peak_eq(bump_db, 90, 90) : fi.lowpass(1, top_hz);
process = _ <: *(1 - mix), (wet : *(mix)) :> _;
