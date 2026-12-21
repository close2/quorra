# 9320 — What `Matrix2D` is before its first read, stated

Status: accepted. Session 3140. Answers review 2387's Y28. Amends ADR 3933.

## Context

ADR 3933 defines the global `Matrix2D` as a configurable accessor until its first read or write, and states one
cost: the property descriptor shows an accessor. Review 2387 found three more differences from the eager
binding, which is a writable, enumerable, non-configurable data property:

1. `delete Matrix2D` succeeds before the first read, because the accessor is configurable.
2. A document's own `let Matrix2D` is accepted. ECMA-262's `GlobalDeclarationInstantiation` refuses a lexical
   name only where the global property is not configurable (`HasRestrictedGlobalProperty`).
3. After `Object.freeze(this)`, the first `new Matrix2D()` throws a `TypeError`. `CanDeclareGlobalFunction`
   refuses a declaration over a property that is not configurable, and freezing makes the accessor so.

## Decision

The differences are kept and stated here. Each is pinned by a test, so any change to them is seen. Each one
needs a document to delete, redeclare or freeze a global that the reference's one example (ADR 3010) only
constructs. In each case the engine answers the document's own action truthfully, by the language's rules for the
property as it stands. Matching the eager binding exactly would need a non-configurable accessor that keeps a
cached function forever. That accessor would still differ from the eager binding, in its descriptor and in a
write after a freeze. It would also give up the replacement by the declaration's own binding, which ADR 3933's
first test checks.

Tests: `pdf-script` `matrix2d::before_its_first_read_the_matrix_is_a_configurable_accessor`,
`a_global_frozen_before_the_first_read_has_no_matrix_to_construct`, and
`a_write_before_the_first_read_replaces_the_matrix`. The last now checks that the written value stands as a data
property, which a missing setter would not give.
