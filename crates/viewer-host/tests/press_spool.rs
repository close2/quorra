//! A granted print spooled end to end: the document opened in the core, the print let through,
//! each page drawn for paper, and the spool converted through the output intent's `B2A` where
//! the printer takes it (ISO 32000-2 §14.11.5, Table 401; RFC 0009 sections 2.6 to 2.8; ADRs
//! 3909 and 3910) — and, for a page whose group composites in that press, the page's own
//! components written as drawn (§11.4.7, §8.6.5.7; ADR 9142).
#![expect(
    clippy::expect_used,
    reason = "the fixture's helpers are test code, and a fixture that does not open is the failure"
)]

use std::io::Write as _;
use std::sync::Arc;

use pdf_model::icc::{Profile, Rendering};
use pdf_model::print_conversion::PrintConversion;
use pdf_render::Rasterizer as _;
use render_cpu::CpuRasterizer;
use viewer_core::{Answer, Command, DocumentId, Event, Printing, Query, Rendered, Viewer};
use viewer_host::spool::spool_granted;

const DOCUMENT: DocumentId = DocumentId(2302);

/// The press profile the fixture's output intent names (`data/icc/PROVENANCE.md`).
const PRESS: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../data/icc/GRACoL2006_Coated1v2.icc"
));

/// One 20 × 10 point page filled with `DeviceRGB` red, under a catalog output intent whose
/// `/DestOutputProfile` is [`PRESS`].
fn document() -> Vec<u8> {
    document_of(b"", b"1 0 0 rg 0 0 20 10 re f")
}

/// [`document`]'s page with `page` added to its dictionary and `content` as its contents.
fn document_of(page: &[u8], content: &[u8]) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX \
          /OutputCondition (GRACoL 2006 Coated) /DestOutputProfile 5 0 R >>] >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        [
            &b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 10] /Contents 4 0 R "[..],
            page,
            b" >>",
        ]
        .concat(),
    ];
    let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    stream.extend_from_slice(content);
    stream.extend_from_slice(b"\nendstream");
    objects.push(stream);
    let mut profile = format!("<< /N 4 /Length {} >>\nstream\n", PRESS.len()).into_bytes();
    profile.extend_from_slice(PRESS);
    profile.extend_from_slice(b"\nendstream");
    objects.push(profile);
    let mut output = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(output.len());
        let _ = writeln!(output, "{} 0 obj", index.saturating_add(1));
        output.extend_from_slice(object);
        output.extend_from_slice(b"\nendobj\n");
    }
    let xref = output.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(output, "xref\n0 {size}");
    output.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(output, "{offset:010} 00000 n ");
    }
    let _ = write!(
        output,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    output
}

/// Answers every render request, so the core settles as a window would.
fn settle(viewer: &mut Viewer, events: Vec<Event>) {
    for event in events {
        let Event::NeedsRender(request) = event else {
            continue;
        };
        let raster = CpuRasterizer::new()
            .rasterize(&request.list, request.target)
            .expect("the small fixture rasterizes");
        let more: Vec<_> = viewer
            .handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Raster(raster),
            })
            .collect();
        settle(viewer, more);
    }
}

/// The fixture opened and its print granted on a 20 × 10 point sheet at 150 dpi.
fn granted() -> (Viewer, f32) {
    granted_of(document())
}

/// `bytes` opened and its print granted as [`granted`] grants the fixture's.
fn granted_of(bytes: Vec<u8>) -> (Viewer, f32) {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let opened: Vec<_> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    settle(&mut viewer, opened);
    let sheet = viewer_host::printing::sheet(20.0, 10.0, Some(150.0));
    let started: Vec<_> = viewer
        .handle(Command::Print(Printing::Start(sheet)))
        .collect();
    assert!(
        started
            .iter()
            .any(|event| viewer_host::print_submission::PrintGrant::of(event).is_some()),
        "the document grants the print"
    );
    settle(&mut viewer, started);
    (viewer, sheet.scale)
}

/// The page's own image, read back from the spool.
fn spooled_image(bytes: Vec<u8>) -> (pdf_syntax::Document, Arc<pdf_syntax::Stream>) {
    let document = pdf_syntax::Document::open(bytes).expect("the spool is a PDF");
    let page = pdf_model::page::Pages::new(&document)
        .get(0)
        .expect("one page")
        .dict;
    let resources = document.get_key(&page, "Resources");
    let xobjects = document.get_key(resources.as_dict().expect("resources"), "XObject");
    let image = document
        .get_key(xobjects.as_dict().expect("an XObject dictionary"), "P")
        .as_stream()
        .expect("the page's image")
        .clone();
    (document, image)
}

