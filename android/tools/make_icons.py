"""Launcher icons from the brand mark (assets/roomcrow.svg). Needs Pillow.

Render three PNGs of the mark first (any SVG renderer, e.g. headless Chrome):
  legacy.png  512x512  rounded square with the mark (Android 7)
  fg.png      432x432  the mark alone, transparent, inside the adaptive 66/108 safe zone
  bg.png      432x432  the dark gradient
Then, from android\\: python tools/make_icons.py <folder with the PNGs>
"""
import os
import sys
from PIL import Image

src = sys.argv[1]
DENS = {"mdpi": 1, "hdpi": 1.5, "xhdpi": 2, "xxhdpi": 3, "xxxhdpi": 4}
for name, k in DENS.items():
    out = os.path.join("res", f"mipmap-{name}")
    os.makedirs(out, exist_ok=True)
    Image.open(os.path.join(src, "legacy.png")).resize((round(48 * k),) * 2, Image.LANCZOS).save(os.path.join(out, "ic_launcher.png"))
    for layer in ("fg", "bg"):
        Image.open(os.path.join(src, f"{layer}.png")).convert("RGBA").resize((round(108 * k),) * 2, Image.LANCZOS).save(os.path.join(out, f"ic_launcher_{layer}.png"))
print("ok")
