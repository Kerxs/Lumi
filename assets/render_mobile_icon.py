"""HarmonyOS and iOS app icons for Lumi 课光 (same drawing as render_icon.py).

Run after render_icon.py whenever the icon changes:
    python assets/render_mobile_icon.py
"""

from pathlib import Path

from PIL import Image

from render_icon import BACKGROUND, draw_icon

ROOT = Path(__file__).resolve().parent.parent
SIZE = 1024


def main() -> None:
    back = Image.new("RGBA", (SIZE, SIZE), BACKGROUND)
    star = draw_icon(SIZE, small=False, background=False, star_scale=0.9)
    # HarmonyOS: two layers, the system cuts the shape
    for folder in ("AppScope/resources/base/media", "entry/src/main/resources/base/media"):
        media = ROOT / "harmony" / folder
        media.mkdir(parents=True, exist_ok=True)
        back.convert("RGB").save(media / "icon_background.png", optimize=True)
        star.save(media / "icon_foreground.png", optimize=True)
    # iOS: one opaque square, the system rounds it
    icons = ROOT / "ios" / "Lumi" / "Assets.xcassets" / "AppIcon.appiconset"
    icons.mkdir(parents=True, exist_ok=True)
    Image.alpha_composite(back, star).convert("RGB").save(icons / "icon.png", optimize=True)
    brand = ROOT / "ios" / "Lumi" / "Assets.xcassets" / "Brand.imageset"
    brand.mkdir(parents=True, exist_ok=True)
    draw_icon(384).save(brand / "brand.png", optimize=True)


if __name__ == "__main__":
    main()
