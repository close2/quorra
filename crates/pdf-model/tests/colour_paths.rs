//! One colour, drawn every way a PDF can draw it, must come out the same.
//!
//! This is the test that would have caught the defect it was written for. A `DeviceCMYK`
//! colour reaches the page by three routes — the `k` operator, `scn` in a `DeviceCMYK`
//! space, and the samples of a CMYK image — and each had its own conversion. They
//! disagreed: `0.5 0 0 0.5 k` produced a red channel of 0.25 where the identical colour
//! set through `scn` produced 0.0.
//!
//! Nothing about the rendered page reveals that. Each drawing looks like a plausible
//! colour; they are simply not the *same* colour, and which one you get depends on how
//! the producer happened to write the file.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test code: a malformed fixture or an out-of-range pixel should fail loudly, \
              the fixtures are small enough that no index can overflow, and the ICC \
              fixture's constants are written as the fixed-point values it encodes"
)]

use std::fmt::Write as _;

use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

const GENEROUS: u64 = 1 << 30;

/// Builds a one-page PDF from a content stream and an optional extra object.
fn pdf_with(extra: &str, resources: &str, content: &str) -> Vec<u8> {
    pdf_with_catalog(extra, "", resources, content)
}

/// The same, with extra entries in the document catalog.
fn pdf_with_catalog(extra: &str, catalog: &str, resources: &str, content: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R {catalog} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] \
         /Resources << {resources} >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         {extra}",
        content.len().saturating_add(1)
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        if object.trim().is_empty() {
            continue;
        }
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Renders a fixture and returns every pixel of it.
fn raster_of(bytes: Vec<u8>) -> Vec<u8> {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "the fixture should draw completely: {:?}",
        interpretation.unsupported
    );
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported")
        .data
        .clone()
}

/// Renders a fixture and returns the colour at its centre.
fn centre_colour(bytes: Vec<u8>) -> (u8, u8, u8) {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "the fixture should draw completely: {:?}",
        interpretation.unsupported
    );
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let at = ((10 * raster.width) + 10) as usize * 4;
    (raster.data[at], raster.data[at + 1], raster.data[at + 2])
}

/// A colour chosen so that the conversions that used to disagree, disagree loudly.
///
/// With `c + k` at exactly 1.0, the additive formula clips to black while the
/// multiplicative one gives a quarter intensity — the widest gap the two produced.
const C: f32 = 0.5;
const M: f32 = 0.0;
const Y: f32 = 0.0;
const K: f32 = 0.5;

#[test]
fn a_cmyk_colour_is_the_same_however_it_is_drawn() {
    // Route one: the `k` operator, which sets space and colour together.
    let by_operator = centre_colour(pdf_with(
        "",
        "",
        &format!("{C} {M} {Y} {K} k 0 0 20 20 re f"),
    ));

    // Route two: an explicit DeviceCMYK space and `scn`.
    let by_scn = centre_colour(pdf_with(
        "",
        "",
        &format!("/DeviceCMYK cs {C} {M} {Y} {K} scn 0 0 20 20 re f"),
    ));

    // Route three: a one-pixel DeviceCMYK image stretched over the page. Written as
    // ASCII hex so the fixture stays readable.
    let samples = format!(
        "{:02X}{:02X}{:02X}{:02X}>",
        (C * 255.0) as u8,
        (M * 255.0) as u8,
        (Y * 255.0) as u8,
        (K * 255.0) as u8
    );
    let image = format!(
        "5 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Filter /ASCIIHexDecode \
         /Length {} >>\nstream\n{samples}\nendstream\nendobj\n",
        samples.len()
    );
    let by_image = centre_colour(pdf_with(
        &image,
        "/XObject << /Im0 5 0 R >>",
        "q 20 0 0 20 0 0 cm /Im0 Do Q",
    ));

    assert_eq!(
        by_operator, by_scn,
        "the `k` operator and `scn` in DeviceCMYK must agree"
    );
    // An image's samples are eight-bit, so they cannot express 0.5 exactly; one level of
    // difference is quantisation rather than a second conversion.
    for (a, b) in [
        (by_operator.0, by_image.0),
        (by_operator.1, by_image.1),
        (by_operator.2, by_image.2),
    ] {
        assert!(
            a.abs_diff(b) <= 2,
            "a CMYK image must use the same conversion as a fill: {by_operator:?} against \
             {by_image:?}"
        );
    }
}

/// A fourth route to the same colour: a `DCTDecode` image whose codestream is CMYK.
///
/// # Why this is a colour test and not an image test
///
/// `zune-jpeg` converts a four-component codestream to RGB by default, with a formula of its
/// own — `(1 − C)(1 − K)` over samples it takes to be stored inverted, which is the convention
/// a *standalone* Adobe CMYK JPEG follows. That is a second place a colour becomes a pixel,
/// which this file exists to forbid, and it is not what a PDF says: §8.9.5.2's `/Decode` array
/// states a sample's meaning, its Table 88 default for `DeviceCMYK` is the identity, and
/// §7.4.8 defers to Adobe Technical Note #5116 for which *markers* to honour and for the
/// YCbCr/YCCK transform — not for the polarity of a sample.
///
/// `cmykjpeg.pdf` is the corpus witness. Its image carries the Adobe APP14 marker with
/// transform 0, no `/Decode`, and ordinary CMYK samples; read as inverted, its sky comes out
/// black while all four references draw a photograph (ADR 0149). The oracle cannot fail on it
/// — the references disagree among themselves about `DeviceCMYK` (ADR 0048) so the verdict is
/// `ambiguous` either way — and it was the ambiguous ranking that named it.
///
/// The sample asserted on is the codestream's first, read out of the file by two decoders
/// that are not ours: `(122, 55, 14, 1)`, which `ImageMagick` and PIL both report as the
/// complement `(133, 200, 241, 254)` because both apply the standalone-JPEG inversion. The
/// expected pixel is what `ColourSpace::to_rgb` makes of it — the same function every other
/// route in this file goes through — and the inverted reading is nowhere near it.
///
/// The image raster is taken from the display list rather than from a rendered page, so that
/// nothing here depends on how a 200x150 image is resampled onto a letter page.
#[test]
fn a_cmyk_jpegs_samples_are_the_colour_spaces_and_not_the_decoders() {
    let root =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    if !root.is_dir() {
        println!("skipped: the pdf.js corpus submodule is not checked out");
        return;
    }
    let path = root.join("cmykjpeg.pdf");
    let Ok(bytes) = std::fs::read(&path) else {
        panic!("the corpus is present but {} is missing", path.display());
    };
    let document = Document::open(bytes).expect("cmykjpeg.pdf opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "cmykjpeg.pdf page one draws completely: {:?}",
        interpretation.unsupported
    );

    let image = interpretation
        .display_list
        .commands()
        .iter()
        .find_map(|command| match command {
            pdf_render::Command::Image { image, .. } => Some(image),
            _ => None,
        })
        .expect("the page draws one image");
    // The samples as the file states them: this image carries no mask, so the identity
    // placement asks for nothing the decode did not already produce.
    let image = image.at(pdf_render::Transform::IDENTITY);
    let top_left = (image.data[0], image.data[1], image.data[2]);

    let stored = [122.0 / 255.0, 55.0 / 255.0, 14.0 / 255.0, 1.0 / 255.0];
    let expected = pdf_model::colour::ColourSpace::Cmyk.to_rgb(&stored);
    let expected = (
        (expected.r * 255.0).round() as u8,
        (expected.g * 255.0).round() as u8,
        (expected.b * 255.0).round() as u8,
    );
    for (a, b) in [
        (top_left.0, expected.0),
        (top_left.1, expected.1),
        (top_left.2, expected.2),
    ] {
        assert!(
            a.abs_diff(b) <= 1,
            "a CMYK JPEG's first sample must reach the raster through ColourSpace::to_rgb: \
             got {top_left:?}, the clause's reading is {expected:?}, and the inverted one is \
             black"
        );
    }
}

/// The same, for grey — which is a pass-through and so should be exact everywhere.
#[test]
fn a_grey_is_the_same_however_it_is_drawn() {
    let by_operator = centre_colour(pdf_with("", "", "0.25 g 0 0 20 20 re f"));
    let by_scn = centre_colour(pdf_with("", "", "/DeviceGray cs 0.25 scn 0 0 20 20 re f"));

    let image = "5 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
                 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode \
                 /Length 3 >>\nstream\n40>\nendstream\nendobj\n";
    let by_image = centre_colour(pdf_with(
        image,
        "/XObject << /Im0 5 0 R >>",
        "q 20 0 0 20 0 0 cm /Im0 Do Q",
    ));

    assert_eq!(by_operator, by_scn);
    assert_eq!(
        by_operator, by_image,
        "0.25 of 255 is 63.75, which rounds to the image's 0x40"
    );
}

/// §8.6.4.2's own numbers: "0.0 corresponds to black, 1.0 to white, and intermediate values to
/// different gray levels" — one component, so a level of 0.2 is 51 of 255 in every channel and
/// 0.6 is 153, both exact.
///
/// The clause's EXAMPLE is encoded as written for the stroking side — `/DeviceGray CS gray SC`
/// against `gray G`, "[s]et both in one operation" — and its last sentence on both sides:
/// "Setting either current colour space to DeviceGray shall initialise the corresponding current
/// colour to 0.0", so a white set before the `CS` or `cs` does not survive it.
#[test]
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.6.4.2 verbatim, and a quotation is not marked up"
)]
fn a_grey_level_is_its_fraction_of_white_and_selecting_the_space_starts_it_at_black() {
    let fill = |content: &str| centre_colour(pdf_with("", "", content));
    let stroke = |colour: &str| fill(&format!("{colour} 20 w 0 10 m 20 10 l S"));

    assert_eq!(fill("0 g 0 0 20 20 re f"), (0, 0, 0), "0.0 is black");
    assert_eq!(fill("1 g 0 0 20 20 re f"), (255, 255, 255), "1.0 is white");
    assert_eq!(fill("0.2 g 0 0 20 20 re f"), (51, 51, 51));
    assert_eq!(
        fill("/DeviceGray cs 0.6 sc 0 0 20 20 re f"),
        (153, 153, 153)
    );

    assert_eq!(
        stroke("/DeviceGray CS 0.6 SC"),
        (153, 153, 153),
        "the EXAMPLE's first form"
    );
    assert_eq!(stroke("0.6 G"), (153, 153, 153), "and its second");

    assert_eq!(
        fill("1 g /DeviceGray cs 0 0 20 20 re f"),
        (0, 0, 0),
        "cs initialises the nonstroking colour to 0.0"
    );
    assert_eq!(
        stroke("1 G /DeviceGray CS"),
        (0, 0, 0),
        "CS initialises the stroking colour to 0.0"
    );
}

