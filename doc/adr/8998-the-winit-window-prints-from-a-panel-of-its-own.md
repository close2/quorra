# 8998 — The winit window prints from a panel of its own, on the press's route alone

Session 3100. Status: **accepted, built** (`viewer-host`'s `print_route/panel.rs`: `Panel`,
`PanelJob`; `print_route.rs`: `Route::ask_press`; `print_submission.rs`: `Printer::queues`, `Queue`;
`viewer-ui`'s `chrome/print.rs` and `bin/quorra/printer.rs`). `doc/todo/76` row 9's next item.
Context: RFC 0009 section 2.12, ADRs 1180, 4337, 4351, 4797, 8958; ISO 32000-2 §12.2 (Table 147),
§14.11.5.

## The question

ADR 8958 let GTK and Qt send the press's spool to a CUPS queue their dialogue chose. The winit window
has no toolkit and no dialogue: since ADR 1180 its print key showed what would print and said it had
no printer. RFC 0009 section 2.12 recommends a panel of its own over the same IPP submission. Which
queues does it offer, what does it print, what does it do with a queue that is not the press's, and
how does it run without holding a frame?

## The decision

- **The queues are this machine's CUPS's own list.** `Printer::queues` sends CUPS-Get-Printers to
  `ipp://localhost:631/` for `printer-name` and `printer-info` alone, under the core's grant;
  `client-error-not-found`, which CUPS answers with no queue, is the empty list. The panel offers
  each by name with its description, and a queue is asked what it takes at the address
  `cups_queue` already makes.
- **The press's route, or nothing sent, said.** GTK and Qt keep a queue that is not the press's on
  their RGB path. This window has no such path, so `Route::ask_press` gives the reason without
  ADR 8958's "so it prints through the dialogue", the card says the reason and that nothing is sent,
  and the list stays open for another queue. Sending RGB pages over IPP instead would be a second
  route with its own fidelity question, which nothing has asked for.
- **The job is the document's print preferences.** No controls, so `PanelJob::of` prints §12.2
  Table 147's `/PrintPageRange` (one-based), `/NumCopies` where RFC 8011's `copies` can carry it
  (more than 65 535 is said, and the printer's default stands) and `/Duplex` as `sides`, each page
  at its own size (ADR 3910). The card says which.
- **Round 3095's five send-back choices have no winit equivalent.** Current page or selection, even
  or odd, n-up, a scale and uncollated copies are controls this panel does not have, so none of them
  can send its job anywhere but the press. They are left out, not translated.
- **The losses and the grant as every route has them.** The job's pages are held at the reader's
  `--print-losses=` by `printing::hold` before anything is drawn (ADRs 4337, 4797): *ask* is put on
  the card (Enter prints, Escape declines and says so), *refuse* is said. Nothing reaches CUPS
  before `Event::Printing`; the grant is taken from that event in `react`, the only place one is
  made.
- **Nothing waits on the loop.** Listing and asking each run on a named thread that wakes the loop
  through its `EventLoopProxy`; `Panel::look` uses `try_recv` alone. The job is ADR 8958's
  `PressPrint`, looked at with `wait(Duration::ZERO)` from `about_to_wait` and from `user_event`, with
  the loop brought back at `printing::POLL` while a job runs, since its threads wake nobody.
- **Modal while up, held while printing.** The card takes every key (after `CLAUDE.md`'s question)
  and the pointer, as the archive card does. While a job runs, `App::held` says `printing::HELD` to
  anything else, because each page is asked of the document in front under print intent (ADR 4351's
  reason). Escape stops a job with nothing sent; when the job ends, its sentence is said, the print
  operation finished and the panel taken down. Escape before a job only closes the card; the preview
  stands until the print key ends it.

## What it costs

- No paper-size, tray or orientation choice: a page prints at its own size and the queue's defaults
  decide the rest. A person who wants them prints from GTK or Qt.
- The queue list is read once when the panel opens; a queue added while it is open needs the print
  key pressed again.

## Left

The confined windows. `quorra-gtk --confined` already prints through its dialogue with each page's
marks crossing the pipe and drawn on the broker's side (ADR 5261), but `PressPrint` asks an
in-process `Viewer` for its pages, so the broker needs a spool writer fed by the pages that cross.
`quorra-confined`'s own winit window sends no `Command::Print` at all yet.
