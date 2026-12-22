# Review 3198 — the software and device rasterisers, the paint they share and the colour behind it

2026-12-22. A read-only audit of `render-cpu`, of `pdf-render`, of `render-raster` outside `scene/`,
and of the files of `pdf-colour` that review 3170 left. It audits `d836292e2`, and was worked in the
worktree `pdf-viewer-audit3198`. Nothing was built or run but small Python calculations, named where
a finding rests on one. Each finding is evidence from reading the code beside the clause, and each
names the failing test a fix round writes first.

Findings:
[`3198-the-rasterisers-paint-and-colour-since-december-audit/findings.json`](3198-the-rasterisers-paint-and-colour-since-december-audit/findings.json),
`3198-R01` to `R15`: **15 findings: 1 high, 8 medium, 6 low.**

## The question

Clauses 8.4 to 8.7, 10.3 to 10.7 and 11 were held against the code with four questions. Does a mark
come out where, as wide, as dark and in the colour the clause says? Is one rule read once by both
rasterisers, or twice and differently? What is drawn for a value out of range, a singular matrix or
an empty path, and is it said? And is a shortcut that was right for the page it was measured on
wrong for another?

## The findings

| id | severity | shape | one line |
|---|---|---|---|
| R01 | high | a bound that leaves one term out | A tapered Coons or tensor patch is drawn as two flat triangles, and its colour is wrong by up to 38 % of the range. |
| R02 | medium | a coverage computed and not applied | Dots thinner than a pixel, under a translucent or blended paint, come out up to 1/w² times too dark. |
| R03 | medium | a promise checked against half its cases | A translucent dot lying on its own stroke is composited over the line a second time. |
| R04 | medium | one object drawn as two | A translucent fill holding a zero-height rectangle over its own area shows the crossing twice as dark. |
| R05 | medium | a shortcut exact on one side only | A window that cuts a mark's right side can draw the pixels it keeps differently from the page. |
| R06 | medium | one rule read twice and differently | A hairline fill disappears in software when its paint is a mesh, a cone or a shading with a background. |
| R07 | medium | a comment claiming a bound the code does not keep | Curves drawn without anti-aliasing are flattened up to 0.75 of a pixel off, where 0.125 is claimed. |
| R08 | medium | a bound widened by a common input | A rectangle closed twice over (`l h`) gets a stroke bound five widths too large, so a tile keeps the clip that eats its border. |
| R09 | medium | work with no bound | A page that alternates two transfer functions is redrawn whole once for every change. |
| R10 | low | a sum taken far from its origin | Far down a magnified page, a piece of a folding stroke can be wound the wrong way and leave a hole. |
| R11 | low | a difference that cancels | The smaller stretch of a long thin matrix is wrong by up to three quarters. |
| R12 | low | a rounding read as a pixel | A Letter page rendered at 96 dpi is 817 pixels wide and not 816. |
| R13 | low | a claim about the file made of a computed value | A dashed rectangle can turn its closing corner differently according to where it stands. |
| R14 | low | one bound derived twice | A soft mask's reach forgets the pixel a zero-height clip admits. |
| R15 | low | documentation on the wrong item | Four doc comments sit on the wrong function, and two comments state what the code does not do. |

## What the findings have in common

- **One object, two composites (R02, R03, R04).** §11.6.2 forbids compositing portions of an object
  with one another. ADR 3006 settled that for a stroke's dots and the rest of it. The union it draws
  loses a coverage (R02), one shorter route around it checks half its cases (R03), and the fill,
  which has the same two parts, was never asked (R04).
- **A repair that stopped at its witness (R05, R08, R10).** Each stands beside a repair of the same
  fault: the left edge and not the right, a `LineTo` of no length and not a `Close`, one sum about
  the origin and not the next.
- **A stated bound that is not the bound (R01, R07, R11).** The comment gives a formula or a
  tolerance, and working it through gives another number.
- **The oracle is the wrong one (R02, R06).** In both, the device draws what the clause asks and the
  software rasteriser does not. A comparison between them reads as a fault of the device. R01 is
  shared by all of them, so no comparison shows it.

## What holds

- `render-cpu`: the area converter's walk and the exact set, but for R05; the closed forms for
  rectangles and thin segments; clip masks, their eviction and their intersection; soft-mask values,
  luminosity and backdrop; isolated, non-isolated and knockout groups; the press's planes; the image
  routes and their centres; strips, whose rows are the page's.
