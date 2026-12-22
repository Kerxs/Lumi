"""The icon as an animated SVG (no script, no external files; also plays inside <img>).

    python assets/make_icon_svg.py

One movement: the ring of light is drawn once round, starting at the upper right; only when it has
closed does the four-pointed star light up where the ends met, opening along the ring's curve while
the glow comes up.
- assets/lumi-animated.svg   loops: the star goes out, then the ring runs off the way it came, so the
                             last frame is the first one (the empty tile)
- assets/lumi-intro.svg      plays once and stays as the icon
Geometry and colours come from render_icon.py; the app's splash plays the same movement.
"""

from pathlib import Path

import numpy as np

from render_icon import CORNER, GLOW, HOT, RADIUS, RIM, RING, STAR_LONG, STAR_POWER, STAR_WIDE, TILE

HERE = Path(__file__).resolve().parent
R = RADIUS[0]
P = R * np.sqrt(0.5)
RUN, OPEN, HOLD, FOLD = 1.15, 0.60, 1.90, 0.40
EASE = "0.45 0 0.2 1"
STAY = "0 0 1 1"


def star(u: float, per_side: int = 9) -> str:
    """The star at `u` times its size, still bent with the ring (render_icon.star_outline)."""
    pts = []
    for sx, st in ((1, 1), (1, -1), (-1, -1), (-1, 1)):
        for i in range(per_side):
            k = i / per_side
            k = np.sin((k if sx == st else 1 - k) * np.pi / 2) ** 2
            s = sx * u * STAR_LONG[0] * k ** (1 / STAR_POWER[0])
            t = st * u * STAR_WIDE[0] * (1 - k) ** (1 / STAR_POWER[0])
            a = s / R - np.pi / 4
            pts.append(f"{64 + (R + t) * np.cos(a):.2f} {64 + (R + t) * np.sin(a):.2f}")
    return "M" + "L".join(pts) + "Z"


def open_size(t: float) -> float:
    """Nothing to full with a slight overshoot (0..1 in, size out)."""
    c = 1.25
    return max(0.0, 1 + (c + 1) * (t - 1) ** 3 + c * (t - 1) ** 2)


def fold_size(t: float) -> float:
    return 1 - t * t * (3 - 2 * t)


def rgb(c) -> str:
    return "#%02x%02x%02x" % tuple(c)


def build(loop: bool) -> str:
    total = RUN + OPEN + (HOLD + FOLD + RUN if loop else 0)
    ends = [RUN, RUN + OPEN, RUN + OPEN + HOLD, RUN + OPEN + HOLD + FOLD]

    def animate(attr: str, frames: list[tuple[float, str, str]]) -> str:
        """frames: (time, value, easing that leads to it)."""
        if not loop:
            frames = [f for f in frames if f[0] <= total + 1e-9]
        if frames[-1][0] < total:
            frames.append((total, frames[-1][1], STAY))
        return (f'<animate attributeName="{attr}" dur="{total:g}s" '
                f'{"repeatCount=" + chr(34) + "indefinite" + chr(34) if loop else "fill=" + chr(34) + "freeze" + chr(34)} '
                f'calcMode="spline" keyTimes="{";".join(f"{t / total:.4f}".rstrip("0").rstrip(".") or "0" for t, _, _ in frames)}" '
                f'values="{";".join(v for _, v, _ in frames)}" keySplines="{";".join(e for _, _, e in frames[1:])}"/>')

    draw = animate("stroke-dashoffset", [(0, "1.1", ""), (RUN, "0", EASE), (ends[3], "0", STAY), (ends[3] + RUN, "-1.1", EASE)])
    n = 10
    shape = [(0.0, star(0), "")] + [(RUN + OPEN * i / n, star(open_size(i / n)), STAY) for i in range(n + 1)]
    shape += [(ends[2] + FOLD * i / 6, star(fold_size(i / 6)), STAY) for i in range(7)]
    shape = animate("d", shape)

    def level(low: float, high: float) -> str:
        mid = RUN + OPEN + HOLD / 2
        return animate("opacity", [(0, f"{low}", ""), (RUN, f"{low}", STAY), (ends[1], f"{high}", "0.3 0 0.3 1"),
                                   (mid, f"{high * 0.86:.3f}", "0.4 0 0.6 1"), (ends[2], f"{high}", "0.4 0 0.6 1"),
                                   (ends[3], f"{low}", EASE), (ends[3] + RUN, f"{low}", STAY)])

    circle = f'M{64 + P:.3f} {64 - P:.3f}A{R:g} {R:g} 0 1 1 {64 - P:.3f} {64 + P:.3f}A{R:g} {R:g} 0 1 1 {64 + P:.3f} {64 - P:.3f}'
    along = f'gradientUnits="userSpaceOnUse" x1="{64 - P:.2f}" y1="{64 + P:.2f}" x2="{64 + P:.2f}" y2="{64 - P:.2f}"'

    def stops(colours, alphas=(1, 1, 1)):
        return "".join(f'<stop offset="{i / 2:g}" stop-color="{rgb(c)}" stop-opacity="{a:g}"/>'
                       for i, (c, a) in enumerate(zip(colours, alphas)))

    def ring(width, blur, paint):
        return (f'<path d="{circle}" fill="none" stroke="url(#{paint})" stroke-width="{width:g}" pathLength="1" '
                f'stroke-dasharray="1 1.2" filter="url(#{blur})">{draw}</path>')

    def blur(name, sigma):
        return (f'<filter id="{name}" filterUnits="userSpaceOnUse" x="-20" y="-20" width="168" height="168" '
                f'color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="{sigma:g}"/></filter>')

    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" role="img" aria-label="Lumi 课光">
