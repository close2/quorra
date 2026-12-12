# 7021 — A grey its clause makes achromatic is written as one

Session 2852. Status: **accepted**. Context: `doc/questions/Q2301` and the owner's answer `A2301` (option 2),
ADR 6605, ADR 6349 (step 2). Clauses: ISO 32000-2 §8.6.5.2, §8.6.5.5, §8.6.5.6; ICC.1:2022 Annex F.2 and
clause 6.3.2.2.

## The question

ADR 6605 writes an image one byte a sample only where the four bytes the four-byte route computes for
every level are a grey (`layout::neutral_levels`). Two families ADR 6349 counted as neutral by
construction failed that table at a few levels, each one unit off in one channel: `CalGray` (levels 51,
170, 171, 238 and 239 under a D65 white and gamma 2.2; twelve under a D50 white and gamma 1.0) and a
one-component `ICCBased` profile on Annex F.2's grey-curve model (Adobe's "Dot Gain 20%", which
`PDFBOX-1350-0` names as page one's `/DefaultGray`: seven of 256 levels). Both clauses make every colour
of the space a multiple of a white, so a grey; the conversion through XYZ and sRGB's matrix leaves a
rounding. The owner chose option 2: the clause's grey is written.

## The decision

**Converted into the device's RGB, such a colour is written as one value in all three channels: the
median of the three the conversion computes.** `achromatic_xyz_d50_to_srgb`
(`crates/pdf-colour/src/colour/cie.rs`) is `xyz_d50_to_srgb` with its grey written once, so the rule that
one function turns an XYZ into a pixel still holds. It is taken by

- `ColourSpace::to_rgb_at`'s `CalGray` arm, after the same Bradford adaptation onto D50 as before;
- `Profile::to_rgb_with`, wherever `Profile::answers_grey` holds: the route the intent takes is a grey
  curve with no `A2B` table, under any intent but the absolute colorimetric one.

Every route that asks the device conversion — a fill, a stroke, a glyph, an image's per-level table in
each of its layouts, a shading's ramp, an `Indexed` palette over such a base, a calibrated grey group's
curve out — therefore answers the same grey, and a fill matches an image of the same level.

**Why the median.** At every off level found, two channels agree and the third is a unit away; the median
is the value the two agree on, and where all three agree it is that value, so no level that was already
grey moves. A byte's rounding is monotone, so the median's byte is the median of the three bytes and the
one-byte raster is the four-byte one's twin without a second rounding. ADR 6605's predicates are
unchanged; `neutral_levels` now finds these spaces neutral at every level.

**What keeps its three channels.** A one-component profile whose route is a lookup table states its own
outputs, which may be a tint, so it keeps the table check (A2301). Under the absolute intent clause
6.3.2.2's Equations (4) to (6) scale each channel by the media white's own ratio, so a profile whose
`wtpt` is a tinted paper answers that paper, which is the intent's purpose; that intent is not written as
a grey. The conversions *into* a group's blending space and into a press are not the device's RGB and do
not change.

## Evidence

- `PDFBOX-1350-0` page one (probe from round 2800, rerun before and after): each of the 45 images
  2445 × 4724 is written `Rgba` before (46 200 720 bytes; 2 079 032 400 for the page) and `Grey` after
  (11 550 180; 519 758 100). The seven off levels go from 7 to 0; the 8 374 samples at them each move one
  unit in one channel.
- `raster_golden`: four first pages move, each examined by eye before re-blessing. `calgray.pdf`, 39 929
  pixels, one channel by one unit, all now grey; `issue15096.pdf`, 2 pixels; `issue15372.pdf`, 23 pixels
  at the anti-aliased edge of white text painted `1 scn` in a one-component `ICCBased` space over blue, the
  blend moving one unit because the white is now exact; `bug1721218_reduced.pdf`, its list only (a colour
  value in the list, no pixel).

## Cost

One unit in one channel at a few levels of each such space, on every page that draws one; in exchange the
witness's page one holds about 1.45 GiB less raster, and these colours are the greys their clauses state.
