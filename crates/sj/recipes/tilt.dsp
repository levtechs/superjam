// words: bright brighter dark darker warm warmer tilt tone dull
// how: a low shelf and a high shelf that move in opposite directions around one pivot.
import("stdfaust.lib");
tilt_db = hslider("tilt_db", 0, -9, 9, 0.1);
pivot_hz = hslider("pivot_hz", 800, 300, 2500, 1);
process = fi.low_shelf(0 - tilt_db, pivot_hz) : fi.high_shelf(tilt_db, pivot_hz);
