# 10326 — A copy states a page tree over the pages found

Status: accepted, 2026-12-26. ISO 32000-2 §7.7.3.1, §7.7.3.2, §7.7.3.4, §7.5.5; `CLAUDE.md`'s authoring line; the owner's
`doc/questions/A2805`. Amends ADR 10241 on `/Root`. Code: `crates/pdf-model/src/view/writing/found_pages.rs`,
`refusal_beside_the_offer` in `crates/pdf-model/src/view.rs`. Tests: `crates/viewer-core/tests/fresh_copy.rs`.

## Context

A rebuilt file may have a catalog that leads to no page: its `/Pages` is missing, names an object that is not there, or its nodes were lost.
The viewer then shows the pages it finds by their own `/Type /Page`. ADR 10241 offers a whole copy of such a file, and a copy holds what the
catalog leads to. So the copy held no page and no edit, and the window took its unsaved mark off.

## Decision

**The copy states a page tree over the pages shown.** One node names them, in the order they are shown. Each page names that node as its `/Parent`, and
states the entries §7.7.3.4 had it inherit from the nodes it still names, because the new node states none. The catalog's `/Pages` names the node.
Where `/Root` names no catalog, the copy has one of its own, holding `/Type` and `/Pages`.

**The order is said to be this program's.** §7.7.3.1 has the tree define the order of pages, and this file states none. The offer says so before the
person answers, and the report after the save says how many pages the tree names.

## Refusal by name, weighed

Refusing is honest and leaves the person with nothing: the edits stay in a window that can never save them. A2805 already chose a copy of what was found over
a refusal. The tree is structure and not content. It invents no mark, and each page, its contents and its resources are the producer's. ADR 10241
refused a file whose `/Root` names no catalog, because naming another object as the catalog would be this program's guess given as the producer's
statement. The copy names no found object as one: its catalog is new, it says nothing but where the pages are, and the report says that it was written.

What the lost catalog would have led to (an outline, layers, a form) is not found again. ADR 10327 says when that refuses the copy.

## Rejected

- Mending the tree in place, node by node. The file does not say which nodes were whole.
- The same tree in an update. An update follows a table, and a rebuilt file has none to follow.
