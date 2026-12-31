"""Edits the promo videos from the screen recordings (record.py) and the phone screenshots.

  python edit.py demo            [draft|final|sheet|web]   16:9, ~65 s: the ring closes, the running panel, then what is new, one short line at a time
  python edit.py tutorial        [draft|final|sheet|web]   16:9, ~95 s: installer, the five guide steps, 识别课程, 开始运行, settings
  python edit.py phone-tutorial  [draft|final|sheet|web]   9:16, ~85 s: the phone guide, 识别课程, 开始运行, the notification
  python edit.py vertical        [draft|final|sheet|web]   9:16, ~24 s: the ring and the phone running, cut on the beat
  python edit.py platforms       [draft|final|sheet|web]   16:9, ~32 s: the same run on every system, then all of them together

Recordings: shots/rec/<name>.mp4 + .json from record.py (desktop: demo, features, tutorial, setup) and
phone_record.py (phone-demo, phone-tutorial), all in the dark look; cuts and captions follow the marks the scripts wrote.
platforms also needs linux and macos (ci_footage.py), ios (build_ios.sh --promo), harmony-phone and
harmony-pc; footage.py brings those into shots/rec. A sheet can be made without some of them, a video not.
web: a small copy and a poster in site/media (after final).

Picture (“日冕”, chosen by the user on 2026-12-31): night, and behind the window or the phone the icon's ring of light
(`corona`: the colours of assets/render_icon.py, a thinner line). The only colour is that light and what the app itself
shows. Openings and end cards draw the ring once round, then the star lights up on it and the name comes up inside.
The two intros: one short white line at a time under the window, no version numbers, no comparisons with older
versions. The tutorials: a card with the step and one line of help at the bottom left, a title card with the star
between stages.
Sound: Mixkit free-licence music (promo/assets, not in the repository); the sound effects are synthesized here (`synth`),
placed on what happens on screen (clicks, key presses, the quiz being submitted, …).

Output: out/<name>-1080p.mp4 (final), out/<name>-draft.mp4 (half size), out/<name>-sheet.png.
"""
from __future__ import annotations

import json
import math
import os
import subprocess
import sys
from functools import lru_cache
from multiprocessing import Pool
from pathlib import Path
from typing import Callable, NamedTuple

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE / "out"
REC = HERE / "shots" / "rec"
ASSETS = HERE / "assets"
FONT = r"C:\Windows\Fonts\NotoSansSC-VF.ttf"
MONO = r"C:\Windows\Fonts\CascadiaMono.ttf"
FPS = 30
SR = 48000
POSTER = False              # drawing a poster: no card where the website's player puts its controls


def ffmpeg() -> str:
    tools = HERE / ".tools" / "ffmpeg-env" / "Lib" / "site-packages" / "imageio_ffmpeg" / "binaries"
    return str(next(tools.glob("ffmpeg-*.exe")))


# ---------- easing / keyframes ----------
def clamp(x, a=0.0, b=1.0):
    return a if x < a else b if x > b else x


def smooth(u):                      # ease-in-out (cubic)
    u = clamp(u)
    return 4 * u ** 3 if u < 0.5 else 1 - (-2 * u + 2) ** 3 / 2


def out_cubic(u):
    u = clamp(u)
    return 1 - (1 - u) ** 3


def out_expo(u):
    u = clamp(u)
    return 1.0 if u >= 1 else 1 - 2 ** (-10 * u)


def keyed(keys, t):
    """keys: [(t, value tuple)], eased between neighbours, held outside."""
    if t <= keys[0][0]:
        return keys[0][1]
    for (t0, a), (t1, b) in zip(keys, keys[1:]):
        if t <= t1:
            e = smooth((t - t0) / (t1 - t0)) if t1 > t0 else 1
            return tuple(x + (y - x) * e for x, y in zip(a, b))
    return keys[-1][1]


def lerp_color(a, b, u):
    return tuple(int(round(x + (y - x) * u)) for x, y in zip(a, b))


# ---------- type ----------
@lru_cache(maxsize=64)
def font(size: int, weight: int = 400, mono: bool = False):
    if mono:
        return ImageFont.truetype(MONO, size)
    f = ImageFont.truetype(FONT, size)
    try:
        f.set_variation_by_axes([weight])
    except Exception:  # noqa: BLE001
        pass
    return f


def text_layer(text, size, weight, color, mono=False):
    f = font(size, weight, mono)
    box = f.getbbox(text)
    im = Image.new("RGBA", (box[2] - box[0] + 8, size * 2), (0, 0, 0, 0))
    ImageDraw.Draw(im).text((4 - box[0], int(size * 0.35)), text, font=f, fill=color)
    return im


def put(canvas, im, x, y, alpha=1.0):
    if alpha <= 0:
        return
    if alpha < 1:
        im = im.copy()
        im.putalpha(im.getchannel("A").point(lambda v: int(v * alpha)))
    canvas.alpha_composite(im, (int(round(x)), int(round(y))))


