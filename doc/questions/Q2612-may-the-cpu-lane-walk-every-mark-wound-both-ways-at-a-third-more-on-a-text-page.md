# Q2612 — May the CPU lane measure every mark wound both ways as its set, at a third more instructions on a text page?

Source: round 3112 (review 2373 finding P02); proposed ADR 9096; `crates/render-cpu/src/area.rs` (`fill`,
`overlaps`, `Accumulator::measure_overlapping_rows`). The change is `~/scratch/agent/r3112/p02-held.patch` with its
ADR beside it (`~/scratch/agent/r3112/9096-a-mark-wound-both-ways-is-measured-as-the-set.md`), held out of the
branch because `raster_golden` moved and the round may not regenerate it on its own say.
Status: **open** — answered when `A2612-may-the-cpu-lane-walk-every-mark-wound-both-ways-at-a-third-more-on-a-text-page.md`
exists beside this file.

## What the round found

`area` reads a pixel's coverage from the signed integral of the winding number, and measures a row as the set
§8.5.3.3's rule declares inside (ADR 1341) only where the integral shows a winding past one or both signs in the row.
Two portions wound against each other in pixels they share, with neither covering more of any pixel of the row,
show neither: two thin bands side by side, one wound each way, each `0.3` of a row of pixels, are drawn at `0`
where both rules declare `0.6` inside. A planted test (`overlapping_portions::bands_wound_against_one_another_in_one_pixel_are_both_painted`)
fails on `main` and passes with the change; the same bands wound the same way are its control. §10.7.4: "The area
covered by painted pixels shall always be at least as large as the area of the original shape."

The integral has lost the difference, so the change takes the sign from the path: a mark holding subpaths of both
orientations (an exact closed-form area per subpath, no flattening) is measured as the set. A glyph's counter is
wound against its outline, so glyphs with counters are now walked; that walk also settles glyphs whose contours
overlap one another, ADR 1347's residue.

## What it moves, and what it costs

- **Pixels.** `raster_golden` moved nine first pages, 193 pixels, all but one lighter. Read against the same pages
  drawn at eight pixels per unit and box-averaged, 164 of 165 pixels on the four pages read are closer to the change,
  within half a level, where the integral was up to 57 levels dark. Every move is toward the set's area.
- **Time.** Callgrind, `callgrind_rasterise`, `gates` profile: ISO 32000-2's page 101 (twenty draws) +32.6%
  instructions, `bug1820909.1.pdf` (five draws) +19.3%. The CPU lane is the oracle and the lane past the device's
  bound; the device lane and the launch and turn gates do not take this route.

## The question

1. **Take it as it is**: every mark wound both ways is measured as its set, at the price above. *(Recommended:
   principle 1 puts the set's area before the instruction count, every move is a correction, and the cost falls on
   the lane that is not page one's default.)*
2. **Take it with a cheaper counter test first**: a round finds a construction that proves a counter nests inside
   its outline without crossing it, so that such a glyph is not walked, and lands both together.
3. **Leave P02 as a named residue** beside ADR 1347's, and keep the integral's reading.

## What the tree does meanwhile

Option 3: the integral is read as before, and P02 is left in the audit queue naming this question.
