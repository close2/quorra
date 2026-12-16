# 7959 — A longitude is written from Greenwich

Session 2969. Status: **accepted and built** (`Geospatial::prime_meridian` in
`crates/pdf-model/src/geospatial/mod.rs`; `viewer_core::located::position`; test
`a_position_on_a_ferro_system_is_counted_from_greenwich` in `crates/viewer-core/tests/measuring.rs`).
Answers `doc/reviews/2377-measurement-and-geospatial-audit` M03.

§12.10.3 gives a geospatial system by its EPSG code or its Well Known Text and says nothing more of
it; Table 269 leaves the form of a displayed position to the processor. A system's longitudes
count from its own prime meridian (WKT `PRIMEM`, the dataset's meridian for a code), and the carried
EPSG dataset holds Paris (2.337° E) and Ferro (17.667° W) systems. `Located::At` carried the
system's own longitude and the host wrote it with "E" or "W", which a person reads as Greenwich's:
a map on MGI (Ferro) with no `/DCS` was shown 17.7° from where it is.

**The choice**, since the standard states none: `Located::At::longitude` is east of Greenwich — the
system's longitude plus its prime meridian's, within ±180° — so the hemisphere letter is true. The
other reading the review allowed, the system's number with "of Ferro" beside it, keeps a number few
people can place and needs a meridian's name the dataset does not always carry. `/DCS` is
unchanged: its system's own meridian is applied by `datum::transform` (ADR 1958), and the departure
stays in the system's degrees, where the fit is.

A system whose prime meridian cannot be read (its WKT or code refused) now gives no position, and
says why, where it used to give a longitude from an unknown meridian with Greenwich's letter.
