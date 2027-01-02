//! An embedded PDF or image drawn on pages appended to the archive (`doc/adr/2536`, R15).
//!
//! ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9 admit an embedded file only where it
//! conforms to a part of ISO 19005, so a plain PDF, a PNG and a JPEG all fail the row. A
//! `preserve` row lays each out under `doc/adr/1014`'s permission: the PDF converted by this
//! converter and its pages imported, each image one page at one unit per sample, and the device
//! colour both paint in licensed by the archive's own output intent.

use super::attachments_as_pages::{a_document_holding, a_document_painting, pages_of};
use super::*;
use crate::annotation_flags::shipped;
use crate::shown::{shown, shown_page};
use pdf_archive_convert::AttachmentAnswer;

/// The row the tests answer the site with, at the part's own identifier.
fn appended(target: Target) -> String {
    let site = match target {
        Target::Two(_) => "embedded-files/embedded-file-is-itself-pdfa",
        Target::Four(_) => "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile",
    };
    format!(
        "[site.\"{site}\"]\nremedy = \"preserve\"\nplacement = \"append\"\non-failure = \"discard\"\n"
    )
}

/// A one-page PDF that is not PDF/A — no metadata, no output intent, device RGB — with the
/// cross-reference table its offsets state, and §7.5.2's comment of bytes above 127 after the
/// header, so that no reader takes the file for text.
pub(super) fn a_plain_pdf() -> Vec<u8> {
    a_plain_pdf_of(1)
}

/// [`a_plain_pdf`] with `count` pages, every page drawing the one content stream.
pub(super) fn a_plain_pdf_of(count: usize) -> Vec<u8> {
    let content = b"0 0 1 rg 10 10 80 40 re f";
    let kids: Vec<String> = (0..count)
        .map(|index| format!("{} 0 R", index.saturating_add(4)))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {count} >>",
            kids.join(" ")
        ),
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            String::from_utf8_lossy(content)
        ),
    ];
    objects.extend((0..count).map(|_| {
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 3 0 R /Resources << >> >>".to_owned()
    }));
    written(&objects)
}

/// The file whose objects, numbered from one, are `objects`, the first its catalog.
fn written(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let size = objects.len().saturating_add(1);
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

#[test]
fn a_drawn_file_that_stops_the_conversion_names_the_drawings_own_refusal() {
    // ADR 8863: a file this reader tried to draw and did not refuses a `stop` row with the
    // drawing's own sentence as the cause, never folded into a sentence that names no file.
    let png = a_png();
    let broken = &png[..12];
    let source = a_document_holding(&[("cut.png", broken)]);
    let target = Target::Two(Level::B);
    let row = appended(target).replace("\"discard\"", "\"stop\"");
    let (report, output) = convert_with_plan(&source, &plan_from(&row, target));
    assert!(output.is_none(), "the cut PNG stops the conversion");
    let refused = decision(&report, "embedded-files/embedded-file-is-itself-pdfa");
    let Decision::Refused(because) = &refused else {
        panic!("the row is refused: {refused:?}");
    };
    assert!(because.sentence().contains("tried to draw"), "{refused:?}");
    let cause = because
        .cause()
        .expect("the drawing's refusal is the cause")
        .to_string();
    assert!(cause.contains("PNG"), "the cause names the PNG: {cause}");
}

/// A four-by-three RGBA PNG, half its pixels transparent.
fn a_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 4, 3);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("the header is written");
        let pixels: Vec<u8> = (0..12u8)
            .flat_map(|index| {
                [
                    index.saturating_mul(20),
                    100,
                    200,
                    if index & 1 == 0 { 255 } else { 0 },
                ]
            })
            .collect();
        writer
            .write_image_data(&pixels)
            .expect("the samples are written");
    }
    bytes
}

/// A one-component baseline JPEG from the decoder's own test files.
const GREY_JPEG: &[u8] = include_bytes!("../../../pdf-model/tests/cut/grey.jpg");

