//! The map projections in both directions: a latitude and a longitude to an easting and a
//! northing of the same system, and back, each method's formulas as IOGP Guidance Note 7-2
//! states them. The section numbers are those of its July 2026 revision (v74).
//!
//! §12.10.4's projected system "specifies the algorithms and associated parameters used to
//! transform points between geographic coordinates and a two-dimensional (projected) coordinate
//! system", and names no algorithm itself: the WKT string or the EPSG code does, and the formulas
//! for each named method are IOGP's. So every method here cites the section of Guidance Note 7-2
//! whose formulas it evaluates, and its tests are that section's own worked example (ADRs 1587 and
//! 1672). The clause's *between* runs both ways and so does this module: [`Projection::inverse`]
//! is what a registration point or `/PCSM`'s position needs to become a latitude, and
//! [`Projection::forward`] is what a position needs to reach a projected `/DCS` — the system Table
//! 269 says "shall be used for the display of position values" — or to be carried back through
//! `/PCSM` onto the page.
//!
//! The method set began as the census's — the methods the documents of the crawl name, from
//! Transverse Mercator (85 documents) to the oblique stereographic (3) — grew by `doc/todo/79`'s
//! list of the methods the carried EPSG table's systems state, and is now every method whose
//! formulas Guidance Note 7-2 prints (ADR 4091). A method it does not print is refused by its
//! name (ADR 1586, ADR 3823).
//!
//! Angles in and out are radians and lengths metres; [`super::system`] converts the file's units
//! on the way in.

#![expect(
    clippy::many_single_char_names,
    reason = "the formulas are Guidance Note 7-2's, and its symbols are the names a reader checks \
              them against"
)]

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use super::Refusal;
use super::ellipsoid::Ellipsoid;

mod azimuthal;
mod azimuthal_equidistant;
mod bonne;
mod cassini;
mod cylindrical;
mod equal_earth;
mod equidistant_conic;
pub(super) mod geodesic;
mod krovak;
mod laborde;
mod local_orthographic;
mod micronesia;
mod near_conformal;
mod new_zealand;
mod oblique;
mod perspective;
mod polar;
mod polyconic;
mod spherical;
mod spherical_mercator;
mod tunisia;
mod urban;
mod zoned;

/// How many times an iterated latitude is refined before the answer is refused.
///
/// Guidance Note 7-2 expects its iterations to settle in three or four steps (section 3.4.1.1)
/// and prints four (section 3.5.3.1); a bound well past that is a guard against an input
/// outside the method's domain rather than a precision setting.
const MAX_ITERATIONS: usize = 32;

/// When an iterated latitude has stopped changing, in radians — 1e-14 rad is 64 nm on the earth,
/// far inside ADR 1587's budget, and above `f64`'s own resolution of a latitude near one radian.
const CONVERGED: f64 = 1e-14;

/// How close to a pole a latitude is the pole, in radians — 1e-12 rad is 6 µm on the earth.
///
/// A conic method's far pole and both of Mercator's lie at infinity, and `f64`'s `tan` of the
/// nearest double to π/2 is a large finite number rather than infinity, so without this the
/// forward formulas would return a finite grid point for a place no grid holds.
const AT_THE_POLE: f64 = 1e-12;

/// The latitude poleward of which Guidance Note 7-2 sections 3.5.1.1 and 3.5.1.2 say the
/// spherical Mercator's and the Pseudo-Mercator's northing formula fails and is not to be used:
/// 88°.
const PSEUDO_MERCATOR_LIMIT: f64 = 88.0 * std::f64::consts::PI / 180.0;

/// Section 3.4.1.5's turn of the Belgian 1972 grid's angle θ, `a = 29.2985` arc-seconds, in
/// radians.
const BELGIUM_TURN: f64 = 29.2985 / 3600.0 * std::f64::consts::PI / 180.0;

/// A projection method this module evaluates, with the section of Guidance Note 7-2 it follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Transverse Mercator, EPSG method 9807, by the JHS formulas Guidance Note 7-2 section
    /// 3.5.3.1 recommends.
    TransverseMercator,
    /// Lambert Conic Conformal (2SP), EPSG method 9802, Guidance Note 7-2 section 3.4.1.1.
    LambertConicConformal2Sp,
    /// Lambert Conic Conformal (1SP), EPSG method 9801, Guidance Note 7-2 section 3.4.1.2.
    LambertConicConformal1Sp,
    /// Mercator variant A, the one-standard-parallel form, EPSG method 9804, Guidance Note 7-2
    /// section 3.5.1.
    MercatorVariantA,
    /// Mercator variant B, the two-standard-parallel form, EPSG method 9805, Guidance Note 7-2
    /// section 3.5.1.
    MercatorVariantB,
    /// Popular Visualisation Pseudo-Mercator, EPSG method 1024, Guidance Note 7-2 section
    /// 3.5.1.2 — Web Mercator.
    PseudoMercator,
    /// Albers Equal Area, EPSG method 9822, Guidance Note 7-2 section 3.4.3.
    AlbersEqualArea,
    /// Oblique and Equatorial Stereographic, EPSG method 9809, Guidance Note 7-2 section 3.6.1.1.
    ObliqueStereographic,
    /// Cassini-Soldner, EPSG method 9806, Guidance Note 7-2 section 3.5.2.
    CassiniSoldner,
    /// Lambert Azimuthal Equal Area, EPSG method 9820, Guidance Note 7-2 section 3.6.2: its
    /// oblique aspect, and its polar aspect at a latitude of natural origin of ±90°.
    LambertAzimuthalEqualArea,
    /// Polar Stereographic (variant A), EPSG method 9810, Guidance Note 7-2 section 3.6.1.2: the
    /// scale stated at the pole.
    PolarStereographicA,
    /// Polar Stereographic (variant B), EPSG method 9829, section 3.6.1.2: the standard parallel
    /// stated, in [`Parameters::parallel_1`], and the false grid coordinates at the pole.
    PolarStereographicB,
    /// Polar Stereographic (variant C), EPSG method 9830, section 3.6.1.2: the standard parallel
    /// stated, in [`Parameters::parallel_1`], and the false grid coordinates where it crosses the
    /// longitude of origin.
    PolarStereographicC,
    /// Transverse Mercator (South Orientated), EPSG method 9808, section 3.5.3.4: section
    /// 3.5.3.1's projection with its axes increasing to the west and the south.
    TransverseMercatorSouthOrientated,
    /// Lambert Conic Conformal (West Orientated), EPSG method 9826, section 3.4.1.4: section
    /// 3.4.1.2's projection with its first axis increasing to the west.
    LambertConicConformalWestOrientated,
    /// Hotine Oblique Mercator (variant A), EPSG method 9812, section 3.5.4.1: the false easting
    /// and northing stated at the natural origin.
    HotineObliqueMercatorA,
    /// Hotine Oblique Mercator (variant B), EPSG method 9815, section 3.5.4.1: the easting and
    /// northing stated at the projection centre, in [`Parameters::false_easting`] and
    /// [`Parameters::false_northing`].
    HotineObliqueMercatorB,
    /// Colombia Urban, EPSG method 1052, section 3.7.3: a plane at the height of the origin.
    ColombiaUrban,
    /// Lambert Azimuthal Equal Area (Spherical), EPSG method 1027, section 3.6.2.1: the spherical
    /// form, by the formulas of the work the section names (USGS Professional Paper 1395).
    LambertAzimuthalEqualAreaSpherical,
    /// American Polyconic, EPSG method 9818, section 3.4.6.
    AmericanPolyconic,
    /// Lambert Conic Conformal (2SP Michigan), EPSG method 1051, section 3.4.1.6: the 2SP
    /// projection on the ellipsoid scaled by [`Parameters::ellipsoid_scale`].
    LambertConicConformal2SpMichigan,
    /// Krovak, EPSG method 9819, section 3.4.2.1: axes increasing to the south and the west.
    Krovak,
    /// Krovak (North Orientated), EPSG method 1041, section 3.4.2.2: the same grid with both
    /// coordinates negated.
    KrovakNorthOrientated,
    /// Krovak Modified, EPSG method 1042, section 3.4.2.3: Krovak with section 3.4.2.3's
    /// polynomial correction of the plane coordinates.
    KrovakModified,
    /// Krovak Modified (North Orientated), EPSG method 1043, section 3.4.2.4.
    KrovakModifiedNorthOrientated,
    /// Equal Earth, EPSG method 1078, section 3.7.4.
    EqualEarth,
    /// Lambert Cylindrical Equal Area, EPSG method 9835, section 3.5.6: the ellipsoidal form, by
    /// the formulas of the work the section names (USGS Professional Paper 1395).
    LambertCylindricalEqualArea,
    /// Lambert Cylindrical Equal Area (Spherical), EPSG method 9834, section 3.5.6.1.
    LambertCylindricalEqualAreaSpherical,
    /// Equidistant Cylindrical, EPSG method 1028 (and 9842, the code it replaced), section 3.5.5.
    EquidistantCylindrical,
    /// Equidistant Cylindrical (Spherical), EPSG method 1029 (and 9823, the code it replaced),
    /// section 3.5.5.1.
    EquidistantCylindricalSpherical,
    /// Bonne, EPSG method 9827, section 3.4.4.
    Bonne,
    /// Bonne (South Orientated), EPSG method 9828, section 3.4.4.1: axes increasing to the west
    /// and the south.
    BonneSouthOrientated,
    /// Laborde Oblique Mercator, EPSG method 9813, section 3.5.4.2.
    LabordeObliqueMercator,
    /// Transverse Mercator Zoned Grid System, EPSG method 9824, section 3.5.3.3: the Transverse
    /// Mercator of the zone a longitude falls in, the zone's number prefixed to the easting.
    TransverseMercatorZonedGridSystem,
    /// Hyperbolic Cassini-Soldner, EPSG method 9833, section 3.5.2.1: Cassini-Soldner with the
    /// northing less `X³/6ρν`.
    HyperbolicCassiniSoldner,
    /// Modified Azimuthal Equidistant, EPSG method 9832, section 3.6.3.1: the distance from the
    /// origin along a normal section rather than the geodesic.
    ModifiedAzimuthalEquidistant,
    /// Guam Projection, EPSG method 9831, section 3.6.3.2: a simplified oblique azimuthal
    /// equidistant.
    GuamProjection,
    /// Mercator (Spherical), EPSG method 1026, section 3.5.1.1, and the code it replaced, Mercator
    /// (1SP) (Spherical), 9841, which also stated a scale factor (ADR 3886).
    MercatorSpherical,
    /// Lambert Conic Conformal (2SP Belgium), EPSG method 9803, section 3.4.1.5: the 2SP method
    /// with its angle θ turned by 29.2985″.
    LambertConicConformal2SpBelgium,
    /// Lambert Conic Near-Conformal, EPSG method 9817, section 3.4.1.7: the Army Map Service's
    /// one-parallel series truncated at the third order.
    LambertConicNearConformal,
    /// New Zealand Map Grid, EPSG method 9811, section 3.7.1, by the formulas of the Office of
    /// the Surveyor-General's Technical Report 4.2 (ADR 3887).
    NewZealandMapGrid,
    /// Tunisia Mining Grid, EPSG method 9816, section 3.7.2: latitude and longitude linear in the
    /// northing and the easting, at two rates of latitude.
    TunisiaMiningGrid,
    /// Transverse Mercator 3D, EPSG method 1111: the Transverse Mercator in both directions, the
    /// ellipsoidal height carried across unchanged (the Dataset's own description; ADR 3888).
    TransverseMercator3D,
    /// Lambert Conic Conformal (1SP variant B), EPSG method 1102, section 3.4.1.3: the 1SP cone of
    /// the natural origin's parallel, in [`Parameters::parallel_1`], placed by a false origin.
    LambertConicConformal1SpVariantB,
    /// Azimuthal Equidistant, EPSG method 1125, section 3.6.3.3: the geodesic's length and
    /// azimuth from the origin, by Karney's algorithms.
    AzimuthalEquidistant,
    /// Local Orthographic, EPSG method 1130, section 3.6.6: the ellipsoidal orthographic at a
    /// projection centre, turned by [`Parameters::azimuth`] and scaled there.
    LocalOrthographic,
    /// Mercator (variant C), EPSG method 1108, section 3.5.1: variant B's cylinder, its false
    /// easting and northing applied at a false origin rather than on the equator.
    MercatorVariantC,
    /// Equidistant Conic, EPSG method 1119, section 3.4.5: the ellipsoidal cone true along its
    /// meridians, placed by a false origin.
    EquidistantConic,
    /// Pseudo Plate Carrée, EPSG method 9825, section 3.5.5.2: the longitude and the latitude as
    /// the two coordinates, in the system's angular unit.
    PseudoPlateCarree,
    /// Vertical Perspective, EPSG method 9838, section 3.6.4.2: the view from a point
    /// [`Parameters::viewpoint_height`] above the topocentric origin.
    VerticalPerspective,
    /// Vertical Perspective (orthographic case), EPSG method 9839, section 3.6.4.3: the view along
    /// the topocentric origin's normal from infinitely far away.
    VerticalPerspectiveOrthographic,
    /// Orthographic, EPSG method 9840, section 3.6.5: the orthographic case on the ellipsoid,
    /// placed by a false easting and northing.
    Orthographic,
}

