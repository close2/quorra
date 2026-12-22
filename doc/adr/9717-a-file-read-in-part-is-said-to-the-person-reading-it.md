# 9717 — A file read in part is said to the person reading it

Status: accepted. Session 3216. Review 3212 finding R05. Amends ADR 9630, which moved the reader's bounds off the repair
log and said who judges them, not who is told. Clauses: ISO 32000-2 §7.3.10, §7.7.3.2, §7.8.2, §9.10.3.

## Context

ADR 9630 made a bound of this reader a cut (`Document::cuts`) and no repair. The window's sentences came from
`Document::repair_classes`, so a page tree, a reference chain, a content value or a `/ToUnicode` read as far as a bound
was no longer said to anybody but the validator: a document of fewer pages than its file holds opened in silence.

## Decision

1. **The window says one sentence for each bound reached, once a document**, from `viewer_core::notes::cuts`, asked where
   `notes::repairs` is: when the document opens and again when a page is installed, since a page can reach a bound the
   open did not.
2. **The sentence is not the repairs' sentence.** A repair says the file departs from a clause. A bound is this
   program's, so the sentence says what was counted, how far this program goes, what lies unread, and the bound's name.
3. **A bound already said where it is reached is left out by name** (`SAID_WHERE_CUT`): the scan of a whole file, which
   `notes::losses` says, and the content bounds the page's own report names. A bound is on that list only where every
   reading that records it says so. The `/ToUnicode` bounds are not: a page names one that cut a font program's map and
   not a Type 3 font's, so a page may say one of them in its own words beside this sentence.
4. **A document its page tree left without a page is told too**, beside its losses; it has no page to say it on.
5. `Document::first_cuts` gives the first cut of each bound. The sites are the validator's business.

A list of what is left out was preferred to a list of what is said: a bound added tomorrow is said until somebody shows
that it already is.

Tests: `viewer-core`'s `reader_cuts`, one for each class of cut and one for a bound the page says itself.
