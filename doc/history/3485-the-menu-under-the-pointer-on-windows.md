# 3485 — The menu under the pointer on Windows

2026-12-29, `pdf-viewer-lane6`, `round-3485` on 3481's ribbon joined with 3482's right click. The fourth window of ADR 10755.

- **The menu crosses the C interface** as places in the one table, seven functions; the library keeps the open menu, so that a line is about the thing it was opened at. ADR 11232.
- **In the window**: small pictures at marked words, a plain menu elsewhere, our lines beneath WinUI's own in a field. Right button, menu key, Shift+F10, and a long press of a finger or a pen, whose press on
  the page now waits as in GTK and Qt. *Follow the Link* stands in *Go* and in the ribbon.
- **The size's field keeps half typed words** by the page field's rule, one type for both. For that it is a text box with a list beside it and no longer an editable `ComboBox`. ADR 11233.
- **`tools/check-winui-window.ps1`** makes its own document and tries the menus on the page, marked words, a comment, a link and in a field, by mouse, keys and finger, and at the window's edge, with
  photographs in each look. The CI step has four minutes more.
- **After the first photographs**: the menu stands beneath the marked line and not over it, has no idle "…" and breaks no word in large text; the fields keep the look of paper in the dark look and have an
  edge all round; the title bar follows the look; the check waits for the list of sizes. ADR 11234.
- **Left.** The Windows window has no strip of tabs, so the tab's menu is there behind the interface and cannot be seen. The text of an open note has WinUI's own menu.

**Gates.** On this worktree. `viewer-ffi`: 276 tests run, 276 passed; `viewer-host`: 988 run, 988 passed, 3 skipped. Clippy with every target and warnings as errors, and rustdoc, on those two, formatting,
the Windows lint and `tools/dotnet-check.sh` with the chrome tests exit 0; `viewer-gtk`, `viewer-qt` and `viewer-ui` compile with every target. On a Windows machine the window with its XAML builds with 0
errors and the check script parses. The documents' tests: 612 run, 610 passed; the two were this record without this paragraph, and five teaching stages stale from the join and this round, which were read
again, one of them corrected, and stamped; both then passed. Not run: the window itself, which no machine at hand can show, so the script's lines and its photographs are unseen; `launch_path` and `turn_path`. The Windows CI then held every line of the
script but one, the list of sizes read too early. After the changes that followed: `tools/dotnet-check.sh` exit 0, the window builds with 0 errors and the script parses there; the documents' tests: 612 run, 612 passed.
