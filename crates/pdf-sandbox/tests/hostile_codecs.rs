//! What a codec is allowed to allocate from a header a few dozen bytes long (audit 2493 Y03 and
//! Y06, ADR 4319).
//!
//! Each case is a header that states a structure the codec would size an allocation from before it
//! reads a byte of coded data: a JBIG2 halftone region's grid, a JPEG 2000 codestream's tile grid,
//! a progressive JPEG frame's coefficient planes. Each must be refused in a sentence that names the
//! bound, before the allocation: a failed allocation aborts the process that makes it, which is a
//! refusal nobody can report.
//!
//! The allocations are read off the kernel's `VmPeak`, the most address space this process has
//! held: a zeroed allocation of gigabytes is a mapping of untouched pages, which no resident-set
//! figure would see. `nextest` runs each test in a process of its own, so the peak is this test's.

#![cfg(target_os = "linux")]
#![expect(
    clippy::panic,
    reason = "test code; a test's panic fails as loudly as an assertion and names the line"
)]

use pdf_sandbox::{JpegOutput, Request, SandboxError};

/// The most address space a refused header may add to this process: the threads the decode runs
/// on and their stacks, and nothing the header sized.
const PEAK_ALLOWANCE: u64 = 256 << 20;

/// This process's `VmPeak`, in bytes.
fn peak() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status")
        .unwrap_or_else(|error| panic!("/proc/self/status: {error}"));
    let kilobytes = status
        .lines()
        .find_map(|line| line.strip_prefix("VmPeak:"))
        .and_then(|value| value.trim().strip_suffix("kB"))
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or_else(|| panic!("no VmPeak line in /proc/self/status"));
    kilobytes.saturating_mul(1024)
}

/// Asserts `refused` is an `Undecodable` naming `bound`, and that the address space it took stayed
/// inside [`PEAK_ALLOWANCE`].
fn assert_refused_by_name(
    refused: Result<pdf_sandbox::Decoded, SandboxError>,
    bound: &str,
    before: u64,
) {
    let grown = peak().saturating_sub(before);
    match refused {
        Err(SandboxError::Undecodable { detail }) => assert!(
            detail.contains(bound),
            "the refusal names its bound ({bound}): {detail}"
        ),
        // An answer's samples are not printed: a decoded grid of this size is gigabytes of text.
        Err(other) => panic!("refused by name ({bound}), but refused with {other:?}"),
        Ok(_) => panic!("refused by name ({bound}), but answered an image"),
    }
    assert!(
        grown < PEAK_ALLOWANCE,
        "the refusal took {grown} bytes of address space, past {PEAK_ALLOWANCE}"
    );
}

/// One JBIG2 segment of ISO/IEC 14492 7.2's header: a one-byte page association, no referred-to
/// segment, and `data` after its length.
fn segment(number: u32, kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = number.to_be_bytes().to_vec();
    out.push(kind);
    out.push(0);
    out.push(1);
    let length = u32::try_from(data.len()).unwrap_or_else(|_| panic!("a short segment"));
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(data);
    out
}

/// A 64 × 64 page and one immediate halftone region on it whose grid is 65 535 × 65 535 cells:
/// ISO/IEC 14492 7.4.5.1's `HGW` and `HGH`, which the codec's gray-scale decode of 6.6.5 and C.5
/// sizes an array of one value a cell from.
#[test]
fn a_halftone_grid_past_the_budget_is_refused_by_name() {
    // 7.4.8: width, height, two resolutions, flags, striping.
    let mut page = Vec::new();
    for field in [64_u32, 64, 0, 0] {
        page.extend_from_slice(&field.to_be_bytes());
    }
    page.extend_from_slice(&[0, 0, 0]);
    // 7.4.1's region segment information, then 7.4.5.1: flags, HGW, HGH, HGX, HGY, HRX, HRY.
    let mut region = Vec::new();
    for field in [64_u32, 64, 0, 0] {
        region.extend_from_slice(&field.to_be_bytes());
    }
    region.push(0);
    region.push(0);
    for field in [65_535_u32, 65_535, 0, 0] {
        region.extend_from_slice(&field.to_be_bytes());
    }
    region.extend_from_slice(&[0, 0, 0, 0]);
    let mut data = segment(0, 48, &page);
    data.extend(segment(1, 22, &region));

    let before = peak();
    let refused = pdf_sandbox::decode_here(&Request::Jbig2 {
        data: &data,
        globals: &[],
        reduction: 1,
    });
    assert_refused_by_name(refused, "halftone grid", before);
}

