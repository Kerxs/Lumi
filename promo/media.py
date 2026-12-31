"""Pictures for the README (docs/media, PNG) and the website (site/media, WebP) from promo/shots.

Run after record.py shots (desktop), phone_record.py shots (phone) and edit.py demo web (poster).
"""
from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SHOTS = HERE / "shots"
DOCS = ROOT / "docs" / "media"
SITE = ROOT / "site" / "media"
NAV_BAR = 2274          # phone screenshots: everything below is the system navigation bar


def shot(name: str) -> Image.Image:
    return Image.open(SHOTS / name).convert("RGB")


def phone(name: str) -> Image.Image:
    im = shot(f"phone/{name}.png")
    return im.crop((0, 0, im.width, NAV_BAR))


def fit(im: Image.Image, width: int) -> Image.Image:
    return im.resize((width, round(im.height * width / im.width)), Image.LANCZOS) if im.width > width else im


def save_png(im: Image.Image, name: str, width: int) -> None:
    out = fit(im, width)
    out.save(DOCS / name, optimize=True)
    print("docs", name, out.size, f"{(DOCS / name).stat().st_size // 1024} KB")


def save_webp(im: Image.Image, name: str, width: int, quality: int = 86) -> None:
    out = fit(im, width)
    out.save(SITE / name, "WEBP", quality=quality, method=6)
    print("site", name, out.size, f"{(SITE / name).stat().st_size // 1024} KB")


def play_badge(im: Image.Image) -> Image.Image:
    """The video poster with a round play button, for the README link to the video."""
    im = im.copy().convert("RGBA")
    w, h = im.size
    r = h * 0.09
    layer = Image.new("RGBA", im.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    cx, cy = w / 2, h * 0.62
    d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(0, 0, 0, 150))
    d.polygon([(cx - r * 0.32, cy - r * 0.5), (cx - r * 0.32, cy + r * 0.5), (cx + r * 0.55, cy)],
              fill=(255, 255, 255, 240))
    return Image.alpha_composite(im, layer).convert("RGB")


def main() -> None:
    DOCS.mkdir(parents=True, exist_ok=True)
    SITE.mkdir(parents=True, exist_ok=True)
    run_light, run_dark = shot("desktop/light-run-work.png"), shot("desktop/dark-run-work.png")
    models, screen = shot("desktop/dark-settings-models.png"), shot("desktop/dark-screen.png")
    poster = Image.open(HERE / "out" / "poster.png").convert("RGB")

    # README
    save_png(play_badge(poster), "video-poster.png", 1280)
    save_png(run_dark, "run-dark.png", 1600)
    save_png(run_light, "run-light.png", 1600)
    save_png(models, "models.png", 1600)
    save_png(screen, "screen.png", 1600)
    for name in ("tasks", "quiz", "models", "look"):
        save_png(phone(f"dark-{name}"), f"phone-{name}.png", 540)

    # website (one look: dark)
    save_webp(run_dark, "run.webp", 1800)
    save_webp(run_dark.crop((980, 84, 2140, 1340)), "panel.webp", 1000)      # the right column (video / quiz)
    save_webp(models, "models.webp", 1600)
    save_webp(screen, "screen.webp", 1600)
    for name in ("tasks", "quiz", "look"):
        save_webp(phone(f"dark-{name}"), f"phone-{name}.webp", 600)
    save_webp(phone("light-tasks"), "phone-light.webp", 600)
    # the ring behind the first words: the line alone, and with its star
    from edit import corona
    for name, star in (("ring", 0), ("ring-star", 1000)):
        corona(790, star=star).resize((1200, 1200), Image.LANCZOS).save(SITE / f"{name}.webp", "WEBP", quality=80, method=6)
    icon = Image.open(ROOT / "assets" / "lumi.png").convert("RGBA")
    icon.resize((256, 256), Image.LANCZOS).save(SITE / "icon.png", optimize=True)
    icon.resize((64, 64), Image.LANCZOS).save(SITE / "favicon.png", optimize=True)


if __name__ == "__main__":
    main()
