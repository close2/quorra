//! Each expectation is read from the structures the module's documentation names, or from XFA
//! 3.3's own example of a BMP (page 147, Example 4.27).

use super::{Bitmap, BmpError, decode};

/// The bound the tests decode under.
const BOUND: u64 = 1 << 20;

/// XFA 3.3's Example 4.27: "a raster scan of a black circle within a square black frame".
const EXAMPLE_4_27: &str = "\
Qk1uAQAAAAAAAD4AAAAoAAAAJgAAACYAAAABAAEAAAAAADABAADYDgAA2A4AAAIAAAAAAAAAAAAA
AP///wD//////AAAAP/////8AAAA//////wAAAD//////AAAAP/////8AAAA//////wAAAD8AAAA
/AAAAP38AH78AAAA/fAAHvwAAAD9wAAG/AAAAP2AAAb8AAAA/QAAAvwAAAD9AAAC/AAAAPwAAAD8
AAAA/AAAAPwAAAD8AAAA/AAAAPwAAAD8AAAA/AAAAPwAAAD8AAAA/AAAAPwAAAD8AAAA/AAAAPwA
AAD8AAAA/AAAAPwAAAD8AAAA/AAAAPwAAAD9AAAC/AAAAP0AAAL8AAAA/YAABvwAAAD9wAAG/AAA
AP3gAA78AAAA/fAAHvwAAAD9/AB+/AAAAPwAAAD8AAAA//////wAAAD//////AAAAP/////8AAAA
//////wAAAD//////AAAAP/////8AAAA";

/// RFC 2045's base64, white space skipped: each four characters three bytes, the last group's
/// shorter.
fn unbase64(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let sextets: Vec<u32> = text
        .bytes()
        .filter_map(|character| ALPHABET.iter().position(|&letter| letter == character))
        .map(|sextet| u32::try_from(sextet).expect("under 64"))
        .collect();
    let mut bytes = Vec::new();
    for group in sextets.chunks(4) {
        let bits = group
            .iter()
            .chain(std::iter::repeat(&0))
            .take(4)
            .fold(0_u32, |bits, &sextet| bits.wrapping_shl(6) | sextet);
        let kept = group.len().saturating_sub(1);
        bytes.extend(bits.to_be_bytes().iter().skip(1).take(kept));
    }
    bytes
}

/// A file: the file header stating `offset`, a `BITMAPINFOHEADER` of `width` by `height` at
/// `depth` bits stating `colours` entries, then `rest` (the table and the rows).
fn file(
    offset: u32,
    (width, height): (i32, i32),
    depth: u16,
    colours: u32,
    rest: &[u8],
) -> Vec<u8> {
    let mut bytes = b"BM".to_vec();
    let size = u32::try_from(rest.len().saturating_add(54)).expect("a test file is small");
    bytes.extend(size.to_le_bytes());
    // bfReserved1 and bfReserved2.
    bytes.extend([0; 4]);
    bytes.extend(offset.to_le_bytes());
    bytes.extend(40_u32.to_le_bytes());
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(depth.to_le_bytes());
    for field in [0_u32, 0, 3780, 3780, colours, 0] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend(rest);
    bytes
}

/// The RGBA of the pixel at column `x` and row `y` from the top.
fn at(bitmap: &Bitmap, x: u32, y: u32) -> [u8; 4] {
    let pixel = y.saturating_mul(bitmap.width).saturating_add(x);
    let pixel = usize::try_from(pixel).expect("small");
    *bitmap
        .rgba
        .as_chunks::<4>()
        .0
        .get(pixel)
        .expect("inside the bitmap")
}

