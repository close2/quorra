# 2927 — A composite glyph's reserved flag bit cleared, and `cmap`'s records sorted

Lane 4, `round-2927` from `main` at `412f42aa3`: round 2919's *Left* (1). ADRs 7621 and 7622; ADRs 7623 to 7628
and Q2428 unused.

**Bit 4 (ADR 7621): built.** The Manual calls component flag bit 4 obsolete and OpenType reserves it; both set it
to zero and neither gives a set bit a meaning, so the row reaches it and no reader draws by it (`read-fonts` names
no such flag). The judge now notes where in `glyf` each such flag word starts; `with_format_followed` clears that
bit there and nothing else, proves `glyf` the source's but for those bits, and judges the result again, so a
departure the bit hid (a component past the glyph count) is still refused by name. The first gate run found five
pdf.js files (`issue6068.pdf` among them) converted at the row whose output still failed it: the `cmap`
restatement writes a new program from the source, bit 4 and all. `sfnt_format` now judges those programs as it
does the metrics route's copies, and `Prepared::added` writes followed programs last, over what any route wrote.

**`cmap` record order (ADR 7622): built, with a proof.** Both pages sort by platform then encoding and leave the
subtable to the reader. The records are sorted stably, each eight bytes moved whole: offsets count from the
table's start, so every subtable, shared or not, keeps its bytes; equal pairs keep the producer's order. One
reader here reads the order — the code table's last tier asks the subtables in turn — so `truetype::in_turn` is
now that tier's one function, and the sort is refused (`NotFollowed::CmapOrderDraws`, naming the code) where any
of the 256 single-byte codes would reach another glyph, e.g. a (1, 0) record listed before (0, 3).

**Tests.** `pdf-font`: seven in `sfnt_followed_tests.rs`, one per case above (only `glyf` byte 41 differs, 0x13 to
0x03; shared subtable; equal pairs). `pdf-archive-convert`: three on Liberation Sans, all 681 outlines compared
through `skrifa`, and one in `truetype_cmap.rs`: a `cmap` restated over a bit-4 program converts and conforms.

**Corpus.** The row's refusals in `archive_corpus`: 56 to 35 pdf.js files a profile, 40-41 to 20-21 in the other
corpora, none failing it in the output. The 35 stop first on `hmtx` shorter than `numberOfHMetrics` asks (15), a
`cmap` format 4 subtable (8), a `glyf`/`loca` range (6) and five others (debug-binary probe, part 2b).

**Teaching and ledger.** Re-read whole, still true, stamped: the glyph walk's Stage 1 and the PDF/A walk's Stages 2, 3,
5 and whole walk. §9.9 stays `implemented`, its note and six tests gaining both. No owner audit file edited.

**Gates.** One `final.sh` on the final source, stamps equal at start and end: fmt 0, clippy 0, bins 0, windows 0,
nextest 0 (9 857 passed, 85 skipped; audit-diff failed 0, expected 0), doc 0, fuzz 0, pdf-archive corpus 0,
archive_corpus 0, pdf-model corpus 0, raster_golden 0, drawn_while_read 0, conformance 100 (this record's length
and placeholder Gates). Record then finished; conformance alone on it: 0. An earlier run on the source
before the `cmap` restatement's programs were judged: every stage 0 but conformance 100, its corpus showing the five.

**Left, in order.** (1) The 35, a short `hmtx` first, each its own argued decision. (2) Round 2903's *Left* (2) and
(3): a TrueType instruction interpreter; `OpenType` `CFF ` forms.
