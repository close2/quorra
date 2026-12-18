# 3024 — The confined window and the window ABI hold an annotation

2026-12-17, `pdf-viewer-lane3`, branch `round-3024` on `main` `42369979e`. ADRs 8397, 8398 (8399
to 8404 unused); no question. Lane 3, general: round 3023's Left, the two hosts without `e`'s mode.

- **What 3023 left**: `viewer_host::Annotating` asked a `Viewer`, which the confined window does
  not have; the Windows host drives a `quorra_window`, which handed `ARRANGE` and `DELETE_HELD`
  back, and no ABI entry point sends `Edit::Move`, `Edit::Resize` or `Edit::Delete`.
- **One gesture** (ADR 8397): `Annotating` asks `&dyn Answering`; the in-process viewer and the
  confined window's `Heard` both answer it. `grips` tells a press on the held annotation's body or
  corner; a handle pressed and let go in place is no longer a resize.
- **The confined GTK window** (ADR 8397): `e`, Delete and Escape; while the mode is on the batch
  carries `holding`, the courier asks `Query::Annotation` at the pointer's point and of the held
  object, and `Heard` answers each only for what was asked. A press off the held annotation whose
  answer has not crossed waits for it, with its release. No `Command::Pointer` crosses in the
  mode. The outline and handles are the in-process window's chrome.
- **The window ABI and the Windows host** (ADR 8398): `quorra_window` carries `ARRANGE`,
  `DELETE_HELD` and Escape's letting go out itself and gives the pointer to the gesture in the mode;
  `quorra_window_held_annotation` reads the outline as a mark (`QUORRA_REPAINT_MARKS`). Header,
  library and interop declare it; numbering unchanged. The C# host maps `E` and `Delete`, reads the
  outline with the marks and draws it with four corner squares in the accent colour.
- **Held by** `viewer-gtk` `confined::tests::arranging` (a waiting press then a move, a delete, a
  corner resize, each against an in-process viewer given the same edit) and `viewer-ffi`
  `window::arranging_tests` (through `Window::press` and `Window::pointer`), beside `viewer-host`
  `tests/arranging.rs`, unchanged.
- **Unverified on Windows itself**: the XAML window. `tools/dotnet-check.sh` compiled the host's C#
  against the real SDK references (0 warnings, 0 errors); nothing here generates or runs its XAML.
- **Ledger**: §12.5.3 and §8.11.3.1 stay `implemented`; no row changed.
- **Left**: the confined window and the Windows host have no free text or attachment gesture (`t`,
  ADR 4148); a person on Windows to see the outline drawn.

**Gates.** `final.sh` (`-p` `viewer-host` and its seven reverse dependencies; fuzz; `dotnet-check`
added for the C#), run once, stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 100
(1 566 of 1 567; audit-diff failed 1, expected 0: `header_and_library_agree`'s second copy of the
entry-point count, 463), rustdoc 0, conformance 100 (558 of 559: this paragraph's placeholder),
fuzz 0, dotnet 0. After it the count became 464 and `header_and_library_agree` and
`unsafe_position` were rerun: 0; conformance alone was rerun on the record: 0.
