# 9406 — A datum the EPSG Dataset names is one datum by any of its names

Status: accepted. Answers review 2377's M04; amends ADR 1958's datum identity and ADR 3821's table.
Esri's names are carried by the owner's `doc/questions/A2650`, with Esri's licence beside the Dataset's
terms (ADR 9809).

## Context

§12.10.3 lets `/GCS` and `/DCS` state a system as a WKT string or an EPSG code, and §12.10.4's own
EXAMPLE 1 writes ESRI's WKT: `DATUM["D_North_American_1983", SPHEROID["GRS_1980", …]]`. A `/DCS` of
`/EPSG 4269` resolves through the carried Dataset to datum 6269, "North American Datum 1983". Datum
identity compared reduced spellings, with only WGS 84's aliased, so the clause's example and the code
for its own datum were two datums and the position was refused with `DatumTransformation`, though
no transformation is asked for: it is one datum on one ellipsoid.

The review asked for identity from a WKT's `AUTHORITY`/`ID` where stated, and not a longer spelling
list of our own. EXAMPLE 1 states no authority, so an identity from the string alone cannot reach
it; what can is the registry's own record of the datum's other names.

## Decision

1. `tools/epsg-table.py` writes, beside each datum it carries, the datum's aliases: the Dataset's own
   (`alias_name.sql`, source `EPSG`) and Esri's (`esri.sql`'s `alias_name` rows, source `ESRI`, which
   PROJ generates from Esri's projection-engine tables). Names and codes only; `--check` holds the
   file to the sources as before.
2. `epsg::datum_named` answers the one carried datum a reduced name names — its own name or an alias
   — and only where that datum's ellipsoid is the one the string states, to a millimetre and `1/f`
   to 1e-6, ADR 1958's rule that a datum's name on another figure is not that datum. A name two datums
   share names neither.
3. `Datum::of` reads such a name as the datum's code. The WGS 84 spellings keep their own rule first.

## Consequences and what is left

- The table grows by the aliases of the 700 datums it carries (`tools/epsg-table.py` prints the count).
- A WKT's `AUTHORITY`/`ID` on its `DATUM` is still not read: a string that states one and a name no
  table knows remains identified by its spelling. Reading it is the next step, from ISO 19162.
- Esri's names come under the Apache License 2.0 of Esri's tables through PROJ; `LICENSE-ESRI` is
  that licence and `NOTICE` section 9 the acknowledgement (ADR 9809).