/// `/DefaultCMYK` replaces the device space, as the specification requires.
///
/// ISO 32000-2 §8.6.5.6: when a device colour space is selected, the resources'
/// `/ColorSpace` dictionary is checked for the matching `Default` entry, and "if such an
/// entry is present, its value **shall** be used as the colour space for the operation
/// currently being performed". A document uses this to say what press its `DeviceCMYK`
/// means; a reader that ignores it renders those pages in the wrong colours and has no
/// way of knowing.
#[test]
fn a_default_colour_space_replaces_the_device_space() {
    // A `/DefaultCMYK` that maps every ink to a fixed green, through a Separation-style
    // tint transform, so the substitution is unmistakable in the output.
    let space = "5 0 obj\n[/DeviceN [/C /M /Y /K] /DeviceRGB 6 0 R]\nendobj\n\
                 6 0 obj\n<< /FunctionType 2 /Domain [0 1 0 1 0 1 0 1] \
                 /C0 [0 1 0] /C1 [0 1 0] /N 1 >>\nendobj\n";
    let with_default = centre_colour(pdf_with(
        space,
        "/ColorSpace << /DefaultCMYK 5 0 R >>",
        "1 0 0 0 k 0 0 20 20 re f",
    ));
    assert_eq!(
        with_default,
        (0, 255, 0),
        "the document's /DefaultCMYK must be used in place of DeviceCMYK"
    );

    // Without the entry the same content is process cyan, as before.
    let without = centre_colour(pdf_with("", "", "1 0 0 0 k 0 0 20 20 re f"));
    assert_eq!(
        without,
        (0, 159, 228),
        "and DeviceCMYK is unaffected otherwise"
    );
}

/// An `ICCBased` space uses its `/Alternate` rather than a guess from `/N`.
#[test]
fn an_icc_space_prefers_its_stated_alternate() {
    // Three components, so a guess from /N would say DeviceRGB. The /Alternate says the
    // profile stands in for a Lab space instead, and that is what the producer meant.
    let profile = "5 0 obj\n<< /N 3 /Alternate [/Lab << /Range [-100 100 -100 100] >>] \
                   /Length 0 >>\nstream\n\nendstream\nendobj\n";
    let colour = centre_colour(pdf_with(
        profile,
        "/ColorSpace << /CS0 [/ICCBased 5 0 R] >>",
        "/CS0 cs 100 0 0 scn 0 0 20 20 re f",
    ));
    // L* of 100 with no a* or b* is white; read as DeviceRGB it would be pure red.
    assert!(
        colour.0 > 250 && colour.1 > 250 && colour.2 > 250,
        "expected Lab white, got {colour:?} — /Alternate was ignored"
    );
}

/// A `'Lab '` data colour space profile whose output depends on `L*` alone.
///
/// Three inputs, three outputs, two grid points an axis: the four corners with `L*` at the
/// bottom of its range are the connection space's black and the four at the top are D50 white,
/// so `a*` and `b*` reach the table and do not move it. That leaves the only variable the one
/// ISO 32000-2 §8.6.5.5 Table 68 gives a range other than the unit interval.
fn lab_data_profile() -> Vec<u8> {
    // D50 white in the `u1Fixed15` encoding a lookup table's XYZ output uses.
    let white: [u16; 3] = [31596, 32768, 27030];
    let mut clut = vec![0u16; 8 * 3];
    for corner in 4..8 {
        clut[corner * 3..corner * 3 + 3].copy_from_slice(&white);
    }

    let mut header = vec![0u8; 128];
    header[8] = 2;
    header[16..20].copy_from_slice(b"Lab ");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");

    let mut tag = Vec::new();
    tag.extend_from_slice(b"mft2");
    tag.extend_from_slice(&[0; 4]);
    tag.extend_from_slice(&[3, 3, 2, 0]); // three in, three out, two grid points
    for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
        tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
    }
    tag.extend_from_slice(&2u16.to_be_bytes());
    tag.extend_from_slice(&2u16.to_be_bytes());
    for _ in 0..3 {
        for value in [0u16, 0xFFFF] {
            tag.extend_from_slice(&value.to_be_bytes());
        }
    }
    for value in &clut {
        tag.extend_from_slice(&value.to_be_bytes());
    }
    for _ in 0..3 {
        for value in [0u16, 0xFFFF] {
            tag.extend_from_slice(&value.to_be_bytes());
        }
    }

    let mut out = header;
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(b"A2B1");
    out.extend_from_slice(&144u32.to_be_bytes());
    out.extend_from_slice(&(tag.len() as u32).to_be_bytes());
    out.extend_from_slice(&tag);
    out
}

/// An `ICCBased` space over [`lab_data_profile`], with whatever `/Range` the caller states.
fn lab_icc_page(range: &str, content: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in lab_data_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    let profile = format!(
        "5 0 obj\n<< /N 3 {range} /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\n\
         endstream\nendobj\n",
        hex.len().saturating_add(1)
    );
    pdf_with(
        &profile,
        "/ColorSpace << /CS0 [/ICCBased 5 0 R] >>",
        content,
    )
}

/// Table 65's `/Range` is read, and an absent one leaves Table 68's ranges standing.
///
/// ISO 32000-2 §8.6.5.5 states the range twice. The prose under Table 67 says it "is a function
/// of the colour space specified by the profile and is indicated in the ICC specification" and
/// Table 68 prints it — "𝐿 ∗ : [0 100] ; a ∗ and 𝑏 ∗ : [-128 127]" — while Table 65's `/Range`
/// is the file's restatement of the same thing: "[t]hese values shall match the information in
/// the ICC profile".
///
/// `L* = 50` is the operand that tells one reading from another. Over Table 68's range it is
/// half way up this profile's only axis, which is half of D50 white in XYZ and therefore linear
/// sRGB 0.5 in every channel — `1.055 × 0.5^(1/2.4) − 0.055`, or 188 of 255. Over a stated
/// `/Range` of `[0 50 …]` the same operand is the top of the table and the pixel is white.
#[test]
fn an_icc_spaces_range_decides_what_its_operands_mean() {
    let content = "/CS0 cs 50 0 0 scn 0 0 20 20 re f";
    let default = centre_colour(lab_icc_page("", content));
    assert!(
        default.0.abs_diff(188) <= 1
            && default.1.abs_diff(188) <= 1
            && default.2.abs_diff(188) <= 1,
        "half of Table 68's L* range is half the white point, got {default:?}"
    );

    let stated = centre_colour(lab_icc_page("/Range [0 50 -128 127 -128 127]", content));
    assert!(
        stated.0 > 250 && stated.1 > 250 && stated.2 > 250,
        "a stated range of [0 50] puts L* = 50 at the top of the table, got {stated:?}"
    );
}

/// A profile a resource dictionary writes in place, selected again, is the same space and starts
/// at its initial colour again.
///
/// ISO 32000-2 §8.6.8 has `cs` and `CS` "also set the current colour to its initial value, which
/// depends on the colour space", and for an `ICCBased` space that value is every component at 0,
/// or the nearest value its range admits — `L* = 0` here, the connection space's black. The page
/// selects `/CS0` three times, so the second and third selections are the interpreter's memo of
/// the first (`Interpreter::icc_spaces`, ADR 1813): the left half is filled at the colour the
/// second selection starts at, and the right half at `L* = 50` after the third, which must be the
/// 188 of [`an_icc_spaces_range_decides_what_its_operands_mean`] that the first selection draws.
#[test]
fn a_profile_selected_again_starts_at_its_initial_colour_and_reads_its_operands_as_before() {
    let raster = raster_of(lab_icc_page(
        "",
        "/CS0 cs 50 0 0 scn 0 0 20 20 re f \
         /CS0 cs 0 0 10 20 re f \
         /CS0 cs 50 0 0 scn 10 0 10 20 re f",
    ));
    let pixel = |column: usize| {
        let at = (10 * 20 + column) * 4;
        (raster[at], raster[at + 1], raster[at + 2])
    };
    assert_eq!(
        pixel(5),
        (0, 0, 0),
        "the space selected again starts at L* = 0"
    );
    let right = pixel(15);
    assert!(
        right.0.abs_diff(188) <= 1 && right.1.abs_diff(188) <= 1 && right.2.abs_diff(188) <= 1,
        "L* = 50 after the third selection is half the white point, got {right:?}"
    );
}

/// Table 88's default `/Decode` for an `ICCBased` image is the profile's own range.
///
/// Table 88's row for the family is one sentence: the default is the "[s]ame as the value of
/// Range in the ICC profile of the image's colour space".
///
/// The image states no `/Decode`, so the default decides what a sample means. Over the range
/// §8.6.5.5 gives a `'Lab '` profile a mid sample is `L*` half way up its axis, which is the
/// 188 the operand of the same value draws; over the unit interval every `ICCBased` space used
/// to get, it is `L* = 0.5` and the pixel is black. The `a*` and `b*` samples reach the table
/// and do not move it, which is what [`lab_data_profile`] is built for.
#[test]
fn an_icc_images_default_decode_is_the_profiles_range() {
    let mut hex = String::new();
    for byte in lab_data_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    let objects = format!(
        "5 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace [/ICCBased 6 0 R] /BitsPerComponent 8 /Filter /ASCIIHexDecode \
         /Length 7 >>\nstream\n808080>\nendstream\nendobj\n\
         6 0 obj\n<< /N 3 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream\n\
         endobj\n",
        hex.len().saturating_add(1)
    );
    let by_image = centre_colour(pdf_with(
        &objects,
        "/XObject << /Im0 5 0 R >>",
        "q 20 0 0 20 0 0 cm /Im0 Do Q",
    ));
    // 0x80 of 0xFF is 0.50196 of the range, so `L*` is 50.196 and the linear light 0.50196;
    // sRGB's transfer makes that 0.73648, or 188 of 255.
    assert!(
        by_image.0.abs_diff(188) <= 1
            && by_image.1.abs_diff(188) <= 1
            && by_image.2.abs_diff(188) <= 1,
        "a mid sample over Table 68's L* range, got {by_image:?}"
    );
}

/// A CMYK profile built to say one thing, so a test can tell whether it was consulted.
///
/// Four input channels and two grid points per channel, which makes the table exactly the
/// sixteen ink corners — the same shape as the fallback it is replacing. Corner eight is
/// pure cyan, and it is set to the XYZ that sRGB renders as full green, a colour no press
/// makes and the fallback table never produces. Full ink is set to zero so the profile
/// reaches true black and needs no compensation, keeping the expected value exact.
fn green_cyan_profile() -> Vec<u8> {
    // XYZ, D50, of sRGB's green primary, in the `u1Fixed15` encoding lookup tables use.
    let green: [u16; 3] = [12620, 23491, 3182];
    let mut clut = vec![0u16; 16 * 3];
    clut[8 * 3..8 * 3 + 3].copy_from_slice(&green);

    let mut header = vec![0u8; 128];
    header[8] = 2;
    header[16..20].copy_from_slice(b"CMYK");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");

    let mut tag = Vec::new();
    tag.extend_from_slice(b"mft2");
    tag.extend_from_slice(&[0; 4]);
    tag.extend_from_slice(&[4, 3, 2, 0]); // four in, three out, two grid points
    for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
        tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
    }
    tag.extend_from_slice(&2u16.to_be_bytes());
    tag.extend_from_slice(&2u16.to_be_bytes());
    for _ in 0..4 {
        for value in [0u16, 0xFFFF] {
            tag.extend_from_slice(&value.to_be_bytes());
        }
    }
    for value in &clut {
        tag.extend_from_slice(&value.to_be_bytes());
    }
    for _ in 0..3 {
        for value in [0u16, 0xFFFF] {
            tag.extend_from_slice(&value.to_be_bytes());
        }
    }

    let mut out = header;
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(b"A2B1");
    out.extend_from_slice(&144u32.to_be_bytes());
    out.extend_from_slice(&(tag.len() as u32).to_be_bytes());
    out.extend_from_slice(&tag);
    out
}

