# 2878 — A permanent identifier kept only where it is one, and three shown `.notdef`s answered

Lane 4, `round-2878` on `main` (`0f0600c62`); ADRs 7229 to 7232, Q2379.

**The file identifier** (todo 72 §4 group 2). `6-1-3-t01-fail-b` states `/ID [<><>]`. The whole-file
rewrite kept the source's first element as §14.4's permanent identifier (ADR 3971), so the empty
string went back into the trailer and the second verdict refused the output at 2b and 4. ISO 32000-2
Table 15 says each identifier is at least 16 bytes long. `kept_permanent_identifier` keeps one only
then; otherwise the output is written as a first file, both halves the digest (ADR 7229). veraPDF
passes all four outputs (2b and 4, both profiles), with 6.1.3 under `--passed`.

**The shown `.notdef`s** (round 2869's `not-built-yet` rows). `6-2-11-4-1-t02-fail-b` and its part 4
twin show `#` in an `MMType1` font over a `Type1C` program. §9.6.2.3 and Table 124 give an instance a
Type 1 dictionary and program, so the `Type1` copy route now admits it. veraPDF passes all four
outputs (ADR 7230). `6-1-13-t10-fail-a`'s embedded CMap sends `<3f00>` to CID 65536, which no CFF
charset can hold. It is refused by a sentence that says so, and at 2b section 6.1.13 refuses it
anyway (ADR 7231). `6-2-11-4-1-t02-fail-e` and its twin show `(#)` under `Identity-H`, a code cut
short by the string's end. ADR 3237's range of exactly the code's bytes would split every `<23xx>`,
so it is refused by name, and Q2379 asks whether a split encoding may be written under a loss (ADR
7232).

**Tests.** `archive.rs` +1; `cff_notdef_glyph.rs`, `cid_cff_notdef_glyph.rs`, `cid_notdef_glyph.rs`
+1 each. **Ledger.** None `unreviewed` before or after (§14.4, §7.5.5, §9.6.2.3, §9.7.6.3 all
`implemented`). **Docs.** todo 72 §4 group 2, `pdf-a-mitigations.md`. **Teaching.** I re-read and
stamped the PDF/A walk's whole walk and Stages 1 to 3. Stage 3 gained the sentence on the trailer's
`/ID`; the others stayed true.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies (equal stamps):
fmt, clippy, bins, windows, nextest (3 544/3 544), doc, fuzz, audit_diff (0 failed, 0 expected),
gates_bins, archive_validator_corpus, archive_corpus all 0; conformance 100, on the placeholder
record and on a quotation of Table 15 filed under §14.4. That comment now cites §7.5.5, and the
walk's Stage 3 and whole walk were stamped again. Conformance alone was then rerun on this record.

**Left, in order.** Q2379's construction, once answered; Q2370's four witnesses; a part 4 witness
for a CID past 65535 before restating an embedded CMap's valid mapping is argued.
