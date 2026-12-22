//! A GIF decoded into straight RGBA: the format an XFA `image` names `image/gif`.
//!
//! **Why a GIF is read at all.** XFA 3.3 leaves the set of image formats to the processor (page
//! 1502) and names the formats its producer's products handle "in all image contexts", among them
//! "\[GIF\]" (page 1234), whose bibliography entry names the Graphics Interchange Format, version
//! 89a, of 1990. That document is this decoder's definition (ADR 8814).
//!
//! **What GIF 89a states, as this module reads it** (paraphrased; the section numbers are the
//! specification's):
//!
//! - the header (section 17): `GIF` and the version, `87a` or `89a`;
//! - the logical screen descriptor (section 18): the screen's width and height, little-endian,
//!   whether a global colour table follows and its size (`2**(n+1)` entries of red, green and blue),
//!   the background colour's index into that table, and the pixel aspect ratio, `(n + 15) / 64`
//!   the width of a pixel over its height where `n` is not zero;
//! - then blocks until the trailer `0x3B` (section 27): an image (section 20's descriptor, `0x2C`:
//!   its left, top, width and height on the screen, whether a local colour table follows and
//!   whether its rows are interlaced; then section 22's LZW minimum code size and the image data in
//!   sub-blocks, each a length byte and that many bytes, a zero length ending them), or an extension
//!   (`0x21`, a label, then sub-blocks), of which section 23's graphic control extension (`0xF9`)
//!   is read: the disposal method, the user input flag, the delay in hundredths of a second, and
//!   whether one colour index is transparent;
//! - the image data (Appendix F): variable-length codes packed from the least significant bit of
//!   each byte, starting at one bit more than the minimum code size, a clear code `2**min` and an
//!   end-of-information code one more, the code width growing as the table fills, to at most
//!   twelve bits;
//! - interlaced rows (Appendix E) are stored in four passes: every eighth row from row 0, every
//!   eighth from row 4, every fourth from row 2, every second from row 1.
//!
//! **Which images are drawn.** A page is still, and a GIF's stream is a sequence in time: section
//! 23 has the decoder "wait before continuing with the processing of the Data Stream" for an
//! image's non-zero delay, and for the user where the user input flag is set. What the stream
//! shows before any wait is the images up to and including the first that waits, each disposed of
//! as its graphic control extension says before the next is drawn — so a single-image file is its
//! image, a file assembled from tiles with no delay between them is all of them, and an animation
//! is its first frame. That picture is what is decoded; the rest of the stream is not read.
//!
//! **Choices where GIF 89a is silent or leaves the display to the decoder** (ADR 8814): a pixel no
//! drawn image covers takes the background colour, as section 18 says ("the color used for those
//! pixels on the screen that are not covered by an image"), and is transparent where there is no
//! global colour table to hold it; a transparent pixel of an image leaves what is beneath it,
//! section 23's "the corresponding pixel on the display device is not modified", which on a page
//! is the page; disposal 2 restores an image's area to the background colour by the same rule,
//! and disposal 3 restores it to what it was before the image was drawn.
//!
//! **Budgets** (CLAUDE.md principle 3): the screen no more than the caller's bound of pixels,
//! checked before anything is allocated, and the images' pixels summed over the stream held to
//! the same bound, so a file of many small images over a large screen cannot spend more.

/// The most entries an LZW table holds: twelve-bit codes (Appendix F).
const TABLE: usize = 4096;

/// A decoded GIF.
#[derive(Debug, Clone, PartialEq)]
pub struct Gif {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Straight RGBA, four bytes a pixel, the top row first; alpha is 0 where no image's pixel
    /// and no background colour landed, 255 elsewhere.
    pub rgba: Vec<u8>,
    /// The width of a pixel over its height, where the screen descriptor states one.
    pub aspect: Option<f64>,
    /// How many images the picture is made of.
    pub images: usize,
}

