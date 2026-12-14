# 7350 — XFA's merge creates data nodes: the construction planned

**Amended 2026-12-14: built by ADR 7437**, which departs from this plan in one place (an exclusion group's made node is a data value, page 196).

Session 2893. Status: **deferred** (the construction planned below; reopened by the round that takes `doc/todo/78`
section 4a's second round, which owns `merge.rs` with this as its subject). Context: XFA 3.3 chapter 4, "Explicit
Data References" (page 199) and "Match Attributes (Step 3)" (page 202); ADRs 3917, 7261, 7285.
Code it would touch: `crates/xfa-form/src/merge.rs` (`Data`, `Merge::find`, `Merge::resolve`, `Merge::make`).

## The reading

- **Page 199.** Where a `dataRef`'s SOM expression matches no data node, the binding process creates one with default
  properties, and creates any ancestor the expression names that does not exist, so that the new node sits where the
  expression says. An expression containing `..` cannot create a node: it is ambiguous, and the attempt fails (the merge
  already declines it by name). A `[*]` step makes one more instance of what it matches, and where it matches nothing
  it stands for index 0.
- **Page 202.** After every earlier step, a field or exclusion group still unbound is matched once more, against
  attributes of data values (never of data groups) named as it is; an attribute some explicit reference already bound is
  excluded. The data loader represents a loaded attribute as a data value whose `contentType` is `metadata`, and every
  earlier step ignores such nodes (page 181).

## Why it is not built in this session

Both constructions bind a form node to a data node **the `datasets` packet's XML does not hold as an element**: a node
the merge made, or an attribute. `Data` borrows the packet's `xml::Tree`, and every data index in the merge — `scopes`,
`find`'s name lookup, `resolve`'s steps, `consume`, `is_group`, `FormNode::data` — is an index into that tree. So the
first step is a data-node identity wider than an element (an element, a node the merge made under a parent with a name
and a kind, or an attribute of an element), threaded through every one of those paths; the two rules are then small.
That is a change to the whole of `Data`, and a round that does it should own `merge.rs` without another subject.

## The construction

1. `DataNode` = element index | created (index into a `created` list on `Data`: parent, name, group or value) |
   attribute (element index, attribute name). `FormNode::data` holds it; `NodeView` exposes none of it, so no host type
   changes. A created node is consumed like any other (page 200) and found by a later `resolve` through the same
   steps, so two references to one absent path bind one created node.
2. `resolve` returns where it stopped as well as what it found; `find`'s `dataRef` branch, given nothing unbound,
   creates the missing tail — each named step a group, the last a group for a subform or exclusion group and a value
   for a field — with `[*]` making one more instance and an absent `[*]` read as `[0]`.
3. A trial instance (ADR 7261) that is taken back takes its created nodes back with it: `Mark` gains their count.
4. Step 3 runs once, after the walk: for each unbound field or exclusion group whose `bind` is not `none`, the
   attributes of the data values in the scopes its direct match would search, nearest first, unbound by any explicit
   reference. Which scopes page 202 searches is not stated; the direct match's is the reading to argue in the round.
5. A created data value's content: "default properties" (page 199) makes it empty; whether the field's template
   default is then its value (page 182) is the question to settle from page 182 before building.

## Tests it owes

Page 199: an absent path created with its ancestors; a second reference binding the same created node; `[*]`'s next
instance and an absent `[*]` as `[0]`; a trial taken back leaving no created node. Page 202: Example 4.64's `apt` bound
to the `street` value's attribute; a data group's attribute not matched; an attribute an explicit reference bound not
matched again. `xfa_merge_cost` before and after.
