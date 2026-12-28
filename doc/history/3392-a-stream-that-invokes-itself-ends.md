# 3392 — A stream that invokes itself ends, and the archive keeps a page's own colours

2026-12-27, `pdf-viewer-lane5`, `round-3392` at `05c8b43e7`. A build round of the converter's lane.

- **3364-N01, held.** Each asker was measured first on eighteen small files, on a machine under load. The window's reading of eight of them did
  not end in 20 s; `render` ran out of 25 s on three and refused five after 6 to 14 s; `redact` ran out on two; a conversion that needs a
  picture of the page ran out of 40 s on both files made for it. The archive check and `images` were quick on all. A stream that invokes itself
  as it was begun is cut where it closes ([ADR 10506](../adr/10506-a-stream-that-invokes-itself-as-it-was-begun-is-cut-where-it-closes.md)), and a reader nobody watches states its allowance
  ([ADR 10507](../adr/10507-a-reading-nobody-watches-states-its-allowance.md)). After: every self-invoking file 0.05 to 0.4 s in the window, `render` and `redact`, and the picture 1.9 s.
  Printing, thumbnails and the text reader take the window's reading and were not timed apart.
- **What still does not end by itself.** Forty *different* forms each drawing the next twice, in the window: no count refuses a page there (ADR
  1809), so the person stops it. `render` and `redact` refuse it after about 20 s.
- **3168-R08, held.** Four small files whose archived page differed from the source by up to 45 of 255 differ by nothing
  ([ADR 10508](../adr/10508-the-samples-of-a-jpeg-2000-image-are-taken-from-their-own-field.md)).
- **3168-R16, held.** A form orange in the archive and blue in the source is blue in both, and a form two pages colour differently is written once
  for each ([ADR 10509](../adr/10509-a-form-without-resources-keeps-the-default-colour-spaces-of-its-page.md)). This round's first form refused the second case; the copies of ADR 2523 answer it.
- **3171-G07 and G08, held** ([ADR 10510](../adr/10510-a-page-s-destination-profile-is-as-valid-as-the-catalog-s.md)).
- **Two tests asked the list's bound through a cycle** and reach no budget now; both ask it through distinct streams. The older of the two
  cycles killed the renderer's worker by its memory limit after 50 s before, and a chain of ten distinct pairs still does.
- **Documents whose outcome moves.** One of the 974 tracked: `issue19800.pdf`, two forms drawing each other at half the size, shows three sizes of
  its line and not a smudge of smaller ones above them (ADR 10506; its line of `raster_golden.tsv` is written again). The converter's
  walks over its held corpora are green, and name no document that moved.
- **Not begun.** 3171-G05 went to round 3396, 3365-C02 and C04 to round 3395.
- **Question.** None. Q2887 is unused, and so are ADRs 10511 to 10513.

**Gates.** `final.sh` over the four crates and their 28 reverse dependencies: `fmt`, `bins`, `engine` and `doc` 0; `nextest` 11669 passed, 93 skipped. `clippy` is 0
with `unfulfilled-lint-expectations` allowed, because the base expects a lint in `crates/pdf-model/src/pdfua/filing.rs` that no longer fires.
The Windows lint is red: at that line first, and with it allowed, at three unused items in `viewer-core`'s test `report_beside_the_document`,
a file this round did not touch. Conformance: 608 of 610; the two are the teaching stamps other rounds' files had made stale and five older records without a gate figure, neither this round's; stage 3 of *how a glyph reaches the
screen*, stale by this round's file alone, was read again, needed no word changed and is stamped. The ADR text, this record and one line of `raster_golden.tsv` changed after that run;
the raster walk and conformance were run again on them. Walks, green: `corpus`, `raster_golden`, `jpeg2000`, `oracle`, `text_extraction`, `fixed_documents`, `actions`, `drawn_while_read`,
`writer_corpus`, `selection_census`, `quorra-transform`'s `gate`, and `pdf-archive`'s and the converter's nine. The counted `launch_path` and `turn_path` are red, and
so are they on the base, measured the same day with this round's crates taken out: *first frame* of `PDF20_AN001-BPC.pdf` 10268.2 thousand instructions with and without them
(band to 9962) and of `Well-Tagged-PDF-WTPDF-1.0.pdf` 32234.3 with, 32235.3 without (to 32049); `named_space` 34459.6 both (to 34457); `find_page` 15.73 and 15.76
(from 15.93). What this round costs is `bitmap_glyph`, 45292.8 against 45265.5, inside its band. The walks the list also names and that were **not** run: `confined_path`,
`render_raster`, `raster_adapters`, `raster_examples`, `save_round`, `accessibility`, `drawn_ahead_in_strips`, the split, merge, pages, optimize and foreign corpora,
the two PDF/UA claims, `awkward`, the script walks, the two of `pdf-vfs`, `font_faces`, the two signature walks, `on_disk`, `dates` and `xmp`.
