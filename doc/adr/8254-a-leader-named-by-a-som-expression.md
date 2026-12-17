# 8254 — A leader or trailer named by a SOM expression

Session 3006. Status: **accepted**. Context: ADR 8253 (the resolver) and the leaders laid down by
ADRs 7613 and 7637's pagination. It reads XFA 3.3 pages 320–325 and 360, and moves no ISO 32000-2 ledger row.

## The question

Page 322 makes a leader or trailer target that is no XML ID a SOM expression and states no
context for it. Page 360 states one for a break's target — "the object that is currently being
laid down" — and calls it "consistent with the rules for evaluating prototype references using SOM
expressions; the using object supplies the context". An overflow leader is inherited (pages 320
and 324–325): the subform that overflows may not be the one that asserts the list.

## The decision

The context is the subform that **asserts** the target — the object that uses the reference, as
page 360's analogy has it. For a break's leader or trailer and a bookend's it is also the object
being laid down. For an inherited overflow leader it is the ancestor whose list it is: the
expression was written in that subform, and a relocatable reference (page 108) is relative to
where it is written. The census's leaders (`HeaderRow`, `Table7.HeaderRow`,
`Echipamente.HeaderRow[1]`) are a table's own rows, asserted by the table.

## The construction

`leaders::instances` resolves each target from its asserting template container when it builds
the layout's own instances (page 322's occurrence counts are the layout's), and `piece_of`
resolves it again from the asserting Form DOM node's container; both call `resolve_from`, so they
agree. A target naming nothing is warned of (page 323); a container that is no subform, a draw or
a content area is warned of; a subform set and a SOM construction ADR 8253 declines are declined.
