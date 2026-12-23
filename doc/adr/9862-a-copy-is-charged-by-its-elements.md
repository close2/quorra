# 9862 — A copy out of an FDF file is charged by its elements, to one allowance of the file

Status: accepted. Session 3244. Review 3243 finding C02. Amends ADRs 1223, 1239 and 9799. Clause: ISO 32000-2 §12.7.8.3.2.

## Context

A value crosses from an FDF file by being copied. One entry's copy was bounded in the references it follows and in its stream
bytes, not in its elements; a `/V` that is an array was charged for its outermost elements alone, and `/AP`, `/A`, `/AA` and an
annotation's dictionary for none. Any number of fields may name one object, each with a copy of its own. A file of two megabytes
could ask for a hundred gigabytes.

## Decision

`carry`, the one function that copies, charges every array element and every dictionary entry before it copies it, at the size it
is held in. The allowance is 64 MiB for the outermost FDF file and everything embedded in it (`model/fdf-copied-bytes`). What a
copy shares with the file is not charged: a string's, a name's and a stream's own bytes.

A string that is decoded or rewritten for each field that names it is a copy too, and is charged there: `/V` under a Unicode
`/Encoding`, `/RV`, and the names of an `/APRef`. A `/V` in the default encoding is now shared and not copied.

The pages of a supplied file (Table 253's `/F`) are copied by the same function under one allowance of the supply, their decoded
content included, and a page two fields name is copied once.

An entry past the allowance is refused whole and named on its field; the file's report names the cut once. The fields go on being
listed: only what needs copying is refused, so a text value after the cut still arrives.

The text allowance (`model/fdf-text-bytes`) was not used for this. A cut of it stops the listing of fields, which is right for
names and wrong for one button's artwork.

## Consequences

A comments file whose ink strokes hold more than about two and a half million numbers loses the annotations past that, by name.
