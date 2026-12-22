//! An XFA `image`'s data decoded into the display list's raster (XFA 3.3 pages 750–751), and
//! where its `aspect` puts it in its region.
//!
//! **What is decoded.** The content is the image data in its `transferEncoding` — RFC 2045's
//! base64 by default, or the bytes as they stand — and its kind is read from the data's own
//! signature before the `contentType`, which page 751 allows: "the application is free to
//! override the supplied value if upon examining the image data it determines that the image data
//! is of a different type". A JPEG is decoded by the confined worker every `DCTDecode` image goes
//! through ([`pdf_sandbox::decode`]); a PNG by the `png` crate under a byte budget; a BMP by
//! [`crate::xfa::bmp`] under the same bound of samples (ADR 8637); a TIFF by [`crate::xfa::tiff`]
//! (ADR 8813) and a GIF by [`crate::xfa::gif`] (ADR 8814), under the same bound. Every other kind
//! is refused by its name, and so are:
//!
//! - an `href`: page 751 leaves the schemes to the implementation, and this one supports none —
//!   the renderer names no path and opens no connection (CLAUDE.md's sandbox), so an external
//!   image is never fetched;
//! - `transferEncoding="package"`, whose packaging the page does not define;
//! - a four-component JPEG, whose CMYK the XFA image states no colour space for.
//!
//! **Where it is drawn** (page 750's `aspect`): `fit` the largest proportional size inside the
//! region, `none` the whole region, `width` and `height` the one dimension the region's and the
//! other in proportion, `actual` the dimensions the image content stores. Each is placed at the
//! region's top-left corner (a choice: the page states no alignment) and none is clipped, since
//! the page says a `width` or `height` image "may overflow".
//!
//! **A choice**: the dimensions `actual` reads are the samples at the resolution the image states
//! — a JFIF density, a PNG `pHYs`, a BMP's `biXPelsPerMeter` or a TIFF's `XResolution` — and at
//! 72 samples an inch, one a point, where it states
//! none; the page names the dimensions without saying where an image that stores no resolution
//! keeps them.

use std::collections::HashMap;
use std::sync::Arc;

use pdf_render::{Image, SampleAlpha, SampleLayout};
use pdf_syntax::RepairClass;
use xfa_form::layout::Rect;
use xfa_form::template::{Aspect, ImageContent, Transfer};

use crate::xfa::bmp::{self, BmpError};
use crate::xfa::gif::{self, GifError};
use crate::xfa::tiff::{self, TiffError};

/// The most samples an image is decoded to: the bound a PDF image is held to. One page's
/// pictures, each counted once however often it is placed, are held to it together (ADR 9619):
/// a raster is four bytes a sample for as long as its page's list is, and the layout places a
/// picture as often as an `occur` asks.
const MAX_SAMPLES: u64 = 1 << 28;

/// What one page's images decode to: each distinct picture decoded once, its raster shared by
/// every place it is drawn at, and the samples all of them may still take.
pub(in crate::xfa::generated) struct Pictures<'page> {
    /// Each picture asked for, or why it is not drawn.
    decoded: HashMap<Key<'page>, Result<Decoded, String>>,
    /// The samples the page may still decode to.
    left: u64,
}

/// What decides a picture's raster or its refusal: every field of its content but `aspect`, which
/// only places it.
#[derive(PartialEq, Eq, Hash)]
struct Key<'page> {
    href: Option<&'page str>,
    content_type: Option<&'page str>,
    transfer: Transfer,
    data: &'page str,
}

impl<'page> Pictures<'page> {
    /// A page's pictures, none decoded yet.
    pub(in crate::xfa::generated) fn new() -> Self {
        Self::within(MAX_SAMPLES)
    }

    /// Pictures held to `left` samples together.
    pub(super) fn within(left: u64) -> Self {
        Self {
            decoded: HashMap::new(),
            left,
        }
    }

    /// `content` decoded, once a page.
    ///
    /// A picture is charged once its decoder has made room for its samples, whether or not it
    /// finishes: the work is done either way, and a page of pictures that each end early is held
    /// to the bound like any other (ADR 9652).
    ///
    /// # Errors
    ///
    /// [`decoded`]'s refusal, one that names the page's budget where that is what was passed.
    pub(super) fn of(&mut self, content: &'page ImageContent) -> Result<&Decoded, &str> {
        let key = Key {
            href: content.href.as_deref(),
            content_type: content.content_type.as_deref(),
            transfer: content.transfer,
            data: &content.data,
        };
        let left = &mut self.left;
        self.decoded
            .entry(key)
            .or_insert_with(|| {
                let mut taken = 0;
                let decoded = decoded(content, *left, &mut taken);
                *left = left.saturating_sub(taken);
                decoded
            })
            .as_ref()
            .map_err(String::as_str)
    }
}

