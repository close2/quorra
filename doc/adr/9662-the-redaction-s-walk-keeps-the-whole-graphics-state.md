# 9662 — The redaction's walk keeps the whole graphics state

Status: accepted. Session 3197. Review 3201 findings T15, T17, T18, T19, T21 and T22. Clauses: ISO 32000-2 §8.4.2, §8.4.5,
§8.5.3.3.2, §8.7.3.1, §9.3.1, §9.4.1, §11.6.5.1. Builds on ADRs 1352 and 3946.

## Decision

- **`q`, `Q` and `Do` save the text state.** Table 51 counts it among the graphics state's parameters, so one record
  (`Saved`) holds the transform, the graphics parameters and the text state. The two text matrices belong to a text
  object (§9.4.1): a `Q` puts them back only inside the object whose `q` saved them.
- **A graphics state's `/Font` is the font in force**, chosen by the same function `Tf` uses.
- **A `"` operator sets the word and character spacing** and leaves them set (Table 107).
- **A projecting cap's corner** is half the line width times √2 from the endpoint, so the reach of a stroke is.
- **Every tile the region can meet is read.** The tiles are enumerated over the region's intersection with the painted
  area, lazily. Past the bound the page is refused, except where the cell paints only paths another tile also shows.
- **A cell starts from the state its parent stream began with** (§8.7.3.1), and not from the pattern's own colour.
- **A split soft mask is restated from the state that established it**: the group's own `gs` is put back with the frame.
- **A ring paints unless it encloses nothing.** The signed area of a figure of eight is zero and both lobes are painted.
  Where the sum is zero the ring is reduced by the vertices that lie along a line with their neighbours; it is dropped
  only if fewer than three remain.

Tests: `redaction_walk_state::the_text_state_a_nested_level_set_ends_with_the_level`,
`a_font_still_shown_after_a_restore_keeps_what_describes_it`, `the_spacing_a_quote_operator_set_is_in_force_after_it`,
`a_graphics_state_s_font_is_the_font_in_force`, `the_corner_of_a_projecting_cap_is_a_mark_the_region_can_meet`,
`a_tile_past_the_first_ones_is_read_as_the_first_is`, `a_mask_whose_group_sets_a_state_of_its_own_is_copied_as_the_mask`,
`a_figure_of_eight_keeps_what_the_region_does_not_cover`; `redact::paths::a_ring_of_no_signed_area_is_kept_only_where_it_paints`.