- `pdf-render`: caps, joins and dashes at a corner; the collapsed-subpath marks; the axial and
  radial geometry with /Extend; blending functions; separations and the press conversion; transfer
  arithmetic; grid fitting; lattices and repeated cells.
- `render-raster`: the finish passes run in the clause's order; tiles meet on whole pixels; a scene
  is kept at another view only where every question it answered there is answered the same; the
  resource cache pins what it keys on, and an entry the current scene uses is never evicted; the
  medium and the crop are drawn per page.
- `pdf-colour`: the conversions of `DeviceCMYK` through §10.4.2.5 and ICC, and the
  function-based shading's lattice, whose cells do not move with the window.

## Seen, and not filed

- `Ramp::colour_at` (`pdf-render/src/shading.rs:1187`) answers the lower colour exactly on a break,
  where §7.10.4's intervals are closed on the left. It moves one column at most, and only where a
  pixel's centre lands on the break.
- `MeshRaster::place` drops a whole mesh for one vertex that is not a number. No reader of a stream
  was found to make one.
- `strips.rs` counts a mark its clip empties at full width in every row. It is an estimate of cost,
  and no pixel follows from it.
- `VideoPass::read_kept` (`render-raster/src/video.rs:217`) leaves its buffer half mapped when its
  wait runs out, which `convert` takes care not to do. Only the comparison tests call it.

## What was read, and what was not

Read by the auditor, up to each file's tests:

- `render-cpu/src`: every file.
- `pdf-render/src`: every file but the two below.
- `render-raster/src`: `lib.rs`, `scene.rs`, `stroke.rs`, `finish.rs`, `tiles.rs`, `uncaptured.rs`,
  `cache.rs`, `present.rs`, `video.rs`.
- `pdf-colour/src`: `colour/conversion.rs`, `colour/device_cmyk.rs`, and `shading.rs` from line 1100.

No subagent was used.

**Not read**, and no claim is made of it:

- `pdf-render`: `provenance.rs` and `program.rs` past their first parts.
- `render-raster/src/scene/`, but for the parts of `fills.rs` and `images.rs` that R06 rests on;
  3170 read it. `video.wgsl`.
- The library under `raster/crates/`, but for the parts of `encode/fill.rs` that R04 and R06 name.
- `pdf-colour`: `function.rs`, `icc.rs`, `colour.rs`, `mesh.rs` and the first part of `shading.rs`,
  which 3170 read.
- `render-gpu`, the comparison backend. All the tests, but for those the findings name.

## Overlap with earlier reviews

3170, 2476 and 2373 cover parts of `render-cpu`; 2477 and 2478 of `pdf-render`; 2475 of
`render-raster`; 3174 of both. Their open findings, 2333-K01 to K05, 2338-V01, V02, V06 and V07, and
2373-P03 to P05, were met again and are not filed again. R08 stands beside 2477-D01 and R12 beside
the choice 2372 recorded; each says how it differs. 3170 found that the converter without
anti-aliasing keeps §10.7.4's half-open squares. It does; R07 is about the chords it is given.

## Fix groups, in order

No two groups share a file, so they can run beside each other.

1. **G1, the patch mesh** (R01): `pdf-render/src/shading.rs`. A successor to ADR 1217 goes with it,
   and the perf gate's mesh pages are read before and after.
2. **G2, one object is one composite** (R02, R03, R04, R06): `render-cpu/src/{stroke,fill}.rs`,
   `pdf-render/src/thin_segment.rs`, `raster/crates/raster-gpu/src/encode/fill.rs`. R06 comes first:
   it decides the shape of `draw_fill` that R04 then changes. If the raster routes need a hand in
   `render-cpu/src/shading.rs`, that file is this group's.
3. **G5, the choice of a transfer function** (R09): `pdf-render/src/{transfer_channel,display_list}.rs`.
4. **G3, the software converters** (R05, R07, R10, R14, R15): `render-cpu/src/{area,mask_cache,
   soft_mask,scan,groups,lib,convert}.rs`, `scan/aliased.rs`, `stroke/folding.rs`,
   `pdf-render/src/strips.rs`.
5. **G4, shared geometry** (R08, R11, R12, R13): `pdf-render/src/{outline,geom,backend,closing,
   decimal,dash_end}.rs`, `pdf-model/src/content/run/graphics.rs`.
