# 7925 — XFA's lines broken by UAX #14's rules over the classes read

Session 2965. Status: **accepted**. Context: ADR 7581 (XFA's line breaking, LB18 alone), ADR 7869.
It reads XFA 3.3 page 56 and UAX #14 revision 57 (Unicode 18.0.0) with `LineBreak.txt` 18.0.0,
and moves no ISO 32000-2 ledger row.

## What the clauses state

Page 56 gives "the complete rules for parsing words" to UAX #14 and asks every implementation to
support a locale of Basic Latin and Latin-1. ADR 7581 took UAX #14's white-space opportunity alone
and declined a broken record holding any character beyond letters, digits, spaces and `, . : ; ' "`
by name. That decline held 49 documents of the census, 834 times before ADR 7869 and 856 after.

## What is built (`xfa_form::layout::text`)

- **The classes read.** A probe of the census's declined records found every character they held
  in four ranges: Basic Latin, Latin-1, Latin Extended-A, and General Punctuation's U+2010 to
  U+2027, with U+25CF once. `class` assigns each its `Line_Break` class as `LineBreak.txt` does —
  checked against the file for all 357 characters — `AI` resolved to `AL` as LB1's table does, and
  `QU` kept apart by general category `Pi`, `Pf` or neither, which LB15a, LB15b and LB19 read.
- **The rules.** `Classified::allowed` takes LB7 to LB31 in the annex's order, the first that
  decides a pair deciding, each under its formula quoted inline. The rules that read through a run
  (`OP SP*`, `NU ( SY | IS )*`) look back to an index found once per text, so no boundary walks a
  run again and a long run of separators costs linear time. Rules whose classes no read character
  holds (hard breaks, `ZW`, `CM`, `WJ`, `NS`, `CB`, `HL`, `ID`, Korean, Brahmic, `RI`, `EB`) are
  left out by name in the module comment.
- **Tests**: the annex's own examples — LB25's numbers, section 5.1's `SY`, `IS`, `CP`, `PR`, `PO`
  and `GL` examples, LB22's, LB28's, LB29's and LB30's, section 5.3's Polish and Portuguese hyphens
  and LB15c's "subtract .5" — and a test for the opening, closing, quotation and dash rules.

## The choices, each a choice

- **The soft hyphen is not read.** A break at U+00AD shows a hyphen the text does not hold, which
  this layout does not draw; a broken record holding one stays declined by name.
- **No East Asian context.** LB19a and LB30 depend on East_Asian_Width; of the characters read only
  U+3000 is East Asian, and LB19a reads it as the formula says. `AI` resolves to `AL`, which is
  LB1's table's resolution where no East Asian context is known.
- **A character not read is `AL` while the record is broken** (LB1's resolution of `XX`), and the
  record is declined by name; the decline's message now says it breaks "by UAX #14" and names a
  character "whose line-breaking class this layout does not read".

## Left

Scripts beyond Latin Extended-A (Greek, Cyrillic, CJK and their classes `ID`, `NS`, `CJ`), the soft
hyphen's displayed hyphen, and combining marks (LB9, LB10).