impl Gif {
    /// Whether any pixel is transparent.
    #[must_use]
    pub fn transparent(&self) -> bool {
        self.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|&[.., alpha]| alpha < 255)
    }
}

/// Why a GIF was not decoded, each worded to follow "holds".
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GifError {
    /// The data does not begin with `GIF87a` or `GIF 89a`.
    #[error("data that does not begin with GIF87a or GIF89a")]
    NotGif,
    /// The data ends inside a descriptor, a table, or before the trailer and an image.
    #[error("a GIF that ends inside a block")]
    Short,
    /// A screen of zero width or height.
    #[error("a GIF {0} by {1} pixels, which is no image")]
    Size(u16, u16),
    /// More pixels than the caller's bound, on the screen or summed over the images.
    #[error("a GIF of {0} by {1} pixels, past the bound")]
    TooLarge(u32, u32),
    /// A block that begins with none of the three introducers.
    #[error("a GIF holding a block introduced by {0:#04x}, which GIF89a defines no block for")]
    Block(u8),
    /// The stream ends at its trailer before any image.
    #[error("a GIF that holds no image")]
    NoImage,
    /// An image that extends past the logical screen.
    #[error("a GIF whose image lies outside its logical screen")]
    Outside,
    /// An image with neither a local nor a global colour table.
    #[error("a GIF whose image has no colour table")]
    NoTable,
    /// An LZW minimum code size Appendix F does not admit.
    #[error("a GIF whose image states an LZW minimum code size of {0}")]
    CodeSize(u8),
    /// A code past the table, or data that ends before the image's last pixel.
    #[error("a GIF whose image data does not decode to its pixels")]
    Undecoded,
    /// A pixel's index past the colour table.
    #[error("a GIF whose pixel index {0} names no entry of its {1}-entry colour table")]
    Index(u8, usize),
}

/// A reader over the stream's bytes.
struct Stream<'a> {
    rest: &'a [u8],
}

impl<'a> Stream<'a> {
    fn byte(&mut self) -> Result<u8, GifError> {
        let (&byte, rest) = self.rest.split_first().ok_or(GifError::Short)?;
        self.rest = rest;
        Ok(byte)
    }

    fn u16(&mut self) -> Result<u16, GifError> {
        Ok(u16::from_le_bytes([self.byte()?, self.byte()?]))
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], GifError> {
        let taken = self.rest.get(..length).ok_or(GifError::Short)?;
        self.rest = self.rest.get(length..).ok_or(GifError::Short)?;
        Ok(taken)
    }

    /// A colour table of `2**(size+1)` entries.
    fn table(&mut self, size: u8) -> Result<Vec<[u8; 3]>, GifError> {
        // `size` is three bits, so the table has at most 256 entries.
        let entries = 2_usize.wrapping_shl(u32::from(size & 0b111));
        Ok(self
            .take(entries.saturating_mul(3))?
            .as_chunks::<3>()
            .0
            .to_vec())
    }

    /// Sub-blocks up to their zero-length terminator, concatenated where `keep`.
    fn sub_blocks(&mut self, mut keep: Option<&mut Vec<u8>>) -> Result<(), GifError> {
        loop {
            let length = usize::from(self.byte()?);
            if length == 0 {
                return Ok(());
            }
            let block = self.take(length)?;
            if let Some(kept) = keep.as_deref_mut() {
                kept.extend_from_slice(block);
            }
        }
    }
}

/// Section 23's graphic control extension, as it governs the next image.
#[derive(Debug, Clone, Copy, Default)]
struct Control {
    disposal: u8,
    waits: bool,
    transparent: Option<u8>,
}

/// Decodes `bytes`, a whole GIF file, to no more than `max_pixels` pixels.
///
/// # Errors
///
/// [`GifError`]: a malformed or truncated stream, a screen or images past the bound, or image
/// data that does not decode.
pub fn decode(bytes: &[u8], max_pixels: u64) -> Result<Gif, GifError> {
    decode_counting(bytes, max_pixels, &mut 0)
}

