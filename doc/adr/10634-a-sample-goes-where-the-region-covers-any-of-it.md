# 10634 — A sample goes where the region covers any of it

Status: accepted. Session 3420. Review 3418's C03. Clauses: ISO 32000-2 §12.5.6.23, §8.9.5.2. Amends section 2 of ADR 1126. Code:
`redact.rs` (`cleared_cells`, `SampleAxes`), `redact/images.rs`, `redact/inline.rs`.

## Context

§12.5.6.23 has "that portion of the image data" destroyed that a region contains. ADR 1126 destroyed a sample where the region held its
middle. A picture of few samples is drawn with large ones: a region over the lower two fifths of a picture one sample high held no middle,
so nothing was destroyed, and the picture was counted as cleared.

## Decision

1. **A sample is covered where the region and the sample's own area share more than a rounding.** §8.9.5.2 gives a sample one cell of the
   unit square, and the transform makes that a parallelogram on the page. What the region covers of it shows the sample's value. The two
   are tested for a line that parts them, along the sides of both. The rounding is a 1024th of a unit, so a region that ends on the line
   between two samples takes the one inside it only. A sample whose middle is in the region is covered whatever its size.
2. **A picture placed with no area is tested whole**, since its transform has no inverse to find the block of samples with.
3. **A picture is counted as cleared, and an edit made for it, only where a sample of it was covered.** The box round a turned picture may
   meet a region that the picture does not.

## Not chosen

**The middle.** It leaves up to half of a sample's colour in view under the region.

**A share of the area,** a half or a tenth. No share is safe for a picture of one sample, and any number would be a guess.

**Cutting the sample in two,** by writing the picture with more samples. It would keep what is outside the region exactly, and it means
composing a new picture, with every codec, mask and `/Decode` that goes with it. It is open to a later round.

## What it costs

The picture loses up to one sample more on each side of the region. At 300 dpi that is a twelfth of a millimetre. A picture of a few large
samples loses much more: a page background written as one row of colours goes black for the full height of the page wherever a region
touches it. The clause asks for the data to go and does not ask for the rest to stay, so the error is on that side.
