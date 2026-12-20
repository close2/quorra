# 3107 — The confined GTK window spools the press's route on the broker's side

2026-12-20, `pdf-viewer-lane3`, branch `round-3107` on `main` `bc16cdb7d`. ADR 9054 (9055 to 9061
unused); no question. Lane 3, `doc/todo/76` row 9's first remaining item.

- **The protocol** (`viewer-confined`): `Reply::PrintPage` carries the page's press, boxed as
  `CrossedPress` — the `/DestOutputProfile` bytes and Table 401's two strings; the broker parses the
  profile, and bytes that are no ICC profile of four components refuse the answer as a protocol
  error, as a print target's dimensions do. The worker's interpreter, `pdf-view-worker` and
  `pdf_sandbox::lockdown` are untouched, so its system calls are unchanged and it names no path.
- **The job** (`viewer-host`): `PressPrint::start_crossed` takes a page drawn by
  `PrintingPage::crossed` with its press; `PressPrint::stop_on` is public, for a worker gone while a
  page was asked.
- **The window** (`viewer-gtk`'s `confined/printing.rs`): the grant `Event::Printing` carried is
  held and offers the dialogue's press box. Choosing it asks the worker for the chosen pages' losses
  first (`hold_counted`), since GTK stops before the `draw-page` that holds a toolkit job here. Then
  one page at a time: its own-size sheet and `PrintAsk::Press` in one batch, the crossing drawn,
  spooled and submitted on this side. A refusal, a missing page, Escape, a printer's failure and a
  worker gone each end the job on the in-process window's sentence, with nothing sent where that
  route sends nothing.
- **Tests, no printer, no job sent**: the press round-trips and a bad profile is refused; a crossed
  page with a press goes to the loopback endpoint as one Print-Job in the press's colourants; a
  missing page and a gone worker send nothing; the confined window, driven without GTK's operation,
  holds, crosses, draws and spools both pages and ends on the failure from an address nothing
  answers; a refused hold sends nothing and names the loss.
- **Not taken**: item 2, the confined winit window's print. `quorra-confined` sends no
  `Command::Print`, has no print card, and asks its worker on the loop's own thread, where a print
  page's interpretation would hold every frame; it needs page queries on a thread first, then the
  panel's card and `start_crossed` (row 9).
- **Docs**: row 9 and `state-of-play`'s print paragraph rewritten as what is. Ledger §14.11.5 stays
  `implemented`, gaining two code files and three tests; its note now says which windows offer the
  route. **Teaching**: re-read whole the page walk's stage 7 and the text walk's stages 3 and 5
  after `viewer-confined`'s `lib.rs` and protocol and GTK's `confined.rs` changed; none describes
  printing and every name stands, so nothing changed; all three stamped.

**Gates.** `final.sh` on the final source over `viewer-host`, `viewer-confined`, `viewer-gtk` and
the other 5 reverse dependencies of `viewer-host`: fmt 0, clippy 0, bins 0, Windows lint 0, nextest
0 (1 632 of 1 632; audit-diff failed 0, expected 0), rustdoc 0, conformance 0 without `records`,
fuzz 0 (a public type changed); the two stamps are equal. Then `records` alone, on this paragraph:
exit 0.
