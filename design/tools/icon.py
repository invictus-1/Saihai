# Packs the app icon, the Live monitor, into saihai.ico.
# Its artwork is design/project/assets/Logos/saihai-icon.svg, and saihai-icon-small.svg for 24 px and below, where
# the screen's inner border would blur. Render each to a square PNG named after its size (16.png ... 256.png),
# the small drawing for 16, 20 and 24, the big one for the rest, then:
# python design/tools/icon.py <folder of PNGs>  ->  saihai.ico
# This no longer draws anything itself: the earlier script drew the old 采 tile.
import sys
from pathlib import Path
from PIL import Image
SIZES = [16, 20, 24, 28, 32, 36, 40, 48, 64, 96, 128, 256]

if __name__ == "__main__":
    ims = [Image.open(Path(sys.argv[1]) / f"{s}.png").convert("RGBA") for s in SIZES]
    for s, im in zip(SIZES, ims): assert im.size == (s, s), f"{s}.png is {im.size}"
    out = sys.argv[2] if len(sys.argv) > 2 else "saihai.ico"
    ims[-1].save(out, sizes=[(s, s) for s in SIZES], append_images=ims[:-1], bitmap_format="png")
