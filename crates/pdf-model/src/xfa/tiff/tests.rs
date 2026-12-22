//! Each expectation is read from TIFF 6.0 as the module's documentation states it: the files are
//! built here, field by field, so that every byte a test decodes is one the revision defines.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "a test builds its files from small constants, whose arithmetic cannot overflow"
)]

use super::{TiffError, decode};

/// The bound the tests decode under.
const BOUND: u64 = 1 << 20;

/// A field: its tag, its type (3 `SHORT`, 4 `LONG`, 5 `RATIONAL`) and its values, each a `LONG`'s
/// worth that the type narrows (a `RATIONAL` takes two).
struct Field(u16, u16, Vec<u32>);

/// A TIFF of `order` (`b"II"` or `b"MM"`) whose first IFD holds `fields` and whose strips are
/// `strips`, laid after the directory; `StripOffsets` and `StripByteCounts` are written here.
fn tiff(order: [u8; 2], mut fields: Vec<Field>, strips: &[&[u8]]) -> Vec<u8> {
    let big = &order == b"MM";
    let u16b = |value: u16| {
        if big {
            value.to_be_bytes()
        } else {
            value.to_le_bytes()
        }
    };
    let u32b = |value: u32| {
        if big {
            value.to_be_bytes()
        } else {
            value.to_le_bytes()
        }
    };
    let count = fields.len() + 2;
    let directory_end = 8 + 2 + count * 12 + 4;
    // The values too long for an entry go after the directory, then the strips.
    let mut extra: Vec<u8> = Vec::new();
    let mut strip_at = Vec::new();
    let strips_total: usize = strips.iter().map(|strip| strip.len()).sum();
    let mut sizes = Vec::new();
    for field in &fields {
        let size = if field.1 == 3 { 2 } else { 4 } * field.2.len();
        sizes.push(size);
    }
    let long_values: usize = sizes.iter().filter(|&&size| size > 4).sum::<usize>()
        + if strips.len() > 1 {
            strips.len() * 8
        } else {
            0
        };
    let mut at = directory_end + long_values;
    for strip in strips {
        strip_at.push(u32::try_from(at).expect("small"));
        at += strip.len();
    }
    let _ = strips_total;
    fields.push(Field(273, 4, strip_at));
    fields.push(Field(
        279,
        4,
        strips
            .iter()
            .map(|strip| u32::try_from(strip.len()).expect("small"))
            .collect(),
    ));
    fields.sort_by_key(|field| field.0);

    let mut out = Vec::new();
    out.extend_from_slice(&order);
    out.extend_from_slice(&u16b(42));
    out.extend_from_slice(&u32b(8));
    out.extend_from_slice(&u16b(u16::try_from(count).expect("small")));
    for Field(tag, field_type, values) in &fields {
        let mut bytes = Vec::new();
        for &value in values {
            match field_type {
                3 => bytes.extend_from_slice(&u16b(u16::try_from(value).expect("a SHORT"))),
                _ => bytes.extend_from_slice(&u32b(value)),
            }
        }
        let count = if *field_type == 5 {
            values.len() / 2
        } else {
            values.len()
        };
        out.extend_from_slice(&u16b(*tag));
        out.extend_from_slice(&u16b(*field_type));
        out.extend_from_slice(&u32b(u32::try_from(count).expect("small")));
        if bytes.len() <= 4 {
            bytes.resize(4, 0);
            out.extend_from_slice(&bytes);
        } else {
            let offset = directory_end + extra.len();
            out.extend_from_slice(&u32b(u32::try_from(offset).expect("small")));
            extra.extend_from_slice(&bytes);
        }
    }
    out.extend_from_slice(&u32b(0));
    assert_eq!(out.len(), directory_end);
    out.extend_from_slice(&extra);
    assert_eq!(
        out.len(),
        directory_end + long_values,
        "the strips land where they were placed"
    );
    for strip in strips {
        out.extend_from_slice(strip);
    }
    out
}

/// The fields of a `width` by `height` image of one sample at `bits` bits under `photometric`.
fn grey(width: u32, height: u32, bits: u32, photometric: u32) -> Vec<Field> {
    vec![
        Field(256, 4, vec![width]),
        Field(257, 4, vec![height]),
        Field(258, 3, vec![bits]),
        Field(262, 3, vec![photometric]),
    ]
}

