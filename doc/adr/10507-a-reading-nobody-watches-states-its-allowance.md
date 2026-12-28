# 10507 — A reading nobody watches states its allowance

Status: accepted. Sessions 3392 and 3422. Findings 3364-N01 and 3421-C08. Applies ADR 6709 to the readers it did not name. Clauses: none of its own;
ISO 32000-2 Annex C.

## Context

ADR 1809 has no count refuse a page in the interactive viewer, because a person is there to stop it, and ADR 6709 has a host
nobody watches state an allowance of nested streams, a million. Four such readers stated none: the read with the ledger
under `quorra-transform redact`'s proof and the converter's picture (`interpret_ledgered`), the interpreter's survey for the
archive check (`survey`), the converter's comparisons of a page before and after (`as_drawn.rs`, `drawn_twice.rs`), and
`quorra-draw`. A file of forty forms each drawing the next twice held them without end.

## Decision

- `pdf_model::content::interpret_unwatched` reads a page under `HEADLESS_FORM_ENTRIES` and answers `Err(FormEntryRefusal)`
  where the page wants more. The converter's comparisons and `quorra-draw` call it: a page not read whole is not a page to
  compare, and `quorra-draw` declines with its exit status 4 and the sentence of the refusal.
- `interpret_ledgered` and `survey` read under the same allowance; a survey stopped by it says that it stopped short.
- **The PDF/UA check answers a page not read to its end with a finding**, `Unmet::ContentUnread`. What lies past the stop is
  judged by no rule, and an empty answer is what a claim is kept on: a writer then removes the claim or declines. The
  survey's older bound, on the bytes of shown strings, is answered the same way.
- The window, printing from it and its thumbnails state none, as ADR 1809 rules.
- A picture the converter takes of a page past the allowance is one of a page not wholly drawn: it costs `picture-incomplete`,
  as any other report on the page does, and a profile that does not allow that loss keeps no picture.

## Consequences

The conversion of the fan-out ends after about 30 s in a debug build where it did not end at 40 s before, with the
allowance named in the report.

Tests: `closed_chains::a_fan_out_of_different_forms_is_refused_to_a_reader_nobody_watches`;
`pdfua::tests::a_page_not_read_to_its_end_keeps_no_claim`;
`pdf-archive-convert`'s `photographed::a_page_whose_form_invokes_itself_twice_ends_and_is_never_a_wait` and
`::a_page_whose_forms_fan_out_past_the_allowance_ends_and_its_picture_says_what_it_lacks`.
