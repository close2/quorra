# 9945 — A page's side is rounded to pixels in one place

Status: accepted, 2026-12-24; built in `pdf_render::whole_pixels` (`backend.rs`). Context: ADRs 0064,
0118, 9877; review 3265, finding C01.

## The question

A page of 595 by 842 units at 80 % is 476 pixels wide. ADR 9877 taught `TargetSpec::for_page`, which
sizes every frame, to take the rounding of the scale off before the ceiling. The other places that work
out a page's pixels kept the plain ceiling: `viewer_core`'s `raster_extent` gives the page its place in
the window, its `fitted` finds the zoom that fits a window, and `print-job`'s `sheet_pixels` sizes a sheet
of a GDI job. They answered 477. The GTK and Qt windows take a frame whose size is not its place's for the
frame of an earlier zoom, so they drew the finished page stretched by a pixel, and said that a frame was
coming for as long as the zoom was kept. A printed Letter sheet at 96 dpi had a blank row and column.

ADR 0118 had already said that two copies of the rounding are two chances to disagree. A comment that says
"the same rounding as" does not keep two of them the same.

## Decision

**`pdf_render::whole_pixels(side, scale)` is the rounding, and nothing else rounds a page's side.** It
takes the two `f32` numbers rather than their product, so that the product is one too. It answers a whole
`f64`, unbounded, because its callers differ in what they do with a side that is no raster's: a target
refuses it, a place in a window holds at least one pixel, a sheet is reported as too large.

`TargetSpec::for_page`, `raster_extent`, `fitted`, `sheet_pixels` and the bound on a photographed page's
pixels (`fonts/photographed.rs`) ask it.

## Where a copy was looked for

- The winit, GTK, Qt and confined windows and the C interface take a page's place from
  `viewer_core::Query::PageGeometry`, which is `raster_extent`, and a frame's size from its target.
- The presentation view, the thumbnails, the retained pages of `viewer-device`, `print-windows`,
  `quorra-draw` and `pdf-transform`'s `render` build a `TargetSpec::for_page`. `render`'s `overrun_of` takes
  the raster's size from that target and works out only the strip the page leaves.
- `print-job`'s `xgc.rs` takes the ceiling of a flattened mark's area, for a prediction of the driver's own
  bitmap. It is no page's side and no frame of ours, and it stays.
- The examples `band_first` and `window_against_whole` scale a target already rounded, to measure with.

## Consequences

`fitted`'s first answer now always fits, since the error of its one division is what the rounding takes off.
Its loop stays as the check of that.

The tests sweep every whole percentage from 10 to 800, the zoom steps and the fractional device scales over
A4, Letter, 595 by 842 and turned pages: one in `viewer-core` compares the place with the target, and one in
`viewer-host` shows a finished frame in its place through a real viewer and holds that nothing waits.
