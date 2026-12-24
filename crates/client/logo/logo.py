"""Draws logo.svg, for everything that isn't the game itself: `python logo.py OUT.png` makes the picture for sharing. Needs Pillow.

It knows only what that file uses, just as `src/logo.rs` does: paths of straight lines, circles, and `use`."""
import math
import re
import sys
import xml.etree.ElementTree as Xml
from pathlib import Path

from PIL import Image, ImageDraw

# The whole drawing: its top left corner and its size.
AT, SIZE = (108, 142), (1124, 470)
HERE = Path(__file__).parent
SMOOTH = 4


def shapes(file=HERE / 'logo.svg'):
    """What the file shows, from back to front: by group, a list of (attributes, lines, how far it is moved)."""
    groups, named = {}, {}
    for group in Xml.parse(file).getroot():
        there = groups[group.get('id')] = []
        for it in group:
            moved = (0.0, 0.0)
            if it.tag.endswith('use'):
                moved = float(it.get('x')), float(it.get('y'))
                it = named[it.get('href')[1:]]
            named[it.get('id')] = it
            if it.tag.endswith('circle'):
                x, y, r = (float(it.get(k)) for k in ('cx', 'cy', 'r'))
                turn = [i / 180 * math.pi for i in range(360)]
                lines = [([(x + r * math.cos(a), y + r * math.sin(a)) for a in turn], True)]
            else:
                lines = [([tuple(map(float, p.split(','))) for p in part.rstrip('Z ').split()], 'Z' in part)
                         for part in re.findall(r'M([^M]+)', it.get('d'))]
            there.append((it.attrib, lines, moved))
    return groups


def edge(draw, points, closed, half, sharp):
    """A line along these points, with sharp or round corners."""
    n = len(points)
    for i in range(n if closed else n - 1):
        (ax, ay), (bx, by) = points[i], points[(i + 1) % n]
        far = math.hypot(bx - ax, by - ay) or 1
        x, y = (by - ay) / far * half, (ax - bx) / far * half
        draw.polygon([(ax + x, ay + y), (bx + x, by + y), (bx - x, by - y), (ax - x, ay - y)], fill=255)
        # Not at the ends of the line, where it would stick out into the next color.
        if closed or i:
            draw.ellipse((ax - half, ay - half, ax + half, ay + half), fill=255)
        if sharp and (closed or i + 2 < n):
            cx, cy = points[(i + 2) % n]
            on = math.hypot(cx - bx, cy - by) or 1
            u, v = ((bx - ax) / far, (by - ay) / far), ((cx - bx) / on, (cy - by) / on)
            side = 1 if u[0] * v[1] - u[1] * v[0] < 0 else -1
            a, b = (-u[1] * side * half, u[0] * side * half), (-v[1] * side * half, v[0] * side * half)
            k = 1 + u[0] * v[0] + u[1] * v[1]
            if k > 1e-3:
                tip = (bx + (a[0] + b[0]) / k, by + (a[1] + b[1]) / k)
                draw.polygon([(bx, by), (bx + a[0], by + a[1]), tip, (bx + b[0], by + b[1])], fill=255)


def paint(out, color, lines, room, how):
    """Only as much of the picture as the lines need, or large ones take a minute."""
    xs, ys = zip(*(p for points, _ in lines for p in points))
    left, top = int(max(min(xs) - room, 0)), int(max(min(ys) - room, 0))
    right, low = int(min(max(xs) + room + 1, out.width)), int(min(max(ys) + room + 1, out.height))
    if left >= right or top >= low:
        return
    mask = Image.new('L', (right - left, low - top))
    d = ImageDraw.Draw(mask)
    for i, (points, closed) in enumerate(lines):
        how(d, i, [(x - left, y - top) for x, y in points], closed)
    out.paste(color, (left, top), mask)


def draw(size, at, scale, groups=None, file=HERE / 'logo.svg', bolder=1.0):
    """A transparent picture. The point `at` of the drawing is its top left corner, and lines can be made bolder."""
    k = scale * SMOOTH
    out = Image.new('RGBA', (size[0] * SMOOTH, size[1] * SMOOTH))
    for name, there in shapes(file).items():
        if groups and name not in groups:
            continue
        for look, lines, moved in there:
            lines = [([((x + moved[0] - at[0]) * k, (y + moved[1] - at[1]) * k) for x, y in points], closed) for points, closed in lines]
            if look['fill'] != 'none':
                # What follows the outline of a letter are the holes in it.
                fill = lambda d, i, points, _: d.polygon(points, fill=0 if i and look.get('fill-rule') else 255)
                paint(out, look['fill'], lines, 1, fill)
            if 'stroke' in look:
                half = float(look['stroke-width']) * bolder * k / 2
                sharp = 'stroke-miterlimit' in look
                # Sharp corners reach further than the line is wide.
                paint(out, look['stroke'], lines, half * (12 if sharp else 1), lambda d, _, *line: edge(d, *line, half, sharp))
    # Without this the edges would get darker where the picture ends.
    return out.convert('RGBa').reduce(SMOOTH).convert('RGBA')


def whole(wide):
    k = wide / SIZE[0]
    return draw((wide, math.ceil(SIZE[1] * k)), AT, k)


if __name__ == '__main__':
    # So few colors fit into a palette, which is a quarter of the size.
    whole(1600).quantize(256, Image.Quantize.FASTOCTREE).save(sys.argv[1], optimize=True)
