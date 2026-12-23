# 9785 — Two censuses read the files and the limits they skipped

Status: accepted. Session 3229. Review 3213 findings E12 and E13. Amends ADRs 6263 and 7734. No
limit is raised. Code: `tools/conformance/test-support/reader_sources.rs`,
`tools/conformance/tests/reservation_census.rs`, `repair_census.rs` and `ratchets.rs`.

## Context

`reservation_census` asks that no memory is reserved on a count a file declares before a bound is
asked. It stopped reading a file at the first test item that was not a one-line module declaration.
In four of the largest readers that item is a helper near the top, and ten thousand lines after them
were not read. `repair_census` had had the same fault and ADR 6399 corrected its copy of the rule.
The census also left out `pdf-colour`, which its comment said it covered. And it took a size for
length arithmetic if a `.len()` stood anywhere in it, so a declared count beside a length passed.

`ratchets` asks that no limit is raised without an ADR. It read only limits written as digits. More
than a hundred and fifty in the crates are written as a shift or a product, among them the limit on an
image's samples, and each could be raised without a word. So could one renamed in the same change, and one
declared `pub(crate)`.

## Decision

1. **The population is stated once**, in `test-support/reader_sources.rs`: the crates, the writers
   left out, and how a file's test items are passed over. Both censuses include it.
2. **Every value in a size is a length or a constant**, or the site is one to be read and listed. The
   name a length is taken of must reach `.len()` through its fields and nothing else.
3. **A limit's value is computed from integer literals** under `<<`, `+`, `-`, `*`, `/` and
   parentheses. One written over another name is not computed; a change of its words asks for an ADR,
   by name, because the check cannot say which way it went.
4. **A limit that is gone while another of its direction and its words appears is that one renamed.**

Forty-three sites came into view: thirty-seven in `pdf-colour`, five in the files read past their test
helpers, and one that had passed on the length beside it. **Each was read and each is bounded**, by a
constant, a length, a field's width or a refusal ahead of it. They are listed with those readings.
None was a defect and none needed a fix.

## What this costs

A size as harmless as `row_len.min(data.len())` is listed by hand now. A change to a limit written
over another name needs an ADR even where it falls.

## Tests

The reservation census plants a site after a test helper, a declared count beside a length, and a
length reached through fields. The ratchet plants a shift and a product raised, one spelled anew at
its value, one over a name, and one renamed as it rose and at its value; a table holds the evaluator.
