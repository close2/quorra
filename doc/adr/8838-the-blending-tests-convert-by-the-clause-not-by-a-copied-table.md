# 8838 — The blending tests convert by §10.4.2.5, not by a copied table

Session 3080. Status: **accepted** and **built**. Amends ADR 0251's worked number. Context: ISO
32000-2 §10.4.2.1, §10.4.2.5, §11.4.7; review 2311 finding T02 (with review 2308's D01). Code:
`crates/pdf-render/src/blending.rs` (tests: `device_cmyk_to_rgb`, `sampled`, `process_inks`).
Tests: `pdf-render` `blending::tests::half_of_registration_black_over_paper_is_converted_after_compositing`,
`the_two_ends_of_the_cube_survive_the_round_trip`.

## Context

The tests composited through a sixteen-corner table copied by hand, eleven of whose corners
review 2308 found no source for. Their expected colours followed from it: half of registration
black was asserted at 76.0 of 255 in red, the table's average, and cyan alone at `(0, 173, 239)`.
§10.4.2.5 gives `1.0 - min(1.0, 0.498 + 0.498)`, 1 of 255, for the first and `(0, 255, 255)` for the
second. A test whose oracle nobody can derive checks only that the code still agrees with the copy.

## Decision

What the tests ask of the module — composite in the group's space, then convert (§11.4.7) — holds
for any samples, so their space is §10.4.2.5's own conversion, which needs no profile: a function in
the test module, sampled at 0, ½ and 1 per axis. The conversion is linear in every cell of that grid
where no `ink + black` crosses 1.0, the whole cell `[0, ½]⁴` included, so the interpolated grid *is*
the clause at the half-black fixture and at every grid point, and each expected value is computed
from the clause in the test. §10.4.2.1 ranks §10.3's ICC route above §10.4.2.5; that route is the
interpreter's to choose and to hand over as samples, and is not what this module is tested on.
The finer-grid test resamples §10.4.2.5's sixteen corners, which tests the same property.

## Consequences

ADR 0251's 76.0 and its 51.5 gap were properties of the copied table, not of compositing in the
group's space; under §10.4.2.5 the same fixture converts to 1 against 128 on the device. ADR 0251's
argument stands; its number is this one. The shipped press's corners (`pdf_colour`'s
`CMYK_CORNERS`, ADR 6517) are review 2308's D01 and are untouched here: these tests no longer copy
them.
