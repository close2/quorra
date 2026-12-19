# 3067 — A colour space nothing defines is written as the grey this reader drew

2026-12-19, `pdf-viewer-lane4`, `round-3067` (`main` at 4151a132f), a normal round (lane 4). ADRs 8733, 8734, 8735; A2517.

- **The XFA kept as an attachment reaches the history of a source already claiming its target.**
  `archive.rs`: a part 4E file claiming its target, failing only the XFA row (a `/PieceInfo` beside
  the `/Info` the attachment's date needs). It fails with the attachment clause taken out of `told`.
- **A2517: the rise is the run's, not the program's (ADR 8734).** The band's commit (`f8603caa5`) and
  `main`, built apart and measured interleaved by the band's own method, read 6.10 and 6.09 MiB; the
  old binary read 5.41 alone an hour before; `main` reads 5.96 by ADR 3957's method in the same runs.
  No bisect was needed and nothing is removed. The band is re-taken from five runs of `main`
  (5.855 to 6.078, load 39 to 41) by the file's rule: `5.0 .. 7.0`, citing A2517.
- **ADR 8512's census (ADR 8735).** 616 files naming a mesh shading type (corpus cache,
  veraPDF, pdf.js, `doc/corpora`), drawn at 1:1 by `render-cpu`: 33 906 meshes in 548 files, the largest
  1.94 × 10^-3 of 2^32, none within 1/16 of it. The bound stands; ADR 8512 carries the amendment line.
- **The converter's next work: a colour space name nothing defines (ADR 8733).** `doc/todo/72` and 81
  hold nothing this lane may take; the veraPDF corpora's largest `not-built-yet` group this lane may
  take was `graphics/named-resources-are-defined` at part 4 (two documents). This reader draws such a
  `cs`/`CS` in `DeviceGray` (`set_colour_space`'s fallback), so the name is defined `/DeviceGray`
  (§8.6.3 admits a family name as the value) at the loss `content-as-drawn`, the row now
  `Conditional::PerDocument`. Refused by name where the dictionary states a `/DefaultGray` (§8.6.5.6).
  A pattern or a shading stays refused. Two tests, each failing with its branch planted out; the
  refused-categories test loses its `cs` case.
- **Witnesses.** veraPDF `6-2-2-t02-fail-d` and `6-2-2-t03-fail-a` convert at part 4 under `as-shown`
  and `as-if-printed` (exit 0). veraPDF 1.30.3: each source fails its one 6.2.2 test, all four
  outputs pass. The census: veraPDF part 4 converts two more on each profile (`as-shown` 347 converted,
  31 refused); every pdf.js and `doc/corpora` line is unchanged.
- Ledger: no row changed (§8.6.3, §8.6.5.6 and §8.6.8 are `implemented`; ISO 19005 rows are not
  ledger clauses). Teaching: the whole walk and Stages 2, 3 and 5 of `how-a-document-becomes-pdfa.md`
  re-read whole; Stages 2 and 3 name the colour space (ADR 8733). All four stamped. Audit files: none.

**Gates.** `final.sh` on the final source (stamps equal at both ends): fmt, clippy, bins,
`windows`, nextest (3733 passed, 45 skipped), audit-diff (0 failed, 0 expected), doc, conformance (563),
`gates_bins`, the archive corpus and fuzz all 0. The band, ADRs 8734 and 8735 and this record changed after it;
conformance was rerun on them: 563 passed.
