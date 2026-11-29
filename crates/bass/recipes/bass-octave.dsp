// Bass from guitar, live: an octave divider with a lag-bank pitch detector, shaped like a bass string.
//
// No grains and no pitch-shift delay lines, so it cannot warble. A bank of 68 lags (half a
// semitone apart, 65 to 520 Hz) measures how well the guitar repeats itself (AMDF); the shortest
// lag that repeats well is the period. That period steers a low-pass that keeps only the
// fundamental, a Schmitt trigger squares it, a flip-flop halves it, and the flip-flop folds the
// clean fundamental into a wave one octave down that follows the string exactly (vibrato, bends,
// slides). Harmonics are made from that wave, bright at the pluck and rounder as the note rings,
// with a short low-passed pick click on top so the note speaks before the octave is known.
import("stdfaust.lib");

mix = hslider("mix", 0, 0, 1, 0.001) : si.smoo;
tone = hslider("tone", 0.5, 0, 1, 0.01) : si.smoo;
pluck = hslider("pluck", 0.5, 0, 1, 0.01) : si.smoo;

hi_hz = 520.0;
nl = 73;
lag(i) = int(ma.SR / (hi_hz * pow(2.0, 0.0 - i / 24.0)) + 0.5);
big = 100000.0;

// smallest of n signals (own code; the library's version is GPL)
minof(1) = _;
minof(n) = (minof(n - 1), _) : min;

follow(a, r) = abs : an.amp_follower_ar(a, r);
toggle(e) = \(p).(select2(e, p, 1 - p)) ~ _;
schmitt(th, s) = (select2(s < (0 - th), _, 0) : select2(s > th, _, 1)) ~ _;

// A new pluck: the fast envelope jumps well above the slow one.
onset(x) = hit > hit' with {
  ef = x : follow(0.0005, 0.02);
  es = x : follow(0.03, 0.03);
  hit = (ef > 1.9 * es + 0.00008);
};

// Period in samples (big when nothing repeats) and clarity (0 noise .. 1 a clean tone).
period(x) = per, clar
with {
  xa = x : fi.lowpass(2, 600);
  d(i) = xa <: _, de.delay(4096, lag(i)) : - : abs : si.smooth(ba.tau2pole(0.003));
  c(i, v, t) = select2(v < t, big, lag(i));
  pick = si.bus(nl) <: (si.bus(nl), ((si.bus(nl) :> _) <: si.bus(nl)))
       : ro.interleave(nl, 2) : par(i, nl, (_, *(THR / nl)) : c(i)) : minof(nl);
  stats = si.bus(nl) <: (minof(nl), (si.bus(nl) :> /(nl)));
  b = par(i, nl, d(i));
  per = b : pick;
  clar = b : stats : \(mn, me).(1 - mn / max(me, 0.000001)) : max(0);
};
THR = 0.35;
HYST = 0.15;
KO = 0.6;
KE = 1.0;
K2 = 1.0;
PUNCH = 0.6;
PUNCH_S = 0.1;
CUT0 = 400;
CUT1 = 600;
GROWL = 2.0;
EVEN_S = 0.015;

bass(x) = out
with {
  xh = x : fi.highpass(2, 40);
  pc = xh : period;
  raw = pc : (_, !);
  clar = pc : (!, _);
  found = raw < big;
  // hold the last good period through gaps
  p = \(q).(select2(found, q, raw)) ~ _ : max(16);
  // stable over the last 2 ms: the same note, not a passing guess
  stable = found * (abs(p / max(p@(int(0.002 * ma.SR)), 1) - 1) < 0.06);
  fc = 1.35 * ma.SR / p : min(800) : si.smooth(ba.tau2pole(0.001));
  s = xh : fi.lowpass(4, fc);
  es = s : follow(0.0005, 0.04);
  q = schmitt(HYST * es + 0.000005, s);
  rise = q > q';
  // accept one crossing per period: a second crossing sooner than 0.7 periods is a harmonic
  tc = \(c).(select2(rise * (c > 0.7 * p), c + 1, 0)) ~ _;
  acc = tc < tc';
  ff = toggle(acc) * 2 - 1 : si.smooth(ba.tau2pole(0.0002));
  sn = s / max(es, 0.000004) : max(-1.2) : min(1.2);
  sub = sn * ff;
  level = x : follow(0.002, 0.08);
  conf = stable * (level > 0.00015) : si.smooth(ba.tau2pole(0.003));
  // a bass string's harmonics: the odd ones come from the divided wave; the second is the guitar's
  // clean fundamental, and the higher even ones are the guitar's own harmonics, so they ring and
  // fade like a string does
  odd = sub + 0.25 * ma.tanh(2.5 * sub);
  envx = xh : follow(0.0005, 0.05);
  even = K2 * sn + (xh / max(envx, 0.000004));
  ons = onset(x);
  ad = \(v).(select2(ons, v * ba.tau2pole(0.22), 1.0)) ~ _;
  ad_p = \(v).(select2(ons, v * ba.tau2pole(PUNCH_S), 1.0)) ~ _;
  ad_fast = \(v).(select2(ons, v * ba.tau2pole(0.010), 1.0)) ~ _;
  env = x : follow(0.003, 0.12);
  // string brightness: open at the pluck, closing as the note rings
  cut = CUT0 + (CUT1 + 3000 * tone) * ad + 800 * tone : min(8000);
  // the even part waits for the octave below to be established, so the guitar's octave never leads
  conf2 = conf : si.smooth(ba.tau2pole(EVEN_S));
  voiced = (KO * odd * conf + KE * even * conf2 * conf2) * env * (1 - PUNCH + 2 * PUNCH * ad_p) : fi.lowpass(2, cut);
  // the pick click: short, low-passed, so it reads as attack rather than as the guitar's octave
  thump = xh * ad_fast * (0.3 + 0.8 * pluck) : fi.lowpass(2, 700 + 1500 * tone);
  wet0 = voiced + thump;
  // bass pickup and body: no rumble, a little growl near 800, gentle compression
  wet = wet0 : fi.highpass(2, 38) : fi.peak_eq(GROWL, 800, 600) : fi.peak_eq(-4, 1700, 1200)
      : co.compressor_mono(2, -18, 0.01, 0.2) : *(1.6);
  out = x * (1 - mix) + wet * mix;
};

process = bass;
