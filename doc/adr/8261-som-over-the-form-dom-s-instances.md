# 8261 — SOM over the Form DOM's instances

Session 3007. Status: **accepted**. Context: ADR 8253 resolved a SOM expression over the template
and declined, by name, an index counting the instances of a container that may repeat; ADR 8254
resolved a leader's target with it. This reads XFA 3.3 chapter 3 pages 100–103 and 114–120 and
page 360, and moves no ISO 32000-2 ledger row.

## What the pages state

- Page 101: `[n]` selects among "multiple nodes with the same name" as children of one parent —
  in the Form DOM, the instances.
- Pages 115–116: "When scope-matching, if an unqualified reference is made without specifying an
  index, the index of the container is also used"; references outside the range fail ("it is an
  error"); one exception, "that single occurrence is always found".
- Pages 117–119: the same holds at every level — each later step without an index borrows the
  index of "the corresponding node on the way up the tree", and "it makes no difference whether or
  not a particular node on the way up has the same name". Below the container, and where "there
  is no way to infer an index", `[0]` is used. Page 120's Example 3.42: by class, the index is
  copied "from the corresponding level in the current object's full name".
- Page 120: `[-nnn]` and `[+nnn]` are "nnn less (more) than what it would have been", relative to
  the unadorned — possibly inferred — reference, and "cannot be used in fully-qualified SOM
  expressions".
- Page 360: a break target is "an object of the correct type matching the … SOM expression": one
  object.

## The decision

- **One grammar over two trees.** `template/som.rs` reads an expression once and resolves it over
  a `Tree`: the template (`Template::resolve_from`, kept for callers with no Form DOM) or the Form
  DOM's instances (`FormDom::resolve_from`). A Form DOM node's children are its container's members
  in document order, each container member standing for its instances among the node's own; draws
  and content areas, which the merge does not copy, are children of the instance that holds them.
- **Inference at every level** (pages 115–120), on both trees: the levels of the container's own
  name, transparent nodes skipped (page 94), lined up with the steps from the level where the first
  matched. ADR 8253 inferred the first step's index only, and took `[0]` for the rest — wrong for
  Example 3.41, now a test. The single-occurrence exception holds for a node that stands for one
  instance; in the template a lone container that may repeat is no single occurrence.
- **Relative indexes are built**: arithmetic on the unadorned index, no script engine. In a
  qualified expression they stay declined (`RelativeIndex`), now with page 120's reason.
- **`[*]` and predicates stay declined.** `[*]` selects several; page 360 asks for one object and
  names no rule choosing among several. A predicate is a script.
- **Layout.** `Scope::resolve` takes the template's answer wherever an index counts nodes that
  each stand for one instance (ADR 8253's premise), and resolves over the Form DOM where the
  template declines for an instance count — the object being laid down is a Form DOM node.
  `leaders::instances` does the same: a template container's targets in the template, and only
  where those decline for an instance count, each of that container's Form DOM nodes. A layout's
  own leader instance is in no Form DOM; its targets are resolved in the template.

## The cost

Resolving over instances is linear in the siblings searched, as over the template; the bound is
ADR 8253's (1024 bytes, 64 steps, 2¹⁸ visits, an explicit stack). The Form DOM is consulted only
for targets the template declines, so a form without one pays nothing at launch.
