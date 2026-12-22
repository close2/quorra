# 9553 — The statement lists what the decisions took

Status: accepted. Session 3178. Review 3166 findings A03 and A04. Clauses: ISO 19005-2
and ISO 19005-4 sections 6.3.2, 6.3.3, 6.5.1, 6.5.2, 6.6.2.3.1. Builds on ADRs 4610, 5013, 6973, 8621.

## Context

The statement page listed every failed row whose table answer costs a loss. Some rows cost nothing in a given
document, and the decision then says so: a `/D` appearance that is the `/N` again, a reset of no form, a trigger
nothing fires, a flag that means nothing on its subtype. The page stated a loss that had not happened. In the
same way a packet in which every property was restated and none cut was laid out on appended pages.

## Decision

**`prepare`'s `rows_met_at_no_cost` asks the predicates the decision steps ask, before the page is composed, and
the page lists none of the rows it answers.** The predicates are shared functions, not copies. A packet
`only_restated` is laid out on no page: every value of it stays in the packet.

Tests: `no_loss_no_statement::` (three; each appended a page before).
