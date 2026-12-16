//! The direct and inverse geodesic problems on an ellipsoid of revolution, by Karney's algorithms
//! ("Algorithms for geodesics", Journal of Geodesy 87(1), 2013, pp. 43–55; arXiv:1109.4448).
//!
//! Guidance Note 7-2 section 3.6.3.3's Azimuthal Equidistant (EPSG method 1125) states its
//! projection through the two problems — the distance `s12` and azimuth `α12` from the origin to a
//! point "computed using Karney's formula for the inverse geodetic problem", and the point back
//! from them "using Karney's formula for the direct geodetic problem" — and names the paper, so the
//! paper's equations are the definition here and every step below cites its equation number.
//!
//! Both problems are solved on the auxiliary sphere (the paper's section 2): a geodesic of the
//! ellipsoid is a great circle there, latitude becomes the reduced latitude β, azimuths are
//! preserved, and the distance and the longitude are the integrals `I1` and `I3` of equations (7)
//! and (8), expanded as the Fourier series (15) and (23) whose coefficients the paper prints to
//! sixth order in ε, equations (17), (18), (21), (24) and (25). The inverse problem is a root
//! search on the first azimuth (section 4), by Newton's method with equation (46)'s derivative,
//! started from the sphere's answer (equations 48 to 51) or, for nearly antipodal points, from the
//! astroid's (equations 53 to 57).
//!
//! Angles are radians and lengths metres. `cos β` is held at no less than [`TINY`] so that a pole
//! is the limit of a point approaching it along its own meridian, the reading the azimuth of a
//! line from a pole needs to mean anything (ADR 3922).

#![expect(
    clippy::float_cmp,
    reason = "the paper's special cases are exact: an equatorial point, a meridian, the two \
              latitudes equal in magnitude, each tested as the numbers stand"
)]

use std::f64::consts::PI;

use super::super::ellipsoid::Ellipsoid;

/// The smallest `cos β` a latitude is given, so that a pole has an azimuth: the square root of the
/// smallest normal `f64`, small enough that no latitude short of a pole is moved by it.
const TINY: f64 = 1.491_668_146_240_041_3e-154;

/// The Newton steps taken before the search falls back to bisection of its bracket.
const NEWTON_STEPS: usize = 20;

/// The steps of the whole search, Newton's and bisection's together: bisection halves the bracket
/// each step, and 64 more than Newton's are past `f64`'s resolution of an azimuth.
const SEARCH_STEPS: usize = NEWTON_STEPS + 64 + 10;

/// The order of the series: equations (17), (18), (21), (24) and (25) to ε⁶.
const ORDER: usize = 6;

/// An ellipsoid's constants for the two problems: equations (1) to (4).
#[derive(Debug, Clone, Copy)]
pub(in crate::geospatial) struct Geodesic {
    /// The semi-major axis `a`.
    a: f64,
    /// The flattening `f`.
    f: f64,
    /// `1 − f`.
    f1: f64,
    /// The semi-minor axis `b = (1 − f) a`, equation (1).
    b: f64,
    /// The third flattening `n = f / (2 − f)`, equation (2).
    n: f64,
    /// The first eccentricity squared `e² = f(2 − f)`, equation (3).
    e2: f64,
    /// The second eccentricity squared `e′² = e² / (1 − e²)`, equation (4).
    ep2: f64,
}

/// The answer of the inverse problem: the distance and the azimuths at both ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::geospatial) struct Inverse {
    /// The length `s12` of the shortest geodesic, in metres.
    pub(in crate::geospatial) distance: f64,
    /// Its azimuth `α1` at the first point, clockwise from north.
    pub(in crate::geospatial) azimuth_1: f64,
    /// Its forward azimuth `α2` at the second point.
    pub(in crate::geospatial) azimuth_2: f64,
}

/// The answer of the direct problem: where the geodesic ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::geospatial) struct Direct {
    /// The latitude `φ2`.
    pub(in crate::geospatial) latitude: f64,
    /// The longitude difference `λ12 = λ2 − λ1`, in −π..π.
    pub(in crate::geospatial) longitude_difference: f64,
    /// The forward azimuth `α2` at the end.
    pub(in crate::geospatial) azimuth_2: f64,
    /// The arc `σ12` on the auxiliary sphere, which is π where the geodesic first reaches the
    /// circle of opposite latitude and stops being the shortest (the paper's section 5).
    pub(in crate::geospatial) arc: f64,
}

/// A sine and a cosine scaled to a unit vector.
fn normalised(sin: f64, cos: f64) -> (f64, f64) {
    let r = sin.hypot(cos);
    (sin / r, cos / r)
}

/// `Σ c[l] sin 2lσ` for `l` from 1 — the Fourier sums of equations (15), (20), (23) and (41).
fn sine_series(coefficients: &[f64; ORDER], sigma: f64) -> f64 {
    coefficients
        .iter()
        .zip(1..=ORDER)
        .map(|(c, l)| {
            // `l` is at most six, which `f64` holds exactly.
            #[expect(clippy::cast_precision_loss, reason = "l ≤ 6")]
            let multiple = 2.0 * l as f64;
            c * (multiple * sigma).sin()
        })
        .sum()
}

/// Equation (17): `A1 − 1`, from `A1 = (1 − ε)⁻¹ (1 + ε²/4 + ε⁴/64 + ε⁶/256)`.
fn a1_minus_1(eps: f64) -> f64 {
    let t = eps * eps;
    (t * (t * (t + 4.0) + 64.0) / 256.0 + eps) / (1.0 - eps)
}

