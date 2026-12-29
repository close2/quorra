//! A picture's samples read as the file states them, and made fewer.
//!
//! The samples are taken before any colour is made of them (ISO 32000-2 §8.9.5.2), so what is
//! written back stands in the picture's own colour space, under its own `/Decode` and rendering
//! intent. `/Decode` is a straight line from sample to component, so the mean of the samples is the
//! sample of the mean, and averaging needs no conversion.

use pdf_model::image::{JpxSpace, filter_samples, jpx_samples};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, Stream};

use crate::optimize_images::lossless_chain;

/// Samples of eight bits a component, row by row from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Samples {
    /// How many columns.
    pub(super) width: usize,
    /// How many rows.
    pub(super) height: usize,
    /// How many components each sample has.
    pub(super) channels: usize,
    /// The components.
    pub(super) data: Vec<u8>,
}

/// The colour space a picture's samples are in, by what may be done with them.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Space {
    /// A sample is a colour, of so many components.
    Colour(usize),
    /// A sample is a place in a table (§8.6.6.3).
    Table {
        /// The space the table's colours are in.
        base: Object,
        /// How many components each has.
        channels: usize,
        /// The table.
        colours: Vec<u8>,
    },
    /// A sample is an amount of a named ink (§8.6.6.4, §8.6.6.5).
    Ink,
    /// Anything else.
    Other,
}

/// What a `/ColorSpace` entry comes to.
pub(super) fn space_of(document: &Document, stated: &Object) -> Space {
    let stated = document.resolve(stated);
    let device = |name: &[u8]| match name {
        b"DeviceGray" | b"CalGray" => Space::Colour(1),
        b"DeviceRGB" | b"CalRGB" => Space::Colour(3),
        b"DeviceCMYK" => Space::Colour(4),
        b"Separation" | b"DeviceN" => Space::Ink,
        _ => Space::Other,
    };
    if let Some(name) = stated.as_name() {
        return device(name.as_bytes());
    }
    let Some(parts) = stated.as_array() else {
        return Space::Other;
    };
    let part = |at: usize| parts.get(at).map(|part| document.resolve(part));
    let family = part(0);
    match family
        .as_ref()
        .and_then(Object::as_name)
        .map(Name::as_bytes)
    {
        // §8.6.5.5's `/N`: 1, 3 or 4.
        Some(b"ICCBased") => match part(1)
            .as_ref()
            .and_then(Object::as_stream)
            .and_then(|profile| document.integer_key(&profile.dict, "N"))
        {
            Some(1) => Space::Colour(1),
            Some(3) => Space::Colour(3),
            Some(4) => Space::Colour(4),
            _ => Space::Other,
        },
        Some(b"Indexed") => {
            let (Some(base), Some(table)) = (parts.get(1), part(3)) else {
                return Space::Other;
            };
            let colours = match &table {
                Object::String(bytes) => Some(bytes.to_vec()),
                Object::Stream(stream) => lossless_chain(document, &stream.dict, &stream.data),
                _ => None,
            };
            match (space_of(document, base), colours) {
                (Space::Colour(channels), Some(colours)) => Space::Table {
                    base: base.clone(),
                    channels,
                    colours,
                },
                (Space::Ink, _) => Space::Ink,
                _ => Space::Other,
            }
        }
        Some(name) => device(name),
        None => Space::Other,
    }
}

