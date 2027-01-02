# 11723 — There is one GTK window

Status: accepted and built. Ends what ADR 5005 began in `viewer-gtk`, and `--former-confined-window`, which ADR 11640 kept for a while. Session 3562.
Clauses: none.

## Context

`viewer-gtk` had two windows. The ordinary one reads documents through `viewer-seat`, in its own process or, with `--confined`, in a worker for each. The other was written for the confined boundary alone, before the seat. Each feature was
built twice or was missing in one, and most faults that were found in the second were such a difference.

## Decision

**The second window is gone**, with its switch, its courier and its tests. Before it went, each behaviour that only its tests held was given a test of the ordinary window over workers, or of the seat. The record of session 3562 has the table, test by test.
Three things were found to be missing in the ordinary window and were built: the check of a saved file (ADR 11720), the limit for a document that keeps asking (ADR 11722), and the end of a search whose pages do not grow fewer, which now
stands in the seat (ADR 10556). Two more could be known only by asking a worker and are known without (ADR 11724).

**The ordinary suite of the window runs twice**, in one process and with `QUORRA_TESTS_CONFINED=1` over workers. A difference between the two is a failed test.

## What does not change

Without `--confined` the window reads documents in its own process, as before. `quorra-confined`, the window of winit, stands until `quorra` has its seat over workers.

## Who holds what the former window's tests held

*Both sides* is the suite of the ordinary window, run in one process and again with `QUORRA_TESTS_CONFINED=1`. *Seat* is `crates/viewer-seat/tests`. *Over a worker* is `crates/viewer-gtk/src/host/over_a_worker_tests.rs`. A name in italics without a file is a test there.

