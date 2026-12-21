# 9400 — A collection's sort pairs `/S` and `/A` by position, a wrong-typed element keeping its slot

Status: accepted. Answers review 2378's A11.

## Context

Table 156 pairs the sort dictionary's `/S` and `/A` arrays by index: the `/A` entry at an index is
the direction of the `/S` field at the same index. `sort` dropped a non-name `/S` element and a
non-boolean `/A` element before pairing, so one wrong-typed element shifted every later direction
onto the wrong field, reversing its order.

## Decision

Both arrays are read with every slot kept — an unusable `/A` element as Table 156's default,
ascending — and paired; only then is a slot whose `/S` element names no field dropped. Each unusable
element is logged as `COLLECTION_ENTRY_UNUSABLE`. `Sort`'s shape does not change: `fields` and
`ascending` stay aligned by index after the pairing.