/// Equation (18): the coefficients `C1l` of the distance's series (15).
fn c1(eps: f64) -> [f64; ORDER] {
    let e2 = eps * eps;
    let (e3, e4, e5, e6) = (e2 * eps, e2 * e2, e2 * e2 * eps, e2 * e2 * e2);
    [
        -eps / 2.0 + 3.0 * e3 / 16.0 - e5 / 32.0,
        -e2 / 16.0 + e4 / 32.0 - 9.0 * e6 / 2048.0,
        -e3 / 48.0 + 3.0 * e5 / 256.0,
        -5.0 * e4 / 512.0 + 3.0 * e6 / 512.0,
        -7.0 * e5 / 1280.0,
        -7.0 * e6 / 2048.0,
    ]
}

/// Equation (21): the coefficients `C1′l` of the reversion (20), σ from τ.
fn c1_reverted(eps: f64) -> [f64; ORDER] {
    let e2 = eps * eps;
    let (e3, e4, e5, e6) = (e2 * eps, e2 * e2, e2 * e2 * eps, e2 * e2 * e2);
    [
        eps / 2.0 - 9.0 * e3 / 32.0 + 205.0 * e5 / 1536.0,
        5.0 * e2 / 16.0 - 37.0 * e4 / 96.0 + 1335.0 * e6 / 4096.0,
        29.0 * e3 / 96.0 - 75.0 * e5 / 128.0,
        539.0 * e4 / 1536.0 - 2391.0 * e6 / 2560.0,
        3467.0 * e5 / 7680.0,
        38081.0 * e6 / 61440.0,
    ]
}

/// Equation (42): `A2 − 1`, from `A2 = (1 − ε)(1 + ε²/4 + 9ε⁴/64 + 25ε⁶/256)`.
fn a2_minus_1(eps: f64) -> f64 {
    let t = eps * eps;
    let series = t * (t * (25.0 * t + 36.0) + 64.0) / 256.0;
    series * (1.0 - eps) - eps
}

/// Equation (43): the coefficients `C2l` of `I2`'s series (41).
fn c2(eps: f64) -> [f64; ORDER] {
    let e2 = eps * eps;
    let (e3, e4, e5, e6) = (e2 * eps, e2 * e2, e2 * e2 * eps, e2 * e2 * e2);
    [
        eps / 2.0 + e3 / 16.0 + e5 / 32.0,
        3.0 * e2 / 16.0 + e4 / 32.0 + 35.0 * e6 / 2048.0,
        5.0 * e3 / 48.0 + 5.0 * e5 / 256.0,
        35.0 * e4 / 512.0 + 7.0 * e6 / 512.0,
        63.0 * e5 / 1280.0,
        77.0 * e6 / 2048.0,
    ]
}

impl Geodesic {
    /// The constants of an ellipsoid.
    pub(in crate::geospatial) fn new(ellipsoid: Ellipsoid) -> Self {
        let a = ellipsoid.semi_major_axis;
        let f = ellipsoid.flattening();
        let e2 = f * (2.0 - f);
        Self {
            a,
            f,
            f1: 1.0 - f,
            b: a * (1.0 - f),
            n: f / (2.0 - f),
            e2,
            ep2: e2 / (1.0 - e2),
        }
    }

    /// Equation (24): `A3`, jointly in `n` and ε.
    fn a3(&self, eps: f64) -> f64 {
        let n = self.n;
        1.0 - (0.5 - n / 2.0) * eps
            - (0.25 + n / 8.0 - 3.0 * n * n / 8.0) * eps.powi(2)
            - (1.0 / 16.0 + 3.0 * n / 16.0 + n * n / 16.0) * eps.powi(3)
            - (3.0 / 64.0 + n / 32.0) * eps.powi(4)
            - 3.0 / 128.0 * eps.powi(5)
    }

    /// Equation (25): the coefficients `C3l` of the longitude's series (23); its sixth is zero at
    /// the paper's order.
    fn c3(&self, eps: f64) -> [f64; ORDER] {
        let n = self.n;
        let n2 = n * n;
        let (e2, e3, e4, e5) = (eps.powi(2), eps.powi(3), eps.powi(4), eps.powi(5));
        [
            (0.25 - n / 4.0) * eps
                + (0.125 - n2 / 8.0) * e2
                + (3.0 / 64.0 + 3.0 * n / 64.0 - n2 / 64.0) * e3
                + (5.0 / 128.0 + n / 64.0) * e4
                + 3.0 / 128.0 * e5,
            (1.0 / 16.0 - 3.0 * n / 32.0 + n2 / 32.0) * e2
                + (3.0 / 64.0 - n / 32.0 - 3.0 * n2 / 64.0) * e3
                + (3.0 / 128.0 + n / 128.0) * e4
                + 5.0 / 256.0 * e5,
            (5.0 / 192.0 - 3.0 * n / 64.0 + 5.0 * n2 / 192.0) * e3
                + (3.0 / 128.0 - 5.0 * n / 192.0) * e4
                + 7.0 / 512.0 * e5,
            (7.0 / 512.0 - 7.0 * n / 256.0) * e4 + 7.0 / 512.0 * e5,
            21.0 / 2560.0 * e5,
            0.0,
        ]
    }

    /// Equations (9) and (16): ε from `cos α0`, by way of `k² = e′² cos² α0`.
    fn epsilon(&self, cos_alpha_0: f64) -> f64 {
        let k2 = self.ep2 * cos_alpha_0 * cos_alpha_0;
        k2 / (2.0 * (1.0 + (1.0 + k2).sqrt()) + k2)
    }

