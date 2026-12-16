//! A length and an area on the earth: what a path a person traces across a map comes to (ADR 7960).
//!
//! §12.10.2 gives a geospatial measure "a choice of default units (the PDU entry) for user displays
//! of positions, distances and areas", so a processor is expected to show a distance and an area on
//! a map, and it states no function for either. Two readings were open. A straight line drawn on
//! the page is a straight line of the map's own plane — of its degrees for a geographic system, of
//! its projection for a projected one — and its length depends on the projection the producer
//! happened to choose. The **geodesic** between two places is the shortest way between them on the
//! ellipsoid the file's system names, and is the same whatever the map was drawn in. A person who
//! puts two points on a map is asking how far apart the two places are, so the length here is the
//! sum of the geodesics between consecutive points, and the area is the region of the ellipsoid
//! those geodesics bound. That is a choice, and it is this module's and ADR 7960's.
//!
//! The geodesic is Karney's inverse problem, already the definition of the azimuthal equidistant
//! method ([`super::projection`]). The area is the surface integral taken as a line integral: the
//! area of the ellipsoid between the equator and latitude φ, per radian of longitude, is
//!
//! `G(φ) = ∫₀^φ ρ ν cos φ′ dφ′ = (a²(1 − e²)/2) · (sin φ / (1 − e² sin² φ) + artanh(e sin φ) / e)`,
//!
//! with ρ and ν the radii of curvature in the meridian and the prime vertical, so a closed path
//! encloses `∮ G(φ) dλ` — the sum over its geodesics of `∫ G(φ(s)) (sin α / (ν cos φ)) ds`, since a
//! geodesic's longitude moves by `dλ/ds = sin α / (ν cos φ)`. Each is integrated by Simpson's rule
//! along the geodesic, at points the direct problem gives; a longitude the path turns through at a
//! pole, where `cos φ` is nothing and the integrand has no value, is added as the jump it is.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::GeographicPosition;
use super::ellipsoid::Ellipsoid;
use super::projection::geodesic::Geodesic;

/// The longest step of the quadrature along one geodesic, in metres. The integrand changes over
/// the earth's radius, so Simpson's error at this step is of the order of `(50 km / 6 400 km)⁴`, a
/// few parts in a billion of a geodesic's own term, and smaller in what the terms leave once summed.
const STEP: f64 = 50_000.0;

/// The fewest and the most pairs of Simpson steps along one geodesic.
const PAIRS: (f64, f64) = (4.0, 256.0);

/// Below this `cos φ` a point is at a pole, where a geodesic's longitude has no rate.
const AT_A_POLE: f64 = 1e-9;

/// The sum of the geodesics between consecutive positions, in metres.
#[must_use]
pub fn length(ellipsoid: Ellipsoid, path: &[GeographicPosition]) -> f64 {
    let geodesic = Geodesic::new(ellipsoid);
    path.windows(2)
        .map(|leg| {
            let [from, to] = leg else {
                return 0.0;
            };
            geodesic
                .inverse(
                    from.latitude.to_radians(),
                    to.latitude.to_radians(),
                    (to.longitude - from.longitude).to_radians(),
                )
                .distance
        })
        .sum()
}

/// The area, in square metres, of the region of the ellipsoid that the geodesics between
/// consecutive positions bound, the last joined back to the first.
///
/// A closed path divides the ellipsoid in two, and the smaller part is the one answered: a person
/// tracing a region round its edge means the region inside it (ADR 7960).
#[must_use]
pub fn area(ellipsoid: Ellipsoid, polygon: &[GeographicPosition]) -> f64 {
    let geodesic = Geodesic::new(ellipsoid);
    let zone = Zone::of(ellipsoid);
    let mut swept = 0.0;
    let mut turned = 0.0;
    for (from, to) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (phi_1, phi_2) = (from.latitude.to_radians(), to.latitude.to_radians());
        let longitude = within_half_a_turn((to.longitude - from.longitude).to_radians());
        turned += longitude;
        let leg = geodesic.inverse(phi_1, phi_2, longitude);
        let (along, rate_turned) = sweep(&geodesic, &zone, phi_1, leg.azimuth_1, leg.distance);
        // What the integrand could not see: a longitude turned through at a pole.
        let jump = within_half_a_turn(longitude - rate_turned);
        let pole_ward = if phi_1.abs() >= phi_2.abs() {
            phi_1
        } else {
            phi_2
        };
        swept += along + zone.at(pole_ward) * jump;
    }
    let whole = 4.0 * PI * zone.at(FRAC_PI_2);
    // A path round a pole turns through a whole turn of longitude; the region it bounds on the
    // pole's side is then the polar cap less what the integral swept.
    let turns = (turned / TAU).round() * TAU;
    let enclosed = (turns * zone.at(FRAC_PI_2) - swept).abs().min(whole);
    enclosed.min(whole - enclosed)
}

