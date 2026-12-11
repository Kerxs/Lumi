"""Lumi 课光 icon: a white four-pointed star with curved sides on a near-black rounded square.

Drawn from vector paths (8x supersampled), no source picture. Run after changing the design:
    python assets/render_icon.py
    python assets/render_android_icon.py

Writes:
- assets/lumi.png (1024 px) and assets/lumi.ico (256/128/64/48/32/16, embedded in the exes)
- rust/crates/xxt-desktop/ui/assets/icon256.png and icon32.png (window, tray, brand images)

Design grid is 128 units: background #111111 with corner radius 28 and a 1-unit #2A2A2A inner
rim (so the icon still shows on a dark taskbar); star tips at 26 and 102. At 32 px and below the
star is drawn bigger (tips at 22 and 106) and fuller so it stays readable.
"""

from pathlib import Path

from PIL import Image, ImageDraw

ASSETS = Path(__file__).resolve().parent
ROOT = ASSETS.parent
PNG_ICON = ASSETS / "lumi.png"
ICO_ICON = ASSETS / "lumi.ico"
UI_ASSETS = ROOT / "rust" / "crates" / "xxt-desktop" / "ui" / "assets"

BACKGROUND = (17, 17, 17, 255)
RIM = (42, 42, 42, 255)
STAR = (255, 255, 255, 255)
SUPERSAMPLE = 8


def _cubic(p0, p1, p2, p3, steps=48):
    pts = []
    for i in range(steps + 1):
        t = i / steps
        u = 1 - t
        pts.append((
            u ** 3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t ** 3 * p3[0],
            u ** 3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t ** 3 * p3[1],
        ))
    return pts


def star_points(reach: float, waist: float) -> list[tuple[float, float]]:
    """Star centred at (64, 64) in grid units. `reach` = distance from centre to a tip,
    `waist` = how far the curve's control points sit from the centre line (bigger = fuller)."""
    c = 64.0
    top, right, bottom, left = (c, c - reach), (c + reach, c), (c, c + reach), (c - reach, c)
    near = reach * 0.31   # control point distance from the tip along the axis toward the centre
    pts: list[tuple[float, float]] = []
    # Each side bends toward the centre: control points near the axis lines.
    pts += _cubic(top, (c + waist * 0.25, c - reach + near), (c + waist, c - waist * 0.25), right)
    pts += _cubic(right, (c + waist, c + waist * 0.25), (c + waist * 0.25, c + reach - near), bottom)[1:]
    pts += _cubic(bottom, (c - waist * 0.25, c + reach - near), (c - waist, c + waist * 0.25), left)[1:]
    pts += _cubic(left, (c - waist, c - waist * 0.25), (c - waist * 0.25, c - reach + near), top)[1:]
    return pts


def draw_icon(size: int, small: bool | None = None, background: bool = True,
              star_scale: float = 1.0) -> Image.Image:
    """The icon at `size` px. `background=False` draws only the star (transparent elsewhere);
    `star_scale` shrinks the star inside the canvas (adaptive-icon foreground safe zone)."""
    if small is None:
        small = size <= 32
    big = size * SUPERSAMPLE
    k = big / 128.0
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    if background:
        draw.rounded_rectangle((0, 0, big - 1, big - 1), radius=round(28 * k), fill=RIM)
        inset = 1 * k if not small else 0.75 * k
        draw.rounded_rectangle((inset, inset, big - 1 - inset, big - 1 - inset),
                               radius=round(28 * k - inset), fill=BACKGROUND)
    reach, waist = (42.0, 14.0) if small else (38.0, 10.0)
    reach *= star_scale
    waist *= star_scale
    draw.polygon([(x * k, y * k) for x, y in star_points(reach, waist)], fill=STAR)
    return img.resize((size, size), Image.Resampling.LANCZOS)


def main() -> None:
    draw_icon(1024).save(PNG_ICON, format="PNG", optimize=True)
    frames = [draw_icon(s) for s in (256, 128, 64, 48, 32, 16)]
    frames[0].save(ICO_ICON, format="ICO", sizes=[f.size for f in frames], append_images=frames[1:])
    UI_ASSETS.mkdir(parents=True, exist_ok=True)
    draw_icon(256).save(UI_ASSETS / "icon256.png", format="PNG", optimize=True)
    draw_icon(32).save(UI_ASSETS / "icon32.png", format="PNG", optimize=True)
    print(f"Generated {PNG_ICON.name}, {ICO_ICON.name}, icon256.png and icon32.png")


if __name__ == "__main__":
    main()
