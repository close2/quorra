# 3475 — A command is found by typing what one wants

Alt+Q opens a list of every command in all four windows on this system; the pictures stand beside them; the *Contents* can be read on a dark theme.

2026-12-29, `pdf-viewer-lane3`, branch `round-3475`. ADRs 11165 to 11168; 3499, 10751, 10761, 11128, 11160 and 11164 amended.

- **The list** (ADR 11166). `viewer_host::command_search` finds and orders; Qt and GTK show a dialogue, `quorra` and `quorra-confined` a card. *Bookmarks* finds the *Contents* and says
  so, *licences* the *Third-Party Notices*. What can do nothing now is found with its reason. In `quorra`, which has no menus, attaching a file, the wavy underline and the page layouts are
  in reach again, and so is the switch for missing fonts, which that window never had.
- **The pictures** (ADR 11160, *Settled since*). The row's stand-ins are gone; Qt and GTK draw the table's outlines, *Redact*'s red part included. Eight commands have another picture, because
  theirs was read as something else. *Notices* showed licences under a bell and is called *Third-Party Notices*, with scales.
- **Bookmarks on a dark theme** (ADR 11165). Black is the theme's own colour now, and another colour moves towards white or black until its contrast is 4.5 to 1.
- **Highlighting by mouse on GNOME** is one step (ADR 11167): the button comes to the foot with the marking. Looking at it in a dark window showed that marked words could not be seen
  there, white on white paper; they are marked in black now (ADR 11168).
- **Found on the way**: in `quorra-confined` the letter `r` opened the restrictions menu unseen, and it then took every key, unless another card had been up before. It is drawn now, and
  a test holds it.
- **Left**: the field at the right of the row, the changeable row, the list in the Windows window, and a list of what the window has said (*Notices*, ADR 10759). The panel's tabs
  have no picture in the list, since the page of pictures names none for them. The window drive does not walk the list yet.

**Gates.** The five window crates' tests: 2020 run, 2018 passed, 2 failed. One was a helper of the new GTK test and is mended. The other,
`page_one_s_marks_are_drawn_on_the_graphics_device`, ran out its 120 seconds on a loaded machine and passed alone; so did two more confined GTK tests, red in the next run of that crate.
After the last change to the code `viewer-host`'s 656 library tests and 41 of `viewer-gtk`'s passed, exit 0. Clippy on the five crates, all targets, their documentation, and the
Windows lint: exit 0. The launch gate ran twice. The first run had one row outside, `opt_demo.pdf`'s `peak_anon_mib` at 6.027 against 6.000 on the loaded machine; the second had none
of its 48 figures outside, that row at 5.39. No band was moved. That gate opens no Qt or GTK window, so it does not count the row of tools: that the row comes after the first frame
rests on reading the code and on GTK's test `the_tools_are_named_in_words_and_come_after_page_one`. Conformance without `records`: 609 run, 608 passed; the one red, the teaching
stamps, passed after nine stages were read again, which needed no correction. `records` was run alone after this paragraph was written. Not run: the other tests of the workspace, and
any walk.
