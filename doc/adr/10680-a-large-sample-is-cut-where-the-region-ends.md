# 10680 — A large sample is cut where the region ends

Status: accepted. Session 3431. Review 3428's C03. Clauses: ISO 32000-2 §12.5.6.23, §8.9.5, §8.9.5.2. Amends ADR 10634. Amended by ADR 10701 (what is charged, and the line on smoothing). Code:
`redact/split.rs`, `redact.rs` (`image_grid`), `redact/images.rs`, `redact/inline.rs`.

## Context

A sample is one value for all its area, and a region that covers a corner of it takes the whole (ADR 10634). A page's background may be a
picture of one sample. A mark on one word then turned the whole page black, and the report said that one picture was cleared.
§12.5.6.23 has "that portion of the image data" destroyed that the region contains, and no more.

## Decision

1. **Where a sample that goes reaches more than 2 points past the region, the picture is written with each sample as several of the same
   value.** The pieces that the region covers go. The rest keep the colour they had. Only `/Width` and `/Height` change: each piece paints
   part of the area its sample painted, through the same `/Decode`, colour space and masks. A soft mask and an explicit mask are cut in
   their own grids.
2. **The pieces are at most 2 points long, and a picture is written with no more than 2²⁰ samples because of it.** Past that the pieces are
   larger. A picture at 36 dots an inch or more is written as before.
3. **It is cut along a side only where the region stops short along that side.**
4. **Where what goes still reaches further than that, a line of the report says that the picture lost more than was marked.** That is a
   picture past the bound, or one that goes back as JPEG 2000, whose codestream states its own size, and the masks of that one.

## Not chosen

**A line alone.** The page is black all the same, and the person has no way to do better.

**Cutting every picture at the region's own edge.** It needs a grid whose lines fall on the region's, which no uniform grid does for two
regions. Two points are less than the space between two lines of text.

## What it costs

`/Interpolate` smooths between the pieces and not between the samples, so an enlarged picture of a few large samples that asks for it looks
less smooth on the page that was redacted, and the report says so. A page of 600 by 850 points that is one sample becomes 300 by 425, which `FlateDecode` writes in a few
hundred bytes.
