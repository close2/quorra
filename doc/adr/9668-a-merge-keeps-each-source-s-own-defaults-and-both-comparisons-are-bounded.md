# 9668 — A merge keeps each source's own defaults, and two walks are bounded

Status: accepted. Session 3197. Review 3201 findings T23 and T24; review 3194 findings O04 and O05. Clauses: ISO 32000-2
§7.3.10, §8.11.2.3, §8.11.4.3, §12.3.2.4, §12.6.4.8, §12.7.3 (Table 224), §12.7.4.2, §12.7.4.3 (Table 228), §14.7.6.2. Amends ADRs
3970, 4266, 9622 and 9623.

## Decision: what a source does not state

A merged document has room for one value of an entry that speaks for the whole document. A source that states none has
still said something wherever the standard gives the absence a meaning.

- **`/DA` and `/Q` of the form.** Both are inheritable by a field (Table 228), so nothing has to be lost: the first form's
  are the merged form's, and a later form whose own differ has them written on each root field that states none. An absent
  `/Q` is 0. An absent `/DA` cannot be written, so a source without one is told that its fields now inherit another's.
  Where the first source has a form with no `/DA`, the merged form has none, and so ADR 4266's held document,
  `checkbox_no_appearance.pdf`, is drawn by the other readers as its source is.
- **`/Intent` of the optional content configuration.** Absent is `View` (Table 99). The first source with layers decides
  and any other that differs is told, whether or not it stated the entry. Table 99 gives `/ListMode`, `/Name` and
  `/Creator` no default, so silence on them says nothing.
- **`/URI`.** Without a `/Base` a partial URI is relative to the document's own location. A source that states no `/URI` is
  told where another's is kept. The other first-wins entries of the catalog say how a window opens, and a merged document
  opens as its first input did.

## Decision: a destination's name may be an object

`/Dest`, `/D` and `/S` are resolved before their type is asked, and the new name is written in the entry itself, since the
string's object may be named by something that is no destination.

## Decision: two bounds

- `same_value` remembers pairs of references. Two files that write equal arrays with the references on alternate levels
  never give it a pair, so it also counts, and past 65 536 values the two are not shown to be the same. The callers
  already treat that as a difference and report it.
- A class of `/C` counts once an element and a key once a class, and each shared array is read once. The report names 256
  descriptions and counts the rest.

Tests: `merge::each_source_s_fields_keep_the_defaults_they_inherited`, `a_source_silent_on_an_intent_has_said_view`,
`a_source_with_no_base_uri_is_told_of_the_one_kept`, `a_destination_named_through_a_reference_is_renamed_with_the_rest`,
`a_value_whose_references_never_meet_is_compared_to_a_bound`;
`redaction_leaves_no_trace::a_shared_class_is_named_once_an_element_and_a_long_list_is_counted`.
