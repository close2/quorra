# 9643 — A page is looked up in one walk of the tree

Status: accepted. Session 3193. Review 3167 finding F14. Clause: ISO 32000-2 §7.7.3.2, §7.8.3. Builds on ADR 1953.

## Context

`Pages::get` finds a page from the root of the page tree. ADR 1953 gave enumeration a walk of its own, `Pages::every`,
because a flat tree of *n* pages looked up one by one costs *n*²/2 node reads. The explicit-resources remedy looked its
page up for each form, pattern, appearance, name and Type 3 font, which is the same product in an ordinary long document.

## Decision

`EveryPage` reads the pages with that walk the first time one is asked for and answers every later lookup from them, so
a preparation that needs no page reads none. The remedy uses it, and so do the three other lookups in a loop: the
operators written as drawn, the marks relocated onto their own page, and the structure keys' greatest number, which
enumerates and takes `every` directly. The comparison of at most `MOST_PAGES_PROVED` pages keeps `get`.

Test: `reader_resources::the_page_tree_is_walked_once_however_many_forms_need_their_pages_resources`.
