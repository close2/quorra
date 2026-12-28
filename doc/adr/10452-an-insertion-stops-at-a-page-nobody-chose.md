# 10452 — An insertion stops at a page that nobody chose

Status: accepted. Session 3380. Review 2500's W13, the half that ADR 8831 left. Clauses: ISO 32000-2 §7.5.6, §7.7.3.2, §12.3.2.2, §12.5.6.5.
Follows ADR 0821. Code: `pdf-transform` (`update.rs`).

## Context

Inserted pages are carried with everything they reach. Every page of the incoming file's tree is numbered first. A link may name a page
object that the tree does not list, as an editor leaves behind when it deletes a page. The carry followed it: the page came in, its
`/Parent` brought the other file's page tree, and both lay in the saved file, reached by no page of it. Nothing was said.

## Decision

1. **A page or a page-tree node that is not among the pages carried is not carried**, whatever names it. Merging has the same rule.
2. **A link that went to such a page is carried without its `/Dest` or `/A`.** Table 176 makes both optional, and Table 149 states no
   destination whose page is null.
3. **The report names the inserted page and counts its links.** Every other reference to what was left out is null and is counted.
4. **A structure tree that is not carried is left out in the same way.** A go-to action's `/SD` names an element of it (§12.3.2.3), and would
   bring the tree in behind one link. The action is carried without it and goes by its `/D`, which Table 202 requires. The table ranks the two
   and does not say that they name one place. The report counts these actions, and counts apart those whose `/D` names a page left out, which
   go nowhere: an action behind a `/Next` or an `/AA` is one.
   A link's own action whose `/D` is lost goes whole, with or without an `/SD`.
5. A page named through a reference to a reference is the page, and is found as such.

An object is a page by its `/Type`, as in merging. One without that entry is carried as any other object.