/// Objects five and six: an output intent whose profile is [`green_cyan_profile`].
fn output_intent_objects() -> String {
    let mut hex = String::new();
    for byte in green_cyan_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    format!(
        "5 0 obj\n<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (test) \
         /DestOutputProfile 6 0 R >>\nendobj\n\
         6 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream\n\
         endobj\n",
        hex.len().saturating_add(1)
    )
}

/// An output intent says what the document's device colours mean.
///
/// ISO 32000-2 §14.11.5: an output intent's `/DestOutputProfile` is "an ICC profile stream
/// defining the transformation from the PDF document's source colours to output device
/// colourants", and §8.6.5.7 NOTE 3 names it as the one thing in a PDF that can describe
/// the calibration its device colours were prepared for. A document that carries one has
/// said what its `DeviceCMYK` means, and guessing instead renders it in the wrong colours.
#[test]
fn an_output_intent_says_what_the_documents_device_colours_mean() {
    let colour = centre_colour(pdf_with_catalog(
        &output_intent_objects(),
        "/OutputIntents [5 0 R]",
        "",
        "1 0 0 0 k 0 0 20 20 re f",
    ));
    // Within a level: the green primary's XYZ does not land on exact multiples of
    // 1/32768, so the fixture's own encoding of it is a fraction of a level off. The
    // fallback's process cyan is 96 away in green, so nothing here is a near miss.
    let (r, g, b) = colour;
    assert!(
        r <= 1 && g >= 254 && b <= 1,
        "the output intent's profile must decide what `1 0 0 0 k` looks like, got {colour:?}"
    );

    // Without it, the same content is the process cyan of the assumed press.
    let without = centre_colour(pdf_with("", "", "1 0 0 0 k 0 0 20 20 re f"));
    assert_eq!(without, (0, 159, 228));
}

/// A press profile whose paper is D50's white and whose every inked corner is black: `/A2B1`
/// over a two-point grid, the same construction as [`green_cyan_profile`], with only the
/// no-ink corner lit — so `[0 0 0 0]` draws white and `[0 0 0 1]` draws black.
fn paper_profile() -> Vec<u8> {
    let mut profile = green_cyan_profile();
    // The grid follows the header (128), the tag count (4), one tag entry (12), and the
    // `mft2` tag's own preamble: signature, reserved, the four counts, the matrix (36) and the
    // two table sizes, then four input curves of two entries.
    let clut = 144 + 4 + 4 + 4 + 36 + 2 + 2 + 4 * 2 * 2;
    for (axis, value) in [31_595u16, 32_768, 27_030].into_iter().enumerate() {
        profile[clut + axis * 2..clut + axis * 2 + 2].copy_from_slice(&value.to_be_bytes());
    }
    // Index 8 is the cyan corner `green_cyan_profile` lit; inked corners are black here.
    for byte in &mut profile[clut + 8 * 3 * 2..clut + 8 * 3 * 2 + 6] {
        *byte = 0;
    }
    profile
}

/// `cs` starts a device family at the family's initial colour, whatever stands in for it.
///
/// §8.6.8: "[i]n a DeviceCMYK colour space, the initial colour shall be [0.0 0.0 0.0 1.0]", and
/// §8.6.5.6: "[c]olour values in the original device colour space shall be passed unchanged to
/// the default colour space". Under a `/DefaultCMYK` or an output intent naming
/// [`paper_profile`], a `/DeviceCMYK cs` with no `scn` is the family's black through the press;
/// the zeros the profile's own space starts at would be its paper (ADR 1755).
#[test]
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.6.8 and §8.6.5.6 verbatim, and a quotation is not marked up"
)]
fn a_device_family_starts_at_its_own_black_whatever_stands_in_for_it() {
    let mut hex = String::new();
    for byte in paper_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    // Object `number`: the fixture's cross-reference table numbers its extra objects in order.
    let profile = |number: u32| {
        format!(
            "{number} 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\n\
             endstream\nendobj\n",
            hex.len().saturating_add(1)
        )
    };
    let intent = format!(
        "5 0 obj\n<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (test) \
         /DestOutputProfile 6 0 R >>\nendobj\n{}",
        profile(6)
    );
    let default = "/ColorSpace << /DefaultCMYK [/ICCBased 5 0 R] >>";
    let content = "1 g /DeviceCMYK cs 0 0 20 20 re f";

    let paper = centre_colour(pdf_with(&profile(5), default, "0 0 0 0 k 0 0 20 20 re f"));
    let inked = centre_colour(pdf_with(&profile(5), default, "1 0 0 0 k 0 0 20 20 re f"));
    assert_eq!(paper, (255, 255, 255), "the press's paper is white");
    assert_eq!(
        inked,
        (0, 0, 0),
        "and its inks are black, so the default is in force"
    );

    let by_default = centre_colour(pdf_with(&profile(5), default, content));
    let by_intent = centre_colour(pdf_with_catalog(
        &intent,
        "/OutputIntents [5 0 R]",
        "",
        content,
    ));
    assert_eq!(
        by_default,
        (0, 0, 0),
        "the family's black, through the default"
    );
    assert_eq!(
        by_intent,
        (0, 0, 0),
        "the family's black, through the output intent"
    );
}

/// A `/DefaultCMYK` in the page's resources outranks the document's output intent.
///
/// §8.6.5.6 says a `Default` entry "shall be used"; §8.6.5.7 NOTE 3 says an output intent
/// "can suggest" a calibration. One is a requirement about this operation and the other is
/// a statement about the document, so the nearer and stronger of the two wins.
#[test]
fn a_default_space_outranks_the_output_intent() {
    let objects = format!(
        "{}7 0 obj\n[/DeviceN [/C /M /Y /K] /DeviceRGB 8 0 R]\nendobj\n\
         8 0 obj\n<< /FunctionType 2 /Domain [0 1 0 1 0 1 0 1] /C0 [0 0 1] /C1 [0 0 1] \
         /N 1 >>\nendobj\n",
        output_intent_objects()
    );

    let colour = centre_colour(pdf_with_catalog(
        &objects,
        "/OutputIntents [5 0 R]",
        "/ColorSpace << /DefaultCMYK 7 0 R >>",
        "1 0 0 0 k 0 0 20 20 re f",
    ));
    assert_eq!(
        colour,
        (0, 0, 255),
        "the resources' /DefaultCMYK must win over the document's output intent"
    );
}

/// §8.6.5.6's remapping reaches the array form of a device space, not only its name.
///
/// > A colour space is selected for painting each graphics object. This is either the current
/// > colour space parameter in the graphics state or a colour space given as an entry in an
/// > image XObject, inline image, or shading dictionary. Regardless of how the colour space is
/// > specified, it shall be subject to remapping as described below.
///
/// `[/DeviceRGB]` is a device colour space selected, so the array arms of `ColourSpace::parse`
/// ask for the default exactly as the name arms do — two routes to one space answering
/// differently is trap 6's shape (ADR 1001).
#[test]
fn a_default_space_reaches_the_array_form_of_a_device_space() {
    let objects = "5 0 obj\n[/CalRGB << /WhitePoint [0.9505 1.0 1.089] /Gamma [1 1 1] \
                   /Matrix [0 0 0 0 1 0 0 0 0] >>]\nendobj\n";
    let resources = "/ColorSpace << /DefaultRGB 5 0 R /CS0 [/DeviceRGB] >>";

    // The default's matrix sends every component to Y alone, so a pure red is a grey — a
    // colour no reading of `1 0 0` as device RGB produces.
    let by_name = centre_colour(pdf_with(
        objects,
        resources,
        "/DeviceRGB cs 1 0 0 scn 0 0 20 20 re f",
    ));
    let by_array = centre_colour(pdf_with(
        objects,
        resources,
        "/CS0 cs 1 0 0 scn 0 0 20 20 re f",
    ));
    assert_eq!(
        by_name, by_array,
        "the family name and its array form select one space and one default"
    );
    let (r, g, b) = by_array;
    assert!(
        r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1 && r < 250,
        "the default's matrix makes red a grey; got {by_array:?}"
    );
}

/// An output intent reaches a device colour however the colour is set.
///
/// The same rule as [`a_cmyk_colour_is_the_same_however_it_is_drawn`], one source further up:
/// §14.11.5's `/DestOutputProfile` is what this tree takes a document's `DeviceCMYK` to mean
/// where no `/DefaultCMYK` says otherwise, and a meaning is a property of the *space*, not of
/// the operator that named it (ADR 1001). An intent consulted by `g`, `rg` and `k` alone —
/// `Interpreter::device_space` — while `cs` reached the same space through a
/// `ColourSpace::parse` that asked §8.6.5.6's default and stopped would make `1 0 0 0 k` the
/// intent's cyan and `/DeviceCMYK cs 1 0 0 0 scn` the assumed press's, 96 levels apart in
/// green, on the same page, for the same four numbers. Trap 6, with an operator on one side of
/// it.
///
/// Four routes: the operator, the family name, a resource name that resolves to the family,
/// and a `Separation` whose alternate is the family — the last because §8.6.5.6 applies a
/// default space to "[t]he alternate colour space of a Separation or DeviceN colour space (but
/// only if the alternate colour space is actually selected)", and on an additive device it
/// always is (§8.6.6.4). What the intent replaces is the device space wherever it is reached,
/// so the same rule holds for the intent.
#[test]
#[expect(
    clippy::doc_markdown,
    reason = "the doc comment quotes §8.6.5.6 verbatim, and a quotation is not marked up"
)]
fn an_output_intent_reaches_a_device_colour_however_it_is_set() {
    let objects = format!(
        "{}7 0 obj\n[/Separation /Spot /DeviceCMYK 8 0 R]\nendobj\n\
         8 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [1 0 0 0] /N 1 >>\n\
         endobj\n",
        output_intent_objects()
    );
    let with_intent = |resources: &str, content: &str| {
        centre_colour(pdf_with_catalog(
            &objects,
            "/OutputIntents [5 0 R]",
            resources,
            content,
        ))
    };

    let by_operator = with_intent("", "1 0 0 0 k 0 0 20 20 re f");
    let (r, g, b) = by_operator;
    assert!(
        r <= 1 && g >= 254 && b <= 1,
        "the intent's profile says cyan is green; `k` gave {by_operator:?}"
    );

    let by_family = with_intent("", "/DeviceCMYK cs 1 0 0 0 scn 0 0 20 20 re f");
    assert_eq!(
        by_operator, by_family,
        "`k` and `/DeviceCMYK cs … scn` are one space and must be one colour"
    );

    let by_resource = with_intent(
        "/ColorSpace << /CS0 /DeviceCMYK >>",
        "/CS0 cs 1 0 0 0 scn 0 0 20 20 re f",
    );
    assert_eq!(
        by_operator, by_resource,
        "a resource name resolving to the family is the same space again"
    );

    let by_alternate = with_intent(
        "/ColorSpace << /CS0 7 0 R >>",
        "/CS0 cs 1 scn 0 0 20 20 re f",
    );
    assert_eq!(
        by_operator, by_alternate,
        "a Separation reverting to DeviceCMYK reverts to what the document says it means"
    );
}

