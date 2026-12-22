# 9778 — A recovered page inherits from the nodes the reader came through

Status: accepted and **built**. Extends ADR 2502.
Context: `crates/pdf-archive-convert/src/recovered.rs` (`Descent`); finding 3219-C16.
Clauses: ISO 32000-2 §7.7.3.4, §7.7.3.3 (Table 31's `/Parent`).

## 1. What was wrong

The rebuilt page tree has a new root that states none of the four inheritable entries, so each page
is given the ones it inherited. They were found by climbing the page's `/Parent`. The reader finds
them on the way down through `/Kids`. The two agree in a valid file, and a file whose tree is
rebuilt is not valid: a page with no `/Parent`, or a wrong one, was drawn with its ancestors' fonts
and box and written without them. The rebuilt file is then the conversion's source, so no later
comparison could see it.

## 2. The decision

The nodes the walk came through are kept, and a page takes its entries from the nearest that states
them. Only a page no `/Kids` holds, which the reader finds by scanning and climbs `/Parent` for,
is still answered by its `/Parent` chain. A page written directly in `/Kids` whose `/Parent` names
another node is answered the same way.
