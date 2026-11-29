// words: punchy snappy punch attack soft softer smooth transient hit
// how: fast level follower minus slow follower marks the start of each hit; that part gets a gain. Level-independent.
import("stdfaust.lib");
attack_db = hslider("attack_db", 0, -12, 12, 0.1);
fast = abs : an.amp_follower_ar(0.0005, 0.03);
slow = abs : an.amp_follower_ar(0.03, 0.03);
tr(x) = max(0, fast(x) - slow(x)) / max(1e-5, fast(x));
shape(x) = ba.db2linear(attack_db * tr(x)) : si.smooth(0.9);
process = _ <: _, shape : *;
