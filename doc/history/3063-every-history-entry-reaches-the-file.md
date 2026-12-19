# 3063 — Every history entry reaches the file, whatever the source already claimed

2026-12-19, `pdf-viewer-lane4`, `round-3063` (`main` at a3c7f0831), a normal round (lane 4). ADR 8701.

- **Round 3060's suspicion was wrong.** `NormalAppearanceFromState` is not missing: an authorised
  `unselected-appearance` makes `IdentificationSchema` wanted in `rewrites_wanted`, so its entry reaches
  the file. Two of the three shapes in `tests/archive/unselected_appearance.rs` fail only that row, and
  the existing test failed when the clause was removed.
- **The audit found seven entries neither `wants_metadata` nor `rewrites_wanted` named.** A source that
  does not claim its target always wants the identification, which hides any gap; they show only on a
  source already claiming its target.
- **Fixed.** `RunWrittenAsDrawn` joins the recorded removals. A new `told` condition covers the
  structure this program rebuilt, what a removed encryption asserted, data a tool fetched, a file kept
  as an attachment, and the embedded-file site's outcomes (`attachments_recorded`, a fourth parameter
  of `rewrites_wanted`, known only to the preparation). A twin code restated in an embedded program is
  named in `wants_metadata` under `RestateFontMetrics`. The comment on `wants_metadata` says a new
  entry belongs in one of the two places.
- **Tests, each failing on the old source.** `as_drawn`: a run in a file claiming its target is named in
  its history; `twin_codes`: an embedded soft hyphen narrower than the hyphen (a packet assertion
  added); `recovered`: an encrypted source claiming its target (at part 4, where 2b's 2.0 header
  would hide it) and a rebuilt one; `archive.rs`: a file taken out of a claiming source, and data
  fetched for one. The XFA keep-as-attachment entry is covered by `told` and is untested.
- **Witness.** A 2b file claiming its target whose one other defect is the run `33600.272.58`
  converts under `as-if-printed` and `as-shown` (exit 0), the history naming the run and
  `content-as-drawn`. veraPDF 1.30.3: the source fails 6.1.13 test 2 and 6.2.4.3 test 4, both outputs
  are compliant.
- **`doc/todo/72`.** No item is open that this lane may take (§4 item 2, against round 3060's census: the
  JPEG 2000 rows, the CID past 65535, the destination profile and the write mode are the catalogue's
  refusals). A sentence pointing at ADR 8701 was added there.
- **Corpora.** Against round 3060's final run on the same `main`, every line is the same (sorted
  comparison; only print order moved): veraPDF `as-shown` part 4 is still 345 converted and 33 refused.
- Ledger: no row changed (ISO 19005 rows are not ledger clauses). Teaching: the whole walk and Stages
  1–5 of `how-a-document-becomes-pdfa.md` were re-read whole; Stage 3's sentence on `wants_metadata`
  now names the second route (ADR 8701). All six are stamped. Audit files: none.

**Gates.** `final.sh` ran over `pdf-archive-convert` and its 14 reverse dependencies. Exit statuses: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (3728 passed), audit-diff 0 (failed 0, expected 0), doc 0,
conformance 100, gates bins 0, `archive_corpus` 0 (the counts above), fuzz 0. Conformance failed one
test, the records gate reading this paragraph's placeholder. The start and end stamps are equal. This
paragraph was filled in after the run, and conformance alone was then rerun on the record: 0 (563 passed).
