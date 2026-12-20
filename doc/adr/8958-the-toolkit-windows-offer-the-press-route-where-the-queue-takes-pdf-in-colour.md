# 8958 — The toolkit windows offer the press's route where the chosen queue takes PDF in colour

Session 3095. Status: **accepted, built** (`viewer-host`'s `print_route.rs`: `Route`, `PressJob`,
`PressPrint`, `cups_queue`; `print_submission.rs`: `JobTemplate`, `Printer::submit_with`;
`spool.rs`: `SpoolingJob`; `viewer-gtk`'s `host/printing.rs`: `PressOffer`, `press_job_of`;
`viewer-qt`'s `host/printing.rs` and `cpp/window.cpp`). `doc/todo/76` row 9's first item. Context:
RFC 0009 sections 2.7 to 2.12, ADRs 3909, 3910, 3911, 4095, 4127, 8269; ISO 32000-2 §14.11.5.

## The question

ADRs 3909 to 3911 built the press's spool and its submission over IPP, and no window offered them:
`quorra-gtk` and `quorra-qt` painted every printed page into their toolkit's RGB context. ADR 3911
left the toolkit path as "their default wherever the printer takes no CMYK". What decides that a
printer takes it, how a person is offered it, and what of the dialogue the route carries?

## The decision

- **The queue's own answer decides.** Both dialogues name the chosen printer by its CUPS queue name.
  `Route::ask` asks `ipp://localhost:631/printers/<name>` (the name one percent-encoded RFC 3986
  segment) with `Printer::accepts`, and `Route::of` reads the answer: the press's route only where
  `Accepts::press_cmyk` holds — the queue takes `application/pdf` and does not say it prints
  without colour. No CUPS, a name no queue has (GTK's *Print to File*), a queue that takes no PDF
  or prints no colour: the toolkit path, and a sentence naming the reason.
- **Behind the core's grant.** `NativeWindow::print` now receives the `PrintGrant` that
  `PrintGrant::of` made from `Event::Printing` in place of its bare fidelity, so a window holds the
  grant itself, and every exchange with a printer is made under it.
- **Offered as a box on the dialogue's own tab, chosen where the queue qualifies.** GTK asks the
  queue each time `update-custom-widget` reports a new printer, on a thread of its own (a hung print
  system would otherwise hold the dialogue for an exchange's minute); the box is sensitive and
  checked only while the answer is the press's, its tooltip the reason otherwise. Qt's dialogue
  says nothing as its printer changes, so its box is checked by default and the queue is asked once
  the dialogue has closed; a queue that does not qualify is said and printed through the
  `QPrinter`. Checked, the tab's scaling and pages-a-sheet controls are insensitive, since the
  spool places each page at its own size (ADR 3910).
- **What the route carries, and what sends the job back the toolkit's way.** The page ranges, the
  order, the copies and the sides travel (RFC 8011 section 5.2's `copies` and `sides`, through
  `JobTemplate`). A choice the route cannot carry — the current page or a selection, even or odd
  pages alone, several pages a sheet, a scale, uncollated copies — sends the job through the
  toolkit instead and says which, rather than printing other paper than the dialogue showed.
- **The same job, page by page, off the toolkit's thread.** The window asks each page under print
  intent on a sheet of its own size (`own_size_sheet`), draws it as `PrintingPage` draws a toolkit
  page (ADR 4127), and hands it to a `PressJob`, whose thread converts it through `B2A`, compresses
  it into the spool (`SpoolingJob`, the one per-page step `spool_granted` also takes) and, after
  the last page, submits it. A page that does not draw stops the job with nothing sent, as ADR 8269
  stops the toolkit's; Escape (GTK) and Cancel (Qt) do the same.

## Cost

- The confined GTK window offers no press route: its viewer is behind the worker's pipe, and the
  host-side spool writer that row 9's third item names is not built.
- `localhost:631` is where CUPS listens by default. A machine whose dialogue lists the queues of a
  remote CUPS server gets the toolkit path for them, with the exchange's refusal as the reason.
- The route converts under `Rendering::default()` (colorimetric, black-point compensation on); the
  page's own rendering intent does not reach the conversion. ADR 3909's 4 → 3 → 4 loss stands.
- Qt's default-checked box means a person who prints to a queue that takes PDF in colour gets the
  press's route without having looked at the tab; the status line names the route and the queue.