/// `∫ G(φ) dλ` along one geodesic, and the longitude it turned through where it has a rate, by
/// Simpson's rule.
fn sweep(geodesic: &Geodesic, zone: &Zone, phi_1: f64, azimuth: f64, distance: f64) -> (f64, f64) {
    if distance <= 0.0 || !distance.is_finite() {
        return (0.0, 0.0);
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number clamped to 4..=256"
    )]
    // not a repair: the quadrature's own step count, clamped to this reader's bounds.
    let pairs = (distance / STEP / 2.0).ceil().clamp(PAIRS.0, PAIRS.1) as u32;
    let steps = pairs.saturating_mul(2);
    let h = distance / f64::from(steps);
    let (mut area, mut longitude) = (0.0, 0.0);
    for step in 0..=steps {
        let weight = if step == 0 || step == steps {
            1.0
        } else if step % 2 == 1 {
            4.0
        } else {
            2.0
        };
        let (phi, alpha) = if step == 0 {
            (phi_1, azimuth)
        } else {
            let end = geodesic.direct(phi_1, azimuth, h * f64::from(step));
            (end.latitude, end.azimuth_2)
        };
        let cos = phi.cos();
        if cos.abs() < AT_A_POLE {
            continue;
        }
        let rate = alpha.sin() / (zone.ellipsoid.prime_vertical_radius(phi) * cos);
        longitude += weight * rate;
        area += weight * zone.at(phi) * rate;
    }
    (area * h / 3.0, longitude * h / 3.0)
}

/// `G(φ)`, the ellipsoid's area between the equator and a latitude per radian of longitude.
struct Zone {
    ellipsoid: Ellipsoid,
    eccentricity: f64,
}

impl Zone {
    fn of(ellipsoid: Ellipsoid) -> Self {
        Self {
            ellipsoid,
            eccentricity: ellipsoid.eccentricity_squared().max(0.0).sqrt(),
        }
    }

    fn at(&self, phi: f64) -> f64 {
        let e = self.eccentricity;
        let e2 = e * e;
        let a = self.ellipsoid.semi_major_axis;
        let sin = phi.sin();
        // `artanh(e sin φ) / e` is `sin φ` in the limit of a sphere.
        let stretched = if e > 0.0 { (e * sin).atanh() / e } else { sin };
        a * a * (1.0 - e2) / 2.0 * (sin / (1.0 - e2 * sin * sin) + stretched)
    }
}

