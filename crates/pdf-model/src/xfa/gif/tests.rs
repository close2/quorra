//! Each expectation is read from GIF 89a as the module's documentation states it: the streams are
//! built here, block by block, so that every byte a test decodes is one the specification defines.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "a test builds its streams from small constants, whose arithmetic cannot overflow"
)]

use super::{GifError, decode};

/// The bound the tests decode under.
const BOUND: u64 = 1 << 20;

/// Appendix F's codes for `indices`, each written as a literal — a valid stream whose table grows
/// exactly as a decoder's does — packed from the least significant bit, in sub-blocks.
fn literal_data(minimum: u8, indices: &[u8]) -> Vec<u8> {
    let clear = 1_u16 << minimum;
    let mut codes = vec![clear];
    codes.extend(indices.iter().map(|&index| u16::from(index)));
    codes.push(clear + 1);
    // The decoder adds an entry for every code after the first that follows a clear, and widens
    // its codes when the next entry no longer fits.
    let mut width = u32::from(minimum) + 1;
    let mut next = clear + 2;
    let mut bits = Vec::new();
    for (position, &code) in codes.iter().enumerate() {
        for bit in 0..width {
            bits.push(u8::from(code >> bit & 1 == 1));
        }
        if position >= 2 && position <= indices.len() {
            next += 1;
            if u32::from(next) == 1 << width && width < 12 {
                width += 1;
            }
        }
    }
    let bytes: Vec<u8> = bits
        .chunks(8)
        .map(|byte| byte.iter().rev().fold(0, |acc, &bit| acc << 1 | bit))
        .collect();
    sub_blocks(&bytes)
}

/// `bytes` in sub-blocks of at most 255, the zero-length terminator after them.
fn sub_blocks(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for block in bytes.chunks(255) {
        out.push(u8::try_from(block.len()).expect("at most 255"));
        out.extend_from_slice(block);
    }
    out.push(0);
    out
}

/// A screen `width` by `height` with a global table of `table` (2**n entries), background index
/// `background`, followed by `blocks` and the trailer.
fn gif(width: u16, height: u16, table: &[[u8; 3]], background: u8, blocks: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    let size = table.len().trailing_zeros().saturating_sub(1);
    let packed = if table.is_empty() {
        0
    } else {
        0x80 | u8::try_from(size).expect("small")
    };
    out.extend_from_slice(&[packed, background, 0]);
    out.extend(table.iter().flatten());
    for block in blocks {
        out.extend_from_slice(block);
    }
    out.push(0x3B);
    out
}

/// Section 20's image descriptor and section 22's data for an image at `(left, top)`.
fn image(
    left: u16,
    top: u16,
    width: u16,
    height: u16,
    interlaced: bool,
    indices: &[u8],
) -> Vec<u8> {
    let mut out = vec![0x2C];
    for value in [left, top, width, height] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.push(if interlaced { 0x40 } else { 0 });
    out.push(2);
    out.extend(literal_data(2, indices));
    out
}

/// Section 23's graphic control extension.
fn control(disposal: u8, delay: u16, transparent: Option<u8>) -> Vec<u8> {
    let fields = disposal << 2 | u8::from(transparent.is_some());
    let [low, high] = delay.to_le_bytes();
    vec![
        0x21,
        0xF9,
        4,
        fields,
        low,
        high,
        transparent.unwrap_or(0),
        0,
    ]
}

const BLACK_WHITE_RED_BLUE: [[u8; 3]; 4] = [[0, 0, 0], [255, 255, 255], [255, 0, 0], [0, 0, 255]];

fn rgba(colours: &[[u8; 3]]) -> Vec<u8> {
    colours
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 255])
        .collect()
}

/// Sections 18, 20 and 22: one image covering the screen is its indices through the global
/// table, row after row.
#[test]
fn a_single_image_is_its_indices_through_the_global_table() {
    let file = gif(
        2,
        2,
        &BLACK_WHITE_RED_BLUE,
        0,
        &[image(0, 0, 2, 2, false, &[0, 1, 2, 3])],
    );
    let decoded = decode(&file, BOUND).expect("decoded");
    assert_eq!((decoded.width, decoded.height, decoded.images), (2, 2, 1));
    assert_eq!(decoded.rgba, rgba(&BLACK_WHITE_RED_BLUE));
    assert!(!decoded.transparent());
    assert_eq!(decoded.aspect, None);
}

