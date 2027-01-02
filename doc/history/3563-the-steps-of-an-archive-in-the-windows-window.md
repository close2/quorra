# 3563 — The steps of an archive in the Windows window

2027-01-02, `pdf-viewer-lane4`, `round-3563`, on f7a4af4fd.

- **The Windows window makes an archive in the three steps of the others** ([ADR 11725](../adr/11725-the-steps-of-an-archive-answer-the-chooser-s-record-in-the-windows-window.md)), from the menu, the list of commands, the tile and `--errand archive`. Its chooser of a target and a profile is gone.
  `quorra_smaller_first` is new in the C interface.
- **A loss opens its page there, as it will be and as it is now** ([ADR 11726](../adr/11726-a-page-before-and-after-takes-the-room-of-the-windows-window.md)).
- **Enter goes on in *Make Smaller…* too**, from every row; the space bar opens a share.
- **Steps in `tools/check-winui-window.ps1`**: the archive in every look and, once, its file written, shown in its folder and sent, a document that asks, the work stopped and closed over; the next errand in a window of its own; the list of every file.

- **Seen in the photographs and mended**: a page had no edge on a white dialogue, and at 200 % in the narrowest window *Choose* was broken in two, in *Make Smaller…* too.
- **Merged**: round 3560's e2c27350d. The stamps of stages 3 and 5 of `how-text-is-selected-and-copied.md` are read again against `quorra.h`.

**Gates.** Here: format, clippy of `viewer-ffi`, the Windows lint, the .NET check and rustdoc pass; `viewer-ffi` 354 of 354; the conformance package passes, its `records` test too. On GitHub the window drive ran three times.
Run 53243759920 had three lines wrong: the folder with nothing chosen in it, and two on a conversion that was over before *Stop* was pressed, for which the drive now has a longer document. Run 53250031362 had the folder's alone.
In run 53256454706, on a2186db33, all 996 lines are right; the folder's asks twice there, and the first time nothing was chosen. What came after that commit is documents only.
That run's job `test` is red by `viewer-gtk`'s `a_key_is_forgotten_once_the_keyboard_is_elsewhere`, which came with e2c27350d and is mended apart from this round.
*Send…* was seen to open Windows' sheet, which on that machine has nothing to send with. Narrator itself was not listened to: what it is given is checked, by UI Automation. The corpus walks, `launch_path` and the whole workspace's tests were not run.
