# 3173 — XFA's SOM, FormCalc, events, XML, text classes, barcodes and pictures, against their specifications

Round 3173, read-only, at `a7599dc94`, worked in the worktree `pdf-viewer-audit3173`. It read what
review 3169 left unread of `crates/xfa-form`, all of `crates/pdf-formcalc`, `crates/xfa-barcode`'s
Code 39 and the media readers of `crates/pdf-model/src/xfa/`, against XFA 3.3 (cited by printed
page) and UAX #14. The findings are in
[`3173-xfa-scripts-som-xml-and-media-audit/findings.json`](3173-xfa-scripts-som-xml-and-media-audit/findings.json):
19 findings, 3 high, 7 medium and 9 low. Nothing was fixed, no `cargo` command ran, and no finding
was reproduced by running the program: every size and count below is arithmetic from the bounds the
code states.

## The shape the high ones share

A budget that counts things and not their bytes. The XML reader, the prototype expansion and the
rich text reader each bound depth, elements or characters read, and each copies something whose
size those bounds do not hold.

- **S01** (high): nested `exData` keeps a copy of its content at each of up to 256 levels, in the
  XML reader itself, so any code that reads an XFA packet meets it.
- **S02** (high): a prototype's text and attributes are cloned into every element that uses it,
  charged to nothing.
- **S03** (high): a rich text string's tab stops and font families are cloned into each paragraph
  and run. The string may be a plain PDF annotation's `/RV`, so no XFA is needed to reach it.

## Wrong results with nothing said

- **S04** (medium): a script's unindexed SOM step takes the script container's index, where pages
  117–118 borrow the index of the corresponding node on the way up. Example 3.41, the standard's
  own, calculates from the wrong row.
- **S09** (medium): an empty list item's tag moves to the next paragraph.
- **S10** (medium): a `body` inside an `html` loses its margins and vertical alignment.
- **S14, S15** (low): FormCalc lower-cases a reserved word used as a name, and `HasValue` answers
  for the first of a set where page 1068 raises an exception.
- **S12, S13, S16, S17, S18, S19** (low): an escaped period, `.*`, a TIFF's orientation, an
  unlisted `checksum` keyword, mismatched tags, and namespaces under another prefix. Each is read
  past where the code's own documentation says it is refused or noted by name.

## Time and memory below the high ones

- **S05** (medium): each SOM resolution is bounded, the sum of them is not.
- **S06** (medium): a namespace lookup scans every ancestor's declarations for each attribute.
- **S07** (medium): a greyscale PNG may hold four times the pixels its bound states.
- **S08** (medium) and **S11** (low): the generated page has no image total, and its script reader
  repeats its scans. Only examples reach that page today, which is why they rank here.

## What was tried and held

- **Line breaking.** `layout/text/classes.rs` names UAX #14 revision 57 for Unicode 18.0.0. A
  Python port of its rules and tables, written for this round, was run against Unicode's data
  files: no line break class and no East Asian width differs, and the code points it does not read
  are controls, U+2028, U+2029, surrogates, U+1FC00–1FFFD and U+100000–10FFFD. Of `LineBreakTest.txt`,
  15 671 lines ran and 2 differ, both on U+1F8FF, an unassigned code point the Rust declines by
  name; 3 675 lines were skipped for holding a character the code does not read. This is evidence
  about the port, and about the Rust only as far as the port is faithful. A suspected missing `BA`
  in LB12a is revision 57's own rule.
- **FormCalc.** Null handling, promotion, comparison, loops, scopes, `Sum`, `Concat`, `Replace`,
  the exception on a non-finite result and the step, depth and byte budgets agree with the pages.
  Every built-in not implemented, dates and locales included, is refused by name and page
  (ADR 2482). Ordering strings by code point is a documented departure. Review 2480's findings are
  fixed in what was read.
