// words: crack crisp snap click bite presence cut dull duller
// how: a wide bell in the presence range with a smaller one for body, moving together.
import("stdfaust.lib");
amt_db = hslider("amt_db", 0, -12, 12, 0.1);
freq_hz = hslider("freq_hz", 4500, 2000, 7000, 1);
process = fi.peak_eq(amt_db, freq_hz, freq_hz * 0.8) : fi.peak_eq(amt_db * 0.4, 220, 160);
