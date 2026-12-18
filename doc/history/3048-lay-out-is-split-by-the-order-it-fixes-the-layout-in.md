# 3048 — `lay_out` is split by the order it fixes the layout in

2026-12-18, `pdf-viewer-lane3`, branch `round-3048` on `main` `dd62f2eb5`. ADR 8589 (8590 to 8596
unused); no question. Lane 3, general, bottom-up from `doc/todo/`.

- **Taken** (`doc/todo/74` item 16): `linearize.rs::lay_out`, 418 lines under a `too_many_lines`
  expect, split into `lay_out` — the steps in the order each fixes what the next needs — and
  `cut_parts` (§F.3.1's kept-out objects, then `parts_four_and_six` for §F.3.5 and §F.3.7, parts 7
  and 8, and `part_nine_runs` for §F.3.10), `number_items` (§F.3.1, §F.3.6), `render` (§7.6.2,
  §14.4), `Entries` (§F.4.3), `page_entry` (§F.4.2) and `extended_identifiers` (§F.4.6), with the
  structs `Cut` and `Numbering` (ADR 8589). `lay_out` is 115 lines, under clippy's limit; its
  `too_many_arguments` expect stays, with the half of its reason that still holds. `place`'s
  `Boundaries` and `Walks` did not fit: they describe the walks, and nothing here walks.
- **Proof**: the multiset of code tokens and comment words, before against after — removed code
  is four `|` (two closures now a method and a function) and the old expect; the tally's compressed
  count reads a list's length where it read the same sum. A probe linearised the corpus through
  `pdf_transform::apply` in both shapes, built from `git archive main` and from the change: 3050
  outputs from 1525 documents and 132 refusals, length and hash identical line for line.
- **Ledger**: Annex F's rows unchanged, still naming `linearize.rs`; no row added or moved.
  **Teaching**: no stamped stage reads the file.
- **Not reached**: `function.rs::apply_operator` (`pdf-colour`, the next layer up). It is the
  PostScript calculator's per-operator step, on every sample a type 4 function evaluates, so a
  split owes a benchmark beside the multiset — principle 2's rule for a hot path.
- **Premise that did not hold**: none.

**Gates.** `final.sh` over `pdf-syntax` and its 37 reverse dependencies, stamps equal: fmt 0, clippy
0, bins 0, Windows lint 0, nextest 0 (11 922 of 11 922; audit-diff failed 0, expected 0), rustdoc 0,
conformance 100 (560 of 561: this paragraph's placeholder), fuzz 0, `pdf-model` corpus 0,
raster_golden 0, drawn_while_read 0. Then conformance alone, rerun on the record after this
paragraph: exit 0 (561 of 561).