| tests of the former window | held now by |
|---|---|
| `tests.rs`: both payload arms, a key turns the page | Seat, `both_sides.rs`, which asks every question of five documents on both sides; both sides, the whole suite |
| `tests.rs`: a page still being read is left by the next key, and waited for from its own turn; Escape ends a busy worker; Escape takes the drawing thread back | Over a worker, *a page without end is left and its worker is ended*; Seat, `behind_a_pipe.rs`, *a page without end holds back only what it would say*; `viewer-host`'s `drawing.rs`, *a newer request for a page takes the thread back* |
| `tests.rs`: a worker killed mid page is replaced at the reader's view | Seat, `a_worker_that_dies.rs`, *at rest* and *at work* |
| `tests.rs`: page one's marks on the graphics device | Over a worker, *a page that crossed is drawn on the graphics device* (new) |
| `tests.rs`: a selection is drawn and copied; find reads the document | Seat, `both_sides.rs`; both sides, `late_answers_tests.rs` and `search_tests.rs` |
| `annotating.rs`, 4, and `arranging.rs`, 3: text boxes, carried files, notes held, moved, resized and deleted | both sides, `chrome_tests.rs`, `late_answers_tests.rs`, `note_box_tests.rs`; Seat, *the edits and their undoing come back* |
| `archiving.rs`: *Shift + A*, its stop, the offered copy | both sides, `archive_in_the_worker.rs`; `viewer-host`'s `archiving.rs` |
| `archiving.rs`: an update that does not extend the document is not written | Over a worker, *a file of the worker's own is not written* (new) |
| `asking.rs`: a restriction's yes and no, and a yes about a file that was replaced | both sides, `chrome_tests.rs`; `viewer-host`'s `asker.rs` and `question_queue.rs` |
| `asking.rs`: a script's beep and console | `viewer-confined`'s `scripts.rs`; the sentences are shared and the window says them the same whoever reads |
| `asking.rs`: one question waits for another, a withdrawn one makes way, a long one is cut | `viewer-host`'s `question_queue.rs`. The ordinary window of GTK puts a question beside another and not behind it, as it does in one process |
| `asking.rs`: a print with many losses | both sides, `print_losses_tests.rs` |
| `asking.rs`: a document that keeps asking, a key held down, a field left, a click in the side panel | Over a worker, the four of the same names (new; the limit is new there too) |
| `asking.rs`: a search begun twice goes on, one nobody began does not | `viewer-seat`'s `steps.rs` (new; the limit is new there too) |
| `files.rs`: a go-to in another file, launches, imports, embedded files and what is refused of them | Seat, `a_link_opens_beside.rs`; Over a worker, *a link opens a tab with a worker of its own*; `viewer-host`'s `launch_documents.rs`, `fetch_import.rs`, `embedded_documents.rs`, `policy_errors.rs`, `host_mappings.rs` |
| `filling.rs`, 10: values, boxes, options, what waits behind a batch, a note's popup | both sides, `turned_controls_tests.rs`, `choice_rows_tests.rs`, `late_answers_tests.rs`, `note_box_tests.rs`; Seat, `both_sides.rs` |
| `form_scripts.rs`: a form's calculations | Seat, *an invoice is the same on both sides* |
| `identity.rs`: the password, the name, the controls and the save of a linked file | Over a worker, *a link opens a tab with a worker of its own*; Seat, `a_link_opens_beside.rs`, three tests |
| `identity.rs`: a list, a pointer and an editor of one file are not put over the next | `viewer-host`'s `what_waits_was_given_for.rs`; the window's sitting, both sides |
| `losing.rs`: an unsaved edit is marked, and a close over it, or over one that is not answered, asks | Over a worker, *a close right behind a change asks*; both sides, `typing_tests.rs` |
| `losing.rs`: undo and redo; a worker that dies is followed by one that has the edits; in one tab only; of an encrypted file | Seat, `a_worker_that_dies.rs`; both sides, `undo_words_tests.rs`; Over a worker, *a password and a page reach every worker of the document* |
| `losing.rs`: a file another program wrote to is not given the edits | Seat, *a file another program wrote to is not given the edits* (new) |
| `losing.rs`: a no to a dead worker's question is not sent to the next, four | `viewer-seat`'s `numbered.rs` and `kept_edits.rs` |
| `losing.rs`: what ends the keeping of edits, and what is put back after the window itself ended | `viewer-seat`'s `kept_edits.rs`; `viewer-host`'s `edits_made_again.rs`; both sides, `typing_tests.rs` |
| `losing.rs`: a print job and a closed window | Seat, *a print goes on in the new worker*; both sides, `print_losses_tests.rs` |
| `losing.rs`: a restart writes over nothing typed and takes no editor | Over a worker, *words being typed outlive their worker* |
| `media.rs`, 4, and `pictures.rs`, 3 | both sides, `played_here.rs` and `shown_here.rs` |
| `opening.rs`: a password typed, a prompt closed, a fragment's page | Over a worker, *a password and a page reach every worker of the document* |
| `opening_scripts.rs`, 4 | Over a worker, *the opening scripts run once in each worker and over no edit* (new) |
| `panels.rs`, 7 | Seat, `both_sides.rs`; both sides, `opening_panel_tests.rs` and `chrome_tests.rs` |
| `pointer.rs`, 3, and `pressing.rs`, 2 | Seat, `both_sides.rs`; both sides, `turned_controls_tests.rs` and `note_box_tests.rs` |
| `printing.rs`, 4 | both sides, `print_losses_tests.rs` |
| `saving.rs`, 2 | both sides, `typing_tests.rs` |
| `speaking.rs`, 3 | Seat, `both_sides.rs`, for what is read; when it is gathered is the window's, the same whoever reads |
| `standing.rs`, 3 | `viewer-host`'s `stand_in.rs`; both sides, `stand_in_tests.rs`; `viewer-confined`'s `a_page_still_being_read.rs` |
| `tabs.rs`, 1 | Over a worker, *a link opens a tab with a worker of its own* |

What tested the former window's own courier, its batches and its strip went with them.
