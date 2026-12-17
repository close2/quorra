# 3012 — Overlap conforms as written, and an operator inside BX/EX goes with its operands

2026-12-17, `pdf-viewer-lane4`, `round-3012` (`main` at 7a2a4cb60), a normal round (lane 4). ADRs
8301, 8302.

- **ADR 8301, the judge's reading.** OpenType 1.9.1's `cmap` page and the TrueType Reference
  Manual's both state only that format 4's segments are "sorted in order of increasing endCode
  values", and both define the search. Neither forbids overlap in format 4; OpenType forbids it for
  format 12's groups alone. ISO 19005-2 section 6.2.11.2 holds a program to those texts. So overlap
  with strictly increasing `endCode`s conforms as written: the judge names nothing, and the archive
  copies the program. `read-fonts`' containment search is a reader's departure, answered for drawing
  by ADR 8205's loader repair. Tests: the judge on a segment that holds an earlier one, and the
  restatement cutting it to the codes past the earlier end.
- **ADR 8302, the fence amended.** §7.8.2 and Table 33 have unrecognised operators "(along with
  their operands)" ignored inside a compatibility section, so taking both out moves no mark. `as_drawn`'s
  walk counts the open `BX` sections (a form starts at none) and writes such an operator with its
  operands as one white-space character, under `content-as-drawn` and the proof by drawing (ADR
  3558). Outside a section, an operator with operands before it stays fenced by name. The two
  refusal sentences and `doc/pdf-a-conversion-limits.md` section 5.2's closed list name it. Fixture
  outputs: veraPDF passes both (2b, 4).
- **Census** (`archive_corpus`, a binary built with `as_drawn.rs` at `main` and one with it changed):
  pdf.js and `doc/corpora` under both shipped profiles, identical (operator row: 1, 3, 1, 3 and 6
  documents across the target and profile lists); the veraPDF corpus, identical (no operator
  refusal). 0 documents move. The corpus's only `BX` sections hold an operator with no operand
  (`6-2-2-t01-fail-c`, Isartor `6-2-10-t01`), which ADR 3698 already writes.
- Ledger §7.8.2 and §9.9: tests and a note each, implemented → implemented. Teaching: pdfa
  *Stage 2* (it rests on `decision/`) re-read whole, no correction, stamped. Audit files: none.
- Left, in order: the owner's answer to Q2501; the operator row's outside half (fenced by
  argument); 9 real documents still meet the fence there.

**Gates.** `final.sh` (stamp e6a2bb5c419e575a, equal at start and end): fmt, clippy, bins, windows,
nextest (4 377 passed), audit-diff (failed 0, expected 0), doc, gates bins, archive_corpus: each 0;
conformance 100, failing on this placeholder alone. Conformance rerun alone after this paragraph:
see the round's report. `pdf-font`'s edit is two test modules, so `pdf-model`'s walks are not owed.
