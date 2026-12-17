# 8310 — A page writing its resources in its own dictionary is given its copy of a form there

Session 3013. Status: **accepted, built**. Widens ADR 2523 section 2 (`doc/todo/72` section 2,
item 5's "a form reached from pages whose resources differ"). Context: ADRs 0255, 2500, 2523,
0947. Clauses: ISO 32000-2 §7.8.3, §7.7.3.4; ISO 19005-2 and ISO 19005-4 section 6.2.2.

## The question

ADR 2500 named the remedy for a form that states no `/Resources` and is reached from pages whose
dictionaries differ: a copy per page. ADR 2523 built it for a page that names its resources as
an object `R`. The `XObject` table in `R` is made to name the copy, and the copy states `R`.
The todo still listed the remedy as owed. What `assign` still refused was the other two places a
page's dictionary can be: written in the page dictionary itself, or inherited from the page tree.

## Decision

1. **A page writing its resources in its own dictionary** is given the copy there. `assign`
   already writes such a dictionary as one shared object per distinct content (`share`). The copy
   states that object, and `Edit::Retarget` now carries a `Place`. `Place::OwnResources` retargets
   the page's own direct `/XObject` table, and `Place::Itself` retargets a resources object as
   before. Two pages with equal dictionaries share one object, and so share one copy, and each
   page's table is edited (`retargeted`, so each holder is edited once). Where every page agrees,
   the one form is kept, as before.
2. Conditions are ADR 2523's: the form is reached through the page's table only
   (`through_page_table`), and that table is a direct dictionary naming the form. A page's
   direct dictionary is no other stream's `/Resources`, so ADR 2523's third condition is met by
   construction.
3. **A dictionary inherited from the page tree keeps the refusal.** It is every page's beneath
   that node, and `supply` gives a page that misses a name its own copy of it, which would still
   name the original form. The sentence says so.
4. The bounds are ADR 2523's (`MAX_FORM_COPIES` 256, `MAX_COPIED_BYTES` 32 MiB), counted once per
   copy and not per page that shares one.

## Consequences

No content stream byte changes. The proof is the drawing:
`reader_resources::a_form_reached_from_pages_writing_different_resources_in_their_own_dictionaries_is_copied`
draws three pages, two with equal dictionaries, before and after at both targets. The marks
agree page by page, the pages differ from each other, and equal dictionaries name one copy.
The census found no document refused at this sentence before or after (the round's record).
