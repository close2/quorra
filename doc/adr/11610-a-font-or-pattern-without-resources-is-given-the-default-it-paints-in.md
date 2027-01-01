# 11610 — A font or pattern without resources is given the default it paints in

Status: accepted, 2027-01-01. Built in `rewrite.rs` (`DefaultSites::lent`) and `page_colours.rs`.
Extends ADR 10509. Clauses: ISO 32000-2 §§7.8.3, 8.6.5.6 and 9.6.4; ISO 19005-2 section 6.2.4.3. Tests:
`tests/archive/defaults_of_lent_resources.rs`.

## The problem

The Isartor and veraPDF suites hold a Type 3 font with no `/Resources` whose glyphs paint in `DeviceCMYK`. This converter wrote a
`/DefaultCMYK` into the page and its own output failed the row it had answered, so the page became a picture.

The glyph procedure reads the page's resources (§9.6.4), so the page's default does decide what is seen. ISO 19005 asks
the default in the dictionary explicitly associated with the stream (the PDF Association's TechNote 0010, A028), and a form without one already
was given its own for that reason. A Type 3 font and a tiling pattern were noted and passed over.

## Decision

A font or a pattern that states no `/Resources`, and whose streams name no resource, is given a dictionary holding the
default colour spaces of the page it is drawn on. Nothing it draws changes: the same default applied before.

Where it is drawn on two pages whose defaults differ, one dictionary would recolour one of them, and where a stream names
a resource, a dictionary of its own would hide the page's. Neither is given one, and the row keeps its failure.
