# 7960 — A path on a map is measured along the geodesics on the system's ellipsoid

Session 2969. Status: **accepted and built** (`crates/pdf-model/src/geospatial/surface.rs`;
`Geographic::{length, area}` and `Geospatial::{ellipsoid, position_at}` in `pdf-model`; the wire in
`crates/viewer-confined/src/protocol/measurement.rs`; the sentence and `AREA_UNITS` in
`crates/viewer-host/src/measuring.rs`; tests in `surface.rs`,
`a_path_on_a_map_has_a_length_and_an_area_on_the_earth`, and
`a_path_on_a_map_states_its_length_and_area_in_the_preferred_units`). Answers
`doc/reviews/2377-measurement-and-geospatial-audit` M05; supersedes ADR 3799's "nothing to apply
to" for the area unit.

§12.10.2 gives a geospatial measure "a choice of default units (the PDU entry) for user displays of
positions, distances and areas", so a processor is expected to show a distance and an area on a map.
It states no function for either, and no number format array: GEO has no `/D` or `/A`.

**Length.** A straight line on the page is straight in the map's plane, and its length would depend
on the projection the producer chose. The geodesic between two places is the shortest way between
them on the ellipsoid the system names, the same whatever the map was drawn in, and a person who puts
two points on a map is asking how far apart the places are. So the length is the sum of the
geodesics between consecutive points (Karney's inverse, already the definition of EPSG method 1125).

**Area.** The region of the ellipsoid those geodesics bound, the last point joined to the first:
`∮ G(φ) dλ` with `G` the closed-form area between the equator and φ per radian of longitude,
integrated by Simpson's rule along each geodesic at points the direct problem gives, a longitude
turned through at a pole added as its jump, and of the two regions a closed path divides the
ellipsoid into, the smaller. Tested against the closed-form share of the ellipsoid that meridians
and the equator bound, and for additivity and direction.

**Each point is located as a position is** (`Geospatial::position_at`: `/PCSM` where it has
priority, the affine fit otherwise, ADR 1593), in the system's own degrees; a point outside
`/Bounds` refuses both quantities with the sentence. Numbers cross to the host, which writes them in
`/PDU`'s linear and area units (a length to the centimetre, an area to the square metre), or in the
metre and square metre where the file prefers none. Table 269 qualifies every area unit but the acre;
the acre read is the international one, 4 046.856 422 4 m², a choice.

**An annotation's GEO measure is not measured on the earth**: `/LPTS`'s unit square "is mapped to the
rectangular bounds of the Viewport, image XObject, or forms XObject that contains the measure
dictionary", and an annotation is none of the three, so its registration places no point of the page.
