# 7285 — XFA's merge names the sibling match

Session 2885. Status: **accepted**, built in `crates/xfa-form/src/merge.rs` (`Matched::Sibling`, `Merge::find`).
Closes the sibling-match item of `doc/todo/78` section 4a and of ADR 7261's left list. Context: XFA 3.3 pages 183–188,
206–208 and 236; ADRs 3917, 7261. Tests: `xfa-form` `merge::tests::example_4_54_binds_by_sibling_match`,
`an_ancestor_match_outranks_a_sibling_match`, `a_nearer_sibling_match_outranks_a_farther_one`.

## What the pages state

Page 185 ranks a form node's matches: a direct match first; then a scope match through direct ancestors only, the
ancestor match, which matches index numbers as a direct match does; and only where no ancestor match is found, a scope
match through siblings of ancestors, the sibling match. Within the ancestor matches, and separately within the sibling
matches, the one that ascends through fewer generations wins. The page draws the two by what changed: an ancestor match
covers a portion of the template enclosed in a new subform, a sibling match a portion of the data enclosed in a new data
group. Example 4.54 (pages 187–188) is the second: `first` and `last` sit in the record beside an `address` data group
that the template's `address` subform binds, and with no ancestor match possible they sibling-match the fields inside
`address`. The re-normalization examples (pages 206–208) say the same from the data's side: sibling matching binds a
data group and its peer data value to a subform and a field inside it; ancestor matching binds a data value to a field
inside a lower subform with no group. Page 236 restates the order: direct, then ancestor, then sibling.

## What the merge already did, and what it now says

`Merge::find` searched the data groups bound by the parent and its ancestors, nearest first. The nearest of them is
the direct match's scope where the parent (looking through transparent containers) is bound, and the ancestor match's
where only unbound containers stand between. Every farther scope has a bound data group between the field and it, so a
name found there is a peer of that group or of one of its ancestors: a sibling match. The scopes in that order are
therefore page 185's order already, and Example 4.54 bound as the pages draw it; what was wrong was the name, every
farther match being called `Ancestor`.

## Decision

1. **`Matched::Sibling`** names a match in any scope past the nearest bound one; `Matched::Ancestor` keeps the nearest,
   where it is not the direct match's. The search and its order are unchanged.
2. **The trial instance of ADR 7261 is unchanged.** A trial instance is unbound, so its contents' first scope is the
   parent's nearest bound group (an ancestor match, Example 9.9) and the farther ones sibling matches; either kind of
   match that takes a free data node keeps the trial, the indirect matches of page 346 being of both kinds. Every node it
   makes still counts against `MAX_FORM_NODES`.
3. **Re-normalization (page 203 and its examples) is not built**: it rewrites the Data DOM after the merge, which no
   reader of the Form DOM here needs, and the Form DOM now carries the kind of match it would have to rearrange.

## Cost

None in the work: the same scopes are searched in the same order and one comparison picks the label. Measured with
`examples/xfa_merge_cost` before and after, release builds, over the 57 XFA documents of `doc/todo/78` section 1, the
least of two runs each, on a machine shared with three other lanes: the merge alone has a median of 0.100 ms before
and 0.105 ms after over the 50 with a `datasets` packet, and the slowest, `xfa_bug1722030_1`, 5.8 ms before and 5.5 ms
after — noise either way. No Form DOM's node or bound count changed.
