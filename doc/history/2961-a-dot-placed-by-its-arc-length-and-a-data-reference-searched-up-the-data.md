# 2961 — A dot placed by its arc length, and a data reference searched up the data

An audit round, lane 6: queue Q037, review 2373's P01 and review 2374's L01, L02 and L03. Three
fixed, one answered with evidence.

- **P01** (ADR 7893): `render-cpu` dashed a pattern holding a zero-length dash at a resolution
  scale of one in the path's own space, so a magnified curve was measured by its chords. The 13th
  dot of `[0 1] 0 d` under a round cap on a radius-2 circle at 50 px/unit was drawn 16.07 px from
  arc length 12 (the review derived 16 by reading); it is now dashed at the device matrix's
  `compute_resolution_scale`, as the `[0.001 0.999]` route already was, and lies within a pixel
  of the closed form and of that route. New test `all::zero_dash_along_a_curve`.
- **L01** (ADR 7894): a `dataRef` binds only a node of its container's kind (XFA 3.3 p. 199's
  "of the appropriate type"); one naming only nodes of the other kind is declined by name, since a
  node made beside a same-named node of the other kind would take an index p. 199 does not state.
- **L02** (ADR 7894): an unqualified reference's first term is searched by p. 114's order (the
  scope's children, then each ancestor's, up to `xfa:data`), and its absent tail is made under the
  node found. `parent` climbs (p. 103), and `$record` or `$data` alone name themselves.
- **L03** (answered, ADR 7894): creation (p. 199) and attribute matching (p. 202 step 3) were built
  by ADR 7437. The rest is now declined by name: a `dataRef` with no `ref` was declined as
  grammar not followed and now has its own reason. A relative reference with no scope can't be
  reached (the root binds the record, p. 182) and is answered by a typed reason.
- **Census**: `xfa_page_one_census` printed the same lines before and after, on both the tracked
  corpus (168 lines) and the linked set (3150).
- **raster_golden**: held 974, moved 0. No tracked first page has a zero-length dash along a
  magnified curve.
- Stage 5 of `how-a-glyph-reaches-the-screen.md` was re-read whole (it rests on `stroke.rs`).
  It held; it gained a sentence on the measure and was stamped. The §8.4.3.6 ledger row's note
  gained the same sentence; its status (`implemented`) is unchanged.

**Gates.** `final.sh` on the final source (stamps equal at start and end): fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (10178 passed, 85 skipped; audit-diff: failed 0, expected 0), doc 0, fuzz 0,
corpus 0, raster_golden 0 (held 974, moved 0), drawn_while_read 0, census 0 (unchanged). conf 100,
on this paragraph alone, then a placeholder; rerun after it was written: exit 0.

**Left.** P03 (`tiny-skia` sums dash lengths in `f32`) is filed separately and not taken here.
L02's index inferral (pp. 115–118) was not read against the code.
