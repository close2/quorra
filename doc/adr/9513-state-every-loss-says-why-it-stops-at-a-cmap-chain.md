# 9513 — `state-every-loss` says why it stops at a CMap chain

Status: accepted. Session 3164. Review 2388 finding Y07 (A1177's owed L07 rows). Clauses: ISO 19005-2 section
6.2.11.3.3, ISO 19005-4 section 6.2.10.3.3. Builds on ADRs 1286, 3996.

## Context

`state-every-loss` is `no-data-loss` with `append-statement` where `no-data-loss` stops. Its
`fonts/cmap-uses-only-predefined-cmaps` row stayed `remedy = "stop"` with no reason stated, beside the L07 rows
round 2357 answered. The row reports an embedded CMap whose `/UseCMap` names one off the base standard's list.

## What was tried

Nothing at the CMap answers it: embedding the named program leaves the reference in place (ADR 1286; `config.rs`
refuses `source = "shipped-cmaps"` there by name), and discarding or rewriting the CMap writes the font's
encoding, ADR 0816's fence (`decision/fonts.rs` refuses the row as `TheFence`). ADR 3996 lists the row among
`fenced::ROWS`, whose pages a photograph answers at PDF/A-2b and PDF/A-4, so `try = ["append-statement",
"discard"]` was tried. A one-page file whose embedded CMap builds on `/Foo-H` stayed refused at 2b under it, and
also under `as-if-printed`'s authorisations alone: the photograph does not reach this row today.

## Decision

**The row keeps `stop`, and the profile says why above it**: no answer at the CMap can be built, so there is no
loss for the appended page to state, and the photograph ADR 3996 names for the row is not built for it. The
test fixes the refusal as the fence's at all four targets, so a later photograph moves it visibly.

**Left**: why ADR 3996's photograph does not take a page reaching a CMap chain at 2b and part 4. Where it is
built, this row takes the Type 3 width row's answer, `try = ["append-statement", "discard"]`.

Tests: `pdf-archive-convert`'s `profiles::state_every_loss_says_why_it_stops_at_a_cmap_chain` (no reason stood
above the row) and `content_stream_photographs::state_every_loss_refuses_a_cmap_chain_by_the_fence_at_every_target`.