/// A decoded image and its size in points by `actual`'s reading.
#[derive(Debug, Clone)]
pub(super) struct Decoded {
    /// The raster.
    pub(super) image: Image,
    /// Its width and height in points at the resolution it states.
    pub(super) actual: (f64, f64),
    /// The repair its decoding made, for the page's caller to record.
    pub(super) repaired: Option<&'static RepairClass>,
}

/// Decodes `content`'s image data to no more than `samples` samples, or says why not; `taken`
/// holds the samples its decoder was started on.
///
/// # Errors
///
/// The refusal, worded for a reader: an external image, a packaging, a kind not decoded, a grid
/// past `samples`, or the decoder's words.
pub(super) fn decoded(
    content: &ImageContent,
    samples: u64,
    taken: &mut u64,
) -> Result<Decoded, String> {
    if let Some(href) = &content.href {
        return Err(format!(
            "names an external image ({href}), which is never fetched: the renderer opens no path \
             and no connection"
        ));
    }
    let bytes = match content.transfer {
        Transfer::Base64 => base64(&content.data)?,
        Transfer::Unencoded => content.data.as_bytes().to_vec(),
        Transfer::Package => {
            return Err(
                "encodes its image as a package (page 751), which the page does not define"
                    .to_owned(),
            );
        }
    };
    if bytes.is_empty() {
        return Err("holds no image data".to_owned());
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        jpeg(&bytes, samples, taken)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(&bytes, samples, taken)
    } else if bytes.starts_with(b"BM") {
        bmp(&bytes, samples, taken)
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        tiff(&bytes, samples, taken)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        gif(&bytes, samples, taken)
    } else {
        Err(format!(
            "holds an image of type {}, which this program does not decode",
            // not a repair: a refusal's wording; an image that names no type is said to.
            content.content_type.as_deref().unwrap_or("unstated")
        ))
    }
}

/// Where `aspect` draws an image `actual` points across and down, in `region`: its top-left
/// corner, width and height, in the layout's coordinates.
pub(super) fn placed(aspect: Aspect, (w, h): (f64, f64), region: Rect) -> Rect {
    let (width, height) = match aspect {
        Aspect::Actual => (w, h),
        Aspect::Stretched => (region.w, region.h),
        _ if w <= 0.0 || h <= 0.0 => (0.0, 0.0),
        Aspect::Width => (region.w, h * region.w / w),
        Aspect::Height => (w * region.h / h, region.h),
        Aspect::Fit => {
            let scale = (region.w / w).min(region.h / h);
            (w * scale, h * scale)
        }
    };
    Rect {
        x: region.x,
        y: region.y,
        w: width,
        h: height,
    }
}

/// RFC 2045 section 6.8's base64, its line breaks and other white space skipped, its padding
/// ending the data.
pub(super) fn base64(text: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::with_capacity((text.len() / 4).saturating_mul(3));
    let (mut bits, mut held) = (0_u32, 0_u32);
    for character in text.bytes() {
        let sextet = match character {
            // Each range is guarded, so the differences neither wrap nor pass 63.
            b'A'..=b'Z' => character.wrapping_sub(b'A'),
            b'a'..=b'z' => character.wrapping_sub(b'a').wrapping_add(26),
            b'0'..=b'9' => character.wrapping_sub(b'0').wrapping_add(52),
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            byte if byte.is_ascii_whitespace() => continue,
            _ => return Err("holds image data that is not base64".to_owned()),
        };
        // At most 13 bits are held at once: 7 left over and 6 new; the shift drops what has
        // already been written.
        bits = bits.wrapping_shl(6) | u32::from(sextet);
        held = held.wrapping_add(6);
        if held >= 8 {
            held = held.wrapping_sub(8);
            bytes.push(((bits >> held) & 0xFF).to_le_bytes()[0]);
        }
    }
    Ok(bytes)
}

/// The samples of a grid of `width` by `height`.
fn area(width: u32, height: u32) -> u64 {
    u64::from(width).saturating_mul(u64::from(height))
}

/// Why a picture of `width` by `height` samples is not decoded where `samples` are left: past the
/// bound every image is held to, or past what the page's other pictures leave of it.
fn past(width: u32, height: u32, samples: u64) -> Option<String> {
    let needed = area(width, height);
    (needed > samples).then(|| {
        if needed > MAX_SAMPLES {
            format!("holds an image of {width} by {height} samples, past the bound of {MAX_SAMPLES}")
        } else {
            format!(
                "holds an image of {width} by {height} samples, where the page's other images leave \
                 {samples} of the {MAX_SAMPLES} a page's images are held to together"
            )
        }
    })
}