/// [`decode`], `taken` holding the pixels it made room for or drew, the more, whether or not it then
/// finished; zero where the header alone refused the file.
///
/// # Errors
///
/// [`decode`]'s.
pub(crate) fn decode_counting(
    bytes: &[u8],
    max_pixels: u64,
    taken: &mut u64,
) -> Result<Gif, GifError> {
    if !matches!(bytes.get(..6), Some(b"GIF87a" | b"GIF89a")) {
        return Err(GifError::NotGif);
    }
    let mut stream = Stream {
        rest: bytes.get(6..).ok_or(GifError::NotGif)?,
    };
    let (screen_width, screen_height) = (stream.u16()?, stream.u16()?);
    let packed = stream.byte()?;
    let background_index = stream.byte()?;
    let aspect_byte = stream.byte()?;
    if screen_width == 0 || screen_height == 0 {
        return Err(GifError::Size(screen_width, screen_height));
    }
    let (width, height) = (u32::from(screen_width), u32::from(screen_height));
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    if pixels > max_pixels {
        return Err(GifError::TooLarge(width, height));
    }
    let global = if packed & 0x80 != 0 {
        Some(stream.table(packed & 0b111)?)
    } else {
        None
    };
    // Section 18: no global table, no background colour; an index past the table names none.
    let background = global
        .as_ref()
        .and_then(|table| table.get(usize::from(background_index)))
        .map_or([0, 0, 0, 0], |&[r, g, b]| [r, g, b, 255]);
    let reserved =
        usize::try_from(pixels.saturating_mul(4)).map_err(|_| GifError::TooLarge(width, height))?;
    // Nothing is on the screen until an image lands: the page shows through.
    *taken = pixels;
    let canvas = vec![0; reserved];
    let covered = vec![0; reserved / 4];

    let mut screen = Screen {
        width,
        height,
        canvas,
        covered,
        spent: 0,
        max_pixels,
        decoder: Lzw::new(),
    };
    let mut control = Control::default();
    let mut images = 0_usize;
    loop {
        match stream.byte()? {
            0x3B => break,
            0x21 => {
                if let Some(read) = extension(&mut stream)? {
                    control = read;
                }
            }
            0x2C => {
                let drawn = screen.image(&mut stream, global.as_deref(), control);
                *taken = (*taken).max(screen.spent);
                drawn?;
                images = images.saturating_add(1);
                if control.waits {
                    break;
                }
                control = Control::default();
            }
            other => return Err(GifError::Block(other)),
        }
    }
    if images == 0 {
        return Err(GifError::NoImage);
    }
    // Section 18: what no image covers takes the background colour.
    let mut rgba = screen.canvas;
    for (pixel, &covered) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(&screen.covered) {
        if covered == 0 {
            *pixel = background;
        }
    }
    Ok(Gif {
        width,
        height,
        rgba,
        aspect: (aspect_byte != 0).then(|| (f64::from(aspect_byte) + 15.0) / 64.0),
        images,
    })
}

/// An extension block after its introducer: section 23's graphic control extension read, any
/// other skipped.
fn extension(stream: &mut Stream<'_>) -> Result<Option<Control>, GifError> {
    let label = stream.byte()?;
    if label != 0xF9 {
        stream.sub_blocks(None)?;
        return Ok(None);
    }
    let mut block = Vec::new();
    stream.sub_blocks(Some(&mut block))?;
    let &[fields, delay_low, delay_high, index, ..] = block.as_slice() else {
        // A graphic control extension shorter than its four bytes states nothing to read.
        return Ok(None);
    };
    Ok(Some(Control {
        disposal: (fields >> 2) & 0b111,
        waits: fields & 0b10 != 0 || u16::from_le_bytes([delay_low, delay_high]) != 0,
        transparent: (fields & 0b1 != 0).then_some(index),
    }))
}