<defs>
<clipPath id="tile"><rect width="128" height="128" rx="{CORNER:g}"/></clipPath>
<radialGradient id="back" gradientUnits="userSpaceOnUse" cx="84" cy="44" r="120">{stops(TILE)}</radialGradient>
<linearGradient id="rim" x1="0" y1="1" x2="1" y2="0"><stop stop-color="{rgb(RIM[0])}"/><stop offset="1" stop-color="{rgb(RIM[1])}"/></linearGradient>
<linearGradient id="far" {along}>{stops(GLOW, (.12, .22, .46))}</linearGradient>
<linearGradient id="near" {along}>{stops(GLOW, (.28, .44, .56))}</linearGradient>
<linearGradient id="line" {along}>{stops(RING, (.68, .92, 1))}</linearGradient>
<radialGradient id="halo"><stop stop-color="{rgb(HOT)}" stop-opacity=".55"/><stop offset=".25" stop-color="{rgb(HOT)}" stop-opacity=".25"/><stop offset=".55" stop-color="{rgb(GLOW[2])}" stop-opacity=".10"/><stop offset="1" stop-color="{rgb(GLOW[2])}" stop-opacity="0"/></radialGradient>
{blur("b12", 11)}{blur("b5", 4.6)}{blur("b2", 1.6)}{blur("b3", 3.2)}{blur("b1", 0.6)}
</defs>
<g clip-path="url(#tile)">
<rect width="128" height="128" fill="url(#back)"/>
<g>{level(.35, 1)}{ring(26, "b12", "far")}{ring(8, "b5", "near")}</g>
{ring(4.8, "b2", "line")}
<g>
<circle cx="{64 + P:.2f}" cy="{64 - P:.2f}" r="40" fill="url(#halo)">{level(0, 1)}</circle>
<path d="{star(1)}" fill="{rgb(HOT)}" opacity=".8" filter="url(#b3)">{shape}</path>
<path d="{star(1)}" fill="#fff" filter="url(#b1)">{shape}</path>
</g>
</g>
<rect x=".5" y=".5" width="127" height="127" rx="{CORNER - 0.5:g}" fill="none" stroke="url(#rim)"/>
</svg>
'''


def main() -> None:
    for name, loop in (("lumi-animated.svg", True), ("lumi-intro.svg", False)):
        text = build(loop)
        (HERE / name).write_text(text, encoding="utf-8", newline="\n")
        print(name, len(text.encode()), "bytes")


if __name__ == "__main__":
    main()
