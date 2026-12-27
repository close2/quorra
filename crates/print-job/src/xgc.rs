//! What a v3 queue's XPS-to-GDI conversion is expected to make of a package: the area of every
//! construct XGC may flatten into a bitmap, and the uncompressed bytes that area costs in the
//! job's EMF spool (RFC 0017 sections 3.3, 3.5 and 3.8, ADR 5055).
//!
//! **A prediction, stated as one.** On a v3 GDI queue the spooler converts the package with XGC
//! (<https://learn.microsoft.com/en-us/windows-hardware/drivers/print/windows-print-path-overview>),
//! which "tries to algebraically remove transparency (that is, alpha channel in colors and images
//! and opacity and opacity mask on Canvas) in WPF graphics as much as possible"
//! (<https://learn.microsoft.com/en-us/windows-hardware/drivers/print/high-fidelity-print-output>);
//! where it cannot, the region becomes a bitmap, and GDI spools a bitmap uncompressed (KB 919543).
//! Microsoft states no rule for which regions it can remove, so this module takes RFC 0017 section
//! 3.5's *v3* column as the worst case and counts each construct that column marks:
//!
//! - an image is a bitmap of its own samples, 24 bits a pixel ("bitmap; uncompressed in the EMF");
//! - an element, image or canvas with an opacity under one, or with an opacity mask, is a bitmap
//!   of its device area at the printer's resolution ("flattened algebraically or into bitmaps",
//!   "bitmap mask"), its contents inside that bitmap and not counted again;
//! - a gradient brush is a bitmap of its device area ("may be banded into bitmaps").
//!
//! Everything else in the package is GDI paths, pens, clips and text, which the column calls
//! vector, and is counted at the package's own size. The owner's machine is to measure what XGC
//! does on a real v3 queue (A1762 item 2); until then a refusal on this prediction says it is one.
//!
//! The package is read back with [`crate::xps::read()`] first, so what is predicted is what the queue
//! is given.

use pdf_render::outline::marked_bounds;
use pdf_render::paint::{ImageSource, Paint};
use pdf_render::{Command, DisplayList, Rect, Transform};

/// What XGC may turn into a bitmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Flattened {
    /// An image: its own samples, uncompressed.
    Image,
    /// An element or canvas with an opacity under one.
    Opacity,
    /// An element or canvas with an opacity mask.
    OpacityMask,
    /// A gradient brush.
    Gradient,
    /// A construct of the list this prediction has no row for, counted as the worst case: a
    /// bitmap of its area.
    Other,
}

impl Flattened {
    /// The report's words for it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Image => "images",
            Self::Opacity => "opacity",
            Self::OpacityMask => "opacity masks",
            Self::Gradient => "gradients",
            Self::Other => "constructs with no v3 row",
        }
    }
}

/// One construct XGC may flatten.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flattening {
    /// The zero-based sheet it is on.
    pub sheet: usize,
    /// What it is.
    pub construct: Flattened,
    /// Its device rectangle on the sheet, in points from the sheet's lower-left corner.
    pub rect: Rect,
    /// The bitmap's pixels.
    pub pixels: u64,
    /// The bitmap's bytes in the spool: 24 bits a pixel, rows padded to four bytes.
    pub bytes: u64,
}

/// What the whole package is expected to cost on a v3 queue.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Prediction {
    /// Every construct counted, in painting order sheet by sheet.
    pub flattenings: Vec<Flattening>,
    /// The sum of their bytes.
    pub bytes: u64,
}

impl Prediction {
    /// The bytes and pixels each kind of construct accounts for, the costliest first.
    #[must_use]
    pub fn by_construct(&self) -> Vec<(Flattened, u64, u64)> {
        let mut sums: Vec<(Flattened, u64, u64)> = Vec::new();
        for flattening in &self.flattenings {
            match sums
                .iter_mut()
                .find(|(construct, ..)| *construct == flattening.construct)
            {
                Some((_, pixels, bytes)) => {
                    *pixels = pixels.saturating_add(flattening.pixels);
                    *bytes = bytes.saturating_add(flattening.bytes);
                }
                None => sums.push((flattening.construct, flattening.pixels, flattening.bytes)),
            }
        }
        sums.sort_by(|left, right| right.2.cmp(&left.2).then(left.0.cmp(&right.0)));
        sums
    }

    /// The costliest construct counted.
    #[must_use]
    pub fn largest(&self) -> Option<&Flattening> {
        self.flattenings
            .iter()
            .max_by(|left, right| left.bytes.cmp(&right.bytes))
    }
}

/// A bitmap of `width` × `height` pixels at 24 bits, rows padded to four bytes, as GDI spools it.
#[must_use]
pub fn uncompressed(width: u64, height: u64) -> u64 {
    width
        .saturating_mul(3)
        .next_multiple_of(4)
        .saturating_mul(height)
}

/// The prediction for `sheets` — the package's fixed pages read back — at the printer's `dpi`.
#[must_use]
pub fn predict(sheets: &[DisplayList], dpi: f32) -> Prediction {
    let scale = dpi / 72.0;
    let mut prediction = Prediction::default();
    for (sheet, list) in sheets.iter().enumerate() {
        let to_device = Transform::new(scale, 0.0, 0.0, -scale, 0.0, scale * list.page_size.height);
        let page = Rect::from_corners(
            pdf_render::Point::new(0.0, 0.0),
            pdf_render::Point::new(list.page_size.width, list.page_size.height),
        );
        let mut walk = Walk {
            sheet,
            scale,
            to_device,
            sheet_to_device: to_device,
            bounds: page,
            prediction: &mut prediction,
        };
        for command in list.commands() {
            walk.command(command);
        }
    }
    prediction.bytes = prediction
        .flattenings
        .iter()
        .fold(0_u64, |sum, flattening| {
            sum.saturating_add(flattening.bytes)
        });
    prediction
}