/// A picture's samples, with the colour space they are to be written in where that is not the one
/// the dictionary states.
///
/// # Errors
///
/// Why they cannot be had, as a person reads it.
pub(super) fn read(
    document: &Document,
    stream: &Stream,
) -> Result<(Samples, Option<Object>), String> {
    let unread = || "its samples cannot be read whole".to_owned();
    if stream.decryption_failed || document.is_external(stream) || stream.data.is_empty() {
        return Err(unread());
    }
    let dict = &stream.dict;
    let space = space_of(document, &document.get_key(dict, "ColorSpace"));
    let (width, height, components, coded) = match codec(document, dict).as_deref() {
        Some(b"JPXDecode") => return read_jpx(document, stream, &space),
        Some(b"DCTDecode" | b"DCT") => {
            let delivered = filter_samples(document, stream).map_err(|error| error.to_string())?;
            // §7.4.8 puts a JPEG's own size in its data; one that is not the dictionary's says
            // that one of the two is wrong, and the picture is left as it is.
            if Some(i64::from(delivered.width)) != document.integer_key(dict, "Width")
                || Some(i64::from(delivered.height)) != document.integer_key(dict, "Height")
                || delivered.shortfall.is_some()
            {
                return Err(unread());
            }
            (
                delivered.width,
                delivered.height,
                delivered.components,
                Coded::Bytes(delivered.data),
            )
        }
        Some(_) => return Err(unread()),
        None => {
            let side = |key: &str| {
                document
                    .integer_key(dict, key)
                    .and_then(|side| u32::try_from(side).ok())
                    .filter(|side| *side > 0)
            };
            let (Some(width), Some(height)) = (side("Width"), side("Height")) else {
                return Err(unread());
            };
            let components = match &space {
                Space::Colour(channels) => *channels,
                Space::Table { .. } => 1,
                Space::Ink | Space::Other => return Err(unread()),
            };
            let bits = document
                .integer_key(dict, "BitsPerComponent")
                .and_then(|bits| usize::try_from(bits).ok())
                .filter(|bits| matches!(bits, 2 | 4 | 8 | 16))
                .ok_or_else(unread)?;
            let data = lossless_chain(document, dict, &stream.data).ok_or_else(unread)?;
            (width, height, components, Coded::Packed { bits, data })
        }
    };
    let (width, height) = sides(width, height).ok_or_else(unread)?;
    let indices = matches!(space, Space::Table { .. });
    let data = coded
        .bytes(width, height, components, indices)
        .ok_or_else(unread)?;
    let samples = Samples {
        width,
        height,
        channels: components,
        data,
    };
    coloured(samples, space).ok_or_else(unread)
}

/// The samples of a mask of one bit a dot, as 0 and 255 whatever its `/Decode` makes of them.
pub(super) fn read_bits(document: &Document, mask: &Stream) -> Option<Samples> {
    if mask.decryption_failed || document.is_external(mask) || mask.data.is_empty() {
        return None;
    }
    let side = |key: &str| {
        document
            .integer_key(&mask.dict, key)
            .and_then(|side| usize::try_from(side).ok())
            .filter(|side| *side > 0)
    };
    let (width, height) = (side("Width")?, side("Height")?);
    let data = if codec(document, &mask.dict).is_none() {
        lossless_chain(document, &mask.dict, &mask.data)?
    } else {
        let delivered = filter_samples(document, mask).ok()?;
        if delivered.bits != 1 || delivered.shortfall.is_some() {
            return None;
        }
        delivered.data
    };
    let data = Coded::Packed { bits: 1, data }.bytes(width, height, 1, false)?;
    Some(Samples {
        width,
        height,
        channels: 1,
        data,
    })
}

/// The width and the height as counts.
fn sides(width: u32, height: u32) -> Option<(usize, usize)> {
    Some((usize::try_from(width).ok()?, usize::try_from(height).ok()?))
}

/// The last filter of a picture's chain where it is an image codec (§7.4.1), or something this
/// module reads no further than.
pub(super) fn codec(document: &Document, dict: &Dictionary) -> Option<Vec<u8>> {
    let stated = document.get_key(dict, "Filter");
    let last = match &stated {
        Object::Array(filters) => document.resolve(filters.last()?),
        other => other.clone(),
    };
    last.as_name()
        .map(|name| name.as_bytes().to_vec())
        .filter(|name| pdf_syntax::filter::is_image_codec(name))
}