/// An output intent reaches the four routes that parse their own colour space.
///
/// ADR 1001 fixed the operator route and named the ones it could not reach: an image's
/// `/ColorSpace` (§8.9.5.1, Table 87), an inline image's abbreviated one (§8.9.7), a shading's
/// (§8.7.4.3, Table 77) — whether stated inline or by reference, which `shading::Cache` parses
/// once — and the vertex colours of a mesh, which `mesh.rs` reads in the shading's space
/// (§8.7.4.5.5). Every one of them parses with the intent; parsed without it, on a page
/// carrying one they would draw through the assumed press beside a fill drawn through the
/// intent — the defect the previous test names, at the sites that test cannot see, because it
/// names no image, no inline image and no shading (ADR 1008).
///
/// Each route is asserted against the operator's colour by name, so that a route falling back
/// to the assumed press fails on its own line rather than on a statistic. [`green_cyan_profile`]
/// makes pure cyan sRGB's green primary, which the assumed press never produces.
#[test]
fn an_output_intent_reaches_an_image_an_inline_image_a_shading_and_a_mesh() {
    // Two triangles over the whole page, every vertex pure cyan: `flag x y c m y k`, with
    // `/Decode` mapping the eight-bit coordinates onto the page and the components onto 0..1.
    let mesh_data = "00 00 00 FF000000  00 FF 00 FF000000  00 00 FF FF000000 \
                     00 FF 00 FF000000  00 FF FF FF000000  00 00 FF FF000000 >";
    let objects = format!(
        "{}7 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Filter /ASCIIHexDecode \
         /Length 9 >>\nstream\nFF000000>\nendstream\nendobj\n\
         8 0 obj\n<< /ShadingType 2 /ColorSpace /DeviceCMYK /Coords [0 0 20 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0 0] /C1 [1 0 0 0] /N 1 >> \
         /Extend [true true] >>\nendobj\n\
         9 0 obj\n<< /PatternType 2 /Shading 8 0 R >>\nendobj\n\
         10 0 obj\n/DeviceCMYK\nendobj\n\
         11 0 obj\n<< /ShadingType 4 /ColorSpace 10 0 R /BitsPerCoordinate 8 \
         /BitsPerComponent 8 /BitsPerFlag 8 /Decode [0 20 0 20 0 1 0 1 0 1 0 1] \
         /Filter /ASCIIHexDecode /Length {} >>\nstream\n{mesh_data}\nendstream\nendobj\n",
        output_intent_objects(),
        mesh_data.len()
    );
    let resources = "/XObject << /Im0 7 0 R >> /Shading << /Sh0 8 0 R /Sh1 11 0 R >> \
                     /Pattern << /P0 9 0 R >>";
    let with_intent = |content: &str| {
        centre_colour(pdf_with_catalog(
            &objects,
            "/OutputIntents [5 0 R]",
            resources,
            content,
        ))
    };

    let by_operator = with_intent("1 0 0 0 k 0 0 20 20 re f");
    let (r, g, b) = by_operator;
    assert!(
        r <= 1 && g >= 254 && b <= 1,
        "the intent's profile says cyan is green; `k` gave {by_operator:?}"
    );
    // An image's samples are eight-bit and cannot express a fraction exactly, so the image
    // routes are held to two levels, as the first test in this file holds them; every other
    // route states its colour as numbers and is held to the operator's exactly.
    let within_two = |a: (u8, u8, u8), b: (u8, u8, u8)| {
        a.0.abs_diff(b.0) <= 2 && a.1.abs_diff(b.1) <= 2 && a.2.abs_diff(b.2) <= 2
    };

    let by_image = with_intent("q 20 0 0 20 0 0 cm /Im0 Do Q");
    assert!(
        within_two(by_operator, by_image),
        "an image XObject's /DeviceCMYK means what the intent says: {by_operator:?} against \
         {by_image:?}"
    );

    let by_inline =
        with_intent("q 20 0 0 20 0 0 cm BI /W 1 /H 1 /CS /CMYK /BPC 8 /F /AHx ID\nFF000000>\nEI Q");
    assert!(
        within_two(by_operator, by_inline),
        "an inline image's /CMYK is the same space again: {by_operator:?} against {by_inline:?}"
    );

    let by_sh = with_intent("/Sh0 sh");
    assert_eq!(
        by_operator, by_sh,
        "a shading's /ColorSpace stated inline reads the intent"
    );

    let by_pattern = with_intent("/Pattern cs /P0 scn 0 0 20 20 re f");
    assert_eq!(
        by_operator, by_pattern,
        "and so does the same shading painted as a pattern"
    );

    let by_mesh = with_intent("/Sh1 sh");
    assert_eq!(
        by_operator, by_mesh,
        "a mesh's vertex colours are read in a /ColorSpace stated by reference, which \
         `shading::Cache` parses once — under the intent"
    );

    // And without the intent every one of them is the assumed press's process cyan, which
    // is what says the agreement above was the intent's doing.
    let without = centre_colour(pdf_with(&objects, resources, "/Sh1 sh"));
    assert_eq!(without, (0, 159, 228));
}

/// An `ICCBased` image is converted through its profile, exactly as a fill in it is.
///
/// ISO 32000-2 §8.6.5.5, and the whole of what this test is about: the profile is the
/// document's statement of what its numbers mean, so the same four numbers must produce the
/// same colour whether they arrive as an `scn` operand or as an image sample (ADR 0034). An
/// `image.rs` that reduced an `ICCBased` space to a device space by its `/N` and unpacked it as
/// one would apply the profile to fills and not to images.
///
/// It is the same defect this whole file exists to catch, one level up: three `DeviceCMYK`
/// conversions once disagreed, and when that was fixed the shape survived where an *image*
/// was on one side of it. The measurement that made it worth fixing is in ADR 0034 — 31
/// corpus documents carry 1037 `ICCBased` images and on 15 the two answers differ by 18
/// levels out of 255 for a mid grey — and none of them could fail a gate, because a
/// difference that big on an image nobody compares is still `ambiguous`.
///
/// [`green_cyan_profile`] answers "pure cyan is sRGB's green primary", which no press makes
/// and no fallback table produces, so a passing assertion cannot be a coincidence.
#[test]
fn an_icc_image_is_converted_through_the_same_profile_as_a_fill() {
    let mut hex = String::new();
    for byte in green_cyan_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    // Object order is object number here: the fixture builder numbers what it finds.
    let objects = format!(
        "5 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace [/ICCBased 6 0 R] /BitsPerComponent 8 /Filter /ASCIIHexDecode \
         /Length 9 >>\nstream\nFF000000>\nendstream\nendobj\n\
         6 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream\n\
         endobj\n",
        hex.len().saturating_add(1)
    );

    let by_image = centre_colour(pdf_with(
        &objects,
        "/XObject << /Im0 5 0 R >>",
        "q 20 0 0 20 0 0 cm /Im0 Do Q",
    ));
    let by_fill = centre_colour(pdf_with(
        &objects,
        "/XObject << /Im0 5 0 R >> /ColorSpace << /CS0 [/ICCBased 6 0 R] >>",
        "/CS0 cs 1 0 0 0 scn 0 0 20 20 re f",
    ));

    assert_eq!(
        by_image, by_fill,
        "the same colour through the same profile, as a sample and as an operand"
    );
    let (r, g, b) = by_image;
    assert!(
        r <= 1 && g >= 254 && b <= 1,
        "the profile says pure cyan is green; got {by_image:?}"
    );
}

/// §8.6.5.6's remapping reaches an image's own `/ColorSpace`, not only the graphics state's.
///
/// > A colour space is selected for painting each graphics object. This is either the current
/// > colour space parameter in the graphics state or a colour space given as an entry in an
/// > image XObject, inline image, or shading dictionary. Regardless of how the colour space
/// > is specified, it shall be subject to remapping as described below.
///
/// The second sentence is the one that was missing. An image's space was parsed against an
/// *empty* resource dictionary — defensible on the reading that an image states its space in
/// full, and wrong, because "in full" is about resolving a *name* and this clause is about
/// replacing a *device space*.
///
/// **This comment said "[o]ne corpus document names a default at all", and the count was wrong**:
/// nine of the 974 do — eight a `/DefaultRGB` and `bug886717.pdf` a `/DefaultCMYK` — one of them
/// stating it inside an object stream, where a byte search over the file sees nothing. That does
/// not make the fixture unnecessary, because a default's effect on an image is only visible where
/// the image names a *device* space rather than its own, and this fixture is that shape by
/// construction. It makes the reason for the fixture an argument rather than a count. ADR 0405.
#[test]
fn a_default_colour_space_replaces_an_images_device_space() {
    let objects = "5 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
                   /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Filter /ASCIIHexDecode \
                   /Length 9 >>\nstream\nFF000000>\nendstream\nendobj\n\
                   6 0 obj\n[/DeviceN [/C /M /Y /K] /DeviceRGB 7 0 R]\nendobj\n\
                   7 0 obj\n<< /FunctionType 2 /Domain [0 1 0 1 0 1 0 1] /C0 [0 1 0] \
                   /C1 [0 1 0] /N 1 >>\nendobj\n";

    let with_default = centre_colour(pdf_with(
        objects,
        "/XObject << /Im0 5 0 R >> /ColorSpace << /DefaultCMYK 6 0 R >>",
        "q 20 0 0 20 0 0 cm /Im0 Do Q",
    ));
    assert_eq!(
        with_default,
        (0, 255, 0),
        "an image's DeviceCMYK must be remapped through /DefaultCMYK too"
    );

    let without = centre_colour(pdf_with(
        objects,
        "/XObject << /Im0 5 0 R >>",
        "q 20 0 0 20 0 0 cm /Im0 Do Q",
    ));
    assert_eq!(
        without,
        (0, 159, 228),
        "and without the entry it is the process cyan a fill gives"
    );
}

