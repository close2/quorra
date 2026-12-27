# 10390 — The names of a removed encoding go in beside what was read

Status: accepted, 2026-12-26. ISO 32000-2 §9.10.2, §9.10.3; ISO 19005-2 section 6.2.11.6. Code: `for_a_removed_encoding` in
`crates/pdf-archive-convert/src/to_unicode.rs`, `to_unicode/added.rs`. Tests: `archive/characters_of_a_given_encoding.rs`. Amends ADR 10302; mends
`3365-C01`.

## Context

An `/Encoding` that a conversion takes from a font names characters, and a `/ToUnicode` keeps them (ADR 10302). None was written in two cases: where this
reader had not read the font's own map whole, and where one count of that map could not be written again. The names were then lost and nothing said so.
One entry that no page showed was enough.

## Decision

- **An entry that could not be read** costs what its own row asks, `font-maps-as-read`. The map written holds what was read, and the names.
- **A count that cannot be written, for a code no page shows**, costs nothing.
- **A map with more in it than this reader reads**, past its bound on entries or on the depth of a chain, stays the producer's. The names go in as entries
  directly after its codespace, so that an entry of the same map this reader did not come to still answers last. An entry of a map the first is based on
  does not: Table 118's `/UseCMap` has the map in hand answer before its base. So the maps past the depth are read too, as far as 256 times that depth, and
  where one of them states a character for a code, that character is the entry written and not the encoding's name. Past that the route refuses. A count for a shown code that can be written no other way
  is kept the same way.
- What is written is read back, and each code must read as it did. Where neither map does, the route refuses by name and the next route is asked.

## Consequences

Taking an encoding away has no loss of its own, so no profile changes. `map_beside`, for an encoding given, is as it was.
