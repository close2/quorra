# 9469 — An `/XRefStm` on a cross-reference stream is followed, and said

Status: accepted. Session 3158. Answers review 2326's F15. Clauses: ISO 32000-2 §7.5.8.4 (Table 19).

## Context

Table 19 lists the additional entries of a hybrid-reference file's trailer dictionary, and a NOTE in
§7.5.5 says the entry it defines "appears only in the trailer of hybrid-reference files" — a classic
table's trailer. The chain walk honoured the entry on a cross-reference stream section too, reading entries the
standard does not place there, and its comment said "A cross-reference stream may also carry
`/XRefStm`".

## Decision

Followed, and recorded. Ignoring the key is the other reading the standard allows, and it changes what
a file that relies on it resolves; following it changes nothing a reader sees and the record says the
file departed. The new class `XREF_STREAM_HYBRID_POINTER` (§7.5.8.4) is logged at the section's
offset. The comment is corrected and moved, with §7.5.8.4's search order, onto `hybrid_pointer`.

Reopened if a file is found whose stream section's `/XRefStm` names a stream that contradicts the
section's own entries.

Test: `reader_review_2326.rs::an_xrefstm_on_a_cross_reference_stream_is_a_repair`.
