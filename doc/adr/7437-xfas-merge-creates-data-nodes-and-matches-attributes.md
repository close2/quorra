# 7437 — XFA's merge creates the data nodes an explicit reference names, and matches attributes

Session 2904. Status: **accepted**, built in `crates/xfa-form/src/merge.rs` (`DataNode`, `Data::create`,
`Merge::create`, `Merge::match_attributes`) and `crates/xfa-form/src/xml.rs` (`Tree::prefixed`). Builds ADR 7350's
construction. Context: XFA 3.3 pages 126–127, 134–135, 180–182, 199–200, 202 and 346–349; ADRs 3917, 7261, 7285, 7350.
Tests: `xfa-form` `merge::tests::page_199_an_absent_path_is_made_with_its_ancestors`,
`page_199_a_second_reference_binds_the_node_the_first_made`, `page_199_a_star_makes_the_next_instance_or_index_0`,
`a_trial_taken_back_takes_its_made_nodes_with_it`, `past_the_minimum_a_reference_makes_nothing`,
`a_path_no_made_node_can_stand_on_is_declined`, `example_4_64_binds_an_attribute_of_a_data_value`,
`a_data_groups_attribute_is_never_matched`, `an_attribute_an_explicit_reference_bound_is_not_matched_again`,
`only_attributes_in_the_document_range_are_matched`; `xml::tests::an_attributes_prefix_resolves_to_its_namespace`.

## The identity

`FormNode::data` is a `DataNode`: an element of the packet, a node the merge made (an index into `Data::created`, each
with its parent node, its name and whether it is a group), or an attribute (its element and its position). `scopes`,
`direct_scope`, `find`, `resolve`, `consume`, `is_group`, the choice and unordered sets' data order, and `make` all take
it. `consumed` is a set of `DataNode`s. `NodeView` exposes none of it, so no host type changes; `Matched` gains
`Attribute`.

## Page 199, and the readings it needed

1. **When a node is made.** Only where the expression matches nothing at all; a match already bound is still a match,
   since an explicit reference may bind a bound node (page 200). Each step that names an existing node is followed to
   it, from the first that does not each step makes a data group, and the last makes what the container binds: a group
   for a subform or a multiple-selection list, a value for a field or an exclusion group (pages 196 and 198; ADR 7350's
   plan said a group for an exclusion group, which page 196's short format contradicts).
2. **`[*]`** makes one more instance of what it names: where the `*` step matches nodes and a later step does not, a new
   instance beside them; where it matches none, index 0. **`[n]` past the next instance** and **a path through a data
   value** are declined by name: page 199 makes ancestors, which are groups, and says nothing of instances before `n`.
3. **Past the minimum nothing is made.** Page 349 drags an instance in only for data no other node holds; a node made
   for it is not data the document held, and making one would drag in instances until `max`. For the same reason a
   trial instance (ADR 7261) is kept only for a taken node that is not a made one, and a trial taken back takes its
   made nodes with it (`Mark::created`).
4. **A made value does not fill the field.** Page 199 gives it "default properties"; page 182 initialises a field with
   its template default "whenever the data does not fill it", so the field keeps its default.
5. **A reference's last step names attributes too**, ahead of the element's children: an attribute is a data value of
   the Data DOM that comes first in document order (page 181), and page 202 speaks of attributes "already bound via
   explicit data references". An earlier step names none; an attribute holds no node.

## Page 202, and the readings it needed

1. **Which attributes are data values.** Page 126 loads attributes by default; pages 134–135's document range excludes
   namespace declarations, `xml:` attributes and those of the XDP package, XML Schema instance and XFA data namespaces.
   An unprefixed attribute is in no namespace; a prefixed one is resolved through the nearest declaration, which
   needed the prefix the XML reader dropped: `Tree::prefixed` keeps it, sparse, beside the elements, because an
   element's size is a template read's memory (ADR 4107). A prefix nothing declares names no namespace the range can be
   decided by, and its attribute is not loaded. The config's `attributes` rule stays declined by name (ADR 7181).
2. **Who is matched.** Once the walk is done, each unbound field or exclusion group whose `bind` is `once` — page 202's
   "ordinary" — named, not a multiple-selection list, outside the master pages and not inside a short-format group.
3. **Where.** Page 202 does not say which data values' attributes are searched. The reading is ADR 7350's: the data
   values that are children of the scopes the direct match searched, nearest first, each value's attributes in document
   order. It matches Example 4.64 and never reaches data a direct, ancestor or sibling match could not.

## What a made node means for the written packet

Nothing is written at the merge. A made node lives in the merge's `Data` alone; the `datasets` writer (`doc/todo/78`
section 4a's third round owns making its appends agree with the merge) appends a data value a binding needs only when
a person changes a field, which is where page 210 puts one. A form whose fields bind only made nodes and that nobody
edits saves its packet byte for byte; one a person edits gains the value, under the parent the writer's own binding
names. Making the writer append exactly the merge's made path is that round's work, with re-normalisation (page 203).
The writer's binding is its own (`Template::resolve`'s path, `datasets.rs`) and knows no attribute, so a change to a
field step 3 bound is written where that binding puts it, not into the attribute; the two agreeing is the same round's
work, and is listed there.

## A reference outside the data

A reference whose first term is `xfa` or whose first character is `!` is qualified (page 114), and `!` stands for
`xfa.datasets.` (page 125). `xfa.datasets.data.` and `!data.` are therefore read as `$data.`, and any other such start is
declined by name: it names a node outside the data this merge reads, and the relative reading the merge gave a bare name
would have made a group named `xfa` under the scope. A step must start with a letter or `_`, as an XML name does.

## Cost

Measured with `examples/xfa_merge_cost`, release builds of `main` and of this change, over the 57 XFA documents of
`doc/todo/78` section 1 this machine holds, the least of three runs each, on a machine shared with three other lanes:
the merge alone has a median of 0.130 ms before and 0.175 ms after over the 50 with a `datasets` packet; the slowest,
`xfa_bug1722030_1` (18 620 nodes), 7.3 ms before and 8.9 ms after, and `xfa_issue13679` 0.9 and 1.6 ms. The first build
doubled the slowest form's merge; a profile put the time in one set of consumed nodes of all three kinds, in a child
list allocated for every reference step, and in step 3 walking every data value's attributes for each of some ten
thousand unbound fields. The elements' flags are a vector by index again, a step reads the children in place, and step 3
reads an index of each group's values' attributes by name, built on its first search (`Data::by_attribute`). What
remains is taken without further work: under two milliseconds on the slowest form, in a stage that runs beside the
bring-up (ADR 3918).

No form's node count changed. Seven bound more nodes, each a reference that matched nothing now binding the node page
199 makes, or an attribute: `xfa_issue14071` 63 to 324 (its 137 `dataRef`s, `$.Year` and `$.Month` among them, in
repeated subforms whose data is absent), `xfa_bug1720888` 29 to 103, `xfa_issue13556` 60 to 83 (which also declines 21
references through a data value or past the next instance), `xfa_bug1717668_4` 467 to 481, `xfa_issue13994` 95 to 107,
`xfa_issue13679` 654 to 665, `xfa_dhl_shipment` 336 to 337.
