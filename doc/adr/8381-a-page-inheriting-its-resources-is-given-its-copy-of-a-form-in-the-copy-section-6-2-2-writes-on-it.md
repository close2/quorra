# 8381 — A page inheriting its resources is given its copy of a form in the copy section 6.2.2 writes on it

Session 3022. Status: **accepted, built**. Widens ADR 8310 (its decision 3) and ADR 2523 section 2
(`doc/todo/72` section 2, item 5's "a form reached from pages inheriting differing dictionaries").
Context: ADRs 0255, 2500, 2523, 2602, 8310. Clauses: ISO 32000-2 §7.7.3.4, §7.8.3, §8.10.2;
ISO 19005-2 and ISO 19005-4 section 6.2.2, as `TechNote 0010` A003 reads *explicitly associated*.

## The question

A form stating no `/Resources` is read against the resources of the page it is drawn on (§7.8.3).
Where pages whose dictionaries differ reach one form, ADR 2523 and ADR 8310 give each distinct
dictionary its copy of the form, and that dictionary's `XObject` table names the copy. ADR 8310
kept the refusal for a page that inherits a dictionary written directly in a page tree node: the
node's dictionary is every page's beneath it.

## The reading

§7.7.3.4: a page's resources are "found by searching the Page object and then each Pages object
encountered by following Parent links", and "When the first Resources dictionary is found the
search shall be stopped and that Resources dictionary shall be used in its entirety". A copy
of that dictionary written on the page is therefore the dictionary every name already resolved
through. The clause does not require the copy; ISO 19005 section 6.2.2 does. `TechNote 0010` A003
reads an inherited dictionary as not *explicitly associated*, so `sites::page_resources` already
writes, on every page whose content names a resource, its own copy of what it inherits (ADR 2602).

## Decision

1. **The form's copy is named in the page's copy.** `sites::page_resources` is now prepared before
   `reader_resources::assign` and handed to it. Suppose a page reaching the form inherits a direct
   dictionary, and the plan writes that very dictionary on the page. Then the page is a holder in
   ADR 8310's sense: `Place::OwnResources` on the page, whose `/Resources` the rewrite has just
   written (`attach_page_resources` runs before `give_reader_resources`). The copy states the
   object `share` wrote for that dictionary. Equal dictionaries share one copy, as before.
2. **The node's own dictionary is not edited.** No page that reaches the form reads it after the
   conversion, so editing it would change bytes no reader consults. Inheritance is not flattened
   onto any page the plan did not already give its copy.
3. **The refusal stays** where the plan writes no copy on the page: `PAGES_DIFFER`'s sentence says so.
4. The bounds are ADR 2523's and ADR 2602's, unchanged.

## Consequences

No content stream byte changes. `reader_resources::a_form_reached_from_pages_inheriting_different_resources_from_the_page_tree_is_copied`
draws three pages before and after, at both targets. The first page writes its dictionary itself,
and two pages inherit from nodes of their own. Each page marks where it marked before, the three
forms differ, and each node still names the original. The census is in the round's record.