/// The RGBA a list of grey levels is.
fn levels(levels: &[u8]) -> Vec<u8> {
    levels
        .iter()
        .flat_map(|&level| [level, level, level, 255])
        .collect()
}

/// Section 4: an eight-bit `BlackIsZero` image is its levels, 0 black; rows in strips of
/// `RowsPerStrip`, the last strip shorter.
#[test]
fn an_eight_bit_grey_image_is_its_levels_in_strips() {
    let mut fields = grey(2, 3, 8, 1);
    fields.push(Field(278, 3, vec![2]));
    let file = tiff(*b"II", fields, &[&[0, 64, 128, 255], &[10, 20]]);
    let decoded = decode(&file, BOUND).expect("decoded");
    assert_eq!((decoded.width, decoded.height), (2, 3));
    assert_eq!(decoded.rgba, levels(&[0, 64, 128, 255, 10, 20]));
    assert_eq!(decoded.resolution, None);
}

/// Section 3: a bilevel image's pixels fill each byte from its high-order bit, each row on a
/// byte boundary; `WhiteIsZero` makes 0 white and `BlackIsZero` makes it black.
#[test]
fn a_bilevel_image_reads_both_photometric_interpretations() {
    // Three pixels a row, 1 0 1, then 0 1 0; the five low bits of each byte are padding.
    let rows: &[u8] = &[0b1010_0000, 0b0101_1111];
    let white_is_zero = decode(&tiff(*b"II", grey(3, 2, 1, 0), &[rows]), BOUND).expect("decoded");
    assert_eq!(white_is_zero.rgba, levels(&[0, 255, 0, 255, 0, 255]));
    let black_is_zero = decode(&tiff(*b"II", grey(3, 2, 1, 1), &[rows]), BOUND).expect("decoded");
    assert_eq!(black_is_zero.rgba, levels(&[255, 0, 255, 0, 255, 0]));
}

/// Section 4 at two and four bits: the sample's maximum is white under `BlackIsZero`.
#[test]
fn two_and_four_bit_samples_reach_white_at_their_maximum() {
    let two = decode(&tiff(*b"II", grey(4, 1, 2, 1), &[&[0b00_01_10_11]]), BOUND).expect("decoded");
    assert_eq!(two.rgba, levels(&[0, 85, 170, 255]));
    let four = decode(&tiff(*b"II", grey(2, 1, 4, 1), &[&[0x0F]]), BOUND).expect("decoded");
    assert_eq!(four.rgba, levels(&[0, 255]));
}

/// Section 2's other byte order and section 6's RGB: `MM` reads every field most significant
/// byte first, and an RGB pixel is its three samples.
#[test]
fn a_big_endian_rgb_image_is_its_samples() {
    let fields = vec![
        Field(256, 3, vec![2]),
        Field(257, 3, vec![1]),
        Field(258, 3, vec![8, 8, 8]),
        Field(262, 3, vec![2]),
        Field(277, 3, vec![3]),
    ];
    let decoded =
        decode(&tiff(*b"MM", fields, &[&[255, 0, 0, 0, 0, 255]]), BOUND).expect("decoded");
    assert_eq!(decoded.rgba, [255, 0, 0, 255, 0, 0, 255, 255]);
}

/// Section 5: a palette image's `ColorMap` holds the reds, then the greens, then the blues, 65535
/// the maximum intensity.
#[test]
fn a_palette_image_reads_its_colour_map() {
    let mut fields = grey(2, 1, 1, 3);
    fields.push(Field(320, 3, vec![65535, 0, 0, 65535, 0, 0]));
    let decoded = decode(&tiff(*b"II", fields, &[&[0b0100_0000]]), BOUND).expect("decoded");
    assert_eq!(
        decoded.rgba,
        [255, 0, 0, 255, 0, 255, 0, 255],
        "red, then green"
    );
}

/// Section 8: `XResolution` and `YResolution` in a `ResolutionUnit` of inches (2) or centimetres
/// (3); unit 1 states no absolute size.
#[test]
fn the_resolution_is_read_in_inches_and_centimetres() {
    let at = |unit: u32, across: u32, down: u32| {
        let mut fields = grey(1, 1, 8, 1);
        fields.push(Field(282, 5, vec![across, 1]));
        fields.push(Field(283, 5, vec![down, 1]));
        fields.push(Field(296, 3, vec![unit]));
        decode(&tiff(*b"II", fields, &[&[0]]), BOUND)
            .expect("decoded")
            .resolution
    };
    assert_eq!(at(2, 300, 150), Some((300.0, 150.0)));
    assert_eq!(at(3, 100, 100), Some((254.0, 254.0)));
    assert_eq!(at(1, 300, 300), None);
}

