# 7262 — What a skipped form would have held: a plan for ADR 7213 §3's two cases

Session 2882. Status: **deferred**, not built: the plan for a round that owns the argument. Context: ISO 32000-2 §8.10, §8.11.3.1, Table 93, §14.7.5.2
(Table 357),; ADRs 7189, 7213. Code it would touch: `crates/pdf-model/src/content/xobject.rs`
(`draw_xobject`'s hidden branch, `meet_object`), `crates/pdf-model/src/content/report.rs` (`MarkedSpan`,
`named_sequences`, `Interpretation::hidden_objects`), `crates/viewer-core/src/accessibility.rs` (`hidden_on`).

**Amended by ADR 7286 (session 2885): the argument is decided (build); the construction below is narrowed to keep
`Interpretation::marked` as it is, and its first two reasons for waiting are answered there.**

## The two cases

ADR 7213 §3 left two elements in the accessibility tree over content a layer hides: a sequence whose `/Stm` names a form
drawn only from inside a form §8.11 skipped, and a sequence in a skipped form whose `/K` states no `/Stm` (breaking
§14.7.5.2's `shall`, which `named_sequences` recovers from only against what was interpreted). Both need one fact the
page does not record today: what the skipped form would have invoked and marked.

## The construction it would take

When a form is skipped as hidden on a tagged page, its content stream is lexed — operators and operands, never drawn,
no graphics state — for `Do` operands, resolved through that form's own `/Resources` `/XObject`, and for `BDC` with an
`/MCID`. Each form so named is met hidden (transitively, with a visited set and the interpreter's form depth bound),
so `hidden_objects` holds it unless the page shows it elsewhere; each identifier becomes a `MarkedSpan` of empty range,
the form's stream and `Presence::HiddenByOptionalContent`, so `named_sequences`' one-stream recovery and `hidden_on`'s
all-hidden rule answer both cases with no new rule in `viewer-core`.

## Why it is not built yet

- It reverses ADR 7213 §3's argument, which called reading a skipped form "a guess about content the file says was not
  drawn". The counter-argument: nothing about visibility is guessed — Table 93 hides the whole form, so everything it
  would invoke is hidden regardless of its own nested `/OC` — and lexing is not interpreting. That argument should be
  read against §8.11.3.1 by a round that owns it, not taken inside an "if room is left" item.
- New spans in `Interpretation::marked` reach every reader of it: extraction, redaction, and `pdf-archive`'s PDF/A and
  PDF/UA checks, some of which count identifiers against the parent tree. The corpus gate and those crates' tests would
  have to be read for each, and lanes 4 and 5 are in `pdf-archive` now.
- It decodes streams a page never drew, on tagged pages only, under the existing decode budgets; that cost is unmeasured.

## Tests it owes

`pdf-model` `tests/hidden_objects.rs`: a form nested in a skipped form is hidden, and shown where the page draws it
elsewhere; a skipped form's identifiers are recorded hidden and empty. `viewer-core` `headless`: both elements leave the
tree with the layer off and come back after `SetGroup`.
