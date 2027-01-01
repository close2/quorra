//! Drawn dots packed as an image (ISO 32000-2 §8.9.5), with nothing lost.
//!
//! Three spaces are tried in the order of how little they take: `DeviceGray` where every dot is a
//! grey, an `Indexed` space (§8.6.6.3) where there are at most 256 colours, `DeviceRGB` otherwise.
//! The samples are compressed with a predictor a row and without one, and the smaller is kept: a
//! drawing of few flat colours is smaller without, a shaded one with.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_render::Raster;
use pdf_syntax::object::{Dictionary, Name, Object, Stream};
use pdf_syntax::serialize::flate_encode;

/// The part of a raster a picture is made of, in whole dots from the top left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Part {
    /// The first column.
    pub(super) left: u32,
    /// The first row.
    pub(super) top: u32,
    /// How many columns.
    pub(super) width: u32,
    /// How many rows.
    pub(super) height: u32,
}

/// One picture ready to be written.
#[derive(Debug, Clone)]
pub(super) struct Picture {
    /// Where it lies in the raster it was taken from.
    pub(super) part: Part,
    /// The image's dictionary, without `/SMask`.
    dict: Dictionary,
    /// Its bytes.
    data: Vec<u8>,
    /// How much of what is beneath shows through, where any does (§11.6.5.2).
    mask: Option<Stream>,
}

impl Picture {
    /// What it takes in a file, but for its dictionaries.
    pub(super) fn weight(&self) -> usize {
        self.data
            .len()
            .saturating_add(self.mask.as_ref().map_or(0, |mask| mask.data.len()))
    }

    /// The mask's image, where it has one.
    pub(super) fn mask(&self) -> Option<Object> {
        self.mask.clone().map(|mask| Object::Stream(Arc::new(mask)))
    }

    /// The image, with `mask` as its `/SMask`: the mask itself, or a reference to where it is.
    pub(super) fn image(&self, mask: Option<Object>) -> Object {
        let mut dict = self.dict.clone();
        if let Some(mask) = mask {
            dict.insert(Name::new(&b"SMask"[..]), mask);
        }
        Object::Stream(Arc::new(Stream {
            dict,
            data: self.data.clone().into(),
            decryption_failed: false,
        }))
    }
}

/// Packs what `raster` shows; `None` where it shows nothing.
///
/// Over `paper` the raster is what lies on a white page and its white margin is left out;
/// otherwise it is what lies on nothing, and what it does not cover is left out.
pub(super) fn pack(raster: &Raster, paper: bool, level: u32) -> Option<Picture> {
    let part = shown(raster, paper)?;
    let mut colours = Vec::new();
    let mut covers = Vec::new();
    for row in rows(raster, part) {
        for pixel in row.as_chunks::<4>().0 {
            let [red, green, blue, cover] = *pixel;
            // What is not covered has no colour, and black packs as well as any.
            colours.push(if cover == 0 {
                [0; 3]
            } else {
                [red, green, blue]
            });
            covers.push(cover);
        }
    }
    let columns = usize::try_from(part.width).ok()?;
    let (space, bits, samples, channels) = samples_of(&colours, columns);
    let (dict, data) = image(part, (space, bits, channels), &samples, level)?;
    let mask = if covers.iter().all(|cover| *cover == u8::MAX) {
        None
    } else {
        let grey = Object::Name(Name::new(&b"DeviceGray"[..]));
        let (dict, data) = image(part, (grey, 8, 1), &covers, level)?;
        Some(Stream {
            dict,
            data: data.into(),
            decryption_failed: false,
        })
    };
    Some(Picture {
        part,
        dict,
        data,
        mask,
    })
}

/// The rows of one part of a raster.
fn rows(raster: &Raster, part: Part) -> impl Iterator<Item = &[u8]> {
    let bytes = |dots: u32| {
        usize::try_from(dots)
            .unwrap_or(usize::MAX)
            .saturating_mul(4)
    };
    let (from, to) = (
        bytes(part.left),
        bytes(part.left.saturating_add(part.width)),
    );
    raster
        .data
        .chunks_exact(bytes(raster.width).max(1))
        .skip(usize::try_from(part.top).unwrap_or(usize::MAX))
        .take(usize::try_from(part.height).unwrap_or(0))
        .map(move |row| row.get(from..to).unwrap_or_default())
}

/// The smallest part of a raster that shows anything.
fn shown(raster: &Raster, paper: bool) -> Option<Part> {
    let shows = |pixel: &[u8; 4]| {
        if paper {
            *pixel != [u8::MAX; 4]
        } else {
            pixel[3] != 0
        }
    };
    let whole = Part {
        left: 0,
        top: 0,
        width: raster.width,
        height: raster.height,
    };
    let mut bounds: Option<[usize; 4]> = None;
    for (y, row) in rows(raster, whole).enumerate() {
        let pixels = row.as_chunks::<4>().0;
        let Some(first) = pixels.iter().position(shows) else {
            continue;
        };
        // not a repair: a row with a first has a last.
        let last = pixels.iter().rposition(shows).unwrap_or(first);
        bounds = Some(match bounds {
            None => [first, y, last, y],
            Some([left, top, right, _]) => [left.min(first), top, right.max(last), y],
        });
    }
    let [left, top, right, bottom] = bounds?.map(|edge| u32::try_from(edge).ok());
    let (left, top) = (left?, top?);
    Some(Part {
        left,
        top,
        width: right?.checked_sub(left)?.checked_add(1)?,
        height: bottom?.checked_sub(top)?.checked_add(1)?,
    })
}