/// A content stream that cannot be decoded must be reported, not silently dropped.
///
/// This is the failure mode the project's third principle exists to prevent, in its purest
/// form: the page renders, it is simply not the page the document describes, and nothing
/// anywhere says so. Unreported, a page whose content stream uses a filter this reader cannot
/// decode draws nothing and returns `unsupported: []` — indistinguishable from a page the
/// producer meant to leave empty.
///
/// **Why the filter is `/JPXDecode`.** **There is no standard filter left that this reader does
/// not implement** (ADR 0036), so no name can stand in for "a filter we do not have". What is
/// left is a filter that is real, is implemented, and is
/// *not a content stream codec*: `/JPXDecode` produces an image raster, and `filter.rs`
/// deliberately answers `None` for the image codecs so that a stream expecting bytes is
/// visibly unsupported rather than silently empty.
#[test]
fn a_content_stream_that_will_not_decode_is_reported() {
    let bytes = pdf_with_content_filter("/JPXDecode");
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);

    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("JPXDecode"),
        "an undecodable content stream must name its filter: {reported}"
    );
}

/// A one-page PDF whose content stream declares a filter it does not honour.
fn pdf_with_content_filter(filter: &str) -> Vec<u8> {
    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_owned(),
        "2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n".to_owned(),
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Contents 4 0 R >>\nendobj\n"
            .to_owned(),
        format!("4 0 obj\n<< /Length 8 /Filter {filter} >>\nstream\nnot data\nendstream\nendobj\n"),
    ];

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in &objects {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = objects.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A `Separation` space naming `colourant`, whose tint transform paints pure red.
///
/// Red is chosen because it is what the transform would produce if it were consulted, and
/// neither `/All` nor `/None` may produce it: §8.6.6.4 says a processor "shall ignore the
/// alternateSpace and tintTransform parameters" for both names. A transform that agreed with
/// the right answer would leave the test unable to tell whether it had been ignored.
fn special_separation(colourant: &str) -> String {
    format!(
        "5 0 obj\n[/Separation /{colourant} /DeviceRGB 6 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [1 0 0] /N 1 >>\nendobj\n"
    )
}

/// The `/None` colourant paints nothing at all.
///
/// ISO 32000-2 §8.6.6.4: "The special colourant name None shall not produce any visible
/// output. Painting operations in a Separation space with this colourant name shall have no
/// effect on the current page." The fixture paints a green background and then covers it
/// entirely with a `/None` fill; the background is what must survive. A reader that does not
/// read the colourant name runs the tint transform and the page comes out red (ADR 0028).
#[test]
fn the_none_colourant_marks_nothing() {
    let colour = centre_colour(pdf_with(
        &special_separation("None"),
        "/ColorSpace << /Sep 5 0 R >>",
        "0 1 0 rg 0 0 20 20 re f /Sep cs 1 scn 0 0 20 20 re f",
    ));
    assert_eq!(colour, (0, 255, 0), "a /None fill covered the background");
}

/// A `DeviceN` space whose colourants are all `/None` paints nothing either.
///
/// §8.6.6.5 requires a `DeviceN` space "whose component colourant names are all None" to
/// "always discard its output, just the same as a Separation colour space for None; it shall
/// never revert to the alternate colour space". The two-component space is deliberate — the
/// repetition of `None` is the one case that clause's names array permits.
#[test]
fn a_devicen_of_only_none_colourants_marks_nothing() {
    let space = "5 0 obj\n[/DeviceN [/None /None] /DeviceRGB 6 0 R]\nendobj\n\
                 6 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [1 0 0] /N 1 >>\n\
                 endobj\n";
    let colour = centre_colour(pdf_with(
        space,
        "/ColorSpace << /Sep 5 0 R >>",
        "0 1 0 rg 0 0 20 20 re f /Sep cs 1 1 scn 0 0 20 20 re f",
    ));
    assert_eq!(
        colour,
        (0, 255, 0),
        "an all-/None fill covered the background"
    );
}

/// A `DeviceN` reverting to its alternate passes every component, `/None` included.
///
/// ISO 32000-2 §8.6.6.5 states the two halves as a pair, and only the second can be reached on
/// a screen:
///
/// > When a DeviceN colour space is painting the named device colourants directly, colour
/// > components corresponding to None colourants shall be discarded. However, when the
/// > DeviceN colour space reverts to its alternate colour space, those components shall be
/// > passed to the tint transformation function, which may use them as desired.
///
/// This device has none of the named colourants, so it always reverts; discarding a `/None`
/// component here would be the first sentence applied where the clause states the second.
/// The tint transform is `red = first, green = second, blue = 0`, so the `/None` component
/// carries the whole of the green channel and a discarded one is black rather than a shade.
///
/// The second assertion is the other sentence of the same clause — "[o]perand values supplied
/// to SCN or scn shall be interpreted as colour component values in the order in which the
/// colours are given in the names array" — which the same transform pins by being asymmetric
/// in its two inputs.
#[test]
fn a_devicen_passes_its_none_components_to_the_tint_transform() {
    // The two inputs are already on the stack when the program starts (§7.10.5), so pushing
    // one zero leaves exactly the three values the `/Range` asks for. A two-input function has
    // to be a stream: Table 38's exponential and stitching types take one input each.
    let space = "5 0 obj\n[/DeviceN [/Spot /None] /DeviceRGB 6 0 R]\nendobj\n\
                 6 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] \
                 /Length 5 >>\nstream\n{ 0 }\nendstream\nendobj\n";
    let draw = |tints: &str| {
        centre_colour(pdf_with(
            space,
            "/ColorSpace << /Sep 5 0 R >>",
            &format!("/Sep cs {tints} scn 0 0 20 20 re f"),
        ))
    };
    assert_eq!(
        draw("0 1"),
        (0, 255, 0),
        "the /None component reached the tint transform"
    );
    assert_eq!(
        draw("1 0"),
        (255, 0, 0),
        "the operands are in the order the names array gives"
    );
}

/// An `NChannel` `DeviceN` space, its tint transform deliberately wrong.
///
/// `names` is the space's colourant names and `process` the body of §8.6.6.5's Table 71
/// process dictionary. The tint transform paints pure red whatever it is given, so a draw
/// that comes out red took the route the `NChannel` subtype asks a processor to leave.
fn nchannel(names: &str, inputs: usize, subtype: &str, process: &str) -> String {
    let domain = "0 1 ".repeat(inputs);
    // §7.10.5's operands are already on the stack when the program starts, so one `pop` per
    // input leaves exactly the three the `/Range` asks for.
    let program = format!("{{ {}1 0 0 }}", "pop ".repeat(inputs));
    format!(
        "5 0 obj\n[/DeviceN [{names}] /DeviceRGB 6 0 R 7 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 4 /Domain [{domain}] /Range [0 1 0 1 0 1] /Length {} >>\n\
         stream\n{program}\nendstream\nendobj\n\
         7 0 obj\n<< /Subtype /{subtype} /Process 8 0 R >>\nendobj\n\
         8 0 obj\n<< {process} >>\nendobj\n",
        program.len().saturating_add(1)
    )
}

/// The colour a fill in the space `extra` defines comes out, for one set of operands.
fn devicen_fill(extra: &str, operands: &str) -> (u8, u8, u8) {
    centre_colour(pdf_with(
        extra,
        "/ColorSpace << /Sep 5 0 R >>",
        &format!("/Sep cs {operands} scn 0 0 20 20 re f"),
    ))
}

/// The colour a `DeviceCMYK` fill comes out, as the thing an `NChannel` answer is held to.
fn cmyk_fill(operands: &str) -> (u8, u8, u8) {
    centre_colour(pdf_with("", "", &format!("{operands} k 0 0 20 20 re f")))
}

/// Table 71's process dictionary over `DeviceCMYK`, with all four names.
const CMYK_PROCESS: &str = "/ColorSpace /DeviceCMYK /Components [/Cyan /Magenta /Yellow /Black]";

/// An `NChannel` space of only process components is drawn as its process space.
///
/// ISO 32000-2 §8.6.6.5 asks for the components to be taken apart — "[f]or NChannel colour
/// spaces, the components shall be evaluated individually; that is, only the ones not present
/// on the output device shall use the alternate colour space of that component" — and on a
/// display the alternate colour space of a process component is the process dictionary's own:
///
/// > The values associated with the process components shall be stored in their natural form
/// > (that is, subtractive colour values for CMYK and additive colour values for RGB ), since
/// > they shall be interpreted directly as process values by consumers making use of the
/// > process dictionary.
///
/// So the assertion is an equality rather than a number: the same four numbers, drawn once
/// through this space and once through `k`, are one colour. The names array is `/Yellow` then
/// `/Cyan`, which §8.6.6.5 permits — "[f]or a CMYK colour space, a subset of the components
/// may be present, and they may appear in any order in the names array" — so a reader that
/// took the operands in the names array's order rather than Table 71's `/Components` order
/// would answer cyan where this answers yellow. `/Magenta` and `/Black` are absent, and
/// §8.6.4.4 says what an absent colourant is worth: "0.0 shall denote the complete absence of
/// a process colourant".
///
/// The tint transform paints red, so it is also an assertion about which route was taken.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.6.6.5 and §8.6.4.4 verbatim, and a quotation is not \
              marked up"
)]
#[test]
fn an_nchannel_space_of_process_components_is_its_process_space() {
    let space = nchannel("/Yellow /Cyan", 2, "NChannel", CMYK_PROCESS);
    assert_eq!(
        devicen_fill(&space, "1 0"),
        cmyk_fill("0 0 1 0"),
        "the first tint is Table 71's third component"
    );
    assert_eq!(
        devicen_fill(&space, "0 1"),
        cmyk_fill("1 0 0 0"),
        "the second tint is Table 71's first component"
    );
}

/// A component the process dictionary does not name is a spot colourant, and keeps the
/// tint transform.
///
/// §8.6.6.5: "Any component not specified in the process dictionary shall be considered to be
/// a spot colourant." Such a component's own alternate space is its `/Colorants` `Separation`,
/// and combining that with the process components is the blending the clause never states and
/// NOTE 3 hands to the processor — so the space reverts through its tint transform, which is
/// the route both of the clause's paragraphs agree on. Red is that transform's answer.
#[test]
fn an_nchannel_spot_component_keeps_the_tint_transform() {
    let space = nchannel("/Spot /Cyan", 2, "NChannel", CMYK_PROCESS);
    assert_eq!(devicen_fill(&space, "1 0"), (255, 0, 0));
}

