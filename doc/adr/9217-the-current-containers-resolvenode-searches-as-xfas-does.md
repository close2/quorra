# 9217 — The current container's `resolveNode` searches as `xfa`'s does

Session 3127. Status: **accepted, built** (`pdf-script`'s `engine/xfa.rs`: `resolved`;
`tests/xfa_javascript.rs`: `the_current_containers_resolve_node_searches_as_xfas_does`). Review
2487's H01. Context: ADRs 2545, 8006; XFA 3.3 pages 90, 106–108, 114 and 413.

## The question

`xfa.resolveNode("Tax")` ran page 114's search from the script's container, while
`this.resolveNode("Tax")` — and the naked `resolveNode("Tax")`, which page 413 makes the same call
— read `Tax` among the container's children only. A calculation that names a sibling through
`this` was lost, and through `resolveNodes` it summed an empty list without a word. Which reading
does XFA 3.3 give?

## The decision

**Page 107 gives the current container `xfa`'s reading.** It says that for the basic object
references of page 90 the method of any node can be used, and that for the relative references of
page 108 a script must use the methods of the `$xfa` object or of the current container, "which is
accessible as the this object". So `resolved` asks the host for page 114's search (`from` absent)
both for `xfa` and when the container the method was called on is the run's own; on any other
container the expression is a basic reference, read down from that container, as before. The
worker's `ResolveFrom` question and the client's answer to it are unchanged: they already read a
path from a named container as that container's children.

**`this.resolveNode(...)` was not reached at all, and now is.** The global code's `this` is an
object whose prototype is the container (page 415), so the method found through it is called with
that object as its `this`, which `this_container` did not recognise: the call was refused as "a
container's method called on something that is not one". The run now knows its global `this`
(`Run::global_this`) and reads it as the current container, as it already read the scope of naked
references.

## Consequences

- The existing test that expected `resolveNode('Units')` from `Total` to be null encoded the
  children-only reading; it now expects the sibling's value. The new test pins both halves: the
  current container's method finds a sibling and agrees with `xfa`'s, and a container handed to
  the script reads within itself.
- A container obtained elsewhere that *is* the script's own container searches as `this` does,
  since it is the same node.