impl Method {
    /// The method's name in Guidance Note 7-2, which is what a refusal or a host prints.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::TransverseMercator => "Transverse Mercator",
            Self::LambertConicConformal2Sp => "Lambert Conic Conformal (2SP)",
            Self::LambertConicConformal1Sp => "Lambert Conic Conformal (1SP)",
            Self::MercatorVariantA => "Mercator (variant A)",
            Self::MercatorVariantB => "Mercator (variant B)",
            Self::PseudoMercator => "Popular Visualisation Pseudo-Mercator",
            Self::AlbersEqualArea => "Albers Equal Area",
            Self::ObliqueStereographic => "Oblique Stereographic",
            Self::CassiniSoldner => "Cassini-Soldner",
            Self::LambertAzimuthalEqualArea => "Lambert Azimuthal Equal Area",
            Self::PolarStereographicA => "Polar Stereographic (variant A)",
            Self::PolarStereographicB => "Polar Stereographic (variant B)",
            Self::PolarStereographicC => "Polar Stereographic (variant C)",
            Self::TransverseMercatorSouthOrientated => "Transverse Mercator (South Orientated)",
            Self::LambertConicConformalWestOrientated => {
                "Lambert Conic Conformal (West Orientated)"
            }
            Self::HotineObliqueMercatorA => "Hotine Oblique Mercator (variant A)",
            Self::HotineObliqueMercatorB => "Hotine Oblique Mercator (variant B)",
            Self::ColombiaUrban => "Colombia Urban",
            Self::LambertAzimuthalEqualAreaSpherical => "Lambert Azimuthal Equal Area (Spherical)",
            Self::AmericanPolyconic => "American Polyconic",
            Self::LambertConicConformal2SpMichigan => "Lambert Conic Conformal (2SP Michigan)",
            Self::Krovak => "Krovak",
            Self::KrovakNorthOrientated => "Krovak (North Orientated)",
            Self::KrovakModified => "Krovak Modified",
            Self::KrovakModifiedNorthOrientated => "Krovak Modified (North Orientated)",
            Self::EqualEarth => "Equal Earth",
            Self::LambertCylindricalEqualArea => "Lambert Cylindrical Equal Area",
            Self::LambertCylindricalEqualAreaSpherical => {
                "Lambert Cylindrical Equal Area (Spherical)"
            }
            Self::EquidistantCylindrical => "Equidistant Cylindrical",
            Self::EquidistantCylindricalSpherical => "Equidistant Cylindrical (Spherical)",
            Self::Bonne => "Bonne",
            Self::BonneSouthOrientated => "Bonne (South Orientated)",
            Self::LabordeObliqueMercator => "Laborde Oblique Mercator",
            Self::TransverseMercatorZonedGridSystem => "Transverse Mercator Zoned Grid System",
            Self::HyperbolicCassiniSoldner => "Hyperbolic Cassini-Soldner",
            Self::ModifiedAzimuthalEquidistant => "Modified Azimuthal Equidistant",
            Self::GuamProjection => "Guam Projection",
            Self::MercatorSpherical => "Mercator (Spherical)",
            Self::LambertConicConformal2SpBelgium => "Lambert Conic Conformal (2SP Belgium)",
            Self::LambertConicNearConformal => "Lambert Conic Near-Conformal",
            Self::NewZealandMapGrid => "New Zealand Map Grid",
            Self::TunisiaMiningGrid => "Tunisia Mining Grid",
            Self::TransverseMercator3D => "Transverse Mercator 3D",
            Self::LambertConicConformal1SpVariantB => "Lambert Conic Conformal (1SP variant B)",
            Self::AzimuthalEquidistant => "Azimuthal Equidistant",
            Self::LocalOrthographic => "Local Orthographic",
            Self::MercatorVariantC => "Mercator (variant C)",
            Self::EquidistantConic => "Equidistant Conic",
            Self::PseudoPlateCarree => "Pseudo Plate Carrée",
            Self::VerticalPerspective => "Vertical Perspective",
            Self::VerticalPerspectiveOrthographic => "Vertical Perspective (orthographic case)",
            Self::Orthographic => "Orthographic",
        }
    }
}

/// A method's defining parameters, in radians and metres, by the role each plays.
///
/// One struct for every method because the roles recur: an origin (natural or false, as the
/// method defines it), a scale factor, the false coordinates of that origin, and up to two
/// standard parallels. Which roles a method needs is [`Projection::new`]'s to check.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Parameters {
    /// The latitude of the natural origin, or of the false origin for the methods defined at
    /// one (the two-parallel Lambert and Albers), or of the projection centre for Hotine's and
    /// Krovak's.
    pub origin_latitude: Option<f64>,
    /// The longitude of the same origin.
    pub origin_longitude: Option<f64>,
    /// The scale factor at the natural origin, on the initial line for Hotine's, or on the pseudo
    /// standard parallel for Krovak's.
    pub scale: Option<f64>,
    /// The false easting, the easting at the false origin, or Hotine variant B's easting at the
    /// projection centre.
    pub false_easting: Option<f64>,
    /// The false northing, the northing at the false origin, or Hotine variant B's northing at the
    /// projection centre.
    pub false_northing: Option<f64>,
    /// The latitude of the first standard parallel, Krovak's pseudo standard parallel φP, or the
    /// latitude of natural origin of the Lambert 1SP variant B, whose parallel is the cone's one
    /// standard parallel.
    pub parallel_1: Option<f64>,
    /// The latitude of the second standard parallel.
    pub parallel_2: Option<f64>,
    /// Hotine's azimuth of the initial line at the projection centre, αC, Krovak's co-latitude
    /// of the cone axis, which section 3.4.2.1 also writes αC, or the Local Orthographic's azimuth
    /// at the projection centre.
    pub azimuth: Option<f64>,
    /// Hotine's angle from the rectified to the skew grid, γC.
    pub rectified_grid_angle: Option<f64>,
    /// Colombia Urban's height of the projection origin, or the perspectives' ellipsoidal height
    /// of the topocentric origin, hO, in metres above the ellipsoid.
    pub origin_height: Option<f64>,
    /// The Vertical Perspective's height of the viewpoint above the topocentric origin, hV, in
    /// metres (section 3.6.4.2).
    pub viewpoint_height: Option<f64>,
    /// The Michigan variant's ellipsoid scaling factor, K (section 3.4.1.6).
    pub ellipsoid_scale: Option<f64>,
    /// Krovak Modified's ordinates of the evaluation point, XO and YO, in metres (section
    /// 3.4.2.3).
    pub evaluation_point: [Option<f64>; 2],
    /// Krovak Modified's polynomial coefficients C1 to C10 (section 3.4.2.3), each in the unit
    /// its term needs to be a length in metres.
    pub coefficients: [Option<f64>; 10],
    /// The zoned Transverse Mercator's initial longitude λI, the western limit of zone 1
    /// (section 3.5.3.3).
    pub initial_longitude: Option<f64>,
    /// The zoned Transverse Mercator's zone width W (section 3.5.3.3).
    pub zone_width: Option<f64>,
}

/// A projection ready to evaluate: a method, its ellipsoid and its parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Projection {
    /// The method.
    pub method: Method,
    /// The ellipsoid of the base geographic system.
    pub ellipsoid: Ellipsoid,
    /// The parameters as given.
    pub parameters: Parameters,
}

/// The multiples of the angle in the four terms of section 3.5.3.1's series: 2ξ, 4ξ, 6ξ, 8ξ.
const MULTIPLES: [f64; 4] = [2.0, 4.0, 6.0, 8.0];

/// A latitude and a longitude in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatLon {
    /// The latitude φ.
    pub latitude: f64,
    /// The longitude λ, east positive, wrapped into −π..π (Guidance Note 7-2 section 1.2).
    pub longitude: f64,
}

/// An easting and a northing in metres, the false coordinates of the origin included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridPoint {
    /// The easting E.
    pub easting: f64,
    /// The northing N.
    pub northing: f64,
}

/// Section 3.5.3.1's JHS constants, which both directions of the Transverse Mercator share.
struct Jhs {
    /// The third flattening, `n = f / (2 − f)`.
    n: f64,
    /// `B`, the series' radius.
    b: f64,
    /// The forward series' coefficients h1 to h4.
    h: [f64; 4],
    /// The meridional arc from the equator to the origin, `MO`.
    m0: f64,
}

/// Section 3.6.1.1's conformal sphere, which both directions of the stereographic share.
struct ConformalSphere {
    /// Its radius, `R = (ρO νO)^0.5`.
    r: f64,
    /// `n`, the longitude's scale onto the sphere.
    n: f64,
    /// `c`, the latitude's constant onto the sphere.
    c: f64,
    /// The origin's conformal latitude, `χO`.
    chi_0: f64,
}

/// The names Guidance Note 7-2 section 3.4.2.3 gives Krovak Modified's coefficients.
const COEFFICIENT_NAMES: [&str; 10] = ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10"];

/// Krovak's required parameters (section 3.4.2.1), and the modified forms' polynomial (section
/// 3.4.2.3), or a refusal naming the first missing.
fn required_krovak(p: &Parameters, method: Method) -> Result<(), Refusal> {
    required(p.origin_latitude, method, "latitude of projection centre")?;
    required(p.origin_longitude, method, "longitude of origin")?;
    required(p.azimuth, method, "co-latitude of cone axis")?;
    required(p.parallel_1, method, "latitude of pseudo standard parallel")?;
    required(p.scale, method, "scale factor on pseudo standard parallel")?;
    if matches!(
        method,
        Method::KrovakModified | Method::KrovakModifiedNorthOrientated
    ) {
        required(
            p.evaluation_point[0],
            method,
            "ordinate 1 of evaluation point",
        )?;
        required(
            p.evaluation_point[1],
            method,
            "ordinate 2 of evaluation point",
        )?;
        for (value, name) in p.coefficients.iter().zip(COEFFICIENT_NAMES) {
            required(*value, method, name)?;
        }
    }
    Ok(())
}

/// The parameters of an Equidistant Cylindrical system stated under a code the Dataset replaced:
/// 9842 by 1028 and 9823 by 1029, which state the standard parallel ϕ1 as a latitude of natural
/// origin. The parallel takes that value, and the origin keeps none (ADR 3880).
pub(crate) fn parallel_from_natural_origin(parameters: &mut Parameters) {
    if let Some(latitude) = parameters.origin_latitude.take() {
        parameters.parallel_1 = Some(latitude);
    }
}

/// The oblique Mercators' required parameters (sections 3.5.4.1 and 3.5.4.2). Laborde's rotation
/// to north is made on the intermediate sphere, so it has no angle from the rectified grid.
fn required_oblique(p: &Parameters, method: Method) -> Result<(), Refusal> {
    required(p.origin_latitude, method, "latitude of projection centre")?;
    required(p.origin_longitude, method, "longitude of projection centre")?;
    required(p.azimuth, method, "azimuth of initial line")?;
    if method != Method::LabordeObliqueMercator {
        required(
            p.rectified_grid_angle,
            method,
            "angle from rectified to skew grid",
        )?;
    }
    required(p.scale, method, "scale factor on initial line")?;
    Ok(())
}

/// Bonne's required parameters (section 3.4.4), refused on the equator: the section's
/// `a mO / sin ϕO` divides by zero there, where the method's cone has become a cylinder the section
/// gives no formulas for.
fn required_bonne(p: &Parameters, method: Method) -> Result<(), Refusal> {
    let origin = required(p.origin_latitude, method, "latitude of natural origin")?;
    required(p.origin_longitude, method, "longitude of natural origin")?;
    if origin == 0.0 {
        return Err(Refusal::Unsupported {
            method: method.name(),
            reason: "a latitude of natural origin on the equator",
        });
    }
    Ok(())
}

/// The near-conformal Lambert's required parameters (section 3.4.1.7), refused on the equator,
/// where its `rO = kO νO / tan ϕO` and `λ = λO + θ′ / sin ϕO` divide by zero.
fn required_near_conformal(p: &Parameters, method: Method) -> Result<(), Refusal> {
    let origin = required(p.origin_latitude, method, "latitude of natural origin")?;
    required(p.origin_longitude, method, "longitude of natural origin")?;
    required(p.scale, method, "scale factor at natural origin")?;
    if origin == 0.0 {
        return Err(Refusal::Unsupported {
            method: method.name(),
            reason: "a latitude of natural origin on the equator",
        });
    }
    Ok(())
}

/// The zoned Transverse Mercator's required parameters (section 3.5.3.3), and a width that gives
/// the section's `1 ≤ Z ≤ 360/W` a whole number of zones round the earth.
fn required_zoned(p: &Parameters, method: Method) -> Result<(), Refusal> {
    required(p.origin_latitude, method, "latitude of natural origin")?;
    required(p.initial_longitude, method, "initial longitude")?;
    let width = required(p.zone_width, method, "zone width")?;
    required(p.scale, method, "scale factor at natural origin")?;
    let zones = std::f64::consts::TAU / width;
    if !(width > 0.0 && (zones - zones.round()).abs() < 1e-9) {
        return Err(Refusal::Unsupported {
            method: method.name(),
            reason: "a zone width that does not divide 360 degrees",
        });
    }
    Ok(())
}

