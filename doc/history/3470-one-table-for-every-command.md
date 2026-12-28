# 3470 — One table for every command, and the keys everybody knows

The menus of the Qt and GTK windows are built from one table with the names of the plan for an editor, and the chords every program of the day has work in every window.

2026-12-28, `pdf-viewer-lane3`, branch `round-3470`. The first round of source in that plan (`doc/questions/A2948`).

- **The table.** `viewer-host/src/menu.rs` and `menu/table.rs`: ten headings, the names of ADR 10753, and beside each name what the plain row, the ribbon and the search
  for a command will need. A heading with nothing under it is not shown. [ADR 11148](../adr/11148-one-table-holds-every-command-and-four-systems-its-keys.md).
- **The keys.** `viewer-host/src/keys.rs`: undo and redo, zoom, page ends, find again, present, the side panel, preferences, back and forward, details, underline. Four of
  them differ by system, and `System` says which. Alt has a table of three rows. Control D is the document's details now and no longer attaches a file.
- **The windows.** Qt has submenus, tips, separators and dimmed entries that say why; GTK has two buttons in its header and no menu bar. The confined window, the window that
  draws its own controls, the C interface and the Windows window have the keys.
- **Found on the way.** Alt with a letter was read as the letter alone, in every window, so an attempt to open a menu by its letter could act on the page.
- **Not done.** The menu as data through the C interface; Alt through it; the switch that turns letters off; F1, F11, *Delete Pages*. In `quorra` a file cannot be attached
  until the search for a command is there.

**Gates.** On `viewer-host`, `viewer-qt`, `viewer-gtk`, `viewer-ui` and `viewer-ffi`: clippy with every target exit 0; their tests under Xvfb 1979 passed, 8 skipped,
exit 0; rustdoc, formatting, the Windows lint and `tools/dotnet-check.sh` exit 0. A first run of the tests had two red, both asking that G is bound to nothing, which this
round binds. After the last edit, to one test in `viewer-host`, that crate alone again: 929 passed, 3 skipped. Conformance without `records`: 608 passed, 1 red, exit 100:
`every_answer_says_what_it_left_open`, on the wording of `A2948` in this branch's base, which main has in the form the test asks for. Its first run had two more: a clause sign the
checker could not read, taken out, and five teaching stages, read again and stamped. No walk was run, and the Windows window was compiled and not opened.
