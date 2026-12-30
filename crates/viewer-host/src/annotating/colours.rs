//! What a text box looks like while it is typed into: as it will stand on the page (ADR 11313).
//!
//! A toolkit's editor wears the window's colours, light or dark, and the words are not the window's. So
//! the editor is given the page's paper and the box's own ink, and marks its caret and its marked words
//! in a colour that is seen on that paper whatever the two are.

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Query};

use super::super::panel::{contrast, luminance};
use super::{Answering, TextBox};

/// The least the caret's contrast with the paper is, WCAG 2.2's for what is not a letter (its 1.4.11).
const LEAST_CONTRAST: f32 = 3.0;

/// How many pixels of the page are looked at along each side of the box.
const LOOKED_AT: u32 = 64;

/// The colours of the editor over a text box, each red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colours {
    /// What is behind the letters: the page's own colour there.
    pub paper: [u8; 3],
    /// The letters: the box's own.
    pub ink: [u8; 3],
    /// The caret, and what is behind the words that are marked, whose letters are then the paper's: the ink
    /// itself where it is seen on the paper, and otherwise black or white.
    pub mark: [u8; 3],
}

/// The colours the editor over `found` wears, or `None` where another annotation is answered for
/// instead, and the editor keeps the ones it has.
#[must_use]
pub fn colours_of(viewer: &dyn Answering, found: &TextBox) -> Option<Colours> {
    let ink = found
        .ink?
        .map(|part| super::super::panel::eight_bits(part.clamp(0.0, 1.0)));
    let paper = paper_under(viewer, found.place);
    Some(Colours {
        paper,
        ink,
        mark: seen_on(paper, ink),
    })
}

/// `ink` where it is seen on `paper`, and otherwise whichever of black and white is seen better.
fn seen_on(paper: [u8; 3], ink: [u8; 3]) -> [u8; 3] {
    let ground = luminance(paper);
    if contrast(luminance(ink), ground) >= LEAST_CONTRAST {
        ink
    } else if contrast(1.0, ground) >= contrast(0.0, ground) {
        [255; 3]
    } else {
        [0; 3]
    }
}

/// The colour most of the page has under `place`, as the window shows it: white where no picture of the page
/// is up, since that is what an empty page is.
///
/// Read off the pixels and not off the document, so that a page's own colour, a picture under the box and a
/// look a person gave their pages are all what the editor stands on. The letters already in the box are
/// fewer than the paper between them.
fn paper_under(viewer: &dyn Answering, place: (f32, f32, f32, f32)) -> [u8; 3] {
    let Answer::Frame(pages) = viewer.query(Query::Frame) else {
        return [255; 3];
    };
    let (left, top, width, height) = place;
    let mut counted: Vec<([u8; 3], u32)> = Vec::new();
    for row in 0..LOOKED_AT {
        for column in 0..LOOKED_AT {
            let at = (left + width * along(column), top + height * along(row));
            let Some(colour) = pages.iter().rev().find_map(|page| pixel(page, at)) else {
                continue;
            };
            match counted.iter_mut().find(|(known, _)| *known == colour) {
                Some((_, times)) => *times = times.saturating_add(1),
                None => counted.push((colour, 1)),
            }
        }
    }
    counted
        .into_iter()
        .max_by_key(|(_, times)| *times)
        .map_or([255; 3], |(colour, _)| colour)
}

/// The middle of the `step`th of [`LOOKED_AT`] equal parts, from nought to one.
fn along(step: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "both are at most LOOKED_AT, which an f32 holds exactly"
    )]
    let (step, of) = (step as f32, LOOKED_AT as f32);
    (step + 0.5) / of
}

/// The pixel of `page` at `at` in the viewport, or `None` beside it.
fn pixel(page: &viewer_core::FrameView<'_>, at: (f32, f32)) -> Option<[u8; 3]> {
    let inside = |at: f32, origin: f32, length: u32| {
        let at = (at - origin).floor();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "asked only of a number that is not below nought, and held against the length after"
        )]
        (at >= 0.0)
            .then_some(at as u32)
            .filter(|at| *at < length)
            .and_then(|at| usize::try_from(at).ok())
    };
    let column = inside(at.0, page.origin.0, page.raster.width)?;
    let row = inside(at.1, page.origin.1, page.raster.height)?;
    let width = usize::try_from(page.raster.width).ok()?;
    let start = row
        .checked_mul(width)?
        .checked_add(column)?
        .checked_mul(4)?;
    match page.raster.data.get(start..start.checked_add(4)?)? {
        [red, green, blue, 255] => Some([*red, *green, *blue]),
        _ => None,
    }
}

/// The ink of the text box `annotation`, where `under` answers for it.
pub(super) fn ink_of(under: &Answer<'_>, annotation: ObjectId) -> Option<[f32; 3]> {
    match under {
        Answer::FreeText {
            annotation: found,
            ink,
            ..
        } if *found == annotation => Some(*ink),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use pdf_render::{Raster, RasterFormat};
    use viewer_core::{Answer, FrameView, PagePixels, Query};

    use super::{Colours, colours_of, seen_on};
    use crate::annotating::TextBox;
    use crate::answering::{Answering, NotYet};

    /// A window showing one page, ten pixels right of its left edge.
    struct Showing(PagePixels);

    impl Answering for Showing {
        fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
            Ok(match query {
                Query::Frame => Answer::Frame(vec![FrameView {
                    page: 0,
                    raster: &self.0,
                    origin: (10.0, 0.0),
                }]),
                _ => Answer::None,
            })
        }
    }

    /// A page of `paper` with a line of `letters` across every tenth row.
    fn a_page(paper: [u8; 3], letters: [u8; 3]) -> Showing {
        let (width, height) = (100_u32, 100_u32);
        let data = (0..height)
            .flat_map(|row| {
                let [red, green, blue] = if row % 10 == 0 { letters } else { paper };
                (0..width).flat_map(move |_| [red, green, blue, 255])
            })
            .collect();
        Showing(PagePixels::new(Raster {
            width,
            height,
            format: RasterFormat::Rgba8,
            data,
        }))
    }

    fn a_box(ink: Option<[f32; 3]>) -> TextBox {
        TextBox {
            place: (30.0, 20.0, 60.0, 40.0),
            text: Some("typed".to_owned()),
            ink,
        }
    }

    /// The paper is what the window shows under the box, on a coloured page and on one shown dark, and
    /// not the letters there. A box another annotation answers for changes nothing.
    #[test]
    fn a_box_stands_on_the_page_as_it_is_shown() {
        for paper in [[255; 3], [250, 240, 200], [24, 24, 28]] {
            let window = a_page(paper, [128, 0, 0]);
            let red = a_box(Some([1.0, 0.0, 0.0]));
            assert_eq!(
                colours_of(&window, &red),
                Some(Colours {
                    paper,
                    ink: [255, 0, 0],
                    mark: [255, 0, 0],
                })
            );
            assert_eq!(colours_of(&window, &a_box(None)), None);
        }
    }

    /// The caret and the marked words are the ink wherever it is seen, and black or white where it is
    /// not: white letters on white paper have a black caret.
    #[test]
    fn the_caret_is_seen_on_every_paper() {
        let red = [179, 26, 26];
        assert_eq!(seen_on([255; 3], red), red);
        assert_eq!(seen_on([255; 3], [255; 3]), [0; 3]);
        assert_eq!(seen_on([20, 20, 40], [0; 3]), [255; 3]);
        assert_eq!(seen_on([160, 20, 20], red), [255; 3]);
    }
}
