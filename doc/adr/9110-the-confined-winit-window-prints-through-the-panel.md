# 9110 — The confined winit window prints through the panel

Session 3114. Status: **accepted, built** (`viewer-confined`'s `printing.rs`: `CrossedPage`,
`PageLoss`, `Confined::print_losses`, `Confined::print_page`; `viewer-ui`'s
`bin/quorra-confined/printing.rs`: `Print`, `PrintAsk`, `Host::print_pressed`,
`Host::print_granted`, `Host::print_counted`, `Host::print_crossed`, `Host::print_lost`,
`Host::print_card_key`; `exchange.rs`: `Answer::Counted`, `Answer::Printed`, `Held::Print`,
`Woken::Printing`; `viewer-gtk`'s `confined/printing.rs` now asks through the first two).
`doc/todo/76` row 9's next item. Context: ADRs 1180, 4337, 4797, 5261, 8958, 8998, 9054, 9086; RFC
0009 section 2.12.

## The question

`quorra-confined` sent no `Command::Print`: the grant answered "which this window never asked for".
ADR 9054 gave the broker a page's press beside its marks and `PressPrint::start_crossed`, and ADR
9086 moved every request that can interpret a page off the window's loop. What does the print key
do in this window, where does the hold get asked, how do the pages cross without holding a frame,
and what happens to a job when the worker goes?

## The decision

1. **The panel and the job are the in-process winit window's** (ADR 8998): Control + P or Shift + P
   is `viewer_host::print_key` on the preview, `Event::Printing` shows what would print and opens
   `print_route::panel::Panel` under the grant `PrintGrant::of` takes from the event, and the card
   is `viewer_ui::chrome::print_card`. The panel's threads wake the loop with `Woken::Printing`.
   Table 147's preferences are asked on the loop's thread, as `read_ahead` and `route` are: the
   worker answers them from its catalogue without reading a page.
2. **The worker's two questions are one sequence for both confined windows.**
   `Confined::print_losses` asks `Query::PrintPage` of every chosen page and keeps only
   `PrintPage::losses_of`, letting each display list go at its count (ADR 4797's cost);
   `Confined::print_page` returns the parts a drawing reads, the press unboxed. The GTK courier
   and this window both call them, so the two cannot disagree about what a hold reads.
3. **The hold is asked once the route is chosen, as an errand**, and decided by
   `printing::hold_counted` at `--print-losses=`, which this window now carries (it was refused
   by name before). `Panel::held` puts the answer on the card: the job starts, the question is
   asked, or the refusal is said with the list back.
4. **Each page is one errand**: `Query::PrintSize`, then §12.5.6.22's own-size sheet as
   `Printing::Paper` with the frame it leaves, then `Confined::print_page`. Its answer goes to
   `PressPrint::start_crossed`, which draws it off the loop; the loop looks at the job at
   `printing::POLL` and asks nothing while a page is out. A request owed while the worker is busy
   is held as `Held::Print` and asked when the job still owes it.
5. **The card is modal and its keys act at once.** None of them asks the worker directly, so
   they are not held behind a busy one: Escape closes the card, declines the losses' question or
   stops the job, exactly as in the in-process window. The card takes the pointer and the wheel,
   so nothing turns the page under print intent (ADR 4351's reason).
6. **A worker that goes takes its print operation with it.** `Host::stop` and `Host::died` call
   `print_lost`: a running job stops on "the confined viewer it asked for the page is gone (…)",
   the GTK window's sentence, and sends nothing; a hold being counted is refused with "nothing was
   printed: …"; a panel with nothing under way comes down and says why. `Printing::Finish` is sent
   only where the operation still stands, so a restarted worker is never told to end what it
   never began.

## What it costs

Two `Query::PrintPage` interpretations of every page, one for the hold and one to draw, as in
every window (ADR 4797). The panel's queue listing and route question go to this machine's CUPS
under the grant, as in the in-process window. Round 3095's five send-back choices have no control
on the panel here either (ADR 8998).

## Tests

`quorra-confined`'s `printing` tests run a real worker and never a real printer: the print key
opens the panel and ends the preview; a press job crosses both pages and reaches a loopback queue
as one Print-Job carrying a PDF; `refuse` sends nothing and names the stamp's object; an abort while
a page is out ends the job with nothing reaching the queue.