/// A JPEG 2000 picture's samples (§7.4.9), whose colour space may be stated in its own data.
fn read_jpx(
    document: &Document,
    stream: &Stream,
    space: &Space,
) -> Result<(Samples, Option<Object>), String> {
    let unread = || "its samples cannot be read whole".to_owned();
    let wrapped = document
        .get_key(&stream.dict, "Filter")
        .as_array()
        .is_some_and(|filters| filters.len() > 1);
    if wrapped {
        return Err(unread());
    }
    let read = jpx_samples(
        document,
        &stream.dict,
        &Dictionary::new(),
        (&stream.data, pdf_model::image::ORDINARY_JPX_SAMPLES),
    )
    .map_err(|error| error.to_string())?;
    if read.opacity.is_some() || read.premultiplied {
        return Err("it carries what covers it inside its own data".to_owned());
    }
    let named = |name: &'static [u8]| Some(Object::Name(Name::new(name)));
    let (space, own) = match &read.space {
        JpxSpace::Stated => (space.clone(), None),
        JpxSpace::Gray => (Space::Colour(1), named(b"DeviceGray")),
        JpxSpace::Rgb => (Space::Colour(3), named(b"DeviceRGB")),
        JpxSpace::Cmyk => (Space::Colour(4), named(b"DeviceCMYK")),
        JpxSpace::Icc(_) | JpxSpace::Lab { .. } => {
            return Err("its colours are described inside its own data".to_owned());
        }
    };
    let bits = usize::from(read.precision);
    if read.depths.iter().any(|depth| *depth != read.precision) {
        return Err("its colours have depths that differ".to_owned());
    }
    let (width, height) = sides(read.width, read.height).ok_or_else(unread)?;
    let indices = matches!(space, Space::Table { .. });
    let data = match bits {
        8 => read.colour,
        0..8 if indices => read.colour,
        0..8 => {
            let most = (1u32 << bits).saturating_sub(1).max(1);
            read.colour
                .iter()
                .map(|value| eighth(u32::from(*value), most))
                .collect()
        }
        9..=16 if !indices => {
            let most = (1u32 << bits).saturating_sub(1);
            read.colour
                .as_chunks::<2>()
                .0
                .iter()
                .map(|value| eighth(u32::from(u16::from_be_bytes(*value)), most))
                .collect()
        }
        _ => return Err(unread()),
    };
    let samples = Samples {
        width,
        height,
        channels: read.components,
        data,
    };
    let (samples, base) = coloured(samples, space).ok_or_else(unread)?;
    Ok((samples, base.or(own)))
}

/// A value of at most `most` as one of at most 255, rounded.
fn eighth(value: u32, most: u32) -> u8 {
    let scaled = value
        .saturating_mul(255)
        .saturating_add(most / 2)
        .checked_div(most)
        .unwrap_or(0);
    u8::try_from(scaled).unwrap_or(u8::MAX)
}

/// Samples as a filter delivered them.
enum Coded {
    /// One byte a component.
    Bytes(Vec<u8>),
    /// §8.9.5.2's packing: rows filled to a whole byte.
    Packed {
        /// How many bits a component has.
        bits: usize,
        /// The rows.
        data: Vec<u8>,
    },
}

