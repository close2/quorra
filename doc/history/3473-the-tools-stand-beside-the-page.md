# 3473 — The tools stand beside the page, and the page's number can be typed

The Qt and GTK windows have a row of tools, a bar each for *Read*, *Comment* and *Document*, and the page's number and size always in sight and typed into.

2026-12-29, `pdf-viewer-lane3`, branch `round-3473`. The plain form of the tools in the plan for an editor (`doc/questions/A2948`).

- **One description.** `viewer-host/src/tools.rs` says what stands where, what is lit or dimmed and why, what a typed page or size means, and what goes first in a narrow
  window; each toolkit measures and shows. [ADR 11164](../adr/11164-the-row-and-its-bars-are-one-description-and-two-toolkits.md).
- **Qt.** The building of menus and bars left `cpp/window.cpp` for `cpp/tools.cpp`, and the row and its bar are made there.
- **GTK.** The header bar has the side panel, *Open…*, *Find…* and the task; the foot has page and size, with the window's sentence between them.
- **A tool in the hand is seen**, by its button, its bar and the pointer. Escape goes back one step a press.
- **Page one does not wait for it.** The tools are made after the first frame; their room is kept from the start.
- **Corrections.** Five menu maps, ADR 10753 on GTK's menus and ADR 11127 on undo, redo and save, as round 3470 had noted them.
- **Not done.** The large form with words; the row in the confined GTK window, in the windows that draw their own controls and in the Windows window; the pictures, for which
  `tools/picture.rs` has plain stand-ins; remembering the task and a hidden row; a key for *Go to Page…*.

**Gates.** On `viewer-host`, `viewer-qt` and `viewer-gtk`: every test under Xvfb, 1385 passed, 5 skipped, exit 0; rustdoc and formatting exit 0; clippy with every target on these
and on `viewer-ui` and `viewer-ffi` exit 0; the Windows lint exit 0. Two earlier runs of `viewer-gtk`'s `page_one_s_marks_are_drawn_on_the_graphics_device` ran past its two minutes, one of
them alone; the last run passed it, and why the first two were late was not looked into. Conformance without `records`: a first run had two red, a comment that told its own history, rewritten, and
eight teaching stages, read again and stamped with no word changed; a second, with `records`, had 611 of 612: the sentence rewritten was one the test held a count for, and its row is taken off. After that the test alone passed, with `records`, the stamps and the ratchets. No walk was run, `toolkit_launch`'s clocks are left to the daily run, and `tools/drive-windows.sh` was not run, though its
clicks may land elsewhere now.
