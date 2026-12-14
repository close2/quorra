# 7181 — An XFA merge that reads its merge mode and its config's mapping rules

Session 2872. Status: **accepted**, built in `crates/xfa-form/src/merge.rs` (`MergeMode`, `MergeOptions`,
`MergeError::MergeMode`, `FormDom::merge`'s third argument) and `crates/pdf-model/src/xfa.rs` (`merged_stream`,
`merged_packets`). Context: review 2318 finding X05; ADR 3917 (what the merge does not do is declined out loud); XFA 3.3
pages 172, 175, 182, 185, 200, 508–509, 531, 847 and 991.

## `matchTemplate` is refused, not declined

Page 172 has the root subform's `mergeMode` choose the algorithm, `consumeData` being the default; page 847 lists
`matchTemplate` as its only other value and page 991 has the attribute ignored on any other subform. The merge read
neither, so a form asking for `matchTemplate` was bound by `consumeData`'s rules with nothing said.

Its rules were read against the merge's construction: only direct matches (page 175), a data node made with default
content where none matches directly (page 185), a data node bound again under a different parent subform (page 200),
and reach through relational data by a data description (pages 199 and 988). The first two fit the walk. The third is
stated for fields and exclusion groups, while Example 4.63 shows subforms re-binding data groups under one parent,
which the sentence does not cover; building it would rest on an inference from a figure. The fourth needs the data
description, which nothing here reads. So the mode is not built.

It is **refused** (`MergeError::MergeMode`) where the indirect-instance construction is **declined** and the merge goes
on, and the difference is the reach: an indirect instance is one place in the form, and the rest of the Form DOM is
still `consumeData`'s correct answer, whereas `mergeMode` changes every automatic binding in the form, so no node a
`consumeData` walk binds is known to stand. A value page 847 does not list is refused the same way, by its text,
rather than read as either.

## The config's mapping rules are declined under `config`

`Config::unfollowed` already named the extended mapping rules the static half does not carry out. The merge now
receives the same sentence and records it in `FormDom::declined` under the container name `config`, the merge going
ahead over the data as loaded: the `record`, `startNode` and `range` rules change which data group is the record
(page 531), and the `transform` rules change data names. `Declined::reason` became a `String` to carry it.

## Several data groups are not several records

The finding's third part — several records under `xfa:data`, only the first bound — does not hold as a defect: page
531 has the data loader take the first data group as the document's one record unless the config's `record` element
says otherwise, and that case is the previous section's. A test pins it.
