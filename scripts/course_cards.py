"""Cuts the pictures for the cards of the events out of `--menu-part courses` at 2560x1440.

    python scripts/course_cards.py DIR
"""
import pathlib
import sys

from PIL import Image

to = pathlib.Path(__file__).parent.parent / "crates/client/src/courses"
# Which of the three places along it shows best what a course is like.
best = {"long-drive": 2, "coast-bends": 3, "rough-side": 3, "midnight-spiral": 2, "beach-boulevard": 2, "putt-palace": 1, "cut-up": 3, "quarry-drop": 3, "movie-studio": 3, "downhill": 2}
for road, place in best.items():
    picture = Image.open(pathlib.Path(sys.argv[1]) / f"{road}-{place}.png").convert("RGB")
    # The film of the course, without the map in its corner. Cut Up has none, and its page is a little shorter.
    top = 285 if road == "cut-up" else 267
    film = picture.crop((258, top, 998, top + 334)).resize((540, 244), Image.LANCZOS)
    film.quantize(192).save(to / f"{road}.png", optimize=True)
