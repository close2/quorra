# 3159 — A threshold screen and a halftone origin are kept as files at 4f and 4e

2026-12-21, `pdf-viewer-lane4`, `round-3159` off `round-3156` (962ef97b9). ADR 9471 (9472 to 9478 unused); Q2659.

- **The halftone rows.** ADR 9447 read `keep` at the name row alone; `keep-everything`'s `keep = "attach"` at
  `graphics/halftone-type-is-one-or-five` and `graphics/no-halftone-origin-in-a-graphics-state` stayed unbuilt.
  No held text defines a file format for a halftone or an origin, so ADR 9471 makes ADR 9431's choice again:
  `threshold-screens.txt` holds each graphics state's `HT` and every object it reaches, a stream decoded and in
  hexadecimal, an object two states reach written once; `halftone-origins.txt` holds each `HTO`. `Source`,
  `application/octet-stream`. A threshold array has no size the standard limits, every byte is the producer's,
  and the attachment writer does not compress, so the file is about twice the decoded thresholds; it is bounded
  at 16 MiB decoded (principle 3), past which the halftone is not replaced. `PRESERVED_THRESHOLD_SCREEN` and
  `PRESERVED_HALFTONE_ORIGIN` state the press's loss.
- **Built.** `halftones.rs::file_for`; `transfer.rs`'s writer becomes `entry_and_reach`, given its bounds and a
  `seen` set; `config.rs` reads `keep` at the three rows; `keep-everything` splits both rows by target. Its
  unbuilt count falls by one at 2b, 2u, 2a and by two at 4f, 4e; all nine profiles load at all six targets.
- **Test first.** `a_threshold_screen_goes_and_is_kept_as_a_file_at_four_f_and_four_e` and
  `a_halftone_origin_goes_and_is_kept_as_a_file_at_four_f_and_four_e` (were `Unauthorised`) and
  `a_threshold_screen_or_origin_kept_as_a_file_is_refused_where_the_target_holds_no_file` pass.
- **The witnesses** (`--in-process`, `keep-everything`). veraPDF `6-2-5-t03-fail-a` (`PDF_A-2b`, `PDF_A-4`) and
  `PDF_A-4`'s `6-2-5-t01-fail-b`: refused at the row as unbuilt before; now answered at the row at 4f and 4e and
  refused by Table 45, since none states `/ModDate`; refused by `stop` elsewhere. Each with a `/ModDate` added
  converts at 4f and 4e and veraPDF passes all six; the files hold the type 6 halftone the witness wrote as a
  dictionary, and `HTO [0 1]`.
- **The destination profile: Q2659, this half stopped.** The witnesses draw `DeviceRGB` through Adobe RGB of
  class `scnr` (`6-2-3-t03-fail-a`, two copies) or sRGB of class `xxxx` (`6-2-2-t03-fail-a`). At 72 dpi the
  shipped sRGB in its place moves 4 600 pixels from (0,197,173) to (48,195,173) on the first two, none on the
  third; the same profile as the page's `DefaultRGB` moves none. A colour a reader sees moves: the owner's.
- Code: `pdf-archive-convert`'s `halftones.rs`, `transfer.rs`, `config.rs`, `lib.rs`, `attach.rs` (docs),
  `prepare/annotations_and_attachments.rs`, `tests/archive.rs`. Docs: ADR 9471, Q2659, `doc/pdf-a-mitigations.md`,
  `doc/todo/66`, `doc/profiles/keep-everything.toml`. Ledger: §10.6.5.1, §7.11.3, §7.11.4.1, §14.13.2 stay
  `implemented`. Audit files: none. Teaching: the PDF/A walk's five stages and The whole walk re-read whole;
  Stages 1, 2, 3 and 5 corrected to name the two new files and ADR 9471; stamped.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies on `round-3156` (stacked, not
brought to main), both stamps `c341e5a157515600`: fmt, clippy, bins, windows 0; nextest 0 (3 837 of 3 837, 45
skipped); audit-diff 0 (failed 0, expected 0); doc, conformance (records left out), fuzz, gates bins 0; the
validator's corpus 0 and archive_corpus 0, both the same lines as round 3156's run. Then `records` alone, after
this paragraph: 0.
