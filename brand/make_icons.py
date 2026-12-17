"""Renders the Atlas mark (same geometry as MARK in app/src/ui/widgets.rs) to PNG and ICO.
usage: python make_icons.py   (writes ../app/assets/icon-256.png and icon.ico)"""
import math, os
from PIL import Image, ImageDraw

MARK = [(-0.42, 0.30), (-0.02, -0.18), (0.40, 0.12)]
GAP = (-1.15, -0.45)
BG, INK, ACCENT, OK, WARN = "#0f1b26", "#e8dfc8", "#5fc4bd", "#6fcf97", "#e6b450"

def render(size, ss=4):
    s = size * ss
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    pad = 0.06 * s
    d.rounded_rectangle([pad, pad, s - pad, s - pad], radius=0.2 * s, fill=BG)
    c, r = s / 2, s * 0.34
    sw = max(2, r * 0.13)
    a0, a1 = math.degrees(GAP[1]), math.degrees(GAP[0]) + 360
    d.arc([c - r, c - r, c + r, c + r], a0, a1, fill=INK, width=int(sw))
    pts = [(c + x * r, c + y * r) for x, y in MARK]
    d.line(pts, fill=ACCENT, width=int(sw * 0.8), joint="curve")
    for i, col in enumerate((OK, ACCENT, WARN)):
        rr = r * (0.17 if i == 1 else 0.13)
        x, y = pts[i]
        d.ellipse([x - rr, y - rr, x + rr, y + rr], fill=col)
    return im.resize((size, size), Image.LANCZOS)

out = os.path.join(os.path.dirname(__file__), "..", "app", "assets")
os.makedirs(out, exist_ok=True)
render(256).save(os.path.join(out, "icon-256.png"))
render(256).save(os.path.join(out, "icon.ico"), sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
