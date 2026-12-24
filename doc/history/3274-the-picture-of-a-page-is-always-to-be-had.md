# 3274 — The picture of a page is always to be had

2026-12-24, `pdf-viewer-lane5`, `round-3274` off `a25077cb6`, brought to `9c1a67465`. ADRs 9977 to 9984. Findings 3276-C07 and 3277-C07.

- **No count of pages, and no size of page, stops a picture** (ADRs 9977 to 9979). Each page is drawn once, compressed at once, and a large
  one kept in parts that overlap by 64 pixels. Past 2^34 pixels or 512 MiB the largest pages are drawn at fewer dots to the inch, and the
  report says so. 256 fonts are photographed around, not 16.
- **A page drawn in part is kept**, what is missing named under `picture-incomplete` (ADR 9980). A page written inside the page tree, a fault
  inside the appearance of an annotation that stays, and a page with a million names each get their picture.
- **The text lies under the picture**, the producer's characters alone, each at its place (ADR 9981). 2u takes the picture where every code
  has a character, and else names 2b.
- **Limits of part 2 no longer bind part 4** (3276-C07, ADR 9982): the nesting of graphics states, and the sides of a page drawn for an image.
- **One count of decisions for a document** (3277-C07, ADR 9983): eight fonts took 187, and take 96 at most.
- **`state-every-loss` ends 33 more rows in the picture** (ADR 9984), which leaves none of the 32 that round 3281 listed; the rows it said
  nothing at are round 3281's (ADR 10017). The two trees meet at the profile's head, the row
  `fonts/descendant-fonts-holds-one-cidfont`, which both end alike, and row 6 of the table in `doc/profiles/README.md`.
- **Found by measuring.** 300 pages of text ran a confined worker out of addresses: the encoder's reservation stayed with each picture. 60
  pages of dense drawing were refused, because one check reads twenty million tokens and the faults after them were in no list; such a
  source is now converted in rounds. **Found by reviewing.** Every glyph under an `/ActualText` reads back as the whole replacement, so the
  layer first wrote it once a glyph; and a character this reader assumed was written as the file's. **Found by sweeping.** A font's
  outlines were refused where another row's step before its picture cost something, and 16 pages lost their text.
- **The sweep.** Every held document at the six targets but 4e, base against end: under `at-least-a-scan` and `state-every-loss` 267
  conversions are new, over 103 documents, none is lost, and three documents keep fewer pages as pictures. The other six profiles were swept
  before the last mends and moved in nothing. 41 conversions at 2u and 2a are refused, and the base refuses them alike: they are
  round 3283's. veraPDF passes the 281 outputs read at 2b, 2u and 4, six at 4e and one at 4f; one more at 4f fails there for files its
  source embeds with no `/Subtype`, which no picture touches.
- **Left.** A photograph in the picture could be stored as JPEG at a tenth of the size; ADR 9979 weighs it and does not take it.

**Gates.** On the final source: fmt, clippy, the workers' build, the Windows lint, nextest (10 836 passed over 32 crates), the engine
feature and fuzz exit 0. rustdoc is red in `variable_text.rs`, a link the base has and round 3283 mends; the converter's own exits 0.
Conformance: 597 passed and one red, teaching stages stale after files changed, which this round did not re-read whole. Seven walks exit 0:
`archive_corpus` over both corpora, the validator's, both `pdf_ua_claim`, the model corpus, `drawn_while_read` and `raster_golden`. `archive_corpus` was
red first, at the widths of the font under a picture, and now leaves that font out by its name. The counted rows of `launch_path` hold, exit 0.
