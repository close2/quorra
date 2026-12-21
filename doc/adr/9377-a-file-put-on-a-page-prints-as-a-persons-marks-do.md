# 9377 — A file put on a page prints as a person's marks do

Session 3147. Status: **accepted**. Context: ISO 32000-2 Table 167 (bit 3, `Print`), §12.5.6.15;
ADR 0196's choice of `/F 4`; review 2379 finding N10. Code:
`crates/pdf-model/src/attachment/filing.rs` (`file_attachment_annotation`). Tests: `pdf-model`
`saving::what_a_person_made_says_when_it_was_made_and_what_it_is_called`, `filing::tests`.

## Context

`add_markup` and `add_free_text` write `/F 4`, Table 167's `Print` bit, as a recorded choice: the
flag's own default is "never print the annotation", and a person who marks a document up to send it
on means the mark to survive printing. The file attachment annotation written for a file a person
puts on a page wrote no `/F`, so its icon was drawn on the screen and left off paper, and nothing
said why this subtype differed.

## Decision

`file_attachment_annotation` writes `/F 4`, for the same reason. The function is shared, so the
transform's `attachments --attach` writes it too: there also a person chose the page and the place.

## Consequences

The icon of a file attached to a page is printed. A person who wants it on screen only clears the
flag in a tool that edits flags; nothing here hides it.
