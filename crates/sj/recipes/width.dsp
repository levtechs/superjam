// words: width wide stereo spread narrow big image sides mono
// how: lifts the difference between left and right and adds a short delayed copy to the sides; the lows stay in the middle.
import("stdfaust.lib");
amount = hslider("amount", 0, 0, 1, 0.001) : si.smoo;
low = hslider("low_hz", 150, 20, 400, 1) : si.smoo;
hi(x) = x : fi.highpass(2, low);
process(l, r) = m + s2, m - s2
with {
  m = (l + r) * 0.5;
  s = (l - r) * 0.5;
  extra = m : de.delay(4096, int(0.013 * ma.SR)) : hi : fi.lowpass(1, 9000);
  s2 = s + amount * (1.2 * hi(s) - (s - hi(s)) + 1.1 * extra);
};