/// Checks that `samples` are [`a_png`]'s picture on a page of its own size.
fn assert_shows_a_png(samples: &[u8], target: Target) {
    // The twelve pixels, every other one clear, so the page's white shows there.
    assert_eq!(samples.len(), 48, "a page of four pixels by three");
    for (index, pixel) in (0_u8..).zip(samples.chunks(4)) {
        let wanted = if index & 1 == 0 {
            [index.saturating_mul(20), 100, 200]
        } else {
            [255, 255, 255]
        };
        assert!(
            pixel
                .iter()
                .zip(wanted)
                .all(|(is, wanted)| is.abs_diff(wanted) <= 2),
            "{target}: pixel {index} of the PNG: {pixel:?}, not {wanted:?}"
        );
    }
}

/// Checks the fourth page of `output` and the bytes of [`GREY_JPEG`].
fn assert_holds_the_jpeg(output: &[u8], target: Target) {
    // This process decodes no JPEG, so the third is held by its bytes and its page's size.
    let document = Document::open(output.to_vec()).expect("the output opens");
    let photo = pdf_model::Pages::new(&document).get(3).expect("its page");
    assert_eq!(photo.media_box, [0.0, 0.0, 48.0, 200.0], "{target}");
    assert!(
        document.xref().object_numbers().any(|number| document
            .get(document.defined_id(number))
            .as_stream()
            .is_some_and(|stream| stream.data[..] == *GREY_JPEG)),
        "{target}: the JPEG is in the file, byte for byte"
    );
}

#[test]
fn a_pdf_and_two_images_are_drawn_on_pages_and_a_broken_one_is_named() {
    let pdf = a_plain_pdf();
    let png = a_png();
    // The plant: a PNG cut after its signature, which no page can carry.
    let broken = &png[..12];
    let files: [(&str, &[u8]); 4] = [
        ("drawing.pdf", &pdf),
        ("picture.png", &png),
        ("photo.jpg", GREY_JPEG),
        ("cut.png", broken),
    ];
    let source = a_document_holding(&files);
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &plan_from(&appended(target), target));
        let conversion = conversion(&report);
        let output = output.unwrap_or_else(|| {
            panic!(
                "every file is answered at {target}, so the conversion writes: {:?} {:?}",
                conversion.decided, conversion.attachments
            )
        });
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}: {:?}",
            conversion.decided
        );
        if let Some(directory) = std::env::var_os("DRAWN_ATTACHMENT_ARTIFACTS") {
            let path = std::path::Path::new(&directory)
                .join(format!("drawn-{}.pdf", target.to_string().replace('/', "")));
            std::fs::write(path, &output).expect("the artifact is written");
        }
        let outcomes = &conversion.attachments;
        assert_eq!(outcomes.len(), 4, "one outcome per file: {outcomes:?}");
        let pages_of_file = |number: u32| {
            let outcome = outcomes
                .iter()
                .find(|outcome| outcome.object.number == number)
                .expect("the file's outcome");
            match &outcome.answer {
                AttachmentAnswer::AppendedAsPages(pages) => {
                    assert_eq!(outcome.loss(), Some("attachment-as-pages"));
                    pages.clone()
                }
                other => panic!("{target}: file {number} is drawn: {other:?}"),
            }
        };
        // Files are specifications 6, 8, 10 and 12, laid out after the source's one page.
        assert_eq!(pages_of_file(6), vec![1], "the PDF's one page");
        assert_eq!(pages_of_file(8), vec![2], "the PNG's page");
        assert_eq!(pages_of_file(10), vec![3], "the JPEG's page");
        assert!(
            shown_page(&output, 1) == shown(&pdf),
            "{target}: the PDF's page shows what the PDF shows"
        );
        assert_shows_a_png(&shown_page(&output, 2), target);
        assert_holds_the_jpeg(&output, target);
        let cut = outcomes
            .iter()
            .find(|outcome| outcome.object.number == 12)
            .expect("the cut file's outcome");
        assert!(
            matches!(&cut.answer, AttachmentAnswer::Removed(because) if because.contains("does not decode")),
            "{target}: the cut PNG is removed and says why: {cut:?}"
        );
        // The pages the source states and the pages each drawn file brings, against the pages
        // written: one, plus one each for the PDF, the PNG and the JPEG.
        assert_eq!(pages_of(&source), 1);
        assert_eq!(pages_of(&output), 4, "{target}");
        let document = Document::open(output.clone()).expect("the output opens");
        let tree = pdf_model::Pages::new(&document);
        let png_page = tree.get(2).expect("the PNG's page");
        assert!(
            png_page
                .media_box
                .iter()
                .zip([0.0, 0.0, 4.0, 3.0])
                .all(|(a, b)| (a - b).abs() < 1e-3),
            "one unit per sample: {:?}",
            png_page.media_box
        );
        let text = String::from_utf8_lossy(&output);
        assert!(
            text.contains("the embedded file picture.png (object 8 0) is laid out on page(s) 3"),
            "{target}: xmpMM:History names the drawn file"
        );
    }
}

