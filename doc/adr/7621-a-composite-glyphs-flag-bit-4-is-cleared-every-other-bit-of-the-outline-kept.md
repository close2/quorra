# 7621 — A composite glyph's flag bit 4 is cleared, every other bit of the outline kept

Session 2927. Status: **accepted**, built in `crates/pdf-font/src/sfnt_followed.rs`
(`pdf_font::sfnt_conformance::with_format_followed`) and `crates/pdf-font/src/sfnt_conformance.rs`
(where the judge notes each flag word it finds the bit set in), answered at the converter by
`crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite `sfnt-font-format-followed`.
Context: ADR 7429 (the judge and its row `fonts/sfnt-programs-follow-their-format`), ADR 7557 (the
directory laid out again, which considered this remedy and kept to the directory). Clauses: ISO
19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The `glyf` pages
of the TrueType Reference Manual's chapter 6 and of the OpenType specification 1.9.1 (standing for
ISO/IEC 14496-22 by `doc/questions/A2310`), read on their sites and paraphrased
(`doc/third-party-data.md`).

## The question

ADR 7429's census found 37 programs whose first departure is a composite glyph's component flag word
with bit 4 (0x0010) set; the converter refuses each by name. Is that a fault the PDF/A row reaches,
and is clearing the bit a remedy that invents nothing?

## What the texts say

- **The Manual's `glyf` page** lists bit 4 of the component flags as obsolete, with nothing but the
  instruction to set it to zero; it gives the bit no name a reader acts on.
- **OpenType's `glyf` page** gathers bits 4, 13, 14 and 15 into one reserved row and has them set to
  zero.
- Neither page gives the bit a meaning when it is set. The flags that decide how many bytes a
  component takes (bits 0, 3, 6 and 7), whether more follow (5) and whether instructions follow (8)
  are other bits; bit 4 changes neither the length of a component nor its transformation.

## Decision

**The row reaches it.** The row asks every embedded sfnt program to be laid out as the two texts
lay the format out, its `glyf` included (ADR 7429); both texts state the bit's value, zero, so a
set bit is a departure both state, which is the rule ADR 7429 judges by.

**Clearing it invents nothing, so it is restated.** The bit carries nothing a reader could draw by:
neither text defines a set bit, `skrifa`'s and `read-fonts`' composite flags (the readers this tree
draws with) define no constant for it, and an instruction cannot read a component's flags. The
outline, the metrics and the instructions are the producer's bytes, unchanged, and the authoring
line (CLAUDE.md, *does the operation invent marks?*) is not reached: the operation writes the value
both texts give a field whose set value neither defines. What is lost is one bit of the producer's
that no reader reads; the rewrite's report says the program was restated.

**What is proved.** The judge records where in `glyf` each flag word with the bit set starts. The
remedy clears that bit in that word's low byte and nothing else, lays the program out again (ADR 7557)
and proves `glyf` the source's byte for byte except bit 4 of those bytes, every other table the same,
then judges the result again. A glyph that departs besides — a component past the glyph count, a
cycle, a cut description — is refused by name when the result is judged, so the bit is never cleared
over a departure it was hiding.

**Judged where it is written.** A TrueType font whose `cmap` the conversion restates
(`fonts/truetype_cmap.rs`) is written over a new program: the source's, with that `cmap`, and every
other table's bytes kept, a set bit 4 included. Before this answer such a source was refused on its own
program, so the new program's departure never reached the output. Now `sfnt_format` judges those
programs as it judges the metrics route's copies, and `Prepared::added` writes each followed program
last, over whatever the routes before it wrote at that number; otherwise the corpus's five pdf.js files
of that shape (`issue6068.pdf` among them) converted at the row and then failed it in the output.

## Considered and not taken

- **Leaving it refused.** It would refuse 37 programs on a bit both texts tell a producer to zero and
  no reader reads, with nothing for the reader of the refusal to decide.
- **Clearing bits 13 to 15 too.** OpenType reserves them; the Manual's table stops at bit 12 and says
  nothing of them, so ADR 7429 does not judge them, and there is no departure to restate.

## Consequences

- Composite flag bit 4 is no longer a refusal; a program with it set is written with it clear.
- Reopened by either text giving bit 4 a meaning, or by a reader that draws by it.