/// The parameters a method's formulas use, or a refusal naming the first missing, and the
/// refusals of the cases its section leaves open.
/// The required parameters of the two methods first printed in Guidance Note 7-2's July 2026
/// revision that state more than an origin: the Lambert 1SP variant B (section 3.4.1.3) and the
/// Local Orthographic (section 3.6.6).
fn required_v74(p: &Parameters, method: Method) -> Result<(), Refusal> {
    if method == Method::LocalOrthographic {
        required(p.origin_latitude, method, "latitude of projection centre")?;
        required(p.origin_longitude, method, "longitude of projection centre")?;
        required(p.azimuth, method, "azimuth at projection centre")?;
        required(p.scale, method, "scale factor at projection centre")?;
    } else {
        required(p.parallel_1, method, "latitude of natural origin")?;
        required(p.scale, method, "scale factor at natural origin")?;
        required(p.origin_latitude, method, "latitude of false origin")?;
        required(p.origin_longitude, method, "longitude of false origin")?;
    }
    Ok(())
}

/// The required parameters of the methods no carried EPSG system states that state more than a
/// natural origin or a false origin and two parallels (ADR 4091).
fn required_unstated_by_carried(p: &Parameters, method: Method) -> Result<(), Refusal> {
    match method {
        Method::MercatorVariantC => {
            required(p.parallel_1, method, "latitude of 1st standard parallel")?;
            required(p.origin_latitude, method, "latitude of false origin")?;
            required(p.origin_longitude, method, "longitude of false origin")?;
        }
        Method::VerticalPerspective => {
            required(p.origin_latitude, method, "latitude of topocentric origin")?;
            required(
                p.origin_longitude,
                method,
                "longitude of topocentric origin",
            )?;
            required(
                p.origin_height,
                method,
                "ellipsoidal height of topocentric origin",
            )?;
            required(p.viewpoint_height, method, "viewpoint height")?;
        }
        Method::VerticalPerspectiveOrthographic => {
            required(p.origin_latitude, method, "latitude of topocentric origin")?;
            required(
                p.origin_longitude,
                method,
                "longitude of topocentric origin",
            )?;
        }
        // Section 3.5.5.2: "The origin is at latitude (φ) = 0, longitude (λ) = 0", and the
        // Pseudo Plate Carrée has no parameter.
        _ => {}
    }
    Ok(())
}

/// The required parameters of the three Polar Stereographic variants, refused where section
/// 3.6.1.2's notes leave the pole unnamed.
fn required_polar(p: &Parameters, method: Method) -> Result<(), Refusal> {
    if method == Method::PolarStereographicA {
        let origin = required(p.origin_latitude, method, "latitude of natural origin")?;
        required(p.origin_longitude, method, "longitude of natural origin")?;
        required(p.scale, method, "scale factor at natural origin")?;
        // Section 3.6.1.2's note 1: the latitude of natural origin only names the pole,
        // and "the only valid entries are ±90°".
        if (origin.abs() - FRAC_PI_2).abs() > 1e-12 {
            return Err(Refusal::Unsupported {
                method: method.name(),
                reason: "a latitude of natural origin other than a pole",
            });
        }
    } else {
        let parallel = required(p.parallel_1, method, "latitude of standard parallel")?;
        required(p.origin_longitude, method, "longitude of origin")?;
        // Note 2 takes the pole from the parallel's hemisphere, which the equator has not.
        if parallel.abs() < f64::MIN_POSITIVE {
            return Err(Refusal::Unsupported {
                method: method.name(),
                reason: "a standard parallel on the equator",
            });
        }
    }
    Ok(())
}

fn required_parameters(p: &Parameters, method: Method) -> Result<(), Refusal> {
    match method {
        Method::TransverseMercator
        | Method::TransverseMercator3D
        | Method::TransverseMercatorSouthOrientated
        | Method::ObliqueStereographic
        | Method::LambertConicConformal1Sp
        | Method::LambertConicConformalWestOrientated => {
            required(p.origin_latitude, method, "latitude of natural origin")?;
            required(p.origin_longitude, method, "longitude of natural origin")?;
            required(p.scale, method, "scale factor at natural origin")?;
        }
        Method::LambertConicConformal2Sp
        | Method::LambertConicConformal2SpBelgium
        | Method::AlbersEqualArea
        | Method::EquidistantConic => {
            required(p.origin_latitude, method, "latitude of false origin")?;
            required(p.origin_longitude, method, "longitude of false origin")?;
            required(p.parallel_1, method, "latitude of 1st standard parallel")?;
            required(p.parallel_2, method, "latitude of 2nd standard parallel")?;
        }
        Method::MercatorVariantA => {
            required(p.origin_longitude, method, "longitude of natural origin")?;
            required(p.scale, method, "scale factor at natural origin")?;
        }
        Method::MercatorVariantC
        | Method::PseudoPlateCarree
        | Method::VerticalPerspective
        | Method::VerticalPerspectiveOrthographic => required_unstated_by_carried(p, method)?,
        Method::MercatorVariantB
        | Method::LambertCylindricalEqualArea
        | Method::LambertCylindricalEqualAreaSpherical
        | Method::EquidistantCylindrical
        | Method::EquidistantCylindricalSpherical => {
            required(p.origin_longitude, method, "longitude of natural origin")?;
            required(p.parallel_1, method, "latitude of 1st standard parallel")?;
        }
        Method::PseudoMercator | Method::EqualEarth => {
            required(p.origin_longitude, method, "longitude of natural origin")?;
        }
        Method::LambertConicConformal1SpVariantB | Method::LocalOrthographic => {
            required_v74(p, method)?;
        }
        Method::CassiniSoldner
        | Method::Orthographic
        | Method::AzimuthalEquidistant
        | Method::HyperbolicCassiniSoldner
        | Method::ModifiedAzimuthalEquidistant
        | Method::GuamProjection
        | Method::NewZealandMapGrid
        | Method::MercatorSpherical
        | Method::LambertAzimuthalEqualArea
        | Method::LambertAzimuthalEqualAreaSpherical
        | Method::AmericanPolyconic => {
            required(p.origin_latitude, method, "latitude of natural origin")?;
            required(p.origin_longitude, method, "longitude of natural origin")?;
        }
        Method::PolarStereographicA | Method::PolarStereographicB | Method::PolarStereographicC => {
            required_polar(p, method)?;
        }
        Method::HotineObliqueMercatorA
        | Method::HotineObliqueMercatorB
        | Method::LabordeObliqueMercator => required_oblique(p, method)?,
        Method::ColombiaUrban => {
            required(p.origin_latitude, method, "latitude of natural origin")?;
            required(p.origin_longitude, method, "longitude of natural origin")?;
            required(p.origin_height, method, "projection plane origin height")?;
        }
        Method::LambertConicConformal2SpMichigan => {
            required(p.origin_latitude, method, "latitude of false origin")?;
            required(p.origin_longitude, method, "longitude of false origin")?;
            required(p.parallel_1, method, "latitude of 1st standard parallel")?;
            required(p.parallel_2, method, "latitude of 2nd standard parallel")?;
            required(p.ellipsoid_scale, method, "ellipsoid scaling factor")?;
        }
        Method::Krovak
        | Method::KrovakNorthOrientated
        | Method::KrovakModified
        | Method::KrovakModifiedNorthOrientated => required_krovak(p, method)?,
        Method::Bonne | Method::BonneSouthOrientated => required_bonne(p, method)?,
        Method::TransverseMercatorZonedGridSystem => required_zoned(p, method)?,
        Method::LambertConicNearConformal => required_near_conformal(p, method)?,
        Method::TunisiaMiningGrid => {
            required(p.origin_latitude, method, "latitude of false origin")?;
            required(p.origin_longitude, method, "longitude of false origin")?;
        }
    }
    Ok(())
}

/// A required parameter, or a refusal naming it.
fn required(value: Option<f64>, method: Method, parameter: &'static str) -> Result<f64, Refusal> {
    value.ok_or(Refusal::MissingParameter {
        method: method.name(),
        parameter,
    })
}

/// `atanh` of a value the formulas keep inside −1..1 for every point on the ellipsoid.
fn atanh(x: f64) -> f64 {
    0.5 * ((1.0 + x) / (1.0 - x)).ln()
}

/// How far past its bound a ratio or an angle may be by `f64`'s rounding alone, a point on the
/// map's own edge being a point of the map.
const ROUNDING: f64 = 1e-12;

/// A reverse formula's sine or cosine, which is within ±1 where the grid point is on the disc an
/// equal-area azimuthal carries the whole earth to, and is not a number where the point is off it:
/// [`Projection::inverse`] refuses the answer that follows, where a clamp would give every such
/// point the origin's antipode.
fn on_disc(ratio: f64) -> f64 {
    if ratio.abs() > 1.0 + ROUNDING {
        f64::NAN
    } else {
        // not a repair: a rounding guard on a ratio already checked to be within ±1, not a file
        // value.
        ratio.clamp(-1.0, 1.0)
    }
}

