"""Cuts the pictures for the cards of the courses, which `cards.txt` takes:

    zoomer --postcards scripts/cards.txt --into DIR
    python scripts/course_cards.py DIR
"""
import pathlib
import sys

from PIL import Image

SIZE = (540, 244)
to = pathlib.Path(__file__).parent.parent / "crates/client/src/courses"
for file in sorted(pathlib.Path(sys.argv[1]).glob("*.png")):
    picture = Image.open(file).convert("RGB")
    high = picture.width * SIZE[1] // SIZE[0]
    top = (picture.height - high) // 2
    card = picture.crop((0, top, picture.width, top + high)).resize(SIZE, Image.LANCZOS)
    card.quantize(192).save(to / file.name, optimize=True)
