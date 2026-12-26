# 3368 — A page read ahead is used when it is reached, and costs one worker at most

2026-12-26, `pdf-viewer-audit3368`, `round-3368` at `f4bb19864`. A reading-and-fixing round beside the build lanes, on review 3367's
C05, C08 and C09.

- **C08, held as filed.** The read ahead was made for the size of the page in front and cancelled when that changed. It is made for the
  size its page will have when it is reached ([ADR 10404](../adr/10404-a-page-is-read-ahead-for-the-size-it-will-be-reached-at.md)).
  Turned pages, fit to width, spreads and a presentation follow from the one function that decides the size.
- **Found by the test for a scrolled column.** A scroll that crosses into a page of another size learned of the page this uncovers one
  `settle` too late, and read it in place. `handle_unread` ends at the size it came to.
- **C09, held.** After a zoom, a page just left was read ahead and the reading dropped. A page with `NoZoom` annotations is not read at
  all, and any other reading takes the older one's place
  ([ADR 10405](../adr/10405-a-kept-page-is-placed-again-and-a-newer-reading-replaces-it.md)).
- **Reading one page only.** One further page is read, once: its operators, and its list held in the memo's budget.
- **C05, held; mended below the window.** The worker says what it reads, the host remembers which page ended one, and no later worker
  reads that page ahead ([ADR 10406](../adr/10406-a-page-that-ended-a-worker-is-not-read-ahead-again.md)). The `quorra-confined` window
  belongs to round 3360 and does not call it yet, so somebody who uses that window sees no change until it does.
- **Breaking it on purpose found a test that proved nothing.** The first test of C09 stayed green with the replacement taken out,
  because another page had left in between. The case has a test of its own.
- **Question.** None. Q2867 and ADRs 10407 to 10409 are unused.

**Gates.** None of the build round's gates ran: a reading-and-fixing round has the shared check slot only. There, on its own base:
`viewer-core --test read_ahead_when_reached` 9 passed, `--lib` 162, `--test scroll_reads_ahead` 13, `--test read_ahead` 12;
`viewer-confined --test a_page_that_ended_the_worker` 2 passed; `viewer-host --test moving_beside_a_read` 28. `viewer-confined --lib` 123
of 124 and `--test confined` 59 of 62: three of the four want a document the slot does not have, and the fourth fails on the base too.
