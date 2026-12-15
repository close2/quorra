# 7541 — XFA's data readers answer what the merge bound, and a field bound to an attribute is written into it

Session 2917. Status: **accepted**, built in `crates/xfa-form/src/datasets.rs` (`Bound`, `Bindings`,
`Datasets::bindings`, `Datasets::value`, `Datasets::bound`, `Datasets::attribute_value`, the writer's `Target`) and
`crates/xfa-form/src/xml.rs` (`Tree::attribute_value_span`, `escape_attribute`); `pdf_model::xfa::redaction` reads
through `Bindings`. Amends ADR 2396's reader and ADR 7534's decision 3; the rest of both stands. Context: XFA 3.3
pages 181–188, 199–202; ADRs 2396, 6400, 7285, 7437, 7533, 7534. Tests: `xfa-form`
`datasets::tests::the_readers_follow_the_merges_bindings_by_match_kind`,
`a_consumed_node_is_not_the_one_the_reader_names`, `a_field_bound_to_an_attribute_is_written_into_it`,
`xml::tests::an_attributes_value_is_found_between_its_quotes`; `pdf-model`
`xfa::redaction::tests::the_value_emptied_is_the_one_the_merge_bound` and `a_value_bound_to_an_attribute_is_emptied`.

## Context

The writer bound a changed field through the merge (ADR 7534), but the readers — `Datasets::value`, which the
hybrid save's tests and a census read, and `Datasets::bound`, which redaction empties and checks shared values by
— still followed the template's direct path. That path agrees with the merge on a packet the writer has
re-normalised, and not on one a producer wrote: a field in a subform the data has no group for binds by an
ancestor match (page 185), one whose portion the data encloses in a group of its own by a sibling match (pages
186–188), a node a match took is not bound again (page 200), and a field no element matches binds an attribute of
a data value (page 202). The direct path names nothing for the first two and the last, and for the third it names
the node another field took: a redaction emptied the other field's value and left the removed one in the file.

## Decision

1. **The readers ask the merge.** `Datasets::bindings(template, config)` merges once, under the form's `mergeMode`
   and its `config`'s records, range and `adjustData`, and `Bindings::bound` answers the node the merge bound the
   container to in the first record's Form DOM: `Bound::Element` for a direct, ancestor, sibling, global or explicit
   match, `Bound::Attribute` for page 202's. A node the merge made (pages 199 and 210) is `None`: the packet does
   not hold it until a save writes it. Where the merge does not answer — refused (`matchTemplate`), empty, or a
   container it made several form nodes of, whose instance only a field's name picks — the template's direct path
   answers, exactly where the writer falls back (ADR 7534). A binding the template does not follow is refused first,
   as the writer refuses it, so a redaction still sends the resource whole for it (ADR 6400).
2. **One merge for many questions.** A redaction asks of each field it removes and of every other field the
   document has; a merge each time is quadratic on the largest forms (7.8 ms a merge on `xfa_bug1722030_1`, ADR
   7534's cost). `Bindings` holds the merge and each container's one form node. `Datasets::value` and
   `Datasets::bound` keep their arguments, the owner's audit tests among their callers, and merge under the
   config's defaults for one question.
3. **A field bound to an attribute is written into the attribute.** The value is spliced between the attribute's
   quotes, found by reading the start tag again (XML 1.0 section 3.1: the tag was well-formed when parsed, and the
   tree keeps the attributes in the order spelled), escaped for an attribute value: both quotes, and the tab, the
   line feed and the carriage return as references, which section 3.3.3's normalisation would otherwise turn into
   spaces. Every other byte of the start tag stays the producer's, and an element the merge moves carries the edit.
   The ranges are not kept on every element at parse, which would grow a template read (ADR 4107) for a write that
   happens at a save. What stays unwritable is named: several values into an attribute, which holds one text (page
   202's step 3 binds no multiple-selection list, so this is a guard).
4. **Redaction empties what the merge bound**, an attribute's value included, and compares a kept field's binding
   with the emptied ones as `Bound`s.
