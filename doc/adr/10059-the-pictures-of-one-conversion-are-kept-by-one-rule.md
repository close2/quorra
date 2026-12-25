# 10059 — The pictures of one conversion are kept by one rule

Status: accepted, 2026-12-24; built in `fonts/photographed/kept.rs` (`Pictures`), `lib.rs` (`Run::pictures`),
`settle.rs`, `redrawn.rs`, `derived.rs`. Amends ADR 9977 point 2 and ADR 9979. Context: review 3290, findings C02 and
C09. Tests: `kept_tests.rs`, `tests/archive/redrawn.rs`
(`the_conversions_that_look_for_a_font_and_the_pictures_inside_them_share_one_count`).

## The question

ADR 9977 has a page drawn once for a document. It was not, in three ways.

- **Past 512 MiB of pictures every decision drew all of them again.** The search for a resolution starts at 300 dots
  to the inch, what was held was the lower resolution the last search ended at, and drawing the first gave up all of
  those.
- **The pictures were kept for one pass.** A document whose fonts are redrawn is converted some dozens of times to
  find the fewest fonts (ADR 9901), and each drew every page again, the ones no redrawn font is on among them.
- **The output converted again had a whole bound of its own**, up to 64 times (ADR 9856), so that the file could
  come to many times what the bound says one file may hold.

## Decision

1. **What is kept** is a picture by everything that decides how it looks: the page, the annotations drawn into it,
   the fonts redrawn that it shows, and the resolution. Annotations are named by their place in `/Annots`, because a
   second file numbers its objects anew. Beside each picture is the number of bytes it came to.
2. **For how long**: as long as the conversion runs. The store is made in `convert` and handed to every pass.
3. **Under which bound**: 512 MiB of pictures held. Those asked for longest ago go first, and never the ones the
   present search asks for. The number of bytes is never given up. A search whose sizes are known is read off
   without one drawing, and it still starts at 300 dots, so the resolution depends on the pages and not on what was
   asked before.
4. **After the first lowering the pixels each page is given are rounded down to four binary digits.** Two decisions
   that differ by a page then ask for the same resolution of the others. This takes at most a ninth of the pixels, a
   twentieth of the resolution, and only of a document already past the bound.
5. **A conversion of an output has its own store**, since the output's objects are other ones, and half of what the
   pictures already in the file leave of the bound, but never less than 16 MiB. The first pass of a document that is
   answered in rounds takes half. An embedded PDF becomes a file by itself and has the bound of one.

## What it costs, counted

Six hundred pages of US Letter that come to 2.9 MB each at 300 dots:

| | drawings before | drawings now |
|---|---|---|
| the first decision | 1200 | 1200 |
| each further decision of the same pages | 1200 | 0 |
| a decision with one page more | 1202 | 2 |
| the 96 decisions a conversion may take | 115 200 | 1200 |

1200 is each page once at 300 dots, which says how large it is, and once at the resolution that fits. Pages that
shrink more slowly than their pixels take a further lowering, up to eight in all, each of them once.
`Conversion::drawings` counts them for any document: the one of three pages and eight redrawn fonts in
`tests/archive/redrawn.rs` is decided 75 times and draws 8 pictures. The 600 pages of the table are counted
with a picture of a stated size in place of a drawing (`kept_tests.rs`).

**Converted, as measured on 2026-12-24.** A generated document of 600 pages of dense line drawing, each 1.2 MB at 300
dots, converted once to PDF/A-2b under `at-least-a-scan`: 2 decisions and 3000 drawings, five a page. Such lines shrink
far more slowly than the pixels do, so the search went down four times, to 167 dots to the inch. The file came to 510 MB
and the conversion took 1945 seconds with four threads, on a machine whose processors other work held at the time. The
second decision drew nothing.

The memory is the 512 MiB held and the pages being drawn. Beside it stand the pictures of the decision a search
compares with, which are the same bytes shared where the resolution is the same, and while an output is converted
again the at most 256 MiB of that store. A picture kept for the last decision may be given up by the next; it is then
drawn once more.
