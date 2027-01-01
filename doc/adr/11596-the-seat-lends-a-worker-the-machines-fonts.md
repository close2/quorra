# 11596 — The seat lends a worker the machine's fonts where its window says so

Status: accepted. Session 3544. Builds on [ADR 0880](0880-a-port-rather-than-a-permission-what-a-confined-worker-may-be-given-and-by-whom.md), [ADR 11593](11593-a-document-has-a-worker-of-its-own.md); the owner's answer `doc/questions/A24`.

Code: `Seat::lend_machine_faces`; `crates/viewer-seat/tests/the_machines_fonts.rs`.

## Decision

A document that names a font it does not carry is drawn with this machine's where the document is read in the window's process. A worker reaches no file, and without help draws those words with the program's own faces. The port
exists: the worker describes a face, and the window's process answers with an open file or not at all.

**`Seat::lend_machine_faces` turns it on, and it is off until a window calls it.** From then on every worker of the seat is lent them, those that stand, those of documents still to be opened, and one that takes a dead one's place. No document can call it, and
nothing turns it off again: a page drawn with a font is not drawn without it because the window thought better of it. Of a viewer in the window's process it does nothing.

Each window decides as it moves to the confined side. One that does not call it shows such documents differently from today.

Where a font is looked up, the catalogue of this machine's fonts is read at the first description a worker sends and not at the start, as on the other side.