/// A printer that takes the press's CMYK gets a page whose group states RGB drawn for paper in
/// that RGB — §11.4.7's "unless" — and converted through the intent's `B2A`: the spooled samples
/// are exactly that conversion of the core's own print raster, the sheet is the page's 20 × 10
/// points, and the job names the press once.
#[test]
fn a_page_drawn_through_a_press_is_spooled_in_its_colourants() {
    let (mut viewer, scale) = granted_of(document_of(
        b"/Group << /S /Transparency /CS /DeviceRGB >>",
        b"1 0 0 rg 0 0 20 10 re f",
    ));
    let rendering = Rendering::compensating();
    let spooled = spool_granted(&mut viewer, 0..1, scale, true, rendering);
    assert_eq!(
        (spooled.in_press, spooled.in_rgb),
        (1, 0),
        "{:?}",
        spooled.notes
    );
    assert!(
        spooled
            .notes
            .iter()
            .any(|note| note.contains("GRACoL 2006 Coated")),
        "{:?}",
        spooled.notes
    );
    let Answer::PrintPage(printed) = viewer.query(Query::PrintPage(0)) else {
        panic!("the granted job hands out page one");
    };
    let raster = CpuRasterizer::new()
        .rasterize(&printed.list, printed.target.expect("a target"))
        .expect("the page draws");
    let press = Arc::new(Profile::parse(PRESS).expect("the press parses"));
    let expected = PrintConversion::new(press, rendering)
        .expect("GRACoL carries B2A tables")
        .separate(&raster.data, raster.width, raster.height)
        .expect("the raster's shape");
    let (document, image) = spooled_image(spooled.bytes);
    assert_eq!(
        document.decoded_stream_data(&image).as_deref(),
        Some(expected.as_slice())
    );
    // Red through a coated press: magenta and yellow dominate, cyan is low.
    let red = &expected[0..4];
    assert!(red[1] > 200 && red[2] > 200 && red[0] < 60, "{red:?}");
    let page = pdf_model::page::Pages::new(&document)
        .get(0)
        .expect("one page")
        .dict;
    let media = document.get_key(&page, "MediaBox");
    let media: Vec<f64> = media
        .as_array()
        .expect("a box")
        .iter()
        .filter_map(pdf_syntax::Object::as_number)
        .collect();
    assert_eq!(media.len(), 4);
    assert!(
        (media[2] - 20.0).abs() < 0.5 && (media[3] - 10.0).abs() < 0.5,
        "{media:?}"
    );
}

/// A printer that takes no CMYK is sent the screen's RGB, the default every toolkit window keeps.
#[test]
fn a_printer_that_takes_no_cmyk_is_sent_the_screens_rgb() {
    let (mut viewer, scale) = granted();
    let spooled = spool_granted(&mut viewer, 0..1, scale, false, Rendering::compensating());
    assert_eq!((spooled.in_press, spooled.in_rgb), (0, 1));
    let (document, image) = spooled_image(spooled.bytes);
    let samples = document
        .decoded_stream_data(&image)
        .expect("the image decodes");
    assert_eq!(&samples[0..3], &[255, 0, 0]);
}

/// §11.4.7 and §11.7.2: a page group stating `/DeviceCMYK` under the press's intent composites in
/// that press, so the print is the page's own components with nothing converted (§8.6.5.7, ADR
/// 9142). A solid `0 0 0 1 k` comes out black alone — the 4 → 3 → 4 round trip ADR 3909 priced
/// would have added cyan, magenta and yellow — and a solid `1 0 0 0 k` cyan alone.
#[test]
fn a_page_composited_in_its_press_is_spooled_as_its_own_components() {
    let (mut viewer, scale) = granted_of(document_of(
        b"/Group << /S /Transparency /CS /DeviceCMYK >>",
        b"0 0 0 1 k 0 0 10 10 re f 1 0 0 0 k 10 0 10 10 re f",
    ));
    let spooled = spool_granted(&mut viewer, 0..1, scale, true, Rendering::compensating());
    assert_eq!(
        (spooled.in_press, spooled.in_rgb),
        (1, 0),
        "{:?}",
        spooled.notes
    );
    assert!(
        spooled
            .notes
            .iter()
            .any(|note| note.contains("with nothing converted")),
        "{:?}",
        spooled.notes
    );
    let (document, image) = spooled_image(spooled.bytes);
    let width = usize::try_from(
        document
            .get_key(&image.dict, "Width")
            .as_integer()
            .expect("a width"),
    )
    .expect("a positive width");
    let samples = document
        .decoded_stream_data(&image)
        .expect("the image decodes");
    let pixels = samples.as_chunks::<4>().0;
    assert_eq!(
        pixels.first(),
        Some(&[0, 0, 0, 255]),
        "the left half is black alone"
    );
    // The page's 20 points are 41.67 pixels at 150 dpi, so the last column is two thirds
    // covered (§10.7.4); the one before it is wholly inside the cyan.
    assert_eq!(
        pixels.get(width.saturating_sub(2)),
        Some(&[255, 0, 0, 0]),
        "the right half is cyan alone"
    );
}

