# 10202 — A lattice too fine for a copy a site is laid as blocks of joined sites

Status: accepted. 2026-12-25. Clauses: ISO 32000-2 §8.7.3.1, §11.6.2, §11.6.7. Amends ADR 0828 (its
close) and ADR 0810 (what happens past `MAX_TILE_COPIES`).
Code: `crates/pdf-render/src/joined_sites.rs`, `crates/pdf-model/src/content/pattern/joined.rs`,
`crates/pdf-model/src/content/pattern/repeat.rs`, `crates/pdf-model/src/content/list_budget.rs`.
Tests: `crates/pdf-model/tests/fine_tilings.rs`, `crates/render-raster/tests/joined_sites.rs`,
`crates/pdf-model/tests/hostile_budgets.rs`. Instrument: `render-raster`'s `examples/tiling_cost`.

## Context

A site of a tiling was one copy of the cell's commands, at most 65 536 a tiling. An A4 page hatched every
two points wants 125 458 sites, so its upper half was white. ADR 0828 kept the bound on two witnesses that lost
next to nothing, and named what would reopen it: a page the budget cuts visibly. A plain hatch is one.

Mean ink of the upper and the lower half of the page, of 255, `examples/open_one` at scale 1:

| A4 page filled with | before | after |
|---|---|---|
| rectangles every 2 pt | 4.34 / 121.70 | 121.70 / 121.70 |
| rectangles every 1 pt | 0.00 / 31.30 | 122.00 / 122.00 |
| stroked lines every 2 pt | 2.28 / 64.00 | 64.00 / 64.00 |
| stroked lines every 1 pt | 0.00 / 16.42 | 64.00 / 64.00 |
| two marks a cell every 2 pt | 0.00 / 44.12 | 86.00 / 86.00 |
| rectangles every 2 pt, under a clip | 2.18 / 61.10 | 61.10 / 61.10 |

## Decision

**Past `MAX_TILE_COPIES` a tiling's sites are laid in blocks, each block one path a command.** Up to it the copies
stand, so no page inside the bound changes.

- **Sites of one path must not meet**, because a path has one winding number at a point. The lattice is cut
  into classes, every p-th column and q-th row, with p and q the least that keep a class apart. So the even-odd
  rule and a translucent paint give what the separate sites give. The clause leaves the order of the classes open: "The
  order in which individual tiles (instances of the cell) are painted is unspecified and unpredictable".
- **A block is about a thousand rectangles.** Smaller blocks save the processor nothing, and larger ones are
  paths it walks whole in every strip.
- **A block the fill's edge crosses holds only the sites the fill reaches**, as the copies do.
- **A box that cuts a fill made of straight lines is cut into the fill.** Kept as a clip, boxes finer than a pixel
  let in twice the ink, because a backend meets a mark and a clip by their two coverages in the pixel.
- **An image that fills exactly one step is laid as one larger image a block**, which is what `2760154.pdf` needs.
- **The bound is the segments laid**, `MAX_JOINED_SEGMENTS` a tiling, and `MAX_LIST_BYTES` a page. What is over is
  refused by whole rows and said.

## What the joined form draws

On both backends nine kinds of cell, at 144 sites and two scales, are the separate copies to the last bit of a
channel wherever no pixel holds two sites. Where one does, separate copies composite their shares and the joined
path adds them. §11.6.7 makes the tiling one object's paint, and §11.6.2 has "[p]ortions of an object shall not
be composited with one another", so the sum is the right one: half-filled cells read 127 of 255 joined and
106 as copies.

## ADR 0828's three reasons, asked again

This is not the paint that ADR refused: the display list has no new command.

1. *Geometry replicated in the backend buys almost nothing, because rasterising is nine tenths.* True of copies. A
   thousand sites in one path are one mark: 125 458 sites take the processor 113 ms as copies and 72 in blocks, and
   the device 73 ms a repeated frame against 7. Half a million take 0.28 s, two million 0.60.
2. *A cell rasterised once and placed again composites its edges and has a resolution.* It still would. Nothing is
   rasterised here, and the shares add.
3. *Two backends would have to refuse the paint.* They are handed fills and strokes.

## Other remedies

- **A higher bound on copies.** Two million copies are 450 MB of list before a pixel is drawn.
- **Joining rows only.** At a class of three columns by one row it saves the same, but a row of an A4 page is up to
  1 200 sites wide and one high, so every hatch would be hundreds of paths as wide as the page.
- **One path for a whole tiling.** 128 by 128 sites a block already cost ten seconds where 32 by 32 cost 0.6.
- **Overlapping opaque marks as one nonzero path.** The union is right in geometry, but a rasteriser sums twice the
  area a path covers twice in one pixel: it read 0.745 where 0.5 is covered.
- **A flat tint for a cell under a pixel.** It would be right at one magnification and wrong at the next.

## The two witnesses

`2760154.pdf`: 67 676 commands and 65 430 clips become 22 150 and 15, 178 MB become 132, the time stays (1.0 s and
0.9), the report goes, and the ink goes from 33.59 to 34.80. The wash is on the whole poster. ADR 0828 read 34.67 with every
copy drawn; the rest is the shares along the images' edges, which add.
`PDFIUM-1497-2.pdf`: the raster is the same to the byte, the report goes, and the time stays (3.1 to 4.5 s).

## What stays open

- **A stroke keeps its clip.** What a stroke covers is the backend's to compute, so its box is not cut into it. Lines
  every half point cost 316 MB, 1.8 s on the processor and five to six on the device's first frame; every point,
  0.8 s and 0.9.
- **Not joined**: any other image, a group, a shading, a soft mask, a cell of more than 320 commands, and a cell that
  reaches past sixteen steps. Those keep the copies and the report.
- **Finer than a pixel, two blocks still composite in the pixels their common edge crosses**, as copies did in every
  pixel. Half-point rectangles read 120.2 on the page for 122. An even-odd ring at half a point is 26 of 195 levels light
  along those edges on the processor and 21 heavy on the device, because both fold the area of the whole pixel.
- **The bound on copies stays where the joined form begins** rather than going to zero, though blocks are cheaper at
  every count: pages inside it would move by the sum above, and each would have to be read.
