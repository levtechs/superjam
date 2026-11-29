// words: heavy heavier weight boomy boom thump low sub light lighter thin
// how: a low shelf for weight with a small opposite move in the low mids so it does not turn to mud.
import("stdfaust.lib");
low_db = hslider("low_db", 0, -9, 9, 0.1);
freq_hz = hslider("freq_hz", 80, 50, 160, 1);
process = fi.low_shelf(low_db, freq_hz) : fi.peak_eq(low_db * (0 - 0.35), 320, 250);