/// Appendix F's case of a code read before it is in the table: after the clear code and index 0,
/// code 6 is the entry being defined — "0" and its own first byte — so three zeros.
#[test]
fn a_code_defined_by_its_own_step_spells_the_prior_string_twice() {
    // Three-bit codes 4 (clear), 0, 6, 5 (end), packed from the low bit.
    let codes: u16 = 0b101_110_000_100;
    let mut data = vec![2];
    data.extend(sub_blocks(&codes.to_le_bytes()));
    let mut block = vec![0x2C, 0, 0, 0, 0, 3, 0, 1, 0, 0];
    block.extend(data);
    let decoded = decode(&gif(3, 1, &BLACK_WHITE_RED_BLUE, 0, &[block]), BOUND).expect("decoded");
    assert_eq!(decoded.rgba, rgba(&[[0, 0, 0]; 3]));
}

/// Section 23: the transparent index leaves the pixel unmodified, which over no background is
/// an opacity of zero.
#[test]
fn a_transparent_index_leaves_the_page_beneath() {
    let file = gif(
        2,
        1,
        &[],
        0,
        &[{
            let mut block = control(0, 0, Some(1));
            let mut img = image(0, 0, 2, 1, false, &[0, 1]);
            // A local table of four entries, since the screen has none.
            img[9] = 0x81;
            let tail = img.split_off(10);
            img.extend(BLACK_WHITE_RED_BLUE.iter().flatten());
            img.extend(tail);
            block.extend(img);
            block
        }],
    );
    let decoded = decode(&file, BOUND).expect("decoded");
    assert_eq!(decoded.rgba, [0, 0, 0, 255, 0, 0, 0, 0]);
    assert!(decoded.transparent());
}

/// Section 23 against section 18: a transparent pixel is covered by its image, so it leaves the
/// page beneath and does not take the background colour, which only a pixel no image covers takes.
#[test]
fn a_transparent_pixel_does_not_take_the_background_colour() {
    let mut block = control(0, 0, Some(1));
    block.extend(image(0, 0, 2, 1, false, &[0, 1]));
    let file = gif(3, 1, &BLACK_WHITE_RED_BLUE, 2, &[block]);
    let decoded = decode(&file, BOUND).expect("decoded");
    assert_eq!(decoded.rgba, [0, 0, 0, 255, 0, 0, 0, 0, 255, 0, 0, 255]);
}

/// Appendix E: an interlaced image's rows are stored every eighth from 0, every eighth from 4,
/// every fourth from 2, every second from 1.
#[test]
fn interlaced_rows_land_in_their_passes() {
    // Eight rows of one pixel, stored in the order 0, 4, 2, 6, 1, 3, 5, 7, each its row number
    // modulo four as an index.
    let stored = [0, 0, 2, 2, 1, 3, 1, 3];
    let file = gif(
        1,
        8,
        &BLACK_WHITE_RED_BLUE,
        0,
        &[image(0, 0, 1, 8, true, &stored)],
    );
    let decoded = decode(&file, BOUND).expect("decoded");
    let table = BLACK_WHITE_RED_BLUE;
    let expected: Vec<[u8; 3]> = (0..8).map(|row| table[row % 4]).collect();
    assert_eq!(decoded.rgba, rgba(&expected));
}

/// Section 18: a pixel no image covers takes the background colour.
#[test]
fn an_uncovered_pixel_takes_the_background_colour() {
    let file = gif(
        2,
        1,
        &BLACK_WHITE_RED_BLUE,
        2,
        &[image(1, 0, 1, 1, false, &[3])],
    );
    let decoded = decode(&file, BOUND).expect("decoded");
    assert_eq!(decoded.rgba, rgba(&[[255, 0, 0], [0, 0, 255]]));
}

/// Section 23: images with no delay between them are one picture, and the first image that
/// waits ends it — an animation is drawn as its first frame, the one shown before any wait.
#[test]
fn the_picture_is_the_images_before_the_first_wait() {
    let left = image(0, 0, 1, 1, false, &[2]);
    let right = image(1, 0, 1, 1, false, &[3]);
    let over = image(0, 0, 2, 1, false, &[1, 1]);
    let tiled = gif(
        2,
        1,
        &BLACK_WHITE_RED_BLUE,
        0,
        &[left.clone(), right.clone()],
    );
    let decoded = decode(&tiled, BOUND).expect("decoded");
    assert_eq!(decoded.images, 2);
    assert_eq!(decoded.rgba, rgba(&[[255, 0, 0], [0, 0, 255]]));

    let mut first = control(0, 10, None);
    first.extend(left);
    let animated = gif(2, 1, &BLACK_WHITE_RED_BLUE, 0, &[first, right, over]);
    let decoded = decode(&animated, BOUND).expect("decoded");
    assert_eq!(decoded.images, 1, "the second frame waits ten hundredths");
    assert_eq!(decoded.rgba, rgba(&[[255, 0, 0], [0, 0, 0]]));
}

