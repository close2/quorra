# 10264 — What a redaction writes afresh is numbered in one order

Status: accepted. Session 3338. Review 3337's C05.

Code: `crates/pdf-transform/src/redact.rs`, `redact/located.rs`, `redact/verify.rs`.

## Context

One document redacted twice is to give one file: §14.4's identifier is a digest of the bytes written, and somebody
who compares two files should see what changed. The shadings and patterns whose data a region destroys were kept in
a hash map and written in its order, which changes with the run, so with two of them the objects had other numbers
each time.

## Decision

**What is written afresh is kept ordered by the entry it replaces**: an object's number, or the dictionary and name
of a direct entry. The map is ordered by its type, so no reader of it can forget to sort.

**The whole crate was searched for the same cause**, by clippy's `iter_over_hash_type` and by reading every other
walk over a hash map or set. The places where the order reached a file or a sentence:

- `redact.rs`, `place_located`: the numbers above.
- `redact/located.rs`, `finish_located`: it builds the map the first reads.
- `redact/verify.rs`, the images grouped by object: where two could not be verified, which one the refusal names.

One loop over a hash map is left, in `redact/forms.rs`. It fills another map and adds up a count, and neither
depends on the order.

## What it costs

A comparison of names where there was a hash, over as many entries as a page has shadings under a region.

## What shows it

`redacted_shadings_are_written_under_the_same_numbers_each_time` in `redaction_leaves_no_trace.rs`: twelve shadings,
redacted four times, compared byte for byte.
