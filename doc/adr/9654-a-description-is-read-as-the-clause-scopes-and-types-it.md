# 9654 — A description is read as the clause scopes and types it

Status: accepted. Session 3196. Review 3172 findings V12, V13, V14 and V16. Clause: ISO 19005-2 sections 6.6.2.3.1 to 6.6.2.3.3.

Four readings of an extension schema were looser, or stricter, than the clause.

**A stream's own description comes before the one it inherits** (V12). Section 6.6.2.3.2 lets a stream extend or replace
what the catalog's packet describes. The readers put the catalog's first and took the first match, so a replacement
failed the stream that made it. One constructor, `Described::by`, now builds the order for all four readers.

**A custom type is the one of the schema whose property names it** (V13). Table 4 has it defined within that schema.
Types were found by name over every schema in sight, so two schemas each defining `Part` were read by whichever stood
first. A type's own fields look their types up in the same schema. Where the schema defines none of the name, the row
on undefined types reports that, and any other schema's type is still taken so that one fault is not found twice.

**A described value is held to its type and not only to its shape** (V14). `Integer` with `twelve` passed. The lexical
forms are the ones a predefined property of the type is held to, `TechNote 0010` A020 included: a `Rational`, a `URI`
and the rest admit any string. A language alternative's items name their language. A choice is read as its own type.
The converter's restatements of a predefined value (`true` as `True`) apply to a described one with no code of theirs.

**A description's lists are ordered arrays** (V16). Tables 3 and 5 type `property`, `valueType` and `field` so. A bag
was read as one, and a text was read as an empty list, so a schema describing nothing passed. The converter restates a
bag as the ordered array in the order it is written in (`xmp::field_bag_as_seq`), as ADR 5941 restates the container
the other way. Any other value holds no description, and the description goes by the discard that already asks.

What stays looser: a custom type's fields, and a predefined structure's, are held to their names and not to their types
(ADR 2295).

Tests: `pdf-archive`'s `table::metadata::tests`: `a_streams_own_description_replaces_the_one_it_inherits`,
`a_custom_type_is_the_one_of_the_schema_describing_the_property`,
`a_described_property_is_held_to_its_types_lexical_form`, `a_descriptions_list_is_an_ordered_array`;
`pdf-archive-convert`'s `archive_described_metadata`; `pdf-model`'s
`xmp::tests::a_fields_bag_is_renamed_and_a_bag_inside_its_items_is_not`.