#[test]
fn a_pdf_holding_a_pdf_is_drawn_one_level_deep() {
    // The attachment's own attachment is the inner conversion's to answer without drawing it:
    // the inner plan draws nothing, so the plain PDF inside the PDF is removed there, as a file
    // neither set nor drawn.
    let inner = a_plain_pdf();
    let middle = a_document_holding(&[("inner.pdf", &inner)]);
    let source = a_document_holding(&[("middle.pdf", &middle)]);
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &plan_from(&appended(target), target));
    let conversion = conversion(&report);
    let output = output.expect("the middle file is drawn");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // The source's page and the middle file's one page; the inner file brings none.
    assert_eq!(pages_of(&output), 2, "{:?}", conversion.attachments);
}

#[test]
fn drawn_files_whose_pages_cannot_be_composed_take_the_rows_discard() {
    // Two PDFs of forty pages each: each is imported, and together they pass the 64 appended
    // pages `compose` lays out, so the composition fails. The row says `on-failure = "discard"`,
    // and that answer is taken — each drawn file removed and named with the composition's own
    // sentence — rather than the conversion refused.
    let long = a_plain_pdf_of(40);
    let source = a_document_holding(&[("first.pdf", &long), ("second.pdf", &long)]);
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &plan_from(&appended(target), target));
        let conversion = conversion(&report);
        let output = output.unwrap_or_else(|| {
            panic!(
                "{target}: the row's discard answers both files, so the conversion writes: {:?} \
                 {:?}",
                conversion.decided, conversion.attachments
            )
        });
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        let outcomes = &conversion.attachments;
        assert_eq!(
            outcomes.len(),
            2,
            "{target}: one outcome per file: {outcomes:?}"
        );
        for outcome in outcomes {
            assert!(
                matches!(&outcome.answer, AttachmentAnswer::Removed(because)
                    if because.starts_with("no page carries it, because preserving this content \
                        would append more pages")),
                "{target}: each drawn file is removed and says why: {outcome:?}"
            );
        }
        // The source's one page, and no page of either file.
        assert_eq!(pages_of(&output), 1, "{target}");
    }
}

/// A one-page PDF painting blue, with optional content group 5 turned off by the catalog's default
/// configuration (ISO 32000-2 §8.11.4.3), the page's `page` entries and `extra` objects from six.
fn a_pdf_hiding_a_group(content: &str, page: &str, extra: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [5 0 R] /D << /Name (Default) \
         /Order [5 0 R] /OFF [5 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 3 0 R {page} >>"),
        "<< /Type /OCG /Name (Hidden) >>".to_owned(),
    ];
    objects.extend(extra.iter().map(|object| (*object).to_owned()));
    written(&objects)
}

#[test]
fn a_page_whose_file_hides_part_of_it_is_not_appended_with_that_part_shown() {
    // §8.11.4.3: the file's /D /OFF turns the group off, so no reader of the file shows the red.
    // The appended page would state the group and no configuration, and show it.
    let pdf = a_pdf_hiding_a_group(
        "0 0 1 rg 10 10 80 40 re f /OC /Off BDC 1 0 0 rg 100 10 80 40 re f EMC",
        "/Resources << /Properties << /Off 5 0 R >> >>",
        &[],
    );
    let source = a_document_holding(&[("layers.pdf", &pdf)]);
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &plan_from(&appended(target), target));
    let output = output.expect("the row's discard answers the file");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(pages_of(&output), 1, "no page is appended");
    let outcomes = &conversion(&report).attachments;
    assert!(
        matches!(
            outcomes.as_slice(),
            [one] if matches!(&one.answer, AttachmentAnswer::Removed(because)
                if because.contains("optional content"))
        ),
        "the file is removed and says why: {outcomes:?}"
    );
}

