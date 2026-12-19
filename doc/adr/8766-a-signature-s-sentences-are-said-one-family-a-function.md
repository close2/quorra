# 8766 — A signature's sentences are said one family a function

Session 3071. Status: **accepted, built** (`viewer-core`'s `notes.rs`). Todo 74 section 16; ADRs
8574, 8589, 8645 (the same kind of split).

## The decision

`notes::about_one` was one function of some four hundred lines under a `too_many_lines`
expectation whose reason was that splitting would scatter a clause's reading. It said §12.8's
sentences about one signature in a fixed order, and the order was the only thing the function
itself decided; every block beside it was one family of sentences with its clauses already above
it. So `about_one` now keeps that order as a sequence of calls, and each family is a function with
its comments moved whole:

- `signer_note` — Table 255's `/Name`, `/Reason`, `/M`, and a certification signature;
- `coverage_note` — how much of the file `/ByteRange` covers (§12.8.1);
- `range_notes` and `verdicts`, which were already functions;
- `indirect_values_note` — §12.8.1's direct values, with the first line of its quotation, which
  had been left at the foot of `range_notes`, put back above the rest of it;
- `reference_dictionary_notes` — Table 255's `/V` and Table 256's `/DigestMethod`;
- under a readable CMS value: `carried_attribute_notes` (§12.8.3.3.2's revocation information,
  §12.8.3.3.1's signature timestamp), `pades_departure_note` for each of §12.8.3.4's departures,
  `pades_profile_note` (§12.8.3.4.4), `signature_policy` (already a function) and
  `signing_certificate_notes` (§12.8.3.4.5 (a)).

`about_one` keeps no expectation; `pades_departure_note` keeps one, because it is a list of
cases, one arm a departure, and stays exhaustive for ADR 8767's reason. The sentences are the
same text in the same order.

## Proved unchanged

A release probe that opens each document and sends `Command::Report`, built from `main`'s
`notes.rs` and from the split, over the 31 files in the tree that state a `/ByteRange` (39
signatures, 247 notes): the two outputs are byte-identical. Callgrind over the same probe and the
same 31 files, five runs an arm interleaved: median 831 689 195 instructions before, 831 715 848
after (+0.003%; identical runs spread 0.08%).