/// §11.4.7: "The page group's initial blending colour space is inherited from the native colour
/// space of the actual, assumed or simulated output device." A page that states no blending space,
/// printed onto the press its intent describes, composites in that press and prints as its own
/// components (§8.6.5.7, ADR 9174): a solid `0 0 0 1 k` is black alone. The same page sent to a
/// printer that takes no CMYK is the screen's RGB, its device being three components.
#[test]
fn a_page_stating_no_blending_space_prints_in_the_press_it_is_printed_on() {
    let bytes = || document_of(b"", b"0 0 0 1 k 0 0 20 10 re f");
    let (mut viewer, scale) = granted_of(bytes());
    let spooled = spool_granted(&mut viewer, 0..1, scale, true, Rendering::compensating());
    assert_eq!(
        (spooled.in_press, spooled.in_rgb),
        (1, 0),
        "{:?}",
        spooled.notes
    );
    assert!(
        spooled
            .notes
            .iter()
            .any(|note| note.contains("with nothing converted")),
        "{:?}",
        spooled.notes
    );
    let (document, image) = spooled_image(spooled.bytes);
    let samples = document
        .decoded_stream_data(&image)
        .expect("the image decodes");
    assert_eq!(samples.as_chunks::<4>().0.first(), Some(&[0, 0, 0, 255]));

    let (mut viewer, scale) = granted_of(bytes());
    let spooled = spool_granted(&mut viewer, 0..1, scale, false, Rendering::compensating());
    assert_eq!((spooled.in_press, spooled.in_rgb), (0, 1));
}

/// ISO 32000-2 §10.5 on a page converted into the press at the output (ADR 9206): "the PDF
/// processor shall apply the transfer function after performing any needed conversions between
/// colour spaces", and "a CMYK device shall use all four". A page whose group states RGB is
/// converted through the intent's `B2A`, so its `/TR`, here the Type 2 function `1 − x`, goes on
/// the press's four components after that conversion: each ink `c` is passed as additive `1 − c`
/// and comes back as `c`, additive, so the spooled ink is `1 − c` of the red the page painted. The
/// expected value is the same page drawn with no function, converted, then complemented — and it
/// is not what converting the screen's mapped colour, cyan, would give. Sent to a printer that
/// takes no CMYK the device is the screen's RGB, and red maps to cyan.
#[test]
fn a_converted_page_takes_its_transfer_functions_after_the_conversion() {
    let group = b"/Group << /S /Transparency /CS /DeviceRGB >> /Resources << /ExtGState << /G \
                  << /TR << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >> >> >> >>";
    let mapped = || document_of(group, b"/G gs 1 0 0 rg 0 0 20 10 re f");
    let (mut viewer, scale) = granted_of(mapped());
    let rendering = Rendering::compensating();
    let spooled = spool_granted(&mut viewer, 0..1, scale, true, rendering);
    assert_eq!(
        (spooled.in_press, spooled.in_rgb),
        (1, 0),
        "{:?}",
        spooled.notes
    );
    assert!(
        spooled
            .notes
            .iter()
            .any(|note| note.contains("\"from CIE\" table")),
        "{:?}",
        spooled.notes
    );
    let (plain, _) = granted_of(document_of(
        b"/Group << /S /Transparency /CS /DeviceRGB >>",
        b"1 0 0 rg 0 0 20 10 re f",
    ));
    let Answer::PrintPage(printed) = plain.query(Query::PrintPage(0)) else {
        panic!("the granted job hands out page one");
    };
    let raster = CpuRasterizer::new()
        .rasterize(&printed.list, printed.target.expect("a target"))
        .expect("the page draws");
    let press = Arc::new(Profile::parse(PRESS).expect("the press parses"));
    let conversion = PrintConversion::new(press, rendering).expect("GRACoL carries B2A tables");
    let red = conversion
        .separate(&raster.data, raster.width, raster.height)
        .expect("the raster's shape");
    let expected: Vec<u8> = red.iter().map(|ink| u8::MAX - ink).collect();
    let (document, image) = spooled_image(spooled.bytes);
    let samples = document
        .decoded_stream_data(&image)
        .expect("the image decodes");
    assert_eq!(&samples[..], expected.as_slice());
    let before = conversion.cmyk_of([0.0, 1.0, 1.0]).map(|ink| ink * 255.0);
    assert!(
        samples
            .get(0..4)
            .zip(Some(before))
            .is_some_and(|(spooled, before)| spooled
                .iter()
                .zip(before)
                .any(|(&ink, old)| (f32::from(ink) - old).abs() > 8.0)),
        "the functions on the screen's colour before the conversion give another ink"
    );

    let (mut viewer, scale) = granted_of(mapped());
    let spooled = spool_granted(&mut viewer, 0..1, scale, false, rendering);
    assert_eq!((spooled.in_press, spooled.in_rgb), (0, 1));
    let (document, image) = spooled_image(spooled.bytes);
    let samples = document
        .decoded_stream_data(&image)
        .expect("the image decodes");
    assert_eq!(&samples[0..3], &[0, 255, 255]);
}
