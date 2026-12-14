# 7230 — A multiple master instance takes the Type 1 `.notdef` route

Session 2878. Status: **accepted** and built. Extends ADRs 2578 and 2620 (a simple CFF or Type 1
program given a copy of `.notdef`) and ADR 2601 (the sentence naming the format). Clauses: ISO
32000-2 §9.6.2.3, §9.9.1's Table 124; ISO 19005-2 sections 6.2.11.4.1 and 6.2.11.8, ISO 19005-4
sections 6.2.10.4.1 and 6.2.10.9 (paraphrased, ADR 0187). Code:
`crates/pdf-archive-convert/src/fonts/cff_notdef_glyph.rs` (`program_of`), the sentences in
`src/fonts/notdef_format.rs` and `src/decision/fonts.rs`. Test: `tests/archive/cff_notdef_glyph.rs`'s
`a_multiple_master_instance_is_given_glyphs_as_a_type_1_font_is`.

## Context

`6-2-11-4-1-t02-fail-b` and `6-2-10-4-1-t02-fail-b` show `#` in an `MMType1` font whose
`/FontFile3` is a `Type1C` program without `numbersign`. The code reaches `.notdef`. The route that
copies `.notdef` into a simple CFF or Type 1 program admitted only `/Subtype /Type1`, so both files
were refused, and the refusal said the font was "another kind".

## Decision

1. **`MMType1` is admitted beside `Type1`.** §9.6.2.3 gives an instance's dictionary "the same
   entries as a Type 1 font dictionary", apart from `Subtype` and the spelling of `BaseFont`.
   Table 124 admits `/FontFile` and `/FontFile3 /Type1C` "for a Type1 or MMType1 font dictionary".
   The program is the one the `Type1` route already extends.
2. **No new proof is added.** The instance's design coordinates apply to every glyph alike, so a
   copy of the `.notdef` charstring draws what `.notdef` drew. The existing reload, which checks
   every shown code's outline and advance, is what proves this for each file.

## Consequences

Both witnesses convert under `as-shown` and `as-if-printed`, and veraPDF passes all four outputs.
The refusal sentences now list "a Type1 or MMType1 font" wherever they listed the Type 1 route.
