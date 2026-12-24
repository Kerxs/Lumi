"""Icon font for the desktop app on Linux and macOS: the Fluent UI System Icons it uses (MIT, Microsoft), placed
at the Segoe Fluent Icons code points the interface already uses (`ui/theme.slint` → `Icons`).
Windows keeps the system's Segoe Fluent Icons; that font may not be shipped, so the others get this one.

    python assets/make_linux_icons.py <FluentSystemIcons-Regular.ttf> <FluentSystemIcons-Regular.json>

Source: github.com/microsoft/fluentui-system-icons, fonts/ (commit e4d15ea). Writes
rust/crates/xxt-desktop/ui/assets/lumi-icons.ttf. A new glyph in the interface (`Icons`,
`fields.rs`, `schema.json`): add it to MAP; the test `every_icon_is_in_the_built_in_font` finds what is missing.
"""
import json
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

# Segoe code point -> Fluent icon name (20 px regular)
MAP = {
    0xE768: "play", 0xE769: "pause", 0xE71A: "stop", 0xE713: "settings", 0xE80F: "home",
    0xE82D: "book", 0xE8A5: "document_text", 0xE73E: "checkmark", 0xE916: "clock",
    0xE72C: "arrow_clockwise", 0xE721: "search", 0xE7BA: "warning", 0xE946: "info",
    0xE8BB: "dismiss", 0xE921: "subtract", 0xE738: "subtract", 0xE922: "maximize",
    0xE923: "square_multiple", 0xE8B7: "folder", 0xE70F: "edit", 0xE74D: "delete",
    0xE70E: "chevron_up", 0xE70D: "chevron_down", 0xE76C: "chevron_right", 0xE8C8: "copy",
    0xE76B: "chevron_left", 0xE710: "add", 0xE7B3: "eye", 0xED1A: "eye_off", 0xE71B: "link",
    0xE716: "people", 0xEA37: "list", 0xE9F9: "document_bullet_list", 0xE714: "video",
    0xE9D5: "clipboard_task_list_ltr", 0xE99A: "bot", 0xEA8F: "alert", 0xEA18: "shield",
    0xE790: "color", 0xE896: "arrow_download", 0xE734: "star", 0xF0E2: "grid", 0xE8A9: "square",
    0xE945: "sparkle", 0xE83E: "plug_connected", 0xE8EE: "arrow_repeat_all",
    0xE77B: "person", 0xE9F5: "settings_cog_multiple", 0xE8EF: "calculator", 0xE72E: "lock_closed",
}
FAMILY = "Lumi Icons"
OUT = Path(__file__).resolve().parent.parent / "rust/crates/xxt-desktop/ui/assets/lumi-icons.ttf"


def main(ttf: str, names: str) -> None:
    codes = json.loads(Path(names).read_text(encoding="utf-8"))
    src = {seg: codes[f"ic_fluent_{n}_20_regular"] for seg, n in MAP.items()}
    font = TTFont(ttf)
    cmap = font.getBestCmap()
    glyph = {seg: cmap[cp] for seg, cp in src.items()}
    opts = subset.Options()
    opts.layout_features = []
    opts.name_IDs = []
    opts.notdef_outline = True
    sub = subset.Subsetter(opts)
    sub.populate(glyphs=sorted(set(glyph.values())))
    sub.subset(font)
    for table in font["cmap"].tables:
        table.cmap = dict(glyph)
    name = font["name"]
    name.names = []
    for nid, text in {1: FAMILY, 2: "Regular", 3: FAMILY, 4: FAMILY, 6: "LumiIcons-Regular",
                      0: "Copyright (c) 2020 Microsoft Corporation (Fluent UI System Icons, MIT)"}.items():
        name.setName(text, nid, 3, 1, 0x409)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    font.save(OUT)
    print(f"{OUT.name}: {len(glyph)} code points, {OUT.stat().st_size} bytes")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
