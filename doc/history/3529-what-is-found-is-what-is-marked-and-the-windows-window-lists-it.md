# 3529 — What is found is what is marked, and the Windows window lists it

2026-12-31, `pdf-viewer-lane3`, branch `round-3529`, with 3527 merged in twice.

- **One reader of words.** The finds that are listed and the places that are marked for black out come from `viewer_core::WordsReader`, and *Whole words* and *Same capitals* count for *Black Out Every Place…*, whose line says that they did
  ([ADR 11511](../adr/11511-what-is-listed-marked-and-taken-out-is-found-by-one-function.md)). A word drawn twice on one spot is two finds and one mark.
- **A press on a find says where that find is.** The foot of the GTK and the Qt window kept the page of the search before it. Going to a find now tells the window as a step of a search does.
- **The Windows window counts the finds, lists them and has the two switches** ([ADR 11513](../adr/11513-the-finds-cross-the-c-interface-as-the-comments-do.md)). The number beside the words is the document's there too, so the sentence that counted one page is gone from `viewer_host::finding`.
  Its find bar goes on in a second line where the first is full.
- **The drive's two wrong steps are mended, and it was the steps**: `10-popup` looked for the colour of a title bar the note's box has none of, and compares the page before, with and after it now;
  `12-link` in `quorra` pressed where the link was before the tools stood above the page, and finds it by its colour as in the other two windows.

**Gates.** The seven viewer crates: 4050 run, 4050 passed. `cargo fmt`, clippy, rustdoc, the fuzz targets' check, the Windows lint and `tools/dotnet-check.sh`: exit 0. The `drive` and `finds_counted` steps in three windows, with widgets asked for their places: 122 work, 0 wrong, 3 not offered.
Counted `launch_path`: 49 figures, two outside, the two of `doc/questions/Q2949`, both below their bands. Conformance with its records passes. CI's window run 52918301436: 658 hold, one wrong, which pressed the title bar's Close instead of the find bar's; the step finds it by its id now, and no run has seen that yet.
Not run: the walks, `turn_path`, and the drive's other steps in the GTK and the Qt window.
