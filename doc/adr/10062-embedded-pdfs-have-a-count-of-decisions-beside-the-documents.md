# 10062 — Embedded PDFs have a count of decisions beside the document's

Status: accepted, 2026-12-24; built in `decisions.rs` and `derived.rs`. Amends ADR 9983. Context: review 3290, finding
C10. Tests: `decisions.rs`, `tests/archive/drawn_attachments.rs`
(`embedded_files_take_none_of_the_documents_own_decisions`).

## The question

ADR 9983 gives one document 96 decisions, over everything a conversion tries. A PDF embedded in it and laid out as pages
is converted by itself, and its decisions came out of the same count: up to 64 such files, and all of them again each
time the document was tried with other fonts redrawn. A document could be refused, or lose a page's text, for what it
carried and not for what it is.

## Decision

1. **The document's 96 are its own.**
2. **The embedded files share 96 of theirs, and each has four whatever the others took**: its first decision, two turns
   of pictures and one row weighed. 64 files, which is how many are laid out as pages, have those four, so all of them
   together are let ask for 352. Past that each has the one decision no conversion does without.
3. **An embedded file is converted once for a conversion**, however often the document is decided. What it came to is
   kept by the SHA-256 of its bytes, the part it is converted to and what was left of the budget, up to 64 MiB of files.

## Cost

The bound on a hostile file is 448 decisions rather than 96, of which 352 are of files each held to the budget that is
divided among them (ADR 2539). For any document that converted before, point 3 makes it fewer.
