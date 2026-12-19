# 3086 — A TrueType name's row and character are one lookup, and the file commands have chords

2026-12-19, `pdf-viewer-lane5`, branch `round-3086` on `main` `e1088cbbd`. ADRs 8886, 8887 and 8888; Q2586.

- **N01** (ADR 8886, amending ADRs 2540 and 8797): `encoding::listed_character` answers a single-character
  row's character from one `name_to_char`, and `truetype.rs::named_glyph` uses it in place of `is_listed`
  and a second lookup. Callgrind, five runs an arm interleaved, against `main` `64cca30cf`: ISO 32000-2
  pages 101–110 three times, median 947.5 M → 922.8 M instructions (−2.61 %); `named_glyph` 46.9 M →
  22.6 M over 24 852 calls; `bug1873345.pdf` page 1 +0.02 %. Interpretation digests equal on both files;
  `raster_golden` held 973.
- **Q2586** filed: ISO 19005-2 section 6.2.11.7.3 and a bfrange code ISO 32000-2 leaves undefined; ADR 8799 names it.
- **A2564** (ADR 8713 accepted): `free_text_box` gives a FreeText's text what its border leaves.
  `raster_golden` regenerated: held 973, moved 1, `poppler-395-0-fuzzed.pdf` page 1, the one row the
  question named. New `forms_suite` test `a_free_texts_text_begins_inside_its_border`.
- **A2558 (1)** (ADR 8887, ADR 8662 accepted): `Key::D`; Ctrl+D, Ctrl+Shift+D and Ctrl+Delete attach to the
  document, attach to a page and detach, in every host, with `QUORRA_KEY_D` 36 and acts 31–33 in the C ABI
  and the .NET constants; `quorra` answers on a typed line (`quorra/filing.rs`).
- **A2558 (2)** (ADR 8888, ADR 8663's statement accepted): `confined_against_in_process` gives the device up
  across each wait and warms a second one with one untimed draw. One run of the present instrument first,
  then the new one; in-process → confined: `first_page_ms` 111.9 → 84.9 against 41.1 → 85.1, `turn_ms`
  18.1 → 28.4 against 12.5 → 17.6, `turn_frame_ms` boundary +1.679 against +0.604, `peak_kib` boundary
  +8 212 against +18 544. The untouched in-process arm moved as far, so no timing is read as the change's.
- **CI on `main`**: `raster-gpu`'s `device_objects_per_frame` asked `radv`, which CI's machines lack; it now
  asks llvmpipe as the suite's other tests do; it passes there with ADR 8802's radv counts row for row.
- **Ledger**: no row moves. **Teaching**: nine stages re-read whole and stamped; only the glyph walk's stage 1
  changed (it names `listed_character`, ADR 8886).
- **Left**: H07's image-page cache (ADR 8802), not started; then Q090 from the back.

**Gates.** `final.sh` once on the source at `e1088cbbd` over the 44-crate set: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 100 (13 652 of 13 653: `viewer-ffi`'s `a_c_program_opens_a_document_…` still
expected keys 36 and acts 31; audit-diff failed 1, expected 0, that test), rustdoc 0, conformance 100
(`documents`: two `§` after ISO 19005-2 in Q2586), fuzz 0, corpus 0, raster_golden 0 (held 974, moved 0),
drawn_while_read 0, programs 0, turn_path 101: 36 figures banded, 15 judged at load 27–34 against a
ceiling of 32, 10 outside (EC3 p101, `22060_A1_01_Plans` p1, `images` p1, `bug1743245` p1). Those are
settled as load, not this change, by one-thread callgrind of each page's interpretation, base beside
change: `22060` ±0.03 %, `bug1743245` +0.008 %, `images` −0.04 to −0.3 %, EC3 pp. 101–110 −2.61 %; the
dumped interpretations are identical apart from the probe's own path in eight image errors. Both starting
and ending stamps were equal. After the run, the two fixes (the test's line now says keys 37 and acts 34;
Q2586 and this record say "section") and their stages rerun alone: `a_c_program_drives_the_abi` 10 of 10,
conformance 560 of 560, then `records` alone.
