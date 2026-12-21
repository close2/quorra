# 9367 — A refused role map names each type it waits on

Status: accepted. Session 3146. A follow-on to ADR 1990 section 6 and ADR 6199. Clause: ISO 19005-2 section 6.7.3.4
(paraphrased: every non-standard structure type maps, through the role map, to a standard one).

## Context

The next site of the `archive_unbuilt` ranking past the owner-held ones (Q2608's 4f and 4e `preserve`s, Q2637,
Q2645) is `logical-structure/role-map-terminates-at-a-standard-type` at 2a: 12 pdf.js and `doc/corpora` documents,
18 of the veraPDF corpus. The census counts it unbuilt only because the three shipped profiles that answer it state
`role-map = { }`, a table for the operator to fill in; the `supply` itself is built (ADR 1990).

**The judge is right on every witness.** The pdf.js and `doc/corpora` documents end at `Article` (four), `Footnote`,
`Redaction`, `Lbody` (forty-eight elements, a mis-cased `LBody`: §7.3.5 makes names case-sensitive), `Artifact`
(PDF 2.0's type, which ISO 32000-1 does not define), and MathML elements or PDF 2.0 types in a namespace; the veraPDF
files are built to fail the row. Which standard type each of these means is the producer's, so no restatement is
derivable and nothing is guessed: the refusal stands.

What the refusal did not do is the one thing the catalogue's own interaction asks of it
(`doc/pdf-a-conversion-limits.md` section 5.1 step 3, an Ask listing each unmapped type): it said what a `role-map`
is and never which types it has to name. Those names are in the file and nowhere else, so an operator had to open
the structure tree to write the table.

## Decision

A conversion whose decision at the row is a refusal reports `Conversion::unmapped_types`: each type the validator
found an element ending at, with the elements counted, leaving out a type the operator's `role-map` maps to a
standard type or the preset they named answers. It is read off the judge's own findings, which are named by the type
the chain ends at, so the list is exactly what the refusal waits on. A name standard in either namespace reached a
finding only because part 2 names ISO 32000-1's list, so it is marked as a type only PDF 2.0 defines (ADR 5857). The
rendered report lists them under the refusal; the JSON report carries `unmapped_structure_types`.

Nothing else moves: no profile, no decision, no output.

## Consequences

- An operator reads the types to map off the first refused conversion, and a partly written table is answered with
  what is still missing.
- Test: `tests/archive.rs`'s `the_role_map_refusal_names_each_type_the_operators_table_has_to_answer`, failing with
  the list left empty.
- Left: section 5.1 step 3 also has the Ask offer the standard types each could map to; the report names the
  types and not a choice among ISO 32000-1's list. And an element stating no `/S` that is not standard makes `roles::entries` refuse the whole supply although the
  validator passes it over; none of the thirty witnesses has one.
