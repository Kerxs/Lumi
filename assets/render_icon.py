"""Lumi 课光 icon: a soft ring of light, like the sun behind the moon, with a four-pointed star on it,
on a near-black blue rounded square.

Computed from formulas, no source picture. Run after changing the design:
    python assets/render_icon.py
    python assets/render_android_icon.py
    python assets/render_mobile_icon.py

Writes:
- assets/lumi.png (1024 px) and assets/lumi.ico (256/128/64/48/32/16, embedded in the exes)
- rust/crates/xxt-desktop/ui/assets/icon256.png and icon32.png (window, tray, brand images) and
  icon_tile.png (the tile without the light, for the splash)

Design grid is 128 units: corner radius 28, a 1-unit rim (so the icon still shows on a dark taskbar),
the ring centred with radius 34. The star sits on the ring at the upper right and is bent with it:
two tips follow the ring's curve, the other two point at the centre and away from it. Below 96 px
the ring and the star are drawn fuller so they stay readable. The splash draws the same ring and
star (splash.slint / Splash.kt); `python assets/render_icon.py outline` prints the star's outline.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ASSETS = Path(__file__).resolve().parent
ROOT = ASSETS.parent
PNG_ICON = ASSETS / "lumi.png"
ICO_ICON = ASSETS / "lumi.ico"
UI_ASSETS = ROOT / "rust" / "crates" / "xxt-desktop" / "ui" / "assets"

CORNER = 28.0
TILE = [(26, 28, 54), (12, 13, 28), (5, 6, 14)]             # from the lit corner to the far one
RIM = [(50, 52, 72), (92, 88, 98)]                          # lower left to upper right
GLOW = [(92, 124, 255), (134, 132, 255), (255, 176, 96)]    # far side of the ring to the star
RING = [(140, 156, 255), (222, 212, 255), (255, 250, 242)]
HOT = (255, 240, 220)
# (big, medium, small): ring radius, blur width, dimmest brightness, star half-length along the
# ring and across it, exponent (smaller = slimmer star), star blur
RADIUS = (34.0, 35.0, 36.0)
WIDTH = (3.0, 4.2, 5.6)
DIM = (0.50, 0.62, 0.72)
STAR_LONG = (27.0, 27.0, 24.0)
STAR_WIDE = (19.0, 19.0, 18.0)
STAR_POWER = (0.47, 0.53, 0.70)
STAR_BLUR = (0.7, 1.0, 1.5)


def level(size: int) -> int:
    return 0 if size >= 96 else 1 if size >= 40 else 2


def _ramp(t, colours):
    t = np.clip(t, 0, 1)[..., None] * (len(colours) - 1)
    return sum(np.array(c, float) * np.clip(1 - np.abs(t - i), 0, 1) for i, c in enumerate(colours))


def _factor(size: int) -> int:
    return 2 if size > 400 else 6


def _grid(n: int):
    y, x = (np.mgrid[0:n, 0:n] + 0.5) * 128.0 / n - 64.0
    return x, y


def _down(planes: np.ndarray, size: int) -> np.ndarray:
    return np.stack([np.asarray(Image.fromarray(planes[..., i].astype("float32")).resize((size, size), Image.Resampling.BOX))
                     for i in range(planes.shape[-1])], -1)


def _tile(n: int) -> np.ndarray:
    x, y = _grid(n)
    return _ramp(np.hypot(x - 20, y + 20) / 120, TILE)


def _light(n: int, lv: int, scale: float = 1.0, drawn: float = 1.0, star: float = 1.0) -> np.ndarray:
    """The light per colour channel, 0..1 (laid over the tile like light: `screen`).
    `drawn`: how much of the ring, clockwise from the star's place; `star`: the star's size (videos)."""
    x, y = _grid(n)
    x, y = x / scale, y / scale
    r0 = RADIUS[lv]
    r = np.hypot(x, y)
    a = np.arctan2(y, x) + np.pi / 4
    a = (a + np.pi) % (2 * np.pi) - np.pi                   # 0 at the star
    near = 0.5 + 0.5 * np.cos(a)
    off = np.abs(r - r0)
    dark = np.ones((n, n, 3))
    part = halo = np.ones((n, n))
    if drawn < 1:
        behind = a % (2 * np.pi) * r0                       # along the ring from the star's place
        length = drawn * 2 * np.pi * r0
        gap = np.minimum(np.abs(behind - length), 2 * np.pi * r0 - behind)
        on = behind <= length
        part = np.clip(0.5 + np.where(on, np.minimum(behind, length - behind), -gap) / 3, 0, 1) * (drawn > 0)
        # the glow fades out over the ends (no hard wedge) and closes with the ring
        halo = np.where(on, 1.0, np.exp(-(gap / 13) ** 2)) * min(1.0, drawn * 8)
    shine = 0.35 + 0.65 * min(1.0, star)

    def add(colour, k):
        nonlocal dark
        dark *= 1 - np.asarray(colour, float) / 255 * np.clip(k, 0, 1)[..., None]

    glow = _ramp(near ** 1.15, GLOW)
    add(glow, (0.05 + 0.55 * near ** 1.6) * np.exp(-off / 17) * np.where(r > r0, 1, 0.5) * halo * shine)
    add(glow, (0.16 + 0.62 * near ** 1.4) * np.exp(-off / 6) * np.where(r > r0, 1, 0.8) * halo * shine)
    width = WIDTH[lv] * (0.85 + 0.3 * near)
    add(_ramp(near, RING), np.exp(-(off / width) ** 2) * (DIM[lv] + (1 - DIM[lv]) * near) * part)
    if star <= 0:
        return 1 - dark
    p = r0 * np.sqrt(0.5)
    add(HOT, 0.45 * min(1.0, star) * np.exp(-np.hypot(x - p, y + p) / (9, 11, 13)[lv]))
    # the star in the ring's own coordinates: along the arc and across it
    q = STAR_POWER[lv]
    shape = (np.abs(r0 * a) / (STAR_LONG[lv] * star)) ** q + (off / (STAR_WIDE[lv] * star)) ** q < 1
    solid = Image.fromarray(np.uint8(shape) * 255)

    def soft(sigma):
        return np.asarray(solid.filter(ImageFilter.GaussianBlur(sigma * scale * n / 128)), float) / 255

    add(HOT, soft(3.2) * 0.8)
    add((255, 255, 255), soft(STAR_BLUR[lv]) * 1.25)
    return 1 - dark


def star_outline(per_side: int = 8) -> list[tuple[float, float]]:
    """The star's outline on the grid, clockwise from the tip that points away from the centre."""
    pts = []
    for sx, st in ((1, 1), (1, -1), (-1, -1), (-1, 1)):
        for i in range(per_side):
            u = i / per_side
            u = u if sx == st else 1 - u                    # outward, along, inward, along
            u = np.sin(u * np.pi / 2) ** 2
            s = sx * STAR_LONG[0] * u ** (1 / STAR_POWER[0])
            t = st * STAR_WIDE[0] * (1 - u) ** (1 / STAR_POWER[0])
            a = s / RADIUS[0] - np.pi / 4
            pts.append((64 + (RADIUS[0] + t) * np.cos(a), 64 + (RADIUS[0] + t) * np.sin(a)))
    return pts


