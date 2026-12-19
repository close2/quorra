# 7598 — PDF/UA's grouping finding carries its tolerance, and the type moves into `pdf-model`

Superseded in part by ADR 8781 (the `Caption` and `BlockQuote` arms are no longer breaches).

Session 2924, an archive round. Status: **accepted and built** (`pdf_model::tolerance`,
`pdf_model::pdfua::Unmet::tolerated`, `pdf_model::pdfua::nesting`'s `tolerance`; the test
`a_caption_or_blockquote_holding_content_fails_and_carries_its_tolerance`; `pdf_archive::tolerance` re-exports the type). ADRs 7509, 4886;
`doc/questions/A2355` and its amendment, `A2083`; `pdf-association/pdf-issues#873`.

## The question

ADR 7509 annotated the validator's failed findings with the ecosystem's tolerance, and left ADR
4886's case unbuilt: a part 1 `Caption` or `BlockQuote` that holds a content item directly. That
finding is `pdf_model::pdfua`'s `Unmet::Nesting`, and `pdf-model` sits below `pdf-archive`. ADR 7509
named two routes: move the tolerance type below `pdf-model`, or give PDF/UA a report of its own.

## The layering decides

`doc/crate-map.md` puts PDF/UA's reading in `pdf-model` (`pdfua.rs`), beside the structure tree it
reads. Its callers are writers: `settle_update`, `settle_packet` and the converter's `unshown`. They
keep or cut a claim, and none of them prints a list of findings. `pdf-archive` depends on `pdf-model`.

- **A PDF/UA report** would be a second `Report`, with judgements, cuts and a front door. It cannot
  reuse `pdf-archive`'s, which sits above `pdf-model`. It is also a new product that no answer has
  asked for.
- **The type moved into `pdf-model`** is two plain-data types and two methods. `Evidence` and
  `Tolerance` name no ISO 19005 notion and hold only `&'static str`. `pdf-archive` re-exports them, so
  `pdf_archive::tolerance::Tolerance` and every constant keep their paths. A later PDF/UA report would
  carry this same type.

The second route is the smaller one, and it is sound. It is built **into** `pdf-model` rather than
below it: `pdfua` is in `pdf-model`, so that is the lowest crate that reaches both readers, and
`pdf-syntax` below it would hold a validator's notion in the layer that reads bytes.

## The shape

- **`Unmet::tolerated()`**, not a field. `check` dedups by equality ("each kind once"), and tests
  and the converter compare `Unmet` values. The arm's identity is already in the variant: the element
  and the `HOLDS_CONTENT` breach that `nesting`'s grouping arm alone writes. So the tolerance is a
  function of the value the arm produced, decided beside that arm, and never inferred from another
  tool at run time (ADR 7509's rule). Every other `Unmet`, including the other ten grouping types and
  every other breach of `Caption`, answers `None`.
- **Strict.** `check` returns what it returned. A non-empty list still cuts or refuses the claim
  (`Unshown::PartNotMet`, `settle_claim`), whatever tolerance a finding carries. ADR 4886 and `A2083`
  stand.
- **The evidence**, each about the ecosystem and not a reading of part 1:
  - `Caption`: ISO 32000-2:2020 14.8.4.8.4, Table 372, which gives it the category "Grouping or
    Block".
  - `BlockQuote`: ISO 32000-2:2020 14.8.4.4. Table 365 does not list it as a grouping type, and
    Annex M keeps it only in the PDF 1.7 namespace.
  - Both: assistive technology presents the content (the feedback on pdf-issues#873 that A2355's
    amendment records), and veraPDF's PDF/UA-1 profile has no such rule (ADR 4886, Q2083).

## Not done

No front door prints a PDF/UA finding yet, so the tolerance reaches the library's callers only.
The converter's refusal text lists the `Unmet` values, and `Unshown::PartNotMet` names none. A
PDF/UA report, if one is wanted, would carry this type.