    /// Equation (6): the reduced latitude β as `(sin β, cos β)`, `cos β` held at [`TINY`] or more.
    fn reduced(&self, latitude: f64) -> (f64, f64) {
        let (sin, cos) = latitude.sin_cos();
        let (sin_beta, cos_beta) = normalised(self.f1 * sin, cos);
        (sin_beta, cos_beta.max(TINY))
    }

    /// The direct problem (the paper's section 2): the end of the geodesic of length `distance`
    /// leaving `latitude_1` at azimuth `azimuth_1`.
    pub(in crate::geospatial) fn direct(
        &self,
        latitude_1: f64,
        azimuth_1: f64,
        distance: f64,
    ) -> Direct {
        let (sin_beta_1, cos_beta_1) = self.reduced(latitude_1);
        let (sin_alpha_1, cos_alpha_1) = azimuth_1.sin_cos();
        // Equation (10): α0, as its sine (Clairaut's constant, equation 5) and cosine.
        let sin_alpha_0 = sin_alpha_1 * cos_beta_1;
        let cos_alpha_0 = cos_alpha_1.hypot(sin_alpha_1 * sin_beta_1);
        // Equations (11) and (12): σ1 and ω1. Table 2's note: an equatorial geodesic (β1 = 0,
        // α1 = π/2) leaves (11) indeterminate, and takes σ1 = 0.
        let sigma_1_cos = if sin_beta_1 == 0.0 && cos_alpha_1 == 0.0 {
            1.0
        } else {
            cos_beta_1 * cos_alpha_1
        };
        let sigma_1 = sin_beta_1.atan2(sigma_1_cos);
        let omega_1 = (sin_alpha_0 * sin_beta_1).atan2(sigma_1_cos);

        let eps = self.epsilon(cos_alpha_0);
        let a1 = 1.0 + a1_minus_1(eps);
        let c1 = c1(eps);
        // Equations (15) and (20): τ = s / (b A1) = σ + Σ C1l sin 2lσ, reverted by the C1′l.
        let tau_1 = sigma_1 + sine_series(&c1, sigma_1);
        let tau_2 = tau_1 + distance / (self.b * a1);
        let sigma_2 = tau_2 + sine_series(&c1_reverted(eps), tau_2);
        let (sin_sigma_2, cos_sigma_2) = sigma_2.sin_cos();

        // Equations (14), (13) and (12): α2, β2 and ω2 from the triangle NEB.
        let sin_beta_2 = cos_alpha_0 * sin_sigma_2;
        let cos_beta_2 = sin_alpha_0.hypot(cos_alpha_0 * cos_sigma_2);
        let azimuth_2 = sin_alpha_0.atan2(cos_alpha_0 * cos_sigma_2);
        let omega_2 = (sin_alpha_0 * sin_sigma_2).atan2(cos_sigma_2);

        // Equations (8) and (23): λ = ω − f sin α0 A3 (σ + Σ C3l sin 2lσ).
        let c3 = self.c3(eps);
        let i3 = |sigma: f64| sigma + sine_series(&c3, sigma);
        let lambda_12 =
            (omega_2 - omega_1) - self.f * sin_alpha_0 * self.a3(eps) * (i3(sigma_2) - i3(sigma_1));
        Direct {
            // Equation (6) inverted: tan φ = tan β / (1 − f).
            latitude: sin_beta_2.atan2(self.f1 * cos_beta_2),
            longitude_difference: wrap(lambda_12),
            azimuth_2,
            arc: sigma_2 - sigma_1,
        }
    }

    /// The paper's equations (38) and (40) to (43): the reduced length `m12`, in units of `b`,
    /// between the points at σ1 and σ2 of a geodesic of parameter ε, where `dn` is
    /// `(1 + k² sin² σ)^½` at each.
    fn reduced_length(eps: f64, sigma: [f64; 2], dn: [f64; 2]) -> f64 {
        let [sigma_1, sigma_2] = sigma;
        let a1 = 1.0 + a1_minus_1(eps);
        let a2 = 1.0 + a2_minus_1(eps);
        let (c1, c2) = (c1(eps), c2(eps));
        // Equation (40): J(σ) = I1(σ) − I2(σ), with I1 and I2 their series (15) and (41).
        let j = |sigma: f64| {
            a1 * (sigma + sine_series(&c1, sigma)) - a2 * (sigma + sine_series(&c2, sigma))
        };
        let (sin_1, cos_1) = sigma_1.sin_cos();
        let (sin_2, cos_2) = sigma_2.sin_cos();
        dn[1] * cos_1 * sin_2 - dn[0] * sin_1 * cos_2 - cos_1 * cos_2 * (j(sigma_2) - j(sigma_1))
    }

