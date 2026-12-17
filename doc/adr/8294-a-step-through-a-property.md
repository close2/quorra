# 8294 — A SOM step through a property

Session 3011. Status: **accepted**. Context: ADR 8277 read properties as SOM steps and declined a
step *through* one (`$.border.parent`). This reads XFA 3.3 pages 96–103, 114 and 360 again, and moves
no ISO 32000-2 ledger row.

## What the pages state

- Page 97: properties are "accessed using the same syntax as elements"; page 98: "It is beyond the
  scope of this specification to describe the properties possessed by different nodes in different
  DOMs".
- Page 103: "Every object except the xfa object has a property called parent that points to the
  object's parent node". A property element is an object of the DOM it is in.
- Page 360: a target names "an object" to lay out to.

## Decision

1. **A property followed by `parent`** (or `#parent`, index `[0]` or none) is the node that holds the
   property: `$.border.parent` is `$`, `occur.parent` from a subform is the subform. It is an object a
   layout can use (page 360), so it is built in all four of the resolver's walks (qualified, page
   114's scope, its later steps, and after a climb).
2. **Anything else under a property stays declined** as `Construct::Property`: a step names one of
   the property's own properties or values, which is no object to lay out to, and the trees do not
   hold property nodes to know which names exist. A deeper chain (`$.border.edge.parent`) is declined
   at `edge` for the same reason.
