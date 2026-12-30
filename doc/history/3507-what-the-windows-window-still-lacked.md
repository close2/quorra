# 3507 — What the Windows window still lacked

2026-12-30, `pdf-viewer-lane3`, branch `round-3507`, on `ebb360bb3`.

- **An undo is seen** ([ADR 11386](../adr/11386-a-value-that-changes-under-its-control-is-owed.md)). The field on the page kept its old words after *Undo* until the next thing done, because nothing told the window that a value had changed
  under its control. The C interface now compares what each control was last told to show. Committed by itself, first.
- **A place is shown without `\\?\` in front** ([ADR 11387](../adr/11387-a-place-is-shown-as-a-person-writes-it.md)), by one function every sentence of a save, a conversion, an open file and a recovered one uses.
- ***About* is typed in** ([ADR 11388](../adr/11388-about-is-typed-in-over-the-c-interface.md)). Its rows cross the C interface as three more kinds, and one call acts on a row. In Windows the line to type in stands over the row and not in it,
  because the list takes the space bar and Enter from what stands in a row.
- ***Go to Page…*** was wired already, and the two arrows stood in the row; what was missing was a row the person had hidden, which comes back now, and the sentence where the document wants no tools.
- ***Save a Clean Copy…* and *Earlier States…*** ([ADR 11389](../adr/11389-a-dialogue-that-is-a-list-crosses-as-its-words-and-one-answer.md)) are acts 43 and 44 and one dialogue in Windows. A list answered after another document took the front
  does nothing and says so.
- **The menu over a signature** needed nothing new; a test and the window's check now hold it, with what it opens.
- **In *Notices*, the wait for a signature check names its document** ([ADR 11390](../adr/11390-the-wait-for-signatures-is-an-entry-of-its-document.md)), one entry for each. Two signed files open at once made two entries nobody could tell apart, and the tests of the Qt window,
  which run beside each other, failed on it. Committed by itself, second.
- `tools/check-winui-window.ps1` asks all of this in light, dark, large text and high contrast, with a photograph of each. Its step in CI may take five minutes more.

**Gates.** With all of this round's changes: the tests of `viewer-ffi` and `viewer-host`, 1408 run, 1408 passed, 3 skipped; the Windows lint and formatting, exit 0. Clippy with every target and warnings as errors and
rustdoc over those two, and `tools/dotnet-check.sh`: exit 0, before the entry in *Notices* was changed, after which clippy ran again over `viewer-host`, `viewer-qt` and `viewer-gtk`, exit 0. The tests of the Qt window beside each other: none of six runs
passed before that change, eight of eight after it. `viewer-ui`: 439 of 439. `viewer-host`, `viewer-qt` and `viewer-gtk` under Xvfb: 1588 of 1589; the one, GTK's `page_one_s_marks_are_drawn_on_the_graphics_device`, failed alone too while
another account held the graphics device's lock, and passes on the software adapter. Conformance whole: 612 of 612 passed; after it only this sentence was changed, and `records` ran again.
Not run: the window's check, which needs a desktop of Windows and was only parsed there, `launch_path`, and every walk.
