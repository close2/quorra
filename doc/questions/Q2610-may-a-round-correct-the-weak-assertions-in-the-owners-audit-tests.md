# Q2610 — May a round correct the weak assertions in the owner's `*_spec_audit.rs` tests?

Asked by session 3110, which took review 2311's findings T08 and T09 and **left four sites that sit in
files the owner wrote** (`crates/pdf-model/tests/` `text_clip_pixels_spec_audit.rs`,
`need_appearances_all_visible_widgets_spec_audit.rs`, and `crates/pdf-archive/tests/`
`silent_repairs_spec_audit.rs`). **Not a blocker**: the rest of both findings is corrected, and nothing
waits on this answer.

## What each site is

- `text_clip_pixels_spec_audit.rs`, `glyph_clip_restricts_later_graphics_to_the_glyph_outline`: the
  interior is asserted `> 245` and `< 10` where the glyph's interior is 255 and 0 (2311-T08).
- `need_appearances_all_visible_widgets_spec_audit.rs`: the test is named for one outcome and either of
  two outcomes passes it (2311-T09).
- `silent_repairs_spec_audit.rs`, `repair_is_reported` and the two tests the review names: any new
  failure satisfies "the repair is reported" (2311-T09).

## The question

The round rules say an owner's audit test is never edited to make a change pass. None of these edits
would make a change pass: each would make an assertion reach what its name claims. **Is that a round's
edit to make, or does the owner's word on the file come first?** If a round may, the next one takes
the four sites as one small change; if not, they stay as filed and 2311's queue lines say so.
