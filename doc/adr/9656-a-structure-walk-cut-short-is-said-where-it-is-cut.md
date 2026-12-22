# 9656 — A structure walk cut short is said where it is cut

Status: accepted. Session 3196. Review 3172 finding V20. Clause: ISO 32000-2 §14.7.2, through ISO 19005-2 sections 6.7.3.4 and 6.7.4.

`Tree::walk` stops at 64 levels, at 2^20 items and at 65 536 children of one element, and answers `truncated`. The role
map row and the language row read its items and not that answer, so an element below the bound was judged by neither and
the report said nothing.

**The walk records the cut itself**, on the document's channel, rather than each caller checking: `model/structure-depth`,
`model/structure-items` and `model/structure-children`. Every report that walks the tree then says it. One walk records
one cut, the first, because what later cuts leave out follows from it or is said by the same sentence. `truncated` stays
for a caller that must refuse a partial order.

Reading one element's children (`identified_children_reading`) records nothing: its caller is told, and no report is
made from it.

Test: `pdf-archive`'s `interaction_document_rows::a_structure_tree_past_a_bound_is_not_fully_read`.
