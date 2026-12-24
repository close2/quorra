# 9917 — An edit of a page is of one listing of it

Status: accepted, 2026-12-23; the built parts are `pdf-model`'s `page_tree_edit.rs` (`slot_of`) and
`pdf-transform`'s `update.rs` (`delete_page`, `replace_page`, `insert_pages`).
Context: ADRs 6110, 9801; review 3254, finding C02.

## The question

ISO 32000-2 §7.7.3.3 says "A page tree shall not contain multiple indirect references to the same page
object." Files break the rule, and this reader shows a page for each reference. The page edits found
their place by the object's number, so each took the first reference whichever page was asked for.
Deleting one of two such pages also freed the object, so the other page went with it, and the report
counted one page deleted.

## Decision

1. **An edit names a page by its position, and the position picks the reference.** The page's rank among
   the pages that show the object is its rank among the parent's references to it.
2. **The object is freed only with its last reference.** While another reference remains, the object,
   its structure and everything that names it stay, and the report says that the page is listed more
   than once.
3. **Where another node lists the object too, the edit is refused by name.** The page states one
   `/Parent`, so nothing says which node's `/Kids` and `/Count` belong to the page asked for. A parent
   that is itself listed twice is the same case.

## What was not chosen

Refusing every shared page. The common shape, two references in one `/Kids`, has one right answer, and
the person asked for one page of two.

Finding the node by the walk instead of by `/Parent`. It would serve the third case, and it is a second
way of reading ancestry beside the one every writer here uses; no file seen has asked for it.

## Consequences

An edit reads the document's page list once more. A file that lists no page twice is written as before.