    /// The hybrid problem of the paper's section 4: given β1, β2 (as `(sin, cos)` pairs, in the
    /// canonical configuration of equation 44) and α1, how far the longitude difference at the
    /// geodesic's first crossing of β2 overshoots the wanted `lambda` (as `(sin, cos)`), its
    /// derivative by α1 (equations 46 and 47), and what the distance needs.
    fn hybrid(&self, beta: [(f64, f64); 2], alpha_1: (f64, f64), lambda: (f64, f64)) -> Hybrid {
        let [(sin_beta_1, cos_beta_1), (sin_beta_2, cos_beta_2)] = beta;
        let (sin_alpha_1, mut cos_alpha_1) = alpha_1;
        if sin_beta_1 == 0.0 && cos_alpha_1 == 0.0 {
            // Equation (11) is indeterminate on the equator at α1 = π/2 (Table 2's note); a
            // geodesic just south of due east is that limit, as the canonical order's α2 ≤ π/2
            // wants.
            cos_alpha_1 = -TINY;
        }
        // Equations (5) and (10).
        let sin_alpha_0 = sin_alpha_1 * cos_beta_1;
        let cos_alpha_0 = cos_alpha_1.hypot(sin_alpha_1 * sin_beta_1);
        // Equation (5) for α2's sine and equation (45) for its cosine, taken non-negative.
        let sin_alpha_2 = if cos_beta_2 == cos_beta_1 {
            sin_alpha_1
        } else {
            sin_alpha_0 / cos_beta_2
        };
        let cos_alpha_2 = if cos_beta_2 != cos_beta_1 || sin_beta_2.abs() != -sin_beta_1 {
            // (45)'s `cos² β2 − cos² β1`, written as a product of a difference and a sum so that
            // it is exact when the two are close; the second form is the same quantity as
            // `sin² β1 − sin² β2`, the better-conditioned one away from the equator.
            let difference = if cos_beta_1 < -sin_beta_1 {
                (cos_beta_2 - cos_beta_1) * (cos_beta_1 + cos_beta_2)
            } else {
                (sin_beta_1 - sin_beta_2) * (sin_beta_1 + sin_beta_2)
            };
            ((cos_alpha_1 * cos_beta_1).powi(2) + difference).sqrt() / cos_beta_2
        } else {
            cos_alpha_1.abs()
        };
        // Equations (11) and (12) at both points, each as a `(sin, cos)` pair; σ12 and ω12 are
        // the differences, in 0..π, the first crossing.
        let sigma = [
            (sin_beta_1, cos_alpha_1 * cos_beta_1),
            (sin_beta_2, cos_alpha_2 * cos_beta_2),
        ];
        let omega = [
            (sin_alpha_0 * sin_beta_1, cos_alpha_1 * cos_beta_1),
            (sin_alpha_0 * sin_beta_2, cos_alpha_2 * cos_beta_2),
        ];
        let sigma_1 = sigma[0].0.atan2(sigma[0].1);
        let arc = first_difference(sigma);
        let (sin_omega_12, cos_omega_12) = difference_sin_cos(omega);
        // ω12 − λ12, as one `atan2` so that it is exact when the two are close.
        let (sin_lambda, cos_lambda) = lambda;
        let eta = (sin_omega_12.max(0.0) * cos_lambda - cos_omega_12 * sin_lambda)
            .atan2(cos_omega_12 * cos_lambda + sin_omega_12.max(0.0) * sin_lambda);

        let eps = self.epsilon(cos_alpha_0);
        let c3 = self.c3(eps);
        let sigma_2 = sigma_1 + arc;
        // Equations (8) and (23): λ12 = ω12 − f sin α0 A3 (σ12 + Σ C3l (sin 2lσ2 − sin 2lσ1)).
        let error = eta
            - self.f
                * sin_alpha_0
                * self.a3(eps)
                * (arc + sine_series(&c3, sigma_2) - sine_series(&c3, sigma_1));
        let dn = [
            (1.0 + self.ep2 * sin_beta_1 * sin_beta_1).sqrt(),
            (1.0 + self.ep2 * sin_beta_2 * sin_beta_2).sqrt(),
        ];
        let derivative = if cos_alpha_2 == 0.0 {
            // Equation (47) at β2 = ±β1, α1 = π/2: `−(1 − e² cos² β1)^½ / sin β1 · 2`, where
            // `(1 − f) dn1` is `(1 − e² cos² β1)^½`.
            -2.0 * self.f1 * dn[0] / sin_beta_1
        } else {
            // Equation (46): `m12 / (a cos α2 cos β2)`, m12 being in units of `b = (1 − f) a`.
            let m12 = Self::reduced_length(eps, [sigma_1, sigma_2], dn);
            m12 * self.f1 / (cos_alpha_2 * cos_beta_2)
        };
        Hybrid {
            error,
            derivative,
            sigma: [sigma_1, sigma_2],
            eps,
            alpha_2: (sin_alpha_2, cos_alpha_2),
        }
    }

    /// The distance `s12 = b (I1(σ2) − I1(σ1))`, equations (7) and (15).
    fn distance(&self, eps: f64, sigma: [f64; 2]) -> f64 {
        let a1 = 1.0 + a1_minus_1(eps);
        let c1 = c1(eps);
        let i1 = |sigma: f64| a1 * (sigma + sine_series(&c1, sigma));
        self.b * (i1(sigma[1]) - i1(sigma[0]))
    }

