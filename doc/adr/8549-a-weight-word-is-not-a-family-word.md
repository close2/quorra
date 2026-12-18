# 8549 — A weight word is not a family word

Session 3043. Status: **accepted**. Context: ADR 8519 traced `xfa_issue13597`'s title, typeface
`ITC Franklin Gothic Std Book` bold, which `/DR` does not supply, to a Times-Bold stand-in: the
stand-in is asked for as `ITCFranklinGothicStdBook,Bold`, and `pdf_font::substitute::family_of`
read `book` in it as a serif word. Code: `crates/pdf-font/src/substitute.rs` (`family_of`).

## What decides a family

The standard decides none of it: §9.5 NOTE 5 makes font substitution implementation-dependent, and
§9.8.2's Serif flag and §9.8.3.2's PANOSE classification are the descriptor's statements, read after
the name (ADRs 3102 and 3146 record the name words as choices). What the name can carry is of two
kinds. A **family word** names a typeface or a design class — `Times`, `Garamond`, `Bookman`,
`Helvetica`, `Serif` — and so says whether its glyphs have serifs. A **style word** names a member
of a family — its weight, slope or width — and says nothing about serifs, because every family has
members of it. This crate already lists the style words a file name spells (`names_a_style`), and
`book` is among them: the regular weight's name in Franklin Gothic, Futura, Avenir, Gotham and Gill
Sans, and in Caslon and Baskerville too. A word that names a weight in sans and serif families alike
is no evidence of either.

## Decision

1. **`book` leaves the serif words; the families it stood for enter by their own names**:
   `bookman` (ITC Bookman, URW Bookman), `bookantiqua` and `schoolbook` (Century Schoolbook, which
   `century` also reads). No other serif or sans word is a style word of `names_a_style`'s list, so
   the rule — family words decide, style words never — needs no further change.
2. **`gothic` stays out of the sans words**, as ADR 3146 chose: `Letter Gothic` is a monospaced face
   its descriptor's FixedPitch flag decides, and that flag is read after the name. A name saying
   neither kind of family word is decided by PANOSE, then the flags, then sans-serif (unchanged).

So `ITCFranklinGothicStdBook,Bold`, with no descriptor, is a sans-serif request: Helvetica-Bold
stands in. `CaslonBook` without a Serif flag is now a sans-serif request where it was a serif one by
accident; with the flag, as producers state it, it is a serif one.

## Consequences

`xfa_issue13597`'s title is set in Helvetica-Bold. It sets the title in 297 pt in a 273.6 pt draw
of fixed height (ADR 8519), so it still wraps into a box sized for one line; that overflow stays
ADR 8519's, which no constant is changed toward. Tests: `a_weight_word_decides_no_family`.
