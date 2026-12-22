# 9809 — The coordinate table's licences travel with it

Status: accepted. Session 3232. The owner's `doc/questions/A2650`. Amends ADR 9406.

`LICENSE-ESRI` is `license.txt` of `github.com/Esri/projection-engine-db-doc`, read on 2026-12-22: the Apache
License 2.0 as Esri publishes it, under a paragraph saying which rows of `dataset.rs` it covers. That
repository holds no NOTICE file, so section 4(d) of that licence asks for nothing further. `NOTICE` section 9 gives
the acknowledgement, and `dataset.rs`'s header, which `tools/epsg-table.py` writes, names the file.

**`LICENSE-EPSG` was in the tree and in no release archive.** The snapshot's Package step copied `LICENSE` and
`NOTICE` only, though IOGP's terms oblige whoever distributes the Dataset to pass them on and `NOTICE` says
so. Esri's licence is owed wherever that file is shipped, so both now go into every snapshot archive, and
from the Windows archive into the WinUI folder. `conformance --test third_party_notices` holds the three
places.
