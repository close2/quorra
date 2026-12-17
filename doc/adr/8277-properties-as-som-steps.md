# 8277 — Properties as SOM steps, and `parent`

Session 3009. Status: **accepted**. Context: ADRs 8253 and 8261 resolve a layout target's SOM
expression over the template and over the Form DOM's instances; a step naming a property — `parent`
first among them — matched no node and read as page 114's failure. This reads XFA 3.3 chapter 3
pages 96–99, 103 and 114, page 360 and chapter 17's syntax summaries, and moves no ISO 32000-2
ledger row.

## What the pages state

- Page 97: "Attributes are accessed using the same syntax as elements"; page 98: every subform and
  field "has a locale property" whether or not the XML states it, and "It is beyond the scope of
  this specification to describe the properties possessed by different nodes in different DOMs".
- Pages 98–99 (Examples 3.18 and 3.19): `$template.Detail.x` is the field named `x`, because XFA SOM
  "resolves the name clash in favor of the explicit naming"; `.#x` and `.#name` name the property.
- Page 103: "Every object except the xfa object has a property called parent that points to the
  object's parent node", which goes "back up the tree one level", in "any DOM"; the `xfa` object's
  parent is null. Page 114: "Use "$.parent", "$.parent.parent", and so on to climb levels in the
  tree. It is possible to climb all the way to the root."
- Page 360: a break target names "an object" to lay out to.

## Decision

1. **`parent` climbs** (`template/som.rs`, both trees): wherever a step matches no child, `parent`
   or `#parent` is the node above — a draw's or content area's holder, the template or form object
   above a top-level subform, and `xfa` above that, which is another DOM (page 91) and declined as
   such. An explicitly named child called `parent` wins (page 98). A property is one node, so
   `[0]` is the only index that names it (page 97: "it is never necessary to use
   array-subscripting when referring to attributes").
2. **Unqualified**, the container's own properties come after its children in page 114's first
   level, `parent` among them, and each later level's properties after its named nodes.
3. **After a climb no index is inferred.** Pages 115–119 line a step up with the container's own
   name level by level; a climb breaks that line, so an unstated index is `[0]` (page 119's "no
   way to infer an index") and a relative one moves from `[0]`. A choice where the pages are
   silent.
4. **Any other property is declined by name** (`Construct::Property`), and so is an expression
   that ends on the template or form object: each names a value or a node that is no container,
   draw or content area, and page 360 lays out to an object. A property is known by chapter 17's
   "Properties:" blocks for the nine classes the trees hold (`template/som/properties.rs`), a
   subform's `pageSet` left out as a container of its own. The scripting properties a host adds
   are not listed, per page 98, and a step naming one names nothing.
5. **Not built**: a step *through* a property (`$.border.parent`, `$.occur.max`) is declined at the
   property; no layout needs one, and following it would need property nodes the trees do not
   hold.
