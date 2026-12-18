# 8669 — A form without `/StructParents` of its own names no element through the enclosing stream's array

Session 3059. Status: **accepted**. Finding 2370-T11. Context: ISO 32000-2 §14.7.5.2, §14.7.5.4 Table 359; ADR 4685 (the parent tree is per stream).

`enter_stream_structure` kept the enclosing stream's parent-tree array in force inside a form XObject (or a stored appearance stream)
that states no `/StructParents`, and its comment called that §14.7.5.2's *first* method. The first method says the opposite of what
that reading does: the whole form is part of the enclosing sequence, and "[t]he form XObject shall not, in turn, contain any
marked-content sequences associated with this or other structure elements." An `/MCID` is unique "within its content stream", so a
form's `/MCID 0` looked up in the page's array answered with the page's element 0 — somebody else's `/Alt`, `/ActualText` and
`/Lang`, and the survey's "tagged" — for content that element never claimed.

**Decision.** A stream stating no (or a negative) `/StructParents` runs with the empty tree; its identifiers index nothing. The
enclosing sequence's element still covers the form, because that sequence stays open on the marked-content stack while the form
runs. Where the enclosing tree is already empty nothing is swapped, so an untagged document still pays one dictionary lookup.

**Test.** `navigation_suite`'s `marked_content_scope::a_form_without_a_tree_of_its_own_names_no_element_through_the_page_s`: the
form's `/MCID 0` gets no description; on main it got the page element's (seen to fail with the change reverted).
