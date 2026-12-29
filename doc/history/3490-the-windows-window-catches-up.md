# 3490 — The Windows window catches up

2026-12-29, `pdf-viewer-lane6`, `round-3490` on the second train's join. Four things the Qt, GTK and own-drawn windows had and the Windows window had not. Each was decided in `viewer-host` already; what is new is how it crosses the C interface.

- **The line above the page** with its kinds, *Hide It*, the lines behind it, *Notices*, F6 and a spoken notification, in the colours of WinUI's `InfoBar`. ADR 11272.
- **The turned view** in `quorra_viewing`; the ABI's revision is 3. Fields, marks and menus on a turned page needed nothing more. ADR 11273.
- **The panel**: an empty list is paler and says why, Enter gives the page the keyboard, rows have names for a screen reader. ADR 11274.
- **Settings** in the one file, `--as-delivered`, `--settings`, and the window's first size. ADR 11275.
- **`tools/check-winui-window.ps1`** has lines and photographs for each; every window it starts is as delivered but those the settings are about, for which this account's file is put aside and put back. The other two CI steps that start the window say `--as-delivered`. The step has 24 minutes, six more.
- **Left.** No strip of tabs in the Windows window. That a screen reader speaks the line is not checked by the script: .NET's client of UI Automation has no event for it.

**Gates.** On this worktree. `viewer-ffi`: 287 tests run, 287 passed. Clippy with every target and warnings as errors, and rustdoc, on that crate, formatting, the Windows lint and `tools/dotnet-check.sh` with the chrome tests exit 0. On a Windows machine the window with its XAML builds with
0 errors and the check script parses. The documents' tests: 612 run, 610 passed; the two were this record without this paragraph, and two teaching stages stale from the header, which were read again, found true and stamped; both then passed. Not run: the window itself, which no machine at hand can show, so the script's new
lines and photographs are unseen until Windows' CI; the other viewer crates' tests, since none of their files changed; `launch_path`, `turn_path` and every walk.
