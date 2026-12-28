# 10548 — A save has a number, and the word that it is on disk names it

Status: accepted. Session 3401. Review 3349's F01. Builds on ADRs 4172, 8415, 9743 and 10158. ISO 32000-2 §7.5.6.

Code: `crates/viewer-core/src/saves.rs` (`SaveNumber`, `Waiting`), `open/edits.rs`, `viewer/editing.rs`;
`Event::{Saved, Appended, FreshCopy}`, `Command::Written`; `crates/viewer-confined/src/protocol.rs` (`PDFVCF41`);
`crates/viewer-host/src/kept_edits.rs`; `quorra_event_save` and `quorra_written_save`.

## Context

The viewer hands a save's bytes to its host, and the host says when they are on disk. The word named the document and not
the save. With two saves in flight, and an edit between them, the word for the first was taken as the word for the second:
the unsaved mark went away while the work of the second was in no file, and a window closed without asking.

The list a confined window keeps, to make edits again in a new worker (ADR 9743), had the same fault: one save's word
dropped the edits of the other.

## Decision

**Each save gets a number as it is handed over**, from 1, and `Command::Written` names it. The viewer keeps what each save
held, for the saves whose word has not come. The newest save known to be on disk decides the mark: an older one's word
that comes later changes nothing.

- The first of two fails: the second's word clears what both held, because an update holds everything before it.
- The second fails: the work since the first stays unsaved, and closing asks.
- An edit between the two is in the second only.
- The document is closed while both wait: the mark is on, so the person is asked.
- A worker dies between them: what was handed over and written is on disk; the rest is in the kept list and is made again.

**At most sixteen wait.** Past that the oldest is forgotten, and its word then clears nothing. Forgetting errs to asking.

**A number that is of no waiting save does nothing.** A worker is not trusted: the confined window keeps its own order of
the saves it asked for, a number that comes twice keeps its earlier place, and one made up takes no edit off the list. A
worker can still say that a document is not dirty. That was so before, and only the number is guarded here.

**`Command::OnDisk` forgets the saves that wait**: everything is on disk by then, and a word from before it must not bring
an older state back. Numbers begin again in a new worker; the words of the old one's saves are not sent to the new one.

## The C interface

`quorra_event_save` reads the number off an event and `quorra_written_save` names it. `quorra_written` stays and speaks of
the last save handed over, which is right for a caller that writes each save before it asks for the next, and the header
says so. Only functions and one constant are added in this change, so `QUORRA_ABI_VERSION`, which guards the layout of
structures, stays as it is.
