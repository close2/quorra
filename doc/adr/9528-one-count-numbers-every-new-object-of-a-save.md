# 9528 — One count numbers every new object of a save

Session 3175. Status: **accepted**, built in `crates/pdf-model/src/view.rs` (`ViewState::next_number`) and
`crates/pdf-model/src/view/writing.rs` (`Update::beside`). Answers review 3170's C01. Extends ADR 2362.

## Context

A person's annotations and attachments get their object numbers when they are made. A save numbers more objects: the
`/EmbeddedFiles` tree, appearances, appended pages. Both counts began at the document's next number, and each writer
reserved the numbers it knew of when its turn came. `write_filings` allocated the tree before `write_additions` had
reserved the annotations, so an attached file and a highlight shared a number and the file was lost from the saved
document with nothing said. Eleven of the 134 sets of changes the new test saves lost one this way.

## Decision

The state holds the count of the numbers it has handed out, and the update's count begins where that one ends.
`Update::reserve` is gone: no writer has numbers to announce, so the order of the writers cannot matter.

`crates/pdf-model/tests/one_numbering_per_save.rs` saves every ordered pair of the twelve kinds of change and all of
them at once, and reads each back. Its `qpdf` half, run by hand, checks the same files with qpdf.

## Rejected

*Reserving everything at the start*: the same result today, and a second list to keep beside the state's.

## Consequences

A number handed out and given up (a file attached and detached while another addition is held) is a gap in the numbers of
the saved file, which §7.5.4's subsections allow.
