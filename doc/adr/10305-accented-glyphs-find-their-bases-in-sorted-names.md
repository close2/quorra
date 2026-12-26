# 10305 — Accented glyphs find their bases in sorted names

Status: accepted, 2026-12-26. Context: Adobe Type 1 Font Format, section 6.4 (`seac`). Code: `crates/pdf-font/src/type1_widths.rs`. Test:
`type1_widths_tests.rs::the_bases_of_many_accented_glyphs_are_not_each_searched_for`.

## The question

The test counts name comparisons and failed at some runs. The names stood in a `HashMap`, whose seed differs in every process. In 400 runs of
the old code 396 compared 507 to 526 names and four compared 1013 to 1018. In those four the name every glyph asked for shared its probe
group and its seven tag bits with another name, so each of 500 lookups compared one more. The test's bound was 1006.

## Decision

**The names are sorted once and bisected.** The count is then the same in every process, and the bound is derived in the test's comment from the
sort and the bisection.

## Cost

About ten comparisons for a lookup in place of one. A font has a few hundred accented glyphs at most, and this runs once for a font whose
widths are checked.

## Not taken

- **A larger bound.** It would hide what the count shows, and a rarer seed would pass it too.
- **A hasher with a fixed seed.** A file could then choose names that collide.
