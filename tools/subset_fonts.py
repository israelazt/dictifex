r"""Cuts the icon font down to the icons Dictifex draws (V8).

The full file lives in `crates/dictifex-platform/assets/fonts/full/` (it is not compiled into the
program); the cut one is written next to it, where `dictifex-platform` includes it:

    python tools/subset_fonts.py

It needs fontTools (`pip install fonttools`). The icons are read from `dictifex-ui/src/icons.rs`.
Saira Condensed is not cut: its licence reserves the name for the unchanged font.
"""

import re
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "crates" / "dictifex-platform" / "assets" / "fonts"
ICONS = ROOT / "crates" / "dictifex-ui" / "src" / "icons.rs"

codes = {int(m, 16) for m in re.findall(r"'[\\]u[{]([0-9a-fA-F]+)[}]'", ICONS.read_text(encoding="utf-8"))}
options = subset.Options()
options.hinting = True
options.glyph_names = False
options.notdef_outline = True
options.name_IDs = ["*"]
options.layout_features = []
font = TTFont(str(FONTS / "full" / "lucide.ttf"))
# The icons have no layout (no ligatures): the tables are dropped before they are read.
for table in ("GSUB", "GPOS", "GDEF"):
    if table in font:
        del font[table]
subsetter = subset.Subsetter(options)
subsetter.populate(unicodes=codes)
subsetter.subset(font)
font.save(str(FONTS / "lucide.ttf"))
print(f"lucide.ttf: {len(codes)} icons, {(FONTS / 'lucide.ttf').stat().st_size} bytes")
