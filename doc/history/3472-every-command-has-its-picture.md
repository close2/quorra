# 3472 — Every command has its picture

The ribbon and the row can now draw a picture beside each command of [`ribbon.md`](../products/ribbon.md), from a table compiled into the program.

2026-12-28, `pdf-viewer-lane6`, branch `round-3472`. ADRs 11128 and 11160.

- **A program run by hand** (`tools/icons/make.py`, with `own.py`) reads the page's names and Microsoft's Fluent UI System Icons at a fixed commit and writes
  `crates/viewer-host/src/pictures/table.rs`; `viewer_host::picture` turns an entry into paths at 16, 20 or 32, mirrored where the meaning turns with the
  language. Nothing is parsed at the program's start. No window uses it yet.
- **Six drawings are ours**: *Signature Layer*, *Wavy Underline*, *Stamp*, *Redact…* (its bar in red), *Mark Every Page…*, *Remove an Attached File…*.
- **The licence** is MIT, the file `LICENSE` at the root of the family's repository at that commit; `NOTICE` section 10 carries it, and so does
  `quorra --licences`, which prints `NOTICE`.
- **The page counts** 126 pictures of the family and six commands with words alone; it names 122 and five, the rest being the same commands counted in the maps.
- **Pictures a person might read wrongly**, from looking at all of them at 16 and 32, light and dark: *Notices* is a bell, which says alerts and not
  licences; *Draw* looks like a funnel; *Next Field* and *Import Answers…* are the same arrow to a bar, and *Last Page* is near it; *Sign Several…*
  and *Duplicate* are near; *Clear the Selection* is a blank stack, near *Copy*; *Earlier States…* and *Open Recent* are clocks; the two *Stop*
  commands look like *record*; *Find the Fields* shows a triangle that reads as a warning; our *Mark Every Page…* may read as a label on a page.
  These are the family's pictures as the page names them, except the last; changing a name is a change to the page.
- **Left open**: ADR 11160's sentence about letters in pictures.

**Gates.** On a tree at `main`'s tip. `viewer-host`'s five picture tests and `viewer-ui`'s ten notice tests pass, exit 0. Clippy on `viewer-host`,
all targets, and its documentation, warnings denied, exit 0. Conformance without `records`: 609 run, 609 passed, exit 0; `records` was run alone after this
paragraph was written. Not run: the other tests of the workspace, the Windows lint and any walk; no code that existed was changed.
