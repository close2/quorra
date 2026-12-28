//! A picture's large samples written as many small ones where a region covers a part of them
//! (ISO 32000-2 §8.9.5, §12.5.6.23, ADR 10680).
//!
//! §12.5.6.23 has "that portion of the image data" destroyed that lies under the region. A sample is one
//! value for its whole area, so a region that covers a corner of it takes all of it
//! ([`super::cleared_cells`]). Where a sample is about a point wide nobody sees the difference. A
//! page's background may be one sample, though, and a mark on one word would take the whole of it.
//!
//! A sample that reaches further than [`MARGIN`] past the region is therefore written as several of
//! the same value, and those clear of the region keep it. The picture is the same picture: each new
//! sample paints a part of the area the old one painted, in its colour (§8.9.5.2). It is written so for
//! the page that is redacted, and only its `/Width` and `/Height` say so.

use pdf_render::Transform;

use super::{ImageClear, ImageLayout, Source, covered_cells, row_stride, set_sample};

/// The bytes that a picture of `layout` is written with before they are compressed, for the walk's bound.
pub(super) fn written_bytes(layout: ImageLayout) -> u64 {
    let bytes = row_stride(layout).and_then(|stride| stride.checked_mul(layout.height));
    bytes
        .and_then(|bytes| u64::try_from(bytes).ok())
        .unwrap_or(u64::MAX)
}

/// How far, in points, a cleared sample may reach past the region: a little less than the stroke of a
/// capital letter in a headline.
const MARGIN: f64 = 2.0;

/// The most samples a picture is written with because its samples were cut. Past it they are cut into
/// fewer and larger ones. A page of A4 in squares of [`MARGIN`] a side has an eighth of it.
const MAX_WRITTEN: usize = 1 << 20;

/// Into how many columns and rows each sample of a picture is cut.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Split {
    columns: usize,
    rows: usize,
}

impl Split {
    /// Every sample as it is.
    pub(super) const NONE: Self = Self {
        columns: 1,
        rows: 1,
    };

    /// The grid that a picture of `layout` has when it is cut.
    pub(super) const fn of(self, layout: ImageLayout) -> ImageLayout {
        ImageLayout {
            width: layout.width.saturating_mul(self.columns),
            height: layout.height.saturating_mul(self.rows),
            ..layout
        }
    }

    /// The finer of two in each direction.
    fn with(self, other: Self) -> Self {
        Self {
            columns: self.columns.max(other.columns),
            rows: self.rows.max(other.rows),
        }
    }

    /// The finest that any of `clears` asks for, which are of one picture.
    pub(super) fn of_all(clears: &[ImageClear]) -> Self {
        clears
            .iter()
            .fold(Self::NONE, |split, clear| split.with(clear.split))
    }

    /// `samples`, a picture of `layout`, on the cut grid; `None` where that grid has no length.
    pub(super) fn cut(self, samples: &[u8], layout: ImageLayout) -> Option<Vec<u8>> {
        let to = self.of(layout);
        let stride = row_stride(to)?;
        let mut out = Vec::with_capacity(stride.checked_mul(to.height)?);
        for row in samples
            .chunks(row_stride(layout)?.max(1))
            .take(layout.height)
        {
            let mut line = vec![0u8; stride];
            for column in 0..layout.width {
                let values = sample(row, layout, column);
                let first = column.saturating_mul(self.columns);
                for at in first..first.saturating_add(self.columns) {
                    set_sample(&mut line, stride, to, (0, at), &values);
                }
            }
            for _ in 0..self.rows {
                out.extend_from_slice(&line);
            }
        }
        Some(out)
    }
}

