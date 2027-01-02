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
use pdf_render::{
    Command, DisplayList, Medium, Raster, Rasterizer as _, Rect, TargetSpec, Transform,
};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

use crate::budget::Budget;
use crate::dots::{Compared, Grid, Squares};
use crate::look::leaves_every_mark;

/// How many dots to a point the two drawings have that a person looks at: 144 to an inch, those of the
/// comparison, so that what is marked different is there to be seen.
const DOTS: f32 = 2.0;

/// The most dots of one drawing that is shown. An A4 page has half of it; a larger sheet is drawn smaller.
const MOST_SHOWN: f32 = 4_194_304.0;

/// How a page may look different because a person asked for what was done to it. What looks different and is
/// not accounted for by it is a fault of whoever wrote the document anew (ADR 11739).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Expected {
    /// In nothing.
    #[default]
    Nothing,
    /// In anything: it was told of the page that it may look different, and not in what.
    Anything,
    /// In fewer dots. What is left of it has to look the same in every square as large as a letter, and
    /// where `everything` is not meant, letters and lines have to look the same as ever.
    FewerDots {
        /// Whether the whole page was drawn as a picture, rather than its pictures alone stored anew.
        everything: bool,
        /// Whether pictures lost their colour too.
        grey: bool,
    },
}

/// What two drawings of one page have in common and what not.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Beside {
    /// Where they look different, in the later page's space: its points, counted from its lower left corner.
    /// What is no further apart than a letter is wide is one place.
    pub places: Vec<Rect>,
    /// Those of them that what was [`Expected`] does not account for, and no larger than that part of each.
    /// The whole page where it has another size or is turned and that was not expected.
    pub unexpected: Vec<Rect>,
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

/// Draws one page of two documents and says where the two look different, and where more than `expected`.
///
/// `None` where either could not be drawn, or not within `budget`: then nothing can be said of the page.
#[must_use]
pub fn beside(
    was: (&Document, &SourcePage),
    is: (&Document, &SourcePage),
    expected: Expected,
    budget: &Budget,
) -> Option<Beside> {
    let (before, after) = (read(was), read(is));
    let (sheet_was, sheet_is) = (
        before.display_list.page_bounds(),
        after.display_list.page_bounds(),
    );
    let grid = Grid::over(sheet_was, sheet_is)?;
    let lists = (&before.display_list, &after.display_list);
    let whole = (grid, grid.all());
    let reshaped = was.1.rotate != is.1.rotate || sheet_was != sheet_is;
    let compared = Compared::of(lists.0, lists.1, whole, Medium::PAGE_ONLY, budget)?;
    let places = compared.areas();
    let unexpected = match expected {
        Expected::Anything => Vec::new(),
        _ if reshaped => vec![sheet_is],
        // Nothing more is drawn where there is nothing to account for.
        _ if places.is_empty() => Vec::new(),
        Expected::Nothing => places.clone(),
        Expected::FewerDots { everything, grey } => {
            let squares = Squares::of_a_letter(grey);
            let (was, is) = lists;
            let from_afar = Compared::by(squares, was, is, whole, Medium::PAGE_ONLY, budget)?;
            let (was, is) = (without_pictures(was), without_pictures(is));
            let marks = (!everything)
                .then(|| Compared::of(&was, &is, whole, Medium::PAGE_ONLY, budget).ok_or(()))
                .transpose()
                .ok()?;
            compared.areas_also_in(&from_afar, marks.as_ref())
        }
    };
    let unread = |one: &Interpretation| !one.unsupported.iter().all(leaves_every_mark);
    Some(Beside {
        places,
        unexpected,
        reshaped,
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

/// The letters and lines of `list` alone, so that those over a picture are held against each other whatever
/// became of the picture.
fn without_pictures(list: &DisplayList) -> DisplayList {
    fn of(commands: &[Command]) -> Vec<Command> {
        (commands.iter())
            .filter(|command| !matches!(command, Command::Image { .. }))
            .cloned()
            .map(|mut command| {
                if let Command::Group {
                    commands, blending, ..
                } = &mut command
                {
                    *commands = of(commands);
                    // It holds the same commands once more, pictures and all. Both versions are drawn
                    // without it, and nobody sees these colours.
                    *blending = None;
                }
                command
            })
            .collect()
    }
    list.shape_list(of(list.commands()))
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
