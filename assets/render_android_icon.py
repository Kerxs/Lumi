"""Android launcher / brand / notification icons for Lumi 课光 (same drawing as render_icon.py).

Run after render_icon.py whenever the icon changes:
    python assets/render_android_icon.py

- Adaptive icon (Android 8+): background layer is the plain #111111 colour; the foreground layer
  is the white star, kept well inside the 66 dp safe zone so any launcher mask shows all of it.
- Legacy icons (Android 7): rounded square and round versions.
- In-app brand image (splash, top-left brand row): the square desktop icon, 384 px.
- Notification icon: the star silhouette (Android only uses the alpha channel).
"""

from pathlib import Path

from PIL import Image, ImageDraw

from render_icon import BACKGROUND, draw_icon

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

        Image.new("RGBA", (layer, layer), BACKGROUND).save(folder / "ic_launcher_background.png")
        # Star drawn on the 108 dp layer: the 128-unit grid maps to the layer, the star is shrunk
        # to the same share of the 72 dp visible square as on the desktop icon (inside the 66 dp safe zone).
        draw_icon(layer, small=False, background=False, star_scale=0.66).save(folder / "ic_launcher_foreground.png")

        draw_icon(legacy, small=legacy <= 48).save(folder / "ic_launcher.png")
        full = Image.new("RGBA", (legacy, legacy), BACKGROUND)
        star = draw_icon(legacy, small=legacy <= 48, background=False, star_scale=0.9)
        circle(Image.alpha_composite(full, star)).save(folder / "ic_launcher_round.png")

    nodpi = RES / "drawable-nodpi"
    nodpi.mkdir(parents=True, exist_ok=True)
    draw_icon(384).save(nodpi / "brand_icon.png")

    for name, scale in DENSITIES.items():
        size = round(24 * scale)
        # Notification icons are mostly silhouette: use the fuller small-size star, full bleed.
        star = draw_icon(size, small=True, background=False, star_scale=1.45)
        icon = Image.new("RGBA", (size, size), (255, 255, 255, 0))
        icon.putalpha(star.getchannel("A"))
        folder = RES / f"drawable-{name}"
        folder.mkdir(parents=True, exist_ok=True)
        icon.save(folder / "ic_notify.png")
    print("icons written to", RES)


if __name__ == "__main__":
    main()
