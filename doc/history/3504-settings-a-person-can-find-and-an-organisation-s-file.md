# 3504 — Settings a person can find, and an organisation's file

2026-12-30, `pdf-viewer-lane4`, branch `round-3504`, on `689cd6a25`.

- **One dialogue** ([ADR 11346](../adr/11346-one-dialogue-holds-the-settings-and-one-the-levels-of-a-document.md)) in Qt, GTK and the own window, by Ctrl+, the menu and the search. Five pages from one
  table in `viewer_host::settings_dialogue`. What is changed holds at once and is kept; *As Delivered* puts a page back. The levels of the one document in front have a dialogue of their own (R), and the three menus
  of levels are gone. Both confined windows have the dialogue, with what they cannot do dimmed and the reason beside it.
- **Every open window hears a change** ([ADR 11347](../adr/11347-every-open-window-hears-a-setting-change.md)), by the folder of the two files. What page one does without lies in the second, `settings-more.txt`.
- **An organisation's file** ([ADR 11348](../adr/11348-an-organisation-s-file-gives-defaults-and-fixes-some.md)), `/etc/quorra/settings.txt`: defaults, and `fixed` lines for what a document may ask of the machine and whom to
  believe. A file that cannot be believed is said, and the strictest holds. `doc/questions/Q2980` asks the owner whether it may be read before page one.
- **The drive found two faults by keyboard and screen reader.** In GTK, Tab went through the list of pages and turned to each, so the rows of a page before the last could not be reached; it goes into the page now. In Qt,
  a page a screen reader chose was marked and not shown. `95-launch-menu` and `15-restrictions` of `tools/drive-windows.sh` go through the dialogue.
- **The counted read of settings** in `launch_path` reads both files that stand before page one. Its first run said nothing: the test's directory was a group's to write, and the organisation's file in it was refused as it
  should be. The second read 77 thousand instructions against a band to 39.7. The band stands and the read was made cheaper: a line is not copied, the file is asked once whether it is text, two questions to the
  system are not put twice, and a level is found without a list of all.

**Gates.** Tests of the five viewer crates: 2,238 of 2,239 passed. The one was GTK's `page_one_s_marks_are_drawn_on_the_graphics_device`, which waited its 120 s for a device that another account held; the 487 of GTK and Qt had all
passed two hours before, that one among them. After the last change to the read of settings `viewer-host` and `viewer-ffi` again: 1,386 of 1,386. Clippy over the five, rustdoc with warnings as errors, and the Windows lint: exit 0.
Conformance whole: 612 of 612. Counted `launch_path`: exit 101, on the two rows Q2949 asks
about (the first frame of `PDF20_AN001-BPC.pdf` and of `xfa_filled_imm1344e.pdf`, both below their bands); every other row is inside, the read of both files of settings at 38.8 of 36.8 to 39.7.
`tools/drive-windows.sh`: the step that changes a level in the settings works in all four windows, and so does R's dialogue in the three. In the main list the steps that save were wrong, because a first save asks where to since
ADR 11288 and the drive had not said it; that is mended on another branch. No walk was run, and nothing on a Windows machine.
