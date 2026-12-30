# 3503 — The places told are the window's own

2026-12-30, `pdf-viewer-stack`, branch `round-3503`, on `6c66c5cbb`. A fault the window drive of the joined trains found.

- **The fault.** In `quorra` the page begins beneath the line above the page and beside the panel, and the places given to a screen reader were counted from
  the window's corner. The first mend added the corner to the window's position. That moves the screen places alone: `accesskit_atspi_common` answers a
  question for a place in the window from the nodes themselves and adds nothing.
- **The mend.** `App::reading` gives the reading its corner by `Reading::at` ([ADR 1516](../adr/1516-gtks-own-field-places-no-character-and-the-documents-node-is-placed-in-the-window.md)), as the GTK and Qt windows do,
  and `place_window` gives the window's true position again. The page is published anew when the corner changes, also where the page keeps its place in its
  viewport. The document's node has the viewport's size; it had the window's.
- **What comes back.** A node keeps its bounds in the viewport, so a scroll, a click and a caret asked for through the bus need no counting back.
- **What the window draws itself** is published without places, and is not moved.
- **The other windows.** GTK, its confined window and Qt state the page area's place as the toolkit gives it and publish anew when it moves. The confined
  `quorra` publishes no tree.
- **The drive** aimed at the third row of a drawn list and at a button by points measured before there was a line. In `quorra` it now counts both from the
  choice field, whose place it asks for.

**Gates.** On `6c66c5cbb` with this round's changes: format, clippy of `viewer-accessibility`, `viewer-ui`, `viewer-gtk` and `viewer-qt` with warnings as
errors, rustdoc of the first two, the Windows lint, and conformance without its `records` binary, exit 0 each; `records` alone after this paragraph, exit 0. The
tests of `viewer-accessibility`, `viewer-ui` and `viewer-gtk` ended with 100: `page_one_s_marks_are_drawn_on_the_graphics_device` of `viewer-gtk` waited past
its bound beside a release build, and passed alone. The window drive with the steps `drive` and `accessibility`: all right in `quorra` (with `combo_arrows` and
`script_triggers`) and in `quorra-gtk`; in `quorra-qt` 20, 23 and 24 are wrong by the script's own aim, as before. No walk ran.
