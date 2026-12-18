# 8565 — A FormCalc run holds a bounded number of string bytes, not only a bounded string

Session 3045. Status: **accepted**. Context: review 2480's F02, ADR 2482 (`Budget::CALCULATION`),
`CLAUDE.md` principle 3 ("Explicit memory and time budgets guard against decompression bombs, xref
cycles, and pathological content").

## The gap

`Budget` said it was "every ceiling one evaluation is held to", and its one memory ceiling,
`string_bytes`, bounds the longest string one expression produces. A variable holds a copy of what it
is given, so a script of about 450 KB inside the 100 000-step budget could grow one string to 1 MiB and
declare thirty thousand variables holding it: some 30 GiB, which inside the script worker is the
address-space limit ending the worker rather than a typed `Stop`.

## The decision

`Budget::held_bytes` bounds the bytes of string held at once by every open scope's variables, a
function's parameters and a loop's variable included. A value is counted when it is stored and
released when its variable is given another or its block ends; storing past the ceiling stops the run
with `Stop::Exceeded("held string bytes")`. `CALCULATION` holds sixteen mebibytes: sixteen values of
the longest length, far past what a field's calculation keeps.

Counting rather than sharing (`Rc<str>`) was chosen because it changes no public value type and bounds
the thing principle 3 names, memory, by a number. Transient values on the evaluation's own stack are
bounded by the parser's nesting bound times `string_bytes`, and what a host stores is the host's
ceiling (`HostError::Exceeded`). Review 2480's F03 (a step's time) is not this decision.

Tests: `pdf-formcalc` `chapter_25`'s `the_bytes_a_run_holds_are_bounded` (ten thousand 1 KiB variables
under a 64 KiB ceiling stop) and `a_value_leaves_the_count_when_its_block_ends_or_it_is_replaced`.
