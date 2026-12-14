# 2880 — two departures read again: launching a program, and a degree-shaped registration

2026-12-14, `pdf-viewer-lane7`, `round-2880` (`main` at 14dbc6f7e), a clause round: §12.6.4.6's and
§12.10.2's departed rows, read as round 2875 read §7.4.9's. ADRs 7245 and 7246.

- **§12.6.4.6 stays `departed`, on principle 3 and two owner answers** (ADR 7245). §12.6.4.6 and
  Tables 207–208 in `doc/md/`, ADR 1358 and the twelve ADRs the departures list names (1367, 1368,
  1622, 2171, 2439, 2564, 3217, 3991, 5190, 5302, 6069, 6078) were read, a Sonnet reader taking the
  twelve and `doc/questions/`. A668 (2) kept the departure, and A1157 later keeps a program's launch
  as a security boundary no level reaches (ADR 3991). That answers the tension ADR 2439 named with
  the reader's four levels. No later ADR builds a way to start a program. The note's opening now says
  so, naming ADRs 1358 and 7245, A668 and A1157, and has lost its re-reading sentences.
- **§12.10.2 stays `departed`, as ADR 1918 argued it on A271** (ADR 7246). Table 269 in `doc/md/`,
  ADR 1918, the eight ADRs listed (1958, 2126, 2439, 2564, 3030, 3061, 3799, 6069), Q271/A271 and
  Issues #284, #358, #533 and #534 were read, a Sonnet reader taking the eight. No erratum touches
  the eastings-and-northings sentence. New to the row: the held ExtensionLevel 3 supplement's Table
  8.111a defines `/GPTS` as degrees for every system, which is why the producers agree. The note
  records it as evidence, not as a definition.
- **The `Geospatial3D` triples were declined on a reason `CLAUDE.md` no longer states**: "clause 13's
  annotations, excluded". They are now declined on the exclusion of rendering U3D or PRC artwork,
  because their `/LPTS` lie in the 3D view's world space. The change is in the note and in
  `measurement.rs`'s doc comments (`Geospatial::geographic_points`, `local_points`, `pairs`). The
  `/VP`-alone claim is gone, since ADRs 3030 and 3061 read image, form and appearance measures too.
- **Left**: none from this round. No question filed.
- Ledger: §12.6.4.6 `departed` → `departed` (note); §12.10.2 `departed` → `departed` (note). No
  teaching walk rests on `measurement.rs` or the ledger, so none was re-stamped.

**Gates.** The round's gate script on the final code (stamps equal, 115ce51d6390a66a): fmt 0, clippy 0,
bins 0, windows 0, nextest 0 (9068 passed, 85 skipped; audit-diff: failed 0, expected 0), doc 0,
model_corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0; conformance 100 (539 of 540 passed:
the §12.10.2 note named the supplement's table by its number, which the ledger's prose check reads
as ISO's), then 0 rerun alone after the note named it in words (540 passed); its `records` tests
0 again after these figures were written in.
