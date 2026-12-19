# 8780 — `/GPTS` is always a latitude and a longitude, and a `/WKT` takes precedence over an `/EPSG` code

Status: **accepted**, the project owner's decision of 2026-12-19 ("this seems decided. incorporate the
answers as if this had already been published"). Context: `pdf-association/pdf-issues` #874 (open,
labels `bug` and `proposed solution`), ISO 32000-2 §12.10.2 Table 269, §12.10.3 Table 270, ADR 1918,
`doc/questions/A271`, ADR 3581 (an agreed erratum is the standard).

## What the working group has said

#874 asked what a projected system's `/GPTS` holds. On 2026-12-17 the Adobe engineer on the thread audited
Acrobat and Reader and reported that Acrobat **always writes `(latitude, longitude)` in degrees** into
`/GPTS`, even for a projected `/GCS`, and reads it so by default; that its fallback for a value outside the
degree range reads the pair as `(northing, easting)`, which is ambiguous for projected values inside ±90 and
±180; and that Acrobat's reading of a geographic `/EPSG` given without `/WKT` is a bug filed internally. On
2026-12-19 the editor's summary of what is to be done, no one having objected:

- `/GPTS` is latitude then longitude: "the correct order for **GPTS** is latitude then longitude … This
  needs correcting";
- Table 270 is aligned with §12.10.3's "either or both" and a precedence rule is added: "**WKT** takes
  precedence";
- `/PCSM`'s layout was resolved already (the site's Table 269 page); no change;
- the table's `GTPS` is a transposition typo of `GPTS`;
- `/LGIDict` is a proprietary extension (OGC's *GeoPDF Encoding Best Practice*) and will not be mentioned in
  an ISO document; and Acrobat bugs do not change the specification, so the `/EPSG` wording stands.

The issue is still open and the erratum is not published. **The owner decided to take it as published.**
ADR 3581's rule is that an agreed erratum governs; the working group's direction is agreed in substance, and
the cost of being early is written below.

## One reading to name: "aka northing, easting"

The summary glosses latitude-then-longitude as "(aka northing, easting)". That conflates an axis order with a
coordinate system: in a projected system a northing and an easting are metres on the grid, and the Adobe
engineer's finding, which the summary adopts, is that the file holds *degrees of the underlying geographic
system*. This tree reads the finding (the issue's option 1): `/GPTS` is the latitude then the longitude, in
degrees, of the geographic system underlying `/GCS`. If the published text says otherwise the reading changes
with it; the point is raised as a reply the owner may post.

## Decision

1. **`Geospatial::registration_in_plane` reads every pair of a projected system as degrees**, carries each
   into the plane by the forward projection, and **refuses a pair outside ±90° by ±180°**
   (`Refusal::RegistrationNotDegrees`). ADR 1918's shape test, which read the set as degrees only where every
   pair fitted and as eastings and northings otherwise, is gone, and with it the fallback.
2. **Table 269's row is no longer `departed`**: the sentence ADR 1918 departed from is the one the resolution
   rewrites, so the ledger's row is `implemented` and its note says what moved.
3. **`/WKT` takes precedence** where both are present. `CoordinateSystem::reference_system` already read the
   string first; the comments and the ledger now cite the resolution as the reason.
4. Nothing is built for `/LGIDict`, nothing changes for `/EPSG`-only geographic systems, and `GTPS` is a typo
   with no code behind it.

## Cost

- A conforming file, under the **printed** Table 269, whose projected `/GPTS` holds eastings and northings is
  now refused where it was read before ADR 1918's test failed, and was read as degrees where it passed. The
  census (`examples/geospatial_census.rs`) finds 158 projected maps, every one writing degrees, and none
  writing eastings and northings; the owner's answer to Q271 recorded the same count.
- Acrobat's out-of-range fallback is not kept. The resolution does not keep it, and a reader that guessed an
  axis order for a number that is on no earth would be guessing.
- If the erratum is published with different text, this ADR is revised, not the history.

## Tests

`projected_registration_points_are_the_base_systems_degrees` and
`a_projected_registration_point_that_is_no_latitude_or_longitude_is_refused` in
`crates/pdf-model/src/geospatial/mod.rs`; the viewer-core `measuring` tests, which locate a projected map
through its degrees, pass unchanged.
