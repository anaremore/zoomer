"""Cuts the pictures for the cards of the events out of `--menu-part courses` at 2560x1440.

    python scripts/course_cards.py DIR
"""
import pathlib
import sys

from PIL import Image

to = pathlib.Path(__file__).parent.parent / "crates/client/src/courses"
for road in ["long-drive", "coast-bends", "rough-side", "midnight-spiral", "beach-boulevard", "putt-palace"]:
    picture = Image.open(pathlib.Path(sys.argv[1]) / f"{road}.png").convert("RGB")
    # The film of the course, without the map in its corner.
    film = picture.crop((256, 306, 998, 641)).resize((540, 244), Image.LANCZOS)
    film.quantize(192).save(to / f"{road}.png", optimize=True)
