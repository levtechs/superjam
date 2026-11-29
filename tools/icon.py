#!/usr/bin/env python3
"""Draws SuperJam's logo, icons and wordmark into app/assets/.

    python3 tools/icon.py

The look is in SuperBrick's family without copying it: the same navy tile,
faint isometric grid and soft glow, amber isometric shading, a cyan "where it
goes" mark with a light beam rising from it, and the name in Helvetica Bold.
The picture is SuperJam's own: an amber eighth note floating over a cyan
track of sound bars (your jam). The ring under the note is the note's own
outline on the track, framing the part of the jam it came from, and the beam
runs exactly from that ring to the note's head.

Writes logo.svg (the master), wordmark.svg, icon-16..1024.png, SuperJam.icns,
wordmark.png (for dark backgrounds), wordmark-light-bg.png and
toolbar-logo.png. Needs rsvg-convert (Homebrew librsvg), Pillow and iconutil.
"""
import math
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "app" / "assets"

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
<radialGradient id="glow" cx="512" cy="600" r="380" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#4A57C8" stop-opacity="0.55"/><stop offset="1" stop-color="#4A57C8" stop-opacity="0"/></radialGradient>
"""

# ---- isometric drawing --------------------------------------------------------------------------
# The lattice is SuperBrick's: one floor unit is (116.9, 67.5) px on screen, one unit of height 135 px.
CX, CY, H = 116.9, 67.5, 135.0
ORIGIN = [0.0, 0.0]          # set by picture() so the drawing is centred on the tile
CENTRE = (512.0, 520.0)
CYAN = "#5FE0FF"
TOP, LEFT, RIGHT = (255, 212, 92), (241, 152, 28), (192, 93, 13)   # amber faces, lit from the upper left
FRONT = "#F1981C"            # a face looking straight at the viewer: the left-face orange
SQ2 = math.sqrt(2)
U = (1 / SQ2, -1 / SQ2)      # the floor direction that runs left to right on screen
V = (1 / SQ2, 1 / SQ2)       # the floor direction that runs top to bottom on screen


def P(p):
    x, y, z = p
    return (ORIGIN[0] + (x - y) * CX, ORIGIN[1] + (x + y) * CY - z * H)


def d(ps, close=True):
    s = " L".join(f"{x:.2f},{y:.2f}" for x, y in (P(p) for p in ps))
    return f"M{s}{' Z' if close else ''}"


def normal(pts):
    """Newell's method."""
    nx = ny = nz = 0.0
    for i in range(len(pts)):
        x1, y1, z1 = pts[i]
        x2, y2, z2 = pts[(i + 1) % len(pts)]
        nx += (y1 - y2) * (z1 + z2)
        ny += (z1 - z2) * (x1 + x2)
        nz += (x1 - x2) * (y1 + y2)
    return (nx, ny, nz)


def visible(n):
    return n[0] + n[1] + n[2] > 1e-9


def shade(n):
    nx, ny, nz = n
    ln = math.sqrt(nx * nx + ny * ny + nz * nz) or 1
    w = [max(nz / ln, 0) ** 1.4, max(ny / ln, 0) ** 1.4, max(nx / ln, 0) ** 1.4]
    s = sum(w) or 1
    c = [sum(wi * col[k] for wi, col in zip(w, (TOP, LEFT, RIGHT))) / s for k in range(3)]
    return "#%02X%02X%02X" % tuple(max(0, min(255, round(v))) for v in c)


def face(pts, fill=None):
    n = normal(pts)
    return {"pts": pts, "n": n, "fill": fill or shade(n)}


def faces_svg(fs):
    out = []
    for f in sorted([f for f in fs if visible(f["n"])], key=lambda f: sum(sum(p) for p in f["pts"]) / len(f["pts"])):
        out.append(f'<path d="{d(f["pts"])}" fill="{f["fill"]}" stroke="{f["fill"]}" stroke-width="1.2" stroke-linejoin="round"/>')
    return "\n".join(out)


