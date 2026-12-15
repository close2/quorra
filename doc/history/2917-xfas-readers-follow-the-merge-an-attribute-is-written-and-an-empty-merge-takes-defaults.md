# 2917 — XFA's data readers follow the merge, an attribute binding is written, and an empty merge's data holds the defaults

2026-12-15, `pdf-viewer-lane7`, branch `round-2917` on `main` `f02ff64ee`. ADRs 7541 and 7542; ADRs 7543 to 7548 and
Q2418 are unused.

- **The readers** (ADR 7541): `Datasets::bindings(template, config)` merges once and `Bindings::bound` answers the
  node the merge bound in the first record's Form DOM — `Bound::Element` for a direct, ancestor, sibling, global or
  explicit match, `Bound::Attribute` for page 202's — falling back on the template's direct path where the writer
  does (a refused or empty merge, a container with several instances). `Datasets::value` and `Datasets::bound` keep
  their arguments (owner audits call `value`) and merge under the config's defaults; `bound` now answers `Bound`.
  Redaction reads through one `Bindings` and empties an attribute's value as well as an element's content.
- **Attribute writes** (ADR 7541): a field the merge bound to an attribute is written between its quotes, found by
  re-reading the start tag (`Tree::attribute_value_span`), escaped for an attribute value (both quotes, tab, line
  feed, carriage return as references, XML 1.0 section 3.3.3); every other byte of the tag kept, and a moved element
  carries the edit. Still named unkept: several values into an attribute (a guard; step 3 binds no multi-select list).
- **An empty merge's defaults** (ADR 7542): form nodes already took the template's defaults (page 182). Under
  `adjustData` `1`, where `xfa:data` holds no element, the merge now makes default data matching the Form DOM (page
  172; glossary page 1569; page 213): a record named as the root subform, a group per subform, a value per field and
  exclusion group binding by name holding its default, in Form DOM order; the writer replays it. Declined by name: an
  unnamed root subform, a global or `dataRef` container. `adjustData` `0` makes nothing (page 891).
- **Tests**: `xfa-form` `datasets::tests::the_readers_follow_the_merges_bindings_by_match_kind` (direct, ancestor,
  attribute, sibling; the direct path named none of the last three), `a_consumed_node_is_not_the_one_the_reader_names`
  (page 200: the direct path named the other field's value), `a_field_bound_to_an_attribute_is_written_into_it`
  (round trip), `an_empty_merge_makes_data_holding_the_template_defaults` (pages 172, 182, 213: written packet, save,
  re-read, re-merge with nothing to make), `an_empty_merge_makes_no_data_where_it_may_not_or_cannot` (page 891's `0`,
  page 182's unnamed root), `xml::tests::an_attributes_value_is_found_between_its_quotes`; `pdf-model`
  `xfa::redaction::tests::the_value_emptied_is_the_one_the_merge_bound` (the old path emptied `shown` and left
  `SECRETX`) and `a_value_bound_to_an_attribute_is_emptied` (the old path left it). §K.2's row lists them, stays
  `implemented`; `doc/todo/78` §4a marks the items. No existing test's expectation changed.
- **Cost**: the readers' merge runs at a redaction or a census, off the launch path; `Bindings` holds one merge for
  every question a redaction asks (ADR 7541 §2). The empty merge's default data is one made node per container.
- **Left**: `matchTemplate`, the data description, relational data, the instance manager, step 5 (§4a's third
  round); a container with several instances still read by its direct path (the readers and the writer alike).

**Gates.** `final.sh` (stamps equal at its start and end): fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0,
Windows lint 0, nextest 0 (9333 passed, 85 skipped), audit-diff 0 (0 failed, 0 expected), doc 0, fuzz 0, `pdf-model`
corpus 0, raster_golden 0, drawn_while_read 0; conf 100 on this record's placeholder and on `repair_census` (the
empty merge's default `unwrap_or_default()` without its `// not a repair:` line). The line was added after the run,
a comment alone; on the final source with this record fmt 0, `xfa-form`'s clippy 0 and conf 0 were rerun.
