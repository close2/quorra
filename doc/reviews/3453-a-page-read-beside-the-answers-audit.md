# Review 3453 — A page read beside the worker's answers

2026-12-27. A read-only audit of `a76cb9e0c` (round 3416 on `eab0984ed`; 40 files) in the worktree `pdf-viewer-audit3453`, by a reader who
did not write it. Nothing was built and no test was run: every finding rests on the code read, and names the test a fix round writes first.

Findings: [findings.json](3453-a-page-read-beside-the-answers-audit/findings.json). **1 high, 4 medium, 5 low.**

| id | severity | what | group |
|---|---|---|---|
| 3453-C01 | high | A box drawn or a file placed on a page that is still being read is kept with the view of the page before it, and after a worker's death it is made again on that other page. | G1 |
| 3453-C02 | medium | After a second turn, any command that cannot turn a page reads the new page inside its own answer, beside the read that was let go. | G2 |
| 3453-C03 | medium | Select all on a page that is still being read selects nothing, and nothing says so. | G3 |
| 3453-C04 | medium | Answers to `read_on` go to the window without any bound on how many wait, so a worker that was taken over can fill the host's memory and keep GTK's thread from ever coming back. | G1 |
| 3453-C05 | medium | A person who hears the confined window may be told an empty page and never the page itself. | G1 |
| 3453-C06 | low | The wait for a page is counted from the first of several pages read one after another. | G1 |
| 3453-C07 | low | A document opened in place of one whose page is being read can wait for that page. | G2 |
| 3453-C08 | low | Between a turn away and its thread's end, a read is not in the worker's count of threads, not in the core's rule of one read, and not in the host's memory of what may end the worker. | G2 |
| 3453-C09 | low | `tell_a_waiting_host` is missing where the target is neither Unix nor Windows. | G4 |
| 3453-C10 | low | Four parts of the change are held by no test that fails without them. | G2 |

**The patch should not be gated as it stands.** C01 puts a person's mark on another page after a restart, and its mend is a few lines in one
window. C02 is a condition in one function and should come with it, since it undoes the change in the case it is for. The rest can follow.

## The findings

**3453-C01, high. A box drawn or a file placed on a page that is still being read is kept with the view of the page before it, and after a worker's death it is made again on that other page.** The window keeps every edit so that a new worker can be given it. One measured in points of the viewport (a free text, a file put on a page, a move, a resize) is kept with `KeptEdits::seen`, which is the view `looked` was last told. `exchanged` calls `looked` only where the answer carried a frame. Before this commit an answer to a turn always did. Now the turn to a slow page is answered with no frame, `at`, the controls and the title are the new page's, and `looked` is not called. Turn from page 1 to a slow page 2, press `t`, draw a box: the worker puts it on page 2, since `user_space` asks where a page is placed and not whether it is read. The window keeps it as made on page 1. If the worker dies at any time after that, the list sends `Command::View` for page 1 and then the box, the window says that the changes were made again, and a save writes the box on page 1. The same view stands behind `Chosen::All` and a drag.

*Rule:* CLAUDE.md principle 1, "No silent error swallowing"; ADR 10620: "The page before leaves the screen when the turn is answered, because the controls over it are then the new page's"; `KeptEdits::seen`: "The viewport and the view as they are now".
*Where:* crates/viewer-gtk/src/confined.rs:1839-1859 (`looked` inside `if shown`); crates/viewer-host/src/kept_edits.rs:960-970, 1024-1037, 418-424; crates/viewer-core/src/viewer/editing.rs:535-573; crates/viewer-core/src/viewer/geometry.rs:653-692.
*Against it:* Tried to refute. The core: `mapped` goes through `page_point`, which reads `origin` and the page's size and never `interpreted`, and `Edit::FreeText` is resolved with `self.page(index)`. The gesture: `Annotating::pointer` in `FreeTextArmed` asks the answers nothing. The later frame of page 2 calls `looked`, but the edit was stored with its own copy of the view. A continuous layout with a read page on the screen carries a frame and is right. The death need not come from the slow page.
*Test first:* viewer-gtk confined/tests/losing.rs, on `three_pages(true)`: Page Down; when page two is being read, dispatch `Edit::FreeText { from: (100, 100), to: (200, 200) }`; when it is answered, kill the worker; when the list has been given back, save. The free text annotation is in the `/Annots` of object 5 (page two) and not of object 3. Mend: tell `kept.looked(view)` of every answer that has a view; leave `resuming.showing(view)`, which gives the restarts back, to an answer with a frame.