- **XML.** A declared entity is never expanded and nothing external is fetched, so neither attack
  applies; an undefined reference is kept and noted; duplicate attributes are refused; CDATA and
  character references are right; an encoding other than UTF-8 is refused aloud. Line ends and
  attribute normalisation are another branch's (ADR 9384) and are not filed.
- **SOM for templates.** `Resolution` follows page 114's order, nameless transparency and Examples
  3.39 to 3.42. The kinds a prototype reference may name are the thirty the template grammar gives
  a `name`.
- **Events.** The activation order follows pages 379–382 and 404–407. A cycle ends under `Limits`
  with the run's results dropped and said. With scripts off, format tests and submits alone run.
- **Barcodes.** Code 39's framing, modulo-43 check and page 440's limits are right. XFA states no
  quiet zone to enforce (page 418). Page 440 ticks no legend location for `code3Of9`, not even
  `none`, so it does not forbid the legend that is drawn. PDF417 and Data Matrix have not changed
  in substance since 2480, and their module arithmetic holds.
- **BMP, GIF and TIFF.** Every width, height, count and offset is checked before it allocates or
  indexes, and each decoder's output is bounded. Strict base64 is allowed (RFC 2045 §6.8).

## Read, and not read

Read whole: `xfa-form`'s `xml.rs`, `xml/tokens.rs`, `template/{som.rs, som/properties.rs,
prototype.rs, prototype/by_som.rs, event.rs, drawing/barcode.rs}`, `layout/barcode.rs`,
`layout/text.rs` and `rich_text/style.rs`; `pdf-formcalc`'s `lib`, `lex`, `value`, `parse` and
`eval`; `pdf-model`'s `xfa/{bmp.rs, gif.rs, tiff.rs, calculate.rs}`, `calculate/{event.rs,
activate.rs, validity.rs, refused.rs}`, `generated/drawing.rs` and `generated/drawing/{picture.rs,
barcode.rs}`; `xfa-barcode`'s `code39.rs`; `datasets.rs` from line 1336, which is tests.

Read in part: `rich_text/markup.rs` 1–1420 (the rest is its last helpers and tests);
`generated/scripted.rs` 1–640; `generated.rs` 1–420; `pdf417.rs` 1–520; `data_matrix.rs` 1–420;
`xfa-barcode`'s `lib.rs` without its documentation; `layout/text/classes.rs` by eye to line 420 and
its tables by script.

Not read: PDF417's Annex A tables, most test modules, `doc/scope-ratifications.md` on scripts and
Annex K, and XFA pages 1081–1149 beyond the four built-ins implemented.

## Fix groups

In this order. Each names files no other group touches, so they can run beside each other; S05 and
S12 are split by file between G1 and G3.

1. **G1, XML and prototypes** (S01, S02, S05 in part, S06, S12 in part): `xfa-form`'s `xml.rs`,
   `merge.rs`, `template/prototype.rs`, `template/prototype/by_som.rs`. Review 3169's second group
   also owns `merge.rs`.
2. **G2, rich text** (S03, S09, S10, S18, S19): `rich_text/markup.rs`, `rich_text/style.rs`.
   Sharing the lists changes two public field types, so their readers in `layout/rich.rs` and
   `pdf-model/src/rich_text/` may need a line each.
3. **G3, script SOM** (S04, S05 in part, S12 in part, S13): `pdf-model`'s `xfa/calculate.rs`,
   `calculate/activate.rs`, `validate.rs`, `redaction.rs`; `xfa-form`'s `template.rs` and
   `template/som.rs`; `pdf-script-worker`'s `client.rs`.
4. **G4, generated page media** (S07, S08, S11, S16): `generated/{drawing.rs, drawing/picture.rs,
   scripted.rs}`, `xfa/tiff.rs`.
5. **G5, FormCalc and barcodes** (S14, S15, S17): `pdf-formcalc`'s `lex.rs`, `parse.rs`, `eval.rs`;
   `xfa-form`'s `layout/barcode.rs` and `template/drawing/barcode.rs`.
