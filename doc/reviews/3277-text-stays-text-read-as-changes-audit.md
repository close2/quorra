# Review 3277 — Text that stays text in the archive, read as changes

2026-12-24. A read-only audit of round 3258 (`a25077cb6`, ADRs 9901 to 9903 and 9921 to 9924) before train U lands: in the PDF/A
converter a font no rewrite repairs is written anew from the outlines the window drew, so that its page keeps its text. It was worked
in the worktree `pdf-viewer-audit3277`. Nothing was built or run. The findings rest on the code read, and C02 also on output files that
round 3258 kept; each names the test a fix round writes first.

Findings: [findings.json](3277-text-stays-text-read-as-changes-audit/findings.json). **2 high, 4 medium, 2 low.**

| id | severity | what | group |
|---|---|---|---|
| 3277-C01 | high | A character shown only past the survey's bound on content has no glyph and no text in the archive, and nothing names it | G1 |
| 3277-C02 | high | The code's own number is written into `/ToUnicode` as its character, and the file then claims Level U or A | G1 |
| 3277-C03 | medium | A glyph the window could not draw is written empty, or as a box, under a sentence that says nothing seen is lost | G1 |
| 3277-C04 | medium | A redrawn font lacks the characters of a field value the conversion itself lays out, so the document is refused or pictured | G1 |
| 3277-C05 | low | Three ways out of the redrawing say nothing, where the ADR says the report names the bound | G1 |
| 3277-C06 | medium | The hole of C01 in the embedding routes and the derived `/ToUnicode`, from before this round | G2 |
| 3277-C07 | medium | 18 conversions, each with its own bound on pictures: several hundred decisions for a small hostile file | G3 |
| 3277-C08 | low | A doc comment now stands above the wrong function | G1 |

## The two that hold the train

**3277-C01.** The fonts are redrawn from the codes that the content survey saw. The survey stops after twenty million tokens of a
document and says so in one place, `stopped_short`. The redrawing asks another one, `shown_complete`, which is about the memory kept
for strings and stays true. The proof that follows compares only the strings of that same survey, and the check of the output stops at
the same bound. So a letter of the font that appears only later in the document has no glyph, no width and no text in the archive. A
set of drawings has that shape: many lines and curves, few words. ADR 9901 says such a font is not redrawn; the code does not ask.

**3277-C02.** ADR 9901 says a character this reader only guesses is not written, because it would read as the producer's statement.
The code tells a guess by asking `naming_gap`, and `naming_gap` answers "no gap" whenever the reader gave any character, a guess
included. So the check never finds one. Subsets numbered from 0x21, which macOS writes, then state their text as `!"#$`. The outputs
round 3258 kept show it: in `EngHonorsCapstoneReport-Final.pdf` a mathematical font whose own `/ToUnicode` maps nothing is archived
at Level U with `<21> <0021>` to `<2F> <002F>`, and in `bug1771477.pdf` a font of icons is. A validator passes these files, because it
cannot know. Before the round they were refused at 2u. Part of the gain the record counts at 2u is this, so the sweep has to be run
again after the fix. The test the round wrote uses two-byte codes, for which the reader makes no guess.

## What was tried and not filed

- **Text and place.** Word spacing on a one-byte 32, codes of mixed length, a string that ends inside a code, one code read two ways,
  two codes on one glyph, a font with no widths, `/W2` and vertical displacement, and a symbolic font's own names were followed
  through the writer and the proof. Each is carried or declined by name.
- **The program.** Numbers of 16.16, the precision of the proof's comparison, an open subpath, the count of glyphs, the bytes of one
  program, the CMap and CIDFont collections, `/WMode` in both places, and the length of names hold.
- **`/CIDSet` and the limits of part 1.** Neither part this converter writes asks for a `/CIDSet`, and none is written.
- **A placeholder in the source's `/ToUnicode`** (zero, U+FEFF, U+FFFE) is copied, and the output's own check then refuses the file.
- **The licence of a face.** A machine's face is asked, and only faces compiled into the program pass without asking.
- **The search for the fewest fonts** never answers a set it did not try, and never gives a program back at the price of a picture.
- **The order of steps, `stop` at a row, and each reading's loss** follow the profiles read, and the seven profiles say what the code does.
- **Numbering (ADR 9924).** A row the numbering meets, kept with the source's judgement, does not refuse a document that converted
  before: such a document was not numbered at all then.
- **Entries still read by `as_integer`.** The sites left in the converter ask whether an entry must be written again, or are tests.
  One of them, a descriptor's `/Flags 34.0`, is written again from the program and keeps the producer's symbolic bit but not its serif
  bit, which nothing shown rests on. `HalftoneType` in `fenced.rs` is named as left by the record.
- **A clean file** pays the comparison the ADR names and no walk.
- **Tests never seen red.** Those the record lists guard texts and what already held; none stands in for a finding here.

## Fix groups, in order

| group | findings | files |
|---|---|---|
| G1 | C02 and C01 first, then C03, C04, C05, C08 | `pdf-archive-convert/src/redrawn.rs`, `redrawn/written.rs`, `redrawn/written_tests.rs`, `src/report.rs`, `tests/archive/redrawn.rs`, `pdf-font/src/loading/codes.rs` |
| G2 | C06 | `pdf-archive/src/survey.rs`, `survey/{operators,xobjects,records,fonts}.rs`, `pdf-archive-convert/src/{fonts,to_unicode}.rs`, a new test file |
| G3 | C07 | `pdf-archive-convert/src/{lib,settle,derived}.rs`, `tests/archive/pages_kept_as_pictures.rs` |

No two groups share a file. C01 and C02 are small and can land alone before the rest of G1. Round 3274 builds the picture of a page in
`lib.rs` now, so G3 is best taken by it or after it.

## What was read, and what was not

Read whole: `redrawn.rs`, `redrawn/written.rs` and both of their test files; `drawn_program.rs` and its tests; `shown_fonts.rs`; the
survey's fonts and pages; `loading/codes.rs` without its tests; ADRs 9901 to 9903 and 9921 to 9924; the record; review 3262. Read as
diffs: every other source file of the converter, `config.rs` and the profiles; the test files `numbered`, `recovered`,
`pages_kept_as_pictures`, `annotation_flags`, `font_as_read`, `machine_cid`, `photographed`, `shared_copies`, `profiles` and
`archive_corpus`; the mitigations and the teaching walk.

Read in part: `lib.rs`, `prepare.rs`, `to_unicode.rs`, `variable_text.rs`, `drawing.rs`, `fonts.rs`, `as_drawn.rs`, the layout writer
of `type1_to_cff.rs` and the operand writer of `accented.rs`, both without their helpers, and `doc/pdfa-remedies.md` (the rows on
fonts). Of the ledger, the entries added to its rows were read; whether each row's status still holds was not judged.

Not read: the rest of the files of which only a part or a diff is named. The count in C07 comes from the constants and was not
measured. No subagent was used.
