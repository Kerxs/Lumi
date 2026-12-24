"""HarmonyOS and iOS app icons for Lumi 课光 (same drawing as render_icon.py).

Run after render_icon.py whenever the icon changes:
    python assets/render_mobile_icon.py
"""

from pathlib import Path

from PIL import Image

from render_icon import draw_background, draw_icon, draw_light, draw_square

ROOT = Path(__file__).resolve().parent.parent
SIZE = 1024


def main() -> None:
    back = draw_background(SIZE)
    # HarmonyOS: two layers, the system cuts the shape
    for folder in ("AppScope/resources/base/media", "entry/src/main/resources/base/media"):
        media = ROOT / "harmony" / folder
        media.mkdir(parents=True, exist_ok=True)
        back.convert("RGB").save(media / "icon_background.png", optimize=True)
        draw_light(SIZE, 0.9).save(media / "icon_foreground.png", optimize=True)
    # the icon inside the app, and its tile without the light (splash)
    media = ROOT / "harmony/entry/src/main/resources/base/media"
    draw_icon(384).save(media / "brand_icon.png", optimize=True)
    # the system's start window wants a picture: nothing, the app's own splash draws the icon
    Image.new("RGBA", (64, 64)).save(media / "start_icon.png", optimize=True)
    draw_icon(384, lit=False).save(media / "brand_tile.png", optimize=True)
    # iOS: one opaque square, the system rounds it
    icons = ROOT / "ios" / "Lumi" / "Assets.xcassets" / "AppIcon.appiconset"
    icons.mkdir(parents=True, exist_ok=True)
    draw_square(SIZE, 0.9).convert("RGB").save(icons / "icon.png", optimize=True)
    for name, picture in (("Brand", draw_icon(384)), ("BrandTile", draw_icon(384, lit=False))):
        folder = ROOT / "ios" / "Lumi" / "Assets.xcassets" / f"{name}.imageset"
        folder.mkdir(parents=True, exist_ok=True)
        picture.save(folder / "brand.png", optimize=True)


if __name__ == "__main__":
    main()
