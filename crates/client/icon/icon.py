"""Draws the icon, the Z of the logo with a piece of its shard and the ball: python icon.py OUT_DIR. Needs Pillow.

Its shapes are those of `../logo/logo.svg` and `../logo/icon.svg`."""
import math, sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

sys.path.insert(0, str(Path(__file__).parent.parent / 'logo'))
import logo

INK = (0x24, 0x1A, 0x38)
S = 1024
# Where the icon is in the drawing of the logo, and how wide.
AT, WIDE = (58, 153), 480
ICON = logo.HERE / 'icon.svg'


def art(size):
    """The whole square. Small ones are simpler, to stay readable."""
    im = Image.new('RGBA', (S, S), INK)
    parts = [(('small',), ICON)] if size <= 32 else [(('shard',), ICON), (('z',), logo.HERE / 'logo.svg'), (('ball',), ICON)]
    for groups, file in parts:
        # Lines as thin as in the logo would be gone at 48.
        im.alpha_composite(logo.draw((S, S), AT, S / WIDE, groups, file, 1.5 if size <= 64 else 1.15))
    return im


def draw(size):
    m = Image.new('L', (S, S))
    ImageDraw.Draw(m).rounded_rectangle((8, 8, S - 8, S - 8), 210, fill=255)
    out = Image.new('RGBA', (S, S))
    out.paste(art(size), (0, 0), m)
    return out.resize((size, size), Image.LANCZOS)


def for_mac(size):
    """The shape of every icon there: a square of 824 with soft corners in the middle of
    1024, and a shadow under it."""
    whole, side, k = 1024, 824, 4
    # The corners are not parts of a circle but bend in slowly.
    far, n, e = 225 * k, 2.5, side * k - 1
    turn = [i / 90 * math.pi / 2 for i in range(91)]
    bend = [(far * (1 - math.cos(a) ** (2 / n)), far * (1 - math.sin(a) ** (2 / n))) for a in turn]
    points = [*bend, *[(e - x, y) for x, y in reversed(bend)], *[(e - x, e - y) for x, y in bend], *[(x, e - y) for x, y in reversed(bend)]]
    m = Image.new('L', (side * k, side * k))
    ImageDraw.Draw(m).polygon(points, fill=255)
    m = m.resize((side, side), Image.LANCZOS)
    at = (whole - side) // 2
    shadow = Image.new('L', (whole, whole))
    shadow.paste(m.point(lambda v: v * 3 // 10), (at, at + 10))
    out = Image.new('RGBA', (whole, whole))
    out.putalpha(shadow.filter(ImageFilter.GaussianBlur(10)))
    top = Image.new('RGBA', (whole, whole))
    top.paste(art(size).resize((side, side), Image.LANCZOS), (at, at), m)
    return Image.alpha_composite(out, top).resize((size, size), Image.LANCZOS)


if __name__ == '__main__':
    out = sys.argv[1]
    *small, big = [draw(s) for s in (16, 24, 32, 48, 64, 128, 256)]
    big.save(f'{out}/icon.ico', sizes=[p.size for p in (*small, big)], append_images=small)
    draw(512).save(f'{out}/icon.png', optimize=True)
    *small, big = [for_mac(s) for s in (32, 64, 128, 256, 512, 1024)]
    big.save(f'{out}/icon.icns', append_images=small)
