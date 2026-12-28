# 11110 — The word *valid* says in the same breath what became of the document

Status: accepted. Session 3465. Findings F1 and F4 of session 3460. Clauses: ISO 32000-2 §12.8.1, §7.5.6, §12.8.2.2.2.
Amends the words of ADR 3937, not its verdict.

## Context

An approval signature with no transform restricts nothing, so ADR 3937 lets the word stand whatever a later save changed. The sentence
that said the word went on *the document has not changed since it was signed*, over a page whose sum had been replaced. Two sentences up,
*so nothing changed after signing* stood directly under *616 bytes were appended after that signature*.

§12.8.1 has the digest cover the byte range. An update (§7.5.6) stands outside it, and the digest says nothing of one.

## Decision

1. **What the digest shows is said of the bytes it covers**: *none of those bytes changed after signing*. The closing paragraph's first
   question is worded alike.
2. **The sentence with the word says what became of the document**, from the comparison that is made in any case (`Since` in
   `viewer-core/src/notes.rs`). There are five answers: nothing was appended; what was appended changes no object; it holds nothing that Table 257
   counts as a change at its strictest level; it changed so many objects, and then *it speaks for the document as it was signed and not
   as it is now*; or the two were not compared.
3. *The document has not changed since it was signed* is said of the first alone.
4. The verdict stays what it was.

## Consequences

A second signature is told as a change too. It is one, and its appearance may draw over the page. How loud a change should be said is a
question of the plan (ADR 10905, 11105), which is not accepted, and nothing of it is built here.

Tests: `a_page_changed_after_signing_is_never_called_unchanged` and `an_update_that_changes_nothing_is_told_as_no_change` in
`viewer-core/tests/signature_binding.rs`.
