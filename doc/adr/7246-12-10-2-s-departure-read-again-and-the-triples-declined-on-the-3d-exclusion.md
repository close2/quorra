# 7246 — §12.10.2's departure read again, and the triples declined on the 3D exclusion

Session 2880, a clause round. Status: **accepted**. Row: §12.10.2 (`departed`). Context: ADR 1918,
which decided the departure, and the eight ADRs `cargo run -q -p conformance --bin departures` lists
since (1958, 2126, 2439, 2564, 3030, 3061, 3799, 6069); the owner's A271; Issues #284, #358, #533 and
#534 in `doc/errata/`.

## The reading

Table 269's `/GPTS`: "When defining a projected coordinate system, this array contains values in a
planar projected coordinate space as eastings and northings." No erratum touches that sentence;
#284 adds `RichMedia` to the `Geospatial3D` triples condition and nothing else in the cell.

The same entry's earlier definition is held: Adobe's supplement at `ExtensionLevel` 3
(`doc/md/AdobeSupplement-EL3-2008.md`, Table 8.111a) has `/GPTS` as points in geographic space as
degrees of latitude and longitude for every system, beside a parenthetical that every projected
system includes an underlying geographic one, which Table 269 kept as NOTE 2. No ADR on
the row had read it. It explains why the census's 158 projected maps all write degrees; under
principle 5 it is evidence about the producers, not a definition, so the reading stays a departure.

## Decision

1. **The departure holds as ADR 1918 argued it**, on A271. None of the eight later ADRs adds a file
   writing eastings and northings, an owner answer or an erratum; 3030 and 3061 widen where a
   measure is reached, in pairs, and 1958 and 3799 build on the registration. The note gains the
   supplement's sentence as the producers' reason and loses its re-reading sentences.
2. **The `Geospatial3D` triples are declined for a reason that matches `CLAUDE.md` as it reads now.**
   The note and `measurement.rs` said the annotations carrying them are clause 13's and excluded;
   the clause-13 entry excludes playing video and rendering U3D or PRC artwork, and keeps a still
   page's media appearance in scope. The triples belong to a 3D (Table 309) or `RichMedia` (Table
   333) annotation's `/GEO`, whose `/LPTS` lie "in the 3D annotation view world coordinate space",
   which exists only where that artwork is drawn. That is the exclusion that declines them. Every
   measure this tree reads (§12.9's `/VP`, an image's, a form's or an appearance stream's
   `/Measure`, ADRs 3030 and 3061) is outside the condition, so `pairs` is what the table states
   for them.
3. **Reopened by** a file writing eastings and northings inside ±90 by ±180, or an owner answer.

## Consequences

- Doc comments only in `crates/pdf-model/src/measurement.rs`; no behaviour changes.
- `doc/errata-read.md`'s #284 row keeps its earlier wording, because it is a record.