/// The logical screen the images are drawn on, and what drawing them has spent.
struct Screen {
    width: u32,
    height: u32,
    /// Straight RGBA, four bytes a pixel.
    canvas: Vec<u8>,
    /// One byte a pixel, 1 where an image has covered it and its area was not restored since.
    covered: Vec<u8>,
    /// The images' pixels so far, held to `max_pixels`.
    spent: u64,
    max_pixels: u64,
    decoder: Lzw,
}

impl Screen {
    /// Reads an image after its introducer and draws it as `control` says, disposing of it
    /// afterwards unless it waits — the picture then ends with it.
    fn image(
        &mut self,
        stream: &mut Stream<'_>,
        global: Option<&[[u8; 3]]>,
        control: Control,
    ) -> Result<(), GifError> {
        let (left, top) = (stream.u16()?, stream.u16()?);
        let (across, down) = (stream.u16()?, stream.u16()?);
        let fields = stream.byte()?;
        let local = if fields & 0x80 != 0 {
            Some(stream.table(fields & 0b111)?)
        } else {
            None
        };
        let table = local.as_deref().or(global).ok_or(GifError::NoTable)?;
        let area = Area {
            left: u32::from(left),
            top: u32::from(top),
            width: u32::from(across),
            height: u32::from(down),
        };
        if area.left.saturating_add(area.width) > self.width
            || area.top.saturating_add(area.height) > self.height
        {
            return Err(GifError::Outside);
        }
        let spent = self.spent.saturating_add(area.pixels());
        if spent > self.max_pixels {
            return Err(GifError::TooLarge(self.width, self.height));
        }
        self.spent = spent;
        let minimum = stream.byte()?;
        let mut data = Vec::new();
        stream.sub_blocks(Some(&mut data))?;
        let indices = self.decoder.decode(minimum, &data, area.pixels())?;
        let stride = self.width;
        let before = (control.disposal == 3 && !control.waits).then(|| {
            (
                area.copy(&self.canvas, stride, 4),
                area.copy(&self.covered, stride, 1),
            )
        });
        let interlaced = fields & 0x40 != 0;
        area.draw(
            &mut self.canvas,
            stride,
            &indices,
            table,
            control.transparent,
            interlaced,
        )?;
        area.fill(&mut self.covered, stride, &[1]);
        if control.waits {
            return Ok(());
        }
        match (control.disposal, before) {
            // Restored to the background colour: uncovered again, so the colour lands at the end.
            (2, _) => {
                area.fill(&mut self.canvas, stride, &[0; 4]);
                area.fill(&mut self.covered, stride, &[0]);
            }
            (3, Some((pixels, covered))) => {
                area.restore(&mut self.canvas, stride, 4, &pixels);
                area.restore(&mut self.covered, stride, 1, &covered);
            }
            _ => {}
        }
        Ok(())
    }
}

/// An image's rectangle on the screen, checked to lie inside it.
#[derive(Debug, Clone, Copy)]
struct Area {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

impl Area {
    fn pixels(self) -> u64 {
        u64::from(self.width).saturating_mul(u64::from(self.height))
    }

    /// The byte range of the area's row `row` in a plane `stride` pixels wide and `depth` bytes a
    /// pixel.
    fn row(self, row: u32, stride: u32, depth: u64) -> std::ops::Range<usize> {
        let start = u64::from(self.top.saturating_add(row))
            .saturating_mul(u64::from(stride))
            .saturating_add(u64::from(self.left))
            .saturating_mul(depth);
        let end = start.saturating_add(u64::from(self.width).saturating_mul(depth));
        // The canvas is addressable (`decode` reserved it), and the area lies inside it.
        // not a repair: both ends are inside a reserved plane, so both fit a `usize`.
        usize::try_from(start).unwrap_or(usize::MAX)..usize::try_from(end).unwrap_or(usize::MAX)
    }