    /// The inverse problem (the paper's sections 4 and 5): the shortest geodesic from
    /// `latitude_1` to `latitude_2`, `longitude_difference` (λ2 − λ1) apart.
    ///
    /// The points are first put in equation (44)'s canonical configuration — `φ1 ≤ 0`,
    /// `φ1 ≤ φ2 ≤ −φ1`, `0 ≤ λ12 ≤ π` — by swapping them and changing signs, and the answer is
    /// carried back the same way.
    pub(in crate::geospatial) fn inverse(
        &self,
        latitude_1: f64,
        latitude_2: f64,
        longitude_difference: f64,
    ) -> Inverse {
        let lambda = wrap(longitude_difference);
        let longitude_sign = if lambda.is_sign_negative() { -1.0 } else { 1.0 };
        let lambda = lambda.abs();
        // Swap the points where the second is further from the equator.
        let swapped = latitude_1.abs() < latitude_2.abs();
        let (mut phi_1, mut phi_2) = if swapped {
            (latitude_2, latitude_1)
        } else {
            (latitude_1, latitude_2)
        };
        let longitude_sign = if swapped {
            -longitude_sign
        } else {
            longitude_sign
        };
        let latitude_sign = if phi_1 < 0.0 { 1.0 } else { -1.0 };
        phi_1 *= latitude_sign;
        phi_2 *= latitude_sign;

        let (sin_beta_1, cos_beta_1) = self.reduced(phi_1);
        let (mut sin_beta_2, mut cos_beta_2) = self.reduced(phi_2);
        // Where |β2| = |β1|, make the two exactly equal in magnitude, which the hybrid problem's
        // tests of `cos β2 = cos β1` and `|sin β2| = −sin β1` rely on.
        if cos_beta_1 < -sin_beta_1 {
            if cos_beta_2 == cos_beta_1 {
                sin_beta_2 = sin_beta_1.copysign(sin_beta_2);
            }
        } else if sin_beta_2.abs() == -sin_beta_1 {
            cos_beta_2 = cos_beta_1;
        }
        let beta = [(sin_beta_1, cos_beta_1), (sin_beta_2, cos_beta_2)];
        // π is not a double, so its sine is not zero; the meridian through the antipode is named
        // exactly, as the meridional case needs.
        let (sin_lambda, cos_lambda) = if lambda == PI {
            (0.0, -1.0)
        } else {
            lambda.sin_cos()
        };

        // not a repair: section 4's two special cases, then its general case; the search is the
        // paper's method for every pair the special cases do not take, not a default.
        let (distance, alpha_1, alpha_2) = self
            .meridional(beta, (sin_lambda, cos_lambda))
            .or_else(|| self.equatorial(sin_beta_1, lambda))
            .unwrap_or_else(|| self.searched(beta, lambda, (sin_lambda, cos_lambda)));

        // Back from the canonical configuration.
        let mut alpha_1 = (
            alpha_1.0 * longitude_sign * if swapped { -1.0 } else { 1.0 },
            alpha_1.1 * latitude_sign * if swapped { -1.0 } else { 1.0 },
        );
        let mut alpha_2 = (
            alpha_2.0 * longitude_sign * if swapped { -1.0 } else { 1.0 },
            alpha_2.1 * latitude_sign * if swapped { -1.0 } else { 1.0 },
        );
        if swapped {
            std::mem::swap(&mut alpha_1, &mut alpha_2);
        }
        Inverse {
            distance,
            azimuth_1: alpha_1.0.atan2(alpha_1.1),
            azimuth_2: alpha_2.0.atan2(alpha_2.1),
        }
    }

    /// Section 4's first special case, a meridional geodesic (λ12 = 0 or π, or the first point a
    /// pole), whose azimuth is known: `α1 = λ12`. It is the shortest only while σ12 < 1 or its
    /// reduced length is not negative; past that the general search answers.
    fn meridional(&self, beta: [(f64, f64); 2], lambda_sin_cos: (f64, f64)) -> Option<Solution> {
        let [(sin_beta_1, cos_beta_1), (sin_beta_2, cos_beta_2)] = beta;
        let (sin_lambda, cos_lambda) = lambda_sin_cos;
        if !(cos_beta_1 <= TINY || sin_lambda == 0.0) {
            return None;
        }
        let alpha_1 = (sin_lambda, cos_lambda);
        let alpha_2 = (0.0, 1.0);
        // Equation (11) at both ends, the azimuth being the meridian's.
        let sigma_1 = sin_beta_1.atan2(alpha_1.1 * cos_beta_1);
        let sigma_12 = first_difference([
            (sin_beta_1, alpha_1.1 * cos_beta_1),
            (sin_beta_2, alpha_2.1 * cos_beta_2),
        ]);
        // A meridian's ε: α0 = 0 there, so k² = e′².
        let eps = self.epsilon(1.0);
        let dn = [
            (1.0 + self.ep2 * sin_beta_1 * sin_beta_1).sqrt(),
            (1.0 + self.ep2 * sin_beta_2 * sin_beta_2).sqrt(),
        ];
        let m12 = Self::reduced_length(eps, [sigma_1, sigma_1 + sigma_12], dn);
        if sigma_12 < 1.0 || m12 >= 0.0 {
            Some((
                self.distance(eps, [sigma_1, sigma_1 + sigma_12]),
                alpha_1,
                alpha_2,
            ))
        } else {
            None
        }
    }

    /// Section 4's second special case, an equatorial geodesic (φ1 = φ2 = 0 with
    /// λ12 ≤ (1 − f)π), whose azimuth is `α1 = π/2` and whose length is `a λ12`.
    fn equatorial(&self, sin_beta_1: f64, lambda: f64) -> Option<Solution> {
        (sin_beta_1 == 0.0 && (self.f <= 0.0 || lambda <= self.f1 * PI)).then_some((
            self.a * lambda,
            (1.0, 0.0),
            (1.0, 0.0),
        ))
    }