/// The colour space, the bits of a component, the samples, and how many components a dot has.
fn samples_of(colours: &[[u8; 3]], columns: usize) -> (Object, u8, Vec<u8>, usize) {
    let device = |name: &'static [u8]| Object::Name(Name::new(name));
    let mut palette: BTreeMap<[u8; 3], u8> = BTreeMap::new();
    for colour in colours {
        if !palette.contains_key(colour) {
            if palette.len() > usize::from(u8::MAX) {
                palette.clear();
                break;
            }
            palette.insert(*colour, 0);
        }
    }
    if colours
        .iter()
        .all(|[red, green, blue]| red == green && green == blue)
        && palette.len() > 16
    {
        let samples = colours.iter().map(|[grey, _, _]| *grey).collect();
        return (device(b"DeviceGray"), 8, samples, 1);
    }
    if palette.is_empty() {
        let samples = colours.iter().flatten().copied().collect();
        return (device(b"DeviceRGB"), 8, samples, 3);
    }
    for (index, place) in palette.values_mut().zip(0..=u8::MAX) {
        *index = place;
    }
    let bits = match palette.len() {
        0..=2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        _ => 8,
    };
    // not a repair: every colour was put into the palette above.
    let place = |colour: &[u8; 3]| palette.get(colour).copied().unwrap_or(0);
    let dots_a_byte = usize::from(8u8.checked_div(bits).unwrap_or(1));
    let mut samples = Vec::new();
    for row in colours.chunks(columns.max(1)) {
        for dots in row.chunks(dots_a_byte) {
            let mut byte = 0u8;
            for (dot, at) in dots.iter().zip(1u8..) {
                let shift = 8u8.saturating_sub(at.saturating_mul(bits));
                byte |= place(dot) << shift;
            }
            samples.push(byte);
        }
    }
    let table: Vec<u8> = palette.keys().flatten().copied().collect();
    let highest = i64::try_from(palette.len()).unwrap_or(1).saturating_sub(1);
    let space = Object::Array(
        vec![
            device(b"Indexed"),
            device(b"DeviceRGB"),
            Object::Integer(highest),
            Object::String(table.into()),
        ]
        .into(),
    );
    (space, bits, samples, 1)
}

/// An image's dictionary and its data, by the smaller of the two ways.
pub(super) fn image(
    part: Part,
    (space, bits, channels): (Object, u8, usize),
    samples: &[u8],
    level: u32,
) -> Option<(Dictionary, Vec<u8>)> {
    let integer = |value: usize| Object::Integer(i64::try_from(value).unwrap_or(i64::MAX));
    let columns = usize::try_from(part.width).ok()?;
    let mut dict = Dictionary::new();
    let mut set = |key: &'static [u8], value: Object| {
        dict.insert(Name::new(key), value);
    };
    set(b"Type", Object::Name(Name::new(&b"XObject"[..])));
    set(b"Subtype", Object::Name(Name::new(&b"Image"[..])));
    set(b"Width", Object::Integer(i64::from(part.width)));
    set(b"Height", Object::Integer(i64::from(part.height)));
    set(b"ColorSpace", space);
    set(b"BitsPerComponent", Object::Integer(i64::from(bits)));
    set(b"Filter", Object::Name(Name::new(&b"FlateDecode"[..])));
    let stride = samples
        .len()
        .checked_div(usize::try_from(part.height).ok()?)?;
    // The two ways wait for nothing of each other, and packing them is half of what the pictures
    // of a document take (ADR 11601).
    let (plain, predicted) = rayon::join(
        || flate_encode(samples, level),
        || (bits == 8).then(|| flate_encode(&predicted(samples, stride, channels), level)),
    );
    let plain = plain?;
    let data = if let Some(predicted) = predicted
        .flatten()
        .filter(|packed| packed.len() < plain.len())
    {
        let mut parameters = Dictionary::new();
        // §7.4.4.4's Table 10: 15, each row says which of PNG's functions it used.
        parameters.insert(Name::new(&b"Predictor"[..]), Object::Integer(15));
        parameters.insert(Name::new(&b"Colors"[..]), integer(channels));
        parameters.insert(Name::new(&b"BitsPerComponent"[..]), Object::Integer(8));
        parameters.insert(Name::new(&b"Columns"[..]), integer(columns));
        dict.insert(
            Name::new(&b"DecodeParms"[..]),
            Object::Dictionary(parameters),
        );
        predicted
    } else {
        plain
    };
    dict.insert(Name::new(&b"Length"[..]), integer(data.len()));
    Some((dict, data))
}

