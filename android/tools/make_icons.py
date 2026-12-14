"""One-off: generate mipmap launcher PNGs (needs Pillow). Run from android\\: python tools/make_icons.py"""
import os
from PIL import Image, ImageDraw

SIZES = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
S = 512  # draw large, downscale

img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
d.rounded_rectangle((0, 0, S - 1, S - 1), radius=110, fill=(20, 26, 36, 255))
# door: arched white shape + dark inner panel + knob
d.rounded_rectangle((150, 90, 362, 430), radius=100, fill=(255, 255, 255, 255))
d.rectangle((150, 200, 362, 430), fill=(255, 255, 255, 255))
d.rounded_rectangle((185, 125, 327, 395), radius=70, fill=(20, 26, 36, 255))
d.rectangle((185, 200, 327, 395), fill=(20, 26, 36, 255))
d.ellipse((290, 270, 312, 292), fill=(255, 255, 255, 255))
# little bird (crow) silhouette in the panel
d.ellipse((215, 250, 285, 300), fill=(255, 255, 255, 255))
d.polygon([(280, 262), (305, 270), (280, 278)], fill=(255, 255, 255, 255))
d.polygon([(215, 270), (190, 300), (225, 290)], fill=(255, 255, 255, 255))

for name, px in SIZES.items():
    out = os.path.join("res", f"mipmap-{name}")
    os.makedirs(out, exist_ok=True)
    img.resize((px, px), Image.LANCZOS).save(os.path.join(out, "ic_launcher.png"))
print("ok")
