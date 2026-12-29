# 11140 — A page's file holds what its content names

Status: accepted and built. Session 3469. Builds ADR 11059 and says what it did not know.
Clauses: ISO 32000-2 §7.8.3, §7.7.3.4, §8.6.5.6, §8.9.7, §12.7.3, §14.7.6.2.

## Context

ISO 32000-2 cut into single pages gave files of about 1.5 MB, and ADR 11059 named the form dictionary's `/DR`. Taking that away left two more ways
to fonts no page of the piece uses, and the time was a third matter.

- **The class map.** `/ClassMap` in the structure tree root crossed whole. Its attributes name ten fonts there, 111 kB a page. A class does nothing until an
  element's `/C` names it (§14.7.6.2).
- **Resources in common.** §7.8.3 lets the pages of a document have one resource dictionary, and §7.7.3.4 lets them inherit it. Then each page's file
  got the fonts and pictures of all. The standard's own file does not do this; other files do: `issue14847.pdf` of the pdf.js corpus, which has neither
  form nor tags, came to 380 kB as six pages and is now 202 kB.
- **The time** was the structure tree, walked from its root for each piece: half of all samples were lookups of its objects.

## Decision

1. **The class map keeps the classes that the elements it carries name.** Where no element was lost it stays as its producer wrote it.
   The role map crosses whole: its entries are names, and a kept element's type may reach a standard one through types no element states (§14.7.3).
2. **Of a dictionary that a page left behind has too, a page takes the entries its content names.** Any name in the content counts, whatever operator
   it stands under. A dictionary that only pages of the piece have crosses as it is.
3. **What the content does not show keeps everything.** That is: content that does not decode; an inline image, whose samples are no tokens
   (§8.9.7); a form, a Type 3 font, a tiling pattern or an annotation's appearance that has no resources of its own and so looks in the page's;
   a search past 20 000 objects. The default colour spaces are used unnamed (§8.6.5.6) and always stay.
4. **The structure tree is read once.** Each element knows which pages it reaches, and a piece passes over a subtree that reaches none of its pages.
   The page each outline item leads to is worked out once as well.
5. **The command line says a warning once** for all pieces it is true of, with their number; the JSON report has each.

## Measured

ISO 32000-2, 1023 single pages. The first column is ADR 11059's; the last run is a build with little optimisation on a loaded machine, so its time is an
upper bound.

| | Before | Now | qpdf 12.2.0 |
|---|---|---|---|
| all files together | 1595 MB | 310 MB | 318 MB |
| processor time | 359 s | 19 s | 5 s |
| lines of warnings | 7903 | 9 | |

Forty of those pages, 500 to 539: 16.95 thousand million instructions before with a release build, 3.97 now with the lesser one; 62.4 MB before,
11.3 now, 10.7 with qpdf; 118 MiB of memory at the peak before, 134 now, which is the tree held once.

**The witness is our own drawing.** 1 071 pages of 673 corpus documents and 52 of the standard, drawn from the source and from the piece, are the same picture byte for
byte but one, whose piece is unchanged by this: a document that names one page object twice. Of the 673, no piece grew.

## Not chosen

- *Leaving entries out of every page's dictionary*, shared or not: a producer's unused entry is the producer's, and `optimize` is the verb for it.
- *Reading which operator a name stands under*: it would leave out a little more, and a misread operator would lose a font.
- *Following borrowed names into forms and glyphs*: files that borrow are old and rare, and keeping everything is right for them.

## Costs

A page with resources in common has its content read once for its names. Two pieces no longer hold the same bytes for the same dictionary, so putting
them together again gives a dictionary a page where the source had one.