/// Section 23's disposal methods between images that do not wait: 2 restores the area to the
/// background colour, 3 to what it was before the image.
#[test]
fn disposal_restores_the_background_or_what_was_there() {
    let base = image(0, 0, 2, 1, false, &[2, 2]);
    let mut disposed = control(2, 0, None);
    disposed.extend(image(0, 0, 1, 1, false, &[3]));
    let to_background = gif(2, 1, &BLACK_WHITE_RED_BLUE, 1, &[base.clone(), disposed]);
    let decoded = decode(&to_background, BOUND).expect("decoded");
    assert_eq!(decoded.rgba, rgba(&[[255, 255, 255], [255, 0, 0]]));

    let mut restored = control(3, 0, None);
    restored.extend(image(0, 0, 1, 1, false, &[3]));
    let to_previous = gif(2, 1, &BLACK_WHITE_RED_BLUE, 1, &[base, restored]);
    let decoded = decode(&to_previous, BOUND).expect("decoded");
    assert_eq!(decoded.rgba, rgba(&[[255, 0, 0], [255, 0, 0]]));
}

/// Section 18's pixel aspect ratio: `(n + 15) / 64`.
#[test]
fn the_pixel_aspect_ratio_is_read() {
    let mut file = gif(
        1,
        1,
        &BLACK_WHITE_RED_BLUE,
        0,
        &[image(0, 0, 1, 1, false, &[0])],
    );
    file[12] = 49;
    assert_eq!(decode(&file, BOUND).expect("decoded").aspect, Some(1.0));
}

/// Principle 3: a screen past the bound is refused before anything is allocated, and so are
/// images whose pixels together pass it.
#[test]
fn a_huge_screen_or_too_many_images_is_refused() {
    let huge = gif(60_000, 60_000, &BLACK_WHITE_RED_BLUE, 0, &[]);
    assert_eq!(
        decode(&huge, BOUND),
        Err(GifError::TooLarge(60_000, 60_000))
    );
    let one = image(0, 0, 1024, 1, false, &[0; 1024]);
    let many: Vec<Vec<u8>> = std::iter::repeat_n(one, 4).collect();
    let file = gif(1024, 1, &BLACK_WHITE_RED_BLUE, 0, &many);
    assert_eq!(decode(&file, 3 * 1024), Err(GifError::TooLarge(1024, 1)));
}

/// A stream cut short, data that ends before the image's last pixel, an image outside the screen,
/// a stream with no image, and a minimum code size Appendix F does not admit.
#[test]
fn hostile_streams_are_refused_by_name() {
    let file = gif(
        2,
        2,
        &BLACK_WHITE_RED_BLUE,
        0,
        &[image(0, 0, 2, 2, false, &[0, 1, 2, 3])],
    );
    assert_eq!(
        decode(file.get(..20).expect("shorter"), BOUND),
        Err(GifError::Short)
    );
    let few = gif(
        2,
        2,
        &BLACK_WHITE_RED_BLUE,
        0,
        &[image(0, 0, 2, 2, false, &[0, 1])],
    );
    assert_eq!(decode(&few, BOUND), Err(GifError::Undecoded));
    let outside = gif(
        2,
        2,
        &BLACK_WHITE_RED_BLUE,
        0,
        &[image(1, 1, 2, 2, false, &[0; 4])],
    );
    assert_eq!(decode(&outside, BOUND), Err(GifError::Outside));
    assert_eq!(
        decode(&gif(1, 1, &BLACK_WHITE_RED_BLUE, 0, &[]), BOUND),
        Err(GifError::NoImage)
    );
    let mut wide = image(0, 0, 1, 1, false, &[0]);
    wide[10] = 12;
    assert_eq!(
        decode(&gif(1, 1, &BLACK_WHITE_RED_BLUE, 0, &[wide]), BOUND),
        Err(GifError::CodeSize(12))
    );
    assert_eq!(decode(b"GIF88a", BOUND), Err(GifError::NotGif));
}
