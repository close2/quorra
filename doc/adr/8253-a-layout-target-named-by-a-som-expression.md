# 8253 — A layout target named by a SOM expression

Session 3006. Status: **accepted**. Context: ADR 8230 took an overflow target named by `#` and an
XML ID and declined every SOM-named break target, overflow target, leader and trailer by name. It
reads XFA 3.3 chapter 3's *Scripting Object Model* (pages 86–121) and pages 322, 360–361, 366 and
791, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 360: a break's target is "either an XML ID or a SOM expression", and "\[t]he expression is
evaluated in the context of the object that is currently being laid down". Page 361: a target
that does not begin with `#` "is evaluated as a SOM expression". Page 322: a leader or trailer
list's target that is no XML ID is "interpreted as SOM expressions". Page 114: an unqualified
reference searches the container's children, then "\[t]he container and siblings of the
container", then the parent and its siblings, and so "up to the root"; it fails where the root is
reached without a match, or where a later term matches nothing. Pages 94–95: a nameless object is
transparent, and an `area` always is. Page 96: `#class` reaches "all objects, whether they are
transparent or not", its index counting "true siblings of that class". Page 119: where "there is
no way to infer an index,\[0] is used". Pages 115–116: an unqualified reference without an index
takes the index of the container, or of the ancestor at the level where it matches.

## The construction

- **One resolver, one module.** `template/som.rs` holds chapter 3 as far as the template answers
  it: `Template::resolve` (an XFAF field name, pages 72–73), `unqualified` and `named_within`
  (scripts), and `resolve_from(here, expression)` for layout targets. A node is a container, a
  `draw` or a page area's `contentArea` (`SomNode`); children are a container's members in document
  order.
- **The tree.** The template answers for the Form DOM where they have one shape: the page set, its
  page areas and content areas are copied once, and a subform whose `occur` is exactly one has one
  instance. An index that would count instances of a container that may repeat — stated, or
  inferred at the matching level — is declined (`RepeatingInstances`, `InferredIndex`): only the
  Form DOM could answer. Example 3.39's static spreadsheet infers its index from the template.
- **Grammar followed**: names and `#class` with `[n]`; `$` (page 109); `$template`, `$form` and their
  `xfa.` forms (page 91). **Declined by name**: another DOM's shortcut, `..`, `[*]` and predicates,
  `[+n]`/`[-n]`, `#proto`, text that is no expression (page 227's `som(...)` among it).
- **The bound.** 1024 bytes, 64 steps, 2¹⁸ visited nodes per resolution; a transparent subtree is
  walked with an explicit stack.
- **The moment.** The pager resolves a break's target when the break is taken and an overflow's
  when the cut is, in the context of the container that states it (page 360's object being laid
  down). An overflow target is no longer declined where its subform is laid out; it is said only
  where a cut reaches it. The census's targets are all page areas and content areas, which the
  template answers without an instance count, so the moment does not change the answer.
- **The type.** A break's `targetType` must match the node found (page 361); an overflow target
  takes a page area or a content area (page 791). A target naming nothing of its type is warned of
  as an XML ID naming nothing was.

## What is still declined, by name

The constructions above, and a SOM-named target in a `proto`, which `resolve_from` does not reach
(the template keeps a `proto`'s containers out of the form's tree).
