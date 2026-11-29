// words: tight tighter tighten gate ring short dry damp choke
// how: turns the sound down once it has fallen below the level of its own hit. Relative to the hit, so it
// works at any playing level, and quiet notes played soon after a loud one stay open.
import("stdfaust.lib");
depth_db = hslider("depth_db", 0, 0, 30, 0.1);
open_ratio = hslider("open_ratio", 3, 1.5, 8, 0.01);
env = abs : an.amp_follower_ar(0.0005, 0.015);
ref = abs : an.amp_follower_ar(0.0005, 0.4);
rel(x) = env(x) / max(1e-6, ref(x));
closed(x) = 1 - min(1, rel(x) * open_ratio);
gain(x) = ba.db2linear(0 - depth_db * closed(x)) : si.smooth(ba.tau2pole(0.004));
process = _ <: _, gain : *;
