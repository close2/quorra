# 8511 — A survey's reached streams are a set, and each is cleared once

Session 3038. Status: **accepted**, built in `crates/pdf-archive/src/survey/xobjects.rs` (`Walk::note_reached`,
`Walk::clear_leading`) and `survey.rs` (`Walk::reached`, `Walk::over`). Answers review 2474's G03. Test: `pdf-archive`
`survey::tests::revisits_under_other_leadings_clear_each_record_once`.

## Context

The 2391-Y19 fix records the nested streams each form's walk reached, so that a revisit under another leading
(ISO 32000-2 §8.10.1, §9.3.5) can clear the leading every one of them records. Two growths were bounded only by the
20 M token budget. Each invocation pushed an entry, so `/In Do` repeated M times held M. Each revisit, once the
record's leading was cleared, compared `None` with the stated leading, found them different, and walked the whole list
again. A page alternating two leadings N times over such a form cost N × M steps, about 10^12 from a file of tens
of megabytes.

## Decision

- `reached` holds each `(stream, began in the parent's start)` once per parent, a `BTreeSet`.
- `clear_leading` walks from a record only as it clears it (`Option::take` answered `Some`). A record already clear
  is a leaf.
- That is sound because `note_reached` keeps an invariant: a stream reached in its parent's own start while the
  parent's record is already clear is cleared at once. A revisit can clear the parent while its walk still stands,
  and the parent can reach more streams after that.
- `note_reached` now runs after a newly opened record states its leading, so it may clear that leading.

The walk's results are unchanged. `a_second_leading_reaches_the_forms_its_form_invokes` holds them. The work of
every revisit together is now bounded by the records and what they reached.

## Consequences

- `Walk::over` is the walk with its state kept, which a test reads; `Survey::walked_with` is it, discarding the state.