**3453-C02, medium. After a second turn, any command that cannot turn a page reads the new page inside its own answer, beside the read that was let go.** `let_go_of_the_read` takes the core's `out` away. From then until the let-go thread has ended and `begin` has run, the page turned to is unread and nothing in the core says that a host will read it. `carry_out` sends a command that cannot bring a page through `viewer.handle`, whose `settle` then reads every unread page in place. In GTK: a slow page 2 is being read; the person presses Page Down twice, or once with the mouse moving, so that one batch is [turn, pointer moved]. The turn lets page 2 go, and the move reads page 3 on the answering thread. A page 3 that takes ten seconds holds the window for ten seconds, and one that never ends holds it until Escape ends the worker: what this commit is there to end. A typed value, a save and an undo do the same where the let-go read is in one long step (a large image) for more than the 12 ms of `read_on`. The page is read without the notice that names it, so a death in it is blamed on no page, and two reads run at once.

*Rule:* ADR 10620: "The next page is begun once its thread has ended, so there is never more than one such read", and its list "What still waits", which does not name this.
*Where:* crates/viewer-confined/src/worker/turning.rs:167-174, 238-248; crates/viewer-core/src/viewer/anticipation.rs:386-390; crates/viewer-core/src/viewer/layout.rs:345-440.
*Against it:* Tried to refute. `land(Until::Now)` at the end of the turn's own answer would begin page 3 if page 2's thread had ended by then; it was told to stop microseconds before, and has a periodic check, a drawer and its own exit still to pass. `carry_out` does not look at the thread again before it handles the next command. `interpret_arranged` leaves a page out only where `out` is some.
*Test first:* viewer-confined tests/a_page_still_being_read.rs, with pages two and three both endless (`three_pages` takes which): `handle_all_beside(&[NEXT, NEXT, Pointer Moved])` returns, and `is_reading` is true. Today it never returns. Mend: where a read is let go and a page is awaited, take the `handle_unread` way for every command (`self.read.as_ref().is_some_and(|read| read.let_go)` in the condition).

**3453-C03, medium. Select all on a page that is still being read selects nothing, and nothing says so.** `Command::Select(All)` takes the page's readback and leaves the selection empty where there is none. In the confined window the command used to wait behind the turn, so Page Down and then Ctrl+A selected the new page whatever it took to read. Now it is carried out while the page is read, for every page that takes more than some 12 ms, and is over: when the page arrives nothing is selected, and Ctrl+C says that nothing is. The core does not read the page for it, against the sentence of the ADR above.

*Rule:* CLAUDE.md principle 1, "No silent error swallowing"; ADR 10620: "A question in the core that needs a page read in place, such as a click's, is not changed by this".
*Where:* crates/viewer-core/src/viewer.rs:1097-1117; crates/viewer-core/src/open/interpretation.rs:143-145; crates/viewer-gtk/src/confined.rs:1503-1508.
*Against it:* Tried to refute. `together` puts the selection in an exchange of its own, but only 12 ms of reading lie between. The windows that read in their own process do the same: `loading::waits` holds back only what may turn a page. So it is older there and new here. No document is changed by it, hence not high.
*Test first:* viewer-confined tests/a_page_still_being_read.rs with a long page two that ends and has text: `beside(NEXT)`, `beside(Select(All))` while `is_reading`, `read_to_the_end`, then `Copy` answers `Copied` with the page's text. Mend: the core keeps it as it keeps a search's find (`pending_selection`), made when the page is in and dropped when the view leaves it; that mends both kinds of window.

**3453-C04, medium. Answers to `read_on` go to the window without any bound on how many wait, so a worker that was taken over can fill the host's memory and keep GTK's thread from ever coming back.** Before, the window got one answer for each batch it sent, and sent none until it had taken the last. `Told::Read` has no such stop. A worker that says for ever that it is reading, and puts something into each answer, gets one more `Told::Read` on an unbounded channel about every 12 ms, each with the frames of the screen and as many events as a message holds. `look` takes from that channel until it is empty. One answer with a great many `Reported` sentences costs the window more to print than the courier to fetch, so the channel is never empty, `look` does not return, and neither Escape nor closing the window is heard; what waits grows without limit.

