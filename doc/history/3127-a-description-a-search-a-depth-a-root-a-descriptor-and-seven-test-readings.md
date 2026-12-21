# 3127 — A description, a search, a depth, a root, a descriptor and seven test readings

2026-12-21, `pdf-viewer-lane6`, branch `round-3127` on `main` `6c8c7b458`. ADRs 9214 to 9221; no
question. Audit queue Q062 (2485-O06, 2487-H01, H04) and Q063's open lows (2307-S11, S13, S14;
2308-D02 to D05, T03, T04, T06), each confirmed on the source before it was changed.

- **O06** (ADR 9216): `pdf-spec` is the Arlington model as static tables, a description that
  `pdf-archive`'s version survey consults; manifest, crate comment and crate map say so.
- **H01** (ADR 9217): page 107 gives relative references to the methods of `$xfa` and the current
  container alike, so `this.resolveNode` and the naked `resolveNode` run page 114's search; another
  container reads within itself. `this.resolveNode` had been refused outright, since the global
  `this` was not read as the container. The old assertion that encoded children-only is corrected.
- **H04** (ADR 9218): `JSON.stringify` (a replacer that tracks the holders), `flat` (asked at the
  budget, then checked for a remaining array) and `join`/`toLocaleString` (re-entry counted) stop by
  `Exceeded::Nesting`; the test overflowed its child's stack with the guards removed.
- **S11** (ADR 9219): `forbid(unsafe_code)` on `quorra-transform`, `quorra` and `quorra-confined`;
  conformance `binary_roots` holds every binary root under `crates/`, `quorra-qt` named with its rule.
- **S13** (ADR 9221), half: six fuzz targets (`filters`, `icc`, `type1_program`, `font_collection`,
  `iso_8601`, `geospatial_wkt`), seeded and in `verify.md`; five ran 60 s with no finding. IPP replies
  and `submit`'s answer have no byte entry point and are left.
- **S14** (ADR 9220): the file beside the document is opened without following a link and checked
  as a plain file from its descriptor; a link, a directory and a pipe are refused.
- **D02** (ADR 9215), **T06** (ADR 9214): the CMYK table argued by §10.4.2.1 and §10.3.2, the Type 4
  zero recorded as a choice. **T03**, **T04**: exact bytes from §8.6.5.4 with Bradford and from
  §7.6.3.2. **D04**: the compensated mid-tone and its 9-level margin, range `187..=188`. **D05**: the
  erratum (#399) named. **D03**: the generator reads Adobe's AFMs; the tables come out identical.
- No owner audit file edited. Ledger rows touched (§7.5.6, §7.6.3.2, §7.10.5, §8.6.5.4, §9.6.2.2, §10.4.2.1, §10.4.2.5) stay `implemented`.
- **Teaching**: the 13 stages the stamp check named were re-read whole (page 1, 3, 7, whole; form 4,
  whole; text whole; PDF/A 1, 5, whole; glyph 4, whole); none describes what changed; all stamped.

**Gates.** `final.sh` over `pdf-spec`, `pdf-syntax`, `pdf-colour`, `pdf-font`, `pdf-script`,
`pdf-script-worker`, `quorra-transform`, `viewer-ui`, `pdf-archive-convert`, with a stage for
`pdf-script`'s `engine` feature and the model's corpus, raster_golden and drawn_while_read gates (the
round rules' for a change in `pdf-syntax`, `pdf-colour`, `pdf-font`): fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (3 284 of 3 284; audit-diff failed 0, expected 0), rustdoc 0, fuzz 0,
script_engine 0, corpus 0, raster_golden 0, drawn_while_read 0, conformance 100 — the teaching
stamps alone; the stages were then re-read and stamped and conformance rerun alone, 0 (565 of 565);
the two stamps of the run are equal. The reverse dependencies of `pdf-spec` beyond these were not
run: its change is a description and a crate comment. Then `records` alone, on this paragraph: exit 0.
