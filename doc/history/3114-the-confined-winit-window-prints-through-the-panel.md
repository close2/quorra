# 3114 — The confined winit window prints through the panel

2026-12-20, `pdf-viewer-lane3`, branch `round-3114` stacked on `round-3111` (`d8430e665`, on
`round-3107` `9fb55d040`, on `bc16cdb7d`). ADR 9110 (9111 to 9117 unused); no question. Lane 3,
`doc/todo/76` row 9's next item.

- **One sequence for both confined windows** (`viewer-confined`'s `printing.rs`):
  `Confined::print_losses` keeps each page's `PrintPage::losses_of` and lets its list go;
  `Confined::print_page` returns `CrossedPage`, the parts a drawing reads with the press unboxed.
  GTK's courier now asks through both; its own copy of the two is gone.
- **The window** (`quorra-confined`'s `printing.rs`): Control + P or Shift + P is `print_key` on
  the preview; `Event::Printing` opens `print_route::panel::Panel` under the event's grant, its
  threads waking the loop with `Woken::Printing`; the hold (`Answer::Counted`) and each page
  (`Answer::Printed`: `PrintSize`, the own-size `Printing::Paper` with its frame, then the page) are
  errands, held as `Held::Print` behind a busy worker; pages go to `PressPrint::start_crossed`.
  `--print-losses=` is carried (it was refused by name). The card is modal, takes the pointer, and
  its keys act at once: Escape closes it, declines the question or stops the job.
- **A worker gone** (`print_lost`, from `stop` and `died`): a job stops on the GTK window's
  sentence and sends nothing, a hold being counted is refused, an idle panel comes down; `Finish`
  goes only to a worker whose operation still stands.
- **Tests, real worker, no printer**: the key opens the panel and ends the preview; a press job
  crosses both pages and reaches a loopback queue as one Print-Job carrying a PDF; `refuse` sends
  nothing and names object 4; an abort while a page is out ends the job with nothing sent.
- **Not taken**: row 9's next item, the page drawn in the press's space from its first mark — a
  rasteriser that composites in the press's components (§11.3's blending space), owed an ADR and a
  round of its own. Not brought to `main`: the stack under it has not landed.
- **Docs**: row 9 and `state-of-play`'s print paragraph rewritten as what is. Ledger §14.11.5 stays
  `implemented`, gaining two code files and one test; its note now says `quorra-confined` offers
  the route. **Teaching**: re-read whole the page walk's stage 7 and the text walk's stages 3 and
  5; none describes printing and every claim stands, so nothing changed; all three stamped.

**Gates.** `final.sh` on the final source over `viewer-confined` and its two reverse dependencies,
`viewer-gtk` and `viewer-ui`: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (562 of 562;
audit-diff failed 0, expected 0), rustdoc 0, conformance 0 without `records` (562 of 562), fuzz 0
(a public type was added); the two stamps are equal. Then `records` alone, on this paragraph:
exit 0.
