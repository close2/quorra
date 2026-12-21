# 3163 — XFA's merge carries out `matchTemplate`

2026-12-21, `pdf-viewer-lane7`, branch `round-3163` on `main` `81b06b9bf`. ADRs 9503 and 9504 (9505 to 9510 unused);
no question. Lane 7, XFA. Review 2374's lows L04 to L06, each re-checked first, then the next owed merge slice.

- **L04 stale** (`73c3b68c1`, ADR 7285): `Matched::Sibling` and Example 4.54's test are on `main`, and `doc/todo/78`
  section 4a lists the sibling match as built. The `dataRef` edge is a reading, now written there: page 183 defines a
  scope match through what a form node's ancestors are bound to, which is what the scopes are.
- **L05 held; fixed** (ADR 9504). Data holding values and no data group is data: the root binds nothing, a `global`
  field binds its value (page 176), a `$record` reference is declined by name. Only an `xfa:data` holding no element
  is an empty merge. Tests `global_data_without_a_record_still_binds`,
  `a_record_reference_over_data_without_a_record_is_declined`; the old test is renamed for what it shows.
- **L06 held; fixed** (ADR 9504). `Presence::within` gives each Form DOM node the more restrictive of its own and its
  parent's presence (page 68's table orders the four by phases), and `unrun_initializers` leaves out inactive nodes,
  whose events page 68 suppresses at every level. Tests `presence_is_inherited_from_a_restricting_ancestor`,
  `an_inactive_containers_initializer_is_not_counted_as_unrun`; `presence_is_the_templates_…` now shows `x` hidden.
- **The slice: `matchTemplate`** (ADR 9503, superseding ADR 7181's refusal). Section 4b's next slices are the
  switch, which round 3115 holds for Q2615, and scripts through data, which relayouts the page the switch shows; the
  first owed line of section 4a is `matchTemplate`, which rests on neither. Built: direct matches alone (page 175), a
  node made with default content where none matches (185), a field or exclusion group re-binding across parent
  subforms (200), no re-normalisation (203). Declined by name: a subform whose direct match another node binds, and an
  instance past `min` whose reference names data another container binds (349 against Example 4.63). An unlisted
  `mergeMode` is still refused. The data description and relational data stay owed.
- **Also**: two doc comments in `merge.rs` sat above the wrong constants (`NO_SUCH_RECORD`, `THROUGH_A_DATA_VALUE`).
- **Census** (`xfa_page_one_census`, release, before on the clean tree and after): 28 of 53 fetched and 4 of 7 held
  generated whole, both times. No document states `matchTemplate` or holds values without a record.
- **Left.** The data description and relational data (section 4a); a `global` field's fallback in the static half
  with no record (only a refused merge reaches it). `quorra-transform`'s `every_verb_writes_what_the_in_process_route_writes`
  fails when its two archive runs straddle a second (`stEvt:when` differs), one alone run in three: a defect outside
  this round's crates, named for the lane that holds `quorra-transform`.

**Gates.** `final.sh` over `xfa-form`, `pdf-model` and every reverse dependency (33 packages), on `main`
`81b06b9bf`, the stamp equal at start and end: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 100 (10235 of 10236;
the failure is the straddled second above, not in the manifest), rustdoc 0, conformance 100 (565 of 566: §K.2's
ledger row named the `pdf-model` test this round renamed), fuzz 0. The row corrected, conformance without `records`
rerun alone: 0 (566 of 566). Audit difference `failed 1, expected 0`, that one test; the manifest is empty, so no
edit. Then `records` alone: exit 0.
