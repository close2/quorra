# 3567 — Choosing pages, a file and a printer in the Windows window

2027-01-02, `pdf-viewer-lane4`, `round-3567`, on 45be8cee2, with 7e998a237 merged.

- **Pages are chosen in the Windows list** ([ADR 11755](../adr/11755-the-windows-list-makes-the-same-choice-of-pages.md)) through the eight calls of the C interface: press, Shift, Ctrl, arrows, *Choose Pages*, the count under the list, and a menu for the chosen pages.
- **A form's file field has its button** ([ADR 11756](../adr/11756-a-file-field-has-its-button-inside-its-rectangle.md)).
- **The window prints** ([ADR 11757](../adr/11757-the-windows-window-prints-the-document-as-it-stands.md)): the document as it stands, unsaved changes and layers ([ADR 11758](../adr/11758-a-print-job-is-told-which-layers-are-on.md)) with it, through `print-windows` and its confined worker ([ADR 11759](../adr/11759-the-window-lets-the-print-worker-run-in-its-container.md)). Six new calls in the C interface. No preview.
- **Steps in `tools/check-winui-window.ps1`** for all three in every look; once, two pages are printed to a printer that writes a PDF, which is then opened, and a printer that went away is said.
- The text of the snapshot release says what the window does now.

- **Seen in the photographs and mended**: *Choose Pages* left the keyboard on the page, so Ctrl+A did not reach the list; in large text the line that says why nothing can be printed was out of sight beneath the field.
- **Read again and stamped**: the twelve stages of four walks that 7e998a237 and `quorra.h` made stale; two of them say something new.

**Gates.** Here: format, clippy of `viewer-ffi`, `viewer-host` and `print-windows`, the Windows lint, the .NET check and rustdoc pass; 550 of the 551 tests of `viewer-ffi` and `print-windows` in one run, and the last, which found a C# type written wrong, once that was mended; the named tests of `viewer-host` pass; the conformance package passes.
On GitHub run 53268887847, on b4d91727c, was green but for the teaching stamps and four lines of the window drive, the same in each of its four looks: the keyboard above, and the line under the list in a narrow window, which follows from it.
The other two were the drive's own: it named the lines of the menu otherwise than the window does, and took the page's word for a field for the box that is typed into. Two pages were printed to a printer that writes a PDF, which opened with two pages, and a printer that had gone was said.
Run 53276658857, on 0e89e35ab, has all 1065 lines of the window drive right, and its photographs were looked at. What came after that commit is documents only. That run's job `test` is red by `viewer-gtk`'s `pressed_at` test alone, which is mended apart from this round.
Narrator itself was not listened to. The corpus walks, `launch_path` and the whole workspace's tests were not run.
