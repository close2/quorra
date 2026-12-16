# 8007 — A container's number is held by the realm against the object's identity

Session 2975. Status: **accepted**. Finding 2487-H03. Context: ADR 2545. Clause: XFA 3.3 page 414 (dependency
analysis), ECMA-262's Proxy internal methods (a trap left undefined forwards to the target).

## Decision

A container object was a Proxy with `get` and `set` traps whose target held the container's number under a
symbol; a `resolveNodes` list held its index under the same symbol. Every other internal method forwarded to the
target, so `Reflect.ownKeys` handed a script the symbol, and with it a script could rewrite a container's
number, forge a `this`, and pass a list where a container was expected. A read through a rewritten number
reached the host as a value question with no `resolve` before it, so the calculation's dependency on that
container was never recorded.

The numbers now never enter the engine's heap. `Run` maps each container object — the proxy and its empty
target — and each list object to its number or index in `HashMap`s keyed by `JsObject`'s identity (Boa hashes a
`JsObject` by its pointer). A method's `this` is looked up there; an object the realm did not hand out is
refused by name ("a container's method called on something that is not one", "a list's item called on
something that is not a list"). Nothing a script can enumerate, define or delete on the objects carries a
number.

## Cost

Two maps per run, bounded by `MAX_NODES_HELD` containers (two entries each) and by the lists a run makes, both
dropped with the run. Test: `no_script_reads_or_rewrites_a_containers_number`.