    /// Section 4's general case: Newton's method on α1 with equation (46)'s derivative, from
    /// section 5's starting point, falling back to bisection of the bracket the iterations have
    /// established where a Newton step would leave α1's range or the steps run out.
    fn searched(&self, beta: [(f64, f64); 2], lambda: f64, lambda_sin_cos: (f64, f64)) -> Solution {
        let (mut sin_alpha_1, mut cos_alpha_1) = self.start(beta, lambda, lambda_sin_cos);
        // The bracket: α1 below gives λ12 too small, above too large; initially 0 and π.
        let (mut below, mut above) = ((TINY, 1.0), (TINY, -1.0));
        let tolerance = f64::EPSILON;
        let mut polishing = false;
        let mut hybrid = self.hybrid(beta, (sin_alpha_1, cos_alpha_1), lambda_sin_cos);
        for step in 0..SEARCH_STEPS {
            let error = hybrid.error;
            if error.abs() < if polishing { 8.0 } else { 1.0 } * tolerance {
                break;
            }
            if error > 0.0 && (step > NEWTON_STEPS || cos_alpha_1 / sin_alpha_1 > above.1 / above.0)
            {
                above = (sin_alpha_1, cos_alpha_1);
            } else if error < 0.0
                && (step > NEWTON_STEPS || cos_alpha_1 / sin_alpha_1 < below.1 / below.0)
            {
                below = (sin_alpha_1, cos_alpha_1);
            }
            let mut stepped = false;
            if step < NEWTON_STEPS && hybrid.derivative > 0.0 {
                let delta = -error / hybrid.derivative;
                let (sin_delta, cos_delta) = delta.sin_cos();
                let next_sin = sin_alpha_1 * cos_delta + cos_alpha_1 * sin_delta;
                if next_sin > 0.0 && delta.abs() < PI {
                    let next_cos = cos_alpha_1 * cos_delta - sin_alpha_1 * sin_delta;
                    (sin_alpha_1, cos_alpha_1) = normalised(next_sin, next_cos);
                    polishing = error.abs() <= 16.0 * tolerance;
                    stepped = true;
                }
            }
            if !stepped {
                (sin_alpha_1, cos_alpha_1) = normalised(
                    f64::midpoint(below.0, above.0),
                    f64::midpoint(below.1, above.1),
                );
                polishing = false;
                let narrow = (below.0 - sin_alpha_1).abs() + (below.1 - cos_alpha_1)
                    < tolerance.sqrt() * tolerance
                    || (sin_alpha_1 - above.0).abs() + (cos_alpha_1 - above.1)
                        < tolerance.sqrt() * tolerance;
                hybrid = self.hybrid(beta, (sin_alpha_1, cos_alpha_1), lambda_sin_cos);
                if narrow {
                    break;
                }
                continue;
            }
            hybrid = self.hybrid(beta, (sin_alpha_1, cos_alpha_1), lambda_sin_cos);
        }
        (
            self.distance(hybrid.eps, hybrid.sigma),
            (sin_alpha_1, cos_alpha_1),
            hybrid.alpha_2,
        )
    }

    /// Section 5's starting point for α1: the sphere's answer with `ω12 = λ12 / w̄` (equations 48
    /// to 50), or, for nearly antipodal points, the astroid's (equations 53 to 57).
    fn start(&self, beta: [(f64, f64); 2], lambda: f64, lambda_sin_cos: (f64, f64)) -> (f64, f64) {
        let [(sin_beta_1, cos_beta_1), (sin_beta_2, cos_beta_2)] = beta;
        // Equation (48): w̄ = (1 − e² ((cos β1 + cos β2)/2)²)^½, and ω12 = λ12 / w̄.
        let mean = f64::midpoint(cos_beta_1, cos_beta_2);
        let w_bar = (1.0 - self.e2 * mean * mean).sqrt();
        let (sin_omega, cos_omega) = (lambda / w_bar).sin_cos();
        // Equation (49): α1 = ph z1, z1 = cos β1 sin β2 − sin β1 cos β2 cos ω12 + i cos β2 sin ω12.
        let mut start = (
            cos_beta_2 * sin_omega,
            cos_beta_1 * sin_beta_2 - sin_beta_1 * cos_beta_2 * cos_omega,
        );
        // Equation (51)'s real part, cos σ12: negative past a quarter of the sphere.
        let cos_sigma_12 = sin_beta_1 * sin_beta_2 + cos_beta_1 * cos_beta_2 * cos_omega;
        let sin_sigma_12 = start.0.hypot(start.1);
        // "This procedure is inadequate for nearly antipodal points": where the second point lies
        // within a few times the astroid's extent `f π cos² β1` of the first's antipode, the
        // astroid answers instead. The paper states no number for "nearly"; six times the
        // extent, and only past a quarter of the sphere, is this program's choice (ADR 3922).
        let antipodal = self.n.abs() <= 0.1
            && cos_sigma_12 < 0.0
            && sin_sigma_12 < 6.0 * self.n.abs() * PI * cos_beta_1 * cos_beta_1;
        if antipodal {
            start = self.astroid_start(beta, lambda_sin_cos);
        }
        if start.0 > 0.0 {
            normalised(start.0, start.1)
        } else {
            (1.0, 0.0)
        }
    }

    /// Equations (53) to (57): α1 for a point near the first's antipode, from the astroid.
    fn astroid_start(&self, beta: [(f64, f64); 2], lambda_sin_cos: (f64, f64)) -> (f64, f64) {
        let [(sin_beta_1, cos_beta_1), (sin_beta_2, cos_beta_2)] = beta;
        let (sin_lambda, cos_lambda) = lambda_sin_cos;
        // Equation (53), Δ = f a π cos² β1 being the unit: λ12 = π + Δ x / (a cos β1) and
        // β2 = −β1 + Δ y / a.
        let lambda_past_pi = (-sin_lambda).atan2(-cos_lambda);
        let beta_sum = (sin_beta_2 * cos_beta_1 + cos_beta_2 * sin_beta_1)
            .atan2(cos_beta_2 * cos_beta_1 - sin_beta_2 * sin_beta_1);
        let x = lambda_past_pi / (self.f * PI * cos_beta_1);
        let y = beta_sum / (self.f * PI * cos_beta_1 * cos_beta_1);
        astroid_azimuth(x, y)
    }
}

