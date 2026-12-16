# 2956 — A PDF/UA claim cut because the part is not met names its findings and their tolerances

2026-12-16, `pdf-viewer-lane4`, `round-2956` (`main` at 71d9f715b), a normal round. ADR 7853.

- **Where it was built and read.** `Unshown::PartNotMet` had one builder, the converter's
  `accessibility::unshown`, asked where `pdfua::check` found anything (ISO 14289-1 section 6.2,
  clause 5's claim), and one reader written against the unit variant, a test's `assert_eq!`. Every
  other reader meets it through `Settlement::loss`: `quorra-transform`'s *accessibility:* line, the
  seam's JSON `loss`, and the viewer's save report. A cut said *does not meet the part it claims*
  and not which requirement, so a cut over ADR 7598's tolerated `Caption` read as one over a
  missing title.
- **The construction (ADR 7853).** `PartNotMet(Shortfall)`: every `Unmet` the reading returned,
  built only by `Shortfall::of`, never empty; `Shortfall::tolerated` is ADR 7789's shape,
  `Tolerances { wholly, places, each }`, read off `Unmet::tolerated`. Its sentence names each
  distinct finding once, then what is tolerated and that the claim is cut all the same. The JSON
  accessibility entry gains `unmet` and `tolerated` only where a claim was cut over a shortfall.
  ADR 7789's *Not done* carries an `Amended by ADR 7853` line.
- **`Copy` goes, and nothing needed it.** Every writer already held its reasons by value in a
  `Vec<Unshown>`; the `&'static [Unshown]` slices of `attachments` and `update` name unit variants
  and are still promoted; `update`'s `REPLACED` is a `const`; `view::writing` takes and pushes one
  by value. No clone was added anywhere.
- **The decision does not move.** `Shortfall::of` is asked where `!check(...).is_empty()` was.
  Both archive corpora were run on `main`'s source before the change and on the final source, and
  compared line for line (below).
- **Host surface.** The cut is this program declining to write a claim it cannot show, not a
  document's restriction on its reader, so no policy port: `quorra-transform` prints the findings
  and tolerances in its loss line and JSON; the viewer's saves never build a `PartNotMet`.
- Tests: `a_claim_cut_over_a_tolerated_finding_names_it_and_its_tolerance` (`pdf-model`: wholly,
  in part, untolerated, none, a repeated finding), `an_archive_over_a_tolerated_finding_takes_the_claim_and_names_the_tolerance`
  (`pdf-archive-convert`, text and JSON), and the existing *does not meet its part* test now reads
  the shortfall and `"tolerated": null`.
- Teaching: `how-a-document-becomes-pdfa.md` Stages 2 and 5 re-read whole, each now naming the
  shortfall, and stamped. Ledger: no row moved (§14.8 `implemented`). No audit file, no question. Left: nothing.

**Gates.** `final.sh` (both stamps 56ba1d0807b530a5), `-p` set `pdf-model` and its 31 reverse dependencies:
fmt 0, clippy 0, bins 0, windows 0, nextest 0 (9 233 of 9 233, 85 skipped), audit-diff 0 (failed 0, expected 0),
doc 0, fuzz 0, gates bins 0, `pdf-model`'s corpus 0, raster_golden 0, drawn_while_read 0, the validator's corpus 0
and line for line the same as on `main`, the converter's corpus 0 and the same lines (its eight tests print
interleaved, so compared sorted; one libtest *running for over 60 seconds* note is the only extra line).
Conformance 100, failing only this paragraph's placeholder; rerun alone after it was written: 0 (551 of 551).
