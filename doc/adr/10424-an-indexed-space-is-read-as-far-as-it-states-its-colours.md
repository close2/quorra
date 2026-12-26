# 10424 — An `Indexed` space is read as far as it states its colours

Status: accepted. Session 3376. Finding 2333-K03. ISO 32000-2 §8.6.6.3.

Code: `ColourSpace::parse_indexed` (`crates/pdf-colour/src/colour/parsing.rs`), classes `colour/indexed-table-short` and
`colour/indexed-hival-past-255`.

## Decision

**A table that ends early is read, and said.** The entries it holds are the producer's. A component it does not hold is read as 0.0, as
it was: no clause gives it a value, and refusing the space would lose every entry that is there.

**A table that is longer than it need be is not spoken of.** Every entry is stated and nothing is read in place of anything.

**A `hival` past 255 is read as 255, and said.** The clause has it no greater than 255. An index past the end is adjusted to the nearest
entry, which is then the last one the table can hold. It was adjusted to the larger number, which named an entry that is not there and
drew 0.0 in every component.

**An `Indexed` space over an `Indexed` one is refused**, as one over a `Pattern` is (ADR 3450). A byte of the table is scaled to the range
of a component of the base, and an index has no such range.

## What it costs

An image whose samples point past a short table still shows 0.0 in every component there, which in a `DeviceCMYK` base is white.
