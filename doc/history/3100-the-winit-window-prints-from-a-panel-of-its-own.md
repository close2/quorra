# 3100 — The winit window prints from a panel of its own

2026-12-20, `pdf-viewer-lane3`, branch `round-3100` stacked on `round-3095` (`92b262315`, on `main`
`efdbe3c4f`). ADR 8998 (8999 to 9005 unused); no question. Lane 3, `doc/todo/76` row 9's next item.

- **Queues** (`print_submission::Printer::queues`): CUPS-Get-Printers to `ipp://localhost:631/` for
  `printer-name` and `printer-info`, under the grant; `client-error-not-found` is no queue.
- **The panel** (`viewer_host::print_route::panel`): `Panel` lists, asks the chosen queue on a
  thread (`Route::ask_press`, the reason without "through the dialogue"), holds the losses' answer,
  and words every line the card shows; `PanelJob::of` prints Table 147's `/PrintPageRange`,
  `/NumCopies` (past `u16` said, left to the printer) and `/Duplex`. A queue that is not the press's
  is said with "this window sends it nothing", and the list stays open.
- **The window** (`viewer-ui`): `chrome::print_card` draws the lines; `bin/quorra/printer.rs` opens
  the panel on `Event::Printing` (grant from `PrintGrant::of` in `react`), runs `printing::hold`
  before the job, drives `PressPrint` with `wait(ZERO)` from `about_to_wait` and `user_event`, and
  the loop comes back at `printing::POLL` while a job runs. The card takes keys after the question
  and ahead of typing, and takes the pointer; `App::held` holds the rest while a job runs. Escape:
  closes the card (the preview stands), declines the losses' question, or stops the job with nothing
  sent. A finished job says its sentence and ends the print operation.
- **Round 3095's five send-back choices** (current page/selection, even/odd, n-up, scale,
  uncollated): no winit equivalent, since the panel has no such controls (ADR 8998).
- **Tests, no printer, no job sent**: the listing and its request, no queue, the press's route
  through to `Printing`, a no-PDF queue said then a declined losses question, Table 147's job (all
  against round 3095's loopback endpoint, now `endpoint_at` with a path per request); the card's
  cursor; a headless window whose grant opens the panel, whose arrow does not turn the page, and
  whose Escape leaves the preview.
- **Not taken**: item 2, `quorra-confined`'s spool writer. `quorra-gtk --confined` draws each
  page on the broker's side (ADR 5261), but `PressPrint` asks an in-process viewer, so the broker
  needs a spool fed by pages that cross; the confined winit window sends no `Command::Print`.
- **Docs**: row 9, todo 76's status and `state-of-play`'s print paragraph rewritten as what is.
  Ledger §12.2 (`departed`) and §14.11.5 (`implemented`) each gain a panel test, statuses unchanged.
  **Teaching**: re-read whole the page walk's stage 7, the form walk's 2, the text walk's 3 and the
  signature walk's 5; the form walk's stage 2 now names the print panel in `pressed`'s key order,
  the rest stand; all four stamped.

**Gates.** `final.sh` on the final source over `viewer-host` and its 7 reverse dependencies: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (1 620 of 1 620; audit-diff failed 0, expected 0),
rustdoc 0, conformance 0 without `records`, fuzz 0; the two stamps are equal. Then `records` alone,
on this paragraph: exit 0.
