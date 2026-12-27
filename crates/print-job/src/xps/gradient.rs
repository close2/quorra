//! §8.7.4.5.3's axial and §8.7.4.5.4's radial shadings as ECMA-388's `LinearGradientBrush` and
//! `RadialGradientBrush` (sections 13.5, 13.6, 18.3), under one level of the oracle (ADR 4509).
//!
//! # The bound, and why the stops are re-stopped within a quarter of a level
//!
//! The oracle's ramp is already piecewise linear ([`Ramp`]'s stops, interpolated channel by
//! channel), and section 18.3.2 step 5 interpolates "each color component ... as well as the alpha
//! component" between "the closest enclosing gradient stops" — the same function of the same stops.
//! Two errors separate the read-back's colour from the oracle's before either raster rounds:
//!
//! - section 15.2's eight-bit stop colour, at most half a level at each stop and so, a linear
//!   interpolation being a convex combination, at most half a level anywhere between them;
//! - the re-stopping a ramp needs where it holds more stops than section 18.2's 100, at most
//!   [`STOP_TOLERANCE`] — a quarter of a level — at the oracle's own stops and so, both ramps being
//!   linear between those, everywhere.
//!
//! Their sum is under one level, and two values less than one level apart round to levels at most
//! one apart (were they two apart, one would sit at or above `m + 1.5` and the other at or below
//! `m + 0.5`), so ADR 4448's one level holds for a gradient without a bound of its own. A
//! tolerance of half a level would let the sum reach one level exactly, where two halves round
//! apart by two; ADR 4424 point 1's whole level would let it reach one and a half. A ramp the
//! quarter-level tolerance cannot bring under the limit is [`Construct::GradientStops`]'s region.
//!
//! Alpha crosses exactly: a ramp whose stops share one alpha writes it as the path's `Opacity`, a
//! number, and its stops opaque; a ramp whose alpha varies is the oracle's region, because an
//! eight-bit alpha beside an eight-bit colour would spend the whole level twice.
//!
//! # Geometry
//!
//! **Axial.** Section 18.3.2 step 8 colours a point as "the closest point on the line" between the
//! start and end points, "measured in the coordinate space as transformed by the current effective
//! render transform", while §8.7.4.5.3 measures perpendicular to the axis in the shading's own
//! space. The two differ under a transform that does not keep right angles, so the start and end
//! points are chosen in the list's space (which the page's root canvas maps to section 10.3's
//! units by a uniform scale and a flip, keeping right angles): the start is the shading's, and the
//! end is the foot of the perpendicular from it onto the image of the line `t = 1`. Every line of
//! constant `t` is the image of one in the shading's space, so all are parallel and the brush's
//! offsets are §8.7.4.5.3's `t`. They are written in the path's own coordinates, the command's
//! transform undone.
//!
//! **Radial.** Section 18.3.3's ellipses grow "from 0 to the `RadiusX` and `RadiusY` attribute values"
//! as their centre moves from `GradientOrigin` to `Center`: §8.7.4.5.4's family with a first radius
//! of 0. A family whose circles nest (no cone, `is_a_cone` in the oracle's terms) is extended back
//! to its radius-0 apex (ADR 4424 point 3) — a family shrinking along `t` is first read backwards —
//! and the ramp is placed on the remaining interval; a family that is a cone, whose circles touch
//! from inside, or of equal radii, is [`Construct::Shading`]'s region, since section 18.3.1.2
//! itself calls the outside of an origin on or past the ellipse "rendered inconsistently". Circles
//! that touch cover the half plane on one side of their common tangent alone, and `Pad` would give
//! the other side a colour of the consumer's choosing (ADR 10411).
//!
//! **Extend.** `SpreadMethod` is `Pad`, which repeats the first and last stops outward (section
//! 18.3.2 step 5). An end §8.7.4.5.3's `/Extend` does not extend gets a transparent stop at its own
//! offset, after the coloured one: section 18.3.1.1 step 1 keeps two stops at one offset, so the
//! pad beyond it is transparent — the construction the oracle's own `stops` makes.

use std::fmt::Write as _;

use pdf_render::{Color, Point, Ramp, Shading, ShadingKind, Stop, Transform};

use super::classify::Construct;
use super::markup::{level, matrix, representable};

/// The most a re-stopped ramp may differ from the oracle's in a channel: a quarter of a level, so
/// that it and section 15.2's half level stay under one (the module's comment).
pub(crate) const STOP_TOLERANCE: f32 = 0.25 / 255.0;

