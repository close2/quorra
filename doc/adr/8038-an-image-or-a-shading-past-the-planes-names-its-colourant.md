# 8038 — An image or a shading past the planes names its colourant

Session 2979. Status: **accepted**. Context: ADR 1311 (a plane per spot colourant, and the colourant
past the bound named per painting operator), ADR 1317 (named on the page's report), `doc/todo/23`'s
last section. Ledger: §11.7.3.

## What was wrong

Under §10.8.3's simulation a page has `colourants::MAX_SPOT_PLANES` spot planes, three colourants a
plane, and a mark in a colourant past them reverts to its alternate — §11.7.3's second bullet, "The
spot colour shall be converted to its alternate colour space" — and is named on the page's report
as `Unsupported::SpotColourantsWithoutAPlane`. The name was asked per painting operator of a path,
of a show-text operator and of an image mask drawn through a shading pattern, each of the graphics
state's space. Four marks reverted **in silence**: an image, whose colours are in its own Table 87
`/ColorSpace`; `sh`, whose colours are in the shading's Table 77 `/ColorSpace`; a path or glyphs
filled with a shading pattern, whose part's space is `Pattern` and names nothing; and a plain stencil
mask, whose colour is the fill colour's and whose draw never asked.

## The decision

The interpreter asks for each of them where it paints. `Interpreter::note_colourants_without_a_plane`
takes the part's pattern beside its space, and asks a shading pattern's shading for its own space;
`note_stated_colourants_without_a_plane` parses an image's or a shading's `/ColorSpace` again — it is
parsed past the interpreter, in `crate::image` and `crate::shading`, which is why it is read twice —
and only where the page named a colourant past the planes (`DeviceSpots::has_colourants_without_a_plane`),
so a page within the bound, separated or not, parses nothing more. An image asks once its raster is
drawn and `sh` once it is past the hidden-layer test, so a colourant no mark paints is still not named
(trap 11). A tiling pattern's cell needs nothing: its operators ask for themselves.

## What it costs

One colour-space parse per image `Do`, `sh` and shading-pattern mark, on a page naming more than
forty-eight spot colourants under a reader's simulation — no corpus page does (`examples/spot_depth`).
The witness is hand-built: `tests/spot_planes.rs`'s four marks in LogoGreen past the planes, and a
shading in a colourant with a plane that names nothing.
