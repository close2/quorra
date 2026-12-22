# 9629 — An object's own syntax is read to its end, and the trailer's is read too

Status: accepted. Session 3192. Review 3172 findings V01, V02, V03, V04, V05, V06. Clauses: ISO 19005-2 sections
6.1.3, 6.1.6, 6.1.9 and 6.1.13; ISO 19005-4 sections 6.1.5, 6.1.8 and 6.1.12; ISO 32000-2 §7.3.4.3, §7.3.10, §7.5.5.

## Context

The hexadecimal rows lexed each object in a window of 64 KiB. A string the window cut was read as ended there, so a
conforming file failed wherever the cut fell after an odd digit. The `endobj` row looked back 512 bytes from the next
object, 4 096 from the end of the file, and said nothing where it found no keyword. Neither read the trailer.

## Decision

1. **One walk lexes each object to its `endobj` or its `stream`** (`object_syntax`), and both rows read it. A window
   that ends before the object does is doubled and lexed again, so an object costs at most twice its syntax and there
   is no bound left to say. An object's region ends at the next object *or cross-reference section*.
2. **An object's `endobj` is where its own syntax ends**; a stream's follows its data and `endstream`. An object of an
   earlier revision between two named ones is not taken for the one before it: the lexing stops at a second `obj`.
   Where a stream's data is not followed by the two keywords, the whole region is looked through backwards. An object
   with none is the reader's log's (`syntax/endobj-missing`), so nothing passes in silence and nothing is a cut.
   Where no `N G obj` header stands at the offset a damaged section gives, no syntax is read: those bytes are data.
3. **The rows about every value read each trailer the file states**, by section, placed as the file's. A
   cross-reference stream no section names is read with them, and its syntax and `endobj` as the object it is.
4. **`/ID` is resolved before its shape is read.** Table 15 asks for direct objects only beside `/Encrypt`. At part 4 a
   half shorter than sixteen bytes fails, by the same table; ISO 32000-1 states no length.
5. **A limit only a trailer is past is met by the rewrite.** The converter writes a trailer of its own and carries
   none of the source's private entries, so such a file is converted rather than refused (`decision.rs`).
6. **A catalog `/Version` that is no name fails**; a null one is no entry.

Not read: the dictionary of a hybrid file's `/XRefStm` stream where no section names it.

Tests: `pdf-archive`'s `file_structure_rows`: `a_long_hexadecimal_strings_digits_are_counted_whole`,
`an_objects_own_endobj_is_judged`, `a_classic_trailers_values_are_judged`,
`an_identifier_by_reference_is_an_identifier`, `a_short_identifier_fails_part_four_alone`,
`a_catalog_version_that_is_no_name_fails`,
`an_entry_placing_an_object_inside_a_streams_data_reads_no_strings_there`,
`a_cross_reference_stream_no_section_names_is_judged_as_an_object`; `pdf-archive-convert`'s
`a_limit_only_the_trailer_is_past_is_met_by_the_trailer_written`.
