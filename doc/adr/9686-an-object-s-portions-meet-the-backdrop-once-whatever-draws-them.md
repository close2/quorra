# 9686 — An object's portions meet the backdrop once, whatever draws them

Session 3207. Status: **accepted**, built in `render-cpu` (`one_object`), `render-raster` through `raster-gpu`'s fill
encode, and `render-gpu`. Extends ADR 3006 from a stroke's dots to a fill's marks; keeps ADR 1875's discs.
Clauses: ISO 32000-2 §11.6.2, §10.7.4, §8.5.3.2.

§11.6.2: "Portions of an object shall not be composited with one another, even if they are described in a way that
would seem to cause overlaps". ADR 3006 applied it to a stroke's rest and its §8.5.3.2 dots. Three objects were left:

1. **A fill's §10.7.4 marks and its area.** `10 10 40 40 re 20 30 20 0 re f` is one fill. Its second subpath is given a
   line one pixel wide, and every backend drew that line and then the square: at alpha one half the row was 64 where
   the square is 128.
2. **A sub-pixel dot beside its own stroke's dashes** on the processor. A dot under one level is restated larger with
   its coverage in its alpha. The shape drawn once took the rest at full white and the dot at full white too, so the
   dot's coverage was lost and it was drawn at the restated size, opaque.
3. **A sub-pixel dot on its own stroke** (`thin_dots`), taken out of the path because the discs do not overlap one
   another; nothing asked whether they overlap the rest.

**Now.** The union of the portions is the object's shape, and the shape meets the backdrop once:

- `render-cpu` draws the portions in white on a buffer of their own, each at the coverage it stands for, and paints
  the surface through it. `one_object::united` is the one place, asked by a stroke and by a fill.
- `raster-gpu` puts the marks and the area in a layer in the knockout style, composited under the fill's own operator
  and soft mask. It is decided in the encode, where the marks are placed, because whether a mark and the area share a
  pixel is the viewport's answer; such a fill leaves no replay record for the same reason.
- `render-gpu` opens one layer under the command's blend and knocks out inside it.
- `pdf_render::thin_dots` answers `None` where a translucent dot may meet the ink of the rest, and the dot stays with
  the general split, which ADR 3006 covers.

**Where it is not done.** An opaque colour under Normal leaves the same page either way (ADR 3006). Portions whose
boxes, rounded out to whole pixels, do not overlap are one composite already, so a ruling beside a box costs no layer.
On the device backends a dot whose coverage is in its alpha keeps ADR 3006's exception.

**Cost.** One surface-sized buffer or one layer per translucent fill holding a collapsed subpath that meets its own
area. The question is a branch on an empty table for every other fill; past 2^14 pairs of marks the device answers
that they meet without asking. An *opaque shading* counts as a paint that may show the seam, because the device does not
ask a ramp or a mesh whether every colour in it is opaque; such a fill takes a layer it could do without and its pixels
are the same.

Tests: `render-cpu::one_object_once`, `pdf-render::thin_segment`, `raster-gpu::collapsed_fills`,
`render-raster::one_fill_once`, `render-gpu::one_fill_once`.