/// ECMA-388 section 18.2's Table 18–1: "Gradient stops per gradient brush", 100.
pub(crate) const MOST_STOPS: usize = 100;

/// A gradient brush as markup, and the alpha the element it fills carries as `Opacity`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Brush {
    /// The brush element, which the writer puts in the `<Path.Fill>` property element of the path it
    /// fills.
    pub(crate) markup: String,
    /// The ramp's one alpha.
    pub(crate) alpha: f32,
    /// The elements the brush adds: the brush, its stops' property element, and each stop.
    pub(crate) elements: usize,
}

/// One stop as written: its offset and its colour, alpha 0 or 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Written {
    pub(crate) offset: f32,
    pub(crate) colour: Color,
    pub(crate) opaque: bool,
}

/// The brush that fills a path, drawn under `command` (the path's space onto the list's), with
/// `shading`; the construct that sends it to a region where there is none. `device` maps the list's
/// space onto the job's pixels, where a mesh's patches are tessellated ([`super::mesh`]).
pub(crate) fn brush(
    shading: &Shading,
    command: Transform,
    device: Transform,
) -> Result<Brush, Construct> {
    // `/Background` and `/AntiAlias` are the oracle's own raster of the shading (ADR 3024).
    if shading.is_rastered() || shading.paints_nothing() {
        return Err(Construct::Shading);
    }
    match shading.kind.as_ref() {
        ShadingKind::Axial {
            start,
            end,
            ramp,
            extend,
        } => axial(shading.transform, command, (*start, *end), ramp, *extend),
        ShadingKind::Radial {
            start,
            start_radius,
            end,
            end_radius,
            ramp,
            extend,
        } => radial(
            shading.transform,
            (*start, *start_radius),
            (*end, *end_radius),
            ramp,
            *extend,
        ),
        // §8.7.4.5.5 to §8.7.4.5.8 (ADRs 4702 and 4703).
        ShadingKind::Mesh { .. } => super::mesh::brush(shading, command, device),
        // §8.7.4.5.2's function of two coordinates has no brush (ADR 4701).
        _ => Err(Construct::Shading),
    }
}

fn axial(
    shading: Transform,
    command: Transform,
    (start, end): (Point, Point),
    ramp: &Ramp,
    extend: (bool, bool),
) -> Result<Brush, Construct> {
    let onto_list = shading.then(command);
    let undo = command.invert().ok_or(Construct::Shading)?;
    let first = onto_list.apply(start);
    let last = onto_list.apply(end);
    // The direction of the line `t = 1` in the list's space: the image of the axis's normal.
    let normal = Point::new(start.y - end.y, end.x - start.x);
    let along = Point::new(
        onto_list.a.mul_add(normal.x, onto_list.c * normal.y),
        onto_list.b.mul_add(normal.x, onto_list.d * normal.y),
    );
    let length = along.x.mul_add(along.x, along.y * along.y);
    if !(length.is_finite() && length > 0.0) {
        return Err(Construct::Shading);
    }
    let reach = (last.x - first.x).mul_add(along.x, (last.y - first.y) * along.y) / length;
    let foot = Point::new(
        (-reach).mul_add(along.x, last.x),
        (-reach).mul_add(along.y, last.y),
    );
    let (from, to) = (undo.apply(first), undo.apply(foot));
    if from == to || ![from.x, from.y, to.x, to.y].into_iter().all(representable) {
        return Err(Construct::Shading);
    }
    let (stops, alpha) = stops(ramp, (0.0, 1.0), extend, false)?;
    let mut markup = format!(
        "<LinearGradientBrush MappingMode=\"Absolute\" StartPoint=\"{},{}\" \
         EndPoint=\"{},{}\" SpreadMethod=\"Pad\" ColorInterpolationMode=\"SRgbLinearInterpolation\">\
         <LinearGradientBrush.GradientStops>",
        from.x, from.y, to.x, to.y
    );
    write_stops(&mut markup, &stops);
    markup.push_str("</LinearGradientBrush.GradientStops></LinearGradientBrush>");
    Ok(Brush {
        markup,
        alpha,
        elements: stops.len().saturating_add(2),
    })
}

