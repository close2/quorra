//! A barcode field's symbol drawn as the display list's own rectangles (XFA 3.3 chapter 12): the
//! layout placed each bar and each run of dark modules (`xfa_form::layout::PlacedBarcode`), and
//! they are filled here in one path, in the colour the layout gave them. Its legend is a text run
//! of the node, drawn with the rest of its text.

use std::sync::Arc;

use pdf_render::{BlendMode, Command, FillRule, Paint, Path, PathCommand};
use xfa_form::layout::Rect;
use xfa_form::template::Rgb;

use super::{Painter, colour, point};

impl Painter<'_> {
    /// Fills `bars`, each a rectangle in the layout's coordinates, in `rgb`.
    pub(super) fn bars(&mut self, bars: &[Rect], rgb: Rgb) {
        if bars.is_empty() {
            return;
        }
        let mut path = Path::new();
        for bar in bars {
            path.push(PathCommand::MoveTo(point((bar.x, bar.y))));
            path.push(PathCommand::LineTo(point((bar.right(), bar.y))));
            path.push(PathCommand::LineTo(point((bar.right(), bar.bottom()))));
            path.push(PathCommand::LineTo(point((bar.x, bar.bottom()))));
            path.push(PathCommand::Close);
        }
        self.list.push(Command::Fill {
            path: Arc::new(path),
            transform: self.flip,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(colour(rgb)),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
}
