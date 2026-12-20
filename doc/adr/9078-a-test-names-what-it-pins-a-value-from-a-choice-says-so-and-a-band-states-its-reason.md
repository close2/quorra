# 9078 — A test names what it pins: a value from a choice says so, and a band states its reason

Session 3110. Status: **accepted, built** (test comments and assertions only; no production behaviour).
Review 2311 (test evidence), findings D04, T04, T08 and T09; `CLAUDE.md` principle 5; ADRs 0025, 0064,
1502, 1515, 2812, 3334, 3729, 6517.

## The decision

1. **A test that pins a documented choice says it is a choice and names the ADR.** D04's ten sites
   (area-averaged reduction, sub-pixel coverage, the grid-fit tie rule, the dash bound's coverage, the
   word-gap threshold, the press's corners, rich text's bold weight, generic families and line height,
   the FDF refusal, the page-to-pixel rounding) each carry one sentence saying what the clause states
   and that the pinned value is not it. The word-gap module sentence that read "every expected readback
   follows from §9.4.4's `tx`" now says which half does (the steps) and which does not (the threshold).
2. **A value derived through a chosen table is stated once, where it is defined.** The black-generation
   pixel `[51, 58, 74, 255]` was a bare literal eleven times (and one comment still said
   `(52,62,79)`, the value before ADR 6517 replaced the corner table). It is now
   `pattern_tint_context::BLACK_GENERATED_PAIR`, whose comment gives §10.4.2.4's step to
   CMYK(.6,.4,.2,.6) and says the step from inks to pixel is the shipped press, not §10.4.2.5; a test
   recomputes it from the inks through the press's cube, and the eleven sites name the constant.
3. **A band is derived or it is said to be a choice.** The nested-square fill is exact (every edge on a
   whole device unit, so coverage is 0 or 1): its band is a rounding allowance of 1e-6 pixels, not 40.
   The step pixel of an anti-aliased shading is 8 samples of 0 and 8 of 255, 127.5, held as 127 or 128:
   its band is `127..=128`, not `96..=160`, and holds for the radial as for the other two. The three
   black-point tests assert the uncompensated dark as `expected(DARK)` — profile A's last grid point,
   a tenth of its white, a grey of about 89 — within the file's one level, where they asserted `> 60`.
4. **An assertion reaches its name or the test is renamed.** The note's default style now changes the
   picture (a style stating the `/DA`'s own size changes nothing; a larger one draws more ink); the
   Type 3 glyph's refusal asserts the colour the document stated, not any two channels that differ; the
   family-name test states the seven names and nine near-misses and loses its dead `let _`; the empty-
   document graphics test fails if it visited no row.

## Left

Four sites in the owner's `*_spec_audit.rs` files stay as filed: a round does not edit them (Q2610).
