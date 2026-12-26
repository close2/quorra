# 9797 — The objects of a store are every object its values are written in

> **Amended by ADR 10343**: a developer extension declared with the store is part of adding it, where the catalog's `/Extensions` only gains entries.

Status: accepted. Session 3231. Review 3223 finding T10. Clauses: ISO 32000-2 §7.3.10, §12.8.2.2.2 Table 257, §12.8.4.3,
§12.8.4.4, §12.8.5.3. Extends ADRs 1049 and 2996.

## Context

Table 257 disregards an update that holds "only the data necessary to add DSS's". The comparison listed what a store
names one reference deep: the store, the members of its arrays, each signature's dictionary. A value that is an object
of its own was resolved and its number not kept: the dictionary at `/VRI`, an array, a time-stamp token at `/TS`. An
object that is no dictionary was refused before the list was asked. §12.8.4.3's own example writes `/VRI 102 0 R`, so a
certification with a store written as the standard writes it could not be ranked at any level.

## Decision

- What each value of the store **names** is taken on the way down, as well as what it holds. So is what a stream of the
  store names for its `/Length`, `/Filter` and `/DecodeParms`.
- The list is asked before the object is asked to be a dictionary. An object that reads as null is none of it.
- The guard is unchanged: an object the signed revision reaches by any way but its own store is not carved out.
- **A developer extension declared beside the store is a change.** Writers for PDF 1.7 add `/Extensions` to the catalog
  with the store. §7.12.1 calls the key optional, and Table 257 says "only the data necessary", so the update holds
  something besides, and stays unranked. Taking a further catalog key would be this reader's opinion of what is
  harmless. An erratum, or a clause that requires the declaration, reopens this.

## Consequences

An update in the shape of §12.8.4.3's Example 1 is disregarded at every level. An update that packs these objects into an
object stream is still unranked, because the object stream itself has no kind yet; that was so before.

Tests: `revision::tests::what_a_change_was`, the two that name a store.
