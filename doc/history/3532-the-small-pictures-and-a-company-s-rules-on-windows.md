# 3532 — The small pictures, and a company's rules on Windows

2026-12-31, `pdf-viewer-lane7`, branch `round-3532`, with the seventh train and its two mends, 49fcf2dde and c191fd3b7, merged in.

- **A small picture beside each line of *What I Changed*** ([ADR 11535](../adr/11535-a-small-picture-beside-each-line-of-what-i-changed.md)), in GTK, Qt, the own-drawn and the Windows window: the page as it was right after the step, drawn when its line is in sight,
  on a thread of its own, 4 MiB for a document. The keyboard's row in the own-drawn window's list was one off, and is mended.
- **A small picture of its first page beside each of the last files on the start page** ([ADR 11536](../adr/11536-the-last-files-each-with-a-small-picture-of-its-first-page.md)), kept beside the list and gone with its line. An encrypted document has none; *Do Not Remember Files* takes all away.
  The page stands before one is read.
- **An organisation's settings on Windows** ([ADR 11537](../adr/11537-on-windows-an-organisation-s-settings-are-one-key-of-its-policies.md)) are the values of `HKLM\SOFTWARE\Policies\Quorra`, in the names of the Linux file and through the same code after the reading. A fixed row in the Windows dialogue is words behind a lock and no box, and comes into sight whole with the keyboard: CI's first photograph had the sentence that says who fixed it scrolled out.
- **The ribbon's group *Look* has a picture**: a group that is one button shows the first one its tools have, where only the first tool was asked before. The hole was in the GTK and the Qt window too.
- *Accept* and *Done* on several comments without a name was found mended: the box that asks for the name holds the whole deed (`Noting::ask_for_a_name`).

Left: the tests that leave files in the temporary folder. 86 files of the viewer crates make names of their own there, which wants one shared helper and a round of its own.

**Gates.** The seven viewer crates with `windows-sandbox` and `quorra-transform`: 4236 run, 4236 passed. `cargo fmt`, clippy with `-D warnings`, rustdoc, the Windows lint and `tools/dotnet-check.sh`: exit 0. Conformance without its records: 610 of 610.
Counted `launch_path`: 49 figures, two outside, the two of `doc/questions/Q2949`, both below their bands. CI's window run 52952680274 on dc71935c7: 757 hold, 8 wrong, all of two steps of the check that c191fd3b7 mends.
Not run: the walks, `turn_path`, the clocks. The locked row and its new step have been built here and not yet seen on Windows.
