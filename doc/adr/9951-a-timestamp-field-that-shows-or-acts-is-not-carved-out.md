# 9951 — A timestamp whose field shows or does something is a signature applied

Status: accepted. Sessions 3268 and 3271. Audit 3266 findings C01 and C07, audit 3270 findings C01 and C04. Clauses: ISO
32000-2 §12.8.2.2.2, §12.8.5, §12.5.5, §12.5.6.19.

## Context

Table 257 has a reader disregard an update that holds "only the data necessary to add" a document security store
"and/or document timestamps". The comparison takes the timestamp's dictionary, its field and the field's widget for
that data. The timestamp itself is not verified there: anybody can write a dictionary that calls itself one. So
whatever its widget may show is what an attacker may lay over a document certified against every change, and the
attacker's page is reported as no change at all.

A widget shows its appearance (§12.5.5), and `/MK` gives it a border, a background and a caption (Table 192). `/A` and
`/AA` give it actions (Table 191).

## Decision

1. **A timestamp's field is carved out only where nothing of it shows or acts.** It states no `/A` and no `/AA`. If its
   `/Rect` covers an area, it states no appearance and no `/MK` entry but `/R`. If its `/Rect` has no extent, nothing
   it states is shown, since §12.5.5 maps an appearance onto the rectangle, and the appearance is part of the data.
2. **A signature field the signed revision held is carved out only where it gained the timestamp as its value** and its
   appearance is what it was: neither given, nor changed, nor taken away.
3. **Otherwise the timestamp is a signature applied**: its field, every widget of it and its dictionary together. Level 1
   refuses that and levels 2 and 3 permit it, as Table 257 has them permit signing.

## What the standard leaves open

§12.8.5 does not say whether a document timestamp may have a visible appearance, and Table 257 does not say whether one
is "necessary". The choice is this reader's. A timestamp needs none to be verified, and the usual producers write a
widget with no extent.

## Not chosen

Requiring the timestamp to verify first. Whether it does depends on the certificates a reader trusts, and the
comparison of two revisions is a statement about the file.

Disregarding a seal by its appearance stream, on the ground that §12.5.5 makes a stream how any widget is shown. To tell
a small seal from a new paragraph is to interpret the stream, which this crate does not do.

## Consequences

A document certified at level 1 and then timestamped with a visible seal is reported as changed in a way the level does
not permit. The census of signed files (ADR 9829) says whether any at hand is one.
