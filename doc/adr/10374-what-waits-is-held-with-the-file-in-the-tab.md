# 10374 — What waits for a tab is held with the file that stood in it

Status: accepted. Session 3360. Review 3359's C05. Builds on ADRs 10262 and 10348.

Code: `crates/viewer-host/src/in_order.rs` (`Tab`, `Front`), `kept_edits.rs`.

## Context

A save, an undo, a print, a conversion, a file attached and the document's own levels are made out of no answer of the
viewer. They are meant for the tab that was chosen, and were held with its name. A tab keeps its name when another
file opens in it: an undo asked for in one file then undid nothing, or something, in the next, and a file was attached
to a document the person had not seen.

Seven commands name their document themselves, among them a server's answer to a form and the word that a save is on
the disk. They were carried out whatever stood under the name.

## Decision

**A command that is for a tab is held with the file that stood in it**, and is not carried out where another stands there.

**So is one that names its document**, which may be in front or behind.

**What a person did is said when it is not carried out; what the program tells itself is not.** That a server did not
answer, or that bytes reached the disk, went with the file it was about.

A tab in which nothing has opened yet has no file, and what waits for it is for the first that opens.

## What shows it

`crates/viewer-host/tests/what_waits_was_given_for.rs`, whose table has every command of the kind.