/// Equations (55) to (57): α1 as `(sin, cos)` from the astroid coordinates `(x, y)` of the second
/// point, `x ≤ 0` and `y ≤ 0`.
pub(super) fn astroid_azimuth(x: f64, y: f64) -> (f64, f64) {
    if y == 0.0 {
        // Equation (57): α1 = ph(±max(0, 1 − x²)^½ − i x), the minus sign for α1 ≥ π/2.
        return (-x, -(1.0 - x * x).max(0.0).sqrt());
    }
    let mu = astroid_root(x, y);
    // Equation (56): α1 = ph(y/µ − i x/(1 + µ)).
    (-x / (1.0 + mu), y / mu)
}

/// The positive root µ of equation (55), `µ⁴ + 2µ³ + (1 − x² − y²)µ² − 2y²µ − y² = 0`, by the
/// closed-form solution of the same quartic in the conversion from geocentric to geodetic
/// coordinates the paper names (Vermeille, "Direct transformation from geocentric coordinates to
/// geodetic coordinates", Journal of Geodesy 76, 2002).
pub(super) fn astroid_root(x: f64, y: f64) -> f64 {
    let p = x * x;
    let q = y * y;
    let r = (p + q - 1.0) / 6.0;
    if q == 0.0 && r <= 0.0 {
        return 0.0;
    }
    let s = p * q / 4.0;
    let r2 = r * r;
    let r3 = r * r2;
    // The discriminant of the resolvent cubic, whose real root `u` the quartic's root is built
    // from.
    let discriminant = s * (s + 2.0 * r3);
    let mut u = r;
    if discriminant >= 0.0 {
        let mut t3 = s + r3;
        // The sign choice keeps the sum away from cancellation.
        t3 += if t3 < 0.0 {
            -discriminant.sqrt()
        } else {
            discriminant.sqrt()
        };
        let t = t3.cbrt();
        u += t + if t == 0.0 { 0.0 } else { r2 / t };
    } else {
        let angle = (-discriminant).sqrt().atan2(-(s + r3));
        u += 2.0 * r * (angle / 3.0).cos();
    }
    let v = (u * u + q).sqrt();
    // `u + v`, written without cancellation where u is negative.
    let uv = if u < 0.0 { q / (v - u) } else { u + v };
    let w = (uv - q) / (2.0 * v);
    uv / ((uv + w * w).sqrt() + w)
}

/// The inverse problem's answer in the canonical configuration: the distance, and α1 and α2 as
/// `(sin, cos)` pairs.
type Solution = (f64, (f64, f64), (f64, f64));

/// What the hybrid problem returns.
#[derive(Debug, Clone, Copy)]
struct Hybrid {
    /// λ12 at the first crossing of β2 less the wanted λ12.
    error: f64,
    /// dλ12/dα1, equation (46) or (47).
    derivative: f64,
    /// σ1 and σ2.
    sigma: [f64; 2],
    /// The geodesic's ε.
    eps: f64,
    /// α2 as `(sin, cos)`.
    alpha_2: (f64, f64),
}

/// An angle wrapped into −π..π.
fn wrap(angle: f64) -> f64 {
    let wrapped = angle.rem_euclid(2.0 * PI);
    if wrapped > PI {
        wrapped - 2.0 * PI
    } else {
        wrapped
    }
}

/// `sin` and `cos` of the difference of two angles given as `(sin, cos)` pairs, scaled alike.
fn difference_sin_cos(angles: [(f64, f64); 2]) -> (f64, f64) {
    let [(sin_1, cos_1), (sin_2, cos_2)] = angles;
    (cos_1 * sin_2 - sin_1 * cos_2, cos_1 * cos_2 + sin_1 * sin_2)
}

/// The difference of two angles given as `(sin, cos)` pairs, in 0..π: the first crossing.
fn first_difference(angles: [(f64, f64); 2]) -> f64 {
    let (sin, cos) = difference_sin_cos(angles);
    sin.max(0.0).atan2(cos)
}

#[cfg(test)]
mod tests {
    //! The paper's own sample calculations, Tables 2 to 6, on its WGS 84 (Table 1).

    use super::*;

    fn wgs84() -> Geodesic {
        Geodesic::new(Ellipsoid::new(6_378_137.0, 298.257_223_563).expect("WGS 84"))
    }

    /// Within half the last printed digit of an angle printed to `places` decimals of a degree.
    fn degrees_within(got: f64, expected: f64, places: i32) {
        let half = 0.5 * 10f64.powi(places).recip();
        assert!(
            (got.to_degrees() - expected).abs() <= half,
            "{} against {expected}",
            got.to_degrees()
        );
    }

    #[test]
    fn the_direct_problem_reproduces_table_2() {
        // φ1 = 40°, α1 = 30°, s12 = 10 000 km: φ2 = 41.793 310 205 06°, λ12 = 137.844 900 043 77°,
        // α2 = 149.090 169 318 07°.
        let end = wgs84().direct(40f64.to_radians(), 30f64.to_radians(), 10_000_000.0);
        degrees_within(end.latitude, 41.793_310_205_06, 11);
        degrees_within(end.longitude_difference, 137.844_900_043_77, 11);
        degrees_within(end.azimuth_2, 149.090_169_318_07, 11);
        // σ12 = σ2 − σ1 = 133.921 640 830 38° − 43.999 153 645 00°.
        degrees_within(end.arc, 133.921_640_830_38 - 43.999_153_645_00, 10);
    }