/// Writes `value` at `at` in a file built by [`file`].
fn set(bytes: &mut [u8], at: usize, value: u8) {
    *bytes.get_mut(at).expect("inside the headers") = value;
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

#[test]
fn the_specifications_example_is_a_black_circle_in_a_square_black_frame() {
    let bitmap = decode(&unbase64(EXAMPLE_4_27), BOUND).expect("decodes");
    // biWidth and biHeight 38, biXPelsPerMeter and biYPelsPerMeter 3800, bfOffBits 62: the
    // file header, the 40-byte header and a two-entry table, black then white.
    assert_eq!((bitmap.width, bitmap.height), (38, 38));
    assert_eq!(bitmap.resolution, Some((3800.0 * 0.0254, 3800.0 * 0.0254)));
    assert!(!bitmap.offset_unstated);
    // A clear bit is the first entry (black), a set bit the second (white).
    assert_eq!(at(&bitmap, 0, 0), WHITE, "outside the frame");
    assert_eq!(at(&bitmap, 6, 6), BLACK, "the frame's corner");
    assert_eq!(at(&bitmap, 31, 31), BLACK, "the frame's opposite corner");
    assert_eq!(at(&bitmap, 32, 32), WHITE, "outside the frame again");
    assert_eq!(
        at(&bitmap, 7, 7),
        WHITE,
        "inside the frame, outside the circle"
    );
    assert_eq!(at(&bitmap, 19, 19), BLACK, "the circle's centre");
}

/// Two by two at 24 bits: each row six bytes of blue, green, red and two of padding.
const ROWS_2X2: [u8; 16] = [
    255, 0, 0, 0, 255, 0, 0, 0, // stored first: blue, green
    0, 0, 255, 255, 255, 255, 0, 0, // stored second: red, white
];

#[test]
fn a_positive_height_stores_the_bottom_row_first() {
    let bitmap = decode(&file(54, (2, 2), 24, 0, &ROWS_2X2), BOUND).expect("decodes");
    assert_eq!(
        bitmap.rgba,
        [[255, 0, 0, 255], WHITE, [0, 0, 255, 255], [0, 255, 0, 255]].concat()
    );
}

#[test]
fn a_negative_height_stores_the_top_row_first() {
    let bitmap = decode(&file(54, (2, -2), 24, 0, &ROWS_2X2), BOUND).expect("decodes");
    assert_eq!(bitmap.height, 2);
    assert_eq!(
        bitmap.rgba,
        [[0, 0, 255, 255], [0, 255, 0, 255], [255, 0, 0, 255], WHITE].concat()
    );
}

#[test]
fn four_and_eight_bit_indices_read_the_high_order_bits_first() {
    // A three-entry table: red, green, blue as RGBQUADs.
    let table = [0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0];
    let mut four = table.to_vec();
    four.extend([0x12, 0, 0, 0]);
    let bitmap = decode(&file(54 + 12, (2, 1), 4, 3, &four), BOUND).expect("decodes");
    assert_eq!(bitmap.rgba, [[0, 255, 0, 255], [0, 0, 255, 255]].concat());
    let mut eight = table.to_vec();
    eight.extend([2, 0, 0, 0]);
    let bitmap = decode(&file(54 + 12, (1, 1), 8, 3, &eight), BOUND).expect("decodes");
    assert_eq!(bitmap.rgba, [0, 0, 255, 255]);
}

#[test]
fn a_stated_offset_of_zero_reads_the_bits_after_the_table_and_says_so() {
    let bitmap = decode(&file(0, (2, 2), 24, 0, &ROWS_2X2), BOUND).expect("decodes");
    assert!(bitmap.offset_unstated);
    assert_eq!(at(&bitmap, 0, 0), [255, 0, 0, 255]);
}

#[test]
fn the_last_rows_padding_is_not_read() {
    let bitmap = decode(
        &file(54, (2, 2), 24, 0, ROWS_2X2.get(..14).expect("fourteen")),
        BOUND,
    )
    .expect("decodes");
    assert_eq!(at(&bitmap, 1, 0), WHITE);
    assert_eq!(
        decode(
            &file(54, (2, 2), 24, 0, ROWS_2X2.get(..13).expect("thirteen")),
            BOUND
        ),
        Err(BmpError::Short)
    );
}

#[test]
fn what_is_not_read_is_declined_by_name() {
    let mut rle = file(54, (2, 2), 8, 0, &ROWS_2X2);
    set(&mut rle, 30, 1);
    assert_eq!(decode(&rle, BOUND), Err(BmpError::Compression(1)));
    assert!(BmpError::Compression(1).to_string().contains("BI_RLE8"));
    let mut v5 = file(54, (2, 2), 24, 0, &ROWS_2X2);
    set(&mut v5, 14, 124);
    assert_eq!(decode(&v5, BOUND), Err(BmpError::Header(124)));
    assert!(BmpError::Header(124).to_string().contains("BITMAPV5HEADER"));
    assert_eq!(
        decode(&file(54, (2, 2), 32, 0, &[0; 16]), BOUND),
        Err(BmpError::Depth(32))
    );
    let mut planes = file(54, (2, 2), 24, 0, &ROWS_2X2);
    set(&mut planes, 26, 2);
    assert_eq!(decode(&planes, BOUND), Err(BmpError::Planes(2)));
    assert_eq!(decode(b"GIF89a", BOUND), Err(BmpError::Headers));
    assert_eq!(decode(b"GIF89a--------", BOUND), Err(BmpError::NotBmp));
}

#[test]
fn a_bitmap_past_the_bound_or_beside_its_table_is_refused() {
    assert_eq!(
        decode(&file(54, (2, 2), 24, 0, &ROWS_2X2), 3),
        Err(BmpError::TooLarge(2, 2))
    );
    assert_eq!(
        decode(&file(54, (0, 2), 24, 0, &ROWS_2X2), BOUND),
        Err(BmpError::Size(0, 2))
    );
    // A two-entry table stated at 54 would put the bits on it.
    assert_eq!(
        decode(&file(54, (8, 1), 1, 2, &[0; 12]), BOUND),
        Err(BmpError::Offset(54))
    );
    assert_eq!(
        decode(&file(62, (8, 1), 1, 3, &[0; 16]), BOUND),
        Err(BmpError::Table(3, 1))
    );
    // A one-entry table and an index of 1.
    assert_eq!(
        decode(&file(58, (1, 1), 1, 1, &[0, 0, 0, 0, 0x80, 0, 0, 0]), BOUND),
        Err(BmpError::Index(1, 1))
    );
}