/// A JPEG decoded by the confined worker.
fn jpeg(bytes: &[u8], samples: u64, taken: &mut u64) -> Result<Decoded, String> {
    let grid = pdf_sandbox::jpeg::frame_header(bytes);
    if let Some((width, lines)) = grid
        && let Some(refusal) = past(width, lines, samples)
    {
        return Err(refusal);
    }
    *taken = grid.map_or(0, |(width, lines)| area(width, lines));
    let request = pdf_sandbox::Request::Jpeg {
        data: bytes,
        colour_transform: None,
        output: pdf_sandbox::JpegOutput::Raster,
        alone: true,
    };
    let jpeg = match pdf_sandbox::decode(&request) {
        Ok(pdf_sandbox::Decoded::Jpeg(jpeg)) => jpeg,
        Ok(_) => return Err("a JPEG answered with another kind of image".to_owned()),
        Err(error) => return Err(format!("holds a JPEG that did not decode: {error}")),
    };
    if jpeg.components != 3 {
        return Err(format!(
            "holds a JPEG of {} components, whose colours the image states no space for",
            jpeg.stated_components
        ));
    }
    let (width, height) = jpeg.grid;
    *taken = (*taken).max(area(width, height));
    // not a repair: the module's choice, one sample a point where the image states no density.
    let resolution = jfif_density(bytes).unwrap_or((72.0, 72.0));
    Ok(Decoded {
        actual: points((width, height), resolution),
        image: raster(width, height, jpeg.samples, SampleAlpha::Shape),
        repaired: None,
    })
}

/// A PNG decoded into straight RGBA, no more than `samples` pixels: its header's grid is judged
/// before a row is read, since a grey pixel is one byte where it is decoded and four where it is
/// kept.
fn png(bytes: &[u8], samples: u64, taken: &mut u64) -> Result<Decoded, String> {
    // not a repair: a bound wider than the address space is no bound the address space can pass.
    let budget = usize::try_from(MAX_SAMPLES.saturating_mul(4)).unwrap_or(usize::MAX);
    let mut decoder =
        png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: budget });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let undecoded = |error: png::DecodingError| format!("holds a PNG that did not decode: {error}");
    let mut reader = decoder.read_info().map_err(undecoded)?;
    let (width, height) = (reader.info().width, reader.info().height);
    if let Some(refusal) = past(width, height, samples) {
        return Err(refusal);
    }
    *taken = area(width, height);
    // not a repair: the module's choice, one sample a point where the image states no `pHYs`.
    let resolution = reader
        .info()
        .pixel_dims
        .filter(|dims| dims.unit == png::Unit::Meter && dims.xppu > 0 && dims.yppu > 0)
        .map_or((72.0, 72.0), |dims| {
            // A metre is 1000 / 25.4 inches.
            let per_inch = |per_metre: u32| f64::from(per_metre) * 0.0254;
            (per_inch(dims.xppu), per_inch(dims.yppu))
        });
    let size = reader
        .output_buffer_size()
        .filter(|&size| size <= budget)
        .ok_or_else(|| "holds a PNG too large to decode".to_owned())?;
    let mut buffer = vec![0; size];
    let frame = reader.next_frame(&mut buffer).map_err(undecoded)?;
    buffer.truncate(frame.buffer_size());
    let (rgba, alpha) = match frame.color_type {
        png::ColorType::Rgba => (buffer, SampleAlpha::Opacity),
        png::ColorType::Rgb => (
            buffer
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|&[red, green, blue]| [red, green, blue, 255])
                .collect(),
            SampleAlpha::Shape,
        ),
        png::ColorType::GrayscaleAlpha => (
            buffer
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|&[grey, alpha]| [grey, grey, grey, alpha])
                .collect(),
            SampleAlpha::Opacity,
        ),
        png::ColorType::Grayscale => (
            buffer
                .iter()
                .flat_map(|&grey| [grey, grey, grey, 255])
                .collect(),
            SampleAlpha::Shape,
        ),
        png::ColorType::Indexed => {
            return Err("holds a PNG whose palette did not expand".to_owned());
        }
    };
    Ok(Decoded {
        actual: points((frame.width, frame.height), resolution),
        image: raster(frame.width, frame.height, rgba, alpha),
        repaired: None,
    })
}

