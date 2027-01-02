#!/usr/bin/env python3
"""Copies a font under another family name, so the app finds the families
Windows has (Consolas, Segoe UI) under Wine. For local tests only.

usage: alias_font.py FAMILY OUT_FOLDER FONT...
"""
import sys
from pathlib import Path

from fontTools.ttLib import TTFont

family, folder, files = sys.argv[1], Path(sys.argv[2]), sys.argv[3:]
for file in files:
    font = TTFont(file)
    style = font["name"].getDebugName(2) or "Regular"
    full = family if style == "Regular" else f"{family} {style}"
    for record in list(font["name"].names):
        value = {1: family, 3: full, 4: full, 6: full.replace(" ", "")}.get(record.nameID)
        if value:
            font["name"].setName(value, record.nameID, record.platformID, record.platEncID, record.langID)
        elif record.nameID in (16, 17, 21, 22):
            font["name"].removeNames(record.nameID)
    font.save(folder / f"{full.replace(' ', '')}.ttf")
