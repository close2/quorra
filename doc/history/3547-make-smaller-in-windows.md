# 3547 — *Make Smaller…*, second of two

2027-01-01, `pdf-viewer-lane4`, `round-3547`, on 5bfc37d90.

- **The Windows window draws it** ([ADR 11591](../adr/11591-the-smaller-copy-in-the-windows-window.md)), and the check of that window goes through it in every look: the sizes, a share opened, the narrowest window; once in the light one a size
  that is typed, the copy saved and opened, the work stopped and closed over. In the first run on Windows all held but one line, which asked for the word *Stopped* of a way that was made already; the check now stops one that is being made.
  The photographs showed the keyboard's frame on the last letter of a size. It has room now.
- **The drive does the same in GTK, Qt and `quorra`**, by the keys (`made_smaller`).
- **The lost Alt and Q was the program, not the drive** ([ADR 11602](../adr/11602-a-list-of-commands-asked-for-before-the-document-is-there-stays.md)). On a page that takes long to read, `quorra` took the list of commands down as the document came, and what was typed went to the page. It stays up.
- **Where a person's wait goes** ([ADR 11601](../adr/11601-what-a-smaller-copy-packs-twice-is-packed-side-by-side.md)): packing, one stream after another. What was packed twice is packed side by side, or once. ISO 32000-2's good setting 25 s to 21, the map drawn as a picture 36 to 27, with every processor busy.
- **Qt 6.4 builds again**: the sentence that is read out went through a class of Qt 6.8.

Left: the page to compare. Two larger gains in time each need a design, which ADR 11601 names.

**Gates.** Clippy over the workspace with `-D warnings`, rustdoc of the three crates that changed, the Windows lint and `tools/dotnet-check.sh`: exit 0. `cargo nextest` over `pdf-transform`: 892 run, 892 passed; over `viewer-ui`, `viewer-qt` and `quorra-transform`:
756 run, 755 passed, and the one that needs a display passed with one. `tools/drive-windows.sh --step made_smaller` in GTK, Qt and `quorra`: 18 works, 0 wrong. The Windows run of this branch's second commit: 1 line wrong, mended since and not run again here. What a smaller copy is, old program
against new: byte for byte the same, six ways on two documents. Conformance: 613 run, 611 passed; the other two were this paragraph and the stamps of two stages, which were read whole, one given a sentence, and passed then. `launch_path` was not run: the one line on the launch path moves a small value aside.
