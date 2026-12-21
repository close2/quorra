# 9282 — A new handle's restriction defaults are said as they are

Status: accepted. Session 3135. Answers review 2388's Y15.

## Context

`RestrictionPolicy::default` holds every operation `off` but `/Enforce` at `warn` (ADR 2840) and
the read-only change at `on` (ADR 4007). `quorra.h` said `OFF` was the default for every operation
and that a new settings handle held every restriction off, so a C host author would read the
read-only level wrong. `command.rs`'s own comment already stated the two exceptions.

## Decision

Both `quorra.h` comments name the two exceptions by their constants. The assertion messages in
`quorra-gtk`'s and `quorra-qt`'s argument tests, which say "every operation off" beside a
comparison with `RestrictionPolicy::default()`, are left to a round that owns those crates.
