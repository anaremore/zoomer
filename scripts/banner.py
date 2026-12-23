"""Makes the banner of the README from a picture of the game: banner.py PICTURE OUT.jpg

The name is the logo, and below it is what the game is about."""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).parent.parent / "crates/client/logo"))
import logo

INK, CREAM = (36, 28, 59), (250, 235, 207)
FONT = Path(__file__).parent.parent / "crates/client/src/fonts/Kanit-BoldItalic.ttf"
# Drawn at this size and cut to a wide strip.
WIDE, HIGH, TOP = 1600, 620, 90

picture = Image.open(sys.argv[1]).convert("RGB")
picture = picture.resize((WIDE, WIDE * picture.height // picture.width), Image.LANCZOS)
picture = picture.crop((0, TOP, WIDE, TOP + HIGH))
draw = ImageDraw.Draw(picture)


def write(at, text, size, color, shadow):
    font = ImageFont.truetype(str(FONT), size)
    x, y = at
    draw.text((x + shadow, y + shadow), text, font=font, fill=INK, anchor="ls")
    draw.text(at, text, font=font, fill=color, anchor="ls")
    return x + draw.textlength(text, font=font)


name = logo.whole(700)
picture.paste(name, (24, 14), name)
write((62, 352), "The car is the club.", 46, CREAM, 4)
picture.save(sys.argv[2], quality=88, optimize=True)