fn radial(
    shading: Transform,
    (start, start_radius): (Point, f32),
    (end, end_radius): (Point, f32),
    ramp: &Ramp,
    extend: (bool, bool),
) -> Result<Brush, Construct> {
    let (dx, dy, dr) = (end.x - start.x, end.y - start.y, end_radius - start_radius);
    // The circles touch where the distance is the radii's difference, and the brush's origin is
    // then on its ellipse; the margin is what rounding the six numbers to `f32` can hide.
    let largest = [start.x, start.y, start_radius, end.x, end.y, end_radius]
        .into_iter()
        .fold(0.0_f32, |largest, value| largest.max(value.abs()));
    let nested = dx.hypot(dy) + 4.0 * f32::EPSILON * largest < dr.abs();
    if !nested || dr == 0.0 || start_radius < 0.0 || end_radius < 0.0 {
        return Err(Construct::Shading);
    }
    // A family shrinking along `t` is the growing one read backwards: `t` becomes `1 - t`.
    let growing = dr > 0.0;
    let (small, small_radius, large, large_radius) = if growing {
        (start, start_radius, end, end_radius)
    } else {
        (end, end_radius, start, start_radius)
    };
    // The apex, where the family's radius reaches 0: ECMA-388's origin, offset 0.
    let back = small_radius / (large_radius - small_radius);
    let origin = Point::new(
        back.mul_add(small.x - large.x, small.x),
        back.mul_add(small.y - large.y, small.y),
    );
    let inner = small_radius / large_radius;
    let (placed, inner_extend, outer_extend) = if growing {
        (ramp.clone(), extend.0, extend.1)
    } else {
        (reversed(ramp), extend.1, extend.0)
    };
    if ![origin.x, origin.y, large.x, large.y, large_radius, inner]
        .into_iter()
        .all(representable)
    {
        return Err(Construct::Shading);
    }
    let (stops, alpha) = stops(
        &placed,
        (inner, 1.0),
        (inner_extend, outer_extend),
        inner > 0.0,
    )?;
    let mut markup = format!(
        "<RadialGradientBrush MappingMode=\"Absolute\" Center=\"{},{}\" \
         GradientOrigin=\"{},{}\" RadiusX=\"{large_radius}\" RadiusY=\"{large_radius}\" \
         SpreadMethod=\"Pad\" ColorInterpolationMode=\"SRgbLinearInterpolation\"",
        large.x, large.y, origin.x, origin.y
    );
    if shading != Transform::IDENTITY {
        let _ = write!(markup, " Transform=\"{}\"", matrix(shading));
    }
    markup.push_str("><RadialGradientBrush.GradientStops>");
    write_stops(&mut markup, &stops);
    markup.push_str("</RadialGradientBrush.GradientStops></RadialGradientBrush>");
    Ok(Brush {
        markup,
        alpha,
        elements: stops.len().saturating_add(2),
    })
}

/// The ramp read from its end: a stop at `t` is one at `1 - t`.
fn reversed(ramp: &Ramp) -> Ramp {
    Ramp {
        stops: ramp
            .stops
            .iter()
            .rev()
            .map(|stop| Stop {
                at: 1.0 - stop.at,
                colour: stop.colour,
            })
            .collect(),
    }
}

/// The stops written for `ramp` placed on `[low, high]` of the brush's offsets, with `extend`'s
/// transparent ends, and `fill_below` a stop at offset 0 holding the colour (or the transparency)
/// below `low`; and the ramp's one alpha.
pub(crate) fn stops(
    ramp: &Ramp,
    (low, high): (f32, f32),
    extend: (bool, bool),
    fill_below: bool,
) -> Result<(Vec<Written>, f32), Construct> {
    let (Some(first), Some(last)) = (ramp.stops.first(), ramp.stops.last()) else {
        return Err(Construct::Shading);
    };
    let alpha = first.colour.a;
    if !(0.0..=1.0).contains(&alpha)
        || ramp
            .stops
            .iter()
            // One alpha exactly, since it crosses as one `Opacity`.
            .any(|stop| stop.colour.a.to_bits() != alpha.to_bits() || !stop.at.is_finite())
    {
        return Err(Construct::Shading);
    }
    let pads = usize::from(fill_below)
        .saturating_add(usize::from(!extend.0))
        .saturating_add(usize::from(!extend.1));
    let kept =
        restopped(&ramp.stops, MOST_STOPS.saturating_sub(pads)).ok_or(Construct::GradientStops)?;
    let span = high - low;
    let mut written = Vec::with_capacity(kept.len().saturating_add(pads));
    let opaque = |offset: f32, colour: Color| Written {
        offset,
        colour,
        opaque: true,
    };
    let clear = |offset: f32, colour: Color| Written {
        offset,
        colour,
        opaque: false,
    };
    if fill_below {
        written.push(if extend.0 {
            opaque(0.0, first.colour)
        } else {
            clear(0.0, first.colour)
        });
    }
    if !extend.0 {
        written.push(clear(low, first.colour));
    }
    for stop in &kept {
        written.push(opaque(
            span.mul_add(stop.at.clamp(0.0, 1.0), low),
            stop.colour,
        ));
    }
    if !extend.1 {
        written.push(clear(high, last.colour));
    }
    Ok((written, alpha))
}

