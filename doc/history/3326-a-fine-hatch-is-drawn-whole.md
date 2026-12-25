# 3326 — A fine hatch is drawn whole

2026-12-25, `pdf-viewer-lane4`, `round-3326` at `5c8fc805d`. Item P12 of
[review 3303](../reviews/3303-performance-evaluated.md). ADR 10202.

- **An A4 page hatched every two points was drawn over its lower half only**, and at one point over its lowest
  quarter: 65 536 copies of the cell were the most one tiling could have. `fine_tilings.rs` was seen red first, ten kinds of
  tiling at steps of 2, 1 and half a point, upper half against lower.
- **Past that count the sites are joined.** A block of about a thousand sites is one path. No two sites of one path meet, so
  the even-odd rule and a translucent paint read each site alone. Up to the count nothing changed.
- **Both backends draw the joined sites as the separate ones**, to the last bit of a channel, for nine kinds of cell. Where two
  sites share a pixel the shares now add, which §11.6.2 asks for.
- **Cost.** `cargo run --release -p render-raster --example tiling_cost -- 2 1 0.5` prints it. 125 458 sites: 113 ms as copies on
  the processor, 72 joined; 73 ms and 7 for a repeated frame on the device.
- **The two real pages.** `2760154.pdf` goes from 33.59 of ink to 34.80 and its pale wash reaches the whole poster;
  `PDFIUM-1497-2.pdf` is the same raster to the byte. Neither reports the bound. Their rows in `fixed-documents.toml` say so.
- **Tried and left.** Overlapping opaque marks as one path: a rasteriser counts twice the area a path covers twice inside a
  pixel.
- **A hostile step is still bounded**, by path segments and whole rows. `a_tiling_over_its_budget_keeps_whole_rows` pins the
  count in the new unit, because the old one no longer refuses its page.
- **Still open.** A stroked hatch at half a point costs the device five seconds on its first frame, for its clips. Cells with
  other images, groups, shadings or soft masks keep the old bound. ADR 10202 says both.
- **Item P17 was not begun**: item 1 left less than the two hours it asked for.
- **Teaching.** Stage 5 of how a glyph reaches the screen was read and stamped. Six other stages that name files of
  this round were stale before it.
- **Question.** None. Q2825 and ADRs 10203 to 10209 are unused.

**Gates.** The first chain was stopped at `doc`, red on a link in a comment of this round's; the comment was mended and the
chain run again from the start, without what no comment can move. Exit 0 in the first: bins, the Windows lint and the
`engine` tests. Exit 0 in the second: fmt, doc, clippy, nextest over `pdf-model` and `pdf-render` (4 427 of 4 427,
`hostile_budgets` among them), fuzz, `corpus`, `raster_golden` with no page moved, and `drawn_while_read`. Exit 100: conformance, 600 of
602, on `evidence` for review 3303 and on teaching stages other rounds made stale. Exit 101: `fixed_documents`, on five
of 73 documents, none of them this round's (`2022430`, `5589519`, `4605705`, `2883540`, `LINK-1618-0`): the base's own binary draws each to
the byte as this tree does. **Owed**: the graphics card hung at 18:19 UTC under another program, and its marker stood to the
end. The first chain's nextest over all 42 packages passed 14 574 of 14 781; the other 207, in `render-gpu`, `render-raster`,
`viewer-device` and `viewer-gtk`, were refused by the marker. `launch_path` was refused by it too, and `turn_path` was not
started. `joined_sites` passed on the card before the hang and on software Vulkan after it. The tree is green only once those have run. No
clock was taken.
