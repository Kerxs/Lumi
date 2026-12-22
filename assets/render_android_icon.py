"""Android launcher / brand / notification icons for Lumi 课光 (same drawing as render_icon.py).

Run after render_icon.py whenever the icon changes:
    python assets/render_android_icon.py

- Adaptive icon (Android 8+): the background layer is the dark tile; the foreground layer is the
  ring of light, kept inside the 66 dp safe zone so any launcher mask shows all of it.
- Legacy icons (Android 7): rounded square and round versions.
- In-app brand image (splash, top-left brand row): the square desktop icon, 384 px, and its tile
  without the light (splash).
- Notification icon: the ring's silhouette (Android only uses the alpha channel).
"""

from pathlib import Path

from PIL import Image, ImageDraw

from render_icon import RADIUS, STAR_WIDE, draw_background, draw_glyph, draw_icon, draw_light, draw_square

HERE = Path(__file__).resolve().parent
RES = HERE.parent / "android" / "app" / "src" / "main" / "res"
DENSITIES = {"mdpi": 1, "hdpi": 1.5, "xhdpi": 2, "xxhdpi": 3, "xxxhdpi": 4}


def circle(img: Image.Image) -> Image.Image:
    big = Image.new("L", (img.width * 4, img.height * 4), 0)
    ImageDraw.Draw(big).ellipse((0, 0, big.width - 1, big.height - 1), fill=255)
    out = img.copy()
    out.putalpha(big.resize(img.size, Image.Resampling.LANCZOS))
    return out


def main() -> None:
    for name, scale in DENSITIES.items():
        layer = round(108 * scale)
        legacy = round(48 * scale)
        folder = RES / f"mipmap-{name}"
        folder.mkdir(parents=True, exist_ok=True)

        draw_background(layer).save(folder / "ic_launcher_background.png")
        # The 128-unit grid maps to the 108 dp layer; 0.66 gives the ring the same share of the
        # 72 dp visible square as on the desktop icon.
        assert 0.66 * (RADIUS[0] + STAR_WIDE[0]) / 128 * 108 <= 33, "the star leaves the safe zone"
        draw_light(layer, 0.66).save(folder / "ic_launcher_foreground.png")

        draw_icon(legacy).save(folder / "ic_launcher.png")
        circle(draw_square(legacy, 0.9)).save(folder / "ic_launcher_round.png")

    nodpi = RES / "drawable-nodpi"
    nodpi.mkdir(parents=True, exist_ok=True)
    draw_icon(384).save(nodpi / "brand_icon.png")
    draw_icon(384, lit=False).save(nodpi / "brand_tile.png")

    for name, scale in DENSITIES.items():
        folder = RES / f"drawable-{name}"
        folder.mkdir(parents=True, exist_ok=True)
        draw_glyph(round(24 * scale)).save(folder / "ic_notify.png")
    print("icons written to", RES)


if __name__ == "__main__":
    main()
