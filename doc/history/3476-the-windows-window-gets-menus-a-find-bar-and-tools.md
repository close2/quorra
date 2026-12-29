# 3476 — The Windows window gets menus, Open…, Save a Copy…, a find bar and the row of tools

The window behind the C interface shows the commands the Qt and GTK windows show, from the same table.

2026-12-29, `pdf-viewer-lane6`, branch `round-3476`. The Windows part of the plain form in the plan for an editor (`doc/questions/A2948`).

- **The table over the C interface.** Rows with their words, chords, pictures, states and reasons, and Alt with its answer.
  [ADR 11172](../adr/11172-the-windows-window-shows-the-one-table-of-commands.md).
- **The menus**, with *Open…* and *Save a Copy…* by the system's dialogues. The window can be started without a document.
- **The find bar**: words, next, previous, how many on the page and which one, nothing found said plainly; F3 as elsewhere.
- **The row of tools and the bars of the tasks**, with the page's number and the size typed into.
  [ADR 11173](../adr/11173-the-row-of-tools-crosses-the-c-interface-as-places.md).
- **Corrections.** The Windows menu map's sentence on what the window has; what `doc/state-of-play.md` says of the window.
- **Not done.** The ribbon; *Find a Command…*; documents as tabs in the title bar; the row in its large form with words; a count of the whole
  document in the find bar; printing and archiving from this window, which say so; *Save a Copy…* in the Qt and GTK windows.

**Gates.** On `viewer-host` and `viewer-ffi`: every test, 1214 passed, 3 skipped, exit 0; clippy with every target, rustdoc and formatting exit 0; the Windows lint exit 0.
`tools/dotnet-check.sh` exit 0, with the mapping tests of the window's chrome. The window with its XAML was built on Windows, with the library beside it, without an error or a warning.
**It has not been seen running**: that machine was reached over the network only, where no WinUI window starts, the one before this round no more than this one. CI's `window` job has a new
step for it, `tools/check-winui-window.ps1`, which finds and presses the menus, the row and the find bar through UI Automation and keeps photographs; it has been parsed and has not passed anywhere yet.
Conformance without `records`: 608 of 609, the one red the stamps of five teaching stages, which were read again, one of them corrected, and
stamped; a second run, with `records`, had all 612. No walk was run, and what the row costs a start of this window was not measured.
