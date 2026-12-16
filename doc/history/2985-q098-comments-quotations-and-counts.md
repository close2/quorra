# 2985 — Q098: the display link's SAFETY comments, the Arlington counts, the ring copy's hazard, XFA prose paraphrased

2026-12-16, `pdf-viewer-lane5`, branch `round-2985` on `main` `f0e36bc1d`. No ADR (8085 to 8092 unused); one
question, Q2486. Lane 5, the second audit lane, queue Q098 from the back, the comment half. Each finding was
re-read on `main`; all held. Comments, quotations and counts only: no behaviour changed.

- **2485-O04**: `viewer-display-link/src/macos.rs` states what its three bare `unsafe` sites rely on — the
  superclass and its absent `Drop`, `beat:`'s selector signature and thread, and the `NSObjectProtocol` impl.
  **O05**: the frame-rate comment reads "would" and cites ADR 2857 decision 1. The file is macOS-only: it is
  read and `rustfmt`-checked here, not built.
- **2485-O07**: `pdf-spec`'s module comment drops the five counts for `KEY_COUNT` and the `awk` over the TSV
  columns that counts a predicate column (it reproduces 192, 113, 315, 593 today). The 3983 in `pdf-archive`'s
  5.1 reason was already gone.
- **2485-O09**: `shared_mapping.rs` says what its argument is about — *what arrives* — and that it is not an
  argument that a plain copy of memory another process writes is race-free. The code is unchanged; the choice
  between that stated position and a volatile or atomic copy is `doc/questions/Q2486`, with a recommendation.
- **2489-Z12**: the XFA 3.3 sentences quoted in `pdf-model/src/xfa/package.rs`, `xfa-form`'s `template/event.rs`
  and `locale.rs` (pages 859, 149, 861, 954, 947) are prose now. **Left**: `xfa_citations` was not extended to
  inline quotation — a one-line census finds 97 other comment lines in 39 files quoting a run of four or more
  words that appears verbatim in `doc/md/XFA-3_3.md` (`merge.rs`, `layout/*`, `config.rs`, …), so the gate would
  fail on them, and whether the notice (ADR 2877) forbids all of them is the owner's reading.
- **Left of Q098**: nothing but Z12's remainder and Q2486.
- **Ledger**: no row changed; no clause's code touched. No owner audit file edited; no teaching stage names a
  touched file (`every_stamped_stage_was_read_after_its_files_last_changed` passes).

**Gates.** `final.sh` (`-p` the five touched crates and every reverse dependency, 43 crates; pdf-model's corpus walk,
`raster_golden` and `drawn_while_read` at `--profile gates`; `pdf-spec` doctests; fuzz check), stamps equal: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (10242 of 10242; audit-diff failed 0, expected 0), rustdoc 0, doctest 0,
corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0; conformance 100, its one failure this paragraph's placeholder
(`every_record_since_the_rule_states_its_gates`). Conformance alone, rerun on this record: 0 (559 of 559).
