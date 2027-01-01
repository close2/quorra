# 3558 — The Windows window takes errands, and every file is listed

2027-01-01, `pdf-viewer-lane4`, `round-3558`, on 220a60baf with round 3552 merged.

- **The Windows window's start page has the three tiles** ([ADR 11685](../adr/11685-an-errand-in-the-windows-window-is-a-document-never-given-a-size.md)), by mouse, key and a file dropped on one. An errand is done with no page drawn; the line at its end has *Open · Show in Folder · Send… · Next…*, *Send…* being Windows' own sheet.
  `Quorra.App.exe --errand smaller file.pdf` leads to the same place. `quorra_window_work` is new in the C interface.
- **Its steps are in `tools/check-winui-window.ps1`**, in every look. Two steps there waited for words that round 3555 had changed: the line of a smaller copy, and which button of the line is the first. They were the five lines wrong in that round's run on Windows.
- **The list of files holds every file a document carries, once a person opens it** ([ADR 11687](../adr/11687-the-list-of-files-holds-every-file-once-a-person-opens-it.md)), in GTK, Qt, `quorra` and the Windows window. It is found beside the thread that draws, and never while a document opens.
- **The words of the download** say what the Windows window does. Three things they said of it still hold, and are said in fewer words: it does not print, a form's file field has no chooser, and it draws on the processor. That its full screen was never seen working is no longer said.
- **Qt's start page fits a narrow window with large letters**: *Open…* gives way, and the words of the buttons beneath break.

**Gates.** `cargo fmt`, clippy with `-D warnings` and rustdoc over the crates this round touched, and the Windows crate's lint for its own target: clean. Their tests: 5150 of 5150. `tools/dotnet-check.sh`: clean.
On Windows (run 53129242169), the window's job: 928 lines, none wrong, in every look. That run's `test` job failed in two conformance tests, `repair_census` and the teaching stamps; both are mended in the commit after it.
`tools/drive-windows.sh --step errands`, with `pdf-difference-worker` beside the programs: `quorra` and `quorra-qt` 43 steps each, none wrong, both of `changed-since` among them.
The start without a document, instructions of the program in six seconds, three runs each in millions, before this round and after: `quorra` 353–361 and 338–344, `quorra-qt` 148 and 149; `quorra-gtk`, first start and the two after, 5013, 1174, 725 and 5016, 1161, 696. Nothing was added to it.
Not run: `launch_path`, `corpus`, `raster_golden`, `drawn_while_read`, and the tests of `pdf-archive-convert`.