    fn copy(self, plane: &[u8], stride: u32, depth: u64) -> Vec<u8> {
        (0..self.height)
            .filter_map(|row| plane.get(self.row(row, stride, depth)))
            .flatten()
            .copied()
            .collect()
    }

    fn restore(self, plane: &mut [u8], stride: u32, depth: u64, before: &[u8]) {
        let row_bytes = u64::from(self.width).saturating_mul(depth).max(1);
        // not a repair: a row of an area inside a reserved plane fits a `usize`.
        let row_bytes = usize::try_from(row_bytes).unwrap_or(usize::MAX);
        for (row, saved) in (0..self.height).zip(before.chunks(row_bytes)) {
            if let Some(target) = plane.get_mut(self.row(row, stride, depth)) {
                target.copy_from_slice(saved);
            }
        }
    }

    /// Sets every pixel of the area in `plane` to `value`, whose length is the plane's bytes a
    /// pixel.
    fn fill(self, plane: &mut [u8], stride: u32, value: &[u8]) {
        // not a repair: `value` is one pixel, one or four bytes.
        let depth = u64::try_from(value.len()).unwrap_or(u64::MAX);
        for row in 0..self.height {
            if let Some(target) = plane.get_mut(self.row(row, stride, depth)) {
                for pixel in target.chunks_exact_mut(value.len().max(1)) {
                    pixel.copy_from_slice(value);
                }
            }
        }
    }

    /// Draws `indices`, stored row after row or in Appendix E's four passes, through `table`,
    /// leaving the pixels of the `transparent` index as they were.
    fn draw(
        self,
        canvas: &mut [u8],
        stride: u32,
        indices: &[u8],
        table: &[[u8; 3]],
        transparent: Option<u8>,
        interlaced: bool,
    ) -> Result<(), GifError> {
        let order: Vec<u32> = if interlaced {
            [(0, 8), (4, 8), (2, 4), (1, 2)]
                .into_iter()
                .flat_map(|(first, step)| (first..self.height).step_by(step))
                .collect()
        } else {
            (0..self.height).collect()
        };
        // not a repair: a sixteen-bit width fits a `usize`.
        let row_pixels = usize::try_from(self.width).unwrap_or(0).max(1);
        for (row, stored) in order.into_iter().zip(indices.chunks(row_pixels)) {
            let Some(target) = canvas.get_mut(self.row(row, stride, 4)) else {
                continue;
            };
            for (pixel, &index) in target.as_chunks_mut::<4>().0.iter_mut().zip(stored) {
                if Some(index) == transparent {
                    continue;
                }
                let &[r, g, b] = table
                    .get(usize::from(index))
                    .ok_or(GifError::Index(index, table.len()))?;
                *pixel = [r, g, b, 255];
            }
        }
        Ok(())
    }
}

/// Appendix F's decoder, its table kept between images so that it is allocated once.
struct Lzw {
    /// Each code's prefix code, for codes past the roots.
    prefix: Vec<u16>,
    /// Each code's last byte.
    suffix: Vec<u8>,
    /// Each code's first byte.
    first: Vec<u8>,
    /// A string spelled backwards while it is written out.
    spelling: Vec<u8>,
    /// The codes below the clear code: the indices themselves.
    roots: u16,
}

impl Lzw {
    fn new() -> Self {
        Self {
            prefix: vec![0; TABLE],
            suffix: vec![0; TABLE],
            first: vec![0; TABLE],
            spelling: Vec::with_capacity(TABLE),
            roots: 0,
        }
    }

