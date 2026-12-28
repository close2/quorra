# 10459 — "Not yet" is told apart from "nothing"

Status: accepted. Sessions 3381, 3388 and 3405. On ADRs 5069, 10192 and 10458.

Code: `Answering::ask`, `NotYet`, `NOT_ANSWERED_YET` (`crates/viewer-host/src/answering.rs`); `Decided::NotYet`, `decide` (`keys.rs`); `key_waits`,
`On::Key`, `shown` (`in_order.rs`); `Ticker::wake` (`script_timers.rs`); `counted` and `hold` (`printing/losses.rs`); `Panel::uncounted` (`print_route/panel.rs`);
`Previews::picture_heard` (`panel.rs`); `OpenedOver::known` (`opened_for.rs`).

## Context

A window's thread must never wait for a confined worker that is reading a page. So it will ask questions nobody has answered yet, and
`Answering::query` had one word for that and for "there is nothing": `Answer::None`. For a shape drawn over the page the difference does not matter:
it is drawn a moment later. For a decision it does. Space with the focus on a check box turns the box; with the focus on nothing it turns the page. Taking silence for
"nothing", the window would turn the page. In the same way it would print a job without the warning its reader asked for.

## Decision

**`ask` returns `Result<Answer, NotYet>`, and it is the method a host has to write.** `query` has the default, `ask` with silence read as "nothing", for askers to
whom the two are the same. So the two cannot disagree, and a host behind a pipe that does not say what it knows does not compile. GTK's `Heard` says `Ok` to
everything: its window decides nothing out of a silence, and it is to be deleted.

**Not an `Answer::NotYet`.** Every asker has a last arm `_ =>`, so a new variant would be read as "nothing" in all of them without a word from the compiler. And
`viewer-core`, which always knows, would have a word it never says. A `Result` has to be opened.

**What an asker does on `NotYet`: nothing, and what was asked for is not over.**

| asker | on `NotYet` |
|---|---|
| a key that may operate a field, a markup by key or menu | `Decided::NotYet`: nothing is done, and the host can tell this press from one that is owed a sentence |
| the same key while commands wait behind a read | waits in its turn; carrying out what is before it brings the answer |
| a key that names its own work (undo, find) | does not ask, so is never held up |
| a script's timer | arms nothing, and a count that runs goes on |
| a print's losses, at every level | the job waits, granted, and is held again |
| a copy | not made; the window says `NOT_ANSWERED_YET`, and not that there is nothing to copy |
| a removal, a fetch of trusted lists or of revocation status | not begun; the window says why |
| a file's own preview | the icon, and it is asked about again; "no picture" is not kept |

**At the level `print` a job waits too**, though nothing is counted there: a page whose size or content is not here yet would be printed on
the wrong paper, or blank. `Answering::knows` asks whether an answer is here without making one, and in this process it is always yes.

**What ends it is the answer's arrival**, which a host treats as it treats the end of a command: it asks everything again. No new event and no new waiting state.

**A print stands until its count is heard.** `Query::PrintPage` is answered inside a grant and nowhere else, and nobody asks for the pages before the job is held. So
behind a pipe the first hold always comes to `NotYet`; a window that ended the grant there would throw away the answers it waits for, and the next print would
begin from nothing. What each window does meanwhile:

| window | how it waits | how a person ends the wait |
|---|---|---|
| GTK | inside `begin-print`, in a loop of its own as for the losses' question, since GTK draws the first page when that returns | Escape |
| Qt | a loop with a progress dialogue, after the print dialogue | its Cancel |
| `quorra` | the panel keeps the printer's route and hands it out again at each look | Escape takes the card down, then the print key |
| C, the window | no `PRINT` record is owed yet; `quorra_window_tick` holds it again, and the interval asks for that tick | `quorra_window_print_finish`, the print key |
| C, the viewer alone | `quorra_print_hold` answers `NO_ANSWER`, holds nothing and ends nothing: the caller asks again | the caller |

**A key's silence is written down as silence.** A key that waits behind a read is written down with the control it operates. Where that is not known, the third state is
kept, and such a key stands on no account: once the page turn before it has taken the focus away, nobody can say whether it was meant for a check box or for the page.

**A press that comes to `Decided::NotYet` should be kept, in order, and decided again when the answer comes.** Space and the arrows are the paging keys, and behind a
pipe each command makes the focus and the fields old, so throwing the second Space away would be met at once. In this process nothing can meet it and there is no moment
of arrival to decide it again at. The rounds that give the windows a seat in front of the viewer keep the press; until then each window says `NOT_ANSWERED_YET`.

**What stands under a click is asked of the pages shown**, from the current one outward and then of those the reports name, and no longer of every page from the
first: behind a pipe that was a wait for each page of a book.

## Left for the rounds that build the seat

- Keeping a press that came to `Decided::NotYet`, and a window's test of it: three Spaces during one read come to three pages.
- `Given::stands` says "no longer there" of a control it has not heard of, and of a key that was never known. It does nothing, which is right, and gives the wrong reason.
- Whether `quorra.h` needs a status of its own for "not yet", which `NO_ANSWER` stands for in `quorra_print_hold`.
- In Qt a preview not heard of is asked again at the next paint, so the answer's arrival has to repaint the panel; GTK asks again by itself.
- `magnification` gives a pinch no scale to start from, so the pinch does nothing. That is accepted: the next one works.

## Cost

In this process nothing waits and nothing more is asked, but for a click while something waits: five questions at most on a page shown alone, where there was one for each page before it. At
the level `print` one interpretation of each page before the job is saved.
