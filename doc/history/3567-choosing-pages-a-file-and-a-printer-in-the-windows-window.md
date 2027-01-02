# 3567 — Choosing pages, a file and a printer in the Windows window

2027-01-02, `pdf-viewer-lane4`, `round-3567`, on 45be8cee2, with 7e998a237 merged.

- **Pages are chosen in the Windows list** ([ADR 11755](../adr/11755-the-windows-list-makes-the-same-choice-of-pages.md)) through the eight calls of the C interface: press, Shift, Ctrl, arrows, *Choose Pages*, the count under the list, and a menu for the chosen pages.
- **A form's file field has its button** ([ADR 11756](../adr/11756-a-file-field-has-its-button-inside-its-rectangle.md)).
- **The window prints** ([ADR 11757](../adr/11757-the-windows-window-prints-the-document-as-it-stands.md)): the document as it stands, unsaved changes and layers ([ADR 11758](../adr/11758-a-print-job-is-told-which-layers-are-on.md)) with it, through `print-windows` and its confined worker ([ADR 11759](../adr/11759-the-window-lets-the-print-worker-run-in-its-container.md)). Six new calls in the C interface. No preview.
- **Steps in `tools/check-winui-window.ps1`** for all three in every look; once, two pages are printed to a printer that writes a PDF, which is then opened, and a printer that went away is said.
- The text of the snapshot release says what the window does now.

**Gates.** Here: format, clippy of `viewer-ffi`, `viewer-host` and `print-windows`, the Windows lint, the .NET check and rustdoc pass; `viewer-ffi` and `print-windows` 551 of 551; the named tests of `viewer-host` pass.