/// An angle in radians, or a difference of two, written within −π..π by whole turns.
fn within_half_a_turn(angle: f64) -> f64 {
    if angle > PI {
        angle - TAU * ((angle + PI) / TAU).floor()
    } else if angle < -PI {
        angle + TAU * ((PI - angle) / TAU).floor()
    } else {
        angle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wgs84() -> Ellipsoid {
        Ellipsoid::new(6_378_137.0, 298.257_223_563).expect("WGS 84")
    }

    fn at(latitude: f64, longitude: f64) -> GeographicPosition {
        GeographicPosition {
            latitude,
            longitude,
        }
    }

    /// The ellipsoid's whole surface, `2πa²(1 + (1 − e²) artanh(e) / e)`, the closed form of an
    /// oblate spheroid's area, written independently of `G`.
    fn whole(ellipsoid: Ellipsoid) -> f64 {
        let a = ellipsoid.semi_major_axis;
        let e = ellipsoid.eccentricity();
        2.0 * PI * a * a * (1.0 + (1.0 - e * e) * e.atanh() / e)
    }

    /// A degree along the meridian from the equator is the meridian arc, `∫₀^1° ρ dφ`, which is
    /// taken here by Simpson's rule over the meridian radius rather than through the geodesic.
    #[test]
    fn a_degree_of_the_meridian_is_its_arc() {
        let ellipsoid = wgs84();
        let steps = 1000_u32;
        let h = 1.0_f64.to_radians() / f64::from(steps);
        let arc: f64 = (0..=steps)
            .map(|step| {
                let weight = if step == 0 || step == steps {
                    1.0
                } else if step % 2 == 1 {
                    4.0
                } else {
                    2.0
                };
                weight * ellipsoid.meridian_radius(h * f64::from(step))
            })
            .sum::<f64>()
            * h
            / 3.0;
        let measured = length(ellipsoid, &[at(0.0, 0.0), at(1.0, 0.0)]);
        assert!((measured - arc).abs() < 1e-6, "{measured} against {arc}");
        assert!((measured - 110_574.4).abs() < 0.1, "{measured}");
    }

    /// The region between two meridians a degree apart, from the equator to a pole, is a
    /// 720th of the ellipsoid; between the poles, a 360th. Each meridian is a geodesic and so is
    /// the equator, so these are regions the geodesics bound exactly.
    #[test]
    fn a_region_bounded_by_meridians_is_its_share_of_the_ellipsoid() {
        let ellipsoid = wgs84();
        let to_the_pole = area(ellipsoid, &[at(0.0, 0.0), at(0.0, 1.0), at(90.0, 1.0)]);
        let share = whole(ellipsoid) / 720.0;
        assert!(
            (to_the_pole - share).abs() < 1.0,
            "{to_the_pole} against {share}"
        );
        let lune = area(
            ellipsoid,
            &[at(-90.0, 0.0), at(0.0, 0.0), at(90.0, 0.0), at(0.0, 1.0)],
        );
        let share = whole(ellipsoid) / 360.0;
        assert!((lune - share).abs() < 1.0, "{lune} against {share}");
    }

    /// An area does not depend on the direction the path is traced in, and a region cut in two
    /// along a geodesic is the sum of its halves.
    #[test]
    fn an_area_is_additive_and_has_no_direction() {
        let ellipsoid = wgs84();
        let square = [at(0.0, 0.0), at(0.0, 1.0), at(1.0, 1.0), at(1.0, 0.0)];
        let whole_square = area(ellipsoid, &square);
        let mut reversed = square;
        reversed.reverse();
        assert!((area(ellipsoid, &reversed) - whole_square).abs() < 1.0);
        let halves = area(ellipsoid, &[at(0.0, 0.0), at(0.0, 1.0), at(1.0, 1.0)])
            + area(ellipsoid, &[at(0.0, 0.0), at(1.0, 1.0), at(1.0, 0.0)]);
        assert!(
            (halves - whole_square).abs() < 1.0,
            "{halves} against {whole_square}"
        );
        // A degree square at the equator is about 110.6 km by 111.3 km.
        assert!(
            (whole_square / 1e6 - 12_308.0).abs() < 10.0,
            "{whole_square}"
        );
    }

    /// A region across the antimeridian is the same region as one across Greenwich.
    #[test]
    fn an_area_across_the_antimeridian_is_measured_across_it() {
        let ellipsoid = wgs84();
        let across = area(
            ellipsoid,
            &[
                at(-17.0, 179.5),
                at(-17.0, -179.5),
                at(-16.0, -179.5),
                at(-16.0, 179.5),
            ],
        );
        let greenwich = area(
            ellipsoid,
            &[
                at(-17.0, -0.5),
                at(-17.0, 0.5),
                at(-16.0, 0.5),
                at(-16.0, -0.5),
            ],
        );
        assert!(
            (across - greenwich).abs() < 1.0,
            "{across} against {greenwich}"
        );
    }
}
