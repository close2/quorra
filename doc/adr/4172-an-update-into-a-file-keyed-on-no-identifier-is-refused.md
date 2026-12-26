# 4172 — An update into a file keyed on no identifier is refused by name

> **Amended by ADR 10241** (`doc/questions/A2805`): "No host offers the fresh copy from the refusal yet" is
> no longer so (ADR 4219), and the offer is made beside a second refusal, `UpdateError::Recovered`.

Session 2434. Status: **implemented**. Context: review 2334, finding P01; `doc/questions/Q1223` and
the owner's answer `A1223` (option 1); ADR 1161 (`Protect`); ISO 32000-2 §7.5.6, §7.6.4.3.2
Algorithm 2 step (e), Table 15.

## Context

A file encrypted by the standard security handler at revision 2, 3 or 4 whose trailer states no
`/ID` opens: its producer and this reader both passed an empty first identifier to Algorithm 2 step
(e). §7.5.6's update writes Table 15's `/ID`, whose strings "shall have a minimum length of 16
bytes", and `write::identify` wrote a digest as the first one. The key is a hash of that string, so
the saved file opened for nobody. No conforming `/ID` keeps the key.

## Decision

- **Refused by name**: `pdf_syntax::write::UpdateError::UnstatedIdentifier`, raised by every
  incremental update (`incremental_update`, `_freeing`, `_extending`) into such a file once it has
  something to write; an update of nothing still returns the file as it was. The sentence names
  §7.6.4.3.2 step (e) and Table 15 and points to a copy written whole and encrypted afresh
  (`Protect`, revision 6, whose key reads no identifier).
- **Decided when the key is derived**: `Document::key_hashed_no_identifier` is set where the
  trailer gave no first identifier string, the handler is `Standard` and `/R` is 2, 3 or 4, and is
  carried to an earlier revision's view (`Document::as_of`). Revision 6 and the public-key handler
  read no identifier and are not refused.

## Consequences

The source file is untouched: the update returns an error, never bytes. Option 2 of Q1223 (writing
`/ID [<> <digest>]`) can replace the refusal later without changing its shape. No host offers the
fresh copy from the refusal yet; the sentence says where it is.