/// The components of one sample of a row, each `layout.bits` wide, the first bit the highest
/// (§8.9.5.2).
fn sample(row: &[u8], layout: ImageLayout, column: usize) -> Vec<u32> {
    let first = column
        .saturating_mul(layout.components)
        .saturating_mul(layout.bits);
    let bit = |at: usize| {
        let byte = row.get(at / 8).copied().unwrap_or(0);
        u32::from(byte & (0x80u8 >> (at % 8)) != 0)
    };
    (0..layout.components)
        .map(|component| {
            let first = first.saturating_add(component.saturating_mul(layout.bits));
            (first..first.saturating_add(layout.bits))
                .fold(0u32, |value, at| (value << 1) | bit(at))
        })
        .collect()
}

/// Whether a picture of `layout` is plain ([`is_plain`]) whatever its samples are, or is not; `None` where
/// they decide.
pub(super) const fn is_plain_by_size(layout: ImageLayout) -> Option<bool> {
    /// The most samples that draw nothing a reader knows.
    const FEW: usize = 16;
    /// The most samples looked at. A larger picture is taken to show something.
    const MANY: usize = 1 << 16;
    match layout.width.saturating_mul(layout.height) {
        0..=FEW => Some(true),
        count if count > MANY => Some(false),
        _ => None,
    }
}

/// Whether the picture `samples` shows no more than its own place: it is of a few samples, or of one
/// value all over.
pub(super) fn is_plain(samples: &[u8], layout: ImageLayout) -> bool {
    if let Some(answer) = is_plain_by_size(layout) {
        return answer;
    }
    let Some(stride) = row_stride(layout) else {
        return false;
    };
    let first = sample(samples, layout, 0);
    samples
        .chunks(stride.max(1))
        .take(layout.height)
        .all(|row| (0..layout.width).all(|column| sample(row, layout, column) == first))
}

/// The sides of one sample on the page, along its row and down its column.
fn sides(layout: ImageLayout, ctm: Transform) -> [[f64; 2]; 2] {
    let count = |samples: usize| f64::from(u32::try_from(samples).unwrap_or(u32::MAX)).max(1.0);
    [
        [ctm.a, ctm.b].map(|side| f64::from(side) / count(layout.width)),
        [ctm.c, ctm.d].map(|side| -f64::from(side) / count(layout.height)),
    ]
}

/// Whether samples that a region covers reach further than [`MARGIN`] past it, so that cutting them
/// would save something: along their rows, and down their columns.
pub(super) fn overshoot(
    layout: ImageLayout,
    (ctm, regions): (Transform, &[[f32; 4]]),
) -> [bool; 2] {
    // Of what a division rounds.
    const ROUNDING: f64 = 1.001;
    let sides = sides(layout, ctm);
    let is_long = sides.map(|side| side[0].hypot(side[1]) > MARGIN * ROUNDING);
    let mut out = [false; 2];
    if is_long == [false; 2] {
        return out;
    }
    let corner = [(ctm.c, ctm.e), (ctm.d, ctm.f)].map(|(side, at)| f64::from(side) + f64::from(at));
    let index = |at: usize| f64::from(u32::try_from(at).unwrap_or(u32::MAX));
    for region in regions {
        covered_cells(
            layout,
            (ctm, std::slice::from_ref(region)),
            |row, column| {
                let past = [0usize, 1].map(|axis| {
                    let [across, down] =
                        sides.map(|side| if axis == 0 { side[0] } else { side[1] });
                    let origin = if axis == 0 { corner[0] } else { corner[1] };
                    let start = across.mul_add(index(column), down.mul_add(index(row), origin));
                    let low = start + across.min(0.0) + down.min(0.0);
                    let high = start + across.max(0.0) + down.max(0.0);
                    let (from, to) = if axis == 0 {
                        (region[0], region[2])
                    } else {
                        (region[1], region[3])
                    };
                    low < f64::from(from) - MARGIN || high > f64::from(to) + MARGIN
                });
                for ((side, long), out) in sides.iter().zip(is_long).zip(&mut out) {
                    let helps = (past[0] && side[0] != 0.0) || (past[1] && side[1] != 0.0);
                    *out |= long && helps;
                }
                // Asked until both answers are yes.
                out != is_long
            },
        );
    }
    out
}