impl Coded {
    /// One byte a component: a component brought to eight bits, or an index as it is. `None` where
    /// there are fewer than the grid asks, or an index is wider than a byte.
    fn bytes(
        self,
        width: usize,
        height: usize,
        components: usize,
        indices: bool,
    ) -> Option<Vec<u8>> {
        let across = width.checked_mul(components)?;
        let wanted = across.checked_mul(height)?;
        let (bits, mut data) = match self {
            Self::Bytes(data) | Self::Packed { bits: 8, data } => (8, data),
            Self::Packed { bits, data } => (bits, data),
        };
        if bits == 8 {
            if data.len() < wanted {
                return None;
            }
            data.truncate(wanted);
            return Some(data);
        }
        let stride = across.checked_mul(bits)?.div_ceil(8);
        let rows = data.get(..stride.checked_mul(height)?)?;
        let mut out = Vec::with_capacity(wanted);
        if bits == 16 {
            if indices {
                return None;
            }
            out.extend(
                rows.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|value| eighth(u32::from(u16::from_be_bytes(*value)), 0xFFFF)),
            );
            return Some(out);
        }
        let most = (1u8 << bits).wrapping_sub(1);
        let each = 8usize.checked_div(bits)?;
        for row in rows.chunks_exact(stride) {
            out.extend(
                row.iter()
                    .flat_map(|byte| {
                        (0..each).rev().map(move |place| {
                            let value = (byte >> place.saturating_mul(bits)) & most;
                            if indices {
                                value
                            } else {
                                eighth(u32::from(value), u32::from(most))
                            }
                        })
                    })
                    .take(across),
            );
        }
        Some(out)
    }
}

/// The samples as colours: a table's indices looked up, and then the space they are in.
fn coloured(samples: Samples, space: Space) -> Option<(Samples, Option<Object>)> {
    match space {
        Space::Colour(channels) => (channels == samples.channels).then_some((samples, None)),
        Space::Table {
            base,
            channels,
            colours,
        } => {
            if samples.channels != 1 || colours.len() < channels {
                return None;
            }
            let entries: Vec<&[u8]> = colours.chunks_exact(channels).collect();
            // §8.6.6.3: an index past the table is the table's last.
            let last = *entries.last()?;
            let mut data = Vec::with_capacity(samples.data.len().checked_mul(channels)?);
            for index in &samples.data {
                data.extend_from_slice(entries.get(usize::from(*index)).unwrap_or(&last));
            }
            Some((
                Samples {
                    channels,
                    data,
                    ..samples
                },
                Some(base),
            ))
        }
        Space::Ink | Space::Other => None,
    }
}

/// How much of each dot is seen, on a grid of its own (§8.9.6.3, §11.6.5.2).
pub(super) struct Cover<'a> {
    /// The grid.
    pub(super) grid: &'a Samples,
    /// Whether 0 is what is seen, as a stencil mask and a `/Decode` of `[1 0]` have it.
    pub(super) reversed: bool,
}

impl Cover<'_> {
    /// How much of the sample at `across` of `width` and `down` of `height` is seen, of 255.
    fn at(&self, (across, width): (usize, usize), (down, height): (usize, usize)) -> u64 {
        // The middle of the sample, on the mask's grid: both cover the same unit square.
        let place = |at: usize, of: usize, grid: usize| {
            at.saturating_mul(2)
                .saturating_add(1)
                .saturating_mul(grid)
                .checked_div(of.saturating_mul(2))
                .unwrap_or(0)
        };
        let column = place(across, width, self.grid.width);
        let row = place(down, height, self.grid.height);
        let seen = self
            .grid
            .data
            .get(row.saturating_mul(self.grid.width).saturating_add(column))
            .copied()
            .unwrap_or(u8::MAX);
        u64::from(if self.reversed { !seen } else { seen })
    }
}

