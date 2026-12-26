# 10338 — A save looks for every mark before it hands over a file

Status: accepted, 2026-12-26. ISO 32000-2 §7.5.6, §12.5.2, §7.7.4. Extends ADRs 9527 and 10327. Code: `crates/pdf-model/src/view/writing/unheld.rs`,
`SaveError::Unheld` in `crates/pdf-model/src/view.rs`. Tests: the module's own, `crates/viewer-core/tests/every_edit_is_saved.rs`.

## Context

Reviews 3344 to 3350 found one fault in several shapes: a save that lacks something the person did, and an unsaved mark that comes off. Each was mended where it
stood. The question was whether one check, in the one place every save goes through, holds the class.

## Refuting the first idea

Reading back the bytes was asked for, and does not stand:

- **Cost.** The whole file is opened again at every save. A file on disk is saved by its section alone (ADR 10158), so its bytes are not in memory to be read.
- **Encryption.** A copy at revision 6 opens with passwords the save should not hold on to, and a carried handler with a password it never had.
- **Numbers.** A copy numbers its objects afresh, and the log names the old ones.

## Decision

**The save reads back the objects it is about to write.** All forms of a save are made of one set of objects over the file's, in the log's own numbers and in the
clear. After it is made, `unheld` looks for each mark by the way a reader reaches it: the page's `/Annots` lists the annotation, and the annotation is still of its kind;
the name tree names the file; the page no longer lists what was deleted. What is missing is `SaveError::Unheld`, by name. Nothing is handed over and the mark
stays on.

That the objects reach the bytes is the writer's own to answer for: an update writes the set it is given, and a copy refuses to lack one (ADR 10327). A refusal
of theirs comes first, since one of them has a copy to offer.

**Cost.** For each mark, one look at its page and one pass over that page's list; for an attached file, one reading of the name tree, which the writer has just
made. Nothing is opened, decoded or copied. On ISO 32000-2's own file (19 MB, 101 318 objects), with an attached file and one or a hundred notes, in a release build on
a heavily loaded machine: 3 to 9 ms beside 66 to 171 ms for making the bytes, and 24 to 55 ms at the first save. It runs at a save and at no other time.

**What it does not ask is a field's value.** The check would be the writer's own expression a second time, so it could only agree. If it were ever wrong, the
person could save nothing.

**So a test stands beside it**, over the bytes: every act (put, move, resize, delete, retype, answer, attach, fill, and the undo and redo of each) on every kind of page
(the file's own, one made of a template, one brought from a second file) of every kind of file (healthy, rebuilt, cut short, encrypted, signed, with usage
rights stated three ways), through a save and a second reading.

**What neither sees** is an edit refused before it entered the log. The test asks for the sentence there.
