# 3033 — A removed annotation the window draws nothing for owes no page

2026-12-18, `pdf-viewer-lane4`, `round-3033` (`main` at c0591c2f5), a normal round (lane 4). ADRs 8469, 8470.

- **Actual text (ADR 8469), fenced by argument.** `fonts/actual-text-covers-private-use-characters`
  (14 pdf.js and `doc/corpora` documents, 5 veraPDF, 2a only): every source a file could offer was
  read against its clause and the 19 witnesses. The `/ToUnicode` is the Private Use value itself;
  `/Alt` is a description §14.9.4 NOTE 2 sets apart (two witnesses state any, on other elements); no
  witness states an `/E`; the composite and TrueType programs carry no glyph names (`post` format 3
  or none), the Type 1 Symbol pieces' names (`parenlefttp`, `radicalex`, `copyrightserif`) map into
  the Private Use Area in the Adobe Glyph List, and U+F0xx locates a glyph without saying what it
  means (§9.6.5.4). Six of the 14 are untagged, so the entry would be written into the producer's
  stream. No code; counts unchanged; the honest route stays 2u.
- **`doc/todo/72` §4 (ADR 8470).** `the_shipped_profiles_list_every_refusal_by_site_and_reason`:
  largest buildable group `annotations/subtype-defined-in-iso-32000-1` under `as-shown` at 2b (4:
  veraPDF `6-3-3-t01-fail-q`, `-r`, `-t`, `-x`, a Sound, Movie, Screen and 3D with no `/AP`). Next:
  `fonts/to-unicode-present` and `…-values-are-usable` at 2u (3 each). `appended_pages::drew_nothing`
  now also holds where `pdf_model::appearance::for_annotation`'s construction is empty (Screen, 3D
  and RichMedia at rest, a Movie with no `/Poster`); a `/Poster true` movie (ADR 3609) and a Sound's
  icon keep the refusal. `-r`, `-t`, `-x` convert at 2b, one page, veraPDF compliant; `-q` refused.
- **Tests** (`tests/archive/drew_nothing_subtypes.rs`): the three shapes convert with no page and
  both rows answered (fails on the old source); a `/Poster true` movie stays refused. Fixture
  outputs veraPDF 2b compliant.
- **R03.** `doc/pdfa-remedies.md`'s `inline-image-interpolation-is-off` row now says what A978 and
  ADR 3373 built (`false` written in the `BI` dictionary under `image-smoothing`), and the loss row
  names it.
- Ledger §12.5.6.16, §12.5.6.17, §12.5.6.18, §12.5.6.25, §14.9.3, §14.9.4: implemented → implemented.
  Teaching: no stamped stage rests on the files changed. Audit files: none.
- Left, in order: the 2u `to-unicode` rows (3 and 3), then `embedded-cmap-states-its-own-write-mode`
  and `cid-system-info-agrees-with-the-cmap` (2 each).

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies: fmt, clippy, bins,
windows, fuzz, nextest (3684 passed), audit-diff (failed 0, expected 0), doc, gates bins,
raster_golden, the archive validator corpus and `archive_corpus`: each 0. conformance 100, on this
paragraph alone while it was pending; rerun on the filled record, 0 (559 passed). The stamps are equal (07ab14c8b6a82c63) at the
run's start and end.
