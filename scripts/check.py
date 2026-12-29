"""Checks what a change can have broken, and says only what is wrong.

    python scripts/check.py             # what changed since main, saved or not
    python scripts/check.py all         # everything, before a merge
    python scripts/check.py --accept    # the pictures of the last run are right from now on

The tests of every crate that changed or uses one that did, then every menu if the game is among them.
Of the menus it shows only what differs from the accepted pictures: before on the left, after on the right.
Everything it writes is in the folder "check" of .git, which all worktrees share and nobody can commit.
Needs Python with Pillow. It runs so gently that nobody who plays on the same computer notices.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
PARTS = ["solo", "pages", "ends,today,tuning,wheel", "cut-up,getaway", "party,six", "downhill,signal,putt", "courses"]
MATCHES = "net::tests::"
# How far a color has to be off, of 255, and how many of the points of a picture, to count as another one.
FAR, MANY = 24, 0.0005
ROWS = 6
WIDE = 760


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout


def gently(command, log, **more):
    """Runs it with the lowest priority, with all that it says in `log`."""
    if os.name == "nt":
        more["creationflags"] = subprocess.IDLE_PRIORITY_CLASS
    else:
        command = ["nice", "-n", "19", *command]
    return subprocess.Popen([str(c) for c in command], stdout=log, stderr=subprocess.STDOUT, **more)


def changed():
    since = git("merge-base", "HEAD", "origin/main").strip()
    names = git("diff", "--name-only", since) + git("ls-files", "--others", "--exclude-standard")
    return sorted(set(names.split("\n")) - {""})


def crates():
    """The folder of each crate, and which of ours it needs."""
    known = json.loads(subprocess.run(
        ["cargo", "metadata", "--no-deps", "--locked", "--format-version", "1"],
        cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout)["packages"]
    names = {p["name"] for p in known}
    folders = {Path(p["manifest_path"]).parent.relative_to(ROOT).as_posix(): p["name"] for p in known}
    return folders, {p["name"]: {d["name"] for d in p["dependencies"]} & names for p in known}


def touched(files):
    folders, needs = crates()
    # The lockfile, the settings of the workspace and what is built into the game from elsewhere.
    if any("/" not in f and f.startswith("Cargo") or f.startswith((".cargo/", "music/")) for f in files):
        return set(needs)
    hit = {name for folder, name in folders.items() if any(f.startswith(folder + "/") for f in files)}
    while more := {n for n, uses in needs.items() if uses & hit} - hit:
        hit |= more
    return hit


def test(names, out):
    log = out / "tests.log"
    command = ["cargo", "test", "--locked", "--no-fail-fast"]
    crates = [a for n in sorted(names) for a in ("-p", n)]
    # Whole matches run against the clock, so they get the computer to themselves, after all the others.
    runs = [[*command, *crates, "--", "--skip", MATCHES]]
    if "zoomer" in names:
        runs.append([*command, "-p", "zoomer", MATCHES])
    with open(log, "w", encoding="utf-8") as to:
        # Each of them runs, also after one that failed.
        codes = [gently(run, to, cwd=ROOT).wait() for run in runs]
    text = log.read_text(encoding="utf-8", errors="replace")
    passed = sum(int(n) for n in re.findall(r"^test result: .*? (\d+) passed", text, re.M))
    if not any(codes):
        print(f"ok    {passed} tests")
        return True
    if errors := re.findall(r"^error(?:\[\w+\])?: .*(?:\n .*){0,6}", text, re.M):
        # The last ones only say that there were some.
        print("\n".join(e for e in errors[:5] if "could not compile" not in e and "test failed" not in e))
    # What the tests that failed said themselves.
    for said in re.findall(r"^---- .* stdout ----\n(?:(?!----|failures:).*\n){0,12}", text, re.M):
        print(said.strip())
    print(f"FAIL  tests, {passed} passed. All of it: {log}")
    return False


def build(out):
    log = out / "build.log"
    with open(log, "w", encoding="utf-8") as to:
        # One reader is enough, as both go to the same file.
        code = gently(["cargo", "build", "--locked", "-p", "zoomer", "--message-format=json-render-diagnostics"], to, cwd=ROOT).wait()
    lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
    if code:
        print("\n".join([l for l in lines if not l.startswith("{")][-40:]))
        print("FAIL  the game doesn't build")
        return None
    made = [json.loads(l) for l in lines if l.startswith('{"reason":"compiler-artifact"')]
    exe = Path(next(m["executable"] for m in reversed(made) if m.get("executable") and m["target"]["name"] == "zoomer"))
    # A copy, so that the next build doesn't have to wait for this one to end.
    copy = out / f"walk{exe.suffix}"
    shutil.copy2(exe, copy)
    return copy


def walk(exe, out):
    new = out / "new"
    shutil.rmtree(new, ignore_errors=True)
    new.mkdir()
    runs = []
    for part in PARTS:
        log = open(out / f"walk-{part.replace(',', '-')}.log", "w", encoding="utf-8")
        command = [exe, "--offscreen", "--size", "1280x720", "--menu-shots", new, "--menu-part", part]
        runs.append((part, gently(command, log, cwd=ROOT / "crates/client"), log))
    good, passed = True, 0
    for part, run, log in runs:
        code = run.wait()
        log.close()
        text = Path(log.name).read_text(encoding="utf-8", errors="replace")
        passed += len(re.findall(r"^ok ", text, re.M))
        for wrong in re.findall(r"^FAIL.*(?:\n {6}.*)?", text, re.M):
            print(wrong)
        if code or "Menu walk finished with 0 failures" not in text:
            print(f"FAIL  the menus, part {part}. All of it: {log.name}")
            good = False
    if good:
        print(f"ok    {passed} steps through the menus")
    return good


def difference(old, new):
    """Where two pictures differ, or nothing if one can't tell."""
    if old.size != new.size:
        return (0, 0, *new.size)
    r, g, b = ImageChops.difference(old, new).split()
    far = ImageChops.lighter(ImageChops.lighter(r, g), b).point(lambda v: 255 if v > FAR else 0)
    if far.histogram()[255] < MANY * new.width * new.height:
        return None
    return far.getbbox()


