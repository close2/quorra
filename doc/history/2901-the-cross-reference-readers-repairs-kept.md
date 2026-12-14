# 2901 — The cross-reference reader's repairs kept, and a lazy index argued

Lane 6, in `pdf-viewer-lane6` (`main` at `cdbceb1c9`). An audit round: queue Q028's last two findings, review 2326's
F02 and F11. Both still held on `main`.

**F02** (ADR 7413). `xref.rs` built a lexer or a parser for a classic table, its trailer, a cross-reference stream and a
rebuild's trailers, and read none of their `repairs()`. A section now carries them as `Section::parsed`. `read_section`
moves them from offsets in its window to file offsets, and `note_section` records them in `XrefTable::repair_log`, the
log `Document` already takes. `find_trailer_from`, `find_trailer_by_scan` and `find_xref_stream_trailer_by_scan` return
theirs beside the dictionary. No class is new: each keeps the class the lexer or parser gave it, which names its clause.
Tests in `reader_review_2326.rs`: `a_cross_reference_stream_with_a_wrong_length_is_a_repair` (`/Length` 10 short, found by
`endstream`, logged at an offset in the section; a correct `/Length` logs nothing) and
`a_classic_trailer_with_root_twice_is_a_repair` (a duplicate key in the trailer, found by keyword and by a rebuild's
scan; the first `/Root` is read). Both failed before the change. Two seeds join `tests/hostile/`. F02 closed.

**F11** (ADR 7414, argued only). `read_from_startxref` reads every section and `fill` files every in-use entry before
one lookup. The ADR argues a lookup answered newest section first from each section's records, with the whole-chain
statements computed on first ask. It names what that costs: tokenising a classic table that is not 20 bytes an entry,
inflating streams whole, and the record-level repairs moving to the first lookup. The build runs the finding's callgrind
split first and is its own round. Nothing was built and no launch walk was run. `doc/todo/42` item 1 names the ADR.
F11 closed as argued.

**Teaching.** Read whole and stamped. The screen walk's Stage 1 was corrected: it claimed that reading only what is asked
for is how a 500-page document reaches page one as fast as a 5-page one, and step 2 now says the chain is read whole at
open (ADR 7414) and where its repairs go (ADR 7413). The form walk's Stage 6 was read and still holds.
**Ledger.** 7.5.5 and 7.5.8.2 stay `implemented` and each gains its test. No owner audit file was edited.

**Gates.** `final.sh` over `pdf-syntax` and all 36 of its reverse dependencies, plus `pdf-model`'s three `--profile gates`
walks (the round rules: a `pdf-syntax` change) and fuzz (the brief). One run on the final source, with the same stamp at
both ends: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (11448 of 11448), doc 0, conformance 100 (only this
placeholder), model_corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0. Rerun on this record: conformance 0.
`audit-diff`: failed 0, expected 0.

**Left, in order.** Q028 is empty. The lazy index's build round (ADR 7414's order). Q026's 2320-L04 is still open.
