# 8430 — The window ABI carries free text and a chosen file out

Session 3028. Status: **accepted and built**. Context: ADR 4148, ADR 4147, ADR 8398 (the window
carries `e`'s gesture out), RFC 0010 (the Windows host over `quorra_window`). Clauses: ISO 32000-2
§12.5.6.6, §12.5.6.15, §7.11.4. Held by `viewer-ffi` `window::annotating_tests`; the C# compiled by
`tools/dotnet-check.sh`.

## What was missing

`quorra_window_press` handed `QUORRA_ACT_FREE_TEXT` back, and the Windows host answered "not in
this window yet". No window entry point said what a free text annotation says or attached a file.

## The decision

- **The window keeps the gesture**, as it keeps `e`'s: `t` arms `viewer_host::Annotating`'s
  rectangle, and outside `e`'s mode `quorra_window_pointer` offers every event to it before the
  page. `QUORRA_ACT_FREE_TEXT` keeps its number and is no longer handed back by the window.
- **The editor is owed.** `QUORRA_OWED_FREE_TEXT` (23; the count is 24) carries what the annotation
  says now, after a rectangle is drawn or a press lands on one this session made; the window keeps
  which annotation, and `quorra_window_set_free_text` answers — the text, or null for an editor
  closed. `QUORRA_NO_ANSWER` where none is owed.
- **A chosen file is read by the library.** `quorra_window_attach_chosen(path, to_page)` reads the
  path a caller's picker named with `attaching::read_to_attach` — one limit and one set of sentences
  for every window — and carries it to the next press, or files it in the document.
- **The Windows host**: a `ContentDialog` with a multi-line `TextBox` for the record, and an
  "Attach a file to a page…" button beside Permissions, shown with the menu, opening a
  `FileOpenPicker`. Header, library and interop declare both entry points.

## What is unverified

The XAML window: the C# compiles against the real SDK references, but nothing here generates its
XAML, opens the picker or shows the dialogue. That is the CI `build (Windows)` job's and a person's.