#[test]
fn an_annotation_a_file_hides_is_left_off_its_appended_page() {
    // §8.11.3.3: an annotation with an /OC "shall be visible for screen or print only if … the
    // group or membership dictionary indicates it shall be visible". The first is hidden by its
    // group; the second states none, and its marks are the page's.
    let form = |colour: &str| {
        let content = format!("{colour} rg 0 0 50 50 re f");
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 50 50] /Resources << >> /Length {} >>\n\
             stream\n{content}\nendstream",
            content.len()
        )
    };
    let pdf = a_pdf_hiding_a_group(
        "0 0 1 rg 10 10 80 40 re f",
        "/Resources << >> /Annots [6 0 R 7 0 R]",
        &[
            "<< /Type /Annot /Subtype /Square /Rect [100 10 150 60] /F 4 /OC 5 0 R /AP << /N 8 0 R \
             >> >>",
            "<< /Type /Annot /Subtype /Square /Rect [150 10 200 60] /F 4 /AP << /N 9 0 R >> >>",
            &form("0.5 0 0.5"),
            &form("0 1 0"),
        ],
    );
    let source = a_document_holding(&[("layers.pdf", &pdf)]);
    let target = Target::Two(Level::B);
    let (_, output) = convert_with_plan(&source, &plan_from(&appended(target), target));
    let output = output.expect("the file's page is appended");
    assert_eq!(pages_of(&output), 2);
    let document = Document::open(output).expect("the output opens");
    let paints = |colour: &str| {
        document.xref().object_numbers().any(|number| {
            document
                .get(document.defined_id(number))
                .as_stream()
                .and_then(|stream| document.decoded_stream_data(stream))
                .is_some_and(|data| String::from_utf8_lossy(&data).contains(colour))
        })
    };
    assert!(paints("0 1 0 rg"), "the shown annotation's marks came");
    assert!(
        !paints("0.5 0 0.5 rg"),
        "the hidden annotation's marks did not"
    );
}

/// The files a document carries take none of the decisions its own pages are answered by (ADR
/// 10062): with three PDFs that each need their page kept as a picture, it is decided as often as
/// with none.
#[test]
fn embedded_files_take_none_of_the_documents_own_decisions() {
    // An image under a filter nobody knows, so that the page can only be kept as its picture.
    let faulty = |files: &[(&str, &[u8])]| {
        a_document_painting(
            files,
            b"1 0 0 rg 10 10 50 50 re f \
              q 9 0 0 9 0 0 cm BI /W 2 /H 2 /CS /G /BPC 8 /F /Frobnicate ID abcd EI Q",
        )
    };
    let target = Target::Two(Level::B);
    // Each a different file, so that none is found converted before.
    let inner = [
        faulty(&[]),
        faulty(&[("one.txt", b"one")]),
        faulty(&[("two.txt", b"two")]),
    ];
    let files: Vec<(&str, &[u8])> = ["a.pdf", "b.pdf", "c.pdf"]
        .into_iter()
        .zip(inner.iter().map(Vec::as_slice))
        .collect();
    let decided = |source: &[u8]| {
        let (report, output) = convert_with_plan(source, &shipped("at-least-a-scan", target));
        let conversion = conversion(&report);
        assert!(output.is_some(), "{}", conversion.render());
        assert_eq!(conversion.photographed.len(), 1, "{}", conversion.render());
        (conversion.decisions, conversion.attachments.len())
    };
    let (alone, _) = decided(&faulty(&[]));
    let (with_files, attachments) = decided(&faulty(&files));
    assert_eq!(attachments, 3);
    // The row of the embedded files is one more to weigh the picture beside, never one per file.
    assert!(with_files <= alone + 1, "{with_files} against {alone}");
}