# ---------- recordings ----------
class Reader:
    """Sequential frames from a recording; reopens with a seek when asked to go back or far ahead."""

    def __init__(self, path: Path, w: int, h: int) -> None:
        self.path, self.w, self.h = path, w, h
        self.proc = None
        self.pos = -1
        self.frame = None

    def _open(self, index: int) -> None:
        if self.proc:
            self.proc.kill()
        self.proc = subprocess.Popen([ffmpeg(), "-v", "error", "-ss", f"{max(0.0, index - 0.5) / FPS:.4f}", "-i", str(self.path),
                                      "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], stdout=subprocess.PIPE)
        self.pos = index - 1
        self.frame = None

    def get(self, index: int) -> np.ndarray:
        if self.proc is None or index < self.pos or index > self.pos + 90:
            self._open(index)
        n = self.w * self.h * 3
        while self.pos < index or self.frame is None:
            buf = self.proc.stdout.read(n)
            if len(buf) < n:
                break                     # past the end: keep the last frame
            self.frame = np.frombuffer(buf, np.uint8).reshape(self.h, self.w, 3)
            self.pos += 1
        return self.frame


@lru_cache(maxsize=4)
def recording(name: str) -> dict:
    return json.loads((REC / f"{name}.json").read_text(encoding="utf-8"))


def cursor_sprite(height: int) -> Image.Image:
    """A plain arrow (white, dark outline), drawn large and scaled down."""
    pts = [(0, 0), (0, 17.5), (4.2, 13.6), (7.0, 20.0), (9.6, 18.9), (6.9, 12.7), (12.5, 12.5)]
    s = 16
    im = Image.new("RGBA", (16 * s, 23 * s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    p = [(1.5 * s + x * s, 1.2 * s + y * s) for x, y in pts]
    d.polygon(p, fill=(20, 20, 22, 255))
    inner = [(1.5 * s + x * s, 1.2 * s + y * s) for x, y in
             [(1.2, 2.9), (1.2, 14.7), (4.6, 11.6), (7.5, 18.3), (8.2, 18.0), (5.3, 11.4), (9.7, 11.4)]]
    d.polygon(inner, fill=(255, 255, 255, 255))
    shadow = im.getchannel("A").filter(ImageFilter.GaussianBlur(s * 0.9))
    sh = Image.new("RGBA", im.size, (0, 0, 0, 0))
    sh.putalpha(shadow.point(lambda v: v * 0.35))
    base = Image.new("RGBA", im.size, (0, 0, 0, 0))
    base.alpha_composite(sh, (0, int(s * 0.6)))
    base.alpha_composite(im)
    w = max(4, int(base.width * height / base.height))
    return base.resize((w, height), Image.LANCZOS)


@lru_cache(maxsize=64)
def cursor_at(height: int) -> Image.Image:
    return cursor_sprite(height)


# ---------- the night and the ring of light ----------
NIGHT = (7, 7, 12)
sys.path.insert(0, str(HERE.parent / "assets"))
from render_icon import GLOW, HOT, RING, _ramp, draw_glyph  # noqa: E402


@lru_cache(maxsize=4)
def night_sky(w: int, h: int) -> Image.Image:
    y, x = np.mgrid[0:h, 0:w]
    r = np.hypot((x / w - 0.5) / 0.62, (y / h - 0.42) / 0.72)
    k = np.clip(1 - r, 0, 1)[..., None] ** 1.3
    img = np.array(NIGHT, float) + (np.array((22, 21, 46), float) - NIGHT) * k
    img += np.random.default_rng(1).random(img.shape) - 0.5             # no bands in the dark
    return Image.fromarray(np.uint8(np.clip(img + 0.5, 0, 255))).convert("RGBA")


@lru_cache(maxsize=160)
def corona(d: int, drawn: int = 1000, star: int = 1000) -> Image.Image:
    """The ring of light, `d` px across, on a clear picture 1.9 times as wide; `drawn` and `star` in
    thousandths: how much of the ring, clockwise from the star's place, and the star's size."""
    drawn, star = drawn / 1000, star / 1000
    n = max(8, int(d * 0.95))                                           # half size: it is soft
    y, x = (np.mgrid[0:n, 0:n] + 0.5) * (1.9 * 68 / n) - 1.9 * 34        # the icon's grid: radius 34
    r0, r = 34.0, np.hypot(x, y)
    a = (np.arctan2(y, x) + np.pi / 4 + np.pi) % (2 * np.pi) - np.pi     # 0 at the star
    near, off = 0.5 + 0.5 * np.cos(a), np.abs(r - r0)
    part = halo = np.ones((n, n))
    if drawn < 1:
        behind, length = a % (2 * np.pi) * r0, drawn * 2 * np.pi * r0
        gap = np.minimum(np.abs(behind - length), 2 * np.pi * r0 - behind)
        on = behind <= length
        part = np.clip(0.5 + np.where(on, np.minimum(behind, length - behind), -gap) / 2, 0, 1) * (drawn > 0)
        halo = np.where(on, 1.0, np.exp(-(gap / 13) ** 2)) * min(1.0, drawn * 8)
    dark = np.ones((n, n, 3))
    shine = 0.55 + 0.45 * min(1.0, star)

    def add(colour, k):
        nonlocal dark
        dark *= 1 - np.asarray(colour, float) / 255 * np.clip(k, 0, 1)[..., None]

    edge = np.clip((1.9 * 34 - np.maximum(np.abs(x), np.abs(y))) / 14, 0, 1)          # nothing left at the picture's edge
    glow = _ramp(near ** 1.15, GLOW)
    add(glow, (0.10 + 0.22 * near ** 1.6) * np.exp(-off / 10) * np.where(r > r0, 1, 0.55) * halo * shine * edge)
    add(glow, (0.25 + 0.35 * near ** 1.4) * np.exp(-off / 2.6) * halo * shine)
    add(_ramp(near, RING), np.exp(-(off / 0.62) ** 2) * (0.62 + 0.38 * near) * part)
    if star > 0:
        q = r0 * np.sqrt(0.5)
        add(HOT, 0.5 * min(1.0, star) * np.exp(-np.hypot(x - q, y + q) / 5))
        shape = (np.abs(r0 * a) / (13 * star)) ** 0.5 + (off / (9 * star)) ** 0.5 < 1
        solid = Image.fromarray(np.uint8(shape) * 255)
        for sigma, k, colour in ((1.6, 0.8, HOT), (0.25, 1.3, (255, 255, 255))):
            add(colour, np.asarray(solid.filter(ImageFilter.GaussianBlur(sigma * n / (1.9 * 68))), float) / 255 * k)
    light = 1 - dark
    al = light.max(-1, keepdims=True)
    rgb = np.divide(light, al, out=np.zeros_like(light), where=al > 1 / 255)
    im = Image.fromarray(np.uint8(np.clip(np.concatenate([rgb, np.where(al > 1 / 255, al, 0)], -1) * 255 + 0.5, 0, 255)))
    return im.resize((int(d * 1.9), int(d * 1.9)), Image.BICUBIC)


def light_ring(img, cx, cy, d, alpha=1.0, drawn=1.0, star=1.0) -> None:
    """The ring round (cx, cy) on `img`, cut at its edges."""
    if alpha <= 0:
        return
    im = corona(int(d), round(drawn * 1000), round(max(0.0, star) * 1000))
    x, y = int(round(cx - im.width / 2)), int(round(cy - im.height / 2))
    box = (max(0, -x), max(0, -y), min(im.width, img.width - x), min(im.height, img.height - y))
    if box[2] > box[0] and box[3] > box[1]:
        put(img, im.crop(box), x + box[0], y + box[1], alpha)


def night(w: int, h: int, cx=0.5, cy=0.5, d=1.1, alpha=1.0) -> Image.Image:
    """The background: the sky with the ring round (cx, cy) of the picture, `d` of its height across."""
    img = night_sky(w, h).copy()
    light_ring(img, w * cx, h * cy, h * d, alpha)
    return img


# ---------- the stage: a recorded window on the night ----------


def rim(canvas, x, y, w, h, radius) -> None:
    """A thin light edge round a window: dark on dark it would have none."""
    lay = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    ImageDraw.Draw(lay).rounded_rectangle((x - 1, y - 1, x + w, y + h), radius=radius, outline=(190, 188, 235, 84),
                                          width=max(1, round(canvas.width / 960)))
    canvas.alpha_composite(lay)


def shadow_for(w: int, h: int, radius: int) -> Image.Image:
    pad = 80
    m = Image.new("L", (w // 4 + pad, h // 4 + pad), 0)
    ImageDraw.Draw(m).rounded_rectangle((pad // 2, pad // 2 + 6, pad // 2 + w // 4, pad // 2 + h // 4 + 6),
                                        radius=max(2, radius // 4), fill=255)
    return m.filter(ImageFilter.GaussianBlur(14))


def no_version(frame: np.ndarray) -> np.ndarray:
    """The installer's sidebar says “版本 x · 安装程序” under the name: keep “安装程序” (its own pixels,
    moved to the start of the line). The welcome page (which names the version too) is cut."""
    line = frame[203:228, 36:285]
    ink_at = np.where((np.abs(line.astype(int) - line[0, 0].astype(int)).sum(2) > 60).any(0))[0]
    gaps = np.where(np.diff(ink_at) > 5)[0]
    if not len(gaps):
        return frame
    x0, x1 = 36 + ink_at[gaps[-1] + 1] - 1, 36 + ink_at[-1] + 2      # after the last wide gap: behind the “·”
    out = frame.copy()
    word = frame[203:228, x0:x1].copy()
    out[203:228, 36:285] = frame[203, 36]
    out[203:228, 37:37 + x1 - x0] = word
    return out


class Stage:
    def __init__(self, rec: str, ow: int, oh: int) -> None:
        self.rec = rec
        self.meta = recording(rec)
        self.sw, self.sh = self.meta["size"]
        self.reader = Reader(REC / f"{rec}.mp4", self.sw, self.sh)
        self.ow, self.oh = ow, oh
        self.shadow = shadow_for(self.sw, self.sh, 30)
        self.clicks = [e for e in self.meta["events"] if e["kind"] == "click"]

    def darkness(self, frame: np.ndarray) -> float:
        px = frame[self.sh // 2, 12].astype(float)          # left edge of the window (sidebar background)
        lum = (0.3 * px[0] + 0.59 * px[1] + 0.11 * px[2]) / 255
        return clamp((0.85 - lum) / 0.7)

    def render(self, src_t: float, cam, show_cursor: float = 1.0) -> tuple[Image.Image, float]:
        cx, cy, vw = cam
        idx = max(0, min(int(round(src_t * FPS)), len(self.meta["frames"]) - 1))
        frame = self.reader.get(idx)
        if self.rec == "setup":
            frame = no_version(frame)
        dark = self.darkness(frame)
        k = self.ow / vw
        wx, wy = self.ow / 2 - cx * k, self.oh / 2 - cy * k
        ww, wh = self.sw * k, self.sh * k
        # the ring goes along with the window, slower: it lies behind it
        canvas = night_sky(self.ow, self.oh).copy()
        covers = wx <= 0 and wy <= 0 and wx + ww >= self.ow and wy + wh >= self.oh
        if not covers:
            light_ring(canvas, self.ow / 2 + (wx + ww / 2 - self.ow / 2) * 0.4, self.oh / 2 + (wy + wh / 2 - self.oh / 2) * 0.4,
                 int(self.oh * (0.92 + 0.35 * k * self.sw / self.ow) / 4) * 4)
            sh = self.shadow.resize((int(self.shadow.width * 4 * k), int(self.shadow.height * 4 * k)), Image.BILINEAR)
            a = 0.7
            layer = Image.new("RGBA", sh.size, (0, 0, 0, 0))
            layer.putalpha(sh.point(lambda v: int(v * a)))
            canvas.alpha_composite(layer, (int(wx - 160 * k), int(wy - 160 * k)))
        # visible part of the window
        x0, y0 = max(0, wx), max(0, wy)
        x1, y1 = min(self.ow, wx + ww), min(self.oh, wy + wh)
        if x1 > x0 and y1 > y0:
            sx0, sy0 = (x0 - wx) / k, (y0 - wy) / k
            sx1, sy1 = (x1 - wx) / k, (y1 - wy) / k
            src = Image.fromarray(frame)
            part = src.resize((int(round(x1 - x0)), int(round(y1 - y0))), Image.BICUBIC,
                              box=(sx0, sy0, sx1, sy1), reducing_gap=2.0 if k < 0.7 else None)
            mask = Image.new("L", part.size, 0)
            left, up = int(round(wx - x0)), int(round(wy - y0))
            mask.paste(round_mask(int(round(wx - x0 + ww)) - left, int(round(wy - y0 + wh)) - up, int(18 * k)), (left, up))
            canvas.paste(part.convert("RGBA"), (int(round(x0)), int(round(y0))), mask)
            if not covers:
                rim(canvas, wx, wy, ww, wh, 18 * k)
        # cursor and clicks
        if show_cursor > 0:
            fx, fy, pressed = self.meta["frames"][idx]
            for c in self.clicks:
                age = (idx - c["f"]) / FPS
                if 0 <= age < 0.45:
                    rr = (10 + 34 * out_cubic(age / 0.45)) * k
                    al = int(90 * (1 - age / 0.45) * show_cursor)
                    px_, py_ = wx + c["x"] * k, wy + c["y"] * k
                    ring = Image.new("RGBA", (self.ow, self.oh), (0, 0, 0, 0))
                    col = (255, 255, 255, al) if dark > 0.5 else (17, 17, 17, al)
                    ImageDraw.Draw(ring).ellipse((px_ - rr, py_ - rr, px_ + rr, py_ + rr), outline=col, width=max(2, int(3 * k)))
                    canvas.alpha_composite(ring)
            hgt = int(34 * k * (0.9 if pressed else 1.0))
            cur = cursor_at(max(8, hgt))
            put(canvas, cur, wx + fx * k - cur.width * 0.09, wy + fy * k - cur.height * 0.05, show_cursor)
        return canvas, 1.0

    def window(self, src_t: float, width: int) -> Image.Image:
        """The whole window as a picture with round corners, with its cursor and clicks."""
        idx = max(0, min(int(round(src_t * FPS)), len(self.meta["frames"]) - 1))
        frame = self.reader.get(idx)
        k = width / self.sw
        im = Image.fromarray(frame).resize((width, int(self.sh * k)), Image.LANCZOS).convert("RGBA")
        fx, fy, pressed = self.meta["frames"][idx]
        for c in self.clicks:
            age = (idx - c["f"]) / FPS
            if 0 <= age < 0.45:
                rr = (10 + 34 * out_cubic(age / 0.45)) * k * 1.6
                ring = Image.new("RGBA", im.size, (0, 0, 0, 0))
                col = ((255, 255, 255) if self.darkness(frame) > 0.5 else (17, 17, 17)) + (int(110 * (1 - age / 0.45)),)
                ImageDraw.Draw(ring).ellipse((c["x"] * k - rr, c["y"] * k - rr, c["x"] * k + rr, c["y"] * k + rr),
                                             outline=col, width=max(2, int(4 * k)))
                im.alpha_composite(ring)
        if fx >= 0:                                 # footage.py: a recording without a cursor of its own has -1
            put(im, cursor_at(max(8, int(50 * k * (0.9 if pressed else 1.0)))), fx * k, fy * k)
        im.putalpha(card(im.width, im.height, max(2, int(self.meta.get("radius", 18) * k)), (0, 0, 0, 255)).getchannel("A"))
        return im


# ---------- captions ----------
def end_card(canvas, t, t0, dark=1.0):
    """The ring closes and the star lights up, with the name inside; nothing else."""
    if t < t0:
        return
    W, H = canvas.size
    closing(canvas, t - t0, W / 2, H / 2, min(W, H) * 0.62)


@lru_cache(maxsize=64)
def _corner(r: int) -> Image.Image:
    m = Image.new("L", (r * 8, r * 8), 0)
    ImageDraw.Draw(m).ellipse((0, 0, r * 16 - 1, r * 16 - 1), fill=255)
    return m.resize((r, r), Image.BOX)


def round_mask(w: int, h: int, r: int) -> Image.Image:
    """A filled rectangle with smooth round corners (Pillow's own have hard, stepped edges)."""
    m = Image.new("L", (w, h), 255)
    r = min(r, w // 2, h // 2)
    if r > 0:
        q = _corner(r)
        for dx, dy, how in ((0, 0, None), (w - r, 0, Image.FLIP_LEFT_RIGHT), (0, h - r, Image.FLIP_TOP_BOTTOM),
                            (w - r, h - r, Image.ROTATE_180)):
            m.paste(q if how is None else q.transpose(how), (dx, dy))
    return m


def pill(w: float, h: float, fill) -> Image.Image:
    w, h = max(2, int(w)), max(2, int(h))
    im = Image.new("RGBA", (w, h), tuple(fill[:3]) + (255,))
    a = fill[3] if len(fill) > 3 else 255
    im.putalpha(round_mask(w, h, h // 2).point(lambda v: v * a // 255))
    return im


@lru_cache(maxsize=4)
def shade(w: int, h: int) -> Image.Image:
    im = Image.new("RGBA", (w, h), NIGHT + (0,))
    a = np.linspace(0, 1, h) ** 0.8 * 235
    im.putalpha(Image.fromarray(np.repeat(np.uint8(a)[:, None], w, 1)))
    return im


def hero_line(img, t, t0, t1, text, dark=1.0, size=60, y=None):
    """The intros' captions: one short white line in the middle, at the bottom over a shade of the
    night (or at `y`, on the night itself). It comes up as it clears."""
    a = min(out_cubic((t - t0) / 0.4), 1 - clamp((t - t1) / 0.3)) if t0 <= t <= t1 + 0.3 else 0
    if a <= 0:
        return
    W, H = img.size
    lay = text_layer(text, size, 620, (255, 255, 255, 255))
    bb = lay.getchannel("A").getbbox()
    if y is None:
        h = int(size * 4.4)
        put(img, shade(W, h), 0, H - h, a)
        y = H - size * 1.35
    put(img, lay, (W - (bb[0] + bb[2])) / 2, y - (bb[1] + bb[3]) / 2 + (1 - a) * size * 0.35, a)


def chip(img, x, y, text, dark, k, a):
    """The tutorials' step label: a small pill with a star (black, or white over a dark picture)."""
    if a <= 0:
        return
    s = int(25 * k)
    lay = text_layer(text, s, 600, paper(dark))
    bb = lay.getchannel("A").getbbox()
    ph = s * 1.7
    st = int(s * 0.78)
    pw = ph * 0.42 + st + s * 0.4 + (bb[2] - bb[0]) + ph * 0.45
    put(img, pill(pw, ph, ink(dark)), x, y, a)
    put(img, star_img(st, paper(dark)), x + ph * 0.42, y + (ph - st) / 2, a)
    put(img, lay, x + ph * 0.42 + st + s * 0.4 - bb[0], y + ph / 2 - (bb[1] + bb[3]) / 2, a)


def stage_card(img, t, t0, word, dark, k, length=0.85):
    """Between the tutorial's stages: the picture veiled, the stage's name with a star that turns in."""
    u = t - t0
    if not 0 <= u <= length:
        return
    a = min(out_cubic(u / 0.16), 1 - clamp((u - (length - 0.22)) / 0.22))
    img.alpha_composite(Image.new("RGBA", img.size, NIGHT + (int(236 * a),)))
    W, H = img.size
    s = int(104 * k)
    lay = text_layer(word, s, 750, ink(dark))
    bb = lay.getchannel("A").getbbox()
    st = int(s * 0.9)
    gap = s * 0.32
    x0 = (W - (st + gap + bb[2] - bb[0])) / 2
    turn = out_back(u / 0.32)
    z = max(2, int(st * turn))
    put(img, star_img(z, ink(dark)).rotate(-90 * (1 - min(1.0, turn)), Image.BICUBIC),
        x0 + st / 2 - z / 2, H / 2 - z / 2, a)
    rise = (1 - out_cubic((u - 0.05) / 0.3)) * 18 * k
    put(img, lay, x0 + st + gap - bb[0], H / 2 - (bb[1] + bb[3]) / 2 + rise, a * clamp((u - 0.05) / 0.2))


# ---------- time maps ----------
def time_map(segments):
    """segments: [(src_start, src_end, speed)] played back to back from t=0."""
    out, t = [], 0.0
    for a, b, sp in segments:
        d = (b - a) / sp
        out.append((t, t + d, a, sp))
        t += d

    def f(x):
        for t0, t1, a, sp in out:
            if x < t1:
                return a + (x - t0) * sp
        t0, t1, a, sp = out[-1]
        return a + (t1 - t0) * sp
    return f, t


def src_to_out(segments, s):
    t = 0.0
    for a, b, sp in segments:
        if s <= b:
            return t + max(0.0, s - a) / sp
        t += (b - a) / sp
    return t


# ---------- marks ----------
@lru_cache(maxsize=16)
def _marks(rec: str) -> dict:
    out = {}
    for e in recording(rec)["events"]:
        if e["kind"] == "mark":
            out.setdefault(e["name"], []).append(e["f"] / FPS)
    return out


def mk(rec: str, name: str, i: int = -1) -> float:
    """When record.py / phone_record.py marked <name> (the last one by default)."""
    return _marks(rec)[name][i]


# ---------- the brand: the star lights up (the same timeline as the app's splash) ----------
SLOGAN = "网课，交给它。"      # README's line


def ink(dark):
    return (245, 245, 245, 255) if dark > 0.5 else (17, 17, 17, 255)


def paper(dark):                 # type on an ink-coloured pill
    return (17, 17, 17, 255) if dark > 0.5 else (255, 255, 255, 255)


def mute(dark):
    return (161, 161, 166, 255) if dark > 0.5 else (95, 95, 99, 255)


def out_back(u, s=1.70158):
    u = clamp(u)
    return 1 + (s + 1) * (u - 1) ** 3 + s * (u - 1) ** 2


@lru_cache(maxsize=512)
def star_img(size: int, rgba: tuple) -> Image.Image:
    """The icon as one solid mark (ring and star), `size` px square."""
    return draw_glyph(max(2, size), tuple(rgba))


OPEN = 4.0


def closing(img, u, cx, cy, d, line="", alpha=1.0) -> None:
    """The opening at `u` s: the ring of light is drawn once round (0.1-0.95), when it has closed the
    star lights up on it (0.95-1.35), then the name comes up inside (1.15-1.6), then `line`."""
    if u <= 0 or alpha <= 0:
        return
    star = out_back((u - 0.95) / 0.4, 1.25) if u > 0.95 else 0.0
    light_ring(img, cx, cy, d, alpha * clamp(u / 0.15), smooth((u - 0.1) / 0.85), star)
    for text, size, weight, at, y, colour in (("Lumi 课光", 0.135, 650, 1.15, -0.03 if line else 0.0, (255, 255, 255, 255)),
                                              (line, 0.052, 430, 1.55, 0.105, (201, 200, 220, 255))):
        a = out_cubic((u - at) / 0.45)
        if text and a > 0:
            lay = text_layer(text, int(d * size), weight, colour)
            bb = lay.getchannel("A").getbbox()
            put(img, lay, cx - (bb[0] + bb[2]) / 2, cy + d * y - (bb[1] + bb[3]) / 2 + (1 - a) * d * 0.02, a * alpha)


def opener(img, t, dark=1.0):
    """OPEN seconds: the ring closes round the name and the slogan."""
    W, H = img.size
    closing(img, t - 0.1, W / 2, H / 2, min(W, H) * 0.74, SLOGAN, 1 - clamp((t - (OPEN - 0.5)) / 0.4))


def touch(img, meta, idx, ox, oy, k, dark=0.0):
    """Phone recordings: a finger mark where the script tapped (no cursor)."""
    for c in meta["events"]:
        if c["kind"] != "click":
            continue
        age = (idx - c["f"]) / FPS
        if -0.12 <= age < 0.55:
            px, py = ox + c["x"] * k, oy + c["y"] * k
            col = (255, 255, 255) if dark > 0.5 else (30, 30, 34)
            d = ImageDraw.Draw(img)
            if age < 0.18:
                r = 34 * k * 2.2 * (1 - 0.15 * out_cubic((age + 0.12) / 0.3))
                d.ellipse((px - r, py - r, px + r, py + r), fill=col + (70,))
            if age >= 0:
                rr = (30 + 70 * out_cubic(age / 0.55)) * k * 2.2
                al = int(120 * (1 - age / 0.55))
                d.ellipse((px - rr, py - rr, px + rr, py + rr), outline=col + (al,), width=max(2, int(4 * k * 2.2)))


class Phone:
    """A phone recording inside a phone body."""

    def __init__(self, rec: str) -> None:
        self.rec = rec
        self.meta = recording(rec)
        self.sw, self.sh = self.meta["size"]
        self.reader = Reader(REC / f"{rec}.mp4", self.sw, self.sh)

    def frame(self, src_t: float) -> tuple[np.ndarray, int]:
        idx = max(0, min(int(round(src_t * FPS)), len(self.meta["frames"]) - 1))
        return self.reader.get(idx), idx

    def dark(self, fr: np.ndarray) -> float:
        px = fr[self.sh // 2, 6].astype(float)
        return clamp((0.85 - (0.3 * px[0] + 0.59 * px[1] + 0.11 * px[2]) / 255) / 0.7)

    def body(self, src_t: float, width: int, touches=True, top=1.0) -> tuple[Image.Image, float]:
        """The screen in a phone body; `top` < 1 keeps only that share of the screen from the top
        (the notification shade, zoomed; phone_record.py keeps the emulator's own notices out of it)."""
        fr, idx = self.frame(src_t)
        dark = self.dark(fr)
        h = int(self.sh * width / self.sw)
        scr = Image.fromarray(fr).resize((width, h), Image.LANCZOS).convert("RGBA")
        if touches:
            ov = Image.new("RGBA", scr.size, (0, 0, 0, 0))
            touch(ov, self.meta, idx, 0, 0, width / self.sw, dark)
            scr.alpha_composite(ov)
        if top < 1:
            scr = scr.crop((0, 0, width, int(h * top)))
        return bezel(scr), dark


@lru_cache(maxsize=8)
def _bezel_masks(w: int, h: int):
    r = int(w * 0.085)
    bez = int(w * 0.03)
    body = Image.new("RGBA", (w + 2 * bez, h + 2 * bez), (18, 18, 20, 255))
    body.putalpha(round_mask(body.width, body.height, r + bez))
    return body, round_mask(w, h, r), bez


def bezel(scr: Image.Image) -> Image.Image:
    body, m, bez = _bezel_masks(scr.width, scr.height)
    out = body.copy()
    out.paste(scr, (bez, bez), m)
    return out


def soft_shadow(size, radius, blur=40, alpha=0.18):
    w, h = size
    m = Image.new("L", (w + 4 * blur, h + 4 * blur), 0)
    ImageDraw.Draw(m).rounded_rectangle((2 * blur, 2 * blur + blur // 3, 2 * blur + w, 2 * blur + h + blur // 3), radius=radius, fill=255)
    m = m.filter(ImageFilter.GaussianBlur(blur))
    s = Image.new("RGBA", m.size, (0, 0, 0, 0))
    s.putalpha(m.point(lambda v: int(v * alpha)))
    return s


def fade_black(img, t, length, head=0.5, tail=0.6):
    if t < head:
        img = Image.blend(Image.new("RGBA", img.size, (0, 0, 0, 255)), img, out_cubic(t / head))
    if t > length - tail:
        img = Image.blend(img, Image.new("RGBA", img.size, (0, 0, 0, 255)), clamp((t - (length - tail)) / tail))
    return img


def step_caption(img, t, t0, t1, step, title, sub, dark, k, x=64, bottom=56):
    """The tutorials' help: step, title and one line on a card of its own at the bottom left (on the
    picture itself the text ran into the window's)."""
    a = min(out_cubic((t - t0) / 0.4), 1 - clamp((t - t1) / 0.3)) if t0 <= t <= t1 + 0.3 else 0
    if a <= 0 or POSTER:
        return
    l1, l2 = text_layer(title, int(42 * k), 650, ink(dark)), text_layer(sub, int(29 * k), 420, mute(dark))
    b1, b2 = l1.getchannel("A").getbbox(), l2.getchannel("A").getbbox()
    pad, chip_h = 34 * k, int(25 * k) * 1.7
    w = int(max(b1[2] - b1[0], b2[2] - b2[0], 330 * k) + 2 * pad)
    h = int(pad + chip_h + 74 * k + 46 * k + pad * 0.8)
    y = img.height - bottom * k - h + (1 - a) * 14 * k
    blur = max(2, int(22 * k))
    put(img, soft_shadow((w, h), int(26 * k), blur=blur, alpha=0.6), x * k - 2 * blur, y - 2 * blur, a)
    put(img, card(w, h, int(26 * k), (112, 110, 150, 255)), x * k, y, a)              # its edge
    put(img, card(w - 4, h - 4, int(26 * k) - 2, (24, 24, 34, 255)), x * k + 2, y + 2, a)
    cx = x * k + pad
    chip(img, cx, y + pad, step, dark, k, a)
    top = y + pad + chip_h + 24 * k
    put(img, l1, cx - b1[0], top - b1[1], a)
    put(img, l2, cx - b2[0], top + 58 * k - b2[1], a)


@lru_cache(maxsize=64)
def card(w: int, h: int, radius: int, fill: tuple) -> Image.Image:
    im = Image.new("RGBA", (w, h), fill[:3] + (0,))
    im.putalpha(round_mask(w, h, radius))
    return im


# =====================================================================
# 1. demo (16:9): the star lights up, then the running panel
# =====================================================================
D, N = "demo", "features"
DEMO_SEG = [
    (1.2, 3.4, 1.0),                                            # 开始运行
    (3.4, 5.4, 6.0),
    (5.4, 9.4, 1.6),                                            # the lecture
    (9.4, 17.0, 1.0),                                           # the quiz
    (17.0, mk(D, "pause") - 0.4, 1.5),
    (mk(D, "pause") - 0.4, mk(D, "resume") + 0.8, 1.0),         # 暂停 → 继续
    (mk(D, "resume") + 0.8, mk(D, "resume") + 3.4, 1.4),
    (mk(D, "resume") + 3.4, mk(D, "end") - 1.0, 1.9),           # the network drop and recovery
]
NEW_SEG = [
    (1.2, mk(N, "review") + 1.6, 1.0),                          # three models, 多 AI 审题
    (mk(N, "review") + 1.6, mk(N, "look") + 0.8, 1.6),
    (mk(N, "look") + 0.8, mk(N, "dark") + 0.8, 1.35),           # the colours, 浅色, 深色
    (mk(N, "dark") + 0.8, mk(N, "end") - 0.2, 1.0),             # 屏幕读题
]
DEMO_MAP, DEMO_REC_LEN = time_map(DEMO_SEG)
NEW_MAP, NEW_LEN = time_map(NEW_SEG)
NEW_AT = OPEN + DEMO_REC_LEN         # the second recording starts here
DEMO_END = NEW_AT + NEW_LEN          # end card starts here
DEMO_LEN = DEMO_END + 3.6


def o(s):
    return OPEN + src_to_out(DEMO_SEG, s)


def n(s):
    return NEW_AT + src_to_out(NEW_SEG, s)


def mark_rect(rec: str, name: str):
    for e in recording(rec)["events"]:
        if e["kind"] == "mark" and e["name"] == name and e.get("rect"):
            return e["rect"]
    return None


WIDE = (1080, 758, 2960)            # the whole 2160x1350 window, the line below it
AWAY = (1080, 758, 3900)
VIDEO = (1560, 760, 1620)
QUIZ = (1560, 650, 1760)
LOG = (560, 1080, 1300)
SETTINGS = (1240, 620, 1900)
MODELS = (1230, 860, 1720)
READING = (1560, 560, 1700)
_pr = mark_rect(D, "pause") or [705, 99, 39, 51]
PAUSE = (max(880.0, _pr[0] + 150), 430, 1650)      # the buttons, the status and the top of the preview
DROP = mk(D, "resume") + 4.9                        # the log says the network is gone
DEMO_CAM = [
    (0.0, AWAY), (OPEN, WIDE), (o(2.9), WIDE), (o(3.4), VIDEO),
    (o(9.3), VIDEO), (o(mk(D, "panel-work") - 0.1), QUIZ),
    (o(mk(D, "panel-video") - 0.3), QUIZ), (o(mk(D, "pause") - 0.1), PAUSE),
    (o(mk(D, "resume") + 0.7), PAUSE), (o(mk(D, "resume") + 2.6), LOG),
    (NEW_AT - 0.8, LOG), (NEW_AT, WIDE),
]
NEW_CAM = [
    (NEW_AT, WIDE), (n(1.9), MODELS), (n(mk(N, "review") + 1.4), MODELS), (n(mk(N, "look") - 0.2), WIDE),
    (n(mk(N, "nav-screen") + 0.3), WIDE), (n(mk(N, "nav-screen") + 1.6), READING),
    (DEMO_END - 1.0, READING), (DEMO_END, AWAY),
]
DEMO_CAPS = [
    (o(1.7), o(3.6), "点一下，就开始。"),
    (o(3.7), o(9.8), "视频，看到最后一秒。"),
    (o(mk(D, "panel-work") + 0.6), o(mk(D, "panel-video") - 0.5), "每道题从哪来，都看得见。"),
    (o(mk(D, "pause") + 0.1), o(mk(D, "resume") + 1.0), "随时暂停，进度不丢。"),
    (o(DROP - 0.3), NEW_AT - 0.5, "断网了，它会等。"),
    (n(1.8), n(mk(N, "review") - 0.4), "选三个模型，"),
    (n(mk(N, "review") + 0.1), n(mk(N, "look") - 0.4), "一起审题。"),
    (n(mk(N, "colour-0") - 0.5), n(mk(N, "colour-3") + 0.2), "颜色，随你换。"),
    (n(mk(N, "light") - 0.1), n(mk(N, "dark") + 0.4), "浅色，深色。"),
    (n(mk(N, "nav-screen") + 0.6), DEMO_END - 0.4, "屏幕上的题，也能读。"),
]


def demo_frame(t: float, stages: dict, ow: int) -> Image.Image:
    k = ow / 1920
    oh = int(ow * 9 / 16)
    if t < OPEN - 0.5:
        img = night_sky(ow, oh).copy()
        opener(img, t)
        return fade_black(img, t, DEMO_LEN, head=0.15)
    fade_in = out_cubic((t - (OPEN - 0.5)) / 0.6)
    fade_ui = 1 - clamp((t - (DEMO_END - 0.2)) / 0.6)

    def first():
        return stages[D].render(DEMO_MAP(clamp(t - OPEN, 0, DEMO_REC_LEN)), keyed(DEMO_CAM, t), show_cursor=fade_ui)[0]

    def second():
        return stages[N].render(NEW_MAP(clamp(t - NEW_AT, 0, NEW_LEN)), keyed(NEW_CAM, min(t, DEMO_END)), show_cursor=fade_ui)[0]

    turn = clamp((t - (NEW_AT - 0.2)) / 0.4)
    img = first() if turn <= 0 else second() if turn >= 1 else Image.blend(first(), second(), smooth(turn))
    if fade_in < 1 or fade_ui < 1:
        bg = night_sky(*img.size).copy()
        if fade_in < 1:
            opener(bg, t)
        img = Image.blend(bg, img, min(fade_in, fade_ui))
    for t0, t1, line in DEMO_CAPS:
        hero_line(img, t, t0, t1, line, size=int(60 * k))
    end_card(img, t, DEMO_END + 0.1)
    return fade_black(img, t, DEMO_LEN, head=0.15)


def demo_audio():
    meta = recording(D)
    music = load_audio(ASSETS / "music" / "1167.mp3")
    drop = find_rise(music, 24.0, 34.0)
    start = drop - o(mk(D, "panel-work") + 3.6)        # the quiz is filled in on the drop
    sfx = [(0.2, "swish", 0.16), (1.05, "chime", 0.3), (OPEN - 0.4, "swish", 0.22)]
    for e in meta["events"]:
        if e["kind"] == "click":
            sfx.append((o(e["f"] / FPS), "tap", 0.4))
    for e in recording(N)["events"]:
        if e["kind"] == "click" and e["f"] / FPS > NEW_SEG[0][0]:
            sfx.append((n(e["f"] / FPS), "tap", 0.4))
    sfx += [(o(mk(D, "panel-work") + 5.3), "ok", 0.3), (o(DROP + 0.2), "low", 0.32), (NEW_AT - 0.1, "swish", 0.24),
            (n(mk(N, "review") + 0.2), "ok", 0.3), (n(mk(N, "light") + 0.1), "swish", 0.2),
            (n(mk(N, "answers") + 0.3), "ok", 0.28), (DEMO_END + 0.1, "end", 0.34)]
    return mix(music, start, DEMO_LEN, sfx, music_db=-19, fade_out=2.4)


# =====================================================================
# 2. tutorial (16:9): installer, guide, 识别课程, 开始运行, settings
# =====================================================================
T, SET = "tutorial", "setup"
TUT_INTRO = 2.4
SET_SPEED = 1.0
SET_SEG = (3.3, mk(SET, "end") - 0.6)     # from the licence page (the welcome page names the version)
SET_LEN = (SET_SEG[1] - SET_SEG[0]) / SET_SPEED
TUT_SEG = [
    (1.2, mk(T, "start") - 1.0, 0.95),                         # the guide and 识别课程
    (mk(T, "start") - 1.0, mk(T, "start") + 2.2, 1.0),         # 开始运行
    (mk(T, "start") + 2.2, mk(T, "settings") - 0.8, 6.0),      # the lecture: only a glimpse
    (mk(T, "settings") - 0.8, mk(T, "end") - 0.2, 0.9),        # settings save themselves
]
TUT_MAP, TUT_REC_LEN = time_map(TUT_SEG)
TUT_START = TUT_INTRO + SET_LEN       # the guide starts here
TUT_END = TUT_START + TUT_REC_LEN
TUT_LEN = TUT_END + 3.4


def p(s):
    return TUT_START + src_to_out(TUT_SEG, s)


def ps(s):
    return TUT_INTRO + (s - SET_SEG[0]) / SET_SPEED


SET_WIDE = (560, 440, 1560)
CARD = (980, 720, 2360)             # the guide's card, the help beside its foot
GUIDE = (1060, 712, 1960)
TWIDE = (1080, 690, 2650)
DETECT = (760, 480, 1500)
DIALOG = (1080, 680, 1400)
SET_CAM = [(0.0, (560, 440, 1760)), (TUT_INTRO + 0.6, SET_WIDE), (ps(mk(SET, "agree") - 0.8), SET_WIDE),
           (ps(mk(SET, "agree") - 0.1), (640, 600, 1100)), (ps(mk(SET, "agree") + 1.0), (640, 600, 1100)),
           (ps(mk(SET, "next-2") - 0.2), SET_WIDE)]
TUT_CAM = [
    (TUT_START, (980, 720, 2700)), (p(2.2), CARD),
    (p(mk(T, "disclaimer-input") - 0.6), CARD), (p(mk(T, "disclaimer-input") + 0.4), GUIDE),
    (p(mk(T, "next-3") + 0.4), GUIDE), (p(mk(T, "next-3") + 1.2), CARD),
    (p(mk(T, "finish") - 0.1), CARD), (p(mk(T, "finish") + 0.8), TWIDE),
    (p(mk(T, "detect") - 0.9), TWIDE), (p(mk(T, "detect") - 0.1), DETECT),
    (p(mk(T, "courses") - 0.3), DETECT), (p(mk(T, "courses") + 0.4), DIALOG),
    (p(mk(T, "courses-ok") + 0.3), DIALOG), (p(mk(T, "courses-ok") + 1.0), DETECT),
    (p(mk(T, "start") - 0.6), DETECT), (p(mk(T, "start") + 0.4), TWIDE),
    (p(mk(T, "settings") - 0.3), TWIDE),
    (p(mk(T, "settings-auto") + 0.1), TWIDE), (p(mk(T, "settings-auto") + 0.9), SETTINGS),
    (TUT_END - 0.6, SETTINGS), (TUT_END, AWAY),
]
DETECT_LINE = "点识别课程，勾选要刷的课；不选就全部运行"
SET_STEPS = [
    (TUT_INTRO + 0.6, ps(mk(SET, "next-2") - 0.2), "安装", "安装：一路“下一步”", "装在当前用户的文件夹里，不需要管理员权限"),
    (ps(mk(SET, "next-2") + 0.2), ps(mk(SET, "install")) + 0.1, "安装", "安装选项", "可以创建桌面和开始菜单快捷方式"),
    (ps(mk(SET, "done")), ps(SET_SEG[1]) - 0.2, "安装", "装好了", "点“完成并启动”，接着做五步设置"),
]
TUT_STEPS = [
    (p(1.8), p(mk(T, "next-1") - 0.2), "1 / 5", "欢迎与声明", "先读一遍声明，再照着完整写一遍"),
    (p(mk(T, "look") - 0.1), p(mk(T, "next-look") - 0.1), "2 / 5", "外观", "深色、浅色和主题颜色，点一下马上生效"),
    (p(mk(T, "account-user") - 0.4), p(mk(T, "next-2") - 0.1), "3 / 5", "账号", "超星的账号和密码，加密保存在本机"),
    (p(mk(T, "answer-ai") - 0.2), p(mk(T, "model") - 0.2), "4 / 5", "答题来源", "选“AI 大模型”和服务商，填上 API Key"),
    (p(mk(T, "model") - 0.1), p(mk(T, "next-3") - 0.1), "4 / 5", "答题来源", "点一个模型，再测试一下；也可以多选"),
    (p(mk(T, "next-3") + 0.4), p(mk(T, "finish") - 0.1), "5 / 5", "开始使用", "确认要自动完成的内容"),
    (p(mk(T, "detect") - 0.4), p(mk(T, "course-ids") + 0.6), "选课", "识别课程", DETECT_LINE),
    (p(mk(T, "start") + 1.0), p(mk(T, "settings") - 0.4), "运行", "点“开始运行”", "接下来按章节顺序处理，可以随时暂停"),
    (p(mk(T, "settings") + 0.2), TUT_END - 0.4, "完成", "设置随时可改", "改完自动保存，不用点“保存”"),
]
TUT_CARDS = [(TUT_INTRO - 0.05, "安装"), (TUT_START - 0.05, "设置"),
             (p(mk(T, "finish") + 0.5), "选课"), (p(mk(T, "start") + 0.15), "运行")]


def tut_frame(t: float, stages: dict, ow: int) -> Image.Image:
    k = ow / 1920
    H = int(ow * 9 / 16)
    if t < TUT_INTRO - 0.3:
        img = night_sky(ow, H).copy()
        gone = 1 - clamp((t - (TUT_INTRO - 0.7)) / 0.4)
        a = out_cubic((t - 0.15) / 0.45) * gone
        light_ring(img, ow * 0.8, H * 0.5, 760 * k, gone, smooth((t - 0.05) / 0.8), out_back((t - 0.85) / 0.35, 1.25) if t > 0.85 else 0)
        put(img, text_layer("第一次使用", int(84 * k), 680, ink(1)), 150 * k, H / 2 - 190 * k, a)
        put(img, text_layer("Lumi 课光", int(84 * k), 680, ink(1)), 150 * k, H / 2 - 80 * k, a)
        put(img, text_layer("安装、五步设置、识别课程，然后开始运行", int(34 * k), 420, mute(1)),
            152 * k, H / 2 + 62 * k, a * out_cubic((t - 0.4) / 0.4))
        return fade_black(img, t, TUT_LEN, head=0.15)
    if t < TUT_START:
        stage = stages[SET]
        cam = keyed(SET_CAM, t)
        img, dark = stage.render(SET_SEG[0] + (t - TUT_INTRO) * SET_SPEED, cam)
        fade = min(out_cubic((t - (TUT_INTRO - 0.3)) / 0.4), 1 - clamp((t - (TUT_START - 0.3)) / 0.3))
        steps = SET_STEPS
    else:
        stage = stages[T]
        cam = keyed(TUT_CAM, min(t, TUT_END))
        img, dark = stage.render(TUT_MAP(clamp(t - TUT_START, 0, TUT_REC_LEN)), cam,
                                 show_cursor=1 - clamp((t - (TUT_END - 0.2)) / 0.6))
        fade = min(out_cubic((t - TUT_START) / 0.35), 1 - clamp((t - (TUT_END - 0.2)) / 0.6))
        steps = TUT_STEPS
    if fade < 1:
        img = Image.blend(night_sky(*img.size), img, fade)
    for t0, t1, step, title, sub in steps:
        step_caption(img, t, t0, t1, step, title, sub, dark, k)
    for t0, word in TUT_CARDS:
        stage_card(img, t, t0, word, 1.0, k)
    end_card(img, t, TUT_END + 0.1)
    return fade_black(img, t, TUT_LEN, head=0.0)


def tut_audio():
    music = load_audio(ASSETS / "music" / "175.mp3")
    sfx = [(0.9, "chime", 0.3)] + [(t0 + 0.05, "swish", 0.22) for t0, _ in TUT_CARDS]
    for e in recording(SET)["events"]:
        s = e["f"] / FPS
        if e["kind"] == "click" and SET_SEG[0] <= s <= SET_SEG[1]:
            sfx.append((ps(s), "tap", 0.38))
    sfx.append((ps(mk(SET, "done")), "ok", 0.28))
    for e in recording(T)["events"]:
        s = e["f"] / FPS
        if not (TUT_SEG[0][0] <= s <= TUT_SEG[-1][1]):
            continue
        if e["kind"] == "click":
            sfx.append((p(s), "tap", 0.38))
        elif e["kind"] == "key":
            sfx.append((p(s), "key", 0.26))
    sfx += [(p(mk(T, "test") + 1.2), "ok", 0.28), (p(mk(T, "courses")), "swish", 0.22),
            (p(mk(T, "course-ids")), "ok", 0.26), (TUT_END + 0.1, "end", 0.32)]
    return mix(music, 6.0, TUT_LEN, sfx, music_db=-23, fade_in=1.0, fade_out=2.6)


# =====================================================================
# 3. phone tutorial (9:16): the phone guide, 识别课程, 开始运行, the notification
# =====================================================================
PT = "phone-tutorial"
PT_INTRO = 2.4
PT_SEG = [
    (mk(PT, "launch") + 0.1, mk(PT, "next-1"), 0.9),           # the app opens (its splash), the declaration
    (mk(PT, "next-1"), mk(PT, "start") - 0.4, 1.0),            # account, answers, permissions, courses
    (mk(PT, "start") - 0.4, mk(PT, "start") + 1.6, 1.0),       # 开始运行
    (mk(PT, "start") + 1.6, mk(PT, "notify") - 0.3, 6.8),      # the lecture: only a glimpse
    (mk(PT, "notify") - 0.3, mk(PT, "end") - 0.6, 0.9),        # the notification
]
PT_MAP, PT_REC_LEN = time_map(PT_SEG)
PT_END = PT_INTRO + PT_REC_LEN
PT_LEN = PT_END + 3.4
PT_SHADE = (mk(PT, "notify") - 0.1, mk(PT, "end") - 1.0)       # source times the shade is zoomed in
SHADE_TOP = 0.585            # the shade with the app's whole notification, its buttons included, and 管理 below it


def pp(s):
    return PT_INTRO + src_to_out(PT_SEG, s)


PT_STEPS = [
    (pp(mk(PT, "welcome") + 0.2), pp(mk(PT, "next-1") - 0.2), "1 / 5", "欢迎与声明", "先读一遍声明，再照着完整写一遍"),
    (pp(mk(PT, "look") - 0.1), pp(mk(PT, "next-look") - 0.1), "2 / 5", "外观", "深色、浅色和主题颜色，点一下马上生效"),
    (pp(mk(PT, "account-user") - 0.2), pp(mk(PT, "next-2") - 0.1), "3 / 5", "账号", "超星的账号和密码，加密保存在手机里"),
    (pp(mk(PT, "answer-ai") - 0.2), pp(mk(PT, "model") - 0.2), "4 / 5", "答题来源", "选“AI 大模型”和服务商，填上 API Key"),
    (pp(mk(PT, "model") - 0.1), pp(mk(PT, "next-3") - 0.1), "4 / 5", "答题来源", "点一个模型，再测试一下；也可以多选"),
    (pp(mk(PT, "next-3") + 0.3), pp(mk(PT, "finish") - 0.1), "5 / 5", "权限设置", "通知、电池优化、自启动：锁屏后也能接着运行"),
    (pp(mk(PT, "detect") - 0.4), pp(mk(PT, "course-ids") + 0.4), "选课", "识别课程", DETECT_LINE),
    (pp(mk(PT, "start") + 0.9), pp(mk(PT, "notify") - 0.3), "运行", "点“开始运行”", "接下来按章节顺序处理，可以随时暂停"),
    (pp(mk(PT, "notify") + 0.2), PT_END - 0.4, "完成", "通知栏里也能暂停和停止", "下拉就能看到正在学的课和进度"),
]
PT_CARDS = [(pp(mk(PT, "finish") + 0.4), "选课"), (pp(mk(PT, "start") + 0.15), "运行")]


def top_caption(img, t, t0, t1, step, title, sub, k, dark=1.0, y=110):
    if not (t0 - 0.01 <= t <= t1 + 0.5):
        return
    a = min(out_cubic((t - t0) / 0.4), 1 - clamp((t - t1) / 0.35))
    if a <= 0:
        return
    rise = (1 - out_cubic((t - t0) / 0.5)) * 12 * k
    if step:
        chip(img, 90 * k, (y - 8) * k + rise, step, dark, k * 1.25, a)
    put(img, text_layer(title, int(64 * k), 700, ink(dark)), 90 * k - 4, (y + 58) * k + rise, a)
    if sub:
        put(img, text_layer(sub, int(36 * k), 430, mute(dark)), 90 * k - 4, (y + 156) * k + rise, a)


def pt_frame(t: float, stages: dict, ow: int) -> Image.Image:
    W, H = ow, int(ow * 16 / 9)
    k = W / 1080
    img = night_sky(W, H).copy()
    if t < PT_INTRO - 0.3:
        gone = 1 - clamp((t - (PT_INTRO - 0.7)) / 0.4)
        a = out_cubic((t - 0.1) / 0.4) * gone
        light_ring(img, W * 0.5, H * 0.46, 860 * k, gone, smooth((t - 0.05) / 0.8), out_back((t - 0.85) / 0.35, 1.25) if t > 0.85 else 0)
        for text, size, weight, y, colour, late in (("手机版", 96, 700, 0.415, ink(1), 0), ("第一次使用", 96, 700, 0.475, ink(1), 0),
                                                    ("五步设置，再识别课程", 40, 430, 0.533, mute(1), 0.3)):
            lay = text_layer(text, int(size * k), weight, colour)
            bb = lay.getchannel("A").getbbox()
            put(img, lay, (W - bb[0] - bb[2]) / 2, H * y - (bb[1] + bb[3]) / 2, a * out_cubic((t - 0.1 - late) / 0.4))
        return fade_black(img, t, PT_LEN, head=0.15)
    phone = stages[PT]
    src = PT_MAP(clamp(t - PT_INTRO, 0, PT_REC_LEN))
    enter = out_cubic((t - (PT_INTRO - 0.3)) / 0.6)
    leave = clamp((t - (PT_END - 0.3)) / 0.6)
    a = min(enter, 1 - leave)
    light_ring(img, W / 2, H * 0.58, int(1240 * k), a)
    # the notification shade: the top of the screen, bigger
    z = min(out_cubic((src - PT_SHADE[0]) / 0.35), 1 - clamp((src - PT_SHADE[1]) / 0.35))
    if z < 1:
        body, dark = phone.body(src, int(700 * k), touches=t < PT_END)
        x = (W - body.width) / 2
        y = 420 * k + (1 - enter) * 80 * k
        sh = soft_shadow(body.size, int(body.width * 0.09), blur=int(36 * k), alpha=0.7)
        put(img, sh, x - 72 * k, y - 72 * k, a * (1 - z))
        put(img, body, x, y, a * (1 - z))
    if z > 0:
        body, _ = phone.body(src, int(960 * k), touches=t < PT_END, top=SHADE_TOP)
        x = (W - body.width) / 2
        y = 430 * k + (1 - z) * 40 * k
        sh = soft_shadow(body.size, int(body.width * 0.09), blur=int(36 * k), alpha=0.7)
        put(img, sh, x - 72 * k, y - 72 * k, a * z)
        put(img, body, x, y, a * z)
    for t0, t1, step, title, sub in PT_STEPS:
        top_caption(img, t, t0, t1, step, title, sub, k)
    for t0, word in PT_CARDS:
        stage_card(img, t, t0, word, 1.0, k)
    if t >= PT_END:
        end_card(img, t, PT_END + 0.1)
    return fade_black(img, t, PT_LEN, head=0.0)


def pt_audio():
    music = load_audio(ASSETS / "music" / "175.mp3")
    sfx = [(0.9, "chime", 0.3)] + [(t0 + 0.05, "swish", 0.22) for t0, _ in PT_CARDS]
    for e in recording(PT)["events"]:
        s = e["f"] / FPS
        if e["kind"] == "click" and PT_SEG[0][0] <= s <= PT_SEG[-1][1]:
            sfx.append((pp(s), "tap", 0.36))
    sfx += [(pp(mk(PT, "test") + 1.2), "ok", 0.28), (pp(mk(PT, "courses")), "swish", 0.22),
            (pp(mk(PT, "course-ids")), "ok", 0.26), (pp(mk(PT, "notify") + 0.2), "ok", 0.26),
            (PT_END + 0.1, "end", 0.32)]
    return mix(music, 20.0, PT_LEN, sfx, music_db=-23, fade_in=0.8, fade_out=2.6)


# =====================================================================
# 4. vertical (9:16): the star and the phone running, cut on the bar
# =====================================================================
PD = "phone-demo"
V_BPM = 111.91
V_BEAT = 60 / V_BPM
V_BAR = 4 * V_BEAT
V_MUSIC_START = 0.025 + 16 * V_BEAT      # a phrase start (440.mp3: first downbeat 0.025 s), 16 beats in
V_SCENES = [   # (bars, kind, phone-demo time, line)
    (2, "title", None, SLOGAN),
    (1, "clip", mk(PD, "start") - 0.9, "点一下，就开始。"),
    (1, "clip", mk(PD, "tab-video") + 1.2, "视频，看到最后一秒。"),
    (1, "clip", mk(PD, "tab-work") + 3.0, "每道题从哪来，都看得见。"),
    (1, "shade", mk(PD, "notify-pause") - 1.1, "通知栏里，随时暂停。"),
    (1, "clip", mk(PD, "tab-log") + 4.0, "断网了，它会等。"),
    (1, "clip", mk(PD, "colour-1") - 0.3, "颜色，随你换。"),
    (1, "desk", None, "电脑上，也一样。"),
    (1.25, "end", None, ""),
]
V_LEN = sum(s[0] for s in V_SCENES) * V_BAR


@lru_cache(maxsize=2)
def desk_still(width: int) -> Image.Image:
    meta = recording(D)
    rd = Reader(REC / f"{D}.mp4", *meta["size"])
    fr = Image.fromarray(rd.get(int((mk(D, "panel-work") + 5.5) * FPS))).crop((980, 80, 2150, 1150))
    h = int(fr.height * width / fr.width)
    im = fr.resize((width, h), Image.LANCZOS).convert("RGBA")
    im.putalpha(round_mask(width, h, int(width * 0.025)))
    return im


def vert_frame(t: float, stages: dict, ow: int) -> Image.Image:
    W, H = ow, int(ow * 16 / 9)
    k = W / 1080
    phone = stages[PD]
    start = 0.0
    for bars, kind, at, line in V_SCENES:
        dur = bars * V_BAR
        if t < start + dur or kind == "end":
            break
        start += dur
    u = t - start
    body, dark = (None, 0.0)
    grow = 1.0 + 0.035 * u / (bars * V_BAR)
    if kind == "clip":
        body, dark = phone.body(at + u, int(640 * k * grow))
    elif kind == "shade":
        body, dark = phone.body(at + u, int(940 * k * grow), top=SHADE_TOP)
    img = night_sky(W, H).copy()
    if kind not in ("title", "end"):
        light_ring(img, W / 2, H * 0.6, int(1180 * k), 1.0)

    def headline(text, delay=0.0):
        a = out_expo((u - delay) / 0.3)
        hero_line(img, u, delay, 1e9, text, size=int(74 * k), y=290 * k + (1 - a) * 16 * k)

    if kind == "title":
        # the star lights up with the name, then the slogan on top and the phone rises
        a = 1 - clamp((u - 2.15) / 0.25)
        if a > 0:
            closing(img, u + 0.1, W / 2, H * 0.45, 820 * k, alpha=a)
        if u >= 2.2:
            line_a = out_expo((u - 2.2) / 0.3)
            light_ring(img, W / 2, H * 0.6, int(1180 * k), line_a)
            lay = text_layer(line, int(96 * k), 700, ink(1))
            put(img, lay, (W - lay.width) / 2, 230 * k + (1 - line_a) * 26 * k, line_a)
            rise = out_expo((u - 2.5) / 0.6)
            if rise > 0:
                ph, _ = phone.body(mk(PD, "tab-video") + 4.0, int(640 * k), touches=False)
                sh = soft_shadow(ph.size, int(ph.width * 0.09), blur=int(36 * k), alpha=0.7)
                y = H - (H * 0.62) * rise
                put(img, sh, (W - ph.width) / 2 - 72 * k, y - 72 * k, rise)
                put(img, ph, (W - ph.width) / 2, y, rise)
    elif kind == "end":
        end_card(img, t, start - 0.35)
    else:
        base = body if kind != "desk" else desk_still(int(1000 * k * grow))
        x = (W - base.width) / 2
        y = H * 0.25 + ((H * 0.75 - base.height) / 2 * (0.25 if kind == "clip" else 0.6))
        enter = out_expo(u / 0.32)
        y += (1 - enter) * 60 * k
        sh = soft_shadow(base.size, int(base.width * 0.09), blur=int(36 * k), alpha=0.7)
        put(img, sh, x - 72 * k, y - 72 * k, enter)
        put(img, base, x, y, enter)
        headline(line)
    if t > V_LEN - 0.4:
        img = Image.blend(img, Image.new("RGBA", img.size, (0, 0, 0, 255)), clamp((t - (V_LEN - 0.4)) / 0.4))
    return img


def vert_audio():
    music = load_audio(ASSETS / "music" / "440.mp3")
    sfx = [(0.9, "chime", 0.3)]
    t = 0.0
    for bars, kind, *_ in V_SCENES:
        if kind not in ("title", "end"):
            sfx.append((t + V_BEAT, "swish", 0.2))
        t += bars * V_BAR
    sfx.append((V_LEN - V_SCENES[-1][0] * V_BAR + 0.05, "end", 0.32))
    return mix(music, V_MUSIC_START, V_LEN, sfx, music_db=-16, fade_in=0.02, fade_out=1.2)


# =====================================================================
# 5. platforms (16:9): the same run on every system, cut on the bar
# =====================================================================
class System(NamedTuple):
    rec: str
    bars: float
    at: Callable[[], float]             # where in the recording its scene starts
    name: str
    beta: bool
    line: str
    phone: bool


SYSTEMS = [
    System("demo", 2, lambda: mk("demo", "start") + 3.0, "Windows", False, "10 和 11，安装不用管理员权限", False),
    System("linux", 1, lambda: mk("linux", "panel-work") + 9.0, "Linux", False, "x86_64，也有命令行版", False),
    System("macos", 1, lambda: mk("macos", "panel-work") + 10.5, "macOS", True, "Apple 芯片和 Intel", False),
    System("phone-demo", 2, lambda: mk(PD, "tab-video") + 1.2, "Android", False, "7.0 及以上", True),
    System("ios", 1, lambda: mk("ios", "scene"), "iPhone / iPad", True, "iOS 17 及以上", True),
    System("harmony-phone", 1, lambda: mk("harmony-phone", "scene"), "鸿蒙手机、平板", True, "HarmonyOS 5.0 及以上", True),
    System("harmony-pc", 1, lambda: mk("harmony-pc", "scene"), "鸿蒙电脑", True, "HarmonyOS 5.0 及以上", False),
]
PL_TITLE, PL_ALL, PL_END = 2, 2.5, 1.25         # bars
PL_SLOGAN = "每块屏幕，都能交给它。"


def filmed() -> list:
    return [s for s in SYSTEMS if (REC / f"{s.rec}.json").exists()]


def pl_len() -> float:
    return (PL_TITLE + sum(s.bars for s in filmed()) + PL_ALL + PL_END) * V_BAR


def device(stages: dict, s: System, src_t: float, size: int, touches=True) -> Image.Image:
    """A phone (`size` wide) or a window (`size` wide) as a picture of its own."""
    st = stages[s.rec]
    return st.body(src_t, size, touches=touches)[0] if s.phone else st.window(src_t, size)


def drop(img, body, x, y, a, dark, k, phone) -> None:
    blur = int(36 * k)
    sh = soft_shadow(body.size, int(body.width * 0.09) if phone else int(16 * k), blur=blur, alpha=0.7)
    put(img, sh, x - 2 * blur, y - 2 * blur, a)
    put(img, body, x, y, a)
    if not phone and a > 0.98:
        rim(img, x, y, body.width, body.height, 16 * k)


def together(img, stages, u, k) -> None:
    """All of them on one picture: the windows behind, the phones in front."""
    W, H = img.size
    systems = filmed()
    windows, phones = [s for s in systems if not s.phone], [s for s in systems if s.phone]
    for i, s in enumerate(windows):                 # side by side, each a little over the one before
        rise = out_expo((u - 0.08 * i) / 0.6)
        if rise <= 0:
            continue
        body = device(stages, s, s.at() + 3.0 + u, int(550 * k))
        x = W / 2 + (i - (len(windows) - 1) / 2) * 440 * k
        y = H * (0.235 if i % 2 else 0.275)
        drop(img, body, x - body.width / 2, y - body.height / 2 + (1 - rise) * 80 * k, rise, False, k, False)
    for i, s in enumerate(phones):
        rise = out_expo((u - 0.3 - 0.08 * i) / 0.6)
        if rise <= 0:
            continue
        body = device(stages, s, s.at() + 0.3 + 0.75 * u, int(228 * k), touches=False)   # not past its scene
        x = W * (0.5 if len(phones) == 1 else 0.2 + 0.6 * i / (len(phones) - 1))
        drop(img, body, x - body.width / 2, H * 0.34 + (1 - rise) * 120 * k, rise, False, k, True)


def pl_frame(t: float, stages: dict, ow: int) -> Image.Image:
    W, H = ow, int(ow * 9 / 16)
    k = W / 1920
    L = pl_len()
    systems = filmed()
    img = night_sky(W, H).copy()
    start = PL_TITLE * V_BAR
    if t < start:
        a = 1 - clamp((t - 2.0) / 0.25)
        if a > 0:
            closing(img, t + 0.05, W / 2, H / 2, H * 0.74, alpha=a)
        b = min(out_expo((t - 2.28) / 0.35), 1 - clamp((t - start + 0.3) / 0.25))
        if b > 0:
            light_ring(img, W / 2, H / 2, int(H * 1.2 / 4) * 4, b)
            lay = text_layer(PL_SLOGAN, int(96 * k), 700, ink(1))
            put(img, lay, (W - lay.width) / 2, H / 2 - lay.height / 2 + (1 - b) * 16 * k, b)
        return fade_black(img, t, L, head=0.15)
    for s in systems:
        dur = s.bars * V_BAR
        if t < start + dur:
            u = t - start
            enter = out_expo(u / 0.4)
            grow = 1 + 0.02 * u / dur
            light_ring(img, W * 0.665, H / 2, int(H * (0.95 if s.phone else 1.15) / 4) * 4, 1.0)
            body = device(stages, s, s.at() + u, int((400 if s.phone else 1180) * k * grow))
            drop(img, body, W * 0.665 - body.width / 2 + (1 - enter) * 90 * k, (H - body.height) / 2, enter, False, k, s.phone)
            rise = (1 - enter) * 18 * k
            x = 110 * k
            chip(img, x, H * 0.36 + rise, "测试版" if s.beta else "正式版", 1.0, k, enter)
            size = 92 if len(s.name) <= 7 else 62
            name = text_layer(s.name, int(size * k), 700, ink(1))
            bb = name.getchannel("A").getbbox()
            put(img, name, x - bb[0], H * 0.5 - (bb[1] + bb[3]) / 2 + rise, enter)
            line = text_layer(s.line, int(32 * k), 420, mute(1))
            bb = line.getchannel("A").getbbox()
            put(img, line, x - bb[0], H * 0.5 + 84 * k - bb[1] + rise, enter)
            return img
        start += dur
    if t < start + PL_ALL * V_BAR:
        u = t - start
        light_ring(img, W / 2, H * 0.5, int(H * 1.3 / 4) * 4, out_cubic(u / 0.5))
        together(img, stages, u, k)
        hero_line(img, u, 0.7, 1e9, "同一套任务核心，进度都看得见。", size=int(58 * k))
        fade = clamp((u - PL_ALL * V_BAR + 0.3) / 0.3)
        return Image.blend(img, night_sky(W, H), fade) if fade > 0 else img
    end_card(img, t, start + PL_ALL * V_BAR)
    return fade_black(img, t, L)


def pl_audio():
    music = load_audio(ASSETS / "music" / "440.mp3")
    sfx = [(0.9, "chime", 0.3)]
    t = PL_TITLE * V_BAR
    for s in filmed():
        sfx.append((t, "swish", 0.2))
        t += s.bars * V_BAR
    sfx += [(t, "swish", 0.24), (t + 0.7, "ok", 0.26), (t + PL_ALL * V_BAR + 0.05, "end", 0.32)]
    return mix(music, V_MUSIC_START, pl_len(), sfx, music_db=-16, fade_in=0.02, fade_out=1.2)


# ---------- audio ----------
def _env(n, attack, decay):
    t = np.arange(n) / SR
    return np.minimum(t / max(attack, 1e-4), 1.0) * np.exp(-t / decay)


@lru_cache(maxsize=16)
def synth(name: str) -> np.ndarray:
    """The sound effects, made here to fit the black-and-white star style: soft and short."""
    rng = np.random.default_rng(len(name))
    if name == "tap":                     # a soft tick for clicks and taps
        n = int(0.06 * SR)
        t = np.arange(n) / SR
        x = np.sin(2 * np.pi * 1850 * t) * _env(n, 0.001, 0.012) * 0.7
        x += np.sin(2 * np.pi * 620 * t) * _env(n, 0.001, 0.02) * 0.5
    elif name == "chime":                 # the star lights up: a bright, rising glint
        n = int(1.6 * SR)
        t = np.arange(n) / SR
        x = np.zeros(n)
        for f, a, d, at in [(1318.5, 1.0, 0.55, 0.0), (1975.5, 0.7, 0.45, 0.07), (2637.0, 0.5, 0.35, 0.14),
                            (3951.1, 0.3, 0.25, 0.2)]:
            s = int(at * SR)
            x[s:] += a * np.sin(2 * np.pi * f * t[:n - s]) * _env(n - s, 0.004, d)
        x += 0.15 * np.sin(2 * np.pi * 659.3 * t) * _env(n, 0.02, 0.8)
    elif name == "swish":                 # a short airy swish for cards and cuts
        n = int(0.42 * SR)
        noise = rng.standard_normal(n)
        k = np.ones(24) / 24
        x = noise - np.convolve(noise, k, "same")              # brighter: remove the lows
        shape = np.sin(np.pi * np.clip(np.arange(n) / n, 0, 1)) ** 2
        x = x * shape * 0.35
    elif name == "ok":                    # two soft notes up: done
        n = int(0.5 * SR)
        t = np.arange(n) / SR
        x = np.sin(2 * np.pi * 880 * t) * _env(n, 0.003, 0.12)
        s = int(0.09 * SR)
        x[s:] += np.sin(2 * np.pi * 1318.5 * t[:n - s]) * _env(n - s, 0.003, 0.18)
    elif name == "low":                   # a muted low tone: the network is gone
        n = int(0.7 * SR)
        t = np.arange(n) / SR
        x = np.sin(2 * np.pi * 196 * t) * _env(n, 0.01, 0.2) + 0.4 * np.sin(2 * np.pi * 147 * t) * _env(n, 0.01, 0.25)
    elif name == "end":                   # the end card: a low swell under the glint
        n = int(2.2 * SR)
        t = np.arange(n) / SR
        x = 0.5 * np.sin(2 * np.pi * 110 * t) * _env(n, 0.08, 0.9)
        s = int(0.85 * SR)                   # the ring has closed: the star lights up
        bell = synth("chime")[: n - s, 0]
        x[s:s + len(bell)] += 0.6 * bell
    else:
        raise KeyError(name)
    x = x.astype(np.float32)
    return np.stack([x, x], 1)


@lru_cache(maxsize=16)
def load_audio(path: Path) -> np.ndarray:
    raw = subprocess.run([ffmpeg(), "-v", "error", "-i", str(path), "-ac", "2", "-ar", str(SR), "-f", "f32le", "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).reshape(-1, 2).copy()


def find_rise(x: np.ndarray, a: float, b: float) -> float:
    """Where the music gets loud (the drop) between a and b seconds."""
    win = int(0.05 * SR)
    seg = x[int(a * SR):int(b * SR), 0]
    n = len(seg) // win
    rms = np.sqrt((seg[:n * win].reshape(n, win) ** 2).mean(1) + 1e-12)
    db = 20 * np.log10(rms)
    sm = np.convolve(db, np.ones(10) / 10, "same")
    jump = sm[10:] - sm[:-10]
    i = int(np.argmax(jump)) + 10
    return a + i * 0.05


def key_sounds() -> list:
    """Soft key ticks (a few pitches so typing does not sound like a machine gun)."""
    clips = []
    for f in (1500, 1650, 1800, 1950, 2100):
        n = int(0.04 * SR)
        tt = np.arange(n) / SR
        x = (np.sin(2 * np.pi * f * tt) * _env(n, 0.0005, 0.007)).astype(np.float32)
        clips.append(np.stack([x, x], 1))
    return clips


def mix(music, start, length, sfx, music_db=-18, fade_in=0.4, fade_out=2.5):
    n = int(length * SR)
    out = np.zeros((n, 2), np.float32)
    s0 = int(start * SR)
    seg = music[max(0, s0):max(0, s0) + n]
    if s0 < 0:
        seg = np.vstack([np.zeros((-s0, 2), np.float32), seg])[:n]
    seg = seg.copy()
    rms = np.sqrt((seg ** 2).mean() + 1e-12)
    seg *= 10 ** (music_db / 20) / rms
    env = np.ones(len(seg), np.float32)
    fi, fo = int(fade_in * SR), int(fade_out * SR)
    env[:fi] = np.linspace(0, 1, fi) if fi else 1
    env[-fo:] = np.minimum(env[-fo:], np.linspace(1, 0, fo) ** 1.4)
    out[:len(seg)] += seg * env[:, None]
    keys = key_sounds()
    rng = np.random.default_rng(7)
    for t, name, gain in sfx:
        clip = keys[int(rng.integers(len(keys)))] if name == "key" else synth(name)
        peak = np.abs(clip).max() + 1e-9
        clip = clip / peak * gain * (0.8 + 0.4 * rng.random() if name == "key" else 1.0)
        i = int(t * SR)
        if i >= n or i < 0:
            continue
        m = min(len(clip), n - i)
        out[i:i + m] += clip[:m]
    peak = np.abs(out).max()
    if peak > 0.89:
        out *= 0.89 / peak
    return out


def write_wav(path: Path, x: np.ndarray) -> None:
    import wave
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())


# ---------- rendering ----------
SPECS = {   # recs: the recordings a frame needs (Stage for desktop windows, Phone for phone screens)
    "demo": dict(frame=demo_frame, audio=demo_audio, length=lambda: DEMO_LEN, recs=[D, N], aspect=(16, 9),
                 web="intro.mp4", poster=("poster.jpg", lambda: o(mk(D, "panel-work") + 4.5))),
    "tutorial": dict(frame=tut_frame, audio=tut_audio, length=lambda: TUT_LEN, recs=[SET, T], aspect=(16, 9),
                     web="tutorial.mp4", poster=("poster-tutorial.jpg", lambda: p(mk(T, "courses") + 2.0))),
    "vertical": dict(frame=vert_frame, audio=vert_audio, length=lambda: V_LEN, recs=[PD], aspect=(9, 16),
                     web="intro-phone.mp4", poster=("poster-phone.jpg", lambda: 2 * V_BAR - 0.3)),
    "phone-tutorial": dict(frame=pt_frame, audio=pt_audio, length=lambda: PT_LEN, recs=[PT], aspect=(9, 16),
                           web="tutorial-phone.mp4",
                           poster=("poster-tutorial-phone.jpg", lambda: pp(mk(PT, "courses") + 1.5))),
    "platforms": dict(frame=pl_frame, audio=pl_audio, length=pl_len, recs=[s.rec for s in filmed()], aspect=(16, 9),
                      web="platforms.mp4", poster=("poster-platforms.jpg", lambda: pl_len() - (PL_END + 0.6) * V_BAR)),
}
PHONES = {PD, PT} | {s.rec for s in SYSTEMS if s.phone}


def stages_for(name: str, ow: int, oh: int) -> dict:
    return {r: (Phone(r) if r in PHONES else Stage(r, ow, oh)) for r in SPECS[name]["recs"]}


def size_for(name: str, draft: bool) -> tuple[int, int]:
    a, b = SPECS[name]["aspect"]
    w = 1920 if a > b else 1080
    if draft:
        w //= 2
    return w, int(w * b / a) // 2 * 2


def chunk(args) -> str:
    name, draft, i0, i1, path = args
    spec = SPECS[name]
    ow, oh = size_for(name, draft)
    stage = stages_for(name, ow, oh)
    proc = subprocess.Popen([ffmpeg(), "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{ow}x{oh}",
                             "-r", str(FPS), "-i", "-", "-c:v", "libx264", "-preset", "medium",
                             "-crf", "16" if not draft else "22", "-pix_fmt", "yuv420p", path], stdin=subprocess.PIPE)
    for i in range(i0, i1):
        im = spec["frame"](i / FPS, stage, ow).convert("RGB")
        if im.size != (ow, oh):
            im = im.resize((ow, oh))
        proc.stdin.write(im.tobytes())
    proc.stdin.close()
    proc.wait()
    return path


def render(name: str, draft: bool) -> Path:
    OUT.mkdir(exist_ok=True)
    n = int(SPECS[name]["length"]() * FPS)
    workers = min(8, max(2, (os.cpu_count() or 4) - 2))       # each holds a decoder and an encoder: ~1.5 GB
    per = math.ceil(n / workers)
    tmp = OUT / f"tmp-{name}"
    tmp.mkdir(exist_ok=True)
    jobs = [(name, draft, i, min(n, i + per), str(tmp / f"c{k:03d}.mp4")) for k, i in enumerate(range(0, n, per))]
    with Pool(len(jobs)) as pool:
        parts = pool.map(chunk, jobs)
    listing = tmp / "list.txt"
    listing.write_text("".join(f"file '{Path(p).as_posix()}'\n" for p in parts), encoding="utf-8")
    wav = tmp / "audio.wav"
    write_wav(wav, SPECS[name]["audio"]())
    out = OUT / (f"{name}-draft.mp4" if draft else f"{name}-1080p.mp4")
    subprocess.run([ffmpeg(), "-y", "-v", "error", "-f", "concat", "-safe", "0", "-i", str(listing), "-i", str(wav),
                    "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-shortest", "-movflags", "+faststart", str(out)],
                   check=True)
    for f in tmp.iterdir():
        f.unlink()
    tmp.rmdir()
    print("wrote", out.name, f"{out.stat().st_size / 1e6:.1f} MB", f"{n / FPS:.1f} s", flush=True)
    return out


def sheet(name: str) -> Path:
    spec = SPECS[name]
    ow, oh = size_for(name, True)
    stage = stages_for(name, ow, oh)
    L = spec["length"]()
    times = [L * (i + 0.5) / 20 for i in range(20)]
    cols = 5 if ow > oh else 10
    thumbs = [spec["frame"](t, stage, ow).convert("RGB").resize((ow // 2, oh // 2)) for t in times]
    rows = math.ceil(len(thumbs) / cols)
    sh = Image.new("RGB", (cols * ow // 2, rows * oh // 2), (0, 0, 0))
    for i, th in enumerate(thumbs):
        ImageDraw.Draw(th).text((6, 4), f"{times[i]:.1f}s", fill=(255, 0, 0))
        sh.paste(th, ((i % cols) * ow // 2, (i // cols) * oh // 2))
    OUT.mkdir(exist_ok=True)
    path = OUT / f"{name}-sheet.png"
    sh.save(path)
    print("wrote", path.name, flush=True)
    return path


SITE = HERE.parent / "site" / "media"


def web(name: str) -> None:
    """A small copy of out/<name>-1080p.mp4 for the website, and its poster."""
    global POSTER
    POSTER = True
    spec = SPECS[name]
    src = OUT / f"{name}-1080p.mp4"
    dst = SITE / spec["web"]
    subprocess.run([ffmpeg(), "-y", "-v", "error", "-i", str(src), "-c:v", "libx264", "-preset", "slow",
                    "-crf", "26", "-maxrate", "2M", "-bufsize", "4M", "-pix_fmt", "yuv420p", "-c:a", "aac",
                    "-b:a", "128k", "-movflags", "+faststart", str(dst)], check=True)
    poster, at = spec["poster"]
    ow, oh = size_for(name, False)
    spec["frame"](at(), stages_for(name, ow, oh), ow).convert("RGB").save(SITE / poster, quality=86)
    if name == "demo":
        spec["frame"](at(), stages_for(name, ow, oh), ow).convert("RGB").save(OUT / "poster.png")
    print("site", dst.name, f"{dst.stat().st_size / 1e6:.1f} MB", poster, flush=True)


if __name__ == "__main__":
    name = sys.argv[1]
    mode = sys.argv[2] if len(sys.argv) > 2 else "sheet"
    if mode == "sheet":
        sheet(name)
    elif mode == "frame":
        t = float(sys.argv[3])
        spec = SPECS[name]
        ow, oh = size_for(name, False)
        spec["frame"](t, stages_for(name, ow, oh), ow).convert("RGB").save(OUT / f"{name}-frame.png")
    elif mode == "web":
        web(name)
    else:
        missing = [s.rec for s in SYSTEMS if s not in filmed()] if name == "platforms" else []
        if missing and mode == "final":
            sys.exit(f"not filmed yet: {', '.join(missing)}")
        render(name, draft=(mode == "draft"))
