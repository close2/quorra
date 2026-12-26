# 10356 — One object is not both places a document states its date

Status: accepted. Session 3357. Finding 3356-C01. Clauses: ISO 32000-2 §12.8.2.2.2 Table 257, §14.3.2, §14.3.3 Table 349,
§7.5.5 Table 15, §7.7.2 Table 29. Holds ADR 10342's decision 5 to the document as it now stands.

## Context

ADR 10342 permits an information dictionary or a metadata stream that says another date and nothing else, where the object is
that and nothing else. Which places an object is used in was asked of the signed revision and of what the update wrote. So an
update could write the new dictionary over the metadata stream's object and point the trailer there. The catalog did not
change and still named that object, which was no stream any more: every property of the packet was gone, and the person read
that the document had a new date. The other direction erased the dictionary.

## Decision

Where the current trailer's `/Info` and the current catalog's `/Metadata` name one object, neither is a date. One is a
dictionary and the other a stream, so the object is at most one of them and the other is lost.

Two objects that trade their numbers stay a date where each says what it said before: the comparison is of what the two places
name, not of the numbers.

## Consequences

Such a file is refused at every level. No honest writer gives both places one number.

Tests: `revision::tests::what_a_save_says_besides`, `one_written_over_the_other_erases_it` and
`two_that_trade_their_numbers_are_only_dated`.