/// A BMP decoded into RGBA, no more than `samples` pixels.
fn bmp(bytes: &[u8], samples: u64, taken: &mut u64) -> Result<Decoded, String> {
    let bitmap = bmp::decode_counting(bytes, samples, taken).map_err(|error| match error {
        BmpError::TooLarge(width, height) => refused(width, height, samples, &error),
        _ => format!("holds {error}"),
    })?;
    // not a repair: the module's choice, one sample a point where the image states no resolution.
    let resolution = bitmap.resolution.unwrap_or((72.0, 72.0));
    Ok(Decoded {
        actual: points((bitmap.width, bitmap.height), resolution),
        repaired: bitmap
            .offset_unstated
            .then_some(&crate::repair::XFA_BMP_OFFSET_ZERO),
        image: raster(bitmap.width, bitmap.height, bitmap.rgba, SampleAlpha::Shape),
    })
}

/// A TIFF decoded into RGBA, no more than `samples` pixels (ADR 8813).
fn tiff(bytes: &[u8], samples: u64, taken: &mut u64) -> Result<Decoded, String> {
    let tiff = tiff::decode_counting(bytes, samples, taken).map_err(|error| match error {
        TiffError::TooLarge(width, height) => refused(width, height, samples, &error),
        _ => format!("holds {error}"),
    })?;
    // not a repair: the module's choice, one sample a point where the image states no resolution.
    let resolution = tiff.resolution.unwrap_or((72.0, 72.0));
    Ok(Decoded {
        actual: points((tiff.width, tiff.height), resolution),
        repaired: None,
        image: raster(tiff.width, tiff.height, tiff.rgba, SampleAlpha::Shape),
    })
}

/// A GIF decoded into RGBA, no more than `samples` pixels (ADR 8814): the picture its
/// stream shows before any wait, its transparent pixels an opacity of zero.
fn gif(bytes: &[u8], samples: u64, taken: &mut u64) -> Result<Decoded, String> {
    let gif = gif::decode_counting(bytes, samples, taken).map_err(|error| match error {
        GifError::TooLarge(width, height) => refused(width, height, samples, &error),
        _ => format!("holds {error}"),
    })?;
    // A GIF states no resolution: one sample a point down, as for every image that states none,
    // and the pixel aspect ratio's width across where the screen descriptor gives one.
    // not a repair: the module's choice, one sample a point where the image states no resolution.
    let resolution = (72.0 / gif.aspect.unwrap_or(1.0), 72.0);
    let sample_alpha = if gif.transparent() {
        SampleAlpha::Opacity
    } else {
        SampleAlpha::Shape
    };
    Ok(Decoded {
        actual: points((gif.width, gif.height), resolution),
        repaired: None,
        image: raster(gif.width, gif.height, gif.rgba, sample_alpha),
    })
}

/// [`past`]'s refusal of a grid a decoder found too large, or the decoder's words where its own
/// arithmetic refused a grid inside `samples`.
fn refused(width: u32, height: u32, samples: u64, error: &dyn std::error::Error) -> String {
    // not a repair: a refusal's wording, and nothing is drawn either way.
    past(width, height, samples).unwrap_or_else(|| format!("holds {error}"))
}

/// The raster the display list draws.
fn raster(width: u32, height: u32, rgba: Vec<u8>, sample_alpha: SampleAlpha) -> Image {
    Image {
        width,
        height,
        data: Arc::new(rgba),
        layout: SampleLayout::Rgba,
        interpolate: false,
        sample_alpha,
    }
}

/// A grid of samples at `resolution` samples an inch, in points.
fn points((width, height): (u32, u32), (across, down): (f64, f64)) -> (f64, f64) {
    (
        f64::from(width) * 72.0 / across,
        f64::from(height) * 72.0 / down,
    )
}

/// The samples an inch a JPEG's JFIF `APP0` segment states, where it states them in dots an inch
/// or a centimetre (JFIF 1.02's units 1 and 2).
fn jfif_density(bytes: &[u8]) -> Option<(f64, f64)> {
    let segment = bytes.get(2..20)?;
    let [
        0xFF,
        0xE0,
        _,
        _,
        b'J',
        b'F',
        b'I',
        b'F',
        0,
        _,
        _,
        units,
        x1,
        x0,
        y1,
        y0,
        ..,
    ] = *segment
    else {
        return None;
    };
    let (x, y) = (
        f64::from(u16::from_be_bytes([x1, x0])),
        f64::from(u16::from_be_bytes([y1, y0])),
    );
    if x <= 0.0 || y <= 0.0 {
        return None;
    }
    match units {
        1 => Some((x, y)),
        2 => Some((x * 2.54, y * 2.54)),
        _ => None,
    }
}
