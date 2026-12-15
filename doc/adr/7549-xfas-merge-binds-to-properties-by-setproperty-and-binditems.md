# 7549 — XFA's merge binds to properties: `setProperty` copies, `bindItems` makes a field's items

Session 2918. Status: **accepted**, built in `crates/xfa-form/src/merge/properties.rs` (`Merge::bind_properties`,
`Property`, `BoundItems`, `FormDom::draw_properties`), read from the template in `crates/xfa-form/src/template.rs`
(`SetProperty`, `BindItems`) and applied by `crates/xfa-form/src/layout.rs`. Context: XFA 3.3 pages 210–213 (step
5), 202–210 (steps 3 and 4), 243 (the record cycle); ADRs 3917, 7533, 7541. Tests: `xfa-form`
`merge::properties::tests` (thirteen, each naming its page) and three in `layout::tests`.

## Context

Steps 1 to 4 bind data to each form node's `value` and adjust the Data DOM. Step 5 (page 210) updates the other
properties of form nodes from data values, under `setProperty` (pages 210–212) and `bindItems` (pages 212–213).
The pages state the rules the module comment of `merge/properties.rs` lists one by one; three points needed a
decision because the pages leave them open or this tree cannot follow them.

## Decision

1. **Where a `setProperty`'s `ref` is resolved.** Page 211 evaluates it "in the context of its parent (which is
   its container)", a Form DOM node, so a relative expression is a Form DOM search; this tree's SOM resolver walks
   the Data DOM only. A `ref` qualified by `$data`, `xfa.datasets.data`, `!data` or `$record` names the same node
   from any context and is followed; any other is declined by name. A `connection` (a web service) is declined by
   name: this reader accesses none. A `bindItems`'s relative `ref` is evaluated from the field's bound data node,
   which page 212 states, so it is followed; its `valueRef` and `labelRef` are followed as relative names, and
   `..` (which page 212 allows there) is declined by name.
2. **Choices where the pages are silent**, each a choice and not a derivation: a `ref` naming nothing copies
   nothing and the property stays the template's (there is no data to snapshot); several copies into one target
   are kept in document order and the one applied is the last; a `labelRef` naming nothing in a member gives the
   value as the label, as page 212 does where there is no `labelRef`; a member with no value makes no item, said by
   name. A copy into `value` is kept among the copies and not written over the bound value, so step 4's default data
   and the `datasets` writer read the binding as before; the layout displays the copy.
3. **A snapshot for `bindItems`.** Page 212 makes `bindItems` a true binding, so that a later change to the data
   propagates into the items. Nothing in this program changes the data nodes a `bindItems` set names once the merge is
   done, so the items made at the merge are the items the binding would hold; the day something does, the binding
   is owed.

Step 5 runs in each record's pass after step 4 (pages 203, 210 and 243), so it reads a moved node under its new
parent and a made node holding its field's default. Every `setProperty` and `bindItems` read and every item made is
counted against `MAX_PROPERTY_COPIES` (principle 3); past it nothing more is copied and the merge says so.

## Consequences

The layout sets a draw's or a text field's copied `value`, a copied `font.typeface` and `font.size`, and a choice
list's displayed label from the bound items. It names each other copy (`assist.toolTip`, `caption.*`, `border.*`,
…) in `Layout::declined` as `<object>.<target>`, and a check button's bound items, whose on and off values it reads
from the template's. Left: a Form DOM SOM resolver (relative `setProperty` references), `..` in `valueRef`, an
incremental merge that a bind-related copy may affect (page 211, step 8), the other targets' drawing.
