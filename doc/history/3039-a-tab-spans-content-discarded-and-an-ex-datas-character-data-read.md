# 3039 — A tab span's content discarded, a bare tab starting no line, an `exData`'s character data read

2026-12-18, `pdf-viewer-lane7`, branch `round-3039` on `main` `6c5c9f46b`. ADRs 8517 to 8521;
ADRs 8522 to 8524 and Q2540 are unused.

- **`issue13597`'s line 1 under line 2** (page 1206; ADR 8517): line 2's draw ends in an
  `xfa-tab-count` span holding no-break spaces and spaces (all 23 of the template's do). Kept after
  a stop at the draw's own width they broke onto a second line, and `vAlign="bottom"` raised the
  first over line 1. Page 1206 recommends the span empty and says its content "may be discarded";
  it now is, reversing ADR 1649's choice by argument.
- **Line 9 over line 8** (ADR 8520): its stop is 5.006in in a 5in draw with nothing after the tab,
  and ADR 7869's break before a tab whose text cannot start opened an empty line. A tab with no text
  after it now starts none.
- **The heading** (ADR 8519), traced and written down: the title's `ITC Franklin Gothic Std Book`
  bold and "941 for 2012:"'s `HelveticaNeueLT Std Blk Cn` are not in `/DR`; their stand-ins
  (Times-Bold, 275 of 273.6 pt; Helvetica of normal width) wrap in draws of fixed `h`. Page 58
  permits the substitution and no page lets text shrink. pdf-font reads `book` as a serif word in a
  name that also says `Gothic`: held for a round that owns pdf-font (a sans stand-in, 297 pt, would
  wrap too).
- **Auto-hyphenation** (pages 56, 65–66, 748–749; ADR 8518): the decline stands, sharpened. Every
  rule the pages state selects among a language's "accepted hyphenation boundar[ies]", "generally
  determined using a dictionary", and the standard states none; the message now says so.
- **The next document, `issue13500`** (page 708; ADR 8521): its twenty draws and captions write
  their `text/html` as a CDATA section, declined as not well-formed. An `exData` holding no element
  is PCDATA whose characters are the document; it is read so. `issue14150`'s one such decline goes
  too. `issue13500` stays held, now by ADR 8445's kerning decline alone (3 documents).
- **Census** (before: `6c5c9f46b`, equal to round 3034's final): linked generated 22 → 22, corpus
  4 → 4; `issue13597` 2499 → 2632 commands (its leaders); the malformed-XHTML row (1 document, 20
  times) is gone, the kerning row 2 → 3 documents. Looked at: `issue13597` lines 1–15 each on its
  row; `issue13213` pixel-identical; `issue13500` draws whole.
- **Tests**: a tab span's content discarded (markup and layout); a tab past the room with nothing
  after it; CDATA and escaped markup in an `exData`. Teaching: no stamped stage owed.
- Left: pdf-font's `book`; Q2533; the kerning decline in a chosen face. Ledger: no row moved.
  Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks; the
census), one run on the final source: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9891 of
9891; audit-diff: 0 failed, 0 expected), doc 0, conf 0, fuzz 0, corpus 0, raster_golden 0,
drawn_while_read 101 (`bug1771477` alone, the known under-load flake; rerun alone: 0), census 0
(the figures above), audit_diff 0. Written from the run; conformance alone on it: conf 0 (559 of 559).
