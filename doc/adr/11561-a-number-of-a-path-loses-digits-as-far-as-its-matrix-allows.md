# 11561 — A number of a path loses digits as far as its matrix allows

Status: accepted and built. Session 3536. Builds `--paths shorten` of ADR 11056 point 7, as `doc/questions/A2952` answers Q2952. What is touched is ADR 11562, how it is checked ADR 11563.
Clauses: ISO 32000-2 §7.3.3, §7.7.3.3, §8.3.3, §8.3.4, §8.5.2.1, §8.10.1.

## Context

The owner allows points to move by 0.005 of a point, *measured on the finished page, after any scaling*. A path's numbers are in the units of its content stream, and what they mean on the page is decided by
every matrix before them. So a fixed count of digits is wrong both ways: two are too few under a `cm` that enlarges ten times, and more than needed under one that makes smaller.

## Decision

1. **The bound is a distance, 0.005 of a point, in any direction.** Under the matrix *(a b c d e f)*, a point off by *x* and *y* lands off by *x·(a, b) + y·(c, d)*. The two axes are given equal shares of the way,
   and the longer diagonal of the box the point can lie in is what may not pass the bound. This holds under a skew and a turn, where a bound for each axis alone would not.
   With no scaling each axis may be off by 0.0035: two digits after the point where they come that near, three where not.
2. **The matrix is all that stands before the path**: `/UserUnit`, each `cm` within its `q` and `Q`, the `/Matrix` of each form.
3. **A form counts where it is largest.** Its own matrices are multiplied exactly; from one form to the next the largest lengthening (the greater singular value) is handed on. That is never less than the truth, and a
   form that a thousand ways lead to is still read once. A form that leads to itself has no largest and stays.
4. **Each number is written by its own value**, never by its distance from the one before. All operands of `m`, `l`, `c`, `v` and `y` are places, so errors do not add up, upright lines stay upright, and what met
   still meets.
5. **`re` has one sum in it**: its far corner is *x* + width. The far corner is therefore written as a place is, and the width is what leads there from the corner as it now stands. Two rectangles that touched touch.
6. **What had an extent keeps one.** A subpath that is one single point is painted by its own rule or not at all (§8.5.3.2), and an area without height differs from one with little. Where the full bound would make such
   a thing, a tenth of it is tried, then a hundredth, then the path stays. What was a single point stays one.
7. **How a number is written**: digits and one PERIOD, no zero before it, never `-0`, never an exponent, which §7.3.3 does not know. Only a number that becomes shorter is written anew.

## Not chosen

- *0.005 along each axis*: the corner of that box is 0.0071 away, which the answer does not allow.
- *The nearest place on a finer grid for the whole page*, as printers' drivers do: it needs a new matrix before every path, and the producer's structure is lost.

## What it costs

A form used once large and a hundred times small keeps the digits of the large one.
