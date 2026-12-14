# 2890 — A Type 1 program restated to follow the Adobe Type 1 Font Format

Lane 4, in `pdf-viewer-lane4`, branch `round-2890` from `main` at `065760433`. The brief's items 1 and 2: the
converter's answer for `fonts/type1-programs-follow-their-format` (round 2879), and round 2884's *Left* (2).

**The answer (ADR 7325).** `pdf_font::type1::with_format_followed` (`crates/pdf-font/src/type1_followed.rs`) restates
the two kinds of departure whose content the specification fixes: a Private dictionary entry it requires and gives
the one value of (section 5.3's empty `BlueValues` for a font stating no zones, section 5.13's `MinFeature {16 16}`
and `password 5839`), written after the Private dictionary's `begin` with its stated size raised, the portion
re-encrypted under section 7.2's key with its random bytes and every charstring kept; and a fixed-content portion
other than section 2.3's 512 zeros and `cleartomark`, written as them. The result is judged again and every glyph's
name, advance and outline drawn from both programs; any difference refuses. Every other departure is
`NotFollowed::Departs`, naming its byte and section. `crates/pdf-archive-convert/src/type1_format.rs`
(`Rewrite::Type1FontFormatFollowed`, `Cause::Type1Format`) answers per program as written: the metrics route's,
else the refiling's, else the embedding's, else the source's, and the metrics route's copies. The validator's
division into portions moved into `pdf_archive::type1_portions`, which the row and the converter both call.

**Round 2884's Left (2).** `compact_layout.rs` now judges the metrics route's program (`Metrics::at`) and copies
(`Metrics::written`), with ADR 3426's reals restated, instead of the embedding's as-read program it replaced; the
rewriter counts the metrics and refiling rewrites a restated program carries (`count_carried`), and `add_new`
writes both answers' programs over what the embedding or the metrics route added.

**The ten pdf.js files** (every profile, both parts). Restated: `annotation-text-without-popup`, `issue18548_reduced`
(no `BlueValues`), `bug1157493` (fixed content; `no-data-loss` refuses it on another row). Refiled as CID-keyed CFF,
0 done here: `issue11740_reduced`. Refused by section: `issue845r`, `issue17540`, `issue1905`, `issue2176`,
`issue7769`, `issue14462_reduced`. No other file's standing moved. veraPDF `PASS`: all four at 2b and at 4.

**Tests.** Five in `pdf-font`'s `type1_followed_tests.rs`; four in the converter's `type1_format_followed.rs`
(entries given, fixed content, with the widths route, `BlueScale` refused by section 5.6). **Teaching**, re-read
whole and stamped: PDF/A walk stages 2, 3, 5 and whole (unchanged); glyph walk stage 2 (one sentence on
`type1_followed.rs`) and whole (unchanged). **Ledger.** §9.9 (`implemented`) gains both modules and six tests; the
row leaves `archive_unconsidered.txt`; no owner audit file edited; `expected-failures-current.json` unchanged.

**Gates.** `final.sh` over `pdf-font` and its 32 reverse dependencies, stamps equal: fmt, clippy, bins, windows 0;
nextest 0 (9705 of 9705); audit-diff 0 (0/0); doc, fuzz, gates_bins 0; both archive corpora 0; `pdf-model` corpus,
`raster_golden`, `drawn_while_read` 0; conformance 100 on this paragraph's placeholder alone, rerun after: 0.

**Left, in order.** (1) The two XMP rows, not started (one corpus file): read what `Xmp::rdf_serialisation` reports,
restate only a spelling of one value. (2) An integral real in a Type 1 blues or `BlueShift`, a spelling of one value.
