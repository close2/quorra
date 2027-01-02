# 11742 — What a mark leaves of a line is still a line

Status: accepted and built. Session 3565. Amends ADR 1195, which writes every cut stroke as the outline it paints. Clauses: ISO 32000-2 §8.5.3.2, §10.7.5, §12.5.6.23.
Code: `crates/pdf-transform/src/redact/painting.rs`.

## Context

A stroke a region meets was written back as its outline without the part under the region, and filled. That is the same area. It is not the same on a screen: §10.7.5's stroke
adjustment gives every line of one width the same dots, and a fill has none. A box over one cell of a table left its rule grey and two dots wide beside black neighbours of one dot.

## Decision

The line itself is cut at the region's edges, as one of no width already is (ADR 1363), and stroked again with the producer's width, colour and state. **That is taken where it
marks exactly what is left of the outline**: its own outline keeps clear of every region, and covers the same area as the outline that was cut. This holds for what tables and frames are
made of, lines that a region goes straight across, with flat ends, with joins elsewhere, closed or dashed. Where it does not hold the outline is written as before: a region that covers half
the width, an edge that slants through the line, round or projecting ends, and a path that is filled and stroked as one object of a transparency group (§11.7.4.4).

## Consequences

The line keeps its own colour operators, so none has to be restated. The proof of the written page is the one there was: its painted paths are read a second time (ADR 9661), and the pages are
compared dot by dot (ADR 11741).

## Not chosen

- *Snapping the filled outline to dots here*: the dots are the device's, and the file does not know them.
- *The producer's stroke under a clip that leaves the region out*: the part under the region would still be in the file.
