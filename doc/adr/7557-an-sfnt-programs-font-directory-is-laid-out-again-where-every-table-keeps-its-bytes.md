# 7557 — An sfnt program's font directory is laid out again where every table keeps its bytes

Session 2919. Status: **accepted**, built in `crates/pdf-font/src/sfnt_followed.rs`
(`pdf_font::sfnt_conformance::with_format_followed`, `NotFollowed`) and
`crates/pdf-archive-convert/src/sfnt_format.rs` (`Rewrite::SfntFontFormatFollowed`, the rewrite
`sfnt-font-format-followed`; `Cause::SfntFormat`; `Substitutes::dropped`). Context: ADR 7429, which
built the row `fonts/sfnt-programs-follow-their-format` and left the converter without an answer;
ADRs 7277 (CFF) and 7325 (Type 1), the two answers this one sits beside; ADR 2636 (a cut program
dropped for a face). Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO
32000-2 §9.9 (Tables 124 and 125). The TrueType Reference Manual's chapter 6 (*Font files*) and the
OpenType specification 1.9.1 (*OpenType font file*, *Calculating checksums*), standing for ISO/IEC
14496-22 by `doc/questions/A2310`, cited by page and paraphrased (`doc/third-party-data.md`).

## The question

ADR 7429's census found 2 520 sfnt programs departing, 1 791 first on a checksum (most stated 0),
475 on a table off its four-byte boundary, 130 on search fields, 59 on record order. The converter's
catch-all refused every file holding one (~200 pdf.js files a profile). What does it write?

## Decision

**The six directory departures are restated by laying the program out again.** The search fields,
the record order, a table's alignment, its padding, its checksum and `checkSumAdjustment` are each a
value both texts derive from the tables: the count, the tags, the four-byte boundary, zeros, and the
sums of the words. None is read to draw: a reader finds a table by its tag and reads the bytes its
record gives, and every offset inside a table (`loca` into `glyf`, a `cmap` subtable, a `CFF ` table's
INDEXes) counts from the table's own start. So every table's bytes are copied unchanged, in tag
order, each on a boundary padded with zeros, under a directory whose fields are derived and whose
sums `pdf_font::sfnt::checksummed` writes. `/Length1` is restated with the program's new length
(Table 125). No loss: nothing a reader takes from the program changes, and no value is chosen.

**What is proved.** Every table of the result is compared with the source's byte for byte, `head`'s
`checkSumAdjustment` alone excepted, and the result is judged again; either failing refuses.

**Every other departure is refused by name** (`NotFollowed::Departs`, cause `the sfnt program's
format`): a glyph description, a `cmap` segment, a `head` field, a table the bytes do not hold. So
are a directory naming one tag twice (`TableTwice`: the texts give a table one record, and which of
two a reader takes is the reader's) and an `OpenType` program's `CFF ` table departing from #5176 or
#5177 (`CompactLayout`, `CompactCharstrings`; ADR 7429 found none). Considered and not taken: clearing
composite flag bit 4 (37 programs), which both texts reserve and no reader reads; it is a value
inside a glyph description, and this answer keeps to the directory.

**What is judged is what is written**, as ADR 7325 has it: the metrics route's program, the
refiling's face, the embedding's, else the source's, and the metrics route's copies. A program the
refiling files under a key no sfnt stands under, or one the embedding drops for a face (ADR 2636,
now named in `Substitutes::dropped`), is no sfnt program of the output and is not answered.

## Consequences

- `archive_unconsidered.txt` no longer names the row; two `archive` fixtures that stated zero
  checksums (`with_vertical_metrics`) now state the sums both texts define.
- Left: the 37 composite-bit-4 programs and the 22 `cmap` record orders are refused by name; each
  is a value inside a table, and a remedy for either is its own argued decision.
- Reopened by ISO/IEC 14496-22 being held, or by a reader that reads a directory field to draw.