def compare(out):
    """Makes sheets of the pictures that aren't what was accepted."""
    for old in out.glob("changed-*.png"):
        old.unlink()
    accepted = out / "accepted"
    if not accepted.is_dir():
        print(f"note  no accepted pictures yet. If those in {out / 'new'} are right: python scripts/check.py --accept")
        return
    names = {p.name for p in (out / "new").glob("*.png")}
    before = {p.name for p in accepted.glob("*.png")}
    differ = []
    for name in sorted(names & before):
        old, new = (Image.open(folder / name).convert("RGB") for folder in (accepted, out / "new"))
        if box := difference(old, new):
            differ.append((name, old, new, box))
    for title, some in (("new", names - before), ("gone", before - names)):
        if some:
            print(f"note  {title}: {', '.join(sorted(some))}")
    if not differ:
        print(f"ok    {len(names & before)} pictures as before")
        return
    print(f"look  {len(differ)} of {len(names & before)} pictures changed: {', '.join(n[:-4] for n, *_ in differ)}")
    for at in range(0, len(differ), ROWS):
        some = differ[at:at + ROWS]
        tall = [round(WIDE * new.height / new.width) + 26 for _, _, new, _ in some]
        sheet = Image.new("RGB", (2 * WIDE + 10, sum(tall)), (30, 30, 34))
        draw, y = ImageDraw.Draw(sheet), 0
        for (name, old, new, box), high in zip(some, tall):
            draw.text((6, y + 6), name, fill=(255, 255, 255))
            for x, picture in ((0, old), (WIDE + 10, new)):
                sheet.paste(picture.resize((WIDE, high - 26)), (x, y + 26))
            scale = WIDE / new.width
            left, top, right, bottom = (v * scale for v in box)
            draw.rectangle((WIDE + 7 + left, y + 23 + top, WIDE + 13 + right, y + 29 + bottom), outline=(255, 40, 200), width=2)
            y += high
        path = out / f"changed-{at // ROWS + 1}.png"
        sheet.save(path)
        print(f"      {path}")


def accept(out):
    new, accepted = out / "new", out / "accepted"
    if not any(new.glob("*.png")):
        sys.exit("There are no pictures of a last run.")
    shutil.rmtree(accepted, ignore_errors=True)
    shutil.copytree(new, accepted)
    print(f"{len(list(accepted.glob('*.png')))} pictures accepted")


def main():
    out = Path(git("rev-parse", "--path-format=absolute", "--git-common-dir").strip()) / "check"
    out.mkdir(exist_ok=True)
    wish = sys.argv[1:]
    if wish == ["--accept"]:
        return accept(out)
    if wish not in ([], ["all"]):
        sys.exit(__doc__)
    began = time.time()
    names = set(crates()[1]) if wish else touched(changed())
    if not names:
        print("ok    nothing changed that could break")
        return None
    good = test(names, out)
    if good and "zoomer" in names:
        exe = build(out)
        good = exe is not None and walk(exe, out)
        # Also after a failure, as a picture often tells why.
        if exe:
            compare(out)
    print(f"{'ok  ' if good else 'FAIL'}  {', '.join(sorted(names))}, in {(time.time() - began) / 60:.0f} minutes")
    return 0 if good else 1


if __name__ == "__main__":
    sys.exit(main())