*Rule:* CLAUDE.md principle 3, "Explicit memory and time budgets"; ADR 10620, which gives as its reason against unasked frames that they "would have given a worker that a document has taken over a way to say something at any time".
*Where:* crates/viewer-gtk/src/confined/courier.rs:212-244; crates/viewer-gtk/src/confined.rs:998-999, 1711-1748.
*Against it:* Tried to refute. `PACE` bounds how often the worker is asked and not what waits. `admit_unprompted` lets `Reported`, `Damage` and `PageChanged` through. An honest worker tells the window only where something was raised or the read ended, so no file does this without having taken the worker over, hence not high. A flood in the answer to a person's own command was possible before, once for each command.
*Test first:* courier.rs, with `next`'s loop over a stand-in for the worker that always reads and always answers one event: with nobody taking from the channel, at most one `Told::Read` waits. Mend: a `Read` is sent only once the window has taken the one before (a flag the window clears), the events of those between joined under a bound; and `look` takes at most one `Read` in a turn of the loop.

**3453-C05, medium. A person who hears the confined window may be told an empty page and never the page itself.** `attend` states `read: 0`, with a comment that the worker answers once its pages are read. That is no longer so. The tree of a page still being read says nothing of it. When the page lands, the courier asks the questions of the last batch again, the tree among them only where that batch asked for it. So: turn to a slow page, the tree is asked for and published empty; the mouse moves, a batch that asks for no tree; the page lands. The answer has no tree, and `attend` finds page, viewport and place unchanged and asks for none.

*Rule:* `viewer_accessibility::Showing`: "The page read is the same page in the same place, so how far each has been read is what publishes it"; ISO 32000-2 section 14.8 is in scope as far as accessibility needs it (CLAUDE.md).
*Where:* crates/viewer-gtk/src/confined/speaking.rs:94-127 (the comment at 105); crates/viewer-gtk/src/confined/courier.rs:109-118, 212-235.
*Against it:* Tried to refute. Without the batch in between the last batch is the one that asked, and the page is told. A pointer's release, a key in a field and a scroll ask for the tree again; a pointer's move, a search's step and a panel's question do not. The place does not change as the page lands, since `shown_geometry` gives it while a read is out.
*Test first:* confined/tests/speaking.rs, with the bridge up, on a long page two that ends: Page Down; when the empty tree is published, a pointer's move; when nothing is waited for, the published tree has page two's text. Mend: `read` states whether the page is read (`Exchanged::reading` and the frames say it), and the comment goes.

**3453-C06, low. The wait for a page is counted from the first of several pages read one after another.** `reading_since` is kept for as long as each answer says that something is being read. A person waits ten seconds for page 2 and turns to page 3, which is slow too: the first answer still says reading, so the title says at once that page 3 is still being drawn, and Escape means the abort. An Escape pressed then for something else ends the worker, and the tab takes no more commands.

*Rule:* ADR 10620: "The title says a long wait from when the page was first asked for".
*Where:* crates/viewer-gtk/src/confined.rs:1764-1767, 1336-1351, 1320-1330.
*Against it:* Tried to refute. Where the new page is in within the turn's own answer, the wait ends and is counted anew. A page read again because of a typed value is one wait and is rightly counted as one. The title does say what Escape does, hence low.
*Test first:* confined/tests.rs, `a_page_still_being_read_is_left_by_the_next_key` with an endless page three: after the wait is said and the second Page Down is answered, `waiting()` is `Nothing` until `WARN` has passed again. Mend: keep the page with the time, and begin anew where the page is another.

**3453-C07, low. A document opened in place of one whose page is being read can wait for that page.** `wants_the_read` compares the document's id and the page's index. The confined GTK window opens every file under one id. A link to another file whose page has the index of the page being read leaves the old read wanted: it is not told to stop, and the new document's page is left unread as if it were the one that is out. It is begun only when the old one ends, and never where that one has no end. The open's answer then has no page either, against the ADR's first line under "What still waits".

*Rule:* ADR 10620: "A view that goes on lets the page go".
*Where:* crates/viewer-core/src/viewer/anticipation.rs:365-377; crates/viewer-core/src/viewer/opening.rs:58 (nothing there touches `out`); crates/viewer-confined/src/worker/turning.rs:171-174.
*Against it:* Tried to refute. What the old read brings is dropped by its `Arc`, so no page of the old document is shown. A new document mostly opens on its first page, whose index the read has only after a turn back or an edit there, or where a link names the page. The test of two documents uses two ids.
*Test first:* viewer-confined tests/a_page_still_being_read.rs: `beside(NEXT)` on the endless document, then `beside(Open)` of `three_pages(false)` under the same id with the fragment `page=2`; `read_to_the_end` returns and `shown` is [1]. Today it never returns. Mend: `Out` keeps the `Arc` of its document, and `wants_the_read`, `arrange` and `reads` compare it.

