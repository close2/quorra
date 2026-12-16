# 8006 — A naked member of `this` is the current container's, ahead of a container of that name

Session 2975. Status: **accepted**. Finding 2487-H02. Context: ADR 2545 (the form realm). Clause: XFA 3.3
page 413, *Naked References in JavaScript*.

## Decision

Page 413: any property of `this` "may also be referred to by the property name alone", and naked references
"are resolved using the normal XFA-SOM rules". The form realm resolved a naked name only as a container, so
`rawValue`, `isNull`, `resolveNode` and `resolveNodes` written alone ended in `ReferenceError`.

The `with` scope's `has`, `get` and `set` traps now answer these four — the members the realm offers on a
container — as the current container's, read and assigned exactly as `this.<name>` is (`node_get`, `node_set`).

**Precedence, a choice the page does not state outright**: the member comes first, ahead of a container SOM's
search would find under the same name. SOM's search looks at the current container before any other node, and
`this.<name>` already reads a member before a child, so `y` ≡ `this.y` holds exactly only this way.

Names past the four (`presence`, `y` …) are not answered by the scope: answering `has` for a name the realm
does not offer would route a script's own undeclared global of that name to a refusal. They end, as before, in
the engine's `ReferenceError`, which names them.

Test: `a_naked_member_of_the_current_container_is_its_own` (`crates/pdf-script/tests/xfa_javascript.rs`).

A method reached by its naked name (`resolveNode('…')`) is called with the `with` statement's object as its
`this` (ECMA-262's `WithBaseObject`), which is the scope of naked references; the realm reads that object as the
current container, since page 413 makes the call `this.resolveNode('…')`.