/// A stated `/Colorants` dictionary is not the route a spot component takes here, and this is
/// what that costs.
///
/// ISO 32000-2 §8.6.6.5 asks an `NChannel` space's components to be evaluated one at a time —
/// "[f]or NChannel colour spaces, the components shall be evaluated individually; that is, only
/// the ones not present on the output device shall use the alternate colour space of that
/// component" — and Table 70 requires the dictionary that says what a spot component's own
/// alternate space is: for each entry "the value shall be an array defining a Separation colour
/// space for that colourant". What the clause never states is how the components so evaluated
/// are combined, so this tree keeps the tint transform, which is the route the clause's earlier
/// paragraph requires of a display and the one Table 70 says describes "the appearance of its
/// colourants in combination". ADR 1193.
///
/// The fixture makes the two routes as far apart as eight bits allow. `/Spot1` alone is blue by
/// its own `Separation`, `/Spot2` alone is green by its; the space's tint transform paints red
/// whatever it is given. A full tint of `/Spot1` draws red here — 255 levels from the blue its
/// `/Colorants` entry states in two channels — which is the departure's price, and this
/// assertion is what a round that builds the per-component route has to change on purpose.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.6.6.5 and Table 70 verbatim, and a quotation is not marked up"
)]
#[test]
fn a_spot_components_own_separation_is_stated_and_not_taken() {
    let program = "{ pop pop 1 0 0 }";
    let space = format!(
        "5 0 obj\n[/DeviceN [/Spot1 /Spot2] /DeviceRGB 6 0 R 7 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length {} >>\n\
         stream\n{program}\nendstream\nendobj\n\
         7 0 obj\n<< /Subtype /NChannel /Colorants 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Spot1 [/Separation /Spot1 /DeviceRGB 9 0 R] \
         /Spot2 [/Separation /Spot2 /DeviceRGB 10 0 R] >>\nendobj\n\
         9 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 0 1] /N 1 >>\nendobj\n\
         10 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 1 0] /N 1 >>\nendobj\n",
        program.len().saturating_add(1)
    );
    assert_eq!(
        devicen_fill(&space, "1 0"),
        (255, 0, 0),
        "the space reverted through its own tint transform"
    );
    // The control the price is measured against: the same `Separation` array, selected on its
    // own, is the blue the entry states. So the dictionary is readable and its colour is
    // reachable; what is not built is combining it with the other component's.
    let alone = centre_colour(pdf_with(
        &space,
        "/ColorSpace << /One [/Separation /Spot1 /DeviceRGB 9 0 R] >>",
        "/One cs 1 scn 0 0 20 20 re f",
    ));
    assert_eq!(alone, (0, 0, 255), "`/Spot1` alone is blue");
}

/// Table 70's `/Subtype` decides it, and `DeviceN` means the tint transform.
///
/// ISO 32000-2 §8.6.6.5:
///
/// > A value of DeviceN for the Subtype entry, or no value, shall mean that only the previous
/// > features shall be supported.
///
/// The previous features are the alternate space and the tint transform, so the same process
/// dictionary under the other subtype changes nothing.
#[test]
fn a_devicen_subtype_keeps_the_tint_transform() {
    let space = nchannel("/Yellow /Cyan", 2, "DeviceN", CMYK_PROCESS);
    assert_eq!(devicen_fill(&space, "1 0"), (255, 0, 0));
}

/// An omitted process component is `DeviceCMYK`'s permission and nobody else's.
///
/// §8.6.6.5 admits a subset for one family — "[f]or a CMYK colour space, a subset of the
/// components may be present" — and §8.6.4.4 is what then supplies the missing value. For any
/// other process space the standard states neither, so a space whose names array leaves a
/// component of an RGB process space unsupplied reverts through its tint transform rather than
/// having a value invented for it; the same space with all three named is drawn as the process
/// space, which is what makes the first assertion about the omission and not about the family.
/// The one component named is `/Green`, so the two routes answer different colours: red is the
/// tint transform's and the process route would answer green.
#[test]
fn an_omitted_process_component_is_admitted_only_for_cmyk() {
    let rgb = "/ColorSpace /DeviceRGB /Components [/Red /Green /Blue]";
    assert_eq!(
        devicen_fill(&nchannel("/Green", 1, "NChannel", rgb), "1"),
        (255, 0, 0),
        "an unsupplied RGB component reverted through the tint transform"
    );
    assert_eq!(
        devicen_fill(&nchannel("/Red /Green /Blue", 3, "NChannel", rgb), "0 1 0"),
        (0, 255, 0),
        "all three supplied, so the tints are the process space's own components"
    );
}

/// The subset is admitted for a CMYK colour space, whichever way the file names one.
///
/// §8.6.6.5's permission is about the space — "[f]or a CMYK colour space, a subset of the
/// components may be present" — and Table 71 lets the process dictionary name "any device or
/// CIE-based colour space except Lab", so `/DeviceCMYK` and a four-channel `ICCBased` space are
/// two spellings of one family. Reading the entry instead of the space would answer differently
/// for the same profile depending on whether the file named it here or through §8.6.5.6's
/// `/DefaultCMYK`, which is the one-conversion-in-one-place rule (trap 6) with a colour space on
/// each side of it.
///
/// The profile is [`green_cyan_profile`], whose pure-cyan corner is sRGB's green primary — a
/// colour no ink table produces — so the assertion says both that the process route was taken
/// and that the process space converted the result.
#[test]
fn a_cmyk_process_space_may_be_a_profile_rather_than_the_device_name() {
    let mut hex = String::new();
    for byte in green_cyan_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    let space = format!(
        "5 0 obj\n[/DeviceN [/Cyan] /DeviceRGB 6 0 R 7 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [1 0 0] /N 1 >>\nendobj\n\
         7 0 obj\n<< /Subtype /NChannel /Process 8 0 R >>\nendobj\n\
         8 0 obj\n<< /ColorSpace [/ICCBased 9 0 R] \
         /Components [/Cyan /Magenta /Yellow /Black] >>\nendobj\n\
         9 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream\n\
         endobj\n",
        hex.len().saturating_add(1)
    );
    let drawn = |name: &str, operands: &str| {
        centre_colour(pdf_with(
            &space,
            "/ColorSpace << /Sep 5 0 R /Icc [/ICCBased 9 0 R] >>",
            &format!("/{name} cs {operands} scn 0 0 20 20 re f"),
        ))
    };
    assert_eq!(
        drawn("Sep", "1"),
        drawn("Icc", "1 0 0 0"),
        "the one tint is the profile's cyan, and the other three are absent"
    );
}

/// The process dictionary answers where the tint transform cannot be read at all.
///
/// §8.6.6.5 puts the two in an order — "PDF processors need not use the alternateSpace and
/// tintTransform parameters, and may instead use custom blending algorithms, along with other
/// information provided in the attributes dictionary if present" — and an `NChannel` space
/// whose process dictionary answers for every component needs neither. A tint transform that
/// is not an object at all used to take the whole space with it and leave the fill undrawn.
#[test]
fn an_nchannel_process_space_answers_without_a_readable_tint_transform() {
    // Table 38 has no type 9, so the tint transform is an object this crate cannot read.
    let space = "5 0 obj\n[/DeviceN [/Black] /DeviceCMYK 6 0 R 7 0 R]\nendobj\n\
                 6 0 obj\n<< /FunctionType 9 /Domain [0 1] >>\nendobj\n\
                 7 0 obj\n<< /Subtype /NChannel /Process 8 0 R >>\nendobj\n"
        .to_owned()
        + &format!("8 0 obj\n<< {CMYK_PROCESS} >>\nendobj\n");
    assert_eq!(devicen_fill(&space, "1"), cmyk_fill("0 0 0 1"));
}

/// The `/All` colourant is the tint complemented, applied to every colourant.
///
/// §8.6.6.4: "When outputting to an additive device, such as a computer monitor, the
/// subtractive tint values of the All colourant shall be complemented by subtracting from 1
/// before applying to all available colourants." A tint of 0.25 is therefore 0.75 in each of
/// this device's three, which is 191 of 255. Two further tints pin the direction: full ink is
/// black and none is white, which is the opposite of what a `DeviceGray` operand would mean
/// and the reason the clause states the complement at all.
#[test]
fn the_all_colourant_is_a_complemented_tint() {
    let draw = |tint: &str| {
        centre_colour(pdf_with(
            &special_separation("All"),
            "/ColorSpace << /Sep 5 0 R >>",
            &format!("/Sep cs {tint} scn 0 0 20 20 re f"),
        ))
    };
    assert_eq!(draw("0.25"), (191, 191, 191));
    assert_eq!(draw("1"), (0, 0, 0), "full ink in every colourant is black");
    assert_eq!(draw("0"), (255, 255, 255), "no ink at all is white");
}

/// `/All` and `/None` survive a tint transform that cannot be read.
///
/// §8.6.6.4 requires the alternate space and the tint transform to be ignored for these two
/// names "although valid values shall still be provided" — so a file that fails to provide
/// them has still named a colourant this processor is required to support "on all devices,
/// even if the devices are not capable of supporting any others". The names are therefore
/// decided before either parameter is parsed; reading the transform first would have refused
/// the space and reported it.
#[test]
fn a_special_colourant_does_not_need_a_readable_tint_transform() {
    let space = "5 0 obj\n[/Separation /All /Bogus null]\nendobj\n";
    let colour = centre_colour(pdf_with(
        space,
        "/ColorSpace << /Sep 5 0 R >>",
        "/Sep cs 0.25 scn 0 0 20 20 re f",
    ));
    assert_eq!(colour, (191, 191, 191));
}

/// Overprinting changes no pixel of a page composited on the device's three components.
///
/// This is a *derivation*, not an omission — see ADR 1157 and the ledger's §8.6.7 and §11.7.4
/// rows. Table 146's blend function is the source colour `Cs` for every row a group of three
/// process components and no spot colourants can reach: every "spot colourant" row has no
/// component to affect, and the one row whose `OPM 1` cell differs requires the *group* space
/// to be `DeviceCMYK` (§11.7.4.3). `Cs` is the Normal blend function, which is what these
/// pixels composite through, and §8.6.7 states the same answer for the opaque model on a
/// device whose "native colour space ... does not include CMYK device colourants".
///
/// The fixture is the case overprinting is written for — `DeviceCMYK` with a zero component,
/// under `/OP true /OPM 1`, painted over a backdrop that component would otherwise erase — on
/// a page with no `/Group`. `tests/overprint.rs` is the other half: the same fixture *with* a
/// four-component page group, where the clause's own condition holds and the cell is owed.
#[test]
fn overprinting_changes_nothing_on_a_three_component_device() {
    let content = |gs: &str| format!("0 0 1 1 k 0 0 20 20 re f {gs} 0 0.9 0.9 0 k 0 0 20 20 re f");
    let plain = centre_colour(pdf_with("", "", &content("")));
    let overprinting = centre_colour(pdf_with(
        "",
        "/ExtGState << /GS << /OP true /op true /OPM 1 >> >>",
        &content("/GS gs"),
    ));
    assert_eq!(
        plain, overprinting,
        "overprinting must not change a page composited in three additive components"
    );
}

/// `/SA` reaches the stroke, and only the strokes drawn while it is in force.
///
/// ISO 32000-2 §10.7.5 by way of Table 57's `/SA`. What the parameter *does* is
/// `Stroke::device_width`'s and is tested in pixels by `render-cpu/tests/all/stroke_width.rs`;
/// what this pins is that the key is read at all and that `q`/`Q` restores it, which is the
/// half a graphics state parameter carried on the stroke could get wrong.
#[test]
fn stroke_adjustment_is_read_and_restored() {
    let document = Document::open(pdf_with(
        "",
        "/ExtGState << /GS << /SA true >> >>",
        "0 0 m 10 10 l S q /GS gs 0 0 m 10 10 l S Q 0 0 m 10 10 l S",
    ))
    .expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let adjusted: Vec<bool> = pdf_model::interpret(&document, &page)
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            pdf_render::Command::Stroke { stroke, .. } => Some(stroke.adjust),
            _ => None,
        })
        .collect();
    assert_eq!(adjusted, vec![false, true, false]);
}