/// How a picture of `layout` is cut at one placement, so that what the region takes reaches no further
/// than [`MARGIN`] past it.
pub(super) fn split_for(layout: ImageLayout, place: (Transform, &[[f32; 4]])) -> Split {
    let needed = overshoot(layout, place);
    let lengths = sides(layout, place.0).map(|side| side[0].hypot(side[1]));
    if needed == [false; 2] || !lengths.iter().all(|length| length.is_finite()) {
        return Split::NONE;
    }
    let samples = layout.width.saturating_mul(layout.height);
    let mut margin = MARGIN;
    loop {
        let [columns, rows] = [0usize, 1].map(|axis| {
            let (length, needed) = if axis == 0 {
                (lengths[0], needed[0])
            } else {
                (lengths[1], needed[1])
            };
            if needed { pieces(length / margin) } else { 1 }
        });
        let written = samples.saturating_mul(columns).saturating_mul(rows);
        if written <= MAX_WRITTEN {
            return Split { columns, rows };
        }
        if columns == 1 && rows == 1 {
            return Split::NONE;
        }
        margin *= 2.0;
    }
}

/// `parts` rounded up to a whole number, from 1 to [`MAX_WRITTEN`].
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "the value is clamped into 1..=MAX_WRITTEN, which both types hold, before the cast"
)]
fn pieces(parts: f64) -> usize {
    parts.ceil().clamp(1.0, MAX_WRITTEN as f64) as usize
}

impl ImageClear {
    /// The grid the picture is written on.
    pub(super) const fn written(&self) -> ImageLayout {
        self.split.of(self.layout)
    }

    /// Whether the samples go back as JPEG 2000, whose codestream states its own size and the values'
    /// depth and sign with it, so that they are not cut. Nor is a mask of such a picture: with a
    /// `/Matte` the two have one size (§11.6.5.2).
    pub(super) fn is_jpx(&self) -> bool {
        matches!(&self.source, Source::Own(decoded) if decoded.own.written_as_jpx())
    }

    /// Cuts the picture's samples as this placement asks, and answers whether what goes reaches further
    /// past the region all the same. One that `is_fixed` keeps its grid ([`Self::is_jpx`]).
    pub(super) fn cut_samples(&mut self, is_fixed: bool) -> bool {
        let place = (self.ctm, &self.regions[..]);
        self.split = if is_fixed {
            Split::NONE
        } else {
            split_for(self.layout, place)
        };
        overshoot(self.written(), place) != [false; 2]
    }
}

#[cfg(test)]
mod tests {
    use super::{ImageLayout, MAX_WRITTEN, Split, covered_cells, is_plain, split_for};
    use pdf_render::Transform;

    const fn layout(width: usize, height: usize, bits: usize) -> ImageLayout {
        ImageLayout {
            width,
            height,
            components: 1,
            bits,
        }
    }

    /// The bytes charged for a cut picture are those it is written with, whatever its depth and its
    /// components (ADR 10701).
    #[test]
    fn a_cut_picture_is_charged_by_what_is_written() {
        let whole = Transform::new(2048.0, 0.0, 0.0, 2048.0, 0.0, 0.0);
        let deep = ImageLayout {
            components: 32,
            ..layout(1, 1, 16)
        };
        for layout in [layout(1, 1, 1), layout(1, 1, 8), deep] {
            let split = split_for(layout, (whole, &[[10.0, 10.0, 20.0, 20.0]]));
            let bytes = vec![0; layout.components * layout.bits.div_ceil(8)];
            let cut = split.cut(&bytes, layout).map_or(0, |cut| cut.len());
            assert!(cut > 1 << 16);
            assert_eq!(super::written_bytes(split.of(layout)), cut as u64);
        }
    }

