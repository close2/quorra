# 9727 — A resource category is resolved before it is added to

Status: accepted. Session 3220. Review 3211 finding I04. Clauses: ISO 32000-2 §12.7.4.3, §7.3.10, §7.8.3's Table 34.

## Context

A constructed or regenerated appearance adds to a resource category it was given: `/DR`'s fonts to the stream's own, a
stand-in font to `/Font`, an icon to `/XObject`, an opacity state to `/ExtGState`. Each site asked the entry as written
for a dictionary. Written as a reference, which producers do for `/Font` as a matter of course, it answered none, so the
site started from an empty category and wrote that. The stream's own fonts went, and text outside the `/Tx` region with
them, on the screen and in the file a save wrote; and the file was logged as malformed for a legal reference.

§12.7.4.3 says a name both dictionaries give "shall be left intact, not replaced with the corresponding value from the
DR dictionary", and §7.3.10 that a reference stands for its object.

## Decision

1. **One reader of a category to be added to**, `resource_category`, resolves the entry; every such site uses it. What
   resolves to nothing is absent, and only what resolves to another type is logged.
2. **`/DR` and the stream's `/Resources` are merged after both are resolved**, by the resource's name.
3. **A category only `/DR` has is taken as it is written.** A reference stays one, so a form of many fields does not
   carry a copy of `/DR`'s font table in each stream.

`variable_text::in_one_file` is unchanged: it looks for faces of this machine, which `with_stand_in_font` puts in a
direct category, and a category that is still a reference holds only the document's fonts. `pdf-transform`'s redaction
already writes a category direct before it adds a name to it.

Tests: `pdf-model`'s `variable_text_resource_categories`: `a_streams_referenced_font_category_keeps_its_fonts`,
`a_streams_referenced_font_category_wins_a_shared_name`, `the_default_resources_referenced_font_category_is_added`.
