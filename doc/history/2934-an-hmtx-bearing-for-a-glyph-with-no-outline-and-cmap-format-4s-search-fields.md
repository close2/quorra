# 2934 — A bearing `hmtx` omits for a glyph with no outline, and `cmap` format 4's search fields

Lane 4, `round-2934` from `main` at `c46ad7a89`: round 2927's *Left* (1). ADRs 7677 to 7679; ADRs 7680 to
7684 and Q2435 unused.

**Short `hmtx` (ADR 7677): built.** A debug probe of the 15 files' 24 short tables found every advance held:
only trailing bearings are missing, so `/Widths` are never needed (ADR 3621 stands for a missing advance).
In 23 every glyph whose bearing is missing has no outline; OpenType's `hmtx` page has such a bearing be zero,
and `skrifa`, which places a glyph by `xMin` less its bearing and reads an absent one as zero, draws it the
same. `with_format_followed` appends those zeros, keeps every byte, and draws every glyph again
(`as_read::sfnt_draws_alike`); a missing bearing of a glyph with an outline is `NotFollowed::BearingUnstated`.
A `numberOfHMetrics` above the glyph count is lowered to it where `hmtx` holds every stated pair
(`issue2537r`), `hmtx` unchanged; where it holds fewer, `read-fonts` reads none and the count stays refused.

**`cmap` format 4 (ADR 7678): search fields built.** `searchRange`, `entrySelector` and `rangeShift` are
derived from `segCountX2` at each subtable the judge names, proved with the records' sort (ADR 7622).
An `idRangeOffset` past the subtable (five files) and overlapping segments (`issue3025`) stay refused.

**The rest (ADR 7679): refused by name, no code.** A glyph past its `loca` range, a `loca` offset past `glyf`
or `loca` short (six files and `bug868745`); a point's flag bit 7 (`issue19182`: `read-fonts` reads it as
the cubic flag, so clearing it changes the drawing); format 6 cut (`issue7544`); a record past the end
(`issue8480`); `maxp` 0.5 over `glyf`; `indexToLocFormat` 256 (`issue2537r` once its count is lowered).

**Tests.** `pdf-font`: six in `sfnt_followed_tests.rs` (zeros appended; a bearing for an outline refused;
a missing advance refused; count lowered; count over a short `hmtx` refused; format 4 fields derived).
`pdf-archive-convert`: Liberation Sans with zeroed format 4 search fields converts at 2b and 4, every glyph
drawn as before. **Corpus.** Of the 35 files' 72 programs, 49 restated; the row's refusals in
`archive_corpus` fall from 35 to 17 pdf.js files a profile and from 20-21 to 17-18 in the other corpora.

**Teaching and ledger.** No stage stamp owed. §9.9 stays `implemented`, note and tests gaining both ADRs;
`doc/third-party-data.md` names what `sfnt_followed.rs` takes from the pages. No owner audit file edited.

**Gates.** One `final.sh` on the final source, stamps equal at start and end: fmt 0, clippy 0, bins 0, windows 0,
nextest 0 (9 889 passed, 85 skipped; audit-diff failed 0, expected 0), doc 0, fuzz 0, pdf-archive corpus 0,
archive_corpus 0, pdf-model corpus 0, raster_golden 0, drawn_while_read 0, conformance 100: two ADRs naming a
scratch path, a census site in `search_sites` not marked `not a repair`, and this placeholder. After those
(a comment and two ADR lines): fmt 0, conformance alone 0.

**Left, in order.** (1) The refusals ADRs 7678 and 7679 name, each reopened by a text or a reader. (2) Round
2903's *Left* (2) and (3): a TrueType instruction interpreter; `OpenType` `CFF ` forms.
