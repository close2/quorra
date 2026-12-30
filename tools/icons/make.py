#!/usr/bin/env python3
"""Write `crates/viewer-host/src/pictures/`, the outlines of every command's picture (ADR 11128).

Run by hand, never by a build: `python3 tools/icons/make.py --family <dir>`. `<dir>` is a checkout
of the family at `COMMIT`; where it does not exist, it is cloned into, which needs the network. The
names are read from `doc/products/ribbon.md`, which states a family name, *(own)* or *(words)*
beside each command; `own.py` draws the six *(own)* ones. The family is Microsoft's Fluent UI System
Icons, under the MIT licence in the file `LICENSE` at the root of the repository at that commit.

The table holds what a window draws: the 16 (menus) and the 20 (the row, and beside words), and the
32 (above words) only for the commands the ribbon shows large. A size the family lacks is the nearest
it has, drawn to the size (ADR 11128 point 4).
"""

import argparse
import pathlib
import re
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import own  # noqa: E402  (beside this file)

REPOSITORY = "https://github.com/microsoft/fluentui-system-icons.git"
COMMIT = "acc9fdaa5aa29883ff9acf9b5c944c18d2eb7331"
ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/viewer-host/src/pictures"

# Commands the page names only in its first table, which states no family names, and which stand
# without words (ADR 11128 point 6, ADR 11188).
IN_SIGHT = [("Undo", "Arrow Undo"), ("Redo", "Arrow Redo"), ("more", "More Horizontal"),
            ("Find a Command…", "Lightbulb"),
            ("Large with Words", "Panel Top Expand"), ("Small in One Row", "Panel Top Contract"),
            # The line above the page: one for each kind it has, and *Hide It* (ADR 11213).
            ("a question", "Question Circle"), ("a warning", "Warning"), ("a hint", "Info"),
            ("a thing done", "Checkmark Circle"), ("Hide It", "Dismiss")]

# Those whose meaning turns with the direction of the language (ADR 11128 point 8).
MIRRORED = {"Back", "Forward", "Side Panel", "Undo", "Redo", "First Page", "Last Page", "Reply",
            "Next Comment"}

# Coordinates are held as whole numbers of 1/256 of a grid unit.
SCALE = 256
MOVE, LINE, CUBIC, CLOSE = 0, 1, 2, 3


def commands():
    """(label, family name or "own"/"words", shown large) for every command the page names."""
    text = (ROOT / "doc/products/ribbon.md").read_text(encoding="utf-8")
    tabs = text[text.index("## The tabs"):text.index("## Counted")]
    found = []
    for line in tabs.splitlines():
        if line.startswith("|") and not line.startswith(("|---", "| group")):
            cells = line.strip("|").split("|")
            for column, cell in enumerate(cells[1:], start=1):
                found += [(label, family, column == 1) for label, family in pairs(cell)]
    menu = tabs[tabs.index("small pictures:") + len("small pictures:"):].split("\n")[0]
    found += [(label, family, False) for label, family in pairs(menu)]
    found += [(label, family, False) for label, family in IN_SIGHT]
    return found


def pairs(cell):
    """The `Label (Family Name)` entries of one cell."""
    for piece in cell.split(")"):
        if " (" in piece:
            label, family = piece.rsplit(" (", 1)
            yield label.lstrip(", ").strip(), family.strip()


def checkout(directory, families):
    """The family's checkout at `COMMIT`, cloned sparsely if `directory` does not exist."""
    def git(*args, **kwargs):
        return subprocess.run(["git", "-C", str(directory), *args], check=True,
                              capture_output=True, text=True, **kwargs).stdout

    if not directory.exists():
        subprocess.run(["git", "clone", "--filter=blob:none", "--no-checkout", REPOSITORY,
                        str(directory)], check=True)
        git("sparse-checkout", "set", "--no-cone", "--stdin",
            input="".join(f"/assets/{name}/SVG/\n" for name in families))
        git("checkout", "--quiet", COMMIT)
    head = git("rev-parse", "HEAD").strip()
    if head != COMMIT:
        sys.exit(f"{directory} is at {head}, not {COMMIT}")


