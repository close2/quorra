//! One page of two documents as a person sees it: whether the two look different, where, and the two
//! drawings themselves.
//!
//! [`crate::look()`] asks what was *changed* in a file, and compares marks and words for it. Where a whole
//! document was written anew — an archive, a smaller copy — every object is another and most of that says
//! nothing. What a person asks then is what is *seen*: so the page is drawn twice as a window shows it, with
//! its comments and fields, and held against each other by the rule of ADR 11397 and nothing else. That rule
//! is one a person can be told (ADR 11693): **a place is different where the mean of a square of a point and
//! a half moves by an eighth of the way from black to white, or that of a square of three points by as much
//! in its colour.**

use pdf_model::Interpretation;
use pdf_model::Page as SourcePage;
use pdf_model::content::{FontCache, interpret_with_fonts};
use pdf_model::view::ViewState;
use pdf_render::{DisplayList, Medium, Raster, Rasterizer as _, Rect, TargetSpec, Transform};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

use crate::budget::Budget;
use crate::dots::{Compared, Grid};
use crate::look::leaves_every_mark;

/// How many dots to a point the two drawings have that a person looks at: 144 to an inch, those of the
/// comparison, so that what is marked different is there to be seen.
const DOTS: f32 = 2.0;

/// The most dots of one drawing that is shown. An A4 page has half of it; a larger sheet is drawn smaller.
const MOST_SHOWN: f32 = 4_194_304.0;

/// What two drawings of one page have in common and what not.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Beside {
    /// Where they look different, in the later page's space: its points, counted from its lower left corner.
    /// What is no further apart than a letter is wide is one place.
    pub places: Vec<Rect>,
    /// Whether the page has another size or is turned. Most of it is then different.
    pub reshaped: bool,
    /// Whether either version holds something this program does not draw. Of that nothing is said.
    pub unread: bool,
}

/// The two drawings of one page, equally large, each dot red, green, blue and what covers it.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// How wide each is, in dots.
    pub width: u32,
    /// How high.
    pub height: u32,
    /// How many dots there are to a point of the page.
    pub dots: f32,
    /// The earlier one's dots, row after row.
    pub was: Vec<u8>,
    /// The later one's.
    pub is: Vec<u8>,
}

/// Draws one page of two documents and says where the two look different.
///
/// `None` where either could not be drawn, or not within `budget`: then nothing can be said of the page.
#[must_use]
pub fn beside(
    was: (&Document, &SourcePage),
    is: (&Document, &SourcePage),
    budget: &Budget,
) -> Option<Beside> {
    let (before, after) = (read(was), read(is));
    let (sheet_was, sheet_is) = (
        before.display_list.page_bounds(),
        after.display_list.page_bounds(),
    );
    let grid = Grid::over(sheet_was, sheet_is)?;
    let compared = Compared::of(
        &before.display_list,
        &after.display_list,
        (grid, grid.all()),
        Medium::PAGE_ONLY,
        budget,
    )?;
    let unread = |one: &Interpretation| !one.unsupported.iter().all(leaves_every_mark);
    Some(Beside {
        places: compared.areas(),
        reshaped: was.1.rotate != is.1.rotate || sheet_was != sheet_is,
        unread: unread(&before) || unread(&after),
    })
}

/// Draws one page of two documents for a person to look at, both on one sheet that holds either.
///
/// `None` as for [`beside()`].
#[must_use]
pub fn drawn(
    was: (&Document, &SourcePage),
    is: (&Document, &SourcePage),
    budget: &Budget,
) -> Option<Drawn> {
    let (before, after) = (read(was), read(is));
    let sheet = Grid::over(
        before.display_list.page_bounds(),
        after.display_list.page_bounds(),
    )?
    .size();
    let dots = sheet.width * DOTS * sheet.height * DOTS;
    let scale = DOTS * (MOST_SHOWN / dots).sqrt().min(1.0);
    let (width, height) = (along(sheet.width * scale), along(sheet.height * scale));
    let target = TargetSpec {
        width,
        height,
        transform: Transform {
            a: scale,
            b: 0.0,
            c: 0.0,
            d: -scale,
            e: 0.0,
            f: sheet.height * scale,
        },
    };
    let picture = |list: &DisplayList| {
        let steps = u64::from(width).saturating_mul(u64::from(height));
        if !budget.spend(steps) {
            return None;
        }
        let mut rasterizer = CpuRasterizer::new();
        if let Some(interrupt) = budget.interrupt() {
            rasterizer = rasterizer.interruptible(interrupt.clone());
        }
        let Raster { data, .. } = rasterizer.rasterize(list, target).ok()?;
        Some(data)
    };
    Some(Drawn {
        width,
        height,
        dots: scale,
        was: picture(&before.display_list)?,
        is: picture(&after.display_list)?,
    })
}

/// The page as a window shows it when the document is opened.
fn read((document, page): (&Document, &SourcePage)) -> Interpretation {
    interpret_with_fonts(document, page, &ViewState::of(document), &FontCache::new())
}

/// A length in dots as the whole number that holds it, one at the least.
fn along(length: f32) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to what an extent may be"
    )]
    {
        length.ceil().clamp(1.0, 16_384.0) as u32
    }
}
