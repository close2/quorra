//! The written file read back before the redaction is reported, ISO 32000-2 §12.5.6.23.
//!
//! > Interactive PDF processors that support redaction annotations shall provide a mechanism for
//! > applying content removal, and they shall remove all traces of the specified content.
//!
//! The removal decides what to take from the source, and the serialiser decides how the result is
//! laid out in bytes; a fault in either, or in the seam between them, would leave in the written
//! file what the region covered, and every other check in this module reads the source. So the
//! bytes that would go to the sink are opened again, and each redacted page is walked once more
//! under its own region, exactly as the removal walked the source, in the page's content before
//! the `/RO` forms drawn over it and in every form it draws: no code the output places may meet the
//! region, and no sample of an image or an inline image under it may differ from what clearing it
//! would leave. Anything found refuses the output instead of reporting it written (2324-D09,
//! ADR 3945).
//!
//! **A painted path is read back by the interpreter.** The walk's own verdict on a path would be
//! the one it gave the source, so each path it finds painted in the written file is run again
//! through the program's other reader of §8.5.2, and no fill or stroke that reader makes of it may
//! reach the region ([`super::paths_again`], ADR 9661). A shading's destroyed located data is not
//! read back: it is written anew each time the walk meets it, so walking it again proves nothing
//! about the file.
//!
//! **What this check cannot see** is a carrier the walk does not enter, which is unread by both.
//! What it adds is that the walk's verdict is taken from the written file rather than assumed to
//! have reached it.

use std::collections::BTreeMap;

use pdf_model::Pages;
use pdf_model::content::base_transform;
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits};

use super::named::reference_counts;
use super::{ImageClear, map_box, paths_again, region_still_held, walk_page};
use crate::Protect;

/// One redacted page of the written file and the region it was redacted under.
pub(super) struct Check {
    /// The page's index, which the rewrite keeps.
    pub(super) index: usize,
    /// The region boxes, in default user space.
    pub(super) boxes: Vec<[f32; 4]>,
    /// Where the content the removal wrote ends and the `/RO` forms drawn over it begin.
    pub(super) removed_end: usize,
}

/// `region` less the rounding of its own coordinates.
///
/// A code that only touched the region stayed, and the codes after a gap are placed again by a number
/// written for the gap, so one can come back a rounding inside the edge it touched. A code the region
/// covered reaches in further than that, by all of its box or by what the removal measured (ADR 11449).
fn drawn_in(region: [f32; 4]) -> [f32; 4] {
    /// Steps of an `f32` at the coordinate: what the few sums that place a code can lose.
    const STEPS: f32 = 16.0;
    let room = |at: f32| STEPS * f32::EPSILON * at.abs().max(1.0);
    let [left, bottom, right, top] = region;
    [
        left + room(left),
        bottom + room(bottom),
        right - room(right),
        top - room(top),
    ]
}

/// Reads the written bytes back and returns, for the first page that still holds what its region
/// covered, what it holds.
pub(super) fn written(
    bytes: &[u8],
    protect: Option<&Protect>,
    checks: &[Check],
    ceilings: super::Ceilings,
) -> Result<(), String> {
    if checks.is_empty() {
        return Ok(());
    }
    let document = match protect {
        Some(protect) => {
            Document::open_with_password(bytes.to_vec(), Limits::DEFAULT, protect.opens_with())
        }
        None => Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT),
    }
    .map_err(|error| format!("the written file does not open again: {error}"))?;
    let counts = reference_counts(&document);
    let pages = Pages::new(&document);
    for check in checks {
        let shown = check.index.saturating_add(1);
        let page = pages
            .get(check.index)
            .ok_or_else(|| format!("the written file has no page {shown}"))?;
        let content = page.content(&document);
        let removed = content.get(..check.removed_end).ok_or_else(|| {
            format!("page {shown}'s written content is shorter than the content the removal wrote")
        })?;
        let walk = |boxes: &[[f32; 4]]| {
            walk_page(
                &document,
                &page,
                boxes,
                (&counts, ceilings),
                (removed, true),
            )
            .map_err(|why| format!("page {shown} could not be walked again: {why}"))
        };
        let again = walk(&check.boxes)?;
        if again.removed > 0 {
            let inside: Vec<[f32; 4]> = check.boxes.iter().copied().map(drawn_in).collect();
            let still = walk(&inside)?.removed;
            if still > 0 {
                return Err(format!(
                    "page {shown} still places {still} code(s) in the region"
                ));
            }
        }
        if again.inline_held > 0 {
            return Err(format!(
                "page {shown} still holds {} inline image(s) with samples the region covered",
                again.inline_held
            ));
        }
        let base = base_transform(&page);
        let regions: Vec<[f64; 4]> = check
            .boxes
            .iter()
            .map(|user| map_box(base, *user).map(f64::from))
            .collect();
        let marks = paths_again::marks_under(&document, &page, &again.painted_again, &regions);
        if marks > 0 {
            return Err(format!(
                "page {shown} still paints {marks} path(s) in the region, read by the content \
                 interpreter rather than by the removal's own walk"
            ));
        }
        // In the objects' order, so that the image a refusal names is the same in every run.
        let mut grouped: BTreeMap<ObjectId, Vec<ImageClear>> = BTreeMap::new();
        for clear in again.clears {
            grouped.entry(clear.image_id).or_default().push(clear);
        }
        for (id, placements) in grouped {
            let object = document.get(id);
            let stream = object
                .as_stream()
                .ok_or_else(|| format!("image object {} is not a stream", id.number))?;
            if region_still_held(&document, stream, &placements)
                .map_err(|why| format!("image object {}: {why}", id.number))?
            {
                return Err(format!(
                    "page {shown} draws image object {} with samples the region covered",
                    id.number
                ));
            }
        }
    }
    Ok(())
}
