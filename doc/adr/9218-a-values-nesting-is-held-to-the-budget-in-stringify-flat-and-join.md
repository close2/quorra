# 9218 — A value's nesting is held to the budget in `stringify`, `flat` and `join`

Session 3127. Status: **accepted, built** (`pdf-script`'s `engine/guard.rs`: `guard_json_stringify`,
`holder_tracker`, `property_list`, `guard_flat`, `nests`; `engine/mod.rs`: `Record::joining`;
`tests/fixtures.rs`: `a_deep_value_is_a_typed_stop_in_stringify_flat_and_join`). Review 2487's H04,
extending 2483's J05. Context: ADRs 1590, 4391; ECMA-262 sections 23.1.3.13, 23.1.3.18, 25.5.2.

## The question

Three of Boa 0.22's built-ins follow a value's nesting by recursing in Rust: `JSON.stringify`,
`Array.prototype.flat` and an array's `join` (with `toString` and `toLocaleString`, which reach it).
Boa's recursion limit counts the script's own calls, not a native calling a native, so an array
nested twenty thousand deep — built in a loop, with no deep text anywhere for ADR 4391's screen to
see — overflowed the stack: a lost worker, or an aborted process for the in-process engine. How is
each held to a bound, stopped by name?

## The decision

**Each is held to the nesting budget a script's text is held to, and past it the run stops with
`Exceeded::Nesting`, an engine error a `catch` passes over** (ADR 1590):

- **`join` and `toLocaleString`** convert an element by calling its own method, which for an array
  element is the guard again. The guard counts the calls under way in the run's record and stops
  past the budget; `toString` calls `join`, so one level counts once.
- **`flat`**: a depth past the budget is asked of the original as the budget itself. Above the last
  level either depth descends into every array element, so the levels the budget reaches come out
  exactly as the deeper call would make them. If the result still holds an array, the deeper call
  would have gone past the budget, and the run stops; if not, the result is the deeper call's.
  `IsArray` is asked of the realm's own `Array.isArray`, taken before any script runs.
- **`JSON.stringify`**: section 25.5.2.2 calls the replacer with the holder as `this` for every
  property before it serialises the value, so a replacer sees every container the serialisation
  enters, in order. The guard always passes a replacer of its own that keeps the chain of holders
  and stops past the budget, calling the script's replacer, where it gave one, with the same `this`
  and arguments.

**A property-list replacer is the one case that costs exactness, and the cost is chosen.** A replacer
function cannot reorder keys, so for an array replacer the guard's function returns, in place of each
object that is not an array, a plain object of the listed keys in the list's order, each read with
`Get`. Two things a script can observe differ from section 25.5.2: every listed key of an object is
read before the first is serialised (a getter's side effects are ordered against its siblings', not
against their descendants'), and a listed key that is an array index comes out first, since an
ordinary object enumerates index keys first. The alternative was an unbounded native recursion over
a value the script built, which is the defect; a reader loses nothing a form's script plausibly
relies on, and the deviation is written beside the code.

## Consequences

- One extra native call per serialised property, inside the step budget's slices.
- The test runs in a child process, as ADR 4391's does, so an overflow fails it rather than the
  suite; it was confirmed failing with the guards removed before they were installed.
