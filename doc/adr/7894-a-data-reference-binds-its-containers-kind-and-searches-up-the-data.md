# 7894 — A data reference binds its container's kind, and an unqualified one searches up the data

Session 2961. Status: **accepted and built** (`xfa_form::merge`: `find`'s `dataRef` branch,
`reference`, `resolve`, `create`, `Data::unqualified_start` and `Data::climb`; seven tests in
`merge::tests`, named below). Answers `doc/reviews/2374-xfa-layout-audit` findings L01, L02 and
L03. XFA 3.3 is quoted inline here, as everywhere outside ISO 32000.

## The kind (L01)

Page 199 lets the referencing node bind "to any data node of the appropriate type", and page 200
says a data reference "can also bind a data group to a subform". `find` took the first node the
expression named, of either kind: a field bound a data group and carried no value, and a subform
bound a data value whose children then matched against the scopes above it. The named nodes are
now filtered to the container's kind (`binds_a_group`, the same test a name match makes). Where
the expression names nodes and none is of that kind, the container is declined by name. Page 199
makes a node "if there is no data node matching the expression", but a node made beside a
same-named one of the other kind takes an index among them, and the page does not say which a
later `[n]` would count; declining is the reading that guesses nothing. Tests:
`a_field_reference_to_a_data_group_does_not_bind_it`, `a_subform_reference_to_a_data_value_does_not_bind_it`,
`a_reference_of_both_kinds_binds_its_containers_kind`.

## The unqualified search (L02)

Page 114: "Unqualified references search for matching nodes in the following order: 1. Children
of the container 2. The container and siblings of the container 3. The parent of the container
and siblings of the parent", repeated "recursively up to the root", and the reference "fails if it
finds a match for the first term in the expression but fails to find a match for some subsequent
term". A bare name was read as `$.`, which page 114 says "escapes scope-matching". Each step of the
order is the children of one more ancestor, so `Data::unqualified_start` answers the nearest of
the scope and its ancestors, up to `xfa:data`, with a child named as the first term; the steps are
followed from there as for `$.`, and where the first term is found nowhere the scope is the start,
so page 199's creation puts the node under the container's data, as before. A later absent term
is made under the node the search found. Index inferral (pages 115–118) is not part of this.
Tests: `an_unqualified_data_reference_searches_the_scopes_siblings`,
`an_unqualified_reference_makes_its_absent_tail_where_its_head_was_found`.

Page 103 makes `parent` a property of every object that goes "back up the tree one level", in any
DOM: it climbs in the resolution and before the first node a creation makes, is declined after
it, and climbing above `xfa:data` is declined as outside the data this merge reads. `$record`,
`$data` and their long forms alone name the record and `xfa:data` themselves rather than being
refused as grammar not followed. Tests: `page_103_parent_climbs_one_level`,
`a_bare_record_reference_names_the_record`.

## The declines (L03)

The two constructions the finding names were built after it was filed: page 199's creation (a
reference naming an absent node makes it and its ancestors) and page 202's step 3 (attributes
matched), both ADR 7437. What remained silent or misnamed is now declined by name: a `bind
match="dataRef"` with no `ref` (`a_data_reference_with_no_ref_is_declined`; it was declined as SOM
grammar not followed), and a relative reference under no bound data group, which the root
subform's binding to the record (page 182) leaves no way to reach, answered by name rather than
as an empty resolution.
