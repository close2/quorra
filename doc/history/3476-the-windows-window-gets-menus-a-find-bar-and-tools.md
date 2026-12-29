# 3476 — The Windows window gets menus, Open…, Save a Copy…, a find bar and the row of tools

The window behind the C interface shows the commands the Qt and GTK windows show, from the same table.

2026-12-29, `pdf-viewer-lane6`, branch `round-3476`. The Windows part of the plain form in the plan for an editor (`doc/questions/A2948`).

- **The table over the C interface.** Rows with their words, chords, pictures, states and reasons, and Alt with its answer.
  [ADR 11172](../adr/11172-the-windows-window-shows-the-one-table-of-commands.md).
- **The menus**, with *Open…* and *Save a Copy…* by the system's dialogues. The window can be started without a document.
- **The find bar**: words, next, previous, how many on the page and which one, nothing found said plainly; F3 as elsewhere.
- **The row of tools and the bars of the tasks**, with the page's number and the size typed into.
  [ADR 11173](../adr/11173-the-row-of-tools-crosses-the-c-interface-as-places.md).
- **What the photographs of CI showed.** The row was cut at the window's right edge: the room between its places was in no width, and the row was not
  measured again when "of 1" came beside the page's field. Each place carries that room now. The size's box holds "100% · Fit Height"; both boxes say
  *Page* and *Size* while there is no document; the side panel comes with the first document, and a closed one shows no cut choice.
- **Workers of two programs started together** no longer meet in a container half made, which failed two of `print-windows`' tests on CI.
  [ADR 11174](../adr/11174-one-process-at-a-time-makes-a-container-s-profile.md).
- **Corrections.** The Windows menu map's sentence on what the window has; what `doc/state-of-play.md` says of the window.
- **Not done.** The ribbon; the list behind *Find a Command…*, which stands in the menu and says so; documents as tabs in the title bar; the row in its large form with words; a count of the whole
  document in the find bar; printing and archiving from this window, which say so; *Save a Copy…* in the Qt and GTK windows.

**Gates.** On `viewer-host` and `viewer-ffi`: every test once by itself, 1214 passed, 3 skipped. After the join with the train 1215 of 1223 passed: five of the eight red met a converter's worker built
before the join, three still called *Third-Party Notices* by its older name; built and mended, those eight and what stands beside them, 64 tests, passed. Clippy with every target and formatting exit 0,
rustdoc exit 0 before the join, the Windows lint exit 0. `tools/dotnet-check.sh` exit 0, with the mapping tests of the window's chrome.
CI's `window` job built the window and ran `tools/check-winui-window.ps1`: nine of its ten lines held, and the tenth looked for a button that the narrow window keeps behind *more*, which was the
check's fault. **What was mended after its photographs, and the check's three new lines, have not run on Windows.** `started_together` ran on a Windows 11 notebook: red on every run without the
mutex, green on every run with it; `print-windows`' own two tests have not run again.
Conformance on the joined tree: 610 of 612. One red is the stamps of teaching stages, which are read again for the whole train at once; the other a clause number in `crates/pdf-transform`, which this
round did not write. No walk was run, and what the row costs a start of this window was not measured.
