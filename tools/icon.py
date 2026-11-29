#!/usr/bin/env python3
"""Draws SuperJam's logo, icons and wordmark into app/assets/.

    python3 tools/icon.py

The look is in SuperBrick's family without copying it: the same navy tile,
faint isometric grid and soft glow, amber isometric shading and a cyan accent
line, and the name in Helvetica Bold. The picture is SuperJam's own: five
amber level bars floating over a cyan loop arrow (what you play goes around
and is kept).

Writes logo.svg (the master), wordmark.svg, icon-16..1024.png, SuperJam.icns,
wordmark.png (for dark backgrounds), wordmark-light-bg.png and
toolbar-logo.png. Needs rsvg-convert (Homebrew librsvg), Pillow and iconutil.
"""
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "app" / "assets"

# Isometric lattice shared with SuperBrick's master: one unit is (116.9, 67.5) on screen.
CX, CY = 116.9, 67.5
FLOOR = (512.0, 562.4)  # the back corner of the floor square the picture stands on
LIFT = 162.0            # how far the bars float above the floor

DEFS = """
<filter id="bodyShadow" x="-10%" y="-10%" width="120%" height="125%">
  <feGaussianBlur in="SourceAlpha" stdDeviation="12"/>
  <feOffset dy="10" result="b"/>
  <feComponentTransfer><feFuncA type="linear" slope="0.30"/></feComponentTransfer>
  <feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge>
</filter>
<clipPath id="bodyClip"><rect x="100" y="100" width="824" height="824" rx="185" ry="185"/></clipPath>
<linearGradient id="bg" x1="0" y1="100" x2="0" y2="924" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#2F3A8C"/><stop offset="1" stop-color="#111433"/></linearGradient>
<linearGradient id="kT" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFDC70"/><stop offset="1" stop-color="#FFC944"/></linearGradient>
<linearGradient id="kL" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#F59F20"/><stop offset="1" stop-color="#EA8E15"/></linearGradient>
<linearGradient id="kR" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#CC6510"/><stop offset="1" stop-color="#B4550A"/></linearGradient>
<radialGradient id="glow" cx="512" cy="600" r="380" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#4A57C8" stop-opacity="0.55"/><stop offset="1" stop-color="#4A57C8" stop-opacity="0"/></radialGradient>
<radialGradient id="pool" cx="512" cy="697" r="240" gradientTransform="translate(0 697) scale(1 0.577) translate(0 -697)" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#5FE0FF" stop-opacity="0.26"/><stop offset="1" stop-color="#5FE0FF" stop-opacity="0.04"/></radialGradient>
"""


def iso(x, y, z=0.0):
    """A lattice point (x, y) at height z pixels, on screen."""
    return (FLOOR[0] + (x - y) * CX, FLOOR[1] + (x + y) * CY - z)


def pts(*ps):
    return " L".join(f"{x:.1f},{y:.1f}" for x, y in ps)


def grid():
    d = []
    for i in range(-30, 31):
        x0, y0 = FLOOR[0] + i * CX, FLOOR[1] + i * CY
        d.append(f"M{x0 - 60 * CX:.1f},{y0 + 60 * CY:.1f} L{x0 + 60 * CX:.1f},{y0 - 60 * CY:.1f}")
        x1 = FLOOR[0] - i * CX
        d.append(f"M{x1 - 60 * CX:.1f},{y0 - 60 * CY:.1f} L{x1 + 60 * CX:.1f},{y0 + 60 * CY:.1f}")
    return f'<path d="{" ".join(d)}" stroke="#FFFFFF" stroke-opacity="0.045" stroke-width="3" fill="none"/>'


def loop_ring():
    """A cyan loop arrow on the floor under the bars: SuperJam keeps what you play around and around.
    It takes SuperBrick's cyan line (same colour, width and round ends) but not its shape."""
    import math
    cx, cy = iso(1, 1)
    r = 1.39                                   # lattice units, so the ring spans the tile like the bars do
    rx, ry = r * CX * math.sqrt(2), r * CY * math.sqrt(2)
    at = lambda phi: (cx + rx * math.cos(phi), cy + ry * math.sin(phi))
    a0, a1 = math.radians(122), math.radians(360 + 58)   # leave a gap at the front for the arrowhead
    arc = [at(a0 + (a1 - a0) * i / 120) for i in range(121)]
    end = arc[-1]
    tx, ty = -rx * math.sin(a1), ry * math.cos(a1)
    n = math.hypot(tx, ty)
    tx, ty = tx / n, ty / n
    head = 46
    left = (end[0] - head * (tx * 0.8 - ty * 0.75), end[1] - head * (ty * 0.8 + tx * 0.75))
    right = (end[0] - head * (tx * 0.8 + ty * 0.75), end[1] - head * (ty * 0.8 - tx * 0.75))
    return "\n".join([
        f'<ellipse cx="{cx:.1f}" cy="{cy:.1f}" rx="{rx:.1f}" ry="{ry:.1f}" fill="url(#pool)"/>',
        f'<path d="M{pts(*arc)}" fill="none" stroke="#5FE0FF" stroke-width="20" stroke-linecap="round" stroke-linejoin="round"/>',
        f'<path d="M{pts(left, end, right)}" fill="none" stroke="#5FE0FF" stroke-width="20" stroke-linecap="round" stroke-linejoin="round"/>',
    ])