/// The prediction for `pages` returned by [`crate::xps::read_pages()`], placing each cell on its
/// actual `FixedPage` sheet at its scaled size and true zero-based sheet index.
#[must_use]
pub fn predict_pages(pages: &[crate::xps::ReadPage], dpi: f32) -> Prediction {
    let scale = dpi / 72.0;
    let mut prediction = Prediction::default();
    for page in pages {
        let sheet_to_device =
            Transform::new(scale, 0.0, 0.0, -scale, 0.0, scale * page.sheet_size.height);
        let to_device = Transform::new(
            scale * page.on_sheet.a,
            0.0,
            0.0,
            -scale * page.on_sheet.d,
            scale * page.on_sheet.e,
            scale * (page.sheet_size.height - page.on_sheet.f),
        );
        let sheet_rect = Rect::from_corners(
            pdf_render::Point::new(0.0, 0.0),
            pdf_render::Point::new(page.sheet_size.width, page.sheet_size.height),
        );
        let bounds = match page.list.content_clip() {
            Some(clip) => {
                let placed_clip = Rect::from_corners(
                    page.on_sheet.apply(clip.min),
                    page.on_sheet.apply(clip.max),
                );
                match sheet_rect.intersection(placed_clip) {
                    Some(clipped) => clipped,
                    None => continue,
                }
            }
            None => sheet_rect,
        };
        let mut walk = Walk {
            sheet: page.sheet,
            scale,
            to_device,
            sheet_to_device,
            bounds,
            prediction: &mut prediction,
        };
        for command in page.list.commands() {
            walk.command(command);
        }
    }
    prediction.bytes = prediction
        .flattenings
        .iter()
        .fold(0_u64, |sum, flattening| {
            sum.saturating_add(flattening.bytes)
        });
    prediction
}

/// One sheet's walk.
struct Walk<'a> {
    sheet: usize,
    scale: f32,
    to_device: Transform,
    sheet_to_device: Transform,
    bounds: Rect,
    prediction: &'a mut Prediction,
}

impl Walk<'_> {
    fn command(&mut self, command: &Command) {
        match command {
            Command::Group {
                commands,
                alpha,
                mask,
                ..
            } => {
                if mask.is_some() {
                    self.area(command, Flattened::OpacityMask);
                } else if *alpha < 1.0 {
                    self.area(command, Flattened::Opacity);
                } else {
                    for inner in commands {
                        self.command(inner);
                    }
                }
            }
            Command::Fill { paint, mask, .. } | Command::Stroke { paint, mask, .. } => {
                if mask.is_some() {
                    self.area(command, Flattened::OpacityMask);
                } else {
                    match paint {
                        Paint::Solid(colour) if colour.a < 1.0 => {
                            self.area(command, Flattened::Opacity);
                        }
                        Paint::Solid(_) => {}
                        // A shading is the package's gradient brush; a paint the reader does not
                        // yet write is counted as the worst case, a bitmap of its area.
                        _ => self.area(command, Flattened::Gradient),
                    }
                }
            }
            Command::Image {
                image, alpha, mask, ..
            } => {
                if mask.is_some() {
                    self.area(command, Flattened::OpacityMask);
                } else if *alpha < 1.0 {
                    self.area(command, Flattened::Opacity);
                } else {
                    match image {
                        ImageSource::Decoded(samples) => {
                            let width = u64::from(samples.width);
                            let height = u64::from(samples.height);
                            if let Some(rect) = self.rect(command) {
                                self.push(
                                    Flattened::Image,
                                    rect,
                                    width.saturating_mul(height),
                                    uncompressed(width, height),
                                );
                            }
                        }
                        // An image drawn at the device's own scale is its device area.
                        _ => self.area(command, Flattened::Image),
                    }
                }
            }
            // A shaped element is its object, as the oracle draws it.
            Command::Shaped { object, .. } => self.command(object),
            _ => self.area(command, Flattened::Other),
        }
    }

    /// The command's marked rectangle on the sheet, in points, clipped to the sheet and cell.
    fn rect(&self, command: &Command) -> Option<Rect> {
        let device = marked_bounds(command, self.to_device)?;
        let back = self.sheet_to_device.invert()?;
        let corners = Rect::from_corners(back.apply(device.min), back.apply(device.max));
        corners.intersection(self.bounds)
    }

    /// The command's device area at the printer's resolution, as a bitmap of `construct`.
    fn area(&mut self, command: &Command, construct: Flattened) {
        let Some(rect) = self.rect(command) else {
            return;
        };
        let side = |points: f32| {
            let pixels = (f64::from(points) * f64::from(self.scale)).ceil();
            if pixels.is_finite() && pixels > 0.0 {
                // Clamped to a u32's range first, so the conversion is exact.
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "clamped to 0..=u32::MAX just above"
                )]
                let whole = pixels.min(f64::from(u32::MAX)) as u32;
                u64::from(whole)
            } else {
                0
            }
        };
        let (width, height) = (side(rect.width()), side(rect.height()));
        self.push(
            construct,
            rect,
            width.saturating_mul(height),
            uncompressed(width, height),
        );
    }

    fn push(&mut self, construct: Flattened, rect: Rect, pixels: u64, bytes: u64) {
        self.prediction.flattenings.push(Flattening {
            sheet: self.sheet,
            construct,
            rect,
            pixels,
            bytes,
        });
    }
}
