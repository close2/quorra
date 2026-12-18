# 8581 — A value stated with qualifiers is the value it qualifies

Session 3047. Status: **accepted**. Rows: `metadata/xmp-packets-meet-the-xmp-data-model` (ISO 19005-2
section 6.6.2.1), `metadata/properties-use-known-schemas` (section 6.6.2.3.1). Context: ISO 16684-1
sections 6.2, 6.4 and 7.8; ADR 7110 (Part 1 read as ISO 16684-1's text, cited by section);
`doc/todo/72` §4.

## Context

Ranked over the veraPDF corpus under `as-shown` and `as-if-printed`, the largest `not-built-yet` group no
ADR argues was `metadata/xmp-packets-meet-the-xmp-data-model` at 2b: `6-6-2-3-1-t07-fail-j` and
`-pass-j`, refused under both profiles with `NO_FACE` (the write mode's four are ADR 8487's). A
veraPDF *pass* witness refused was a disagreement to take back to the clause, not a remedy to build.

Both files state `xmp:Identifier` as an array whose items are descriptions holding `rdf:value` and
`xmpidq:Scheme`. ISO 16684-1 section 6.4 attaches a qualifier "without changing the form of that
value", and section 7.8 serialises a value with qualifiers other than `xml:lang` that way: `rdf:value`
carries the value and its siblings are the qualifiers. `pdf_model::xmp` reads the description as a
structure with an `rdf:value` field, and the data-model row held that field to section 6.2's rule
keeping the RDF namespace from fields, so a conforming packet was replaced and its original owed an
appended page that no face could set.

## Decision

The reading is fixed in `pdf_archive`, where the rows judge, not in the reader the viewer uses:
`unqualified` takes a structure holding `rdf:value` as the value `rdf:value` holds. The data-model row
judges that value, holds the qualifiers beside it to the name rules section 6.2 states for qualifiers
(a namespace, not RDF's or XML's save `rdf:type`) and to section 6.4's unique names, and compares array
items by their unqualified form. The predefined-schema row (`Shape::accepts`, its scalars, a
structured type's fields, a language alternative's items, an extension description's items) reads the
same value, so a qualified text is text wherever a type is asked. An `rdf:value` stated as a property
directly under a top-level description is still a property in the RDF namespace and still reported.

## Consequences

- `-pass-j` is a conforming source, as veraPDF says; `-fail-j` fails 6.6.2.3.1 alone (an `rdf:Seq`
  where the 2005 basic schema gives an unordered array, veraPDF agreeing) and converts under both
  profiles by removing `xmp:Identifier` at `metadata-property`. All four outputs pass veraPDF 2b. The
  veraPDF corpus census moves only these two files; the real producers' census is unchanged.
- Tests: the data-model unit test's qualified cases (an array of qualified and bare texts, a qualifier
  in the RDF namespace, a qualified text beside a structure), a qualified `xmpDM:logComment` meeting
  its schema, and `tests/archive/qualified_values.rs`; each fails on the old source.
- Left: the qualifiers' own values stay unread by `pdf_model::xmp`'s `Value` reading, which drops every
  qualifier but `xml:lang`, as its module says.