HEIGHTS = [130.0, 232.0, 300.0, 206.0, 118.0]
SIDE = 0.34   # a bar's footprint, in lattice units
STEP = 0.40   # bars stand along the floor's left-to-right diagonal


def bars():
    out = []
    for k, h in enumerate(HEIGHTS):
        t = 1.0 + (k - 2) * STEP
        cx, cy = t, 2.0 - t
        s = SIDE / 2
        lo, hi = LIFT, LIFT + h
        back, right, front, left = (cx - s, cy - s), (cx + s, cy - s), (cx + s, cy + s), (cx - s, cy + s)
        top = [iso(*p, hi) for p in (back, right, front, left)]
        L = [iso(*left, hi), iso(*front, hi), iso(*front, lo), iso(*left, lo)]
        R = [iso(*front, hi), iso(*right, hi), iso(*right, lo), iso(*front, lo)]
        out += [
            f'<path d="M{pts(*L)} Z" fill="url(#kL)"/>',
            f'<path d="M{pts(*R)} Z" fill="url(#kR)"/>',
            f'<path d="M{pts(*top)} Z" fill="url(#kT)"/>',
            f'<path d="M{pts(top[3], top[2], top[1])}" fill="none" stroke="#FFF4D6" stroke-opacity="0.55" '
            'stroke-width="5" stroke-linejoin="round" stroke-linecap="round"/>',
        ]
    return "\n".join(out)


def tile():
    return (f'<g filter="url(#bodyShadow)"><rect x="100" y="100" width="824" height="824" rx="185" ry="185" fill="url(#bg)"/></g>'
            f'<g clip-path="url(#bodyClip)"><rect x="100" y="100" width="824" height="824" fill="url(#glow)"/>'
            f"{grid()}\n{loop_ring()}\n{bars()}</g>")


def logo_svg():
    return ('<!-- SuperJam app icon master: 1024x1024, a sibling of SuperBrick\'s tile: '
            'five amber level bars floating over a cyan loop arrow. Made by tools/icon.py. -->\n'
            f'<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">\n'
            f"<defs>{DEFS}</defs>\n{tile()}\n</svg>\n")


# The name sits like SuperBrick's: 155 px Helvetica Bold, baseline 203.8, starting at x 351.
TEXT_X, BASELINE, SIZE = 351.0, 203.8, 155.0


def text_width(text):
    from PIL import ImageFont
    font = ImageFont.truetype("/System/Library/Fonts/Helvetica.ttc", 1000, index=1)
    return font.getlength(text) * SIZE / 1000


def wordmark_svg(colour):
    width = round(TEXT_X + text_width("SuperJam") + 24)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="300" viewBox="0 0 {width} 300">\n'
            "<title>SuperJam</title>\n"
            f'<svg x="12" y="12" width="276" height="276" viewBox="100 100 824 824" overflow="hidden">'
            f"<defs>{DEFS}</defs>{tile()}</svg>\n"
            f'<text x="{TEXT_X}" y="{BASELINE}" font-family="Helvetica" font-weight="bold" font-size="{SIZE}" '
            f'fill="{colour}">SuperJam</text>\n</svg>\n')


def render(svg_path, png_path, width=None, height=None):
    cmd = ["rsvg-convert", str(svg_path), "-o", str(png_path)]
    if width:
        cmd += ["-w", str(width)]
    if height:
        cmd += ["-h", str(height)]
    subprocess.run(cmd, check=True)


def main():
    if not shutil.which("rsvg-convert"):
        raise SystemExit("needs rsvg-convert: brew install librsvg")
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "logo.svg").write_text(logo_svg())
    (OUT / "wordmark.svg").write_text(wordmark_svg("#FFFFFF"))
    for size in (16, 32, 64, 128, 256, 512, 1024):
        render(OUT / "logo.svg", OUT / f"icon-{size}.png", size, size)
    with tempfile.TemporaryDirectory() as tmp:
        light = Path(tmp) / "light.svg"
        light.write_text(wordmark_svg("#1A1F4D"))
        render(OUT / "wordmark.svg", OUT / "wordmark.png", height=300)
        render(light, OUT / "wordmark-light-bg.png", height=300)
        render(OUT / "wordmark.svg", OUT / "toolbar-logo.png", height=44)
        iconset = Path(tmp) / "SuperJam.iconset"
        iconset.mkdir()
        for size in (16, 32, 128, 256, 512):
            render(OUT / "logo.svg", iconset / f"icon_{size}x{size}.png", size, size)
            render(OUT / "logo.svg", iconset / f"icon_{size}x{size}@2x.png", size * 2, size * 2)
        subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(OUT / "SuperJam.icns")], check=True)
    print(f"wrote the logo, icons and wordmark to {OUT}")


if __name__ == "__main__":
    main()
