# 3162 — Audit lows: comment history, field names, the winding bound, a lone page

2026-12-21, `pdf-viewer-lane6`, branch `round-3162` on `main` `81b06b9bf`. ADRs 9495 to 9499 (9500 to
9502 unused); no question. Lane 6. Queue groups Q070 and Q071, each entry checked against the code first.

- **2331-N06 fixed.** Eleven font and text comments say the current reason, each citing its ADR where
  it had one (substitute, truetype, glyph_names, name_keyed, restate, metrics, loading, loading/codes,
  vertical, loading/drawing, `show.rs`). `retired_sentences.rs`'s held count falls from 156 to 149.
- **2335-J09 fixed (ADR 9496).** `pdf_syntax::serialize::{FormField, SignedField}::name` and the cut
  sets are `String`, `/T` decoded through `Document::text_string` (§12.7.4.2, §7.9.2.2), so one field
  written in two encodings is one name in merge. Test `one_field_name_in_two_encodings_is_one_name`
  failed first. A public type changed: the fuzz targets are rechecked.
- **2338-V05 fixed (ADR 9495).** `EXACT_TRIANGLES = 2048`, asked by `Encoder::triangles_admissible` at
  both admission sites. Test `winding_partial_sums.rs` paints 256 channels with the bound lifted and
  none with it.
- **2338-V08 fixed (ADR 9302's construction).** The tests that need an adapter expect one; `m6.rs`
  splits into a determinism test on one adapter and an `#[ignore]`d cross-adapter test that names the
  RADV adapter it needs. A skip leaves no test that fails first.
- **2339-U05 fixed (ADR 9497).** `MULTIMEDIA_FULLY_SUPPORTED = 1.1`; `/P` is judged as a range
  (§13.2.5, Table 279). Ledger row 13.2.3.1 and its test list follow. Test
  `a_version_criterion_is_judged_against_the_constructs_supported` failed first.
- **2340-O04 fixed (ADR 9498).** A lone page in a two-column row keeps its column (`Row::leading`);
  the empty place is the page's own width, a choice. Test failed by 80 px before.
- **2340-O05 fixed (ADR 9499).** A null or zero `/XYZ` zoom under a fitting mode keeps the factor
  (`Open::retained_magnification`); the magnification went 0.98 to 0.49 before.
- **2340-O06 fixed by construction (ADR 9499).** `user_corner` and `free_axis` keep the axes apart; the
  path is unreachable through `apply_view`'s one caller, so its test passes before and after and pins.
- **Open, not started.** 2338-V06 and V07 (measure-first tolerances), 2339-U06 (Processor preference
  fields and the host plumbing) and 2339-U08 (MMCO 5 and a latency measurement).
- **Census and teaching.** The repair census marks `version_criterion`'s default as not a repair.
  Seventeen stages re-read whole and stamped (form-field, glyph and text-selection walks, page walk
  Stages 3 and 7); no claim rested on what changed, so none was corrected.

**Gates.** `final.sh` over the 40 packages changed or depending on them, on `main` `81b06b9bf`, the
stamp equal at start and end: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 100 (13581 run, 13580
passed, 104 skipped, one failure), rustdoc 0, conformance 0 without `records` (566 of 566), fuzz 0.
The one failure is `quorra-transform`'s `every_verb_writes_what_the_in_process_route_writes`: its two
runs of the archive verb write XMP `stEvt:when` seconds apart, and no file of `quorra-transform` or the
archive crates is in this diff; it also fails alone. Audit difference `failed 1, expected 0`, that test.
Then `records` alone, run after this paragraph: exit 0.