def signed_area(poly):
    return sum(poly[i][0] * poly[(i + 1) % len(poly)][1] - poly[(i + 1) % len(poly)][0] * poly[i][1]
               for i in range(len(poly))) / 2


def ccw(poly):
    return poly if signed_area(poly) > 0 else poly[::-1]


def solid(poly, z0, z1):
    """An upright prism over a floor outline: its side faces and its top."""
    poly = ccw(poly)
    n = len(poly)
    sides = [face([(a[0], a[1], z0), (b[0], b[1], z0), (b[0], b[1], z1), (a[0], a[1], z1)])
             for a, b in ((poly[i], poly[(i + 1) % n]) for i in range(n))]
    return sides, [(x, y, z1) for x, y in poly]


def bez(p0, p1, p2, p3, n=24):
    return [tuple((1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t * t * c + t ** 3 * e
                  for a, b, c, e in zip(p0, p1, p2, p3)) for t in (i / n for i in range(n + 1))]


# ---- the picture ----------------------------------------------------------------------------------
LANDING = (1.0, 1.0)         # floor point under the note's head
LIFT = 1.25                  # how high the head floats
HEAD_A, HEAD_B, HEAD_TILT = 0.74, 0.52, 14.0   # notehead half-length, half-width, turn (floor units, degrees)
HEAD_THICK, STEM_SIDE, STEM = 0.30, 0.25, 2.15
FLAG_DEPTH = 0.24
# The jam under the note: hits that ring out. One bar per entry, left to right.
BARS = [0.30, 0.50, 0.36, 0.78, 0.52, 0.96, 0.60, 0.86, 0.70, 0.90, 1.00, 0.62, 0.88, 0.46, 0.70, 0.40, 0.56, 0.30, 0.20]
BAR_PITCH, BAR_WIDTH, BAR_AMP = 0.24, 0.14, 1.12
BAR_OPACITY, BAR_INSIDE = 0.9, 0.35   # bars inside the ring are fainter: that part became the note


def head_outline():
    """The notehead on the floor: an ellipse a little turned, so it rises to the right like a printed note."""
    cx, cy = LANDING
    t0 = math.radians(HEAD_TILT)
    ux, uy = math.sin(t0), -math.cos(t0)
    vx, vy = math.cos(t0), math.sin(t0)
    return [(cx + HEAD_A * math.cos(t) * ux + HEAD_B * math.sin(t) * vx,
             cy + HEAD_A * math.cos(t) * uy + HEAD_B * math.sin(t) * vy)
            for t in (2 * math.pi * i / 140 for i in range(140))]


def flag_outline():
    """An eighth-note flag in screen px from the stem's top corner (x right, y down): out, down and back,
    with a blunt round tip that still reads at small sizes."""
    out = bez((0, 0), (10, 56), (86, 84), (114, 136)) + bez((114, 136), (140, 186), (130, 244), (102, 292))[1:]
    inn = bez((76, 290), (98, 244), (94, 208), (64, 186)) + bez((64, 186), (42, 168), (18, 162), (0, 160))[1:]
    (ax, ay), (bx, by) = out[-1], inn[0]
    mx, my, r = (ax + bx) / 2, (ay + by) / 2, 13
    ang = math.atan2(by - ay, bx - ax) + math.pi
    tip = [(mx + r * math.cos(ang + math.pi * j / 10), my + r * math.sin(ang + math.pi * j / 10)) for j in range(1, 10)]
    return out + tip + inn


def flag_faces(base, ztop):
    """The flag stands in the upright plane that faces the viewer, through the stem's front corner,
    and is `FLAG_DEPTH` thick going back."""
    bx, by = base
    def pt(dx, dy, back=0.0):
        t = dx / (CX * SQ2)
        return (bx + U[0] * t - V[0] * back, by + U[1] * t - V[1] * back, ztop - dy / H)
    ol = flag_outline()
    ol = ol if signed_area(ol) < 0 else ol[::-1]
    fr = [pt(x, y) for x, y in ol]
    bk = [pt(x, y, FLAG_DEPTH) for x, y in ol]
    walls = []
    for i in range(len(ol)):
        j = (i + 1) % len(ol)
        w = face([fr[i], fr[j], bk[j], bk[i]])
        if not visible(w["n"]):
            w = face([fr[i], bk[i], bk[j], fr[j]])
        walls.append(w)
    front = face(fr, FRONT)
    if not visible(front["n"]):
        front = face(fr[::-1], FRONT)
    return walls, front


def picture():
    """The note over its track. Returns (defs, body) for inside the tile, centred on it."""
    cx, cy = LANDING
    head = head_outline()
    z0, z1 = LIFT, LIFT + HEAD_THICK
    head_sides, head_top = solid(head, z0, z1)
    rx, ry = max(head, key=lambda p: p[0] - p[1])            # the head's right end on screen
    x1, y0, s = rx - 0.08, ry + 0.06, STEM_SIDE
    stem_sides, stem_top = solid([(x1 - s, y0), (x1, y0), (x1, y0 + s), (x1 - s, y0 + s)], z1 - 0.05, z1 + STEM)
    walls, front = flag_faces((x1, y0 + s), z1 + STEM)
    walls = [w for w in walls if visible(w["n"])]

    reach = max(abs((x - cx) * U[0] + (y - cy) * U[1]) for x, y in head)
    bars_out, bars_in = [], []
    for i, h in enumerate(BARS):
        t = (i - (len(BARS) - 1) / 2) * BAR_PITCH
        a = (cx + U[0] * t - V[0] * BAR_AMP * h, cy + U[1] * t - V[1] * BAR_AMP * h, 0)
        b = (cx + U[0] * t + V[0] * BAR_AMP * h, cy + U[1] * t + V[1] * BAR_AMP * h, 0)
        (bars_in if abs(t) - BAR_WIDTH / 2 < reach + 0.06 else bars_out).append((a, b))

    # centre everything that is drawn solid (the beam only fills in between)
    box = [p for f in head_sides + stem_sides + walls + [front] for p in f["pts"]] + head_top + stem_top
    box += [(x, y, 0) for x, y in head] + [p for ab in bars_out + bars_in for p in ab]
    ORIGIN[:] = [0.0, 0.0]
    xs, ys = [P(p)[0] for p in box], [P(p)[1] for p in box]
    ORIGIN[:] = [CENTRE[0] - (min(xs) + max(xs)) / 2, CENTRE[1] - (min(ys) + max(ys)) / 2]

    defs, out = [], []
    # the track
    segs = lambda ab: " ".join(f"M{P(a)[0]:.1f},{P(a)[1]:.1f} L{P(b)[0]:.1f},{P(b)[1]:.1f}" for a, b in ab)
    sw = BAR_WIDTH * CX * SQ2
    ring = d([(x, y, 0) for x, y in head])
    defs.append(f'<clipPath id="ringClip"><path d="{ring}"/></clipPath>')
    out.append(f'<path d="{segs(bars_out)}" stroke="{CYAN}" stroke-opacity="{BAR_OPACITY}" stroke-width="{sw:.1f}" '
               'stroke-linecap="round"/>')
    out.append(f'<g clip-path="url(#ringClip)"><path d="{segs(bars_in)}" stroke="{CYAN}" stroke-opacity="{BAR_INSIDE}" '
               f'stroke-width="{sw:.1f}" stroke-linecap="round"/></g>')
    # where the note lands: its own outline on the track
    out.append(f'<path d="{ring}" fill="{CYAN}" fill-opacity="0.16"/>')
    out.append(f'<path d="{ring}" fill="none" stroke="{CYAN}" stroke-width="18" stroke-linejoin="round"/>')
    # the beam: the head's visible outline dropped straight down to the ring, fading upward
    poly = ccw(head)
    n = len(poly)
    vis = [visible(normal([(a[0], a[1], 0), (b[0], b[1], 0), (b[0], b[1], z0), (a[0], a[1], z0)]))
           for a, b in ((poly[i], poly[(i + 1) % n]) for i in range(n))]
    start = next(i for i in range(n) if vis[i] and not vis[i - 1])
    chain, i = [], start
    while vis[i % n]:
        chain.append(poly[i % n])
        i += 1
    chain.append(poly[i % n])
    bottom = [(x, y, 0) for x, y in chain]
    yb = max(P(p)[1] for p in bottom)
    defs.append(f'<linearGradient id="beam" x1="0" y1="{yb:.1f}" x2="0" y2="{yb - z0 * H:.1f}" gradientUnits="userSpaceOnUse">'
                f'<stop offset="0" stop-color="{CYAN}" stop-opacity="0.45"/><stop offset="1" stop-color="{CYAN}" stop-opacity="0"/>'
                "</linearGradient>")
    out.append(f'<path d="{d(bottom + [(x, y, z0) for x, y in chain[::-1]])}" fill="url(#beam)"/>')
    # the note
    out.append(faces_svg(head_sides))
    top = d(head_top)
    out.append(f'<path d="{top}" fill="url(#kT)"/>')
    defs.append(f'<clipPath id="headTop"><path d="{top}"/></clipPath>')
    out.append(f'<path clip-path="url(#headTop)" d="{top}" fill="none" stroke="#FFF4D6" stroke-opacity="0.5" '
               'stroke-width="7.4" stroke-linejoin="round"/>')
    out.append(faces_svg(stem_sides))
    out.append(f'<path d="{d(stem_top)}" fill="url(#kT)"/>')
    out.append(faces_svg(walls))
    out.append(faces_svg([front]))
    return "".join(defs), "\n".join(out)


def grid():
    """SuperBrick's faint floor lattice, lined up with the picture."""
    dd = []
    for i in range(-30, 31):
        x0, y0 = ORIGIN[0] + i * CX, ORIGIN[1] + i * CY
        dd.append(f"M{x0 - 60 * CX:.1f},{y0 + 60 * CY:.1f} L{x0 + 60 * CX:.1f},{y0 - 60 * CY:.1f}")
        x1 = ORIGIN[0] - i * CX
        dd.append(f"M{x1 - 60 * CX:.1f},{y0 - 60 * CY:.1f} L{x1 + 60 * CX:.1f},{y0 + 60 * CY:.1f}")
    return f'<path d="{" ".join(dd)}" stroke="#FFFFFF" stroke-opacity="0.045" stroke-width="3" fill="none"/>'


def tile():
    """(defs, body): the tile with the picture on it."""
    defs, pic = picture()
    body = (f'<g filter="url(#bodyShadow)"><rect x="100" y="100" width="824" height="824" rx="185" ry="185" fill="url(#bg)"/></g>'
            f'<g clip-path="url(#bodyClip)"><rect x="100" y="100" width="824" height="824" fill="url(#glow)"/>'
            f"{grid()}\n{pic}</g>")
    return defs, body


def logo_svg():
    defs, body = tile()
    return ('<!-- SuperJam app icon master: 1024x1024, a sibling of SuperBrick\'s tile: '
            'an amber eighth note floating over its spot on a cyan track of sound bars. Made by tools/icon.py. -->\n'
            f'<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">\n'
            f"<defs>{DEFS}{defs}</defs>\n{body}\n</svg>\n")


# The name sits like SuperBrick's: 155 px Helvetica Bold, baseline 203.8, starting at x 351.
TEXT_X, BASELINE, SIZE = 351.0, 203.8, 155.0


def text_width(text):
    from PIL import ImageFont
    font = ImageFont.truetype("/System/Library/Fonts/Helvetica.ttc", 1000, index=1)
    return font.getlength(text) * SIZE / 1000


def wordmark_svg(colour):
    defs, body = tile()
    width = round(TEXT_X + text_width("SuperJam") + 24)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="300" viewBox="0 0 {width} 300">\n'
            "<title>SuperJam</title>\n"
            f'<svg x="12" y="12" width="276" height="276" viewBox="100 100 824 824" overflow="hidden">'
            f"<defs>{DEFS}{defs}</defs>{body}</svg>\n"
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
