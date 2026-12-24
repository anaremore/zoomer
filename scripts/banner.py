"""Makes the banner of the README from a picture of the game: banner.py PICTURE OUT.jpg

The logo stands in the open sky."""
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).parent.parent / "crates/client/logo"))
import logo

# Drawn at this size and cut to a wide strip.
WIDE, HIGH, TOP = 1600, 620, 90

picture = Image.open(sys.argv[1]).convert("RGB")
picture = picture.resize((WIDE, WIDE * picture.height // picture.width), Image.LANCZOS)
picture = picture.crop((0, TOP, WIDE, TOP + HIGH))
name = logo.whole(700)
picture.paste(name, (24, 14), name)
picture.save(sys.argv[2], quality=88, optimize=True)
