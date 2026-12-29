# 3490 — The Windows window catches up

2026-12-29, `pdf-viewer-lane6`, `round-3490` on the second train's join. Four things the Qt, GTK and own-drawn windows had and the Windows window had not. Each was decided in `viewer-host` already; what is new is how it crosses the C interface.

- **The line above the page** with its kinds, *Hide It*, the lines behind it, *Notices*, F6 and a spoken notification, in the colours of WinUI's `InfoBar`. ADR 11272.
- **The turned view** in `quorra_viewing`; the ABI's revision is 3. Fields, marks and menus on a turned page needed nothing more. ADR 11273.
- **The panel**: an empty list is paler and says why, Enter gives the page the keyboard, rows have names for a screen reader. ADR 11274.
- **Settings** in the one file, `--as-delivered`, `--settings`, and the window's first size. ADR 11275.
- **`tools/check-winui-window.ps1`** has lines and photographs for each; every window it starts is as delivered but those the settings are about, for which this account's file is put aside and put back. The other two CI steps that start the window say `--as-delivered`. The step has 24 minutes, six more.
- **After the first run on Windows' CI**, from its photographs. A document without page labels has its pages' numbers in the list, and no name of a function stands before a person: a plain sentence does, and *Notices* has the rest (ADR 11276). An empty row goes when the page's area has another room, and *1 more* in a narrow window is checked to hold the button that found no place. A check box or radio button smaller than WinUI's glyph is drawn smaller; it was cut off.
- **A row that never went, in the Qt, GTK and Windows windows**, and in the own-drawn one for a file with an earlier revision. A document with damage or a form was still expected to have more to say after its report had found nothing, because such a report raises no event. The windows ask now whether the report is made (`Viewer::report_is_made`).
- **Left.** The Qt, GTK and own-drawn windows give an empty row back at a turn, a scroll and a zoom, but not at another size, which ADR 11214 names too. No strip of tabs in the Windows window. That a screen reader speaks the line is not checked by the script: .NET's client of UI Automation has no event for it.

**Gates.** On this worktree. `viewer-ffi`: 287 tests run, 287 passed. Clippy with every target and warnings as errors, and rustdoc, on that crate, formatting, the Windows lint and `tools/dotnet-check.sh` with the chrome tests exit 0. On a Windows machine the window with its XAML builds with
0 errors and the check script parses. The documents' tests: 612 run, 610 passed; the two were this record without this paragraph, and two teaching stages stale from the header, which were read again, found true and stamped; both then passed. Not run: the window itself, which no machine at hand can show, so the script's new
lines and photographs are unseen until Windows' CI; the other viewer crates' tests, since none of their files changed; `launch_path`, `turn_path` and every walk.

After the mends: `viewer-core` 1187 tests run, 1187 passed; `viewer-ffi` with `viewer-host` 1321 run, 1321 passed; the tests of the line, of *Notices* and of the signatures' report in `viewer-ui` and `viewer-qt` 19 of 19, and in `viewer-gtk` under a virtual screen 8 of 8. Clippy on `viewer-core`, `viewer-host`, `viewer-ffi` and `viewer-ui`, rustdoc on
the first three, formatting, the Windows lint and `tools/dotnet-check.sh` exit 0; the window builds with its XAML on a Windows machine. The documents' tests: 612 run, 611 passed; the one was seven teaching stages whose files had changed, read again, found true and stamped. Not run: the window and the script's new lines, every walk, `launch_path` and `turn_path`.