    #[test]
    fn the_inverse_problem_reproduces_table_3_a_short_line() {
        // φ1 = −30.123 45°, φ2 = −30.123 44°, λ12 = 0.000 05°: α1 = 77.043 533 542 37°,
        // α2 = 77.043 508 449 13°, s12 = 4.944 208 m.
        let line = wgs84().inverse(
            (-30.123_45f64).to_radians(),
            (-30.123_44f64).to_radians(),
            0.000_05f64.to_radians(),
        );
        // The points are 1.7e-7 rad apart, and each latitude in radians carries a rounding of
        // 1.1e-16 rad, so the line's direction is known to about 6e-10 rad from these inputs: the
        // azimuths are held to 1e-7°, the printed eleventh decimal being past what a latitude
        // given in radians determines.
        degrees_within(line.azimuth_1, 77.043_533_542_37, 7);
        degrees_within(line.azimuth_2, 77.043_508_449_13, 7);
        assert!(
            (line.distance - 4.944_208).abs() <= 5e-7,
            "{}",
            line.distance
        );
    }

    #[test]
    fn the_astroid_starts_table_4_where_the_paper_does() {
        // Table 4: x = −0.382 344, y = −0.220 189, µ = 0.231 633, and α1 = 161.914°.
        let mu = astroid_root(-0.382_344, -0.220_189);
        assert!((mu - 0.231_633).abs() <= 5e-6, "{mu}");
        let geodesic = wgs84();
        let beta = [
            geodesic.reduced((-30f64).to_radians()),
            geodesic.reduced(29.9f64.to_radians()),
        ];
        let (sin, cos) = geodesic.astroid_start(beta, 179.8f64.to_radians().sin_cos());
        degrees_within(sin.atan2(cos), 161.914, 3);
    }

    #[test]
    fn the_inverse_problem_reproduces_tables_4_to_6_nearly_antipodal() {
        // φ1 = −30°, φ2 = 29.9°, λ12 = 179.8°: α1 = 161.890 524 736 33°,
        // α2 = 18.090 737 245 74°, s12 = 19 989 832.827 610 m.
        let line = wgs84().inverse(
            (-30f64).to_radians(),
            29.9f64.to_radians(),
            179.8f64.to_radians(),
        );
        degrees_within(line.azimuth_1, 161.890_524_736_33, 9);
        degrees_within(line.azimuth_2, 18.090_737_245_74, 9);
        assert!(
            (line.distance - 19_989_832.827_610).abs() <= 1e-6,
            "{}",
            line.distance
        );
    }

    #[test]
    fn the_inverse_answers_in_every_orientation_and_across_the_special_cases() {
        // Each pair solved in the order given and swapped, and the direct problem from the first
        // point along the answer landing on the second: the canonical configuration of equation
        // (44) is carried back correctly in every quadrant, and the meridional, equatorial and
        // polar cases agree with the general search on both sides of their lines.
        let geodesic = wgs84();
        let cases: [[f64; 3]; 14] = [
            [10.0, 20.0, 30.0],
            [-10.0, 20.0, -30.0],
            [45.0, -45.0, 179.0],
            [0.0, 0.0, 179.0],
            [0.0, 0.0, 179.5],
            [0.0, 0.0, 180.0],
            [30.0, 50.0, 0.0],
            [30.0, 50.0, 1e-9],
            [30.0, -50.0, 180.0],
            [30.0, -50.0, 180.0 - 1e-9],
            [-90.0, 20.0, 75.0],
            [90.0, -20.0, -75.0],
            [-30.0, 29.9, 179.8],
            [0.0, 0.5, 179.7],
        ];
        for [phi_1, phi_2, lambda] in cases {
            let (phi_1, phi_2, lambda) =
                (phi_1.to_radians(), phi_2.to_radians(), lambda.to_radians());
            let line = geodesic.inverse(phi_1, phi_2, lambda);
            let back = geodesic.inverse(phi_2, phi_1, -lambda);
            assert!(
                (line.distance - back.distance).abs() < 1e-6,
                "{line:?} {back:?}"
            );
            let end = geodesic.direct(phi_1, line.azimuth_1, line.distance);
            let east = wrap(end.longitude_difference - lambda);
            let pole = phi_2.abs() > std::f64::consts::FRAC_PI_2 - 1e-4;
            assert!(
                (end.latitude - phi_2).abs() < 1e-12 && (pole || east.abs() < 1e-11),
                "{phi_1} {phi_2} {lambda}: {end:?}"
            );
            assert!(end.arc <= PI + 1e-12, "{end:?}");
        }
    }

    #[test]
    fn a_geodesic_reaches_the_opposite_latitude_at_an_arc_of_pi() {
        // Section 5: a geodesic from β1 first meets β = −β1 at σ12 = π, where it stops being the
        // shortest. The direct problem's arc is the test the projection's reverse applies, on
        // both sides of it.
        let geodesic = wgs84();
        let phi = (-30f64).to_radians();
        let half = geodesic.inverse(phi, -phi, PI).distance;
        let short = geodesic.direct(phi, 2.0, half * 0.99);
        let long = geodesic.direct(phi, 2.0, half * 1.01);
        assert!(short.arc < PI && long.arc > PI, "{short:?} {long:?}");
    }
}
