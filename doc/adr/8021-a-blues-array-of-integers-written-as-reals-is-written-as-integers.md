# 8021 — A blues array of integers written as reals is written as integers

Session 2977. Status: **accepted and built** in `crates/pdf-font/src/type1_followed.rs` (`blues_key`,
`with_integer_blues`, `integer_written`), reached through `pdf_font::type1::with_format_followed` and answered at the
converter by `crates/pdf-archive-convert/src/type1_format.rs` under the rewrite `type1-font-format-followed`. Context:
ADRs 7237, 7325, 7837, 7973. Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9
(Table 124); Adobe Type 1 Font Format (1990), sections 5.3 to 5.5, cited by section and paraphrased
(`doc/third-party-data.md`).

## The question

pdf.js's `issue845r` is refused on `fonts/type1-programs-follow-their-format` because its Private dictionary states
`/BlueValues[-10.000 0.000 515.000 523.000 698.000 708.000 750.000 762.000]` and `/OtherBlues [-222.000 -216.000]`,
and section 5.3 has `BlueValues` hold integers (sections 5.4 and 5.5 the other blues arrays likewise). ADR 7325
refused "a real where an integer stands" as a value of the producer's. Is this one?

## What the text says

Section 5.3 gives the alignment zones as pairs of integers in character space; nothing in chapter 5 reads the form a
number was written in, only its value. A PostScript real whose fraction is all zeros and the integer before its point
are one number: `-10.000` and `-10` state the same bottom edge of the same zone.

## Decision

**Where a blues array is departed from only by elements written as reals whose fraction is zeros, each such element
is written as the integer before its point**, in place, and the array otherwise as it was. Nothing a producer stated is
chosen: every zone edge is the number the producer wrote, and every value a rasterizer derives from the zones
(`BlueScale`'s comparison, `BlueShift`, `BlueFuzz`) is unchanged. The program is judged again whole, and every glyph
is drawn from both through `pdf_font::type1::Program` at the program's own points (ADR 7837).

Not written, refused by name as before: an element with any other fraction (`-10.5` is another edge than any integer,
and rounding it chooses one), an element that is no number, an array not bracketed or not found before the first
charstring is defined.

## Consequences

`issue845r` is restated on this row and judged again; what it stops on next is the record's. ADR 7325's "a real where
an integer stands" now reads "with a fraction": `issue2176`'s `/BlueShift 5.1` stays refused (a value), and so does
any blues element with a fraction.
