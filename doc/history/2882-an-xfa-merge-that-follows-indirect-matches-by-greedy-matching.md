# 2882 — An XFA merge that follows indirect matches by greedy matching

Lane 3, in `pdf-viewer-lane3` (`main` at `66c76d54f`). A clause round on ADR 7190's left item and ADR 7213 §3.

**The reading.** XFA 3.3 page 346: once a varying container is in the Form DOM, the merge tries to match the full
permitted number of siblings to the data, and some matches are indirect; Example 9.9 (pages 346–347) makes a second
`sponsor` for its `last` field's ancestor match to the applicant's name, which the page calls surprising and states.
Page 342's figure fills three `employer`s under each of two `spouse`s the same way. Page 185 orders a field's matches,
direct then ancestor; page 348 makes globals passive, and page 349 drags in no container whose explicit reference's
data is bound.

**The construction** (ADR 7261). Past the minimum, where a container finds no data of its own and `max` permits, an
instance is made on trial and its contents merged; `Task::Trial` keeps it if something inside took a data node no other
node held, and otherwise takes back its nodes, declines and bindings (`Data::taken`, `Merge::take_back`). A `dataRef`
container is never tried. Every node made, a discarded one included, counts against `MAX_FORM_NODES`; a kept trial has
taken data, so a run of them ends. The decline is gone. Tests: Examples 9.6 and 9.9 to their figures, a global drags in
nothing, a transparent subform made for its contents, a discarded trial hits the budget.

**Where the readings part.** `tests/occur_defaults.rs`: under ADR 3917's reading Example 9.4's optional section reads
`max` 0 and is never made; under page 338's maximum of one it is made and the delivery instructions bind. ADR 3917's
reading stands (ADR 7190), and its cost is now a visible test.

**Cost.** `xfa_merge_cost` before and after over 57 XFA documents: the merge alone's median 0.245 → 0.265 ms, the worst
`xfa_bug1718740` 1.0 → 2.1 ms; no Form DOM changed, the nine forms that declined now try and keep nothing.

**ADR 7213 §3** is not built: ADR 7262 (deferred) is the plan — lex a skipped form for the forms it names and the
identifiers it marks — and why it waits: it reverses ADR 7213's argument and adds spans every reader of `marked` sees.

**Ledger.** K.2 stays `implemented`: its note says the readings now part, one test renamed and three added, ADR 7261.
`doc/todo/78` §4a moves greedy matching to built. No owner audit file was edited. No teaching stage names `merge.rs`.

**Gates.** `final.sh` over `xfa-form` and its 32 reverse dependencies, one stamp at both ends: fmt, clippy, bins,
windows, nextest (9213 of 9213), doc (`xfa-form`), fuzz and `pdf-model`'s corpus exited 0 (corpus added: the merge
feeds `pdf-model`; raster_golden and drawn_while_read not, `pdf-model` unchanged and no Form DOM moved in the cost run).
conformance exited 100, its one failure this paragraph's placeholder. `audit-diff` failed 0, expected 0. Rerun on this
record: conformance 0.

**Left, in order.** ADR 7262's two cases; the sibling match (pages 185–187); a cheaper test before a trial, if measured.
