# 9391 — A refused role map offers the standard types each type could map to

Status: accepted. Session 3149. A follow-on to ADR 9367 and ADR 1990 section 6. Clauses: ISO 19005-2 section
6.7.3.4 (paraphrased: every non-standard structure type maps, through the role map, to a standard one); ISO 32000-1
sections 14.8.4 and 14.8.4.2; ISO 32000-2 §14.7.2 Table 355.

## Context

ADR 9367 left two things. `doc/pdf-a-conversion-limits.md` section 5.1 step 3 makes the unmapped type an Ask that
lists each type "with the elements that use it and the standard types it could map to"; the report named the types
and not the second half. And `roles::entries` refused the whole `supply` at an element stating no `/S`, where the
validator passes that element over.

## Decision

**The offer is what the standard narrows, and nothing it does not.** Which standard type a producer's `Chapter` means
is the producer's, so the list is never a choice. Section 6.7.3.4 names ISO 32000-1's clause, so every type of its
Tables 333 to 340 could be named: forty-nine, written out in `roles.rs` because `pdf_model` places the types both
namespaces define by ISO 32000-2's subclauses (`Caption` and `Div` are grouping elements in ISO 32000-1's Table 333
and not in ISO 32000-2's). One sentence of that clause narrows it, and is a `shall`: section 14.8.4.2, "Grouping elements
shall be used solely to group other structure elements; they are not directly associated with content items." So
where an element ending at the type holds a marked-content sequence or an object reference directly, the twelve
grouping types are left out, and the report says why. The descriptions of Tables 336 and 337 (an `L`'s children
"should be" `LI`s) are *should*s about where a type sits, not what a type is; reading a type from its parent would be
the guess step 3 refuses, so they narrow nothing.

Beside the list, two facts, each named as a fact: a standard type whose name has the same letters in other case
(`Lbody` beside `LBody`; §7.3.5 makes them two names, so the file's is not that type), and the entry the
`pdf-2.0-types` preset gives where the operator has not named the preset (`doc/questions/A2218`). The rendered report
gives each type a second line, `could map to …`; the JSON entry carries `could_map_to`, `holds_content`,
`same_letters_as` and `preset_maps_to`.

**An element stating no `/S` is passed over by the supply, as the validator passes it over.** Table 355 makes `/S`
required, and an element without one states no structure type, so section 6.7.3.4, which is about mapping a type, has
nothing of it to map, and no role-map entry could answer it: there is no name to key one by. The validator's reading
is the right one; refusing every entry the operator's table answers for the rest of the tree because of an element
the requirement does not reach loses a conformance the operator asked for. The missing `/S` stays Table 355's own
requirement. The check is made before the namespace one, so an element stating `/NS` and no `/S` is passed over too.

## Consequences

- Tests: `tests/archive.rs`'s `the_role_map_refusal_offers_the_standard_types_each_type_could_map_to`, and
  `an_element_stating_no_type_does_not_stop_the_role_map_the_operator_supplied`, which fails with the old `?`
  (the row refused); `roles.rs`'s `the_offered_list_is_iso_32000_1s_own` holds the forty-nine to `pdf_model`'s PDF 1.7
  vocabulary.
- No profile, decision or output moves where every element states a type.
