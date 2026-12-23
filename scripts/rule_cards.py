"""Makes the cards of the silly rules out of the pictures that `scripts/rules.txt` asks for.

    python scripts/rule_cards.py DIR
"""
import pathlib
import sys

from PIL import Image

here = pathlib.Path(__file__).parent
to = here.parent / "crates/client/src/rules"
names = [line.split()[0] for line in (here / "rules.txt").read_text().splitlines() if line.strip() and not line.startswith("#")]
for name in names:
    picture = Image.open(pathlib.Path(sys.argv[1]) / f"{name}.png").convert("RGB").resize((800, 414), Image.LANCZOS)
    # A few colors for everything would turn a small yellow car brown. Dots between them only make the files larger.
    colors = picture.quantize(256, method=Image.Quantize.MAXCOVERAGE, kmeans=3)
    picture.quantize(palette=colors, dither=Image.Dither.NONE).save(to / f"{name}.png", optimize=True)
