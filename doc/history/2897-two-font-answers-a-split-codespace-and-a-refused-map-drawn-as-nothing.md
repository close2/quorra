# 2897 — Two font answers: a split codespace, and a refused map drawn as nothing

Lane 4, `round-2897` on `main` (`13985a7dc`), in two parts with a handover; ADRs 7381 and 7382; the
owner's `doc/questions/A2379` and `doc/questions/A2370`.

**A2379, option (b) (ADR 7381).** `6-2-11-4-1-t02-fail-e` and its part 4 twin show `(#)` under
`Identity-H`: §9.7.6.3 draws the one-byte code as CID 0. The encoding is restated as an embedded CMap
that keeps the two-byte codespace for every other first byte and states `#` as a one-byte range sent to
ADR 2622's fresh CID, only where no shown string holds a code the byte begins (`cut_bytes`, and a proof
that splits every shown string with both encodings). Loss `unshown-codes-re-split`.

**A2370, option (b) (ADR 7382).** A `CIDFontType2` whose `/CIDToGIDMap` is a name other than `Identity`
(Table 115 admits only that one) is refused by this reader and drawn from its widths alone. `cut_program`
now names such a program (`refused_map`, the producer's value on `CutProgram`, which is no longer
`Copy`), and ADR 2830's route writes a program whose every shown glyph draws nothing, reached by a map
stream. The preparation asks for the substitution when the row names such a font, and the row accepts
exactly the fonts it wrote. Loss `refused-map-as-drawn`; the value is in the report (text and JSON) and
in `xmpMM:History` (`7 0 R stating /NoIdentity`).

**Witnesses.** A2379's two and A2370's four convert under `as-shown` and `as-if-printed`; veraPDF passes
all twelve outputs; page 1 renders identically to the source.

**Tests.** `cid_notdef_glyph.rs`: one test converts at the loss, one keeps the refusal.
`cid_to_gid_as_read.rs`: the old refusal test is replaced by three tests (three names, the loss withheld,
the history); `outright_classes.rs` now expects the loss withheld. **Ledger.** §9.7.6.2, §9.7.6.3, §9.7.4.1 and §9.7.4.2 stay `implemented` and gain code and tests.
**Docs.** `pdf-a-mitigations.md`, `pdfa-remedies.md`, the three profiles. **Teaching.** All six stages of
`how-a-document-becomes-pdfa.md` re-read and stamped; Stages 2 and 3 now say that the substitution
answers the map row, and Stage 3 lists the new remedy.

**Gates.** `final.sh` on the final source (stamp `caea934cbcc04449`, equal at start and end): fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (3571 passed), audit-diff 0 (0 failed, 0 expected), doc 0, fuzz 0,
gates_bins 0, pdf-archive corpus 0, archive_corpus 0 (8 passed); conf 100 on this record's placeholder
alone, and conformance rerun after this paragraph was written: 0 (540 passed). The first run (nextest 100) caught
`outright_classes`' old refusal test, a Table 115 quote cited under §9.7.4.2, and a stale ledger test.

**Left, in order.** Round 2889's six pdf.js CFF refusals (`compact-font-programs-follow-their-format`).
