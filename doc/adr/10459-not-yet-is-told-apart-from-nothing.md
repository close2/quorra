# 10459 — "Not yet" is told apart from "nothing"

Status: accepted. Session 3381. On ADRs 5069, 10192 and 10458.

Code: `Answering::ask`, `NotYet`, `NOT_ANSWERED_YET` (`crates/viewer-host/src/answering.rs`); `decide` (`keys.rs`), `key_waits` (`in_order.rs`),
`Ticker::wake` (`script_timers.rs`), `counted` and `hold` (`printing/losses.rs`).

## Context

A window's thread must never wait for a confined worker that is reading a page. So it will ask questions nobody has answered yet, and
`Answering::query` had one word for that and for "there is nothing": `Answer::None`. For a shape drawn over the page the difference does not matter:
it is drawn a moment later. For a decision it does. Space with the focus on a check box turns the box; with the focus on nothing it turns the page. Taking silence for
"nothing", the window would turn the page. In the same way it would print a job without the warning its reader asked for.

## Decision

**A second way to ask, on the same trait**: `ask` returns `Result<Answer, NotYet>`. `query` stays for askers to whom the two are the same.

**Not an `Answer::NotYet`.** Every asker has a last arm `_ =>`, so a new variant would be read as "nothing" in all of them without a word from the compiler. And
`viewer-core`, which always knows, would have a word it never says. A `Result` has to be opened.

**`ask` has a default that always knows**, which is right for a `Viewer`. It is wrong for a host behind a pipe, which has to write its own: GTK's
`Heard` does not yet, so there nothing changes today. When the two separate confined windows are gone, `ask` should lose the default.

**What an asker does on `NotYet`: nothing, and says so if a person is waiting.**

| asker | on `NotYet` |
|---|---|
| a key that may operate a field, a markup by key or menu | says `NOT_ANSWERED_YET`, does nothing |
| the same key while commands wait behind a read | waits in its turn; carrying out what is before it brings the answer |
| a key that names its own work (undo, find) | does not ask, so is never held up |
| a script's timer | arms nothing, goes on counting |
| a print's losses | the job is refused at every level, `NOT_COUNTED_YET` |

**What ends it is the answer's arrival**, which a host treats as it treats the end of a command: it asks everything again. No new event and no new waiting state.

## Not made ready, because a window would have to change

- `referenced_lists`, `revocation_locations`, `detachable` and `attachment_preview` return an empty list or nothing, which a window words as "there is none".
  Each needs a `Result`, and its callers a sentence.
- `Given::stands` says "no longer there" of a control it has not heard of. It does nothing, which is right, and gives the wrong reason.
- `magnification` gives a pinch no scale to start from, so the pinch does nothing. That is accepted: the next one works.
