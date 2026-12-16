# 7853 — A PDF/UA claim cut because the part is not met names its findings and their tolerances

Session 2956. Status: **accepted and built** (`pdf_model::pdfua::Shortfall` and `Tolerances`, the
variant `Unshown::PartNotMet(Shortfall)`, `pdf_transform`'s `shortfall_json`; the tests
`a_claim_cut_over_a_tolerated_finding_names_it_and_its_tolerance` in `pdf-model` and
`an_archive_over_a_tolerated_finding_takes_the_claim_and_names_the_tolerance` in
`pdf-archive-convert`). Amends ADR 7789's *Not done*; ADRs 4369, 7598; `doc/questions/A2355`'s
amendment.

## The question

ISO 14289-1 section 6.2 says "Conforming files shall adhere to all requirements of ISO
32000-1:2008 as modified by this part of ISO 14289", and clause 5 makes the identification the
file's claim to be one. A conversion whose source claims a part it does not meet cuts the claim
(`doc/todo/81`, ADR 4369), and `accessibility::unshown` said so as `Unshown::PartNotMet`, a unit
variant: the person was told the document did not meet its part and not which requirement, and a
host holding the report could not tell a cut over a `Caption` holding content — which ADR 7598
records ISO 32000-2, assistive technology and veraPDF all tolerating — from one over a
missing title. ADR 7789 gave a conversion's decided PDF/A row that knowledge and left this.

## The construction

`PartNotMet` carries a `Shortfall`: every `Unmet` that `pdfua::check` returned, in its order, built
only by `Shortfall::of(document, claim)`, which answers `None` where the reading finds nothing, so
a shortfall is never empty. `Shortfall::tolerated` is ADR 7789's shape read on the PDF/UA side:
`Tolerances { wholly, places, each }`, whether every finding carries a tolerance, how many do, and
each distinct `Tolerance` with its evidence, read off `Unmet::tolerated` and never decided again,
so the validator's reading and the cut cannot say different things. Its sentence names each
distinct finding once, with a count where one repeats, then what is tolerated and that the claim is
cut all the same. The JSON report's accessibility entry gains `unmet` and `tolerated` beside
`loss` only where a claim was cut over a shortfall, so no other entry's shape moves.

## The decision does not move

The tolerance is evidence about the ecosystem, never a reading of ISO 14289 (`A2355`'s amendment):
the claim is cut over a tolerated finding exactly as over any other, and `Shortfall::of` is asked
where `check(...).is_empty()` was, with the same answer. The converter's and the validator's
corpora print the same lines before and after.

## What each caller holds

`Unshown` stops being `Copy`. A `Vec<Unmet>` cannot be, and the alternative — the findings outside
the reason, joined to it by index — would let a report name a reason without its findings. No
caller needed the copy: every writer already holds its reasons by value in a `Vec<Unshown>`
(`Settlement::Removed::because`, the converter's `claim_cut`, `merge`'s and `redact`'s lists), the
`&'static [Unshown]` slices of `attachments` and `update` name unit variants only and are still
promoted, `update`'s `REPLACED` is a `const`, and `view::writing`'s `unshown` takes its argument by
value and pushes it once. The one site written against the unit variant was a test's `assert_eq!`.

## Where a host meets it

The cut is not a document's restriction on its reader — it is this program declining to write a
claim it cannot show, which no level under CLAUDE.md's *A document's restrictions are the reader's
to set* turns off. So no policy port is added: the host is told. `quorra-transform` prints the
loss after *accessibility:*, and its JSON carries the findings; the viewer's saves never build a
`PartNotMet` (only the conversion reads the source against its part), and they print the same
`Settlement::loss` when one reaches them.
