//! A `DCTDecode` image with `/ImageMask true`: refused by name, never painted as the grey picture
//! its frame is (ADR 7826).
//!
//! ISO 32000-2 §8.9.6.2 makes a stencil's samples one bit; Table 87 says a `DCTDecode` filter
//! "shall always deliver 8-bit samples"; §8.9.5.1 says an image dictionary whose entries are
//! inconsistent with each other "shall cause an error". The frame is `tests/cut/grey.jpg`, 48 × 200
//! grey samples, so a page that painted it as a picture would show grey where the fill is red.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and the offsets are within \
              fixtures written in this file"
)]

use std::fmt::Write as _;

use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

/// Pixel budget, far above the 40×40 pages these tests build.
const GENEROUS: u64 = 1 << 30;

/// The grey JPEG frame both fixtures carry.
const FRAME: &[u8] = include_bytes!("cut/grey.jpg");

/// One numbered stream object, with the `/Length` its data actually has.
fn stream_object(number: usize, dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!(
        "{number} 0 obj\n<< {dict} /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    out
}

/// A one-page 40×40 file whose content is `content`, drawing image object 5 as `/Im`, with
/// `more` as objects 6 onwards.
fn page(content: &str, image: Vec<u8>, more: Vec<Vec<u8>>) -> Vec<u8> {
    let mut objects = vec![
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] \
          /Resources << /XObject << /Im 5 0 R >> >> /Contents 4 0 R >>\nendobj\n"
            .to_vec(),
        stream_object(4, "", content.as_bytes()),
        image,
    ];
    objects.extend(more);
    let mut out = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::new();
    for object in &objects {
        offsets.push(out.len());
        out.extend_from_slice(object);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let mut trailer = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(trailer, "{offset:010} 00000 n ");
    }
    let _ = write!(
        trailer,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.extend_from_slice(trailer.as_bytes());
    out
}

/// What the page reports, as one string, and its pixels on a transparent background.
fn drawn(bytes: Vec<u8>) -> (String, pdf_render::Raster) {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    assert!(!document.was_recovered(), "the fixture has exact offsets");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    let reported = format!("{:?}", interpretation.unsupported);
    let target = TargetSpec::for_page(&interpretation.display_list, 1.0, GENEROUS)
        .expect("a 40x40 page is a valid target");
    let raster = CpuRasterizer::new()
        .rasterize(&interpretation.display_list, target)
        .expect("the page draws");
    (reported, raster)
}

/// Whether every pixel of `raster` is the white of the paper: nothing was painted on it.
fn blank(raster: &pdf_render::Raster) -> bool {
    raster.data.iter().all(|&byte| byte == 255)
}

/// The stencil drawn under a red fill: the image is refused, by a report that names the two
/// entries, and nothing of it reaches the page.
#[test]
fn a_dct_coded_image_mask_is_refused_by_name() {
    let image = stream_object(
        5,
        "/Type /XObject /Subtype /Image /Width 48 /Height 200 /ImageMask true \
         /Filter /DCTDecode",
        FRAME,
    );
    let (reported, raster) = drawn(page("1 0 0 rg 40 0 0 40 0 0 cm /Im Do", image, Vec::new()));
    assert!(
        reported.contains("shall always deliver 8-bit samples"),
        "the refusal names Table 87's sentence: {reported}"
    );
    assert!(
        blank(&raster),
        "the frame is not painted, as a picture or at all"
    );
}

/// The same stream as a colour image's `/Mask`: the mask is reported unusable, by the same
/// sentence, rather than read as a mask of every pixel.
#[test]
fn a_dct_coded_image_mask_named_as_a_mask_is_reported_unusable() {
    let blue: Vec<u8> = [0u8, 0, 255].repeat(48 * 200);
    let image = stream_object(
        5,
        "/Type /XObject /Subtype /Image /Width 48 /Height 200 /ColorSpace /DeviceRGB \
         /BitsPerComponent 8 /Mask 6 0 R",
        &blue,
    );
    let stencil = stream_object(
        6,
        "/Type /XObject /Subtype /Image /Width 48 /Height 200 /ImageMask true \
         /Filter /DCTDecode",
        FRAME,
    );
    let (reported, _) = drawn(page("40 0 0 40 0 0 cm /Im Do", image, vec![stencil]));
    assert!(
        reported.contains("shall always deliver 8-bit samples"),
        "the mask is said to be unusable, and why: {reported}"
    );
}
