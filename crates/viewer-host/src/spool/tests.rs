use std::sync::Arc;

use pdf_model::icc::{Profile, Rendering};
use pdf_model::output_intent::{OutputIntent, PrintPress};
use pdf_model::print_conversion::PrintConversion;
use pdf_render::{Raster, RasterFormat};
use pdf_syntax::{Document, Object};

use super::{Colourants, PaperLies, Spool, SpoolError, number};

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
        drawn_in: false,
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

/// A page drawn in its press's own components goes into the spool as drawn: the same bytes, under
/// the press's profile, with nothing converted (§11.4.7's equivalent spaces, §8.6.5.7; ADR 9142).
/// A job that does not send the press's colourants leaves such a page out and says so.
#[test]
fn an_inked_page_is_spooled_as_drawn_under_the_presss_profile() {
    let press = press();
    let inked = render_cpu::PressRaster {
        width: 2,
        height: 1,
        cmyk: vec![0, 0, 0, 255, 128, 0, 0, 0],
    };
    let sheet = |inked: &render_cpu::PressRaster| crate::printing::PrintedSheet {
        page: 0,
        raster: None,
        inked: Some(inked.clone()),
        converted: None,
        reports: Vec::new(),
        stopped: false,
    };
    let mut job = super::SpoolingJob::new(1.0, true, Rendering::compensating());
    job.add_sheet(sheet(&inked), Some(&press));
    let spooled = job.finish();
    assert_eq!((spooled.in_press, spooled.in_rgb), (1, 0));
    assert!(
        spooled
            .notes
            .iter()
            .any(|note| note.contains("with nothing converted")),
        "{:?}",
        spooled.notes
    );
    let document = Document::open(spooled.bytes).expect("the spool is a PDF");
    let page = pdf_model::page::Pages::new(&document)
        .get(0)
        .expect("a page")
        .dict;
    let image = image_of(&document, &page);
    assert_eq!(
        document.decoded_stream_data(&image).as_deref(),
        Some(inked.cmyk.as_slice())
    );
    let space = document.get_key(&image.dict, "ColorSpace");
    let profile = space
        .as_array()
        .and_then(|space| space.get(1).cloned())
        .expect("[/ICCBased n 0 R]");
    let stream = document.resolve(&profile);
    assert_eq!(
        document
            .decoded_stream_data(stream.as_stream().expect("a stream"))
            .as_deref(),
        Some(press.bytes.as_ref())
    );

    let mut job = super::SpoolingJob::new(1.0, false, Rendering::compensating());
    job.add_sheet(sheet(&inked), Some(&press));
    let spooled = job.finish();
    assert_eq!((spooled.in_press, spooled.in_rgb), (0, 0));
    assert!(
        spooled
            .notes
            .iter()
            .any(|note| note.starts_with("page 1 did not print")),
        "{:?}",
        spooled.notes
    );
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

/// A page that lies across its paper is turned a quarter counterclockwise onto it, and one that
/// lies as its paper does is not: RFC 8011 section 5.2.10's `landscape`, written into the page as
/// Table 31's `/Rotate`, which counts clockwise. Read back by this tree's own parser, a Letter page
/// on its side then stands 612 by 792; on a label that is itself wide it is the upright page that
/// is turned; and a square page, or a job whose paper nobody stated, is left alone.
#[test]
fn a_page_across_its_paper_is_turned_onto_it() {
    let upright = (612.0_f32, 792.0_f32);
    let across = (792.0_f32, 612.0_f32);
    let square = (612.0_f32, 612.0_f32);
    for (paper, turned) in [
        (None, [0, 0, 0]),
        (Some(PaperLies::Upright), [0, 270, 0]),
        (Some(PaperLies::Across), [270, 0, 0]),
    ] {
        let mut spool = Spool::new();
        for (width, height) in [upright, across, square] {
            spool
                .add_page(&raster(), width, height, None)
                .expect("a page of a stated size");
        }
        if let Some(paper) = paper {
            spool.lie_on(paper);
        }
        let document = Document::open(spool.finish()).expect("the spool is a PDF");
        let pages = pdf_model::page::Pages::new(&document);
        assert_eq!(pages.len(), 3);
        for (index, turned) in turned.into_iter().enumerate() {
            let page = pages.get(index).expect("a page").dict;
            let stated = document.get_key(&page, "Rotate").as_integer().unwrap_or(0);
            assert_eq!(stated, turned, "page {index} on {paper:?}");
        }
    }
}

/// The back of a leaf with one page is a page of the front's size and turn, with no contents and an
/// empty resource dictionary, which is Table 31's empty page; before the first page there is no
/// front, and nothing is added.
#[test]
fn a_blank_page_is_the_size_of_the_page_before_it_and_holds_nothing() {
    let mut spool = Spool::new();
    spool.add_blank_page();
    assert_eq!(spool.page_count(), 0);
    spool
        .add_page(&raster(), 792.0, 612.0, None)
        .expect("a page of a stated size");
    spool.add_blank_page();
    spool.lie_on(PaperLies::Upright);
    let document = Document::open(spool.finish()).expect("the spool is a PDF");
    assert!(
        document.repairs().is_empty(),
        "the spool needed repair: {:?}",
        document.repairs()
    );
    let pages = pdf_model::page::Pages::new(&document);
    assert_eq!(pages.len(), 2);
    let front = pages.get(0).expect("the front").dict;
    let back = pages.get(1).expect("the back").dict;
    assert!(front.get("Contents").is_some());
    assert!(back.get("Contents").is_none());
    assert_eq!(back.get("MediaBox"), front.get("MediaBox"));
    assert_eq!(back.get("Rotate"), front.get("Rotate"));
    let resources = document.get_key(&back, "Resources");
    assert!(
        resources
            .as_dict()
            .is_some_and(pdf_syntax::Dictionary::is_empty)
    );
}

/// A spool holds no more than its budget: the page that would take it past is refused by the
/// figure, the pages before it are still a file, and nothing of the refused page is counted. The
/// budget here is one small page's worth, so that the test holds nothing itself (ADR 9678).
#[test]
fn a_page_past_the_spool_s_budget_is_refused() {
    let mut spool = Spool::new();
    spool
        .add_page(&raster(), 2.0, 1.0, None)
        .expect("the first page fits");
    spool.most = spool.out.len();
    let error = spool
        .add_page(&raster(), 2.0, 1.0, None)
        .expect_err("the second does not");
    assert!(matches!(error, SpoolError::Full(_)), "{error}");
    assert_eq!(spool.page_count(), 1);
    assert_eq!(spool.sizes().len(), 1);
    Document::open(spool.finish()).expect("the spool is still a PDF");
}
