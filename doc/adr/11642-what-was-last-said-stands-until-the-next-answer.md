# 11642 — What was last said stands until the next answer

Status: accepted. Session 3553. Builds on [ADR 11641](11641-a-window-hears-its-viewer-later.md), [ADR 11568](11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md).

Code: `crates/viewer-host/src/answering.rs` (`impl Answering for Seat`); `crates/viewer-seat/src/confined/courier.rs` (`put_in_place`); `crates/viewer-host/src/native_window/hearing.rs` (`Owed`); `crates/viewer-host/src/context_menu.rs` (`waits`); `crates/viewer-host/src/noting.rs` (`clicked_at`).

## Context

After each command the window asks again what it shows: the fields, the links, the open notes, where the page stands. Over a worker there is no answer yet. A window that reads *no answer* as *nothing there* takes its controls down and puts them up again a
moment later, and a person who was typing has lost the keyboard. The opposite error is as bad: a window that reads *not asked yet* as *nothing there* opens an empty list, or the page's menu over a link.

## Decision

**What a window draws, it draws out of the last answer.** `Answering::query` of a seat gives what was last said, whatever has been sent since. While a page is being read the worker has nothing on its screen to answer out of, and the window still shows the page
as it was; so an answer given meanwhile does not replace the one from before.

**What a window does out of an answer it has never had waits for it**, and is done as the answer is heard:

- the keyboard, which goes where §12.5.1's focus went. A letter pressed before that is said to be nothing, since it may have been text;
- the sentence of a measurement, the size of a window that is to fit its page (Table 147), and a transition, which begins when it is known where its page stands;
- the box of a note that was clicked, the version somebody signed, and the list of earlier states;
- the menu of a right click. After a second it is given up and said to be, as a press is;
- a page for paper, which the print job waits for and Escape ends.

**A click on what only looks like a signature, where the worker has not said whether a link is there, puts up the card and goes no further.** Where the link might lead is what the card warns of, so the click is not followed on a guess.

**How far a page has got is shown while a worker reads it**, as it is of a document this process opens: the bar comes up after the same wait, before the first page only.

## What it costs

What is drawn may be older than the last command by one round trip to the worker. Nothing is decided out of it that the document could be changed by: `Seat::ask`, `Seat::allowed` and `Seat::marked_pages` still say `NotYet`.

A list or a menu that waits for one answer waits for all the window has asked, so a long list of page pictures being made can use up its second. The person is then told, and asks again.