/// An 8192 × 8192 JPEG 2000 grid of 1 × 1 tiles: 2^26 tiles, where ISO/IEC 15444-1 A.4.2's tile
/// index admits 65 535.
#[test]
fn a_tile_grid_past_the_tile_index_is_refused_by_name() {
    let mut data = vec![0xFF, 0x4F, 0xFF, 0x51];
    // A.5.1: Lsiz, Rsiz, then Xsiz, Ysiz, XOsiz, YOsiz, XTsiz, YTsiz, XTOsiz, YTOsiz, then Csiz and
    // one component's Ssiz, XRsiz, YRsiz.
    data.extend_from_slice(&41_u16.to_be_bytes());
    data.extend_from_slice(&0_u16.to_be_bytes());
    for field in [8192_u32, 8192, 0, 0, 1, 1, 0, 0] {
        data.extend_from_slice(&field.to_be_bytes());
    }
    data.extend_from_slice(&1_u16.to_be_bytes());
    data.extend_from_slice(&[7, 1, 1]);
    data.extend_from_slice(&[0xFF, 0xD9]);

    let before = peak();
    let refused = pdf_sandbox::decode_here(&Request::Jpx {
        data: &data,
        indices: false,
    });
    assert_refused_by_name(refused, "tiles", before);
}

/// One ISO/IEC 15444-1 I.4 box: `LBox`, `TBox` and `content`.
fn jp2_box(kind: [u8; 4], content: &[u8]) -> Vec<u8> {
    let length =
        u32::try_from(content.len().saturating_add(8)).unwrap_or_else(|_| panic!("a short box"));
    let mut out = length.to_be_bytes().to_vec();
    out.extend_from_slice(&kind);
    out.extend_from_slice(content);
    out
}

/// A JP2 file whose header states sRGB through a three-column palette (I.5.3.4's `pclr`) over a
/// 2048 × 2048 codestream whose `SIZ` states 64 components (review 2313's S08, ADR 9031).
///
/// The palette's three columns are what the colour space counts, 2^22 × 3 samples, inside the
/// budget; the codec decodes every component `SIZ` states before it resolves a palette, 2^22 × 64,
/// four times past it. A palette also turns off the codec's reduced-resolution decode, so no level
/// fits and the refusal is the answer. The codec checks a component count against the colour
/// space only where no palette is stated, which is why the palette is the case to price.
#[test]
fn a_codestream_of_more_components_than_its_palette_is_priced_by_its_components() {
    const COMPONENTS: u16 = 64;
    let mut codestream = vec![0xFF, 0x4F, 0xFF, 0x51];
    // A.5.1: Lsiz, Rsiz, the eight 32-bit fields, Csiz, then each component's Ssiz, XRsiz, YRsiz.
    codestream.extend_from_slice(&(38 + 3 * COMPONENTS).to_be_bytes());
    codestream.extend_from_slice(&0_u16.to_be_bytes());
    for field in [2048_u32, 2048, 0, 0, 2048, 2048, 0, 0] {
        codestream.extend_from_slice(&field.to_be_bytes());
    }
    codestream.extend_from_slice(&COMPONENTS.to_be_bytes());
    for _ in 0..COMPONENTS {
        codestream.extend_from_slice(&[7, 1, 1]);
    }
    // A.6.1's COD: no precincts, layer progression, one layer, no component transform, no
    // decomposition level, 64 × 64 code-blocks, the 5-3 filter.
    codestream.extend_from_slice(&[0xFF, 0x52, 0, 12, 0, 0, 0, 1, 0, 0, 4, 4, 0, 1]);
    // A.6.4's QCD: no quantisation, two guard bits, one sub-band's exponent.
    codestream.extend_from_slice(&[0xFF, 0x5C, 0, 4, 0x40, 8 << 3]);
    // A.4.2's SOT for the one tile, A.4.3's SOD, and EOC: no coded data.
    codestream.extend_from_slice(&[0xFF, 0x90, 0, 10, 0, 0, 0, 0, 0, 0, 0, 1, 0xFF, 0x93]);
    codestream.extend_from_slice(&[0xFF, 0xD9]);

    // I.5.3.1's ihdr, I.5.3.3's colr (enumerated sRGB, 16), I.5.3.4's pclr of one entry in three
    // eight-bit columns.
    let mut ihdr = 2048_u32.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&2048_u32.to_be_bytes());
    ihdr.extend_from_slice(&COMPONENTS.to_be_bytes());
    ihdr.extend_from_slice(&[7, 7, 0, 0]);
    let mut header = jp2_box(*b"ihdr", &ihdr);
    header.extend(jp2_box(*b"colr", &[1, 0, 0, 0, 0, 0, 16]));
    header.extend(jp2_box(*b"pclr", &[0, 1, 3, 7, 7, 7, 0, 0, 0]));
    let mut data = jp2_box(*b"jP  ", &[0x0D, 0x0A, 0x87, 0x0A]);
    data.extend(jp2_box(*b"ftyp", b"jp2 \0\0\0\0jp2 "));
    data.extend(jp2_box(*b"jp2h", &header));
    data.extend(jp2_box(*b"jp2c", &codestream));

    let before = peak();
    let refused = pdf_sandbox::decode_here(&Request::Jpx {
        data: &data,
        indices: false,
    });
    assert_refused_by_name(refused, "in 64 channels", before);
}