impl Samples {
    /// The samples on a grid of `width` by `height`, no larger than their own: each new sample is
    /// the mean of the part of the picture it lies on.
    ///
    /// Under a `cover` each old sample counts by how much of it is seen. What a mask hides has a
    /// colour too, black or white as a rule, and a plain mean would draw it along every edge.
    pub(super) fn fewer(&self, width: usize, height: usize, cover: Option<&Cover<'_>>) -> Self {
        let width = width.clamp(1, self.width.max(1));
        let height = height.clamp(1, self.height.max(1));
        let columns = shares(self.width, width);
        let rows = shares(self.height, height);
        let stride = self.width.saturating_mul(self.channels);
        let across = width.saturating_mul(self.channels);
        let mut data = Vec::with_capacity(across.saturating_mul(height));
        let mut held: Option<(usize, Sums)> = None;
        for parts in &rows {
            let mut total = Sums::of(width, self.channels);
            for (row, share) in parts.each() {
                let sums = match held.take() {
                    Some((at, sums)) if at == row => sums,
                    _ => {
                        let from = row.saturating_mul(stride);
                        // not a repair: the grid was checked against the data when it was read.
                        let line = self
                            .data
                            .get(from..from.saturating_add(stride))
                            .unwrap_or_default();
                        self.sums(line, row, &columns, cover)
                    }
                };
                total.add(&sums, share);
                held = Some((row, sums));
            }
            total.means(self.channels, &mut data);
        }
        Self {
            width,
            height,
            channels: self.channels,
            data,
        }
    }

    /// One row of samples added up into the new columns.
    fn sums(&self, line: &[u8], row: usize, columns: &[Shares], cover: Option<&Cover<'_>>) -> Sums {
        let mut sums = Sums::of(columns.len(), self.channels);
        sums.area = u64::try_from(self.width).unwrap_or(u64::MAX);
        let pixels = columns
            .iter()
            .zip(sums.seen.chunks_exact_mut(self.channels.max(1)))
            .zip(sums.plain.chunks_exact_mut(self.channels.max(1)))
            .zip(&mut sums.weight);
        for (((parts, seen), plain), weight) in pixels {
            for (column, share) in parts.each() {
                let from = column.saturating_mul(self.channels);
                let Some(sample) = line.get(from..from.saturating_add(self.channels)) else {
                    continue;
                };
                let counts = cover.map_or(255, |cover| {
                    cover.at((column, self.width), (row, self.height))
                });
                let counted = share.saturating_mul(counts);
                *weight = weight.saturating_add(counted);
                for ((value, seen), plain) in sample.iter().zip(&mut *seen).zip(&mut *plain) {
                    let value = u64::from(*value);
                    *seen = seen.saturating_add(value.saturating_mul(counted));
                    *plain = plain.saturating_add(value.saturating_mul(share));
                }
            }
        }
        sums
    }
}

/// Sums over a row of new samples. The largest is the picture's area times 255 twice, which is
/// under 2^63 for any picture that fits in memory.
struct Sums {
    /// Each component, counted by how much of it is seen.
    seen: Vec<u64>,
    /// Each component, counted alike, for a new sample of which nothing is seen.
    plain: Vec<u64>,
    /// How much is seen of each new sample.
    weight: Vec<u64>,
    /// How much of the picture each new sample lies on.
    area: u64,
}

impl Sums {
    /// Nothing yet, for so many samples.
    fn of(samples: usize, channels: usize) -> Self {
        let values = samples.saturating_mul(channels);
        Self {
            seen: vec![0; values],
            plain: vec![0; values],
            weight: vec![0; samples],
            area: 0,
        }
    }

    /// Adds `share` parts of a row.
    fn add(&mut self, row: &Self, share: u64) {
        let pairs = [
            (&mut self.seen, &row.seen),
            (&mut self.plain, &row.plain),
            (&mut self.weight, &row.weight),
        ];
        for (total, row) in pairs {
            for (total, value) in total.iter_mut().zip(row) {
                *total = total.saturating_add(value.saturating_mul(share));
            }
        }
        self.area = self.area.saturating_add(row.area.saturating_mul(share));
    }

    /// The means, rounded.
    fn means(&self, channels: usize, out: &mut Vec<u8>) {
        let mean = |sum: u64, of: u64| {
            let mean = sum
                .saturating_add(of / 2)
                .checked_div(of)
                .unwrap_or_default();
            u8::try_from(mean).unwrap_or(u8::MAX)
        };
        let samples = self
            .seen
            .chunks_exact(channels.max(1))
            .zip(self.plain.chunks_exact(channels.max(1)))
            .zip(&self.weight);
        for ((seen, plain), weight) in samples {
            if *weight == 0 {
                out.extend(plain.iter().map(|sum| mean(*sum, self.area)));
            } else {
                out.extend(seen.iter().map(|sum| mean(*sum, *weight)));
            }
        }
    }
}

