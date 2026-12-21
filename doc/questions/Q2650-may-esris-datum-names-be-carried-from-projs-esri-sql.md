# Q2650 — May Esri's datum names be carried, from PROJ's `esri.sql`, beside the EPSG Dataset?

Source: round 3150, review 2377's M04 (ADR 9406).

## What the tree does now

§12.10.4's EXAMPLE 1 names its datum `D_North_American_1983`, Esri's spelling. To know that this is
EPSG datum 6269, which a `/DCS` of `/EPSG 4269` names, `tools/epsg-table.py` now writes each carried
datum's aliases into `crates/pdf-model/src/geospatial/epsg/dataset.rs`: the EPSG Dataset's own and
Esri's. Esri's come from `esri.sql` in the PROJ 9.9.0 archive the generator already pins, which PROJ
builds from Esri's projection-engine tables (published by Esri under the Apache License 2.0). Only
datum names are taken, about six hundred of them, each beside the EPSG code PROJ maps it to.

## The ask

Carry them as built, with the source and licence named in the generated file's header and in ADR
9406? *Recommendation: yes*, adding Esri's licence text beside `LICENSE-EPSG` if you want the notice
in the tree as well. The alternatives: fetch Esri's own tables rather than PROJ's derivation of them,
or carry only the Dataset's aliases — which leaves the clause's own EXAMPLE 1 refused.

## Meanwhile

Built and tested as recommended; nothing waits on the answer.