def encode(data):
    """SVG path data (absolute M, L, H, V, C, Z, which is all the family writes) as the table holds it."""
    out = []
    x = y = start_x = start_y = 0.0
    for letter, rest in re.findall(r"([A-Za-z])([^A-Za-z]*)", data):
        n = [float(v) for v in re.findall(r"-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?", rest)]
        if letter == "Z":
            out.append(CLOSE)
            x, y = start_x, start_y
            continue
        step = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6}.get(letter)
        if step is None or not n or len(n) % step:
            sys.exit(f"path command {letter!r} with {len(n)} numbers is not read")
        for i in range(0, len(n), step):
            group = n[i:i + step]
            if letter == "M" and i == 0:
                out += [MOVE, *fixed(group)]
                start_x, start_y = group
            elif letter in "ML":
                out += [LINE, *fixed(group)]
            elif letter == "H":
                group = [group[0], y]
                out += [LINE, *fixed(group)]
            elif letter == "V":
                group = [x, group[0]]
                out += [LINE, *fixed(group)]
            else:
                out += [CUBIC, *fixed(group)]
            x, y = group[-2:]
    return out


def fixed(values):
    return [round(v * SCALE) for v in values]


def family_outline(directory, family, wanted):
    """(grid, path data) of the family's picture nearest `wanted`, a list of sizes in order."""
    stem = family.lower().replace(" ", "_")
    for size in wanted:
        path = directory / "assets" / family / "SVG" / f"ic_fluent_{stem}_{size}_regular.svg"
        if path.exists():
            text = path.read_text(encoding="utf-8")
            if "fill-rule" in text or f'viewBox="0 0 {size} {size}"' not in text:
                sys.exit(f"{path}: a shape this program does not read")
            return size, "".join(re.findall(r' d="([^"]*)"', text))
    sys.exit(f"{family} has none of the sizes {wanted}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--family", required=True, type=pathlib.Path)
    directory = parser.parse_args().family
    entries = commands()
    families = sorted({f for _, f, _ in entries if f not in ("own", "words")})
    checkout(directory, families)

    outlines = {}  # static name -> (grid, ink, destructive)
    table = []
    for label, family, large in entries:
        if family == "words":
            continue
        slots = {"menu": [16, 20], "row": [20, 24], "ribbon": [32, 24, 20] if large else []}
        names = {}
        for slot, wanted in slots.items():
            if not wanted:
                continue
            if family == "own":
                grid = 24 if slot == "ribbon" else 20
                ink, red = own.DRAWINGS[label](grid)
                stem = "OWN_" + re.sub(r"[^A-Z0-9]+", "_", label.upper()).strip("_")
            else:
                grid, ink = family_outline(directory, family, wanted)
                red = ""
                stem = family.upper().replace(" ", "_")
            name = f"{stem}_{grid}"
            outlines[name] = (grid, encode(ink), encode(red))
            names[slot] = name
        table.append((label, label in MIRRORED, names))

    labels = [label for label, _, _ in table]
    if len(labels) != len(set(labels)):
        sys.exit("two commands of one name")

    head = f"// Written by `tools/icons/make.py` at the family's commit {COMMIT}; not edited by hand.\n"
    body = [head, "\nuse super::{Outline, Picture};\n"]
    body.append(f"\n/// Every command with a picture, sorted by its name.\npub(super) static TABLE: [Picture; {len(table)}] = [\n")
    for label, mirrored, names in sorted(table):
        ribbon = f"Some(&{names['ribbon']})" if "ribbon" in names else "None"
        body.append(
            f"    Picture {{ command: {label!r}, mirrored: {str(mirrored).lower()}, "
            f"menu: &{names['menu']}, row: &{names['row']}, ribbon: {ribbon} }},\n".replace("'", '"'))
    body.append("];\n")
    for name, (grid, ink, red) in sorted(outlines.items()):
        body.append(f"\nstatic {name}: Outline = Outline {{\n    grid: {grid},\n"
                    f"    ink: &[{', '.join(map(str, ink))}],\n"
                    f"    destructive: &[{', '.join(map(str, red))}],\n}};\n")
    OUT.mkdir(exist_ok=True)
    (OUT / "table.rs").write_text("".join(body), encoding="utf-8")
    words = sum(len(ink) + len(red) for _, ink, red in outlines.values())
    print(f"{len(table)} commands, {len(outlines)} outlines, {2 * words} bytes of coordinates")


if __name__ == "__main__":
    main()