/// A progressive frame of 16 384 × 16 384 pixels in four components with one empty DC scan: the
/// decoder keeps one plane of coefficients a component, two bytes each, beside the raster.
#[test]
fn a_progressive_frame_past_the_budget_is_refused_by_name_in_place() {
    let mut data = vec![0xFF, 0xD8];
    // ISO/IEC 10918-1 B.2.4.1: one quantisation table of ones.
    data.extend_from_slice(&[0xFF, 0xDB, 0, 67, 0]);
    data.extend_from_slice(&[1; 64]);
    // B.2.2: SOF2, precision 8, lines, samples a line, four components each sampled 1 × 1.
    data.extend_from_slice(&[0xFF, 0xC2, 0, 20, 8, 0x40, 0x00, 0x40, 0x00, 4]);
    for id in 1..=4 {
        data.extend_from_slice(&[id, 0x11, 0]);
    }
    // B.2.4.2: one DC table of one code.
    data.extend_from_slice(&[0xFF, 0xC4, 0, 20, 0x00, 1]);
    data.extend_from_slice(&[0; 15]);
    data.push(0);
    // B.2.3: the first DC scan over all four components, then the end of the image.
    data.extend_from_slice(&[0xFF, 0xDA, 0, 14, 4]);
    for id in 1..=4 {
        data.extend_from_slice(&[id, 0x00]);
    }
    data.extend_from_slice(&[0, 0, 0, 0xFF, 0xD9]);
    let data: std::sync::Arc<[u8]> = data.into();

    let before = peak();
    let refused = pdf_sandbox::jpeg::decode_in_place(&data, None, JpegOutput::Raster, true)
        .map(pdf_sandbox::Decoded::Jpeg);
    assert_refused_by_name(refused, "working set", before);
}

/// A 64 × 64 page and three intermediate generic regions, each 16 384 × 16 384: 2^28 pixels
/// apiece, the most one region may state, and 3 × 2^28 held at once, since ISO/IEC 14492 7.4.1
/// stores an intermediate region for a later segment to refer to and the codec keeps it for the
/// page's life (review 2493's Y03, ADR 5880).
#[test]
fn intermediate_regions_held_past_the_budget_together_are_refused_by_name() {
    // 7.4.8: width, height, two resolutions, flags, striping.
    let mut page = Vec::new();
    for field in [64_u32, 64, 0, 0] {
        page.extend_from_slice(&field.to_be_bytes());
    }
    page.extend_from_slice(&[0, 0, 0]);
    // 7.4.1's region segment information, then 7.4.6.2's flags (template 0) and 7.4.6.3's four
    // adaptive pixels, then two bytes of coded data.
    let mut region = Vec::new();
    for field in [16_384_u32, 16_384, 0, 0] {
        region.extend_from_slice(&field.to_be_bytes());
    }
    region.push(0);
    region.push(0);
    region.extend_from_slice(&[3, 0xFF, 0xFD, 0xFF, 2, 0xFE, 0xFE, 0xFE]);
    region.extend_from_slice(&[0xFF, 0xAC]);
    let mut data = segment(0, 48, &page);
    for number in 1..=3 {
        data.extend(segment(number, 36, &region));
    }
    let before = peak();
    let refused = pdf_sandbox::decode_here(&Request::Jbig2 {
        data: &data,
        globals: &[],
        reduction: 1,
    });
    assert_refused_by_name(refused, "holds at once", before);
}