def draw_background(size: int) -> Image.Image:
    """The dark tile as a full square (for systems that cut the shape themselves)."""
    n = size * _factor(size)
    return Image.fromarray(np.uint8(np.clip(_down(_tile(n), size) + 0.5, 0, 255))).convert("RGBA")


def draw_light(size: int, scale: float = 1.0, lv: int | None = None) -> Image.Image:
    """Only the light, transparent elsewhere. `scale` shrinks it (adaptive-icon safe zone)."""
    n = size * _factor(size)
    light = _light(n, level(size) if lv is None else lv, scale)
    planes = _down(np.concatenate([light, light.max(-1, keepdims=True)], -1), size)
    a = planes[..., 3:]
    rgb = np.divide(planes[..., :3], a, out=np.zeros_like(planes[..., :3]), where=a > 1 / 255)
    return Image.fromarray(np.uint8(np.clip(np.concatenate([rgb, np.where(a > 1 / 255, a, 0)], -1) * 255 + 0.5, 0, 255)))


def draw_square(size: int, scale: float = 1.0) -> Image.Image:
    """The icon without the rounded shape and rim (iOS rounds it)."""
    n = size * _factor(size)
    light = _light(n, level(size), scale)
    return Image.fromarray(np.uint8(np.clip(_down(_tile(n) * (1 - light) + 255 * light, size) + 0.5, 0, 255))).convert("RGBA")


