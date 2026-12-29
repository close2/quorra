# 3471 — What the signature rule costs honest files, and a value set whole

2026-12-28, `pdf-viewer-lane4`, `round-3471` on `1b01f4e95`.

- **The census 3465 owed.** The 1 345 signed files before and after ADR 11112: no verdict changed. The rule stays hard. ADR 11114.
- **3455-C08.** Its last two tests. One guard in `Document::packed_at` was taken out: decoding refuses what it asked for.
- **The signer in the converter's report** is the one the certificate names, as in the viewer (ADR 11111); a `/Name` that differs is told.
- **3445-C02.** A form value the document's font has no codes for is set whole in another face in an archive. The compiled-in sans has Greek and
  Russian, so Helvetica forms need no pack. ADR 11156.
- **3407-N01.** A font's Private DICT is read once: 9,884 to 9,451 thousand instructions to page one of `PDF20_AN001-BPC`. ADR 11157.
- **3426-C02, C03, C04.** Two more curve operators and an unwritten `endchar` are asked for their operands (ADR 11158); the test of the
  one-pass encoding reader now has an encoding to read.
- **Question.** Q2949: two launch bands to go down.
- **Left.** 3407-N02 (its cause did not show), 3446-C05 to C07, 3434-C02, C03 and C05.

**Gates.** On this worktree, not on `main` (which has moved in documents and two bands): `pdf-font`, `pdf-model`, `pdf-syntax`,
`pdf-signature` and `pdf-archive-convert` whole 8726 passed; the seven tests of constructed fonts with the Latin-Greek-Cyrillic pack
passed; `corpus`, `raster_golden` and `drawn_while_read` passed; clippy, rustdoc, `cargo fmt --check` and the Windows lint exit 0;
`conformance` 608 of 609, the one being the teaching stamps, green after fifteen stages were read again. `launch_path` ran and did not
measure: the graphics device's lock was held for ten minutes. Its instruction figures were taken by its own child under callgrind, and two
are under their bands (Q2949). `turn_path` did not run. That the new font and value tests fail on the old code was not run for each.
