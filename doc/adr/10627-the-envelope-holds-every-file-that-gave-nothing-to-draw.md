# 10627 — The envelope holds every file that gave nothing to draw

Status: accepted. Session 3417. The owner's answer to `Q2783` (`A2783`: "agreed", option 1). Clauses: ISO 32000-2 §7.6.5, §7.6.2, §7.7.3.
Amends ADR 10022's "Not in it".

## Context

ADR 10022 wrote an envelope for three kinds of file and left out three more until the owner was asked. A profile that asks for envelopes
now gets one for each of the six.

## Decision

Each kind has a sentence that is true of it and of no other, in the envelope, in the report and in the refusal:

- a file encrypted for a certificate, where nobody gave the key of one of its recipients;
- a file encrypted by a method this program does not know: a security handler, an algorithm or a revision;
- a file whose list of pages cannot be read, and in which looking through the whole file finds no page either. A file that says itself that
  it has no page stays the kind it was.

Each is listed as needing a person, and the exit status is the one of today's envelopes. No shipped profile takes the envelope.

**Two refusals are never an envelope.** A file that needs a password is ADR 10022's first kind and is not called one of these. A file refused
for a bound of this program is refused, and the sentence says that the bound is the program's: more passwords than are tried, a document
past a budget. Somebody with more memory or another program may open it, so "nobody could open this" would be false.

## Consequences

`Refusal::HoldsNoPage` says whether the list was read. `pdf_syntax::crypt` gives the bound on tried passwords the error a bound has.

Tests: `tests/envelope.rs`: `each_kind_is_given_one_page_of_facts_with_the_file_inside`, `a_kind_is_said_in_words_no_other_kind_has`,
`a_file_refused_for_a_bound_of_this_reader_is_given_no_envelope`.