    /// The `pixels` indices `data` encodes with codes starting at `minimum + 1` bits.
    fn decode(&mut self, minimum: u8, data: &[u8], pixels: u64) -> Result<Vec<u8>, GifError> {
        // Appendix F: two to eight bits; a bilevel image still uses two.
        if !(2..=8).contains(&minimum) {
            return Err(GifError::CodeSize(minimum));
        }
        let clear = 1_u16 << minimum;
        let end = clear.saturating_add(1);
        self.roots = clear;
        for root in 0..clear {
            let index = usize::from(root);
            // not a repair: a root is below `2**8`, so it fits a byte.
            let byte = u8::try_from(root).unwrap_or(u8::MAX);
            if let (Some(suffix), Some(first)) =
                (self.suffix.get_mut(index), self.first.get_mut(index))
            {
                *suffix = byte;
                *first = byte;
            }
        }
        let wanted = usize::try_from(pixels).map_err(|_| GifError::Undecoded)?;
        let mut out = Vec::with_capacity(wanted);
        let mut width = u32::from(minimum).saturating_add(1);
        let mut next = end.saturating_add(1);
        let mut previous: Option<u16> = None;
        let mut bits = Bits { data, at: 0 };
        while out.len() < wanted {
            let code = bits.read(width).ok_or(GifError::Undecoded)?;
            if code == clear {
                width = u32::from(minimum).saturating_add(1);
                next = end.saturating_add(1);
                previous = None;
                continue;
            }
            if code == end {
                break;
            }
            let Some(prior) = previous else {
                if code >= clear {
                    return Err(GifError::Undecoded);
                }
                self.write(code, &mut out);
                previous = Some(code);
                continue;
            };
            let added_first = match code.cmp(&next) {
                std::cmp::Ordering::Less => self.first_of(code),
                // The code being defined by this very step: the prior string and its own first
                // byte (Appendix F's case of a code not yet in the table).
                std::cmp::Ordering::Equal => self.first_of(prior),
                std::cmp::Ordering::Greater => return Err(GifError::Undecoded),
            };
            if usize::from(next) < TABLE {
                let slot = usize::from(next);
                let prior_first = self.first_of(prior);
                if let (Some(p), Some(s), Some(f)) = (
                    self.prefix.get_mut(slot),
                    self.suffix.get_mut(slot),
                    self.first.get_mut(slot),
                ) {
                    *p = prior;
                    *s = added_first;
                    *f = prior_first;
                }
                next = next.saturating_add(1);
                // The width grows when the next code no longer fits, to twelve bits at most.
                if u32::from(next) == 1_u32 << width && width < 12 {
                    width = width.saturating_add(1);
                }
            }
            self.write(code, &mut out);
            previous = Some(code);
        }
        if out.len() < wanted {
            return Err(GifError::Undecoded);
        }
        out.truncate(wanted);
        Ok(out)
    }

    fn first_of(&self, code: u16) -> u8 {
        // not a repair: every code is below `TABLE`, the tables' length.
        self.first.get(usize::from(code)).copied().unwrap_or(0)
    }

    /// Appends `code`'s string to `out`, walking its prefixes back to a root.
    fn write(&mut self, code: u16, out: &mut Vec<u8>) {
        self.spelling.clear();
        let mut code = code;
        // Each step moves to a strictly smaller code — an entry's prefix is the code read before
        // it was defined, always below it — so the walk reaches a root within `TABLE` steps.
        for _ in 0..TABLE {
            let index = usize::from(code);
            // not a repair: every code is below `TABLE`, the tables' length.
            self.spelling
                .push(self.suffix.get(index).copied().unwrap_or(0));
            if code < self.roots {
                break;
            }
            // not a repair: the same bound.
            code = self.prefix.get(index).copied().unwrap_or(0);
        }
        out.extend(self.spelling.iter().rev());
    }
}

/// Codes read from the least significant bit of each byte up.
struct Bits<'a> {
    data: &'a [u8],
    /// The next bit's position.
    at: usize,
}

impl Bits<'_> {
    fn read(&mut self, width: u32) -> Option<u16> {
        let mut code = 0_u16;
        for bit in 0..width {
            let byte = *self.data.get(self.at / 8)?;
            let value = (byte >> (self.at % 8)) & 1;
            code |= u16::from(value) << bit;
            self.at = self.at.checked_add(1)?;
        }
        Some(code)
    }
}

#[cfg(test)]
mod tests;
