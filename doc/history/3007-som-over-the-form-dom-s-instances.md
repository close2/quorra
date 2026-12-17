# 3007 — SOM over the Form DOM's instances

2026-12-17, `pdf-viewer-lane7`, branch `round-3007` on `main` `74ca11200`. ADR 8261; ADRs 8262
to 8268 and Q2508 are unused.

- **The reading** (XFA 3.3 pages 100–103, 114–120, 360; ADR 8261): over the Form DOM `[n]` counts
  instances (page 101); an unqualified reference's unstated index is inferred at **every** level
  from "the corresponding node on the way up the tree", names making no difference (pages
  115–119), by class from the corresponding level (Example 3.42); a lone node "is always found";
  `[-n]`/`[+n]` move the unadorned, possibly inferred, index and "cannot be used in
  fully-qualified SOM expressions" (page 120); page 360 asks for "an object".
- **One grammar, two trees.** `template/som.rs` parses once and resolves over a `Tree`: the
  template (`Template::resolve_from`, kept) or the instances (`FormDom::resolve_from`, returning
  `FormSomNode`). A Form DOM node's children are its container's members in document order, a
  container member standing for its instances, draws and content areas children of their
  instance. Bounds as ADR 8253's, explicit stacks.
- **Corrected on the template too**: ADR 8253 inferred the first step's index only (wrong for
  Example 3.41) and took a lone container that may repeat as a single occurrence. **Built**:
  relative indexes in unqualified references. **Still declined, by name**: `[*]` and predicates
  (page 360 takes one object), a qualified relative index (page 120), ADR 8253's others.
- **Layout.** `Scope::resolve` (`layout.rs`, for breaks, overflows and leaders) and
  `leaders::instances` take the template's answer where it gives one, and the Form DOM's where the
  template declines for an instance count.
- **Tests**: Examples 3.40/3.41 (`Distance.Distances.Cell` from `Times[1].Cell[2]`), 3.42
  (`B.#subform.Y`), 3.43 (`Item_No[-1]`, `Units[±1]`); over instances `Row[2]`, `Row[-1]`,
  `Col.C` from `Row[1]`, a draw, `$template`; a layout leader `Rows[1].Head` laid at B's top, and
  `Rows[2]` warned of. **The look** (throwaway example, deleted before the gates): the leader
  `Rows[1].Head` leads content area D under the two `Rows` instances in C.
- **Census** (linked; corpus): byte-identical before and after (989 and 96 lines). 3006 left no
  decline for a repeating index; none appears.
- Left: `$.parent` (page 114) and other properties as steps; the tiled-flow direction; issue13597's
  ✃. Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, for the new public
items; pdf-model's walks; the census), one run, stamps equal: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 0 (9744 of 9744; audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0,
corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0, census 0. conf's failures: this
paragraph's placeholder and `repair_census` (one default in `som.rs`, its comment moved beside it
after the run). On the final source, stamps equal: fmt 0, clippy (xfa-form, pdf-model) 0, Windows
lint 0, xfa-form's nextest 0, doc 0; then conformance: conf 0.
