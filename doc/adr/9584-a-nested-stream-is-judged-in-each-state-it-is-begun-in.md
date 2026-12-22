# 9584 — A nested stream is judged in each state it is begun in, as far as its content reads the state

Status: accepted. Session 3182. Review 3171 findings G02 and G03. Clauses: ISO 32000-2 §8.10.1; ISO 19005-2 and
ISO 19005-4 section 6.2.4.3. Extends ADR 4111, which keyed a walk by the two spaces' component counts.

## Context

§8.10.1 begins a form in the graphics state in force at its `Do`. The survey walked a stream once for each page,
stream, soft-mask route and pair of component counts, so a form first invoked in mode 3, under another font or
inside a group that licenses DeviceRGB was never judged as it stood the second time. An image's record carried
no blending space at all, so part 4 reported a DeviceRGB image a group's ICC RGB space licenses.

## Decision

- **The key is every part of the state a record is made from** (`survey/begun.rs`): the spaces' kinds, the CMYK
  and overprint parameters, the blending space; and the font, rendering mode, spacing and open marked-content
  identifiers.
- **The text half is asked only of a stream that shows text**, itself or through one it invokes. An icon invoked
  under a hundred identifiers is walked once.
- The transparency conditions stay out, since they mark the page at the `Do`, and the leading, which ADR 3893
  follows on its own.
- An image, inline or not, is recorded in the blending space in force.

The initial DeviceGray and a DeviceGray an operator selected are two starts: only the first is recorded where it
paints. **Witness**: `issue19360.pdf` at part 4 no longer fails section 6.2.4.3 for DeviceRGB, whose image stands
in a page group of an ICC RGB space.

Tests: `an_image_is_judged_in_the_blending_space_in_force`, `a_form_begun_in_another_text_state_is_judged_again`,
`a_form_begun_outside_the_licensing_group_is_judged_again`, `a_form_is_walked_again_only_for_what_it_reads`.
