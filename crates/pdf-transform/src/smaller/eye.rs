//! What a page looks like, and whether it looks the same as before (ADR 11141 point 4).

use pdf_model::Page;
use pdf_model::content::{FontCache, Interpretation, interpret_with_fonts};
use pdf_model::view::ViewState;
use pdf_render::{Medium, Raster, Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

use super::MOST_DIFFERENCE;
use crate::Budget;

/// The most dots a page is drawn in to be looked at more finely: four times as many on each side as
/// 200 an inch are on a sheet of A4, and 256 MiB.
const FINEST: u64 = 1 << 26;

/// Draws the pages of one document, all at one resolution.
pub(super) struct Eye<'a> {
    /// The document.
    document: &'a Document,
    /// Dots an inch.
    dots: u16,
    /// The ceilings.
    budget: &'a Budget,
    /// The state a page is drawn in: the document's own.
    view: ViewState,
    /// The fonts, read once.
    fonts: FontCache,
}

impl<'a> Eye<'a> {
    /// On `document`, at `dots` an inch.
    pub(super) fn on(document: &'a Document, dots: u16, budget: &'a Budget) -> Self {
        Self {
            document,
            dots,
            budget,
            view: budget.view_for(&ViewState::of(document)).into_owned(),
            fonts: FontCache::new(),
        }
    }

    /// Dots an inch.
    pub(super) const fn dots(&self) -> u16 {
        self.dots
    }

    /// A page read.
    pub(super) fn read(&self, page: &Page) -> Interpretation {
        interpret_with_fonts(self.document, page, &self.view, &self.fonts)
    }

    /// A page drawn: the dots, where the page lies on them, and the first thing this reader could
    /// not draw.
    pub(super) fn look(
        &self,
        page: &Page,
        medium: Medium,
    ) -> Result<(Raster, TargetSpec, Option<String>), String> {
        let read = self.read(page);
        if let Some(refusal) = read.past_form_entry_allowance() {
            return Err(refusal.to_string());
        }
        let missing = read.unsupported.first().map(crate::describe);
        let scale = f32::from(self.dots) / 72.0;
        let (raster, target) = drawn(&read, scale, self.budget.max_pixels, medium)?;
        Ok((raster, target, missing))
    }

    /// A page whose every dot is the mean of `times` by `times` finer ones, or `None` where that is
    /// more dots than are drawn for this.
    ///
    /// The rasterizer asks of a dot how much of it a shape covers at a few heights only, so a
    /// shape thinner than the way between two of them is seen or not seen as a whole, and one that
    /// moved by a thousandth of a dot may change a quarter of it. The mean of finer dots has more
    /// heights, and is nearer to what the page states.
    pub(super) fn look_finely(&self, page: &Page, times: u8) -> Option<Raster> {
        let scale = f32::from(self.dots) / 72.0 * f32::from(times);
        let most = FINEST.min(self.budget.max_pixels);
        let (raster, _) = drawn(&self.read(page), scale, most, Medium::PAGE_ONLY).ok()?;
        Some(mean(&raster, usize::from(times)))
    }
}

/// What an interpretation looks like at so many dots a point.
fn drawn(
    read: &Interpretation,
    scale: f32,
    most: u64,
    medium: Medium,
) -> Result<(Raster, TargetSpec), String> {
    let target =
        TargetSpec::for_page(&read.display_list, scale, most).map_err(|error| error.to_string())?;
    // As many strips as a file is drawn in: what is written is no function of the machine
    // (ADR 1769), and a confined worker may not ask for the machine's (ADR 0847).
    let raster = CpuRasterizer::new()
        .with_strips(render_cpu::MAX_STRIPS)
        .with_medium(medium)
        .rasterize(&read.display_list, target)
        .map_err(|error| error.to_string())?;
    Ok((raster, target))
}

/// The means of the squares of `times` by `times` dots; at the right and lower edge, of what there
/// is of one.
fn mean(raster: &Raster, times: usize) -> Raster {
    let side = |side: u32| usize::try_from(side).unwrap_or(usize::MAX);
    let columns = side(raster.width).div_ceil(times.max(1));
    let rows = side(raster.height).div_ceil(times.max(1));
    let mut data = Vec::with_capacity(columns.saturating_mul(rows).saturating_mul(4));
    let row_bytes = side(raster.width).saturating_mul(4).max(1);
    let mut sums = vec![[0u32; 5]; columns];
    for band in raster.data.chunks(row_bytes.saturating_mul(times.max(1))) {
        sums.fill([0; 5]);
        for row in band.chunks(row_bytes) {
            let squares = row.as_chunks::<4>().0.chunks(times.max(1));
            for (sum, dots) in sums.iter_mut().zip(squares) {
                for [red, green, blue, alpha] in dots {
                    let dot = [red, green, blue, alpha].map(|part| u32::from(*part));
                    for (sum, part) in sum.iter_mut().zip(dot.into_iter().chain([1])) {
                        *sum = sum.saturating_add(part);
                    }
                }
            }
        }
        for [parts @ .., count] in &sums {
            data.extend(parts.map(|part| {
                let mean = part.saturating_add(count / 2).checked_div(*count);
                mean.and_then(|mean| u8::try_from(mean).ok())
                    .unwrap_or(u8::MAX)
            }));
        }
    }
    Raster {
        width: u32::try_from(columns).unwrap_or(u32::MAX),
        height: u32::try_from(rows).unwrap_or(u32::MAX),
        format: raster.format,
        data,
    }
}

/// How many dots look different in two rasters; `None` where they have not the same size.
pub(super) fn different(before: &Raster, after: &Raster) -> Option<usize> {
    let differs = |one: &[u8; 4], other: &[u8; 4]| {
        one.iter()
            .zip(other)
            .any(|(one, other)| one.abs_diff(*other) > MOST_DIFFERENCE)
    };
    let (before, after) = (&before.data, &after.data);
    (before.len() == after.len()).then(|| {
        before
            .as_chunks::<4>()
            .0
            .iter()
            .zip(after.as_chunks::<4>().0)
            .filter(|(before, after)| differs(before, after))
            .count()
    })
}
