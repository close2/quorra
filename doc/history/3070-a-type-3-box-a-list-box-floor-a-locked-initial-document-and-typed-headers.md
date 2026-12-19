# 3070 — A Type 3 box, a list box's floor, a locked initial document, and typed headers

2026-12-19, `pdf-viewer-lane5`, `round-3070` (`main` at 88afcb2e6), an audit round (lane 5, Q091 from the back, its half
outside `pdf-font`). ADRs 8757–8760.

- **2331-N04 fixed (ADR 8758).** A Type 3 glyph's text-layer box was the em, nothing below the baseline, while Table 110
  requires `/FontBBox`. `Type3Font::extent` reads the box through `/FontMatrix` and falls back to the em only for an
  absent or degenerate box. Tests `a_type3_glyphs_box_reaches_as_far_as_its_font_bbox` and its four-zeros companion.
- **2332-M06 fixed (ADR 8757).** An auto-sized list box fitted every option from `/TI` on, which set sixty options at
  1.64 points. A list box is now never sized below `LIST_BOX_FLOOR`, six points, by its row count; the rows that do not
  fit fall outside the clip. The floor is a choice and is said to be one. Test `an_auto_sized_list_box_of_many_options_stays_readable`.
- **2334-P07 fixed (ADR 8759).** A collection whose `/D` child asks for a password showed the container and said the
  child "cannot be presented". It is now held as `Held::Initial` and asked about under the container's name, as a
  remote file is (§7.6.4.1). The host's ordinary retry presents the child: the same name, the container's bytes and
  the password. Other bytes under that name end the hold. Test `an_initial_document_that_asks_for_a_password_is_asked_about`.
  Left by name in the ADR: the GTK host prompts only for a window's first document; GoToE into an encrypted embedded
  child still declines; a public-key child is not held.
- **2342-H07 fixed (ADR 8760).** `tests/abi_types_agree.rs` in `viewer-ffi` and `pdf-vfs-ffi` compares each prototype's
  types with the Rust signature through one fixed table (470 and 47 functions). It also has the C compiler print every
  `#[repr(C)]` structure's size, alignment and offsets (12) against `size_of`/`offset_of!`. A `size_t` written as
  `uint32_t`, and a `float` field written as `double`, each failed and were reverted.
- **2327-H12 fixed.** The duplicated paragraph in `render-cpu/src/lib.rs` is gone; the one with the figure stays.
- **2327-H10 answered by measurement.** dhat on `bug1743245.pdf` p1 at 150 dpi: 10 052 blocks, 25.91 MB, with the patch
  10 053, the same. callgrind 2.516 G against 2.553 G Ir (scheduling noise) and an identical PNG. No folding-stroker
  frame appears: tiny-skia's stroker draws that page (`round_joiner` 1.4 %). The finding's rule says no fix.
- **2731-W05b (Q098)** was done by round 2738 (ADR 6109). Nothing was built.
- **2327-H11 and 2327-H07 not started.** They are the measurement pair: six parallel sites without a serial floor, and
  per-frame device objects without a figure. Both go to the next round. 2331-N01–N03 and N05 wait for lane 6.
- Each fix's test failed before its change. Ledger: §9.6.4, §12.7.4.3, §12.7.5.4, §7.6.4.1 and §12.3.5.1 stay
  `implemented`, with tests and notes added; no row moved. Audit files: none edited.

**Gates.** `final.sh` over `pdf-model`, `render-cpu`, `viewer-core`, `viewer-ffi`, `pdf-vfs-ffi` and their 35-crate reverse closure, stamp `88afcb2e6 8b19a860732fcf6e`: fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0, Windows lint 0, nextest `--lib --bins --tests` 0 (10 101 passed, 85 skipped; `audit_diff` 0, the manifest empty and unchanged), rustdoc `-D warnings --document-private-items` of the five crates 0, fuzz `cargo check --bins` 0, `corpus` 0, `raster_golden` 0 (held 974, moved 0), `drawn_while_read` 0. `conformance` exited 100 on this record's placeholder alone; the paragraph was then written and `conformance` rerun alone on the record, 563 of 563. Teaching stages re-read and stamped: thirteen across the page, glyph, form and text walks; two corrected (the text walk's Type 3 box, the form walk's list-box auto size).