/// ISO 32000-2 §10.7.2: flatness is a tolerance a processor is permitted to ignore.
///
/// > PDF processors may choose to ignore any flatness tolerance specified within a PDF file.
///
/// The permission is taken, and taking it is a decision like any other: a page drawn with `i`
/// and with an `/ExtGState` `/FL` must be the page drawn without them, to the pixel. A reader
/// that half-honoured the value — flattening curves more coarsely under a large tolerance —
/// would make a curve worse for no gain, which is what the clause's NOTE 2 warns of by calling
/// a large value's result "unpredictable".
///
/// Written against a *curve*, because that is the only geometry flatness can reach: a page of
/// straight lines would pass under any reading at all. And compared over the whole raster
/// rather than at one point, because a coarser flattening moves a curve's *edge* and leaves
/// its interior exactly where it was.
#[test]
fn flatness_changes_nothing_because_the_clause_permits_ignoring_it() {
    // Both curves carry Table 58's six operands, and `raster_of` asserts the page reports
    // nothing: a `c` short of a number is skipped and reported (§7.8.2), and a stroke never
    // drawn would compare equal under any flatness at all.
    let curve = "0 0 1 rg 2 2 m 2 18 18 18 18 2 c f 0 0 0 RG 5 w 1 10 m 10 19 15 19 19 10 c S";
    let plain = raster_of(pdf_with("", "", curve));
    let tolerant = raster_of(pdf_with(
        "",
        "/ExtGState << /GS << /FL 100 >> >>",
        &format!("100 i /GS gs {curve}"),
    ));
    assert_eq!(
        plain, tolerant,
        "a flatness tolerance, by either of the clause's two routes, must change no pixel"
    );
}

/// The colour a fill comes out under ISO 32000-2 §10.8.3's separation simulation.
///
/// The clause conditions itself on a reader's request, so the request is what this passes:
/// `ViewState::set_separation_simulation` is where a host's answer arrives, and
/// `pdf_model::interpret_with` is the interpretation that carries one.
fn simulated_fill(extra: &str, operands: &str) -> (u8, u8, u8) {
    simulated_fill_on(extra, operands, "")
}

/// The colour one painting operation in `/Sep` takes under the simulation where no page-scale
/// separation carries it — ADR 1229's route by itself: the space parsed as §10.8.3's simulation
/// reads it and converted, the four steps run over the colourants that one operation states.
///
/// Every page naming a readable spot colourant is separated since ADR 1329, and a page whose
/// separation is given up says so on its report; this is the route such a page and a soft mask's
/// group take, asked of the conversion directly rather than of a page contrived to give up.
fn unseparated_fill(extra: &str, operands: &str) -> (u8, u8, u8) {
    let bytes = pdf_with(
        extra,
        "/ColorSpace << /Sep 5 0 R >>",
        &format!("/Sep cs {operands} scn 0 0 20 20 re f"),
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let space = document.resolve(&pdf_syntax::Object::Reference(pdf_syntax::ObjectId::new(
        5, 0,
    )));
    let space = pdf_model::colour::ColourSpace::parse_under(
        &document,
        &space,
        &pdf_syntax::Dictionary::new(),
        pdf_model::colour::Reading::new(None)
            .under_separations(pdf_model::colour::Separations::Simulated),
    )
    .expect("the fixture's space parses");
    let values: Vec<f32> = operands
        .split_whitespace()
        .map(|value| value.parse().expect("a number"))
        .collect();
    let colour = space.to_rgb(&values);
    let level = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    (level(colour.r), level(colour.g), level(colour.b))
}

/// A fill in `/Sep` under the simulation, with `page` extra page-dictionary entries.
fn simulated_fill_on(extra: &str, operands: &str, page: &str) -> (u8, u8, u8) {
    let bytes = pdf_with(
        extra,
        "/ColorSpace << /Sep 5 0 R >>",
        &format!("/Sep cs {operands} scn 0 0 20 20 re f"),
    );
    let bytes = String::from_utf8(bytes)
        .expect("the fixture is ASCII")
        .replacen(
            "/MediaBox [0 0 20 20]",
            &format!("/MediaBox [0 0 20 20] {page}"),
            1,
        )
        .into_bytes();
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut state = pdf_model::view::ViewState::of(&document);
    assert!(
        state.set_separation_simulation(true),
        "the default is off, so turning it on is a change"
    );
    let interpretation = pdf_model::content::interpret_with(&document, &page, &state);
    assert!(
        interpretation.is_complete(),
        "the fixture should draw completely: {:?}",
        interpretation.unsupported
    );
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let at = ((10 * raster.width) + 10) as usize * 4;
    (raster.data[at], raster.data[at + 1], raster.data[at + 2])
}

/// Two spot colourants whose `/Colorants` entries state blue and green, over a tint transform
/// that states red — the space `a_spot_components_own_separation_is_stated_and_not_taken`
/// measures the departure on.
fn two_spot_colourants() -> String {
    let program = "{ pop pop 1 0 0 }";
    format!(
        "5 0 obj\n[/DeviceN [/Spot1 /Spot2] /DeviceRGB 6 0 R 7 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length {} >>\n\
         stream\n{program}\nendstream\nendobj\n\
         7 0 obj\n<< /Subtype /NChannel /Colorants 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Spot1 [/Separation /Spot1 /DeviceRGB 9 0 R] \
         /Spot2 [/Separation /Spot2 /DeviceRGB 10 0 R] >>\nendobj\n\
         9 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 0 1] /N 1 >>\nendobj\n\
         10 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 1 0] /N 1 >>\nendobj\n",
        program.len().saturating_add(1)
    )
}

/// A spot colourant is rendered through its own `Separation` once the simulation is asked for.
///
/// ISO 32000-2 §8.6.6.5 states the per-component evaluation:
///
/// > For NChannel colour spaces, the components shall be evaluated individually; that is, only
/// > the ones not present on the output device shall use the alternate colour space of that
/// > component.
///
/// and Table 70 says which space a spot component's is: each `/Colorants` value "shall be an
/// array defining a Separation colour space for that colourant". `/Spot1`'s states blue, and
/// blue is what comes out — against the red the tint transform states, which is what the same
/// space draws with the preference off (`a_spot_components_own_separation_is_stated_and_not_taken`).
///
/// **`/Spot2` at a tint of zero is the second half of the assertion and not a spare operand.**
/// §10.8.3 step b) converts each separation "using a background matte of all white", and its
/// step c)'s multiply is Table 136's, whose NOTE 3 says what white does in it: "multiplying
/// with white leaves the original colour unchanged". So the second separation is the identity
/// here, exactly — and a reader that multiplied the two separations' XYZ without dividing by
/// the matte's white would scale every axis by that white and answer a colour the clause's own
/// NOTE forbids.
#[test]
fn a_spot_colourants_own_separation_is_what_the_simulation_renders() {
    assert_eq!(simulated_fill(&two_spot_colourants(), "1 0"), (0, 0, 255));
    assert_eq!(
        devicen_fill(&two_spot_colourants(), "1 0"),
        (255, 0, 0),
        "with the preference off the space still reverts through its tint transform"
    );
}

/// §10.8.3 step c)'s multiply, on two separations whose arithmetic is checkable by hand.
///
/// > - b) Convert each separation into "flat XYZ" (no gamma) and using a background matte of
/// >   all white.
/// > - c) Blend the resulting separations into a single result using a multiply blend (see
/// >   "Table 133 -Variables used in the basic compositing formula").
///
/// Both colourants state a neutral ramp from white to sRGB 0.5, so the multiply is one number
/// rather than three and the D50 white divides out of both sides. Flat XYZ means linear, so
/// each separation at full tint is sRGB's transfer function inverted at 0.5 —
/// `((0.5 + 0.055) / 1.055)^2.4 = 0.214041` of the matte — the product is `0.214041² =
/// 0.045814`, and the device colour is that linearity gammaed back: `1.055 × 0.045814^(1/2.4)
/// − 0.055 = 0.237012`, which is **60** of 255.
///
/// Table 136's own NOTE 3 is the check on the direction: "[t]he result colour is always at
/// least as dark as either of the two constituent colours", and 60 is darker than the 128 each
/// separation carries alone.
#[test]
fn two_separations_multiply_in_flat_xyz() {
    let program = "{ pop pop 1 0 0 }";
    let space = format!(
        "5 0 obj\n[/DeviceN [/Spot1 /Spot2] /DeviceRGB 6 0 R 7 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length {} >>\n\
         stream\n{program}\nendstream\nendobj\n\
         7 0 obj\n<< /Subtype /NChannel /Colorants 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Spot1 [/Separation /Spot1 /DeviceRGB 9 0 R] \
         /Spot2 [/Separation /Spot2 /DeviceRGB 9 0 R] >>\nendobj\n\
         9 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0.5 0.5 0.5] /N 1 >>\
         \nendobj\n",
        program.len().saturating_add(1)
    );
    assert_eq!(simulated_fill(&space, "1 1"), (60, 60, 60));
    // One separation alone is its own colour, to within the XYZ round trip step b) and step
    // d) make of it: 128 through the tint transform, (127, 127, 128) through the simulation.
    // `a_separation_space_is_the_same_colour_under_the_simulation` is where that round trip
    // does not happen at all, because a `Separation` space is not read as separations.
    assert_eq!(simulated_fill(&space, "1 0"), (127, 127, 128));
}

/// A `Separation` space is the same colour under the simulation, because it is one separation.
///
/// §10.8.3's step c) blends the separations "into a single result", and a product of one term
/// is that term. So the preference cannot move a page whose spot colours are `Separation`
/// spaces — which is most of them — and this is the assertion that says so rather than the
/// hope: the same space, the same tint, the two answers to §10.8.3's condition. Where the page
/// is separated, the separation goes to flat XYZ and back (steps b) and d)) and the price of that
/// round trip is at most one level; where it is not, one operation's single separation is never
/// converted at all and the colour is exact.
#[test]
fn a_separation_space_is_the_same_colour_under_the_simulation() {
    let space = "5 0 obj\n[/Separation /Spot /DeviceRGB 6 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 0.25 0.75] /N 1 >>\
         \nendobj\n";
    for tint in ["1", "0.5"] {
        let alternate = devicen_fill(space, tint);
        assert_eq!(unseparated_fill(space, tint), alternate, "{tint}");
        let separated = simulated_fill(space, tint);
        let apart = [
            separated.0.abs_diff(alternate.0),
            separated.1.abs_diff(alternate.1),
            separated.2.abs_diff(alternate.2),
        ];
        assert!(
            apart.iter().all(|levels| *levels <= 1),
            "{tint}: {separated:?} against {alternate:?}"
        );
    }
}

/// An `NChannel` space of process components alone is unmoved by the preference.
///
/// Its components share one alternate space — Table 71's `/ColorSpace` — so §8.6.6.5's
/// per-component evaluation is already complete for it without §10.8.3 combining anything
/// (ADR 1103), and there is nothing for the simulation to do. Running §10.8.3 over it would
/// replace the process space's own account of its four colourants with a multiply of four
/// filters in series, which is a different picture and a worse one.
#[test]
fn a_process_only_nchannel_is_unmoved_by_the_simulation() {
    let space = nchannel("/Yellow /Cyan", 2, "NChannel", CMYK_PROCESS);
    assert_eq!(
        simulated_fill(&space, "1 0.5"),
        devicen_fill(&space, "1 0.5")
    );
    assert_eq!(devicen_fill(&space, "1 0.5"), cmyk_fill("0.5 0 1 0"));
}

/// A `/None` component contributes no separation, under the simulation as without it.
///
/// §8.6.6.5 is why: the name "indicates that the corresponding colour component shall never be
/// painted on the page". A separation carrying no colourant is the matte's own white, which
/// Table 136's NOTE 3 makes the identity of step c)'s multiply, so the page shows the other
/// colourant's colour and the operand attached to `/None` changes nothing.
#[test]
fn a_none_component_adds_no_separation_to_the_simulation() {
    let program = "{ pop pop 1 0 0 }";
    let space = format!(
        "5 0 obj\n[/DeviceN [/Spot1 /None] /DeviceRGB 6 0 R 7 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length {} >>\n\
         stream\n{program}\nendstream\nendobj\n\
         7 0 obj\n<< /Subtype /NChannel /Colorants 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Spot1 [/Separation /Spot1 /DeviceRGB 9 0 R] >>\nendobj\n\
         9 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 0 1] /N 1 >>\nendobj\n",
        program.len().saturating_add(1)
    );
    assert_eq!(simulated_fill(&space, "1 0"), (0, 0, 255));
    assert_eq!(simulated_fill(&space, "1 1"), (0, 0, 255));
}

/// A spot colourant with no `/Colorants` entry keeps the whole tint transform, not half of it.
///
/// §8.6.6.5 makes the dictionary the only place a spot component's own space can come from —
/// Table 70 has it "[r]equired if Subtype is NChannel and the colour space includes spot
/// colourants" — and the clause's own guideline is what decides the fallback: a processor
/// "should apply either the specified tint transformation function or invoke the same
/// alternative blending algorithm for all DeviceN instances in the document". Half a space
/// evaluated one way and half the other is the mixture that warns against, so the space reverts
/// whole and the preference changes nothing.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.6.6.5 and Table 70 verbatim, and a quotation is not marked up"
)]
///
/// **That is the route one painting operation takes**, on a page §10.8.3 does not separate. On a
/// page it does, every colourant has a plane and step b) reads each from the space that states it
/// most directly (ADR 1317): `Spot1` from its `/Colorants` entry, blue at a tint of 1, and `Spot2`,
/// which has none, from the tint transform with its component alone — red, because this transform
/// states red whatever it is given. Step c) multiplies the two: blue's flat XYZ over D50 is
/// (0.14838, 0.06061, 0.86568) and red's (0.45222, 0.22248, 0.01688), their product times D50 is
/// (0.06470, 0.01349, 0.01206), and step d) takes that to sRGB (116, 0, 37).
#[test]
fn a_spot_component_without_its_separation_keeps_the_tint_transform() {
    let program = "{ pop pop 1 0 0 }";
    let space = format!(
        "5 0 obj\n[/DeviceN [/Spot1 /Spot2] /DeviceRGB 6 0 R 7 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length {} >>\n\
         stream\n{program}\nendstream\nendobj\n\
         7 0 obj\n<< /Subtype /NChannel /Colorants 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Spot1 [/Separation /Spot1 /DeviceRGB 9 0 R] >>\nendobj\n\
         9 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 0 1] /N 1 >>\nendobj\n",
        program.len().saturating_add(1)
    );
    assert_eq!(unseparated_fill(&space, "1 0"), (255, 0, 0));
    let separated = simulated_fill(&space, "1 0");
    assert!(
        [
            separated.0.abs_diff(116),
            separated.1.abs_diff(0),
            separated.2.abs_diff(37)
        ]
        .iter()
        .all(|levels| *levels <= 1),
        "blue times red on the separated page: {separated:?}"
    );
}