/// The old samples one new one lies on.
struct Shares {
    /// The first of them.
    first: usize,
    /// How much of the new sample each is, from the first on.
    parts: Vec<u64>,
}

impl Shares {
    /// Each old sample, with its share.
    fn each(&self) -> impl Iterator<Item = (usize, u64)> + '_ {
        (self.first..).zip(self.parts.iter().copied())
    }
}

/// For each of `new` samples along an axis, the `old` ones it lies on.
///
/// Counted in parts of which an old sample has `new` and a new one `old`, so that every share is a
/// whole number and the shares of one new sample add up to `old`.
fn shares(old: usize, new: usize) -> Vec<Shares> {
    (0..new)
        .map(|at| {
            let start = at.saturating_mul(old);
            let end = start.saturating_add(old);
            let first = start.checked_div(new).unwrap_or(0);
            let parts = (first..end.div_ceil(new.max(1)))
                .map(|sample| {
                    let from = sample.saturating_mul(new).max(start);
                    let to = sample.saturating_add(1).saturating_mul(new).min(end);
                    u64::try_from(to.saturating_sub(from)).unwrap_or(u64::MAX)
                })
                .collect();
            Shares { first, parts }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Cover, Samples, eighth};

    /// A picture of one component.
    fn grey(width: usize, data: &[u8]) -> Samples {
        Samples {
            width,
            height: data.len().checked_div(width).expect("a width"),
            channels: 1,
            data: data.to_vec(),
        }
    }

    /// ISO 32000-2 §8.9.5.1 draws both grids into the same unit square, so a new sample lies on the
    /// old ones its part of the square covers: of three columns made two, the first new one lies on
    /// all of the first and half of the second, (2 × 0 + 90) / 3 = 30, and the second mirrors it.
    #[test]
    fn a_new_sample_is_the_mean_of_what_it_lies_on() {
        let made = grey(3, &[0, 90, 240]).fewer(2, 1, None);
        assert_eq!((made.width, made.height), (2, 1));
        assert_eq!(made.data, [30, 190]);
        assert_eq!(grey(2, &[0, 100, 100, 200]).fewer(1, 1, None).data, [100]);
    }

    /// No sample is invented: asked for more than there are, a picture stays as it is.
    #[test]
    fn a_picture_is_never_made_larger() {
        let picture = grey(2, &[1, 2, 3, 4]);
        assert_eq!(picture.fewer(9, 9, None), picture);
    }

    /// What a mask hides does not colour the edge: the hidden black beside a seen 200 leaves 200,
    /// and where nothing is seen the plain mean stands.
    #[test]
    fn what_is_hidden_is_not_drawn_into_the_edge() {
        let picture = grey(4, &[0, 200, 10, 30]);
        let mask = grey(4, &[0, 255, 0, 0]);
        let cover = Cover {
            grid: &mask,
            reversed: false,
        };
        assert_eq!(picture.fewer(2, 1, Some(&cover)).data, [200, 20]);
        let reversed = Cover {
            grid: &mask,
            reversed: true,
        };
        assert_eq!(picture.fewer(2, 1, Some(&reversed)).data, [0, 20]);
    }

    /// §8.9.5.2's default `/Decode` maps the least and the greatest sample of any depth to the same
    /// two ends, so they stay the ends.
    #[test]
    fn a_depth_is_brought_to_eight_bits_end_to_end() {
        assert_eq!([eighth(0, 3), eighth(1, 3), eighth(3, 3)], [0, 85, 255]);
        assert_eq!([eighth(0xFFFF, 0xFFFF), eighth(0x8000, 0xFFFF)], [255, 128]);
    }
}
