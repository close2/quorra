# 2916 — XFA's merge re-normalises the Data DOM, and the `datasets` writer writes it

2026-12-15, `pdf-viewer-lane7`, branch `round-2916` on `main` `1b046c952`. ADRs 7533 and 7534; ADRs 7535 to 7540 and
Q2417 are unused.

- **Step 4** (pages 203–210, ADR 7533), in `merge/renormalise.rs`, after page 202's step 3 in each record's pass
  (page 243), under the config's `adjustData` (page 891, read into `config::AdjustData`, `1` by default): a node a
  direct, ancestor or sibling match bound under another group than its form node's parent's moves there (Examples
  4.65, 4.66, 4.68); a data group is inserted for a subform the data held none for (4.68); a value holding the field's
  default is made for a field it held none for (4.69); each appended after the group's children, which is 4.67's
  reversal. An explicit reference's, a global's, an attribute's node and the record stay; a move out of the record or
  under itself is declined by name; `adjustData` neither `1` nor `0` is declined by name. `matchTemplate` stays refused.
- **The writer** (ADR 7534): `Datasets::keep` merges under the form's `mergeMode` (now `Template::merge_mode`), `record`,
  `range` and `adjustData`, writes a changed field to the node the merge bound after step 4, and replays the merge's
  Data DOM (`DataDom`: made nodes and moves, in append order) — made nodes appended, moved elements cut and appended
  with their own edits (page 205). Named unkept: a field bound to an attribute, one bound to nothing with `adjustData`
  0, a move out from under a namespace declaration. ADR 2396's direct path stays for a refused or empty merge and a
  container with several instances.
- **Behaviour changed, by page.** `a_splice_changes_the_values_named_and_nothing_else` now expects `<total></total>`
  before `<size>` (page 209's made value, page 205's write); a `dataRef` `[1]` under a group the reference just made is
  declined and its groups taken back (page 199). Steps 1–3's merge tests run with `adjustData` 0, their figures being
  drawn before re-normalisation (page 203), and are otherwise unchanged. `FormDom::bound` counts the binding steps' nodes.
- **Tests**: ten in `merge::renormalise::tests`, one in `merge::tests`, one in `config::tests`, and the round trip
  `datasets::tests::a_written_packet_merges_to_the_same_bindings` (merge → keep → read → merge: same values, every node
  bound, nothing left to move or make). §K.2's row lists them and stays `implemented`; `doc/todo/78` §4a marks the item.
- **Cost** (`xfa_merge_cost`, least of three, 50 forms with data): median 0.16 to 0.19 ms, slowest 7.2 to 7.8 ms; no
  node or bound count moved.
- **Left**: `Datasets::value` and `Datasets::bound` (the readers redaction uses) still follow the template's direct
  path, which agrees with a re-normalised packet but not with an unsaved one an ancestor or sibling match binds;
  writing into an attribute; the rest of section 4a's third round (`matchTemplate`, the data description, relational
  data, the instance manager, step 5, an empty merge's defaults) — none met here, all declined as before.

**Gates.** `final.sh` (stamps equal at its start and end): fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0,
Windows lint 0, nextest 0 (9325 passed, 85 skipped), audit-diff 0 (0 failed, 0 expected), doc 0, fuzz 0, `pdf-model`
corpus 0, raster_golden 0, drawn_while_read 0; conf 100 on this record's placeholder, on `repair_census` (the writer's
`.ok()` without its `// not a repair:` line) and on two XFA blockquotes the quotation gate reads as unattributed. The
line was added and the blockquotes made inline quotations after the run, comments alone; on the final source with this
record fmt 0, `xfa-form`'s clippy 0 and conf 0 were rerun.
