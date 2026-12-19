# 8733 — A colour space name nothing defines is written as the `DeviceGray` this reader drew

Status: accepted. Session 3067. Amends ADR 2500's table of refused categories for one of its three
rows. Built in `crates/pdf-archive-convert/src/reader_resources.rs` (`empty_resource`, `supply`,
`read_against`, `states_default_gray`), `prepare.rs` (`colour_spaces_as_drawn`), `decision.rs` and
`decision/colour_and_graphics.rs` (the row's `CONDITIONAL` entry). Tests:
`tests/archive/reader_resources.rs`'s two `a_colour_space_nothing_defines_*`.

## Context

ISO 19005-2 and ISO 19005-4 section 6.2.2 ask every name a content stream uses to be defined in its
resources. ADR 2500 defines a missing name as an empty resource of its category, which draws the
nothing this reader drew, and refuses a colour space, a pattern and a shading by name: the standard
has no empty value of them.

That refusal was right for the pattern and the shading, and it was not the whole story for the
colour space. A `cs` or `CS` whose operand names nothing is not drawn as nothing. ISO 32000-2
§8.6.3 makes the operand a family name or a key into the `/ColorSpace` subdictionary, whose value
"shall be a colour space array or name", and neither it nor §8.6.8's Table 73 says what a key that
reaches no entry selects. This reader's choice is in
`pdf-model`'s `set_colour_space`: it notes the miss, selects `DeviceGray` and its initial colour,
and reads every `sc` or `SC` after it in that space. The marks are drawn grey.

The veraPDF corpus census refused two part 4 documents at this row, `6-2-2-t02-fail-d` (a form
states an empty `/Resources` and selects `/CS0`, which only the page defines) and `6-2-2-t03-fail-a`
(a form states none and the page defines nothing).

## Decision

- **The name is defined as `/DeviceGray`**, the family name as the dictionary value, which §8.6.3
  admits, in the same
  place ADR 2500 puts any other category's empty value. The content stream keeps every byte.
- **It costs `content-as-drawn`.** The colour is this reader's choice for a file that states none,
  not the producer's statement, which is the loss ADR 3643 gives a bare blend-mode name restated as
  the `Normal` this reader draws. The row is now `Conditional::PerDocument`: mechanical where only
  categories with an empty value are defined, the loss where a colour space is.
- **Refused where the dictionary states a `/DefaultGray`.** §8.6.5.6 has a `DeviceGray` selected
  under a `/DefaultGray` drawn in that space, and the reader's own `DeviceGray` for a missing name
  does not go through it, so a definition there would draw what this reader did not. The test reads
  the dictionary the stream was read against, as the source states it.
- A `Pattern` or a `Shading` stays refused, for ADR 2500's reason.

## Proof

- Both witnesses convert at part 4 under `as-shown` and `as-if-printed`, each output naming `/CS0
  /DeviceGray` where the stream reads it. veraPDF 1.30.3 fails each source at its one 6.2.2 test
  (6.2.2-2, 6.2.2-3), and all four outputs pass.
- The fill and stroke under the name draw the same pixels in the source and the output, on both
  targets. Each new test fails with its branch planted out: the flag that makes the row lossy, and
  the `/DefaultGray` refusal.
