# Drew the old app icon, 記 on a tile, up to Zakki 1.11.0. Since 1.11.1 zakki.ico is the pocket notebook
# from the suite's icon art (design/project/assets/Logos/zakki-app-icon.svg), so don't run this to make it.
# python design/tools/icon.py <NotoSerifJP-VF.ttf>  ->  zakki.ico
import sys
from PIL import Image, ImageDraw, ImageFont
RED, DARK = (240, 116, 90), (24, 12, 9)
SIZES = [16, 20, 24, 28, 32, 36, 40, 48, 64, 96, 128, 256]

def tile(size, font, text="記", back=RED, ink=DARK, weight=None):
    k = 8 if size < 128 else 4
    n = size * k
    im = Image.new("RGBA", (n, n))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, n - 1, n - 1), n * 0.2, fill=back)
    # Small sizes get a bigger, bolder character, so its strokes stay apart from the background.
    part = (0.94 if size <= 24 else 0.88 if size <= 48 else 0.78) if len(text) == 1 else 0.45
    f = ImageFont.truetype(font, int(n * part))
    try: f.set_variation_by_axes([weight or (700 if size <= 24 else 800 if size <= 48 else 900)])
    except OSError: pass
    l, t, r, b = d.textbbox((0, 0), text, font=f)
    d.text(((n - r - l) / 2, (n - b - t) / 2), text, font=f, fill=ink)
    return im.resize((size, size), Image.LANCZOS)

if __name__ == "__main__":
    ims = [tile(s, sys.argv[1]) for s in SIZES]
    ims[-1].save("zakki.ico", sizes=[(s, s) for s in SIZES], append_images=ims[:-1], bitmap_format="png")