    /// Each sample is written as many, whatever its depth, and each row fills its last byte.
    #[test]
    fn a_sample_is_written_as_many_of_its_value() {
        let split = Split {
            columns: 3,
            rows: 2,
        };
        // 1 0 1, then 0 1 1, one bit each.
        let cut = split.cut(&[0b1010_0000, 0b0110_0000], layout(3, 2, 1));
        let wide = [0b1110_0011, 0b1000_0000];
        let low = [0b0001_1111, 0b1000_0000];
        assert_eq!(cut, Some([wide, wide, low, low].concat()));
        let cut = split.cut(&[0x12, 0x34], layout(1, 1, 16));
        assert_eq!(cut, Some([0x12, 0x34].repeat(6)));
        // 1 2 3, then 3 0 1, two bits each; and 5 A, then C 3, four bits each.
        let cut = split.cut(&[0b0110_1100, 0b1100_0100], layout(3, 2, 2));
        let high = [0b0101_0110, 0b1010_1111, 0b1100_0000];
        let low = [0b1111_1100, 0b0000_0101, 0b0100_0000];
        assert_eq!(cut, Some([high, high, low, low].concat()));
        let cut = split.cut(&[0x5A, 0xC3], layout(2, 2, 4));
        let (high, low) = ([0x55, 0x5A, 0xAA], [0xCC, 0xC3, 0x33]);
        assert_eq!(cut, Some([high, high, low, low].concat()));
    }

    /// A region that ends where the samples end asks for nothing, nor do samples of a photograph; a
    /// region inside a large one asks for pieces of two points, along the sides it stops short of.
    #[test]
    fn only_a_sample_the_region_stops_short_in_is_cut() {
        let whole = Transform::new(200.0, 0.0, 0.0, 200.0, 0.0, 0.0);
        let of = |layout, region: [f32; 4]| split_for(layout, (whole, &[region]));
        assert_eq!(of(layout(4, 4, 8), [50.0, 50.0, 100.0, 100.0]), Split::NONE);
        assert_eq!(of(layout(200, 200, 8), [9.5, 9.5, 20.5, 20.5]), Split::NONE);
        let both = Split {
            columns: 100,
            rows: 100,
        };
        assert_eq!(of(layout(1, 1, 8), [10.0, 10.0, 20.0, 20.0]), both);
        let down = Split {
            columns: 1,
            rows: 100,
        };
        assert_eq!(of(layout(1, 1, 8), [0.0, 10.0, 200.0, 20.0]), down);
        // A place as large as a building's is cut into no more than the bound.
        let huge = Transform::new(1e6, 0.0, 0.0, 1e6, 0.0, 0.0);
        let split = split_for(layout(1, 1, 8), (huge, &[[10.0, 10.0, 20.0, 20.0]]));
        let written = split.of(layout(1, 1, 8));
        assert!(
            split != Split::NONE && written.width.saturating_mul(written.height) <= MAX_WRITTEN
        );
    }

    /// Whether a picture lost anything is answered by the first sample that did.
    #[test]
    fn the_search_for_a_covered_sample_ends_at_the_first() {
        let whole = Transform::new(200.0, 0.0, 0.0, 200.0, 0.0, 0.0);
        let mut asked = 0usize;
        let regions = [[0.0, 0.0, 200.0, 200.0]];
        covered_cells(layout(100, 100, 8), (whole, &regions), |_, _| {
            asked = asked.saturating_add(1);
            false
        });
        assert_eq!(asked, 1);
    }

    /// A picture is plain where it has no drawing of its own.
    #[test]
    fn a_picture_of_one_value_is_plain() {
        assert!(is_plain(&[1, 2, 3, 4], layout(4, 1, 8)));
        assert!(is_plain(&[7; 64], layout(8, 8, 8)));
        assert!(!is_plain(&[[7; 32], [8; 32]].concat(), layout(8, 8, 8)));
    }
}