**3453-C08, low. Between a turn away and its thread's end, a read is not in the worker's count of threads, not in the core's rule of one read, and not in the host's memory of what may end the worker.** (a) Turn back to a page that is kept: the answer says that nothing is being read, so the host forgets the page. If the let-go read then ends the worker, no page is blamed, and the next worker may read it ahead. (b) `out` is empty, so `read_ahead` hands out a new read while the let-go one runs: two reads, perhaps of the same page. (c) Where the let-go read had been taken over from a read ahead there are the thread reading, the thread waiting for it, its drawer, the new read ahead and the preparation: one 2 MiB stack more than `BESIDE_STACKS`.

*Rule:* `BESIDE_STACKS`: "one of each"; ADR 10620: "A death while a page is read is blamed on that page", and "the message budget counts three threads beside the pool besides the drawer's"; ADR 10246, two reads never at once.
*Where:* crates/viewer-confined/src/worker.rs:86-92; crates/viewer-confined/src/worker/turning.rs:132-136, 285-312, 480-515; crates/viewer-confined/src/lib.rs:1257-1277, 1419-1431; crates/viewer-core/src/viewer/read_ahead.rs:395-398.
*Against it:* Tried to refute. The time is short unless one step of the read is long. No window meets it today: GTK's asks for no read ahead, and quorra-confined, which does, sends no command beside. It is for the round that joins the two.
*Test first:* turning.rs, as a unit test: a `Turning` whose read is let go and has not ended; `ahead.rested` starts nothing. And in a_page_still_being_read.rs: `beside(NEXT)`, `beside(PREVIOUS)`, kill the worker; the next worker's `read_ahead` is `Nothing`. Mend: `ReadingAhead::start` is asked only where `Turning::read` is none, and the host clears `here` only by an answer that says no thread reads.

**3453-C09, low. `tell_a_waiting_host` is missing where the target is neither Unix nor Windows.** `link.rs` has two modules named `resources`. The new function is in the first alone, and the `pub use` under both names it, so the crate no longer compiles for a target without either.

*Rule:* The module's own words: it exists "so that a worker's confinement paragraph reads the same everywhere and compiles everywhere".
*Where:* crates/confined-transport/src/link.rs:804-865, 868-872.
*Against it:* Tried to refute: the second module's functions were read one by one, and it is not there. No target the project builds takes that module, hence low.
*Test first:* A check of confined-transport for such a target (`wasm32-unknown-unknown`), if its dependencies allow one; otherwise by reading. Mend: the function there too, answering false.

**3453-C10, low. Four parts of the change are held by no test that fails without them.** (1) `Memory::reads` lets the oldest page go: `what_is_remembered_is_bounded` looks at the count alone, which was right before. (2) `Anticipated::stopped`: the worker drops a let-go read itself, so the core's own refusal of a part of a page is never reached. (3) `Turning::start` where the thread is refused: not run. (4) `PACE` and `only_what_the_page_changes` in the courier: not run.

*Rule:* CLAUDE.md principle 1; the brief's question 6.
*Where:* crates/viewer-confined/src/memory.rs, `what_is_remembered_is_bounded`; crates/viewer-core/src/viewer/anticipation.rs:412-415; crates/viewer-confined/src/worker/turning.rs:349-358; crates/viewer-gtk/src/confined/courier.rs:109-118, 236-242.
*Against it:* By reading, not by taking the code out: nothing was run. The tests over the endless page do fail without the change, since a call that waited would not return.
*Test first:* (1) In that test, the pages remembered are the last eight. (2) viewer-core: `read_out`, `let_go_of_the_read`, then `read` and `anticipated`: no event, and `awaits_a_read` is true. (3) worker.rs, in the child process with a lowered `RLIMIT_AS` that `refused_a_thread` already has: `carry_out(GoTo(Next), Until::Now)` answers with page two read and `is_waited_for` false. This is the small form of the draft's doubt 3; a refusal in the middle of a read ends the process, which the test that kills the worker stands for.

## The doubts of the draft

