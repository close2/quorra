# 11160 — The pictures are a table of outlines in the hosts' shared half

Status: accepted. Session 3472. Builds ADR [11128](11128-every-command-has-one-picture-from-one-family.md).

## Context

ADR 11128 chose the family and said the pictures are compiled in as outlines. This records what was built and what the building settled.

## Decision

1. **The program is `tools/icons/make.py`**, run by hand, with `tools/icons/own.py` drawing the six of this program's own. It takes the family's
   checkout at commit `acc9fdaa`, cloning it sparsely where the directory does not exist, and refuses another commit, a shape it does not read
   (a `fill-rule`, a view box other than the size, a path command beyond `M L H V C Z`) and a missing picture. The names come from
   [`ribbon.md`](../products/ribbon.md); `Undo`, `Redo` and `more`, which the page names only in its first table, are stated in the program.
2. **The table is `crates/viewer-host/src/pictures/table.rs`**, one `static` per outline as `i16` in 1/256 of a grid unit, and `picture.rs` turns
   one into a `pdf_render::Path` when it is shown. A command is looked up by its name. Two commands of one family picture share one outline.
3. **Which sizes are held.** 16 and 20 for every command; 32 only for those the ribbon shows large, because only those are ever shown at 32. A small
   command asked at 32 is its 20 drawn larger. A size the family lacks is its nearest (ADR 11128 point 4): the 20 for a 16, the 24 for a 32, and the
   20 for the two that have neither.
4. **Colour** is the caller's. The one part that is not the text's colour, *Redact…*'s bar, is a second path.
5. **Mirrored** right to left: Back, Forward, Side Panel, Undo, Redo, First Page, Last Page, Reply and Next Comment. *Order of the Tab Key* and
   *Check…* keep their left-to-right drawings, because the first has digits in it.

## Measured

About 109 KiB of coordinates, where ADR 11128 expected some tens of kilobytes; the test holds it to 128 KiB. The text of the path data in the
family's files is larger. Two of the family's 16s overshoot their square by at most 0.19 of a unit, so a window does not clip a picture to it.

## Not chosen

*A Rust crate for the program*: it would add a package to the workspace for a script run when the family changes; `Cargo.toml` excludes the
directory instead. *A 32 for every command*: a third as much again for pictures no window shows.

## Settled since

By session 3475, which put the pictures into the windows.

- **Letters.** ADR 11128's point 8 reads now as the page was built: a picture with a letter or a digit is used and never mirrored.
- **Pictures that were read wrongly** have others: *Draw* a pen with its stroke, which looked like a funnel; *Import Answers…* and *Export
  Answers…* an arrow into and out of a frame, where *Import* had *Next Field*'s; *Clear the Selection* a dashed ring with a cross, which looked
  like *Copy*; *Earlier States…* a page with a clock, where *Open Recent* is a clock; the two *Stop* a cross in a ring, which looked like
  *record*. *Sign Several…* is drawn by us, a signature over two pages, since the family's looked like *Duplicate*, and *Signature Layer* stands with
  words. The six of our own are *Sign Several…*, *Wavy Underline*, *Stamp*, *Redact…*, *Mark Every Page…* and *Remove an Attached File…*.
- **A bell over licences.** What the windows showed as *Notices* are the licences of other people's work; it is called *Third-Party Notices* now, with a
  pair of scales. The bell waits for the list of what the window has said (ADR 10759).
- **The windows** draw them: Qt and GTK at 20 beside the page and in *Find a Command…*, the windows that draw themselves at 16 in that list.
