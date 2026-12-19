# 8781 — A `Caption` holding content is not reported, and a `BlockQuote` holding content is a warning

Status: **accepted**, the project owner's decision of 2026-12-19 ("#873 same, document why, but behave as if
published"). Replaces ADR 7598's tolerance arms; refines ADR 4886 and `doc/questions/A2083`, and lifts the
bar `doc/questions/A2355`'s amendment set. Context: `pdf-association/pdf-issues` #873 (open, label
`Parked`), ISO 14289-1 §7.1, ISO 32000-1:2008 §14.8.4.2 and Table 333, ADR 7509.

## What was held, and why

ADR 4886 read ISO 32000-1 §14.8.4.2 ("Grouping elements shall be used solely to group other structure
elements; they are not directly associated with content items") with Table 333, which lists `Caption` and
`BlockQuote` as grouping elements, and so reported a part 1 `Caption` or `BlockQuote` that holds a content
item directly. `A2083` kept that reading and asked the working group (#873). `A2355`'s amendment then ruled
that this tree does **not** weaken a published `shall` to a warning "without an official erratum
(`amended_by`) or clarification (`clarified_by` / `OutsideValidation`)", and ADR 7598 kept the failure and
annotated it with the ecosystem's tolerance instead.

## What changed

On 2026-12-17 the Reuse Technical Working Group's conclusion was reported on #873:

- `BlockQuote` is technically an error in PDF 1.7, but validators should emit a **warning** and not an
  error, given widespread historical misuse;
- `Caption` is technically an error in PDF 1.7, but **even a warning is hard to justify**, as small direct-
  content captions are common;
- the group supports a Technical Note clarifying the parent-child relationships of every PDF 1.7 tag.

The issue is **parked** behind an internal working-group issue that covers parent-child relationships and
content items for all tags, so neither the Technical Note nor an erratum is published. This is a conclusion
of the body that publishes the standard's corrections about how a validator should read a clause: the kind
of record `A2355`'s amendment waited for, not an observation of what other tools do. **The owner decided to
take it as published**, and the amendment's bar is met on that footing: the clarification is the working
group's, not the ecosystem's.

## Decision

1. A part 1 `Caption` holding a content item directly **is not reported**: not a breach and not a warning.
2. A part 1 `BlockQuote` holding one is a **warning**: `pdf_model::pdfua::warnings` returns it, `check` does
   not, and `Shortfall` does not hold it, so **it cuts no claim**.
3. Every other grouping element of Table 333 that holds a content item **is still a breach**, and the
   structure root's one-child rule is untouched.
4. ADR 7598's tolerance arms for the two types are removed, since a finding that is not a breach has nothing
   to tolerate. `Unmet::tolerated` stays as the place a later argued arm answers.

## What it costs

- The reading departs from the printed Table 333 as ISO 32000-1 prints it, on a working-group conclusion
  that is not yet a published text. If the Technical Note says otherwise, this ADR is revised.
- `A2083`'s list of 36 corpus files that fail here while veraPDF passes them shrinks to the files that hold
  content in the other ten grouping types; the veraPDF disagreement is now one of agreement for the two.
- **The warning has no surface yet.** `pdfua::warnings` is a tested function; no conversion report and no
  window prints it. That is deliberate and its cost is written down here rather than hidden: a warning type
  shared with the PDF/A report, if the owner wants one, is a design of its own.

## Tests

`a_caption_is_not_reported_and_a_blockquote_is_a_warning` (pdf-model), and
`an_archive_keeps_the_claim_over_a_caption_or_a_blockquote_holding_lines` (pdf-archive-convert), which also
shows a `Div` holding the same lines still takes the claim.
