#!/usr/bin/env python3
"""Seed `fuzz/corpus/rich_text/` with the markup and the styles this tree's rich text tests state.

    python3 fuzz/seed_rich_text.py fuzz/corpus/rich_text

`rich_text.rs` splits its input at the first NUL byte: the rich text's XHTML before it, the CSS
declarations of a `/DS` after. The tests in `crates/pdf-model/tests/rich_text.rs` already state the
shapes the reader and the layout distinguish — a family list, a weight, a style, a size, a colour,
an alignment, margins, a line break, a vertical alignment — each as a Rust string literal, so the
seeds are those literals: every `<body ...>...</body>` as markup, and every style string written
after a `/DS (` as a style, each markup seed written alone and beside each style. No document is
read: a document that states rich text without an appearance stream is rare, and the tests are
where the grammar's every shape is written down (review 2366, Z02). Each seed is named by its
SHA-256, so a re-run adds only what is new.
"""

import hashlib
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TESTS = os.path.join(HERE, "..", "crates", "pdf-model", "tests", "rich_text.rs")
BODY = re.compile(r"<body.*?</body>", re.S)
STYLE = re.compile(r"/DS \(((?:[^()\\]|\\.)*)\)")


def unescaped(literal):
    """A Rust string literal's text, for the escapes the tests use, with a line continuation
    joined."""
    literal = re.sub(r"\\\n\s*", "", literal)
    return literal.replace('\\"', '"').replace("\\\\", "\\")


def main(argv):
    if len(argv) != 2:
        sys.exit(__doc__)
    directory = argv[1]
    os.makedirs(directory, exist_ok=True)
    with open(TESTS, encoding="utf-8") as handle:
        source = handle.read()
    markups = sorted({unescaped(found).encode() for found in BODY.findall(source)})
    styles = sorted({unescaped(found).encode() for found in STYLE.findall(source)})
    seeds = set(markups)
    seeds.update(markup + b"\0" + style for markup in markups[:8] for style in styles)
    written = 0
    for seed in seeds:
        path = os.path.join(directory, hashlib.sha256(seed).hexdigest())
        if not os.path.exists(path):
            with open(path, "wb") as handle:
                handle.write(seed)
            written += 1
    print(f"seed_rich_text.py: {len(markups)} markups and {len(styles)} styles, "
          f"{written} new seeds in {directory}")


if __name__ == "__main__":
    main(sys.argv)