1. **What a taken-over worker can do.** "Still reading" for ever costs the host one short exchange in 12 ms, and Escape ends it. An end nobody
   asked for or said twice does nothing: `read_on` sends nothing where nothing is read, and an answer of the wrong kind is an error. A page of
   another document is no more than it could say before. Sentences in every answer are not bounded: C04.
2. **What the person sees.** The page before leaves the screen when the turn is answered. That is the ADR's choice, stated with its reason, and
   the controls over the page are why. For the first second nothing says the wait; that is `WARN`, as for every wait. The title is untrue in one case: C06.
3. **The memory refusal.** It can be tested smaller, in the child process `worker.rs` already has: C10 (3).

## The orders walked

Each on the page being left and on the page being come to, in the code of the worker, the core, the courier and the window.

- **Held.** A typed value, a save and an undo during a read that goes on; a save's number; a turn and a turn back; a close and another document
  under another id; the worker's death with a value typed, before and after its answer; a `Read` that comes while a batch is out, which takes no
  control's words and no gesture's answer; a note's editor over a restart, with the activation held, sent and answered.
- **Not held.** A box or a file placed on the page come to (C01); anything behind a second turn (C02); select all (C03); another document under the
  same id (C07).
- **Two threads.** They share the document, the fonts and the references behind their own locks, as a read ahead did. The port's lock is not held
  over a read; a face asked for waits for an exchange, and an exchange waits for who stands at the gate, so neither waits for the other for good.
  One screen's read stands at a time but for C02 and C08. In a release build a panic on either thread ends the process.
- **viewer-core.** `searches_beside` is off by default, and `let_go_of_the_read` is called by the worker alone. A read handed out now carries a
  flag: one allocation, and the look at it was there already. `asked_for` keeps the memo's rules as they were. Nothing on the launch or the turn path.

## What round 3452 must know first

- C01 and C02 before anything is built on `exchanged` and `carry_out`.
- C08 is met as soon as a window both asks beside and lets the worker read ahead, which is quorra-confined's case.
- C04's stop belongs in whatever the two windows come to share, and so does C05's `read`.

## Read and not read

- **Whole**: the commit's diff but for `quorra.h`, the teaching stage, `ui-boundary.md` and the fuzz target; `turning.rs`; `worker.rs` 1 to 1045;
  `saves_named.rs`; `memory.rs`; `asked.rs` to its tests; `courier.rs`'s changed functions; `a_page_still_being_read.rs`; ADRs 10619 and 10620.
- **In part**: viewer-confined's `lib.rs` 1095 to 1580; `confined.rs` 1040 to 1375, 1500 to 1650 and 1700 to 1900; `annotating.rs` and
  `speaking.rs`; `kept_edits.rs` 412 to 545, 775 to 1240 and 1632 to 1728; `anticipation.rs` to `ReadOut`; `layout.rs` 160 to 520; `loading.rs` 820
  to 1110; `link.rs` 372 to 872; `progress.rs` from `Speculation`; `read_ahead.rs` 385 to 490; round 3374's plan, its first section.
- **Not read**: the rest of that plan; `quorra.h`'s two mends; quorra-confined, but for whether it asks beside; `heard.rs` beyond what it asks when;
  the plain windows' own loop. Whether a markup key is sent with nothing selected was not traced, so C01 names that way only as sharing the view.

## Fix groups

- G1, the confined GTK window: crates/viewer-gtk/src/confined.rs, crates/viewer-gtk/src/confined/courier.rs, crates/viewer-gtk/src/confined/speaking.rs, crates/viewer-gtk/src/confined/tests.rs, crates/viewer-gtk/src/confined/tests/losing.rs, crates/viewer-gtk/src/confined/tests/speaking.rs, crates/viewer-host/src/kept_edits.rs.
- G2, the worker's reads: crates/viewer-confined/src/worker/turning.rs, crates/viewer-confined/src/worker.rs, crates/viewer-confined/src/memory.rs, crates/viewer-confined/src/lib.rs, crates/viewer-core/src/viewer/anticipation.rs, crates/viewer-confined/tests/a_page_still_being_read.rs, crates/viewer-confined/tests/support/three_pages.rs.
- G3, a whole-page selection that waits for its page: crates/viewer-core/src/viewer.rs, crates/viewer-core/src/viewer/layout.rs, crates/viewer-core/src/open.rs.
- G4, the link where there is no channel: crates/confined-transport/src/link.rs.

No two groups share a file. C03's test stands in a file of G2's, so G3 follows G2 or puts it in viewer-core.
