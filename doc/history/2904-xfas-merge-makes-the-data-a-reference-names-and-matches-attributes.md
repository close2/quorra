# 2904 — XFA's merge makes the data a reference names, and matches attributes

2026-12-14, `pdf-viewer-lane3`, branch `round-2904` on `main` `ebb944d5a`. ADR 7437, with an amendment line at the top of
ADR 7350. ADRs 7438 to 7444 are unused; Q2405 is unused.

- **The identity** (ADR 7350's step 1). `merge.rs`'s `DataNode` is an element of the `datasets` packet, a node the merge
  made, or an attribute; `FormNode::data`, `scopes`, `direct_scope`, `find`, `resolve`, `consume`, `is_group`, the sets'
  data order and `make` take it. `NodeView` is unchanged; `Matched` gains `Attribute`.
- **Page 199.** A `dataRef` matching nothing makes the node it names and its absent ancestors (groups, the last a value
  for a field or exclusion group), `[*]` one more instance and index 0 where none; `..`, `[n]` past the next instance, a
  path through a data value, and a start outside `xfa.datasets.data` (pages 114 and 125) are declined by name. Past the
  minimum nothing is made (page 349), a trial is kept only for data the document held, and a taken-back trial takes its
  made nodes. A made value leaves the field its default (page 182).
- **Page 202.** After the walk, an unbound `once` field or exclusion group binds an attribute of a data value in the
  scopes its direct match searched, nearest first; never a group's, never one already taken. Attributes the document
  range excludes (pages 134–135) are not loaded, which needed the prefix `xml.rs` dropped: `Tree::prefixed`, sparse.
- **Tests**: eleven in `merge::tests` named in ADR 7437, each citing its page; one in `xml::tests`. Annex K's rows stay
  `implemented`; K.2 lists the tests and says what the merge binds.
- **Cost** (`xfa_merge_cost`, least of three): median 0.130 to 0.175 ms, slowest form 7.3 to 8.9 ms, after a vector of
  element flags, in-place child reads and an attribute index took back a first build's doubling. No node count moved;
  seven forms bind more (ADR 7437 lists them).
- **Left**: the `datasets` writer's appends made to agree with made nodes and attribute bindings, with re-normalisation
  (`doc/todo/78` section 4a's third round); several records (its second round's other item).

**Gates.** `final.sh` (stamps equal at its start and end): fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0, Windows
lint 0, nextest 0 (9279 passed, 85 skipped), audit-diff 0 (0 failed, 0 expected), doc 0, fuzz 0, `pdf-model` corpus 0;
conf 100 on this record's placeholder and on `repair_census` (an `.ok()?` in `Tree::attribute_prefix` without its
`// not a repair:` line). The line was added after the run, a comment alone, and on the final source with this record
fmt 0, `xfa-form`'s clippy 0 and conf 0 were rerun.