/// Codes of `width` bits packed most significant bit first: TIFF's LZW (section 13).
fn msb_codes(codes: &[u16], width: u32) -> Vec<u8> {
    let mut bits = Vec::new();
    for &code in codes {
        for bit in (0..width).rev() {
            bits.push(u8::from(code >> bit & 1 == 1));
        }
    }
    bits.chunks(8)
        .map(|byte| {
            byte.iter()
                .chain(std::iter::repeat(&0))
                .take(8)
                .fold(0, |acc, &bit| acc << 1 | bit)
        })
        .collect()
}

/// Sections 13 and 14: an LZW strip — Clear (256), the codes, `EndOfInformation` (257), nine bits
/// each while the table is small — whose rows are horizontal differences, each sample stored as
/// its difference from the one to its left.
#[test]
fn an_lzw_strip_with_horizontal_differencing_is_undone() {
    // Levels 10, 30, 60 are stored as 10, 20, 30.
    let mut fields = grey(3, 1, 8, 1);
    fields.push(Field(259, 3, vec![5]));
    fields.push(Field(317, 3, vec![2]));
    let strip = msb_codes(&[256, 10, 20, 30, 257], 9);
    let decoded = decode(&tiff(*b"II", fields, &[&strip]), BOUND).expect("decoded");
    assert_eq!(decoded.rgba, levels(&[10, 30, 60]));
}

/// An LZW strip cut before its `EndOfInformation` code is refused whole, not drawn as far as it
/// goes.
#[test]
fn an_lzw_strip_without_its_end_code_is_refused() {
    let mut fields = grey(3, 1, 8, 1);
    fields.push(Field(259, 3, vec![5]));
    let strip = msb_codes(&[256, 10, 20], 9);
    assert_eq!(
        decode(&tiff(*b"II", fields, &[&strip]), BOUND),
        Err(TiffError::Undecoded(0))
    );
}

/// Section 9's `PackBits`: a header 0 to 127 copies `n + 1` bytes, -1 to -127 repeats the next byte
/// `1 - n` times, and -128 is no operation.
#[test]
fn a_packbits_strip_is_unpacked() {
    let mut fields = grey(6, 1, 8, 1);
    fields.push(Field(259, 3, vec![32773]));
    let strip: &[u8] = &[0x80, 0xFE, 7, 0x02, 1, 2, 3];
    let decoded = decode(&tiff(*b"II", fields, &[strip]), BOUND).expect("decoded");
    assert_eq!(decoded.rgba, levels(&[7, 7, 7, 1, 2, 3]));
}

/// Compression 8, Deflate: the strip is a zlib stream.
#[test]
fn a_deflate_strip_is_inflated() {
    use std::io::Write as _;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&[5, 6, 7, 8]).expect("in memory");
    let strip = encoder.finish().expect("in memory");
    let mut fields = grey(2, 2, 8, 1);
    fields.push(Field(259, 3, vec![8]));
    let decoded = decode(&tiff(*b"II", fields, &[&strip]), BOUND).expect("decoded");
    assert_eq!(decoded.rgba, levels(&[5, 6, 7, 8]));
}

/// Principle 3: a directory declaring more pixels than the bound is refused before a strip is
/// read — here the file holds no strip at all.
#[test]
fn a_huge_declared_size_is_refused_before_any_strip() {
    let file = tiff(*b"II", grey(100_000, 100_000, 8, 1), &[]);
    assert_eq!(
        decode(&file, BOUND),
        Err(TiffError::TooLarge(100_000, 100_000))
    );
}

/// A strip whose bytes lie past the data's end, and an uncompressed strip shorter than its rows.
#[test]
fn a_truncated_tiff_is_refused_by_name() {
    let file = tiff(*b"II", grey(2, 2, 8, 1), &[&[1, 2, 3, 4]]);
    let cut = file.get(..file.len() - 1).expect("shorter");
    assert_eq!(decode(cut, BOUND), Err(TiffError::StripOutside(0)));
    let short = tiff(*b"II", grey(2, 2, 8, 1), &[&[1, 2, 3]]);
    assert_eq!(decode(&short, BOUND), Err(TiffError::Undecoded(0)));
    assert_eq!(
        decode(b"II*\0\xFF\xFF\xFF\x7F", BOUND),
        Err(TiffError::Directory)
    );
    assert_eq!(decode(b"II+\0", BOUND), Err(TiffError::NotTiff));
}

