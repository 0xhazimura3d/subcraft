#!/usr/bin/env python3
"""Patch Noto Sans Arabic vertical metrics so harakat stay on the baseline.

Usage:
    pip install "fonttools[woff]"
    python3 scripts/fix-font.py [path/to/NotoSansArabic.ttf]

With no argument, reads the bundled @fontsource Arabic subset woff2.
Writes public/fonts/NotoSansArabic-fixed.woff2 (Vite public dir).

Tune ASC_SCALE / DESC_SCALE, rerun, and restart the app:
    - Arabic sits too high -> raise ASC_SCALE
    - Arabic sits too low  -> raise DESC_SCALE
"""

import sys
from pathlib import Path
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_SOURCE = (
    ROOT
    / "node_modules/@fontsource/noto-sans-arabic/files/noto-sans-arabic-arabic-400-normal.woff2"
)
OUTPUT = ROOT / "public/fonts/NotoSansArabic-fixed.woff2"

# Starting points relative to unitsPerEm (Noto Sans Arabic ships 1.374 / -0.738)
ASC_SCALE = 1.0
DESC_SCALE = 0.5

source = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_SOURCE
if not source.is_absolute():
    source = ROOT / source

font = TTFont(source)
upm = font["head"].unitsPerEm
asc, desc = int(upm * ASC_SCALE), int(upm * DESC_SCALE)

font["hhea"].ascent, font["hhea"].descent, font["hhea"].lineGap = asc, -desc, 0
os2 = font["OS/2"]
os2.sTypoAscender, os2.sTypoDescender, os2.sTypoLineGap = asc, -desc, 0
os2.usWinAscent, os2.usWinDescent = asc, desc

OUTPUT.parent.mkdir(parents=True, exist_ok=True)
font.flavor = "woff2"
font.save(OUTPUT)
print(f"Wrote {OUTPUT} (upm={upm}, ascent={asc}, descent={desc})")