/// A process component and a spot colourant are two separations, and they multiply.
///
/// This is the shape §8.6.6.5's sentence is written for and the one ADR 1103's process route
/// cannot answer: the `/Process` dictionary accounts for `/Cyan` and says nothing about
/// `/Spot1`, so "[a]ny component not specified in the process dictionary shall be considered
/// to be a spot colourant" and the two have different alternate spaces. Step c) multiplies
/// them. The assertion is the clause's ordering rather than a constant: full cyan alone, full
/// `/Spot1` alone, and the two together, where the last is at least as dark as either in every
/// channel — Table 136's NOTE 3, "[t]he result colour is always at least as dark as either of
/// the two constituent colours".
///
/// **`/Spot1` states a neutral ramp, and that is what makes the NOTE readable at the raster.**
/// The multiply happens in XYZ, where the product is componentwise no larger than either term
/// by construction; the conversion to sRGB after it is a matrix with negative coefficients, so
/// a *chromatic* pair can come out of it with an sRGB component larger than one of its terms
/// had while every XYZ component fell. A neutral separation scales all three axes by one
/// factor, which no matrix can undo, so the NOTE's ordering survives step d) and the test is
/// about step c) rather than about the gamut.
#[test]
fn a_process_component_and_a_spot_colourant_multiply() {
    let program = "{ pop pop 1 0 0 }";
    let space = format!(
        "5 0 obj\n[/DeviceN [/Cyan /Spot1] /DeviceRGB 6 0 R 7 0 R]\nendobj\n\
         6 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length {} >>\n\
         stream\n{program}\nendstream\nendobj\n\
         7 0 obj\n<< /Subtype /NChannel /Process 10 0 R /Colorants 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Spot1 [/Separation /Spot1 /DeviceRGB 9 0 R] >>\nendobj\n\
         9 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0.5 0.5 0.5] /N 1 >>\
         \nendobj\n\
         10 0 obj\n<< {CMYK_PROCESS} >>\nendobj\n",
        program.len().saturating_add(1)
    );
    let cyan = simulated_fill(&space, "1 0");
    let spot = simulated_fill(&space, "0 1");
    let both = simulated_fill(&space, "1 1");
    assert!(
        both.0 <= cyan.0 && both.1 <= cyan.1 && both.2 <= cyan.2,
        "the product is at least as dark as the cyan separation: {both:?} against {cyan:?}"
    );
    assert!(
        both.0 <= spot.0 && both.1 <= spot.1 && both.2 <= spot.2,
        "and at least as dark as the spot separation: {both:?} against {spot:?}"
    );
    assert!(
        both.1 < cyan.1 && both.1 < spot.1,
        "and strictly darker than either where both colourants absorb: {both:?}"
    );
    assert_eq!(
        devicen_fill(&space, "1 1"),
        (255, 0, 0),
        "with the preference off the same space is its tint transform's red"
    );
}

/// The centre pixel of a page drawn with §10.8.3's simulation asked for, or without it.
fn centre_colour_in(bytes: Vec<u8>, simulate: bool) -> (u8, u8, u8) {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut state = pdf_model::view::ViewState::of(&document);
    state.set_separation_simulation(simulate);
    let interpretation = pdf_model::content::interpret_with(&document, &page, &state);
    assert!(
        interpretation.is_complete(),
        "the fixture should draw completely: {:?}",
        interpretation.unsupported
    );
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let at = ((10 * raster.width) + 10) as usize * 4;
    (raster.data[at], raster.data[at + 1], raster.data[at + 2])
}

/// On §10.8.3's simulated press a `DeviceGray` colour is the press's black ink alone.
///
/// Step a) of §10.8.3 processes the page "as if separations were to be created for a simulated
/// device that supports subtractive process colourants", whose process colours the output
/// intent's `DestOutputProfile` determines, and §10.3.2 says what a grey becomes on a device
/// whose native colour space is CMYK:
///
/// > If the native device colour space is CMYK, then converting colours in the DeviceGray colour
/// > space to that CMYK should follow the method described in 10.4.2.3
///
/// whose formula is cyan, magenta and yellow `0.0` and black `1.0 − gray`. So `0.5 g` draws
/// exactly as `0 0 0 0.5 k` does on the press, in a file that is not PDF/A (ADR 2758). On screen
/// the sentence's condition does not hold, and the screen previews the same press by the owner's
/// choice of §14.11.5's optional `AToB` use, so there too the grey is the half-black ink (A810,
/// ADR 2765).
#[test]
fn a_grey_is_the_presss_black_ink_on_the_simulated_press() {
    let mut hex = String::new();
    for byte in paper_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    let intent = format!(
        "5 0 obj\n<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (test) \
         /DestOutputProfile 6 0 R >>\nendobj\n\
         6 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream\n\
         endobj\n",
        hex.len().saturating_add(1)
    );
    let page = |content: &str| pdf_with_catalog(&intent, "/OutputIntents [5 0 R]", "", content);
    let grey = "0.5 g 0 0 20 20 re f";
    let black_ink = "0 0 0 0.5 k 0 0 20 20 re f";
    let on_press = centre_colour_in(page(grey), true);
    assert_eq!(
        on_press,
        centre_colour_in(page(black_ink), true),
        "§10.4.2.3's black 1 − gray on the simulated press"
    );
    assert_eq!(
        centre_colour_in(page(grey), false),
        centre_colour_in(page(black_ink), false),
        "and on screen, the press previewed through the intent's profile"
    );
    // The fixture discriminates: the press's half-black ink is not this reader's neutral grey,
    // which `0.5 g` draws as (128, 128, 128) with no intent.
    assert!(
        on_press.0.abs_diff(128) > 20,
        "half the black ink, {on_press:?}, is not the neutral grey"
    );

    // And it is still `DeviceGray` to §8.6.7: the nonzero overprint mode applies "only to
    // painting operations that use the current colour in the graphics state when the current
    // colour space is DeviceCMYK (or is implicitly converted to DeviceCMYK", and §8.6.5.7's
    // implicit conversion is of CIE-based spaces. So under `op true` and `OPM 1` the grey's three
    // zero inks still take the mark, and the cyan beneath it is knocked out.
    let overprinted = pdf_with_catalog(
        &intent,
        "/OutputIntents [5 0 R]",
        "/ExtGState << /GS0 << /OP true /op true /OPM 1 >> >>",
        "1 0 0 0 k 0 0 20 20 re f /GS0 gs 0.5 g 0 0 20 20 re f",
    );
    assert_eq!(
        centre_colour_in(overprinted, true),
        on_press,
        "a grey under OPM 1 knocks out the process inks beneath it"
    );
}