/// The samples with, before each row, which of PNG's functions it is written with: none, less the
/// dot to the left, or less the dot above, whichever leaves the least.
///
/// Three of the five: the other two gain a few parts in a hundred on photographs, and this packs
/// drawings.
fn predicted(samples: &[u8], stride: usize, channels: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len());
    let nothing = vec![0u8; stride];
    let mut above: &[u8] = &nothing;
    for row in samples.chunks(stride.max(1)) {
        let left = std::iter::repeat_n(&0u8, channels).chain(row);
        let candidates: [(u8, Vec<u8>); 3] = [
            (0, row.to_vec()),
            (
                1,
                row.iter()
                    .zip(left)
                    .map(|(here, left)| here.wrapping_sub(*left))
                    .collect(),
            ),
            (
                2,
                row.iter()
                    .zip(above)
                    .map(|(here, above)| here.wrapping_sub(*above))
                    .collect(),
            ),
        ];
        // PNG's own advice: the row whose differences, taken as signed, add up to the least.
        let rest = |row: &[u8]| -> u64 {
            row.iter()
                .map(|byte| u64::from(byte.cast_signed().unsigned_abs()))
                .sum()
        };
        if let Some((function, row)) = candidates.iter().min_by_key(|(_, row)| rest(row)) {
            out.push(*function);
            out.extend_from_slice(row);
        }
        above = row;
    }
    out
}

#[cfg(test)]
mod tests {
    use pdf_render::{Raster, RasterFormat};
    use pdf_syntax::object::Object;
    use pdf_syntax::{Document, Limits};

    use super::{Part, pack};

    /// A raster of these dots.
    fn raster(width: u32, dots: &[[u8; 4]]) -> Raster {
        Raster {
            width,
            height: u32::try_from(dots.chunks(width as usize).len()).expect("a small raster"),
            format: RasterFormat::Rgba8,
            data: dots.iter().flatten().copied().collect(),
        }
    }

    /// The bytes an image's stream decodes to under its own `/DecodeParms`.
    fn decoded(image: &Object) -> Vec<u8> {
        let empty = b"%PDF-1.7\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n\
                      2 0 obj\n<</Type/Pages/Count 0/Kids[]>>\nendobj\n\
                      trailer\n<</Size 3/Root 1 0 R>>\n%%EOF\n";
        let document =
            Document::open_with_limits(empty.to_vec(), Limits::default()).expect("a file to open");
        document
            .decoded_stream_data(image.as_stream().expect("an image is a stream"))
            .expect("its own filter undone")
            .to_vec()
    }

    /// §8.9.3: each row of an image begins at a byte, so three dots of two colours take one byte a
    /// row; and the white margin is left out.
    #[test]
    fn two_colours_take_one_bit_each_and_the_margin_nothing() {
        let (white, red, blue) = ([255, 255, 255, 255], [255, 0, 0, 255], [0, 0, 255, 255]);
        let dots = [
            white, white, white, white, white, //
            white, red, blue, red, white, //
            white, blue, blue, red, white, //
        ];
        let packed = pack(&raster(5, &dots), true, 9).expect("something is shown");
        assert_eq!(
            packed.part,
            Part {
                left: 1,
                top: 1,
                width: 3,
                height: 2
            }
        );
        assert!(packed.mask().is_none());
        // The palette is sorted, so blue is 0 and red is 1.
        assert_eq!(decoded(&packed.image(None)), [0b1010_0000, 0b0010_0000]);
    }

    /// §7.4.4.4's functions undone give the dots back, whichever each row was written with.
    #[test]
    fn a_shaded_picture_comes_back_dot_for_dot() {
        let shade = |x: u32, y: u32| {
            let part = |value: u32| u8::try_from(value % 256).expect("below 256");
            [part(x * 3), part(y * 5), part(x + y), 255]
        };
        let dots: Vec<[u8; 4]> = (0..40)
            .flat_map(|y| (0..60).map(move |x| shade(x, y)))
            .collect();
        let packed = pack(&raster(60, &dots), true, 9).expect("something is shown");
        let wanted: Vec<u8> = dots
            .iter()
            .flat_map(|dot| [dot[0], dot[1], dot[2]])
            .collect();
        assert_eq!(decoded(&packed.image(None)), wanted);
    }

    /// What lies on nothing keeps how far it covers, as a mask of its own (§11.6.5.2).
    #[test]
    fn what_is_half_covered_has_a_mask() {
        let dots = [[0, 0, 0, 0], [10, 10, 10, 128], [10, 10, 10, 255], [9; 4]];
        let packed = pack(&raster(4, &dots), false, 9).expect("something is shown");
        assert_eq!(packed.part.left, 1);
        let mask = packed.mask().expect("a dot is half covered");
        assert_eq!(decoded(&mask), [128, 255, 9]);
        assert!(pack(&raster(1, &[[7, 7, 7, 0]]), false, 9).is_none());
    }
}
