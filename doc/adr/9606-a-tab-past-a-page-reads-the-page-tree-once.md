# 9606 — A Tab past a page's edge reads the page tree once

Status: accepted. Session 3188. Amends ADR 9440. Answers review 3185's L02. Clause: ISO 32000-2 §12.5.1.
Code: `next_page_with_a_stop` in `crates/viewer-core/src/viewer/editing.rs`, `tab_order::has_stop`.

## Context

ADR 9440 sends Tab past a page's last stop on to the next page that has one. Each page was asked for by its
index, twice, and a page asked for by index is found from the root of the tree. Over a flat tree that is
quadratic: a form on page one of a long document read the tree once for every page at every press, on the thread
that answers the window. Each page's annotations were also put in tab order only to ask whether there were any.

## Decision

1. **The neighbouring page is asked for alone**, since a form's next page is where most walks end.
2. **Past it, every page comes from one walk of the tree** (`Pages::every`), and the search goes through them.
3. **A page is asked whether it has a stop** (`tab_order::has_stop`) without ordering what it holds.
4. **The proof is a count.** `Pages::nodes_visited` says how many nodes `get` and `every` have visited in a
   document, and the test bounds it by the page count. A clock would say what the machine was doing.

## Consequences

A press at the edge of the only page with a stop still looks at every page's annotations, because the answer
depends on all of them: linear in what the file holds, with no bound of its own. The walk holds every page's
dictionary while it searches. A duplicate annotation is found in a set rather than by comparing each with all.