/// The fewest of `stops`, first and last kept, whose linear interpolation stays within
/// [`STOP_TOLERANCE`] of the ramp at every one of its stops — and so everywhere, both being linear
/// between them — or `None` where more than `most` are needed.
///
/// Greedy from the first stop: each kept stop is followed by the farthest one that every stop
/// between them stays within the tolerance of. A ramp at most `most` long is kept whole.
pub(crate) fn restopped(stops: &[Stop], most: usize) -> Option<Vec<Stop>> {
    if stops.len() <= most {
        return Some(stops.to_vec());
    }
    let mut kept = Vec::new();
    let mut from = 0_usize;
    let last = stops.len().checked_sub(1)?;
    kept.push(*stops.first()?);
    while from < last {
        let mut reach = from.saturating_add(1);
        for to in from.saturating_add(2)..=last {
            if spans(&stops[from], &stops[to], &stops[from.saturating_add(1)..to]) {
                reach = to;
            } else {
                break;
            }
        }
        kept.push(stops[reach]);
        if kept.len() > most {
            return None;
        }
        from = reach;
    }
    Some(kept)
}

/// Whether every stop in `between` is within the tolerance of the line from `a` to `b`.
fn spans(a: &Stop, b: &Stop, between: &[Stop]) -> bool {
    let width = b.at - a.at;
    if width <= 0.0 {
        return between.is_empty();
    }
    between.iter().all(|stop| {
        let fraction = (stop.at - a.at) / width;
        let near =
            |x: f32, y: f32, z: f32| (fraction.mul_add(y - x, x) - z).abs() <= STOP_TOLERANCE;
        near(a.colour.r, b.colour.r, stop.colour.r)
            && near(a.colour.g, b.colour.g, stop.colour.g)
            && near(a.colour.b, b.colour.b, stop.colour.b)
    })
}

pub(crate) fn write_stops(markup: &mut String, stops: &[Written]) {
    for stop in stops {
        let _ = write!(
            markup,
            "<GradientStop Color=\"#{}{:02X}{:02X}{:02X}\" Offset=\"{}\"/>",
            if stop.opaque { "FF" } else { "00" },
            level(stop.colour.r),
            level(stop.colour.g),
            level(stop.colour.b),
            stop.offset
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(at: f32, grey: f32) -> Stop {
        Stop {
            at,
            colour: Color::grey(grey),
        }
    }

    /// A curve of 256 stops, re-stopped, stays within a quarter level at each of them.
    #[test]
    fn a_dense_ramp_is_re_stopped_within_a_quarter_level() {
        #[expect(clippy::cast_precision_loss, reason = "i < 256")]
        let dense: Vec<Stop> = (0..256)
            .map(|i| {
                let t = i as f32 / 255.0;
                stop(t, t * t)
            })
            .collect();
        let kept = restopped(&dense, MOST_STOPS).expect("a parabola needs fewer than 100 stops");
        assert!(kept.len() < 100 && kept.len() > 2, "{}", kept.len());
        let ramp = Ramp { stops: kept.into() };
        for original in &dense {
            let error = (ramp.colour_at(original.at).r - original.colour.r).abs();
            assert!(
                error <= STOP_TOLERANCE * 1.001,
                "{error} at {}",
                original.at
            );
        }
    }

    /// Alternating black and white is no line, and needs every stop.
    #[test]
    fn a_ramp_no_line_spans_is_refused() {
        #[expect(clippy::cast_precision_loss, reason = "i < 200")]
        let saw: Vec<Stop> = (0..200)
            .map(|i| stop(i as f32 / 199.0, if i % 2 == 0 { 0.0 } else { 1.0 }))
            .collect();
        assert_eq!(restopped(&saw, MOST_STOPS), None);
    }
}
