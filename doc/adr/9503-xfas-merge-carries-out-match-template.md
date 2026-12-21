# 9503 — XFA's merge carries out `matchTemplate`

Session 3163. Status: **accepted**, built in `crates/xfa-form/src/merge.rs` (`Merge::find_direct`,
`Data::free_under_parent`, `MergeMode::MatchTemplate`). Supersedes ADR 7181's first section, which refused the mode.
Context: XFA 3.3 pages 172, 175, 185, 193, 199–203, 349 and 847; `doc/todo/78` section 4a. Tests: `xfa-form`
`merge::tests::match_template_binds_direct_matches_and_makes_the_rest`,
`match_template_shares_a_value_across_parent_subforms_only`,
`example_4_63_match_template_binds_the_first_set_and_names_the_second`.

## What the pages state

Page 172 has the root subform's `mergeMode` choose the method. Under `matchTemplate` "Only a direct match is allowed"
(page 175); where none is found "an appropriate data node is created and set to default content, ensuring that there
is always a direct match" (page 185); name matching "does not exclude data nodes which are already bound, providing
they are bound to fields or exclusion groups with parent subforms different from the current parent subform" (page
200); and re-normalisation "is not done in matchTemplate mode" (page 203). Reach through relational data needs a data
description (pages 199 and 988).

## Why 7181 refused it, and what changed

ADR 7181 found the first two rules fit the walk and refused the mode over the third: Example 4.63 shows a second set
of `section` subforms re-binding, by explicit reference and under the same parent, groups the first set bound, which
page 200's sentence (fields and exclusion groups, other parents) does not cover, and page 349 forbids (no instance is
dragged in for bound data). That disagreement is one place, not the whole form: every other binding the mode makes is
stated. So the stated rules are built, and the two places where the sentences part are declined by name, the merge
going on, as ADR 3917 does for every construction it does not carry out.

## Decision

1. **Direct matches alone.** A name is sought only in the data group the nearest container taking part in binding is
   bound to (page 193's transparency looked through). An instance past `min` is made only for a direct match, never on
   trial: its contents could match only inside a group it does not have.
2. **A node made where none matches**, a data group for a subform and a data value for a field, under that group; the
   field takes its template default (page 182). Past `min` nothing is made: an instance past the minimum is made for
   data (pages 341–344), and a node made for it would be data no document held.
3. **Re-binding across parents.** A field or exclusion group excludes only the data values bound under its own Form
   DOM parent. A subform whose direct match is bound already is **declined by name**, page 200 stating nothing of it.
4. **An explicit reference past `min` naming only data another container binds is declined by name**: page 349 and
   Example 4.63 disagree there. Where the data is bound by the same container's earlier instances, both agree the
   instance is not made, and nothing is said.
5. **A `global` field** binds its direct match, then its global value, then a made node — a reading: page 176 sends a
   global field outside the record when the normal rules fail.
6. **No re-normalisation**, whatever `adjustData` says (page 203). The data description stays unread and owed.

## Cost

No document of the corpus or of the fetched population states `matchTemplate`, so no page moves; the consumeData
path is unchanged but for one flag test per name match.
