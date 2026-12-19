# 3077 — An XFA image in TIFF or GIF is drawn, and a visible signature stays declined

2026-12-19, `pdf-viewer-lane7`, branch `round-3077` on `main` `79c5376c0`. ADRs 8813, 8814, 8815; ADRs 8816 to 8820 and
Q2577 are unused.

- **TIFF** (ADR 8813): `pdf_model::xfa::tiff` reads TIFF 6.0's first image in strips, either byte order — bilevel and
  grey at 1, 2, 4, 8 bits, RGB at 8, palette — uncompressed, LZW and Deflate through `pdf_syntax::filter` (§7.4.4's
  same codes; `Predictor` 2 is §7.4.4.4's TIFF predictor), PackBits in tree. CCITT, JPEG, tiles, separate planes,
  `FillOrder` 2, extra samples, other sample formats, and a strip short of its end code are declined by name.
- **GIF** (ADR 8814): `pdf_model::xfa::gif` reads GIF 89a with its own LSB-first LZW. Which frame: the picture the
  stream shows before any wait (section 23's delay or user input flag) — a single image is itself, delay-free tiles are
  all of them, an animation its first frame. A transparent index leaves the page (opacity 0); only a pixel no image
  covers takes the background colour. Pixel aspect ratio scales `actual`'s width.
- **Budgets**: both under `MAX_SAMPLES` (`1 << 28`) checked before allocating; each TIFF strip's decoder held to its
  rows' bytes; a GIF's images summed over the stream held to the same bound. No new dependency (no TIFF or GIF crate
  is in `Cargo.lock`); fuzz targets `xfa_tiff`, `xfa_gif`.
- **Visible signed signature** (ADR 8815): declined by name still. XFA 3.3 page 499 leaves the signed look
  "implementation-defined"; §12.7.5.5's widget appearance is the only artwork named, and drawing it needs a content
  stream path the generated page lacks — and may be the annotation layer's job once the switch is wired. No corpus
  document holds one.
- **Census** (before: round 3069's final census on this base's source): linked generated 30 → 39 (`xfa_bug1716809`,
  `xfa_fish_licence`, `xfa_imm1295e`, `xfa_imm1344e`, `xfa_imm5257e`, `xfa_issue13611`, `xfa_issue13631`,
  `xfa_issue13855`, `xfa_issue14071`), corpus 5 → 6 (`MOZILLA-1671648-0`); the TIFF and GIF rows are gone.
  `xfa_bug1718670_1`'s LZW TIFFs decode, the page held by tiled-flow alignment. Each of the ten new page ones was
  rendered and looked at whole: Canada's flag and wordmark, CFIA's, AEAT's, Ontario's and Lucas County's logos.
  The first look found the GIFs' transparent pixels black (the canvas began as the background colour); fixed, and
  `a_transparent_pixel_does_not_take_the_background_colour` holds it. Top row now: tiled-flow alignment, 3.
- **Tests**: `xfa::tiff::tests` (14), `xfa::gif::tests` (11), `a_tiff_and_a_gif_are_drawn_through_the_layout`;
  `an_external_or_undecoded_image_is_refused_by_name` now refuses `image/jp2` and a cut GIF by the decoder's words.
- Left: tiled-flow alignment (not reached; pages 283–284 state it only in figures); CCITT TIFFs through `pdf-ccitt`;
  `paginate.rs` moving an open list's selected rows. Ledger: no row moved (none cites these files). Owner audit files:
  none edited.

**Gates.** `final.sh` (`-p` pdf-model and its reverse dependencies, 32; fuzz; pdf-model's walks; the census), one run
(both stamps equal): fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9549 of 9549; audit-diff: 0 failed, 0
expected), doc 0, conf 100 (561 of 563: this paragraph's placeholder, and `fuzz/seeds.sh` lacking `xfa_tiff` and
`xfa_gif` arms, added after the run with two seeds each), fuzz 0, corpus 0, raster_golden 0 (974 held, 0 moved),
drawn_while_read 0, census 0 (39 linked, 6 corpus), audit_diff 0. Conformance alone on the final source is the report's.