def draw_icon(size: int, lit: bool = True, drawn: float = 1.0, star: float = 1.0, fast: bool = False) -> Image.Image:
    """The whole icon at `size` px: rounded tile, rim, ring, star (`lit=False`: the bare tile;
    `drawn` and `star`: a moment of the animation, see `_light`)."""
    n = size * (2 if fast else _factor(size))
    light = _light(n, level(size), 1.0, drawn, star) if lit else 0.0
    img = _tile(n) * (1 - light) + 255 * light
    x, y = _grid(n)
    box, r = (0, 0, n - 1, n - 1), CORNER * n / 128
    line = n / 128 if level(size) == 0 else 0.9 * n / size  # about a pixel when small
    rim = Image.new("L", (n, n), 0)
    ImageDraw.Draw(rim).rounded_rectangle(box, r, outline=255, width=max(1, round(line)))
    rim = np.asarray(rim, float)[..., None] / 255
    img = img * (1 - rim) + _ramp((x - y + 128) / 256, RIM) * rim
    mask = Image.new("L", (n, n), 0)
    ImageDraw.Draw(mask).rounded_rectangle(box, r, fill=255)
    out = Image.fromarray(np.uint8(np.clip(_down(img, size) + 0.5, 0, 255))).convert("RGBA")
    out.putalpha(mask.resize((size, size), Image.Resampling.BOX))
    return out


def draw_glyph(size: int, colour=(255, 255, 255, 255)) -> Image.Image:
    """The ring and its star as one solid shape, bolder, filling the canvas (notification, captions)."""
    big = size * 8
    y, x = (np.mgrid[0:big, 0:big] + 0.5) * 104.0 / big - 52.0
    x, y = x + 2.0, y - 2.0                                 # the star's outer tip needs the room
    a = np.arctan2(y, x) + np.pi / 4
    off = np.abs(np.hypot(x, y) - RADIUS[0])
    star = (np.abs(RADIUS[0] * a) / STAR_LONG[0]) ** 0.7 + (off / (STAR_WIDE[0] + 4)) ** 0.7 < 1
    icon = Image.new("RGBA", (size, size), tuple(colour[:3]) + (0,))
    icon.putalpha(Image.fromarray(np.uint8(((off < 4.5) | star) * 255)).resize((size, size), Image.Resampling.BOX))
    return icon


def main() -> None:
    if sys.argv[1:] == ["outline"]:
        print(" ".join(f"{x:.2f},{y:.2f}" for x, y in star_outline()))
        return
    draw_icon(1024).save(PNG_ICON, format="PNG", optimize=True)
    frames = [draw_icon(s) for s in (256, 128, 64, 48, 32, 16)]
    frames[0].save(ICO_ICON, format="ICO", sizes=[f.size for f in frames], append_images=frames[1:])
    UI_ASSETS.mkdir(parents=True, exist_ok=True)
    frames[0].save(UI_ASSETS / "icon256.png", format="PNG", optimize=True)
    draw_icon(256, lit=False).save(UI_ASSETS / "icon_tile.png", format="PNG", optimize=True)
    frames[4].save(UI_ASSETS / "icon32.png", format="PNG", optimize=True)
    print(f"Generated {PNG_ICON.name}, {ICO_ICON.name}, icon256.png, icon_tile.png and icon32.png")


if __name__ == "__main__":
    main()
