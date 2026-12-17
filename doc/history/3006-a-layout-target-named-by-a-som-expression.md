# 3006 — A layout target named by a SOM expression

2026-12-17, `pdf-viewer-lane7`, branch `round-3006` on `main` `685b5c340`. ADRs 8253 and 8254;
ADRs 8255 to 8260 and Q2507 are unused.

- **The reading** (XFA 3.3 chapter 3, pages 86–121; pages 322, 360–361, 366, 791; ADR 8253): a
  target that is no `#` and XML ID is a SOM expression "evaluated in the context of the object that
  is currently being laid down" (page 360) — an unqualified first term searched for by page 114's
  order, nameless nodes and areas transparent (pages 94–95), `#class` over true children (page
  96), `[0]` where no index is stated or inferred (page 119).
- **One module.** `template/som.rs` holds `resolve` (field names), `unqualified`, `named_within`
  and the new `resolve_from(here, expression)`; nodes are containers, draws and content areas. The
  template answers for the Form DOM where they have one shape; an index counting instances of a
  container that may repeat, stated or inferred, is declined. Declined by name: another DOM's
  shortcut, `..`, `[*]` and predicates, a relative index, `#proto`, text that is no expression
  (page 227's `som(...)`). Bounded at 1024 bytes, 64 steps, 2¹⁸ visits, an explicit stack.
- **Layout.** The pager resolves a break's target when the break is taken and an overflow's at
  the cut, from the stating container; the target's type is checked (page 361); one naming
  nothing is warned of. A leader's or trailer's context is the subform asserting it, inherited
  lists included (ADR 8254); the layout's instances and `piece_of` both resolve with it.
- **Tests**: Examples 3.35, 3.36, 3.39, 8.43 (`A` through a nameless page set and page area) and
  9.28 (`E.F`); a leader `Head`; each declined construct. **The look** (a throwaway example, deleted
  before the gates): an overflow target `B.G` skips content area D, the rest and the SOM-named
  leader in G; census document bug1717668_1's generated page one, sane.
- **Census** (linked; corpus): SOM leader declines 47 → 0; break targets 63 → 1 and 2 → 0;
  overflow targets 68 → 0; no new warning. The one left is bug1718735's deprecated `break`
  `beforeTarget="som(#pageArea)"`, declined by name. The 68 overflow targets resolve (`Page1`,
  `MasterPage1.MainContentArea`, …); bug1718740's `som(#pageArea)` is said where a cut reaches
  it. bug1717668_1 and bug1717681 show their generated page one; `defaultUi`'s figure decline
  302 → 315, in the leaders now laid down.
- Left: the tiled-flow direction (the owner's reading); issue13597's ✃; SOM over Form DOM instances.
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, for the new public
items; pdf-model's walks; the census), one run, stamps equal: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 0 (9738 of 9738; audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0,
corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0, census 0. conf's failures: this
paragraph's placeholder and `repair_census` (four defaults, three in `som.rs`, each classed after
the run). On the final source, stamps equal: fmt 0, clippy (xfa-form, pdf-model) 0, Windows lint
0, xfa-form's nextest 0, doc 0; then conformance: conf 0.