/// Guidance Note 7-2 section 1.2's wrap of a longitude into −π..π.
///
/// The section states it for a longitude's difference from the origin's (λ − λO), which is what
/// every forward formula takes, and the inverse applies it to the longitude it returns.
fn wrap(longitude: f64) -> f64 {
    let wrapped =
        (longitude + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    // `rem_euclid` maps +π to −π; a longitude stated as +180° keeps its sign.
    if wrapped <= -std::f64::consts::PI && longitude > 0.0 {
        std::f64::consts::PI
    } else {
        wrapped
    }
}

impl Projection {
    /// A projection, refused where the method's formulas need a parameter the system does not
    /// state.
    ///
    /// # Errors
    ///
    /// [`Refusal::MissingParameter`] naming the first parameter missing, and
    /// [`Refusal::Unsupported`] for the cases a method's section leaves open: an Equidistant Conic
    /// whose standard parallels state no cone (ADR 4093), and a Vertical Perspective whose
    /// viewpoint is on or inside the ellipsoid (ADR 4092).
    pub fn new(
        method: Method,
        ellipsoid: Ellipsoid,
        parameters: Parameters,
    ) -> Result<Self, Refusal> {
        required_parameters(&parameters, method)?;
        let projection = Self {
            method,
            ellipsoid,
            parameters,
        };
        let open = match method {
            Method::EquidistantConic => {
                let n = projection.equidistant_cone().n;
                (!n.is_finite() || n.abs() < f64::EPSILON)
                    .then_some("standard parallels that state no cone")
            }
            Method::VerticalPerspective => (!projection.viewpoint_outside())
                .then_some("a viewpoint on or inside the ellipsoid"),
            _ => None,
        };
        match open {
            Some(reason) => Err(Refusal::Unsupported {
                method: method.name(),
                reason,
            }),
            None => Ok(projection),
        }
    }

    /// The reverse of the two azimuthal methods first printed in Guidance Note 7-2's July 2026
    /// revision, sections 3.6.3.3 and 3.6.6.
    fn v74_reverse(&self, x: f64, y: f64) -> Result<LatLon, Refusal> {
        if self.method == Method::LocalOrthographic {
            self.local_orthographic_reverse(x, y)
        } else {
            self.azimuthal_equidistant_reverse(x, y)
        }
    }

    /// The refusal for a point the method's formulas do not reach.
    fn outside(&self) -> Refusal {
        Refusal::OutsideDomain {
            method: self.method.name(),
        }
    }

    /// The easting and northing of a latitude and a longitude, in metres.
    ///
    /// The false easting and northing default to zero where the system states neither, as in
    /// [`Self::inverse`]; the longitude's difference from the origin's is wrapped into −π..π as
    /// section 1.2 says, so a map across the antimeridian projects as one piece.
    ///
    /// # Errors
    ///
    /// [`Refusal::OutsideDomain`] for a latitude past a pole, a non-finite input, and a point the
    /// method sends to infinity or folds onto another — Mercator's poles, a cone's far pole, the
    /// stereographic's antipode, a Transverse Mercator point more than 90° from the central
    /// meridian (whose formulas' `asin` answers for the mirror point instead), and the
    /// spherical Mercator and the Pseudo-Mercator poleward of 88°, where sections 3.5.1.1 and
    /// 3.5.1.2 say their formula is not to be used.
    pub fn forward(&self, point: LatLon) -> Result<GridPoint, Refusal> {
        let LatLon {
            latitude,
            longitude,
        } = point;
        if !latitude.is_finite() || !longitude.is_finite() || latitude.abs() > FRAC_PI_2 + 1e-12 {
            return Err(self.outside());
        }
        // not a repair: a rounding guard on a latitude already checked to lie within the sphere,
        // not a file value.
        let latitude = latitude.clamp(-FRAC_PI_2, FRAC_PI_2);
        let p = &self.parameters;
        if self.method == Method::TransverseMercatorZonedGridSystem {
            return self.zoned_forward(latitude, longitude);
        }
        let delta = wrap(longitude - Self::get(p.origin_longitude));
        if let Some(north) = self.krovak_orientation() {
            // Krovak's false easting and northing are added before the north-orientated variants
            // negate the grid coordinates (sections 3.4.2.1 to 3.4.2.4), so they are applied in
            // `krovak_forward` rather than below.
            let [westing, southing] = self.krovak_forward(latitude, delta);
            let (easting, northing) = if north {
                (-westing, -southing)
            } else {
                (westing, southing)
            };
            return if easting.is_finite() && northing.is_finite() {
                Ok(GridPoint { easting, northing })
            } else {
                Err(self.outside())
            };
        }
        let (x, y) = self.plane_forward(latitude, delta)?;
        // not a repair: this evaluates a reading logged where the string is read; an offset it
        // does not state is `super::system`'s WKT_FALSE_ORIGIN_ABSENT.
        let easting = x + p.false_easting.unwrap_or(0.0);
        let northing = y + p.false_northing.unwrap_or(0.0);
        if easting.is_finite() && northing.is_finite() {
            Ok(GridPoint { easting, northing })
        } else {
            Err(self.outside())
        }
    }

    /// Each method's forward formulas but Krovak's and the zoned grid's, `delta` being λ − λO:
    /// the easting and northing less the false easting and northing.
    fn plane_forward(&self, latitude: f64, delta: f64) -> Result<(f64, f64), Refusal> {
        let p = &self.parameters;
        Ok(match self.method {
            // Transverse Mercator 3D's height is carried across unchanged, so its easting and
            // northing are the general case's.
            Method::TransverseMercator | Method::TransverseMercator3D => {
                self.transverse_mercator_forward(latitude, delta)?
            }
            Method::LambertConicConformal2Sp | Method::LambertConicConformal2SpMichigan => {
                let (n, big_f, r_f) = self.lambert_2sp_cone();
                self.cone_forward(latitude, delta, n, self.lambert_axis() * big_f, r_f)?
            }
            // Section 3.4.1.5: `E = EF + r sin(θ – a)` and `N = NF + rF – r cos(θ – a)`, and
            // `θ = n(λ – λF)`, so the turn is the 2SP evaluation's at `λ – λF – a/n`.
            Method::LambertConicConformal2SpBelgium => {
                let (n, big_f, r_f) = self.lambert_2sp_cone();
                let turned = delta - BELGIUM_TURN / n;
                self.cone_forward(latitude, turned, n, self.lambert_axis() * big_f, r_f)?
            }
            Method::HyperbolicCassiniSoldner => self.hyperbolic_cassini_forward(latitude, delta),
            Method::ModifiedAzimuthalEquidistant => {
                self.modified_azimuthal_forward(latitude, delta)
            }
            Method::GuamProjection => self.guam_forward(latitude, delta),
            Method::MercatorSpherical => self.spherical_mercator_forward(latitude, delta)?,
            Method::LambertConicNearConformal => self.near_conformal_forward(latitude, delta),
            Method::NewZealandMapGrid => self.nzmg_forward(latitude, delta),
            Method::TunisiaMiningGrid => self.tunisia_forward(latitude, delta),
            Method::LambertConicConformal1Sp | Method::LambertConicConformal1SpVariantB => {
                let (n, big_f, r0) = self.lambert_1sp_cone();
                let a = self.ellipsoid.semi_major_axis;
                let k0 = Self::get(p.scale);
                self.cone_forward(latitude, delta, n, a * big_f * k0, r0)?
            }
            Method::AzimuthalEquidistant => self.azimuthal_equidistant_forward(latitude, delta),
            Method::LocalOrthographic => self.local_orthographic_forward(latitude, delta)?,
            Method::MercatorVariantA | Method::MercatorVariantB => {
                self.mercator_forward(latitude, delta)?
            }
            Method::MercatorVariantC
            | Method::EquidistantConic
            | Method::PseudoPlateCarree
            | Method::VerticalPerspective
            | Method::VerticalPerspectiveOrthographic
            | Method::Orthographic => self.unstated_by_carried_forward(latitude, delta)?,
            Method::PseudoMercator => self.pseudo_mercator_forward(latitude, delta)?,
            Method::AlbersEqualArea => self.albers_forward(latitude, delta),
            Method::ObliqueStereographic => self.oblique_stereographic_forward(latitude, delta)?,
            Method::CassiniSoldner => self.cassini_forward(latitude, delta),
            Method::LambertAzimuthalEqualArea => self.azimuthal_forward(latitude, delta),
            Method::PolarStereographicA
            | Method::PolarStereographicB
            | Method::PolarStereographicC => self.polar_forward(latitude, delta),
            // Section 3.5.3.4: the westing and the southing are the general case's terms
            // subtracted from the false easting and northing.
            Method::TransverseMercatorSouthOrientated => {
                let (x, y) = self.transverse_mercator_forward(latitude, delta)?;
                (-x, -y)
            }
            // Section 3.4.1.4: `W = FE − r sin θ`, the northing as in the 1SP variant.
            Method::LambertConicConformalWestOrientated => {
                let (n, big_f, r0) = self.lambert_1sp_cone();
                let a = self.ellipsoid.semi_major_axis;
                let k0 = Self::get(p.scale);
                let (x, y) = self.cone_forward(latitude, delta, n, a * big_f * k0, r0)?;
                (-x, y)
            }
            Method::HotineObliqueMercatorA | Method::HotineObliqueMercatorB => {
                self.hotine_forward(latitude, delta)
            }
            Method::ColombiaUrban => self.urban_forward(latitude, delta),
            Method::LambertAzimuthalEqualAreaSpherical => {
                self.spherical_azimuthal_forward(latitude, delta)
            }
            Method::AmericanPolyconic => self.polyconic_forward(latitude, delta),
            Method::EqualEarth => self.equal_earth_forward(latitude, delta),
            Method::LambertCylindricalEqualArea => {
                self.cylindrical_equal_area_forward(latitude, delta)
            }
            Method::LambertCylindricalEqualAreaSpherical => {
                self.spherical_cylindrical_equal_area_forward(latitude, delta)
            }
            Method::EquidistantCylindrical => self.equidistant_forward(latitude, delta),
            Method::EquidistantCylindricalSpherical => {
                self.spherical_equidistant_forward(latitude, delta)
            }
            Method::Bonne => self.bonne_forward(latitude, delta),
            // Section 3.4.4.1: `W = FE − ρ sin T` and `S = FN − (a mO / sin ϕO − ρ cos T)`, the
            // general case's terms subtracted from the false easting and northing.
            Method::BonneSouthOrientated => {
                let (x, y) = self.bonne_forward(latitude, delta);
                (-x, -y)
            }
            Method::LabordeObliqueMercator => self.laborde_forward(latitude, delta),
            // Evaluated above, where `krovak_orientation` answers for every Krovak method and the
            // zoned grid's own branch for its zones.
            Method::Krovak
            | Method::KrovakNorthOrientated
            | Method::KrovakModified
            | Method::KrovakModifiedNorthOrientated
            | Method::TransverseMercatorZonedGridSystem => return Err(self.outside()),
        })
    }

    /// The latitude and longitude of an easting and a northing, in metres.
    ///
    /// The false easting and northing default to zero where the system states neither, a reading
    /// `super::system` logs: every method's formulas subtract them. Every other
    /// parameter a method uses was required by [`Self::new`].
    ///
    /// # Errors
    ///
    /// [`Refusal::NoConvergence`] where an iterated latitude does not settle within
    /// `MAX_ITERATIONS`, and [`Refusal::OutsideDomain`] where the point is one the method's
    /// formulas do not reach — a non-finite answer is refused, never returned, and so is a
    /// Pseudo-Mercator latitude poleward of 88°, section 3.5.1.2's limit in this direction too.
    pub fn inverse(&self, easting: f64, northing: f64) -> Result<LatLon, Refusal> {
        let p = &self.parameters;
        if let Some(north) = self.krovak_orientation() {
            let (westing, southing) = if north {
                (-easting, -northing)
            } else {
                (easting, northing)
            };
            let answer = self.krovak_inverse(westing, southing)?;
            return if answer.latitude.is_finite()
                && answer.longitude.is_finite()
                && answer.latitude.abs() <= FRAC_PI_2 + 1e-12
            {
                Ok(LatLon {
                    // not a repair: a rounding guard on a latitude already checked to lie within
                    // the sphere, not a file value.
                    latitude: answer.latitude.clamp(-FRAC_PI_2, FRAC_PI_2),
                    longitude: wrap(answer.longitude),
                })
            } else {
                Err(self.outside())
            };
        }
        if self.method == Method::TransverseMercatorZonedGridSystem {
            return self.zoned_inverse(easting, northing);
        }
        // not a repair: this evaluates a reading logged where the string is read, as in `forward`.
        let x = easting - p.false_easting.unwrap_or(0.0);
        let y = northing - p.false_northing.unwrap_or(0.0);
        let answer = self.plane_inverse(x, y)?;
        let within_method = !matches!(
            self.method,
            Method::PseudoMercator | Method::MercatorSpherical
        ) || answer.latitude.abs() <= PSEUDO_MERCATOR_LIMIT;
        if answer.latitude.is_finite()
            && answer.longitude.is_finite()
            && answer.latitude.abs() <= FRAC_PI_2 + 1e-12
            && within_method
        {
            Ok(LatLon {
                // not a repair: a rounding guard on a latitude already checked to lie within the
                // sphere, not a file value.
                latitude: answer.latitude.clamp(-FRAC_PI_2, FRAC_PI_2),
                longitude: wrap(answer.longitude),
            })
        } else {
            Err(self.outside())
        }
    }

    /// The forward formulas of the methods no carried EPSG system states (ADR 4091), less the
    /// false easting and northing.
    fn unstated_by_carried_forward(
        &self,
        latitude: f64,
        delta: f64,
    ) -> Result<(f64, f64), Refusal> {
        Ok(match self.method {
            // Section 3.5.1's variant C: `N = (NF – M) + a kO ln{…}`, variant B's northing less
            // the false origin's `M`.
            Method::MercatorVariantC => {
                let (x, y) = self.mercator_forward(latitude, delta)?;
                (x, y - self.mercator_false_origin())
            }
            Method::EquidistantConic => self.equidistant_conic_forward(latitude, delta),
            // Section 3.5.5.2: `X = λ` and `Y = φ`, the origin at λ = 0.
            Method::PseudoPlateCarree => (delta, latitude),
            _ => self.perspective_forward(latitude, delta)?,
        })
    }

    /// The reverse formulas of the methods no carried EPSG system states (ADR 4091), `x` and `y`
    /// being the easting and northing less the false easting and northing.
    fn unstated_by_carried_reverse(&self, x: f64, y: f64) -> Result<LatLon, Refusal> {
        Ok(match self.method {
            // Section 3.5.1's variant C: `t = B^((NF – M – N)/(a kO))`, variant B's with the
            // false origin's `M` added back to the northing.
            Method::MercatorVariantC => self.mercator(x, y + self.mercator_false_origin()),
            Method::EquidistantConic => self.equidistant_conic(x, y),
            // Section 3.5.5.2: `φ = Y` and `λ = X`.
            Method::PseudoPlateCarree => LatLon {
                latitude: y,
                longitude: x,
            },
            _ => self.perspective_reverse(x, y)?,
        })
    }

    /// Each method's reverse formulas but Krovak's and the zoned grid's, `x` and `y` being the
    /// easting and northing less the false easting and northing.
    fn plane_inverse(&self, x: f64, y: f64) -> Result<LatLon, Refusal> {
        Ok(match self.method {
            Method::TransverseMercator | Method::TransverseMercator3D => {
                self.transverse_mercator(x, y)?
            }
            Method::LambertConicConformal2Sp | Method::LambertConicConformal2SpMichigan => {
                self.lambert_2sp(x, y)?
            }
            // Section 3.4.1.5's reverse: `λ = [(θ′ + a)/n] + λF`.
            Method::LambertConicConformal2SpBelgium => {
                let answer = self.lambert_2sp(x, y)?;
                let (n, _, _) = self.lambert_2sp_cone();
                LatLon {
                    longitude: answer.longitude + BELGIUM_TURN / n,
                    ..answer
                }
            }
            Method::HyperbolicCassiniSoldner => self.hyperbolic_cassini(x, y),
            Method::ModifiedAzimuthalEquidistant => self.modified_azimuthal(x, y),
            Method::GuamProjection => self.guam(x, y),
            Method::MercatorSpherical => self.spherical_mercator(x, y),
            Method::LambertConicNearConformal => self.near_conformal(x, y)?,
            Method::NewZealandMapGrid => self.nzmg(x, y)?,
            Method::TunisiaMiningGrid => self.tunisia(x, y),
            Method::LambertConicConformal1Sp | Method::LambertConicConformal1SpVariantB => {
                self.lambert_1sp(x, y)?
            }
            Method::AzimuthalEquidistant | Method::LocalOrthographic => self.v74_reverse(x, y)?,
            Method::MercatorVariantA | Method::MercatorVariantB => self.mercator(x, y),
            Method::MercatorVariantC
            | Method::EquidistantConic
            | Method::PseudoPlateCarree
            | Method::VerticalPerspective
            | Method::VerticalPerspectiveOrthographic
            | Method::Orthographic => self.unstated_by_carried_reverse(x, y)?,
            Method::PseudoMercator => self.pseudo_mercator(x, y),
            Method::AlbersEqualArea => self.albers(x, y),
            Method::ObliqueStereographic => self.oblique_stereographic(x, y)?,
            Method::CassiniSoldner => self.cassini(x, y),
            Method::LambertAzimuthalEqualArea => self.azimuthal(x, y),
            Method::PolarStereographicA
            | Method::PolarStereographicB
            | Method::PolarStereographicC => self.polar(x, y),
            // Section 3.5.3.4's reverse: `M1 = MO − (S − FN)/kO` and `D = −(W − FE)/(ν1 kO)`,
            // the general case's with both offsets negated.
            Method::TransverseMercatorSouthOrientated => self.transverse_mercator(-x, -y)?,
            // Section 3.4.1.4's reverse: θ′ and r′ from `FE − W`, the 1SP variant's easting
            // offset negated.
            Method::LambertConicConformalWestOrientated => self.lambert_1sp(-x, y)?,
            Method::HotineObliqueMercatorA | Method::HotineObliqueMercatorB => {
                self.hotine_inverse(x, y)
            }
            Method::ColombiaUrban => self.urban_inverse(x, y),
            Method::LambertAzimuthalEqualAreaSpherical => self.spherical_azimuthal(x, y),
            Method::AmericanPolyconic => self.polyconic(x, y)?,
            Method::EqualEarth => self.equal_earth(x, y)?,
            Method::LambertCylindricalEqualArea => self.cylindrical_equal_area(x, y),
            Method::LambertCylindricalEqualAreaSpherical => {
                self.spherical_cylindrical_equal_area(x, y)
            }
            Method::EquidistantCylindrical => self.equidistant(x, y),
            Method::EquidistantCylindricalSpherical => self.spherical_equidistant(x, y),
            Method::Bonne => self.bonne(x, y),
            // Section 3.4.4.1's reverse: `X = FE − W` and `Y = FN − S`.
            Method::BonneSouthOrientated => self.bonne(-x, -y),
            Method::LabordeObliqueMercator => self.laborde(x, y)?,
            // Evaluated above, where `krovak_orientation` answers for every Krovak method and the
            // zoned grid's own branch for its zones.
            Method::Krovak
            | Method::KrovakNorthOrientated
            | Method::KrovakModified
            | Method::KrovakModifiedNorthOrientated
            | Method::TransverseMercatorZonedGridSystem => return Err(self.outside()),
        })
    }

    /// A parameter [`Self::new`] has already required.
    fn get(value: Option<f64>) -> f64 {
        // `new` refused every projection whose method's formulas use a parameter it lacks, so
        // the zero is never read; it is not a default for any parameter.
        // not a repair: the comment above states it: the parameter is required by construction and
        // never read absent.
        value.unwrap_or(0.0)
    }

    /// Section 3.5.3.1's constants of the projection, which its forward and reverse formulas
    /// both begin from.
    fn jhs(&self) -> Jhs {
        let latitude_0 = Self::get(self.parameters.origin_latitude);
        let a = self.ellipsoid.semi_major_axis;
        let f = self.ellipsoid.flattening();
        let e = self.ellipsoid.eccentricity();
        let n = f / (2.0 - f);
        let (n2, n3, n4) = (n * n, n * n * n, n * n * n * n);
        let b = a / (1.0 + n) * (1.0 + n2 / 4.0 + n4 / 64.0);
        let h = [
            n / 2.0 - 2.0 / 3.0 * n2 + 5.0 / 16.0 * n3 + 41.0 / 180.0 * n4,
            13.0 / 48.0 * n2 - 3.0 / 5.0 * n3 + 557.0 / 1440.0 * n4,
            61.0 / 240.0 * n3 - 103.0 / 140.0 * n4,
            49561.0 / 161_280.0 * n4,
        ];
        let m0 = if latitude_0 == 0.0 {
            0.0
        } else if (latitude_0.abs() - FRAC_PI_2).abs() < f64::EPSILON {
            b * latitude_0
        } else {
            let q0 = latitude_0.tan().asinh() - e * atanh(e * latitude_0.sin());
            // The section's own simplification: ξO0 = βO = atan(sinh QO).
            let xi_00 = q0.sinh().atan();
            let xi_0 = xi_00
                + MULTIPLES
                    .iter()
                    .zip(h)
                    .map(|(multiple, coefficient)| coefficient * (multiple * xi_00).sin())
                    .sum::<f64>();
            b * xi_0
        };
        Jhs { n, b, h, m0 }
    }

    /// Guidance Note 7-2 section 3.5.3.1, the JHS forward formulas.
    ///
    /// A point more than 90° of longitude from the central meridian is refused: there
    /// `cos β sin(λ − λO)` takes the value of the point mirrored across the 90° meridian, and the
    /// formulas' `asin` returns that mirror's grid position rather than this point's.
    fn transverse_mercator_forward(
        &self,
        latitude: f64,
        delta: f64,
    ) -> Result<(f64, f64), Refusal> {
        if delta.abs() > FRAC_PI_2 {
            return Err(self.outside());
        }
        let k0 = Self::get(self.parameters.scale);
        let e = self.ellipsoid.eccentricity();
        let Jhs { b, h, m0, .. } = self.jhs();
        let q = latitude.tan().asinh() - e * atanh(e * latitude.sin());
        let beta = q.sinh().atan();
        let eta_0 = atanh(beta.cos() * delta.sin());
        // `sin β cosh η0` is at most one within 90° of the central meridian; the clamp keeps a
        // rounding past it from becoming a NaN.
        // not a repair: the clamp keeps a rounding past one from becoming NaN, an arithmetic guard
        // not a file value.
        let xi_0 = (beta.sin() * eta_0.cosh()).clamp(-1.0, 1.0).asin();
        let (mut xi, mut eta) = (xi_0, eta_0);
        for (&multiple, coefficient) in MULTIPLES.iter().zip(h) {
            xi += coefficient * (multiple * xi_0).sin() * (multiple * eta_0).cosh();
            eta += coefficient * (multiple * xi_0).cos() * (multiple * eta_0).sinh();
        }
        Ok((k0 * b * eta, k0 * (b * xi - m0)))
    }

    /// Guidance Note 7-2 section 3.5.3.1, the JHS reverse formulas.
    fn transverse_mercator(&self, x: f64, y: f64) -> Result<LatLon, Refusal> {
        let p = &self.parameters;
        let (longitude_0, k0) = (Self::get(p.origin_longitude), Self::get(p.scale));
        let e = self.ellipsoid.eccentricity();
        let Jhs { n, b, m0, .. } = self.jhs();
        let (n2, n3, n4) = (n * n, n * n * n, n * n * n * n);
        let h_reverse = [
            n / 2.0 - 2.0 / 3.0 * n2 + 37.0 / 96.0 * n3 - 1.0 / 360.0 * n4,
            1.0 / 48.0 * n2 + 1.0 / 15.0 * n3 - 437.0 / 1440.0 * n4,
            17.0 / 480.0 * n3 - 37.0 / 840.0 * n4,
            4397.0 / 161_280.0 * n4,
        ];
        let eta_prime = x / (b * k0);
        let xi_prime = (y + k0 * m0) / (b * k0);
        let (mut xi_sum, mut eta_sum) = (0.0, 0.0);
        for (&twice, coefficient) in MULTIPLES.iter().zip(h_reverse) {
            xi_sum += coefficient * (twice * xi_prime).sin() * (twice * eta_prime).cosh();
            eta_sum += coefficient * (twice * xi_prime).cos() * (twice * eta_prime).sinh();
        }
        let xi_0 = xi_prime - xi_sum;
        let eta_0 = eta_prime - eta_sum;
        let beta = (xi_0.sin() / eta_0.cosh()).asin();
        let q_prime = beta.tan().asinh();
        let mut q = q_prime;
        let mut converged = false;
        for _ in 0..MAX_ITERATIONS {
            let next = q_prime + e * atanh(e * q.tanh());
            let done = (next - q).abs() < CONVERGED;
            q = next;
            if done {
                converged = true;
                break;
            }
        }
        if !converged {
            return Err(Refusal::NoConvergence {
                method: self.method.name(),
            });
        }
        Ok(LatLon {
            latitude: q.sinh().atan(),
            longitude: longitude_0 + (eta_0.tanh() / beta.cos()).asin(),
        })
    }

    /// `m` and `t` of Guidance Note 7-2 section 3.4.1.1, at one latitude.
    fn lambert_m_t(&self, latitude: f64) -> (f64, f64) {
        let e = self.ellipsoid.eccentricity();
        let e2 = self.ellipsoid.eccentricity_squared();
        let s = latitude.sin();
        let m = latitude.cos() / (1.0 - e2 * s * s).sqrt();
        let t = (FRAC_PI_4 - latitude / 2.0).tan() / ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0);
        (m, t)
    }

    /// The semi-major axis the 2SP formulas scale `r` and `t′` by: the ellipsoid's, or for the
    /// Michigan variant `a K`, section 3.4.1.6's "r = a K F tⁿ for rF and r" and "t' = (r'/(a K
    /// F))^1/n".
    fn lambert_axis(&self) -> f64 {
        let a = self.ellipsoid.semi_major_axis;
        if self.method == Method::LambertConicConformal2SpMichigan {
            a * Self::get(self.parameters.ellipsoid_scale)
        } else {
            a
        }
    }

    /// Section 3.4.1.1's cone: `n`, `F` and `rF`, the radius of the false origin's parallel.
    fn lambert_2sp_cone(&self) -> (f64, f64, f64) {
        let p = &self.parameters;
        let a = self.lambert_axis();
        let (m1, t1) = self.lambert_m_t(Self::get(p.parallel_1));
        let (m2, t2) = self.lambert_m_t(Self::get(p.parallel_2));
        let (_, t_f) = self.lambert_m_t(Self::get(p.origin_latitude));
        let n = (m1.ln() - m2.ln()) / (t1.ln() - t2.ln());
        let big_f = m1 / (n * t1.powf(n));
        (n, big_f, a * big_f * t_f.powf(n))
    }

    /// Section 3.4.1.2's cone: `n = sin φO`, `F`, and `rO`, the radius of the natural origin's
    /// parallel with the scale factor applied.
    ///
    /// Section 3.4.1.3's variant B is the same cone placed by a false origin, so its third value
    /// is `rF`, the false origin's parallel's radius:
    ///
    /// - `rF = a F tF^n kO`
    ///
    /// with `tF` the `t` of the latitude of false origin φF, and `θ = n(λ – λO)` with `λO = λF`.
    fn lambert_1sp_cone(&self) -> (f64, f64, f64) {
        let p = &self.parameters;
        let a = self.ellipsoid.semi_major_axis;
        let k0 = Self::get(p.scale);
        let variant_b = self.method == Method::LambertConicConformal1SpVariantB;
        let latitude_0 = Self::get(if variant_b {
            p.parallel_1
        } else {
            p.origin_latitude
        });
        let (m0, t0) = self.lambert_m_t(latitude_0);
        let n = latitude_0.sin();
        let big_f = m0 / (n * t0.powf(n));
        let t_origin = if variant_b {
            self.lambert_m_t(Self::get(p.origin_latitude)).1
        } else {
            t0
        };
        (n, big_f, a * big_f * t_origin.powf(n) * k0)
    }

    /// The forward formulas both Lambert variants share — `E − EF = r sin θ`, `N − NF = rO −
    /// r cos θ`, with `r = scale · tⁿ` and `θ = n(λ − λO)` — where `scale` is `aF` for the 2SP
    /// variant and `aFkO` for the 1SP (sections 3.4.1.1 and 3.4.1.2).
    ///
    /// The pole on the far side from the cone's apex — the south pole of a northern cone — is
    /// where `t` is infinite, and is refused.
    fn cone_forward(
        &self,
        latitude: f64,
        delta: f64,
        n: f64,
        scale: f64,
        r_origin: f64,
    ) -> Result<(f64, f64), Refusal> {
        if latitude * n.signum() <= -(FRAC_PI_2 - AT_THE_POLE) {
            return Err(self.outside());
        }
        let (_, t) = self.lambert_m_t(latitude);
        let r = scale * t.powf(n);
        let theta = n * delta;
        Ok((r * theta.sin(), r_origin - r * theta.cos()))
    }

    /// The common tail of both Lambert variants: θ′ and t′ to a latitude, by section 3.4.1.1's
    /// iteration, which the section expects to settle in three or four steps.
    fn lambert_latitude(&self, t_prime: f64) -> Result<f64, Refusal> {
        let e = self.ellipsoid.eccentricity();
        let mut latitude = FRAC_PI_2 - 2.0 * t_prime.atan();
        for _ in 0..MAX_ITERATIONS {
            let s = latitude.sin();
            let next =
                FRAC_PI_2 - 2.0 * (t_prime * ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0)).atan();
            let done = (next - latitude).abs() < CONVERGED;
            latitude = next;
            if done {
                return Ok(latitude);
            }
        }
        Err(Refusal::NoConvergence {
            method: self.method.name(),
        })
    }

    /// Guidance Note 7-2 section 3.4.1.1's reverse formulas.
    ///
    /// The section gives r′ the sign of n, and for a negative n "the signs of both arguments of
    /// the atan2 function must be reversed": the forward formulas make `E − EF = r sin θ` and
    /// `rF − (N − NF) = r cos θ` with `r` of n's sign, and an `atan2` of two arguments both
    /// negated is θ ± π. Its second worked example is a southern cone.
    fn lambert_2sp(&self, x: f64, y: f64) -> Result<LatLon, Refusal> {
        let a = self.lambert_axis();
        let (n, big_f, r_f) = self.lambert_2sp_cone();
        let sign = n.signum();
        let r_prime = sign * (x * x + (r_f - y).powi(2)).sqrt();
        let t_prime = (r_prime / (a * big_f)).powf(1.0 / n);
        let theta = (sign * x).atan2(sign * (r_f - y));
        Ok(LatLon {
            latitude: self.lambert_latitude(t_prime)?,
            longitude: theta / n + Self::get(self.parameters.origin_longitude),
        })
    }

    /// Guidance Note 7-2 section 3.4.1.2's reverse formulas, the 2SP tail with `n = sin φO`, the
    /// natural origin, and the scale factor.
    fn lambert_1sp(&self, x: f64, y: f64) -> Result<LatLon, Refusal> {
        let p = &self.parameters;
        let a = self.ellipsoid.semi_major_axis;
        let k0 = Self::get(p.scale);
        let (n, big_f, r0) = self.lambert_1sp_cone();
        let sign = n.signum();
        let r_prime = sign * (x * x + (r0 - y).powi(2)).sqrt();
        let t_prime = (r_prime / (a * k0 * big_f)).powf(1.0 / n);
        let theta = (sign * x).atan2(sign * (r0 - y));
        Ok(LatLon {
            latitude: self.lambert_latitude(t_prime)?,
            longitude: theta / n + Self::get(p.origin_longitude),
        })
    }

    /// Section 3.5.1's scale factor on the equator: stated for variant A, and for variants B and
    /// C derived from the standard parallel, which the section takes as its absolute value.
    fn mercator_scale(&self) -> f64 {
        let p = &self.parameters;
        if matches!(
            self.method,
            Method::MercatorVariantB | Method::MercatorVariantC
        ) {
            let e2 = self.ellipsoid.eccentricity_squared();
            let parallel = Self::get(p.parallel_1).abs();
            parallel.cos() / (1.0 - e2 * parallel.sin().powi(2)).sqrt()
        } else {
            Self::get(p.scale)
        }
    }

    /// Section 3.5.1's `M` of variant C, the northing of the false origin on the variant B grid:
    /// `M = a kO ln{tan(π/4 + φF/2)[(1 – e sin φF)/(1 + e sin φF)]^(e/2)}`.
    fn mercator_false_origin(&self) -> f64 {
        let a = self.ellipsoid.semi_major_axis;
        let e = self.ellipsoid.eccentricity();
        let latitude = Self::get(self.parameters.origin_latitude);
        let s = latitude.sin();
        a * self.mercator_scale()
            * ((FRAC_PI_4 + latitude / 2.0).tan() * ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0))
                .ln()
    }

    /// Guidance Note 7-2 section 3.5.1's forward formulas for variants A and B; both poles are at
    /// infinite northing and are refused.
    fn mercator_forward(&self, latitude: f64, delta: f64) -> Result<(f64, f64), Refusal> {
        if latitude.abs() >= FRAC_PI_2 - AT_THE_POLE {
            return Err(self.outside());
        }
        let a = self.ellipsoid.semi_major_axis;
        let e = self.ellipsoid.eccentricity();
        let k0 = self.mercator_scale();
        let s = latitude.sin();
        let isometric = ((FRAC_PI_4 + latitude / 2.0).tan()
            * ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0))
        .ln();
        Ok((a * k0 * delta, a * k0 * isometric))
    }

    /// Guidance Note 7-2 section 3.5.1's reverse formulas for variants A and B: the series in χ
    /// for latitude, which needs no iteration.
    fn mercator(&self, x: f64, y: f64) -> LatLon {
        let a = self.ellipsoid.semi_major_axis;
        let e2 = self.ellipsoid.eccentricity_squared();
        let k0 = self.mercator_scale();
        let t = (-y / (a * k0)).exp();
        let chi = FRAC_PI_2 - 2.0 * t.atan();
        let (e4, e6, e8) = (e2 * e2, e2 * e2 * e2, e2 * e2 * e2 * e2);
        let latitude = chi
            + (e2 / 2.0 + 5.0 * e4 / 24.0 + e6 / 12.0 + 13.0 * e8 / 360.0) * (2.0 * chi).sin()
            + (7.0 * e4 / 48.0 + 29.0 * e6 / 240.0 + 811.0 * e8 / 11520.0) * (4.0 * chi).sin()
            + (7.0 * e6 / 120.0 + 81.0 * e8 / 1120.0) * (6.0 * chi).sin()
            + (4279.0 * e8 / 161_280.0) * (8.0 * chi).sin();
        LatLon {
            latitude,
            longitude: x / (a * k0) + Self::get(self.parameters.origin_longitude),
        }
    }

    /// Guidance Note 7-2 section 3.5.1.2's forward formulas: the sphere's, on the ellipsoid's
    /// semi-major axis, refused poleward of the section's 88°.
    fn pseudo_mercator_forward(&self, latitude: f64, delta: f64) -> Result<(f64, f64), Refusal> {
        if latitude.abs() > PSEUDO_MERCATOR_LIMIT {
            return Err(self.outside());
        }
        let a = self.ellipsoid.semi_major_axis;
        Ok((a * delta, a * (FRAC_PI_4 + latitude / 2.0).tan().ln()))
    }

    /// Guidance Note 7-2 section 3.5.1.2's reverse formulas: the sphere's, on the ellipsoid's
    /// semi-major axis, which is what makes the method a separate one.
    fn pseudo_mercator(&self, x: f64, y: f64) -> LatLon {
        let a = self.ellipsoid.semi_major_axis;
        let d = -y / a;
        LatLon {
            latitude: FRAC_PI_2 - 2.0 * d.exp().atan(),
            longitude: x / a + Self::get(self.parameters.origin_longitude),
        }
    }

    /// α of Guidance Note 7-2 section 3.4.3 at one latitude, with its spherical limit `2 sin φ`
    /// where the eccentricity is zero and the formula's `1/(2e)` has no value.
    fn albers_alpha(&self, latitude: f64) -> f64 {
        let e = self.ellipsoid.eccentricity();
        let e2 = self.ellipsoid.eccentricity_squared();
        let s = latitude.sin();
        if e == 0.0 {
            return 2.0 * s;
        }
        (1.0 - e2)
            * (s / (1.0 - e2 * s * s) - 1.0 / (2.0 * e) * ((1.0 - e * s) / (1.0 + e * s)).ln())
    }

    /// Section 3.4.3's cone: `n`, `C` and `ρO`.
    fn albers_cone(&self) -> (f64, f64, f64) {
        let p = &self.parameters;
        let a = self.ellipsoid.semi_major_axis;
        let e2 = self.ellipsoid.eccentricity_squared();
        let m = |latitude: f64| latitude.cos() / (1.0 - e2 * latitude.sin().powi(2)).sqrt();
        let (phi_1, phi_2) = (Self::get(p.parallel_1), Self::get(p.parallel_2));
        let (m1, m2) = (m(phi_1), m(phi_2));
        let (alpha_1, alpha_2) = (self.albers_alpha(phi_1), self.albers_alpha(phi_2));
        let alpha_0 = self.albers_alpha(Self::get(p.origin_latitude));
        let n = (m1 * m1 - m2 * m2) / (alpha_2 - alpha_1);
        let c = m1 * m1 + n * alpha_1;
        (n, c, a * (c - n * alpha_0).sqrt() / n)
    }

    /// Guidance Note 7-2 section 3.4.3's forward formulas, which reach every point of the
    /// ellipsoid: an equal-area cone has no point at infinity.
    fn albers_forward(&self, latitude: f64, delta: f64) -> (f64, f64) {
        let a = self.ellipsoid.semi_major_axis;
        let (n, c, rho_0) = self.albers_cone();
        let rho = a * (c - n * self.albers_alpha(latitude)).sqrt() / n;
        let theta = n * delta;
        (rho * theta.sin(), rho_0 - rho * theta.cos())
    }

    /// Guidance Note 7-2 section 3.4.3's reverse formulas: the authalic latitude and the series
    /// from it, which needs no iteration. For a negative n the section reverses the signs of both
    /// of θ's `atan2` arguments, as section 3.4.1.1 does.
    fn albers(&self, x: f64, y: f64) -> LatLon {
        let a = self.ellipsoid.semi_major_axis;
        let e = self.ellipsoid.eccentricity();
        let e2 = self.ellipsoid.eccentricity_squared();
        let (n, c, rho_0) = self.albers_cone();
        let rho = (x * x + (rho_0 - y).powi(2)).sqrt();
        let sign = n.signum();
        let theta = (sign * x).atan2(sign * (rho_0 - y));
        let alpha_prime = (c - rho * rho * n * n / (a * a)) / n;
        let denominator = if e == 0.0 {
            2.0
        } else {
            1.0 - (1.0 - e2) / (2.0 * e) * ((1.0 - e) / (1.0 + e)).ln()
        };
        // not a repair: the clamp keeps a rounding past one from becoming NaN, an arithmetic guard
        // not a file value.
        let beta = (alpha_prime / denominator).clamp(-1.0, 1.0).asin();
        let (e4, e6) = (e2 * e2, e2 * e2 * e2);
        let latitude = beta
            + (e2 / 3.0 + 31.0 * e4 / 180.0 + 517.0 * e6 / 5040.0) * (2.0 * beta).sin()
            + (23.0 * e4 / 360.0 + 251.0 * e6 / 3780.0) * (4.0 * beta).sin()
            + (761.0 * e6 / 45360.0) * (6.0 * beta).sin();
        LatLon {
            latitude,
            longitude: Self::get(self.parameters.origin_longitude) + theta / n,
        }
    }

    /// Section 3.6.1.1's hemisphere of the origin: `1` for an origin on or north of the equator,
    /// `−1` south of it.
    ///
    /// The section has the signs of E, N, λO and λ reversed in its equations for a centre in the
    /// southern hemisphere (its sentence is quoted in ADR 4094). Reversing those four alone changes nothing a southern centre needs: the formulas are odd in
    /// `λ – λO` through `E` and even through `N`, so the first three reversals cancel, and the
    /// reversal of `N` alone sends the centre's southern neighbours north. The sentence is read as
    /// the reflection in the equator it describes — the equations evaluated for the northern
    /// mirror of the centre and the point, φO and φ reversed with `N` (ADR 4094).
    fn stereographic_hemisphere(&self) -> f64 {
        if Self::get(self.parameters.origin_latitude) < 0.0 {
            -1.0
        } else {
            1.0
        }
    }

    /// Section 3.6.1.1's conformal sphere at the projection's origin, or at its northern mirror
    /// for a southern origin.
    fn conformal_sphere(&self) -> ConformalSphere {
        let e = self.ellipsoid.eccentricity();
        let e2 = self.ellipsoid.eccentricity_squared();
        let latitude_0 =
            self.stereographic_hemisphere() * Self::get(self.parameters.origin_latitude);
        let s0 = latitude_0.sin();
        let r = (self.ellipsoid.meridian_radius(latitude_0)
            * self.ellipsoid.prime_vertical_radius(latitude_0))
        .sqrt();
        let n = (1.0 + e2 * latitude_0.cos().powi(4) / (1.0 - e2)).sqrt();
        let s1 = (1.0 + s0) / (1.0 - s0);
        let s2 = (1.0 - e * s0) / (1.0 + e * s0);
        let w1 = (s1 * s2.powf(e)).powf(n);
        let sin_chi_00 = (w1 - 1.0) / (w1 + 1.0);
        let c = (n + s0) * (1.0 - sin_chi_00) / ((n - s0) * (1.0 + sin_chi_00));
        let w2 = c * w1;
        let chi_0 = ((w2 - 1.0) / (w2 + 1.0)).asin();
        ConformalSphere { r, n, c, chi_0 }
    }

    /// Guidance Note 7-2 section 3.6.1.1's forward formulas: onto the conformal sphere, then the
    /// sphere's stereographic projection from the origin's antipode, which is refused.
    ///
    /// `sin χ` is evaluated as `1 − 2/(w + 1)`, the section's `(w − 1)/(w + 1)` rearranged, so
    /// that a pole — where `w` is infinite or zero — gives ±1 rather than infinity over infinity.
    /// A southern centre is evaluated through its northern mirror
    /// ([`Self::stereographic_hemisphere`]).
    fn oblique_stereographic_forward(
        &self,
        latitude: f64,
        delta: f64,
    ) -> Result<(f64, f64), Refusal> {
        let e = self.ellipsoid.eccentricity();
        let k0 = Self::get(self.parameters.scale);
        let hemisphere = self.stereographic_hemisphere();
        let ConformalSphere { r, n, c, chi_0 } = self.conformal_sphere();
        let s = (hemisphere * latitude).sin();
        let sa = (1.0 + s) / (1.0 - s);
        let sb = (1.0 - e * s) / (1.0 + e * s);
        let w = c * (sa * sb.powf(e)).powf(n);
        // not a repair: the clamp keeps a rounding past one from becoming NaN, an arithmetic guard
        // not a file value.
        let chi = (1.0 - 2.0 / (w + 1.0)).clamp(-1.0, 1.0).asin();
        // Λ − ΛO, since the section's Λ is n(λ − ΛO) + ΛO.
        let lambda = n * delta;
        let b = 1.0 + chi.sin() * chi_0.sin() + chi.cos() * chi_0.cos() * lambda.cos();
        if b <= f64::EPSILON {
            return Err(self.outside());
        }
        let scale = 2.0 * r * k0 / b;
        Ok((
            scale * chi.cos() * lambda.sin(),
            hemisphere * scale * (chi.sin() * chi_0.cos() - chi.cos() * chi_0.sin() * lambda.cos()),
        ))
    }

    /// Guidance Note 7-2 section 3.6.1.1's reverse formulas: through the conformal sphere to the
    /// isometric latitude, then the section's iteration back to the ellipsoid; a southern centre
    /// through its northern mirror, as in the forward.
    fn oblique_stereographic(&self, x: f64, y: f64) -> Result<LatLon, Refusal> {
        let hemisphere = self.stereographic_hemisphere();
        let y = hemisphere * y;
        let e = self.ellipsoid.eccentricity();
        let e2 = self.ellipsoid.eccentricity_squared();
        let k0 = Self::get(self.parameters.scale);
        let big_lambda_0 = Self::get(self.parameters.origin_longitude);
        let ConformalSphere { r, n, c, chi_0 } = self.conformal_sphere();

        let g = 2.0 * r * k0 * (FRAC_PI_4 - chi_0 / 2.0).tan();
        let h = 4.0 * r * k0 * chi_0.tan() + g;
        let i = x.atan2(h + y);
        let j = x.atan2(g - y) - i;
        let chi = chi_0 + 2.0 * ((y - x * (j / 2.0).tan()) / (2.0 * r * k0)).atan();
        let big_lambda = j + 2.0 * i + big_lambda_0;
        let longitude = (big_lambda - big_lambda_0) / n + big_lambda_0;
        let sin_chi = chi.sin();
        let psi = 0.5 * ((1.0 + sin_chi) / (c * (1.0 - sin_chi))).ln() / n;

        let mut latitude = 2.0 * psi.exp().atan() - FRAC_PI_2;
        for _ in 0..MAX_ITERATIONS {
            let s = latitude.sin();
            let psi_i = ((latitude / 2.0 + FRAC_PI_4).tan()
                * ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0))
            .ln();
            let next = latitude - (psi_i - psi) * latitude.cos() * (1.0 - e2 * s * s) / (1.0 - e2);
            let done = (next - latitude).abs() < CONVERGED;
            latitude = next;
            if done {
                return Ok(LatLon {
                    latitude: hemisphere * latitude,
                    longitude,
                });
            }
        }
        Err(Refusal::NoConvergence {
            method: self.method.name(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Degrees, minutes and seconds to radians, signed by the hemisphere.
    fn dms(degrees: f64, minutes: f64, seconds: f64) -> f64 {
        let sign = if degrees < 0.0 { -1.0 } else { 1.0 };
        sign * (degrees.abs() + minutes / 60.0 + seconds / 3600.0).to_radians()
    }

    /// ADR 1587's budget, applied to an example that prints seconds to `places` decimals: the
    /// answer is within half the last printed digit.
    fn assert_within(answer: f64, expected: f64, places: i32) {
        let half_digit = (0.5 * 10f64.powi(places).recip() / 3600.0).to_radians();
        assert!(
            (answer - expected).abs() <= half_digit,
            "{answer} against {expected}: off by {}\"",
            (answer - expected).abs().to_degrees() * 3600.0
        );
    }

    /// ADR 1672's budget for the forward direction: within 1.5 cm on the ground of the grid point
    /// an example prints, in `unit` metres — ADR 1587's half a thousandth of a second, as a
    /// distance, so that the two directions are held to one budget.
    fn assert_grid_within(answer: GridPoint, [easting, northing]: [f64; 2], unit: f64) {
        for (got, expected) in [(answer.easting, easting), (answer.northing, northing)] {
            let off = (got - expected * unit).abs();
            assert!(
                off <= GROUND_BUDGET,
                "{got} m against {expected}: off by {off} m"
            );
        }
    }

    /// ADR 1587's budget on the ground: 0.0005″ of latitude is 1.5 cm.
    const GROUND_BUDGET: f64 = 0.015;

    /// A projection whose parameters are all stated.
    #[expect(
        clippy::large_types_passed_by_value,
        reason = "each test's literal parameters move into the projection once"
    )]
    fn projection(method: Method, ellipsoid: Ellipsoid, parameters: Parameters) -> Projection {
        Projection::new(method, ellipsoid, parameters).expect("every parameter stated")
    }

    /// The US survey foot, by its definition of 1200/3937 m, which is how `system` converts a
    /// file's feet.
    const FOOT: f64 = 1200.0 / 3937.0;

    /// Guidance Note 7-2 section 3.5.3.1's example, OSGB 1936 / British National Grid.
    fn british_national_grid() -> Projection {
        projection(
            Method::TransverseMercator,
            Ellipsoid::new(6_377_563.396, 299.324_96).expect("Airy 1830"),
            Parameters {
                origin_latitude: Some(dms(49.0, 0.0, 0.0)),
                origin_longitude: Some(-dms(2.0, 0.0, 0.0)),
                scale: Some(0.999_601_271_7),
                false_easting: Some(400_000.0),
                false_northing: Some(-100_000.0),
                ..Parameters::default()
            },
        )
    }

    /// Guidance Note 7-2 section 3.4.1.1's example, NAD27 / Texas South Central, whose grid is
    /// in US survey feet.
    fn texas_south_central() -> Projection {
        projection(
            Method::LambertConicConformal2Sp,
            Ellipsoid::new(6_378_206.400, 294.978_70).expect("Clarke 1866"),
            Parameters {
                origin_latitude: Some(dms(27.0, 50.0, 0.0)),
                origin_longitude: Some(-dms(99.0, 0.0, 0.0)),
                parallel_1: Some(dms(28.0, 23.0, 0.0)),
                parallel_2: Some(dms(30.0, 17.0, 0.0)),
                false_easting: Some(2_000_000.0 * FOOT),
                false_northing: Some(0.0),
                ..Parameters::default()
            },
        )
    }

    /// Guidance Note 7-2 section 3.4.1.2's example, JAD69 / Jamaica National Grid.
    fn jamaica_national_grid() -> Projection {
        projection(
            Method::LambertConicConformal1Sp,
            Ellipsoid::new(6_378_206.400, 294.978_70).expect("Clarke 1866"),
            Parameters {
                origin_latitude: Some(dms(18.0, 0.0, 0.0)),
                origin_longitude: Some(-dms(77.0, 0.0, 0.0)),
                scale: Some(1.0),
                false_easting: Some(250_000.0),
                false_northing: Some(150_000.0),
                ..Parameters::default()
            },
        )
    }

    /// Guidance Note 7-2 section 3.5.1's first example, Makassar / NEIEZ.
    fn makassar() -> Projection {
        projection(
            Method::MercatorVariantA,
            Ellipsoid::new(6_377_397.155, 299.152_81).expect("Bessel 1841"),
            Parameters {
                origin_longitude: Some(dms(110.0, 0.0, 0.0)),
                scale: Some(0.997),
                false_easting: Some(3_900_000.0),
                false_northing: Some(900_000.0),
                ..Parameters::default()
            },
        )
    }

    /// Guidance Note 7-2 section 3.5.1's second example, Pulkovo 1942 / Caspian Sea Mercator.
    fn caspian_sea() -> Projection {
        projection(
            Method::MercatorVariantB,
            Ellipsoid::new(6_378_245.0, 298.3).expect("Krassowsky 1940"),
            Parameters {
                origin_longitude: Some(dms(51.0, 0.0, 0.0)),
                parallel_1: Some(dms(42.0, 0.0, 0.0)),
                false_easting: Some(0.0),
                false_northing: Some(0.0),
                ..Parameters::default()
            },
        )
    }

    /// Guidance Note 7-2 section 3.5.1.2's example, WGS 84 / Pseudo-Mercator.
    fn web_mercator() -> Projection {
        projection(
            Method::PseudoMercator,
            Ellipsoid::new(6_378_137.0, 298.257_223_6).expect("WGS 84"),
            Parameters {
                origin_longitude: Some(0.0),
                ..Parameters::default()
            },
        )
    }

    /// Guidance Note 7-2 section 3.6.1.1's example, Amersfoort / RD New.
    fn rd_new() -> Projection {
        projection(
            Method::ObliqueStereographic,
            Ellipsoid::new(6_377_397.155, 299.152_81).expect("Bessel 1841"),
            Parameters {
                origin_latitude: Some(dms(52.0, 9.0, 22.178)),
                origin_longitude: Some(dms(5.0, 23.0, 15.500)),
                scale: Some(0.999_907_9),
                false_easting: Some(155_000.0),
                false_northing: Some(463_000.0),
                ..Parameters::default()
            },
        )
    }

    /// ISO 32000-2 §12.10.4's EXAMPLE 2: Albers on GRS 1980, standard parallels 20°N and 60°N,
    /// origin 40°N 96°W — the one Albers system this tree holds a text for, since section 3.4.3
    /// prints no example of its own.
    fn north_america_albers() -> Projection {
        projection(
            Method::AlbersEqualArea,
            Ellipsoid::new(6_378_137.0, 298.257_222_101).expect("GRS 1980"),
            Parameters {
                origin_latitude: Some(40f64.to_radians()),
                origin_longitude: Some((-96f64).to_radians()),
                parallel_1: Some(20f64.to_radians()),
                parallel_2: Some(60f64.to_radians()),
                false_easting: Some(0.0),
                false_northing: Some(0.0),
                ..Parameters::default()
            },
        )
    }

    /// A Lambert cone with both parallels south of the equator: the sign `lambert_2sp` applies.
    fn southern_cone() -> Projection {
        projection(
            Method::LambertConicConformal2Sp,
            Ellipsoid::new(6_378_137.0, 298.257_222_101).expect("GRS 1980"),
            Parameters {
                origin_latitude: Some((-32f64).to_radians()),
                origin_longitude: Some(135f64.to_radians()),
                parallel_1: Some((-28f64).to_radians()),
                parallel_2: Some((-36f64).to_radians()),
                false_easting: Some(1_000_000.0),
                false_northing: Some(2_000_000.0),
                ..Parameters::default()
            },
        )
    }

    fn at(latitude: f64, longitude: f64) -> LatLon {
        LatLon {
            latitude,
            longitude,
        }
    }

    #[test]
    fn transverse_mercator_reproduces_the_british_national_grid_example() {
        // Section 3.5.3.1's example, JHS formulas: (577274.99 E, 69740.50 N) is
        // 50°30′00.000″N 00°30′00.000″E, in both directions.
        let projection = british_national_grid();
        let answer = projection.inverse(577_274.99, 69_740.50).expect("a point");
        assert_within(answer.latitude, dms(50.0, 30.0, 0.0), 3);
        assert_within(answer.longitude, dms(0.0, 30.0, 0.0), 3);
        let grid = projection
            .forward(at(dms(50.0, 30.0, 0.0), dms(0.0, 30.0, 0.0)))
            .expect("a grid point");
        assert_grid_within(grid, [577_274.99, 69_740.50], 1.0);
        // The example prints its constants and its forward intermediates, and they are the
        // tighter test: each to half its last printed digit. Its printed grid point is not
        // what its own η and ξ give — kO·B·η is 577274.984 m and kO(Bξ − MO) − 100000 is
        // 69740.492 m — so the printed easting and northing are held to the ground budget above
        // and the intermediates to their digits (ADR 1672).
        let Jhs { n, b, h, m0 } = projection.jhs();
        let close = |got: f64, expected: f64, half: f64| {
            assert!((got - expected).abs() <= half, "{got} against {expected}");
        };
        close(n, 0.001_673_22, 5e-9);
        close(b, 6_366_914.609, 5e-4);
        close(h[0], 0.000_834_745_2, 5e-11);
        close(h[1], 0.000_000_755_4, 5e-11);
        close(h[2], 1.184_87e-9, 5e-15);
        close(h[3], 2.408_64e-12, 5e-18);
        close(m0, 5_429_228.602, 5e-4);
        let k0 = 0.999_601_271_7;
        close(
            (grid.easting - 400_000.0) / (k0 * b),
            0.027_854_260_3,
            5e-11,
        );
        close(
            ((grid.northing + 100_000.0) / k0 + m0) / b,
            0.879_395_617_1,
            5e-11,
        );
    }

    #[test]
    fn lambert_2sp_reproduces_the_texas_south_central_example_in_us_survey_feet() {
        // Section 3.4.1.1's example: (2963503.91 ftUS E, 254759.80 ftUS N) is 28°30′00″N
        // 96°00′00″W.
        let projection = texas_south_central();
        let answer = projection
            .inverse(2_963_503.91 * FOOT, 254_759.80 * FOOT)
            .expect("a point");
        assert_within(answer.latitude, dms(28.0, 30.0, 0.0), 3);
        assert_within(answer.longitude, -dms(96.0, 0.0, 0.0), 3);
        let grid = projection
            .forward(at(dms(28.0, 30.0, 0.0), -dms(96.0, 0.0, 0.0)))
            .expect("a grid point");
        assert_grid_within(grid, [2_963_503.91, 254_759.80], FOOT);
    }

    #[test]
    fn lambert_1sp_reproduces_the_jamaica_national_grid_example() {
        // Section 3.4.1.2's example: (255966.58 E, 142493.51 N) is 17°55′55.80″N 76°56′37.26″W.
        let projection = jamaica_national_grid();
        let answer = projection.inverse(255_966.58, 142_493.51).expect("a point");
        assert_within(answer.latitude, dms(17.0, 55.0, 55.80), 2);
        assert_within(answer.longitude, -dms(76.0, 56.0, 37.26), 2);
        let grid = projection
            .forward(at(dms(17.0, 55.0, 55.80), -dms(76.0, 56.0, 37.26)))
            .expect("a grid point");
        assert_grid_within(grid, [255_966.58, 142_493.51], 1.0);
    }

    #[test]
    fn mercator_variant_a_reproduces_the_makassar_example() {
        // Section 3.5.1's first example: (5009726.58 E, 569150.82 N) is 3°00′00.000″S
        // 120°00′00.000″E.
        let projection = makassar();
        let answer = projection
            .inverse(5_009_726.58, 569_150.82)
            .expect("a point");
        assert_within(answer.latitude, -dms(3.0, 0.0, 0.0), 3);
        assert_within(answer.longitude, dms(120.0, 0.0, 0.0), 3);
        let grid = projection
            .forward(at(-dms(3.0, 0.0, 0.0), dms(120.0, 0.0, 0.0)))
            .expect("a grid point");
        assert_grid_within(grid, [5_009_726.58, 569_150.82], 1.0);
    }

    #[test]
    fn mercator_variant_b_reproduces_the_caspian_sea_example() {
        // Section 3.5.1's second example: (165704.29 E, 5171848.07 N) is 53°00′00.000″N
        // 53°00′00.000″E.
        let projection = caspian_sea();
        let answer = projection
            .inverse(165_704.29, 5_171_848.07)
            .expect("a point");
        assert_within(answer.latitude, dms(53.0, 0.0, 0.0), 3);
        assert_within(answer.longitude, dms(53.0, 0.0, 0.0), 3);
        let grid = projection
            .forward(at(dms(53.0, 0.0, 0.0), dms(53.0, 0.0, 0.0)))
            .expect("a grid point");
        assert_grid_within(grid, [165_704.29, 5_171_848.07], 1.0);
    }

    #[test]
    fn pseudo_mercator_reproduces_the_web_mercator_example() {
        // Section 3.5.1.2's example. Its forward point is printed in radians to nine places,
        // 0.425542460 rad N and −1.751147016 rad E, and is (–11169055.58 E, 2800000.00 N); its
        // reverse point is a point ten kilometres north on the grid, (–11169055.58 E,
        // 2810000.00 N), which is 24°27′48.889″N 100°20′00.000″W.
        let projection = web_mercator();
        let answer = projection
            .inverse(-11_169_055.58, 2_810_000.00)
            .expect("a point");
        assert_within(answer.latitude, dms(24.0, 27.0, 48.889), 3);
        assert_within(answer.longitude, -dms(100.0, 20.0, 0.0), 3);
        let grid = projection
            .forward(at(0.425_542_460, -1.751_147_016))
            .expect("a grid point");
        assert_grid_within(grid, [-11_169_055.58, 2_800_000.00], 1.0);
    }

    #[test]
    fn oblique_stereographic_reproduces_the_rd_new_example() {
        // Section 3.6.1.1's example: 53°N 6°E is (196105.283 E, 557057.739 N), and the reverse
        // calculation of the same easting and northing is 53°00′00.000″N 6°00′00.000″E.
        let projection = rd_new();
        let answer = projection
            .inverse(196_105.283, 557_057.739)
            .expect("a point");
        assert_within(answer.latitude, dms(53.0, 0.0, 0.0), 3);
        assert_within(answer.longitude, dms(6.0, 0.0, 0.0), 3);
        let grid = projection
            .forward(at(dms(53.0, 0.0, 0.0), dms(6.0, 0.0, 0.0)))
            .expect("a grid point");
        assert_grid_within(grid, [196_105.283, 557_057.739], 1.0);
    }

    #[test]
    fn every_method_returns_from_its_own_forward_within_the_budget() {
        // ADR 1672: the round trip closes within ADR 1587's half a thousandth of a second at each
        // example's point and at points around it — one degree either way, and for the
        // Transverse Mercator four degrees off the central meridian, the edge of the band within
        // which section 3.5.3.1 says its two formulas agree.
        let cases: [(Projection, f64, f64); 9] = [
            (british_national_grid(), 50.5, 0.5),
            (texas_south_central(), 28.5, -96.0),
            (
                jamaica_national_grid(),
                dms(17.0, 55.0, 55.80).to_degrees(),
                -76.94,
            ),
            (makassar(), -3.0, 120.0),
            (caspian_sea(), 53.0, 53.0),
            (web_mercator(), 24.38, -100.33),
            (rd_new(), 53.0, 6.0),
            (north_america_albers(), 35.0, -75.0),
            (southern_cone(), -30.0, 140.0),
        ];
        for (projection, latitude, longitude) in cases {
            for (d_latitude, d_longitude) in [(0.0, 0.0), (1.0, 1.0), (-1.0, -1.0), (0.5, -4.0)] {
                let point = at(
                    (latitude + d_latitude).to_radians(),
                    (longitude + d_longitude).to_radians(),
                );
                let grid = projection.forward(point).expect("a grid point");
                let back = projection
                    .inverse(grid.easting, grid.northing)
                    .expect("a point");
                assert_within(back.latitude, point.latitude, 3);
                assert_within(back.longitude, point.longitude, 3);
            }
        }
    }

    #[test]
    fn every_method_puts_its_origin_at_its_false_coordinates() {
        // Each section's forward formulas make the origin's own grid position the false easting
        // and northing: θ = 0 and r = rF on a cone, η = 0 and Bξ = MO on the Transverse Mercator,
        // Λ = ΛO and χ = χO on the conformal sphere, and the equator on a Mercator.
        for projection in [
            british_national_grid(),
            texas_south_central(),
            jamaica_national_grid(),
            makassar(),
            caspian_sea(),
            web_mercator(),
            rd_new(),
            north_america_albers(),
            southern_cone(),
        ] {
            let p = projection.parameters;
            let grid = projection
                .forward(at(
                    p.origin_latitude.unwrap_or(0.0),
                    p.origin_longitude.expect("every method states one"),
                ))
                .expect("the origin");
            assert!(
                (grid.easting - p.false_easting.unwrap_or(0.0)).abs() < 1e-6
                    && (grid.northing - p.false_northing.unwrap_or(0.0)).abs() < 1e-6,
                "{}: {grid:?}",
                projection.method.name()
            );
        }
    }

    /// The whole earth is a disc of radius `2 Rq` on the Lambert Azimuthal Equal Area and lies
    /// within half a turn of the central meridian on Equal Earth. A grid point past either edge is
    /// no point of the earth, and is refused; the edge itself is answered.
    #[test]
    fn a_grid_point_off_an_equal_area_map_is_refused() {
        let wgs84 = Ellipsoid::new(6_378_137.0, 298.257_223_563).expect("WGS 84's");
        let from = |latitude: f64| Parameters {
            origin_latitude: Some(latitude.to_radians()),
            origin_longitude: Some(0.0),
            false_easting: Some(0.0),
            false_northing: Some(0.0),
            ..Parameters::default()
        };
        for (method, latitude) in [
            (Method::LambertAzimuthalEqualArea, 90.0),
            (Method::LambertAzimuthalEqualArea, 45.0),
            (Method::LambertAzimuthalEqualAreaSpherical, 45.0),
        ] {
            let map = projection(method, wgs84, from(latitude));
            assert_eq!(
                map.inverse(0.0, 2.0e7),
                Err(Refusal::OutsideDomain {
                    method: method.name()
                }),
                "{} from {latitude}",
                method.name()
            );
            assert!(map.inverse(0.0, 1.2e7).is_ok(), "{}", method.name());
        }
        let equal_earth = projection(Method::EqualEarth, wgs84, from(0.0));
        assert_eq!(
            equal_earth.inverse(1.5e7, 7.5e6),
            Err(Refusal::OutsideDomain {
                method: Method::EqualEarth.name()
            })
        );
        let edge = equal_earth
            .forward(at(67f64.to_radians(), std::f64::consts::PI))
            .expect("the map's edge");
        assert!(
            equal_earth
                .inverse(edge.easting, edge.northing)
                .is_ok_and(|answer| (answer.longitude.abs() - std::f64::consts::PI).abs() < 1e-9)
        );
    }

    #[test]
    fn a_point_no_grid_holds_is_refused_rather_than_answered() {
        let outside = |projection: &Projection, latitude: f64, longitude: f64| {
            projection.forward(at(latitude.to_radians(), longitude.to_radians()))
                == Err(Refusal::OutsideDomain {
                    method: projection.method.name(),
                })
        };
        // Mercator's poles, the northern cone's south pole, a Transverse Mercator point past 90°
        // of longitude, the Pseudo-Mercator past 88°, and a latitude past a pole.
        assert!(outside(&makassar(), 90.0, 120.0));
        assert!(outside(&caspian_sea(), -90.0, 51.0));
        assert!(outside(&texas_south_central(), -90.0, -99.0));
        assert!(outside(&southern_cone(), 90.0, 135.0));
        // The stereographic's antipode, on the equatorial sphere where the conformal sphere is
        // the sphere itself and the antipode's `B` is exactly zero.
        let equatorial = projection(
            Method::ObliqueStereographic,
            Ellipsoid::new(6_371_000.0, 0.0).expect("a sphere"),
            Parameters {
                origin_latitude: Some(0.0),
                origin_longitude: Some(0.0),
                scale: Some(1.0),
                ..Parameters::default()
            },
        );
        assert!(outside(&equatorial, 0.0, 180.0));
        assert!(equatorial.forward(at(0.0, 179f64.to_radians())).is_ok());
        assert!(outside(&british_national_grid(), 10.0, 100.0));
        assert!(outside(&web_mercator(), 88.5, 0.0));
        assert!(outside(&jamaica_national_grid(), 91.0, 0.0));
        // The near pole of a cone is its apex, a point at the cone's centre and no refusal.
        assert!(texas_south_central().forward(at(FRAC_PI_2, 0.0)).is_ok());
        // The inverse keeps the Pseudo-Mercator's limit too.
        let far_north = web_mercator()
            .forward(at(87.9f64.to_radians(), 0.0))
            .expect("inside the limit");
        assert!(
            web_mercator()
                .inverse(0.0, far_north.northing * 1.1)
                .is_err()
        );
    }

    #[test]
    fn a_longitude_across_the_antimeridian_projects_as_one_piece() {
        // Section 1.2: λ − λO is wrapped into −180°..180°, so a point at 179°W on a system whose
        // origin is at 179°E is two degrees east of it, not 358° west.
        let projection = projection(
            Method::TransverseMercator,
            Ellipsoid::new(6_378_137.0, 298.257_223_563).expect("WGS 84"),
            Parameters {
                origin_latitude: Some(0.0),
                origin_longitude: Some(179f64.to_radians()),
                scale: Some(0.9996),
                false_easting: Some(500_000.0),
                false_northing: Some(0.0),
                ..Parameters::default()
            },
        );
        let east = projection
            .forward(at(10f64.to_radians(), (-179f64).to_radians()))
            .expect("a grid point");
        let west = projection
            .forward(at(10f64.to_radians(), 177f64.to_radians()))
            .expect("a grid point");
        assert!((east.easting - 500_000.0 - (500_000.0 - west.easting)).abs() < 1e-6);
        assert!(east.easting > 500_000.0);
    }

    #[test]
    fn a_method_without_its_parameters_is_refused_by_name() {
        let refused = Projection::new(
            Method::TransverseMercator,
            Ellipsoid::new(6_378_137.0, 298.257_223_563).expect("WGS 84"),
            Parameters {
                origin_longitude: Some(0.0),
                scale: Some(0.9996),
                ..Parameters::default()
            },
        );
        assert_eq!(
            refused,
            Err(Refusal::MissingParameter {
                method: "Transverse Mercator",
                parameter: "latitude of natural origin"
            })
        );
    }

    #[test]
    fn a_longitude_wraps_into_the_guidance_notes_range() {
        assert!((wrap(3.5) - (3.5 - std::f64::consts::TAU)).abs() < 1e-15);
        assert!((wrap(-3.5) - (std::f64::consts::TAU - 3.5)).abs() < 1e-15);
        assert!((wrap(std::f64::consts::PI) - std::f64::consts::PI).abs() < 1e-15);
        assert!((wrap(0.25) - 0.25).abs() < 1e-15);
    }

    /// Guidance Note 7-2 section 3.5.4.1's example as variant A: the section states the same
    /// projection with a false easting and northing of zero at the natural origin, u = 901334.257
    /// and every other value as for variant B — so the easting and northing are variant B's
    /// (679245.73, 596562.78) m. No system of the carried table
    /// states these parameters with variant A, so the projection is built from the example.
    #[test]
    fn hotine_a_reproduces_the_borneo_example_stated_at_the_natural_origin() {
        let borneo = projection(
            Method::HotineObliqueMercatorA,
            Ellipsoid::new(6_377_298.556, 300.8017).expect("Everest 1830 (1967 Definition)"),
            Parameters {
                origin_latitude: Some(dms(4.0, 0.0, 0.0)),
                origin_longitude: Some(dms(115.0, 0.0, 0.0)),
                azimuth: Some(dms(53.0, 18.0, 56.9537)),
                rectified_grid_angle: Some(dms(53.0, 7.0, 48.3685)),
                scale: Some(0.99984),
                false_easting: Some(0.0),
                false_northing: Some(0.0),
                ..Parameters::default()
            },
        );
        let point = LatLon {
            latitude: dms(5.0, 23.0, 14.1129),
            longitude: dms(115.0, 48.0, 19.8196),
        };
        let grid = borneo.forward(point).expect("the example projects");
        assert_grid_within(grid, [679_245.73, 596_562.78], 1.0);
        let back = borneo
            .inverse(679_245.73, 596_562.78)
            .expect("the example's grid point");
        // The grid point is printed to the centimetre, about 0.0003″, so the reverse is held to
        // the forward's point rather than to the reverse's printed rounding of it.
        assert_within(back.latitude, point.latitude, 3);
        assert_within(back.longitude, point.longitude, 3);
    }
}
