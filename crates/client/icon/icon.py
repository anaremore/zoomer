"""Draws the icon, a pink ball with a Z on it: python icon.py OUT_DIR. Needs Pillow."""
import math, sys
from PIL import Image, ImageDraw, ImageFilter

INK, PINK, CREAM = (0x24, 0x1D, 0x3A), (0xFF, 0x1E, 0x8C), (0xFB, 0xEB, 0xCF)
S = 2048


def art(size):
    """The whole square. Small ones get a bigger ball and Z, to stay readable."""
    im = Image.new('RGBA', (S, S), INK)
    d = ImageDraw.Draw(im)
    ball, z = (930, 1.3) if size <= 24 else (890, 1.2) if size <= 48 else (810, 1.0)
    c = S / 2
    d.ellipse((c - ball, c - ball, c + ball, c + ball), fill=PINK)
    # Half its width and height, how thick its strokes are, and how far its top leans.
    w, h, t, lean = 365 * z, 420 * z, 222 * z, 130 * z
    k = t * 1.42
    points = [(-w, -h), (w, -h), (w, t - h), (k - w, h - t), (w, h - t), (w, h), (-w, h), (-w, h - t), (w - k, t - h), (-w, t - h)]
    d.polygon([(c + x - lean * y / h / 2, c + y) for x, y in points], fill=CREAM)
    return im


def draw(size):
    m = Image.new('L', (S, S))
    ImageDraw.Draw(m).rounded_rectangle((16, 16, S - 16, S - 16), 420, fill=255)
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
    draw(512).save(f'{out}/icon.png')
    *small, big = [for_mac(s) for s in (32, 64, 128, 256, 512, 1024)]
    big.save(f'{out}/icon.icns', append_images=small)
