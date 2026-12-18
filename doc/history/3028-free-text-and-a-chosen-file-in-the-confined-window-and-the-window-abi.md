# 3028 — Free text and a chosen file in the confined window and the window ABI

2026-12-18, `pdf-viewer-lane3`, branch `round-3028` on `main` `7cb06f296`. ADRs 8429, 8430 (8431 to
8436 unused); no question. Lane 3, general: round 3024's Left, `t` and the attachment gesture.

- **What existed**: `Annotating` kept the whole gesture over `&dyn Answering` (ADRs 4148, 8397), and
  the pipe carried every edit and `Query::FreeTextAt`: no protocol change.
- **The confined GTK window** (ADR 8429): `t`; outside `e`'s mode every pointer event goes to the
  gesture first. `Batch::free_texts` asks `Query::FreeTextAt` after the commands at the middle of a
  rectangle just drawn, and at the pointer once the window has drawn one; `Heard` answers only the
  points asked, and a press at an unasked point waits for its answer. The editor and the chooser are
  the in-process window's, moved to `host::annotating::{free_text_editor, choose_a_file_to_attach}`.
  The file is read on this side and only its bytes cross. The page's secondary press offers the Edit
  menu's two attach entries by their labels (ADR 4147 binds no key).
- **The window ABI** (ADR 8430): `quorra_window` keeps `t` instead of handing `QUORRA_ACT_FREE_TEXT`
  back; `QUORRA_OWED_FREE_TEXT` (23, count 24) owes the editor, answered by
  `quorra_window_set_free_text`; `quorra_window_attach_chosen` reads a picker's path. Header,
  library, interop and both entry-point counts (466; signatures 448). The C# host shows a
  `ContentDialog` for the record, and an "Attach a file to a page…" button opens a `FileOpenPicker`.
- **Held by** `viewer-gtk` `confined::tests::annotating` (drawn, typed through the real dialogue,
  typed again; a carried file placed, both against an in-process viewer given the same edits) and
  `viewer-ffi` `window::annotating_tests` (the same through `Window::press`/`pointer`, a refused
  path said, a document attachment filed).
- **Trap**: under the gates' `xvfb-run -s "-screen 0 1280x1024x24"` the X server's own pointer can
  send the confined page area a leave, which sets the window's pointer to none, and a test that
  hovered and then waited for an answer timed out at two minutes (3024's resize test too).
  `confined::tests::arranging::hovered` tells the hover again; both files' hover waits use it.
- **Unverified on Windows**: the XAML, the picker and the dialogue; `dotnet-check` compiles the C#.
- **Ledger**: §12.5.6.6 and §12.5.6.15 stay `implemented`, each gaining two tests and a sentence.
- **Teaching**: the text walk's stage 3 names `t` and a carried file beside `e`; stage 5 re-read,
  unchanged; both stamped.
- **Left**: removing an attached file from the confined window and the Windows host
  (`Files::Detach`; `attaching::detachable` asks a `Viewer`); a person on Windows to see the editor
  and the picker.

**Gates.** `final.sh` (`-p viewer-gtk -p viewer-ffi`, no reverse dependencies; fuzz; dotnet), the
third run on the final source (the first two found the hover trap and the C program's owed-kind
count, 23 to 24), stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (293 of 293;
audit-diff failed 0, expected 0), rustdoc 0, conformance 100 (558 of 559: this paragraph's
placeholder), fuzz 0, dotnet 0. Conformance alone was rerun on the record after this paragraph.
