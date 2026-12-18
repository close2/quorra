# 3051 — the calculator's operators are routed by Table 42's rows

2026-12-18, `pdf-viewer-lane3`, branch `round-3051` on `main` `fc4c65c98`. ADR 8613 (8614 to 8620
unused); no question. Lane 3, general, bottom-up from `doc/todo/`.

- **Taken** (`doc/todo/74` item 16): `function.rs::apply_operator`, 352 lines under a
  `too_many_lines` expect, split by ISO 32000-2 §7.10.5.2's Table 42 into a router of one arm an
  operator and `arithmetic_operator` (§B.2), `relational_boolean_or_bitwise_operator` (§B.3) and
  `stack_operator` (§B.5); `pop`, `unary` and `binary` moved to the module. The conditional row is
  `compile_block`'s jumps and never reached the function.
- **Measured, because it is a hot path**: callgrind over the evaluation loop alone, every type 4
  function of `doc/corpora-own` and `doc/pdf.js/test/pdfs` on a grid of its domain, `main` against
  the change under the release profile. The first split, three or-patterns, was +2.70%: inlined, but
  matching the operator twice. One arm an operator was +1.22%, because the arithmetic row stopped
  being inlined. With the row functions `#[inline(always)]` it is −0.25% (401 966 624 to 400 973
  109); the figures are in the router's documentation and ADR 8613.
- **Proof**: the multiset of code tokens and comment words, before against after — the only code
  tokens removed are the old expect's lint name and reason; and a probe that evaluated every type 4
  function of the in-tree corpora and the SafeDocs and openpreserve caches over a fixed grid, built
  against `main` and against the change: 4 498 functions from 2 097 documents over 840 447
  points, every output bit and fault identical.
- **Ledger**: §7.10.5 and §7.10.5.2 (`implemented`, unchanged; they name `function.rs`).
  **Teaching**: no stamped stage reads the file.
- **Premise that did not hold**: that a split costs nothing once inlined — the first one was inlined
  and still matched twice.
- **Next, by the same walk**: the lowest layer left in item 16 is `pdf-model`'s `run_text_op`
  (`content/run/text_ops.rs`), on the text path, so it owes a benchmark too; not reached here.

**Gates.** `final.sh` over `pdf-colour` and its 33 reverse dependencies: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (9 873 of 9 873; audit-diff failed 0, expected 0), rustdoc 0, conformance
100 (one failure: this paragraph's placeholder), fuzz 0, `pdf-model` corpus 0, raster_golden 0,
drawn_while_read 101 — `bug1771477.pdf`'s resident raster bytes differing between the two readings,
a document with no type 4 function, as in round 3021 — and 0 rerun alone (2 of 2). The stamps differ
only by this record's `git add -N` after the start; no source changed. Then conformance alone, rerun
on the record after this paragraph: exit 0 (561 of 561).
