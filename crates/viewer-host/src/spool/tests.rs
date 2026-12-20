use std::sync::Arc;

use pdf_model::icc::{Profile, Rendering};
use pdf_model::output_intent::{OutputIntent, PrintPress};
use pdf_model::print_conversion::PrintConversion;
use pdf_render::{Raster, RasterFormat};
use pdf_syntax::{Document, Object};

use super::{Colourants, Spool, SpoolError, number};

/// A real press profile, carried for the archive's press conversions (`data/icc/PROVENANCE.md`).
pub(crate) fn press() -> PrintPress {
    let bytes: Arc<[u8]> = Arc::from(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/icc/GRACoL2006_Coated1v2.icc"
        ))
        .as_slice(),
    );
    PrintPress {
        profile: Arc::new(Profile::parse(&bytes).expect("the press profile parses")),
        bytes,
        intent: OutputIntent {
            subtype: Some("GTS_PDFX".to_owned()),
            condition: Some("GRACoL 2006 Coated".to_owned()),
        },
    }
}

/// A two-by-one page: opaque red, and a pixel the page does not cover.
fn raster() -> Raster {
    Raster {
        width: 2,
        height: 1,
        format: RasterFormat::Rgba8,
        data: vec![255, 0, 0, 255, 0, 0, 0, 0],
    }
}

/// The object the page's `/P` image is, read back from the finished file.
fn image_of(document: &Document, page: &pdf_syntax::Dictionary) -> Arc<pdf_syntax::Stream> {
    let resources = document.get_key(page, "Resources");
    let xobjects = document.get_key(resources.as_dict().expect("resources"), "XObject");
    document
        .get_key(xobjects.as_dict().expect("an XObject dictionary"), "P")
        .as_stream()
        .expect("the page's image")
        .clone()
}

/// The container RFC 0009 section 2.8 names, read back by this tree's own parser: one page a
/// drawn page, each one image placed by one `Do` at the sheet's size, the press's colourants in
/// an `ICCBased` space whose stream is the intent's own profile, and the profile written once.
#[test]
fn a_cmyk_spool_is_a_pdf_of_one_image_a_page_in_the_presss_own_space() {
    let press = press();
    let rendering = Rendering::compensating();
    let mut spool = Spool::new();
    for _ in 0..2 {
        assert_eq!(
            spool
                .add_page(&raster(), 612.0, 792.0, Some((&press, rendering)))
                .expect("spooled"),
            Colourants::PressCmyk
        );
    }
    assert_eq!(spool.page_count(), 2);
    let bytes = spool.finish();
    assert!(bytes.starts_with(b"%PDF-1.7\n"));
    let document = Document::open(bytes).expect("the spool is a PDF");
    assert!(
        document.repairs().is_empty(),
        "the spool needed repair: {:?}",
        document.repairs()
    );
    let pages = pdf_model::page::Pages::new(&document);
    assert_eq!(pages.len(), 2);
    let expected = PrintConversion::new(Arc::clone(&press.profile), rendering)
        .expect("a press")
        .separate(&raster().data, 2, 1)
        .expect("two pixels");
    let mut profiles = Vec::new();
    for index in 0..2 {
        let page = pages.get(index).expect("a page").dict;
        let image = image_of(&document, &page);
        assert_eq!(
            document.decoded_stream_data(&image).as_deref(),
            Some(expected.as_slice())
        );
        let space = document.get_key(&image.dict, "ColorSpace");
        let space = space.as_array().expect("[/ICCBased n 0 R]");
        assert_eq!(
            space
                .first()
                .and_then(Object::as_name)
                .map(pdf_syntax::Name::as_bytes),
            Some(&b"ICCBased"[..])
        );
        let profile = space.get(1).cloned().expect("the profile's reference");
        let stream = document.resolve(&profile);
        let stream = stream.as_stream().expect("a stream");
        assert_eq!(
            document.decoded_stream_data(stream).as_deref(),
            Some(press.bytes.as_ref())
        );
        assert_eq!(document.get_key(&stream.dict, "N").as_integer(), Some(4));
        profiles.push(format!("{profile:?}"));
        let contents = document.get_key(&page, "Contents");
        assert_eq!(
            document
                .decoded_stream_data(contents.as_stream().expect("a content stream"))
                .as_deref(),
            Some(&b"q 612 0 0 792 0 0 cm /P Do Q"[..])
        );
    }
    assert_eq!(profiles[0], profiles[1], "the profile is written once");
}

/// Where the printer takes no CMYK the page goes as the screen draws it, laid on white paper.
#[test]
fn an_rgb_spool_carries_the_page_as_the_screen_draws_it() {
    let mut spool = Spool::new();
    assert_eq!(
        spool
            .add_page(&raster(), 10.5, 20.0, None)
            .expect("spooled"),
        Colourants::Rgb
    );
    let document = Document::open(spool.finish()).expect("the spool is a PDF");
    let page = pdf_model::page::Pages::new(&document)
        .get(0)
        .expect("a page")
        .dict;
    let image = image_of(&document, &page);
    assert_eq!(
        document.decoded_stream_data(&image).as_deref(),
        Some(&[255, 0, 0, 255, 255, 255][..])
    );
    assert_eq!(
        document
            .get_key(&image.dict, "ColorSpace")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"DeviceRGB".to_vec())
    );
}

/// The structure is fixed text around the streams, so the bytes of an empty spool are known in
/// full: the header, the page tree and catalog held as objects 1 and 2, and a table whose offsets
/// are where those objects start.
#[test]
fn an_empty_spool_is_the_structure_alone_byte_for_byte() {
    let bytes = Spool::new().finish();
    let expected = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n\
2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n\
1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
xref\n0 3\n0000000000 65535 f \n0000000067 00000 n \n0000000015 00000 n \n\
trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n116\n%%EOF\n";
    assert_eq!(
        String::from_utf8_lossy(&bytes),
        String::from_utf8_lossy(expected)
    );
}

/// A sheet with no size is refused by its numbers, and a raster of the wrong length by its shape.
#[test]
fn a_page_with_no_size_or_the_wrong_length_is_refused() {
    let mut spool = Spool::new();
    assert!(matches!(
        spool.add_page(&raster(), 0.0, 10.0, None),
        Err(SpoolError::Size(..))
    ));
    let mut short = raster();
    short.data.pop();
    assert!(matches!(
        spool.add_page(&short, 10.0, 10.0, None),
        Err(SpoolError::Shape(_))
    ));
    assert_eq!(spool.page_count(), 0);
}

/// Sizes are written with no exponent and no trailing zeros.
#[test]
fn a_size_is_written_as_a_plain_real() {
    assert_eq!(number(612.0), "612");
    assert_eq!(number(595.276), "595.276");
    assert_eq!(number(10.5), "10.5");
}
