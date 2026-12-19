# 8805 — A Type 1 `BlueScale` past its restriction is written within it, at `content-as-drawn`

Status: accepted. Session 3076. Amends ADR 7325's list of refused departures by its first entry; ADR 8023's
singletons stay refused. Built in `crates/pdf-font/src/type1_followed.rs` (`blue_scale_height`,
`blue_scale_within`, `with_number_replaced`, the second pass of `with_structure_followed`,
`FormatFollowed::blue_scale_restated`) and `crates/pdf-archive-convert/src/type1_format.rs`
(`Followed::restates_blue_scale`), answered in `decision.rs` and listed in `decision/fonts.rs`'s
`CONDITIONAL`. Clauses: ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2, ISO 32000-2 §9.9's
Table 124, Adobe Type 1 Font Format (1990) sections 5.3 to 5.6, cited and paraphrased (`doc/third-party-data.md`).

## Context

`fonts/type1-programs-follow-their-format` was the largest `not-built-yet` group no owner answer holds:
eight files across pdf.js and `doc/corpora` refused on section 5.6, which has `BlueScale` times the tallest
alignment zone stay below 1 (`doc/todo/72` section 4's proposal). ADR 7325 refused it because another value
is this converter's, not the producer's. The value decides the point size below which a hinting rasterizer
suppresses overshoot, and nothing else. This reader draws a Type 1 program without hints (`pdf_font`
hints only TrueType's interpreter-bound family, ADR 0727, and the CFF a Type 1 program is refiled as
carries none, ADR 3173), so no outline it draws reads `BlueScale`.

## Decision

- `pdf_font::type1::with_format_followed` writes a `BlueScale` past the restriction as the largest
  six-place decimal whose product with the tallest zone is below 1: `k` millionths, `k` = 999 999 ÷ the
  height, rounded down (six places is the precision of section 5.6's default, 0.039625). Where the
  dictionary states none and the default is past the restriction, the entry is added. A stated value that
  is not one number token is refused as before.
- The judge holds section 5.6 only over zones of integers, so blues written as reals (ADR 8021) hide it
  until they are restated: the structure restatement runs a second pass over its own result
  (`issue845r` needed it).
- `FormatFollowed::blue_scale_restated` carries the fact through the `OtherSubrs` and charstring stages,
  and the row's answer loses `content-as-drawn` beside ADR 7445's `counter-control-hint`. A profile that
  withholds either keeps the refusal, as `Unauthorised`.

## The proof that the drawing is unchanged

Each of the eight sources was copied with only its Type 1 programs' `BlueScale` changed as above
(decrypted, the number replaced, encrypted again, written by `qpdf`'s JSON update, nothing else touched).
`quorra-transform render` of source and copy: all 553 pages byte-equal at 72 dpi, and the three smaller
files' 11 pages byte-equal at 300 dpi. `draws_as_it_did` holds every glyph's outline and advance equal.

## Consequences

- Tests: `type1::followed_tests`'s five `blue_scale` tests and the converter's two in
  `tests/archive/type1_format_followed.rs` (unauthorised, then authorised at both parts; both losses
  together, one of them not enough). Each fails with its branch planted out: replace, add, the second
  pass, the flag through the charstring stage, the decision, the two losses joined, the flag recorded.
- Six of the eight convert under `as-shown` (five) or `as-if-printed` (six) at 2b and 4; veraPDF 1.30.3
  passes all 32 outputs. `issue845r` now stops on a `seac` charstring departure and `3253-Article…` on a
  `BlueShift` written as a real, both refused by name. `no-data-loss` keeps all eight refused.
