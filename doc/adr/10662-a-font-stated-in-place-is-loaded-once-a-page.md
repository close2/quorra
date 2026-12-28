# 10662 — A font stated in place is loaded once a page, and each outline is counted once

Status: accepted. Round 3427. Findings 3405-N01 and 3423-C04. Extends ADR 4487. Clauses: ISO 32000-2 §7.8.3, §9.6.2.2.

Code: `crates/pdf-model/src/content/font.rs` (`Interpreter::stated_font`), `crates/pdf-font/src/loading/drawing.rs` (`OutlinesPast`),
`crates/pdf-model/src/content/{resident,list_budget,divide}.rs`.

## Context

A font was kept by the number of its object. A dictionary that stands directly in `/Resources` has no number, so it was loaded again
at every `Tf`, and each load built every glyph again. A font keeps a bounded amount of outlines, and a glyph past that amount was built
at each show. The display list holds every outline it is given, and none of these was charged to the page's bound: 1 800 shows of six
glyphs held 1 800 outlines, and a page could pass its bound and kill the process that read it.

## Decision

**A font stated in place is known by what it states.** Its key is a digest of the resource name and of the dictionary's entries as the
page states them, and the key lives for one page. Two dictionaries that differ in an entry are two fonts. Two that state the same entries
under one name are the same font whichever dictionary they stand in. The digest is taken once at a `Tf`, not at each show.
Such fonts are kept beside the ones known by an object and not under one key type: every saved graphics state and every show copies that
key, and one that shares an allocation cost a page of a bitmap font 100 000 instructions more.

A load made in a stream nothing can name (this reader's own construction) is a key of its own, because what such a load has to say is not
said there: the page's own stream loads the font again and says it.

**A page keeps an outline its font has no room for.** `OutlinesPast` holds it for the length of the page, by font and glyph, so a glyph
shown a thousand times is one outline. Parts of a page read on several threads hand theirs together, and one of two copies is dropped.

**Whoever built an outline, the page that holds it is charged for it, once.** An outline of the font's own cache was free to the page that
found it there, so what a page was charged depended on the pages read before it. Now each page counts each outline it holds. A page past
the bound is refused by name, as every other page past it is.

## Measured

First pages of the pdf.js corpus and of 2 500 crawled files drawn at random, 3 443 pages read: none refused before or after, no page's
command count changed, and the largest list is 34.15 MiB both times against a bound of 2 GiB. The sum over all pages rises from 861.5
to 1 084.3 MiB, which is outlines that were there and not counted; the largest single rise is 1.57 to 4.50 million bytes.

A page also remembers the last glyphs it showed, by font and code, and answers a repeat by one comparison: the font takes no lock and walks
no cache, and the charge walks no map. Interpretation, in thousands of instructions, counted under callgrind before and after: page 101 of
ISO 32000-2 19 108.5 and 18 578.4, `issue19802.pdf` 4 909.1 and 4 689.2, `issue14415.pdf` 6 991.9 and 6 972.6. Without that memory the same
work cost more than before it: 951 000 instructions on page 101.

The operator loop is one large function, and the compiler lays it out anew when anything compiled into it changes. Two pages that show no
text pay or gain by that alone: 4 000 marks each naming a colour space 34 459.5 and 34 315.7, after `re` reserves its five commands at once
(68 000 dearer than before without that), and page one of `bug1743245.pdf`, 32 000 lines, 55 484.3 and 55 658.1.

## Not chosen

- Keeping a font stated in place for the document. Its key would have to prove that two pages' dictionaries lead to equal objects, and
  the finding is about one page.
- Raising what a font keeps. It moves the page that passes the figure and bounds nothing.
