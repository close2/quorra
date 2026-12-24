# 10036 — A submission names the annotations the save writes

Status: accepted. Session 3286. Review 3206 finding W17. Clauses: ISO 32000-2 §12.7.6.2 (Table 240, bit 8), §12.7.8.3.1 (Table 246), §12.7.8.3.4. Extends ADR 1062.

## Context

Table 240's bit 8 has a submitted FDF file include the document's markup annotations. The annotations a person had added were
sent, for the reason Table 246 gives: an update is "performed just before the submission takes place, in order to capture all changes made to the document".
Everything else was read from the file as it was opened. A comment the person had deleted was sent to the server, a moved one
was sent where it had been, and a rewritten note was sent with its old words. Nothing said so.

## Decision

**The FDF states each annotation as a save of this moment would.** `ViewState::as_saved` applies what the save applies to a
dictionary the file states, by the save's own functions: a deletion, a move or a resize, a new primary of its group, typed text
with the producer's `/RC` taken off, a script's `Hidden` bit, a script's closing of a note's window as the note's `/Open`, and `/M` where any of them changed it.

**One added this session goes with what the save says of it**: its `/T` where the reader gave a name, its `/NM`, `/M` and
`/CreationDate`. `ViewState::addition_as_saved` is the one function that states them, for the save and for the submission. The
name goes to the server with the comment because the person signs the comment with it, and the same submission with the file
embedded would carry it.

**The appearance is not among them.** An FDF has no object space of this document, so `/AP` is left out and named as before.

## Consequences

What a person sees removed does not leave the machine by this route.
