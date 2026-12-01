// words: limit limiter loud louder master ceiling peaks maximize finish
// how: a lookahead limiter linked across both sides: the sound is pushed up and its peaks are held under the ceiling.
import("stdfaust.lib");
push_db = hslider("push_db", 0, 0, 12, 0.01) : si.smoo;
ceil_db = hslider("ceiling_db", -1, -6, 0, 0.1) : si.smoo;
rel_ms = hslider("release_ms", 120, 20, 600, 1);
L = 128;
pre = ba.db2linear(push_db);
top = ba.db2linear(ceil_db);
rel = exp(-1 / (rel_ms * 0.001 * ma.SR));
need(l, r) = min(1, top / max(1e-9, max(abs(l), abs(r)) * pre));
follow = _ : (min ~ (_ <: _ * rel + (1 - rel)));
mn(n) = _ <: _, @(n) : min;
hold = mn(1) : mn(2) : mn(4) : mn(8) : mn(16) : mn(32) : mn(64);
box = _ <: _, @(L) : - : + ~ _ : /(L);
gain(l, r) = need(l, r) : follow : hold : box : min(1);
safe(x) = max(-top, min(top, x));
process(l, r) = safe(l * pre : @(L) : *(g)), safe(r * pre : @(L) : *(g))
with { g = gain(l, r); };