/// What the module does not read is declined by its name: a CCITT compression, tiles, a CMYK
/// image, extra samples, and a missing `PhotometricInterpretation`.
#[test]
fn what_is_not_read_is_declined_by_name() {
    let with = |field: Field| {
        let mut fields = grey(1, 1, 8, 1);
        fields.push(field);
        decode(&tiff(*b"II", fields, &[&[0]]), BOUND)
    };
    let ccitt = with(Field(259, 3, vec![4])).expect_err("declined");
    assert_eq!(ccitt, TiffError::Compression(4));
    assert!(ccitt.to_string().contains("CCITT T.6"));
    assert_eq!(with(Field(322, 3, vec![16])), Err(TiffError::Tiled));
    assert_eq!(with(Field(338, 3, vec![2])), Err(TiffError::ExtraSamples));
    assert_eq!(
        with(Field(278, 3, vec![0])),
        Err(TiffError::Field("RowsPerStrip"))
    );
    let cmyk = decode(&tiff(*b"II", grey(1, 1, 8, 5), &[&[0]]), BOUND);
    assert_eq!(cmyk, Err(TiffError::Photometric(5)));
    let mut unstated = grey(1, 1, 8, 1);
    unstated.retain(|field| field.0 != 262);
    assert_eq!(
        decode(&tiff(*b"II", unstated, &[&[0]]), BOUND),
        Err(TiffError::Missing("PhotometricInterpretation"))
    );
}

/// Section 5: a `ColorMap` value is a `SHORT`, so one past 65535 is no intensity and the map is
/// refused rather than clamped.
#[test]
fn a_colour_map_value_past_65535_is_refused() {
    let mut fields = grey(2, 1, 1, 3);
    fields.push(Field(320, 4, vec![65536, 0, 0, 65535, 0, 0]));
    assert_eq!(
        decode(&tiff(*b"II", fields, &[&[0b0100_0000]]), BOUND),
        Err(TiffError::ColorMap)
    );
}

/// Section 8's `Orientation`: the side of the picture the first stored row and column lie on. The
/// image is stored as two rows of three, `1 2 3` and `4 5 6`, and each expectation is the picture
/// those words lay out: for 6, the first row down the right side and the first column along the top.
#[test]
fn an_orientation_turns_the_picture() {
    let expected: [(u32, u32, [u8; 6]); 8] = [
        (3, 2, [1, 2, 3, 4, 5, 6]),
        (3, 2, [3, 2, 1, 6, 5, 4]),
        (3, 2, [6, 5, 4, 3, 2, 1]),
        (3, 2, [4, 5, 6, 1, 2, 3]),
        (2, 3, [1, 4, 2, 5, 3, 6]),
        (2, 3, [4, 1, 5, 2, 6, 3]),
        (2, 3, [6, 3, 5, 2, 4, 1]),
        (2, 3, [3, 6, 2, 5, 1, 4]),
    ];
    for (orientation, (width, height, picture)) in (1..).zip(expected) {
        let mut fields = grey(3, 2, 8, 1);
        fields.push(Field(274, 3, vec![orientation]));
        // 72 samples an inch along the rows and 144 down them, which turn with the picture.
        fields.push(Field(282, 5, vec![72, 1]));
        fields.push(Field(283, 5, vec![144, 1]));
        let decoded =
            decode(&tiff(*b"II", fields, &[&[1, 2, 3, 4, 5, 6]]), BOUND).expect("decoded");
        assert_eq!(
            (decoded.width, decoded.height),
            (width, height),
            "{orientation}"
        );
        let red: Vec<u8> = decoded.rgba.iter().step_by(4).copied().collect();
        assert_eq!(red, picture, "{orientation}");
        let resolution = if orientation < 5 {
            (72.0, 144.0)
        } else {
            (144.0, 72.0)
        };
        assert_eq!(decoded.resolution, Some(resolution), "{orientation}");
    }
    let mut fields = grey(1, 1, 8, 1);
    fields.push(Field(274, 3, vec![9]));
    assert_eq!(
        decode(&tiff(*b"II", fields, &[&[1]]), BOUND),
        Err(TiffError::Orientation(9))
    );
}
