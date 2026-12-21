# 3143 — The substrate question, measured, and the PDF first

2026-12-21, `pdf-viewer-lane3`, branch `round-3143` stacked on `round-3141`. ADR 9342 (9343 to 9349
unused); question Q2643. Lane 3, `doc/todo/48`'s step 5.

- **Step 4 is closed**: 3136 built and read the disagreement sweep and corrected the gate's hyphen
  rule (ADR 9286); 3139 corrected the 28 doc comments and read `content-hints`. Nothing of it was left.
- **The measurement now asks the gate's question exactly** (`tools/pdf-retrieve/examples/substitution_cost.rs`):
  the gate's population and exemptions, `quote::occurs_in` over normalised text on both sides (the old
  run passed the extraction un-normalised and reported 211), every heading or outline item carrying the
  number (the amended §14.8.4.7.3 is a second outline item), the extraction read twice, as the page
  reads and with §14.8.2.2's artifacts dropped, and the conversion-only residue sorted by which markup
  explains it. `--residue` writes where each miss parts from the extraction, outside the tree.
- **The figures**, all in ADR 9342: every cited clause is an outline item or, for clause 3's three terms,
  a line of its own; of 2 517 blockquotes the gate checks, the extraction with artifacts dropped holds
  2 486, and also the 13 equations `doc/md/` cannot check; the 31 it misses are 23 Markdown list markers,
  3 entities, 2 table cells and 3 more. About 8 s per reading at `--profile gates`, 19 s at `dev`.
- **The finding**: two of the three are misquotations the gate forces. §7.4.5's in `pdf-syntax`'s
  `filter.rs` and §12.3.5.2's EXAMPLE 2 in `pdf-model`'s `collection.rs` lack a minus sign the PDF prints
  and `doc/md/` lost, and `collection.rs`'s test fixture copies the unsigned date. Correcting them fails
  today's gate, so they are listed in `doc/todo/48` and left. The third is §8.3.2.3's U+2044.
- **The decision is proposed, not built** (ADR 9342, Q2643): the PDF first, `doc/md/` second under a
  ceiling of 31 that may only fall. It reverses ADR 0252's one-way dependency, so it is the owner's.
- `doc/todo/48` is rewritten as what is, and is **not** folded into `doc/todo/01`: it reduces to one API
  question only once the migration is built, and that waits on Q2643. `doc/todo/63`'s stale table and
  `doc/verify.md`'s note point at the command and the ADR. A doc comment in `conformance::quote` that
  carried a retired first sentence above `squeezed` lost it.
- Not at `main`: stacked on `round-3141`, which has not landed. No teaching stage rests on the files
  changed (the stamp check passes). No owner audit file edited; no ledger row changed.

**Gates.** `final.sh` on the final source (not at `main`; the stack under it has not landed), over `pdf-retrieve`,
`conformance` and `spec-errata`, the changed crates and every reverse dependency: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 100 (622 of 623; the one failure is `records`, which waited on this paragraph; audit-diff expected 0),
rustdoc 0, conformance 0 without `records`, fuzz 0. The two stamps are equal. Then `records` alone, on this paragraph:
exit 0.
