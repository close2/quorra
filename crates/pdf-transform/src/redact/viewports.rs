//! The point data of a page's viewports, ISO 32000-2 §12.9, §12.10.5 and §12.5.6.23 (ADR 10683).
//!
//! A viewport may state "extended data associated with points in the 2D space" (§12.10.5): a height or
//! a depth at each of many places. The places are on the earth and not on the page, so which of them a
//! region covers is not known here. The data of a viewport that meets a region go whole.

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

use super::{bbox_of_points, numbers, overlaps};

/// A page's `/VP` as it is written, some of its viewports without their point data.
pub(super) struct Restated {
    /// The entry's value.
    pub(super) value: Object,
    /// How many viewports lost their data.
    pub(super) count: usize,
    /// The objects those data were in, each of which another page may name.
    pub(super) held: Vec<ObjectId>,
}

/// `page`'s `/VP` without the point data of each viewport that meets one of `boxes`, in default user
/// space; `None` where no such viewport states any.
pub(super) fn restated(
    document: &Document,
    page: &Dictionary,
    boxes: &[[f32; 4]],
) -> Option<Restated> {
    let viewports = document.get_key(page, "VP");
    let mut out = Vec::new();
    let mut count = 0usize;
    let mut held = Vec::new();
    for item in viewports.as_array()? {
        let resolved = document.resolve(item);
        let viewport = resolved.as_dict().filter(|viewport| {
            let area = numbers(document, viewport, "BBox").filter(|corners| corners.len() == 4);
            // One that says no place may be anywhere.
            area.is_none_or(|corners| {
                let area = bbox_of_points(&corners);
                boxes.iter().any(|region| overlaps(*region, area))
            })
        });
        let Some((viewport, data)) =
            viewport.and_then(|viewport| Some((viewport, viewport.get("PtData")?)))
        else {
            out.push(item.clone());
            continue;
        };
        count = count.saturating_add(1);
        // The object that holds the data, or the viewport's, where they are written in it.
        held.extend(data.as_reference().or_else(|| item.as_reference()));
        let mut without = viewport.clone();
        without.remove("PtData");
        out.push(Object::Dictionary(without));
    }
    (count > 0).then(|| Restated {
        value: Object::Array(out.into()),
        count,
        held,
    })
}
