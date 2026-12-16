# 7958 — A geographic registration is fitted the shorter way round the earth

Session 2969. Status: **accepted and built** (`the_shorter_way_round`, `within_a_turn` and
`AffineRegistration::{fit, position, local}` in `crates/pdf-model/src/geospatial/registration.rs`;
test `a_registration_across_the_antimeridian_is_read_across_it`). Answers
`doc/reviews/2377-measurement-and-geospatial-audit` M02.

ISO 32000-2 Table 269 states `/GPTS` "as degrees of latitude and longitude" for a geographic system
and states no function between the points (ADR 1593 reads an affine one). It says nothing of which
of a longitude's names, λ or λ + 360°, a point between two registration points is counted in. An
affine map of the raw numbers read a map of Fiji registered at 179° and −179° as spanning 358° the
long way: the point midway was 0°, on the other side of the earth, and the departure said beside it
was zero, because four corners fit that map exactly.

**The choice.** Where moving the western longitudes on by a turn makes the span of the file's
longitudes shorter, the fit is made over those; the map's answers are written back within ±180°,
and a position given to it is counted from the map's own centre longitude. Not where the file's
longitudes reach both −180° and 180°: a map naming both is a whole turn, and its two edges are one
meridian. The departure compares longitudes the shorter way round.

The cost: a map spanning more than half the earth without reaching ±180° is read the short way
round. The standard gives nothing to tell the two readings apart — four corners fit either exactly
— and a regional map is what a geographic registration is used for (§12.10.4's "small areas").
A projected system's fit is in its plane (ADR 1918) and is unchanged.
