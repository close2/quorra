# 9726 — A soft mask's group is run as seen, whatever section established it

Status: accepted. Session 3220. Review 3211 findings I02 and I15. Clauses: ISO 32000-2 §8.11.3.1, §8.11.3.2, §11.6.5.1
and Table 142.

## Context

`gs` evaluates a soft mask at once, because §11.6.5.1 fixes the mask's coordinate system there. The evaluation runs the
mask's group through the same interpreter, with the state that belongs to the page's own marks set aside. The count of
hidden optional-content sections was not among it. So a mask established inside a hidden section was built from a group
that painted nothing: zero everywhere for `/Alpha`, the backdrop's luminosity for `/Luminosity`. The parameter persists
past `EMC`, and it erased what the page painted next, which is in no layer. Nothing was reported.

§8.11.3.1 answers it: hidden content is not drawn, state operations are still applied, and "graphics state parameters
that persist past the end of a marked-content section shall be the same whether the optional content is visible or not".

## Decision

1. **The count is set aside for the group's run and put back after.** A section of the group's own is counted from zero
   and still hides what it holds.
2. **A luminosity group's `/CS` that yields no space is reported** as an absent one is, and with it the `/BC` that
   cannot be read without its component count. The drawing is unchanged: device RGB over black.

## What else is built while a section is hidden

Nothing else outlives the section in a form that depends on it. A tiling cell is run by the operator that paints with it
and never kept; a Type 3 glyph is not run for a hidden show string and its description is not cached as marks; a form's
result is placed where it is drawn; the font, image and shading caches hold what a resource says and not what a section
showed; a clip and the text matrices are state and are applied either way.

## Consequence

A page that sets a mask in a layer that is off, and paints after the layer, gains the marks the empty mask took away.

Tests: `pdf-model`'s `optional_content`: `a_soft_mask_set_inside_a_hidden_section_is_built_whole`,
`a_hidden_section_inside_a_soft_masks_group_hides_its_own_content`; `soft_masks`:
`a_luminosity_groups_unreadable_colour_space_is_reported_with_its_backdrop`.
