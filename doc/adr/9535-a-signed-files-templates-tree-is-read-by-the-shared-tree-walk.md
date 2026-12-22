# 9535 — A signed file's `/Templates` tree is read by the shared tree walk

Session 3176. Status: **accepted** and **built**. Context: ISO 32000-2 §7.9.6, §12.7.7; review 3170's
C05; ADRs 4395, 5689, 6214. Code: `crates/pdf-signature/src/revision.rs` (`templates`). Tests: that
module's `a_templates_tree_that_names_itself_twice_is_entered_once` and
`a_templates_tree_past_the_walks_depth_is_a_cut_of_the_open_document`.

## Context

The comparison of a signed revision with the file reads the pages §12.7.7's `/Templates` names. It had
a name tree reader of its own, bounded by a depth of 64 and by 256 pages found. A node that lists itself
twice under `/Kids` and states no `/Names` finds no page, so the second bound never fired and the first
admits 2^64 visits: a file of a kilobyte held the thread for ever.

## Decision

`templates` reads the tree through `pdf_syntax::tree::name_entries_within`, the walk every other name
tree is read with. It enters each node once, charges each before resolving it, and names the bound it
stops at. One reading of §7.9.6 is left in the tree, and the crate's own depth constant is deleted.

**The cut is recorded on the document the host holds.** The comparison opens the signed revision as a
document of its own and nobody outside sees that document's cuts, so `templates` is given both and
records on the current one.

## Consequences

`MAX_TEMPLATES` (256) now counts the entries read rather than the pages with content among them, and a
tree of more is a named cut where it was silent. A page beyond it is still compared against nothing and
so refused, which is the direction this module always takes.
