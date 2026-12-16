# 7861 — An empty `/CropBox` gives way to the ancestor's

Session 2957, an audit round (review 2372, finding R05). Status: **accepted and built**
(`stated_crop_box` in `crates/pdf-model/src/page.rs`; the test
`a_zero_area_crop_box_gives_way_to_the_ancestors` in `crates/pdf-model/tests/page_geometry.rs`).

## The question

A page states `/CropBox [0 0 0 0]` — the form damaged files write — under a `/Pages` node that
states a usable crop box. The reader kept the empty box as the page's stated value, so the
ancestor's was hidden, and `build_page` then read the empty box as absent and fell back to the
media box. A crop box that is no rectangle at all fell back to the ancestor's; the two
malformations were read differently, and `crop_box_defined` was true for a box the reader ignored.

## What the clause decides

§7.7.3.4: "If such an attribute is omitted from a page object, its value shall be inherited from an
ancestor node in the page tree." An empty rectangle is stated, not omitted, so the clause does not
make it inherit; §14.11.2.1 intersects a box with the media box and says nothing of a box that
encloses no area of its own. Nothing decides it, so whatever the reader does is a repair.

## Decision

The repair is the one already logged, `PAGE_BOUNDARY_UNUSABLE` ("read as absent"), and *absent* is
taken at its word: where the node states it, an empty crop box is read as if omitted, so the
ancestor's box applies, or Table 31's default, the media box, where none does. It is logged once, at
the node that states it. `crop_box_defined` then reports a usable box only, so §14.11.2.2's Table 396
styles no box the reader set aside. The `/MediaBox` already distinguishes the same way
(`usable_media_box`).

## Cost

None in the common case. A file whose empty crop box meant "show nothing" — a reading no clause
supports — is shown at the ancestor's crop, as it is where the box is no rectangle.
