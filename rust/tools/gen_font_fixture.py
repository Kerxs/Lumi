"""Test fonts for xxt-core/src/font.rs (tests/fixtures/font/).

超星's question font maps shuffled code points (e.g. U+5C8E) to the glyphs of real characters.
Two tiny TrueType fonts with the same three glyphs on the same code points:

* named.ttf  - post table format 2: glyphs are named uni5C8E, uni5C68, uni5C84
* noname.ttf - post table format 3: no glyph names, only the cmap says which code point is which

Run with the dev venv:  .venv\\Scripts\\python rust\\tools\\gen_font_fixture.py
"""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

OUT = Path(__file__).resolve().parents[1] / "crates" / "xxt-core" / "tests" / "fixtures" / "font"
CODES = [0x5C8E, 0x5C68, 0x5C84]  # 岎 屨 岄 in the log of Kerxs/Lumi#8


def shape(i: int):
    pen = TTGlyphPen(None)
    # three different outlines: a box, a box with a notch, a triangle
    if i == 0:
        pts = [(100, 0), (100, 700), (600, 700), (600, 0)]
    elif i == 1:
        pts = [(50, 0), (50, 650), (300, 500), (550, 650), (550, 0)]
    else:
        pts = [(0, 0), (350, 800), (700, 0)]
    pen.moveTo(pts[0])
    for p in pts[1:]:
        pen.lineTo(p)
    pen.closePath()
    return pen.glyph()


def build(names: bool) -> bytes:
    order = [".notdef"] + [f"uni{c:04X}" for c in CODES]
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({c: f"uni{c:04X}" for c in CODES})
    empty = TTGlyphPen(None).glyph()
    fb.setupGlyf({".notdef": empty, **{f"uni{c:04X}": shape(i) for i, c in enumerate(CODES)}})
    fb.setupHorizontalMetrics({g: (1000, 0) for g in order})
    fb.setupHorizontalHeader(ascent=880, descent=-120)
    fb.setupNameTable({"familyName": "font-cxsecret-test", "styleName": "Regular"})
    fb.setupOS2()
    fb.setupPost(keepGlyphNames=names)
    fb.setupHead(unitsPerEm=1000)
    fb.font["head"].created = fb.font["head"].modified = 0  # reproducible bytes
    from io import BytesIO

    buf = BytesIO()
    fb.save(buf)
    return buf.getvalue()


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, keep in (("named.ttf", True), ("noname.ttf", False)):
        data = build(keep)
        (OUT / name).write_bytes(data)
        print(name, len(data), "bytes")


if __name__ == "__main__":
    main()
