# 7864 — A role-map type two sources map differently is renamed for the later one

Session 2957, an audit round (review 2370, finding T08). Status: **accepted and built**, superseding
the `/RoleMap` reading of ADR 0834 (`Carry::read_role_map` in
`crates/pdf-transform/src/structure/reconcile.rs`, the `/S` arm of `Carry::element` in
`structure/write.rs`; the test `a_role_map_the_sources_disagree_on_is_renamed_for_the_second` in
`crates/pdf-transform/tests/merge.rs`).

## The question

Merging two tagged documents that map one `/RoleMap` key differently kept the first source's
mapping and warned, on §14.7.3 NOTE 1's "approximate analogy between types". The second source's
elements of that type were then read as the first source's: headings as paragraphs.

## Reading

§14.7.3: "A structure type shall always be mapped to its corresponding name in the role map, if
there is one". NOTE 1 says how near a custom type is to its target; it does not license reading one
document's type through another document's analogy. The rename `/ClassMap` already gets (ADR 0834)
is available on the same condition: in the default namespace the only things naming a structure
type are an element's `/S` and the role map's keys and values, a closed set.

## Decision

For each later source, a key the merged map already holds with another value is renamed by
`merge::free_key` (`Heading (2)`), the source's map values naming a renamed key are rewritten, and
that is repeated until nothing more changes, so a key whose value names a renamed type is renamed
too. Each carried element of that source with no `/NS` has its `/S` rewritten; an element with `/NS`
reads its namespace's `/RoleMapNS`, which nothing renamed. Each rename is a warning by name.

## Cost

A renamed type's name in the output is not its producer's. An element type a source uses without a
role-map entry could in principle share the chosen name; `free_key`'s suffix makes that unlikely and
it is not checked.
