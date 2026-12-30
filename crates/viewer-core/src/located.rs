//! §12.10's position: where on the earth a point of a geospatial viewport is (ADR 1593).
//!
//! `pdf_model::geospatial` carries a file's registration to the earth — a geographic `/GCS`'s
//! `/GPTS` as the file states them, a projected one's through its projection, and `/PCSM` where
//! Table 269 gives it priority. What §12.10 leaves open, because it states no function between
//! registration points, is the position *between* them, which is the only position a person
//! pointing at a map ever asks for. This module asks for that position and says it, and the
//! function it is read through is a choice.
//!
//! # The choice: the affine map the registration determines
//!
//! §12.10.4 says that "\[f]or small areas, this distortion may be small enough to allow direct
//! mapping between geographic coordinates and PDF object coordinates without requiring the use of
//! a projected coordinate system". The standard states no form for that direct mapping; the one
//! function Table 269 does state between an object's coordinates and the earth is `/PCSM`, a
//! matrix, and every other mapping between two coordinate spaces in this standard is §8.3's affine
//! one. So the mapping read here is `Geospatial::registration_map`'s affine one, fitted by least
//! squares to every registration pair — in degrees for a geographic system, in the plane for a
//! projected one (ADR 1918) — which is exact wherever the file's points lie on one such map (a
//! north-up rectangle of degrees does) and the closest one where they do not. **What the fit
//! departs from the file's own points by is said beside the answer** rather than hidden or turned
//! into a refusal by a threshold of this program's choosing: the file stated those points, and a
//! person reading a position is owed how far the reading is from them.

use pdf_model::geospatial::Displayed;
use pdf_model::measurement::{Geospatial, Measure, Viewports};

/// Where on the earth one point of a geospatial viewport is, or why no position is given.
#[derive(Debug, Clone, PartialEq)]
pub enum Located {
    /// A latitude and a longitude of the file's own geographic system.
    At {
        /// Degrees north, negative south.
        latitude: f64,
        /// Degrees east of Greenwich, negative west: the system's own longitude with its prime
        /// meridian's added, so that the hemisphere a person reads is Greenwich's (ADR 7959).
        longitude: f64,
        /// Table 269's `/DCS`, "used for the display of position values", where the file names
        /// one: the position in that system — a latitude and a longitude for a geographic one, an
        /// easting and a northing in its own unit for a projected one (ADR 1678) — or the
        /// sentence saying why it cannot be reached.
        display: Option<Result<Displayed, String>>,
        /// The largest distance, in degrees of either axis, between a registration point the
        /// file states and where the affine map puts it; zero where `/PCSM` gave the position.
        departure: f64,
    },
    /// No position, and the sentence saying why — the file's system refused by name, a point
    /// outside the neatline, or registration points that determine no map.
    Refused(String),
}

/// The position of a point in default user space, where the viewport containing it — a `/VP`
/// entry, or an image or a form drawn with its own `/Measure` (Tables 87 and 95) — is geospatial; `None` where it is not, because then there is nothing of §12.10's to say.
pub(crate) fn locate(viewports: &Viewports, point: (f32, f32)) -> Option<Located> {
    let viewport = viewports.at(point)?;
    let Some(Measure::Geospatial(geospatial)) = &viewport.measure else {
        return None;
    };
    let Some(local) = viewport.unit_square(point) else {
        let why = if viewport.placement.is_some() {
            "the object was drawn under a singular matrix, so its bounds are no region to locate \
             a point in"
        } else {
            "the map on this page states no size, so nothing on it can be located (ISO 32000-2 \
             §12.9's viewport, its /BBox)"
        };
        return Some(Located::Refused(why.to_owned()));
    };
    // Table 269's `/Bounds` describes "the bounds of an area for which geospatial transformations
    // are valid": outside it, the file has disclaimed every position.
    if !geospatial.within_bounds(local) {
        return Some(Located::Refused(
            "this point is outside the map's neatline, where the file's registration does not \
             apply (Table 269's /Bounds)"
                .to_owned(),
        ));
    }
    // Where `local` exists the object position does too: both invert the same map.
    let object = viewport.object_position(point).unwrap_or(local);
    Some(position(geospatial, object, local))
}

/// The position itself: `/PCSM` where Table 269 gives it priority, the affine fit otherwise.
fn position(geospatial: &Geospatial, object: [f64; 2], local: [f64; 2]) -> Located {
    // `/PCSM` is "the transformation from XObject position coordinates": default user space for a
    // page's viewport, which is where its `/BBox` is stated, and the object's own space for an
    // image's or a form's measure (`Viewport::object_position`, ADR 3030).
    let found = geospatial.position_at(object, local);
    let (position, departure) = match found {
        Ok(found) => found,
        Err(refusal) => return Located::Refused(refusal.to_string()),
    };
    // A longitude is written with the hemisphere letter a person reads as Greenwich's, and a
    // system on Paris or Ferro counts its own from elsewhere: §12.10.3 says nothing of how a
    // position is shown, so it is counted from Greenwich here, as the choice it is (ADR 7959).
    let meridian = match geospatial.prime_meridian() {
        Ok(meridian) => meridian,
        Err(refusal) => {
            return Located::Refused(format!(
                "the map's system names no prime meridian this reader can read, so no longitude \
                 can be counted from Greenwich: {refusal}"
            ));
        }
    };
    // `display` rather than `display_position`, which keeps its degrees-only contract: a
    // projected `/DCS` is a system whose position values are an easting and a northing, and the
    // table says that system "shall be used for the display" of them (ADRs 1672, 1678).
    let display = geospatial.display_system.as_ref().map(|_| {
        geospatial
            .display(position)
            .map_err(|refusal| refusal.to_string())
    });
    Located::At {
        latitude: position.latitude,
        longitude: greenwich(position.longitude + meridian),
        display,
        departure,
    }
}

/// A longitude east of Greenwich written within −180..180.
fn greenwich(longitude: f64) -> f64 {
    if longitude > 180.0 {
        longitude - 360.0
    } else if longitude < -180.0 {
        longitude + 360.0
    } else {
        longitude
    }
}
