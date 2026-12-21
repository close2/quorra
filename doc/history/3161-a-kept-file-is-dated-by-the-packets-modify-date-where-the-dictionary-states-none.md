# 3161 — A kept file is dated by the packet's `xmp:ModifyDate` where the dictionary states none

2026-12-21, `pdf-viewer-lane4`, `round-3161` off `round-3159` (d4c8b55c1). ADR 9487 (9488 to 9494 unused).

- **The ranking.** `--remedy-sites` over the nine shipped profiles at all six targets, then `archive_unbuilt
  --who` over both corpora for every answer not carried out, then each witness converted under
  `keep-everything`. Answered and not carried out: the transfer rows (Q2654), the destination profile rows
  (Q2659; the two rows `6-2-3-t01-fail-d` reaches convert by the header restatement first), the language rows
  (Q2645), the `supply` rows waiting on an operator's value, the ICC rows (their two witnesses already
  convert), and `three-dimensional-stream-format`'s `derive`, refused by name under the clause 13 exclusion.
  No site was left to build, so the brief's second subject: Table 45's `/ModDate` refusal.
- **Held texts.** §7.11.4.1's Table 45 requires `/ModDate` of an associated file's stream; §14.13.2 makes it
  "the latest modification date of the source file". Table 349's NOTE 8: "The xmp:ModifyDate entry in the
  document's metadata stream can be used to represent the date and time the document was most recently
  modified." **The choice (ADR 9487)**: where `/Info` has no `/ModDate` entry, the document-level packet's
  `xmp:ModifyDate` dates the kept file, read by the converter's XMP date reader and taken only where it
  names an instant (zone stated, ADR 4145). An entry present and unreadable is not passed over. No loss:
  the entry states the producer's instant, to the second.
- **Built.** `attach.rs::modification_date` reads the packet after the dictionary, `NO_MODIFICATION_DATE`
  names both places, and `prepare/metadata.rs::xmp_date` is `pub(crate)`. **Test first.**
  `a_file_kept_from_a_document_whose_packet_alone_dates_it_carries_the_packets_date` (was refused by Table 45)
  and `a_packet_date_naming_no_instant_does_not_date_a_kept_file` (its sentence named no packet) fail on
  `round-3159` and pass.
- **The witnesses** (`--in-process`, `keep-everything`, the binaries before and after). veraPDF
  `6-2-5-t03-fail-a` and `6-2-5-t04-fail-a` (`PDF_A-2b` and `PDF_A-4` copies) and `PDF_A-4`'s
  `6-2-5-t01-fail-b`: refused at their halftone rows by Table 45 at 4f and 4e before; now convert at both,
  veraPDF passing all ten, the file's `/ModDate` `D:20201220180732+03'00` for the packet's
  `2020-12-20T18:07:32+03:00`. `reserve3.pdf`, `ESUjulyaugust2002.pdf` (no packet), the other copies: unchanged.
- Code: `pdf-archive-convert`'s `attach.rs`, `prepare.rs`, `prepare/metadata.rs`, `tests/archive.rs`. Docs: ADR
  9487, `doc/pdf-a-mitigations.md`, `doc/todo/66`. Ledger: §7.11.4.1, §14.13.2, §14.3.3 stay `implemented`.
  Audit files: none. Teaching: the PDF/A walk's The whole walk, Stages 2, 3 and 5 re-read whole; Stage 3
  gains the dating sentence and ADRs 2820, 9487; stamped.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies on `round-3159` (stacked, not
brought to main), both stamps `21c948fc255700ef`: fmt, clippy, bins, windows 0; nextest 0 (3 839 of 3 839, 45
skipped); audit-diff 0 (failed 0, expected 0); doc, fuzz, gates bins 0; the validator's corpus 0 and archive_corpus
0, both the same lines as round 3159's run, sorted; conformance (records left out) 100, one failure: the quotation
check read the new NOTE 8 blockquote against §7.9.4. After naming §14.3.3 above it (a doc comment, and Stage 3
stamped again): fmt, clippy and rustdoc of `pdf-archive-convert` 0, conformance 0 (563 of 563). Then `records`
alone, after this paragraph: 0.
