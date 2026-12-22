# 9619 — A generated page's pictures are decoded once, under one budget

Session 3190. Status: **accepted**, built in `crates/pdf-model/src/xfa/generated/drawing/picture.rs` and
`crates/pdf-model/src/xfa/tiff.rs`. Context: review 3173's S07, S08 and S16; ADRs 7718, 8813 and 8814.

- **One raster a picture.** Each placed image was decoded for itself, and a small GIF with a large screen kept 1 GiB
  for each place. A page now decodes a picture once, by its data and how they are encoded, and every place shares it.
- **One budget a page.** A page's distinct pictures together take at most 2^28 samples, the bound one image already
  had. One past what the others left is refused by its header, before it is decoded, and the refusal says both counts.
  A page whose pictures are honest and larger than that together loses the last ones by name: the cost of the bound.
- **A PNG's grid** is judged by its header like every other kind's. Its budget was in decoded bytes, and a grey pixel
  is one byte decoded and four kept.
- **A TIFF's `Orientation`** (TIFF 6.0 section 8) was ignored without a word. The eight values turn or mirror the
  picture, and from 5 on its width and height and their resolutions change places. Any other value is refused by name.

Left: an orientation in a JPEG's or a PNG's Exif data. XFA 3.3 names neither and nothing here reads Exif.
