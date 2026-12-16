# 7957 — A rounding in the last unit carries into the units before it

Session 2969. Status: **accepted and built** (`format`, `carry` and `Quanta` in
`crates/pdf-model/src/measurement.rs`; test
`a_rounding_in_the_last_unit_carries_into_the_units_before_it`). Answers
`doc/reviews/2377-measurement-and-geospatial-audit` M01.

ISO 32000-2 §12.9.2 walks a number format array from the coarsest unit to the finest. Step d)
formats the last leftover "as specified by the RD, F, D, and FD entries of the last dictionary", and
step e) multiplies each dictionary's `/C` "by the fractional result from the previous step", so a
dictionary's `/C` is how many of its units make one of the unit before it. The walk pushed each
unit's whole number before the last had been rounded, so 2.999 ft under `[ft, in /F /F /D 8]` was
"2 ft 12 in": twelve inches beside a `/C` of 12 that makes them a foot. The clause's EXAMPLE writes
every unit below the next coarser one ("1 mi 2,378 ft 7 5/8 in").

The walk now keeps the whole numbers until the last leftover has been rounded once, at its own
precision (`/D` steps of a fraction, ten to the places of a decimal, a whole unit for `R` and `T`).
A rounding that reaches one `/C` of the unit before is carried into it, and on into each coarser
unit it fills, but never past the first, whose `/C` converts from the measurement's own units. The
finer units the carry leaves at nothing are dropped, which is step c) read on the rounded value:
the coarser unit has no fractional portion left. A last leftover that rounds to nothing is dropped
the same way, so the multiplication's representation noise (0.1 mi is 528.000 000 000 000 1 ft) is
not written as "0 in". The carry is exact where `/C` is a whole number of steps, as every unit of
the EXAMPLE is; otherwise what remains is rounded to the last dictionary's precision again.

The cost: a last unit whose rounding is zero is no longer written ("2 ft", not "2 ft 0 in"). That
is what step c) says of a value with no fractional portion at the precision the file asked for.
