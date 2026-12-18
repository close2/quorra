# 3041 — The `/DefaultCMYK` overprint witness is planted in every scope, and the guard stays

2026-12-18, `pdf-viewer-lane4`, `round-3041` (`main` at fc185cf53), a normal round (lane 4). ADR 8533.

- **The checker gap was already taken.** `doc/todo/72` section 4's last paragraph said
  `no_overprint_mode_one_under_icc_cmyk` could not see a `DeviceCMYK` mark a `/DefaultCMYK` makes
  `ICCBased`; ADR 2541 had made the survey resolve the defaults per content stream from the resources
  that stream reads, and the row reports the mark. What was missing was the paragraph's veraPDF witness
  and a test of the scopes other than a form's.
- **Witness (ADR 8533).** Eight PDF/A-4 candidates over an sRGB intent, `/OP true /op true /OPM 1`,
  `0 0 0 1 k … f`: the default in the page's, a form's own, a tiling pattern's own and an annotation
  appearance's own resources fail section 6.2.4.2 test 2 on veraPDF 1.30.3 and in this tree's check;
  a page default around a pattern or a form stating resources of its own, and no default, fail
  6.2.4.3 test 3 on veraPDF and no 6.2.4.2 here. A form with no `Resources` fails 6.2.2 on both, and
  then 6.2.4.3 on veraPDF and 6.2.4.2 here: part 4 keeps §7.8.3's fallback, `TechNote 0010` A028
  naming parts 2 and 3 only. `the_default_reaches_the_mark_in_the_scope_whose_resources_state_it`
  in `table/graphics.rs` holds five of the scopes; ADR 2541's test holds the form's.
- **The guard stays, by argument.** Removing it no longer passes a failing file where the walk read
  everything, but a walk a bound stopped under-reports (`Survey::stopped_short`) and the row reads
  only recorded marks, so the guard's first arm is what stands between an unread mode-1 mark and
  "conforms"; its other arms name which of ADR 6741's refusals applies, and ADR 6774's flag. Kept:
  `overprint_mode_one_behind_the_default_keeps_the_refusal`. `doc/todo/72` section 4 rewritten.
- **Fonts not embedded (§2's next site), read, not built.** Its largest sentences are argued
  refusals: a composite font with no program (`doc/pdf-a-conversion-limits.md` section 2.1), widths
  not the shipped face's (licence, section 6.2.11.5), the CJK pack's absence (a download). None is a
  site a build answers without an owner's reading.
- **Corpora.** No line outside `#[cfg(test)]` changed, so neither archive corpus can move; neither
  was run.
- Ledger: §8.6.5.6 implemented → implemented; ISO 19005 rows are not ledger clauses. Teaching: the
  stamp check passes; no stage was re-read. Audit files: none.

**Gates.** `final.sh` over `pdf-archive` and every reverse dependency (19 crates): fmt 0, clippy 0,
bins 0, windows 0, fuzz 0, nextest 0, audit-diff 0 (failed 0, expected 0), doc 0, conformance 0.
