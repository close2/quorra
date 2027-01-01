//! A PDF attached to a document, converted by this converter and kept as an attached file
//! (`doc/adr/11651`).
//!
//! ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9 admit an embedded file that conforms to a
//! part of ISO 19005, so the row's `attached-pdf = "convert"` is held to the file read back out of
//! the archive: it opens, it conforms, and its page draws what it drew.

use super::*;
use crate::attachments_as_pages::{BLOB, NOTE, a_document_holding, pages_of};
use crate::drawn_attachments::a_plain_pdf;
use crate::shown::shown;
use pdf_archive_convert::{AttachmentAnswer, AttachmentOutcome};

/// The row, with the key and the step for a file no page carries.
fn converting(target: Target, on_failure: &str) -> String {
    let site = match target {
        Target::Two(_) => "embedded-files/embedded-file-is-itself-pdfa",
        Target::Four(_) => "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile",
    };
    format!(
        "[site.\"{site}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n\
         attached-pdf = \"convert\"\non-failure = \"{on_failure}\"\n"
    )
}

/// The part an attachment of `target` is converted to.
fn inner(target: Target) -> Target {
    match target {
        Target::Two(_) => Target::Two(Level::B),
        Target::Four(_) => Target::Four(Flavour::Plain),
    }
}

/// Every embedded file stream of an archive that is a PDF: its bytes as a reader gets them.
fn attached(output: &[u8]) -> Vec<Vec<u8>> {
    let document = Document::open(output.to_vec()).expect("the output opens");
    document
        .xref()
        .object_numbers()
        .filter_map(|number| {
            let object = document.get(document.defined_id(number));
            let stream = object.as_stream()?;
            let file = stream.dict.get("Type")?.as_name()?.as_bytes() == b"EmbeddedFile";
            let bytes = document.decoded_stream_data(stream)?;
            (file && bytes.starts_with(b"%PDF-")).then(|| bytes.to_vec())
        })
        .collect()
}

/// Checks the one PDF attached to `output`: it conforms, and its first page is [`a_plain_pdf`]'s
/// blue rectangle on white.
fn holds_the_plain_pdf(output: &[u8], target: Target) {
    let files = attached(output);
    let [file] = files.as_slice() else {
        panic!("one PDF is attached, not {}", files.len());
    };
    assert_eq!(holds(file, inner(target)).verdict(), Verdict::Conforms);
    let was = shown(&a_plain_pdf());
    assert!(was.contains(&0), "the source paints");
    assert!(shown(file) == was, "the page shows what it showed");
}

fn outcome(outcomes: &[AttachmentOutcome], number: u32) -> &AttachmentOutcome {
    outcomes
        .iter()
        .find(|outcome| outcome.object.number == number)
        .expect("an outcome of its own")
}

#[test]
fn an_attached_pdf_stays_a_file_and_the_others_take_their_steps() {
    let source = a_document_holding(&[("plain.pdf", &a_plain_pdf()), NOTE, BLOB]);
    for target in [
        Target::Two(Level::B),
        Target::Two(Level::U),
        Target::Four(Flavour::Plain),
    ] {
        let plan = plan_from(&converting(target, "discard"), target);
        let (report, output) = convert_with_plan(&source, &plan);
        let conversion = conversion(&report);
        let output = output.unwrap_or_else(|| panic!("{target}: {:?}", conversion.decided));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        for_verapdf(
            &format!("attached-pdf-{}.pdf", target.to_string().replace('/', "")),
            &output,
        );
        holds_the_plain_pdf(&output, target);
        let outcomes = &conversion.attachments;
        assert_eq!(outcomes.len(), 3, "{outcomes:?}");
        let kept = outcome(outcomes, 6);
        assert_eq!(
            kept.answer,
            AttachmentAnswer::KeptConverted(inner(target).to_string())
        );
        assert_eq!(kept.loss(), None);
        assert!(matches!(
            outcome(outcomes, 8).answer,
            AttachmentAnswer::AppendedAsPages(_)
        ));
        assert!(matches!(
            outcome(outcomes, 10).answer,
            AttachmentAnswer::Removed(_)
        ));
        assert_eq!(pages_of(&output), 2, "the source's page and the note's");
        assert!(
            String::from_utf8_lossy(&output)
                .contains("the PDF plain.pdf (object 6 0) stays an attached file"),
            "{target}: the file's history says so"
        );
    }
}

#[test]
fn a_document_whose_one_attachment_is_a_pdf_gains_no_page() {
    let target = Target::Two(Level::B);
    let source = a_document_holding(&[("plain.pdf", &a_plain_pdf())]);
    for on_failure in ["discard", "stop", "append-statement"] {
        let plan = plan_from(&converting(target, on_failure), target);
        let (report, output) = convert_with_plan(&source, &plan);
        let output = output.unwrap_or_else(|| panic!("{:?}", conversion(&report).decided));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        holds_the_plain_pdf(&output, target);
        assert_eq!(pages_of(&output), 1, "{on_failure}");
    }
}

#[test]
fn a_pdf_that_does_not_convert_takes_the_rows_next_step() {
    let target = Target::Two(Level::B);
    let source = a_document_holding(&[("cut.pdf", b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\nnothing more")]);
    let plan = plan_from(&converting(target, "discard"), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let outcomes = &conversion(&report).attachments;
    assert!(
        matches!(&outcomes[..], [one] if matches!(&one.answer, AttachmentAnswer::Removed(_))),
        "{outcomes:?}"
    );
    assert_eq!(attached(&output.expect("the rest converts")).len(), 0);
}

#[test]
fn a_pdf_attached_to_an_attached_pdf_is_not_converted() {
    // One level: the middle file is kept converted, and the one inside it is not converted for it.
    let target = Target::Two(Level::B);
    let middle = a_document_holding(&[("inner.pdf", &a_plain_pdf())]);
    let source = a_document_holding(&[("middle.pdf", &middle)]);
    let plan = plan_from(&converting(target, "discard"), target);
    let (_, output) = convert_with_plan(&source, &plan);
    let files = attached(&output.expect("it converts"));
    assert_eq!(files.len(), 1);
    assert_eq!(holds(&files[0], target).verdict(), Verdict::Conforms);
    assert!(attached(&files[0]).is_empty(), "the inner run removed it");
}

/// A page holding a file attachment annotation whose `/FS` is the plain PDF's specification, written
/// in place or as an object, under the annotation flags `flags`.
fn annotated(in_place: bool, flags: u32) -> Vec<u8> {
    let specification = "<< /Type /Filespec /F (plain.pdf) /UF (plain.pdf) /EF << /F 6 0 R >> >>";
    let fs = if in_place { specification } else { "8 0 R" };
    let pdf = a_plain_pdf();
    let look = "0 0 1 rg 0 0 20 20 re f";
    Conforming {
        page: "/Annots [7 0 R]".to_owned(),
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /EmbeddedFile /Subtype /application#2Fpdf /Length {}",
                    pdf.len()
                ),
                &pdf,
            ),
            format!(
                "<< /Type /Annot /Subtype /FileAttachment /Rect [10 10 30 30] /F {flags} \
                 /FS {fs} /AP << /N 9 0 R >> >>"
            )
            .into_bytes(),
            specification.as_bytes().to_vec(),
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length {}",
                    look.len()
                ),
                look.as_bytes(),
            ),
        ],
        contents: Some((String::new(), b"1 0 0 rg 10 10 50 50 re f".to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_pdf_an_annotation_names_stays_on_its_annotation() {
    let target = Target::Two(Level::B);
    for in_place in [false, true] {
        let plan = plan_from(&converting(target, "discard"), target);
        let (report, output) = convert_with_plan(&annotated(in_place, 4), &plan);
        let conversion = conversion(&report);
        let output = output.unwrap_or_else(|| panic!("{in_place}: {:?}", conversion.decided));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        for_verapdf(
            &format!("attached-pdf-annotation-{in_place}-2b.pdf"),
            &output,
        );
        holds_the_plain_pdf(&output, target);
        assert!(
            matches!(
                &conversion.attachments[..],
                [one] if matches!(one.answer, AttachmentAnswer::KeptConverted(_))
            ),
            "{in_place}: {:?}",
            conversion.attachments
        );
        assert!(
            String::from_utf8_lossy(&output).contains("/FileAttachment"),
            "{in_place}: the annotation still attaches it"
        );
    }
}

#[test]
fn a_pdf_only_a_hidden_annotation_names_takes_the_rows_next_step() {
    // §12.5.3's Hidden and Print: the archive takes the annotation away, and the file with it.
    let target = Target::Two(Level::B);
    let plan = plan_from(&converting(target, "discard"), target);
    let (report, _) = convert_with_plan(&annotated(false, 6), &plan);
    let outcomes = &conversion(&report).attachments;
    assert!(
        !outcomes
            .iter()
            .any(|one| matches!(one.answer, AttachmentAnswer::KeptConverted(_))),
        "{outcomes:?}"
    );
}

#[test]
fn no_more_pdfs_are_converted_than_are_laid_out_as_pages() {
    let target = Target::Two(Level::B);
    let pdf = a_plain_pdf();
    let names: Vec<String> = (0..65).map(|index| format!("{index:02}.pdf")).collect();
    let files: Vec<(&str, &[u8])> = names.iter().map(|name| (name.as_str(), &pdf[..])).collect();
    let plan = plan_from(&converting(target, "discard"), target);
    let (report, output) = convert_with_plan(&a_document_holding(&files), &plan);
    assert!(output.is_some());
    let kept = conversion(&report)
        .attachments
        .iter()
        .filter(|one| matches!(one.answer, AttachmentAnswer::KeptConverted(_)))
        .count();
    assert_eq!(kept, 64);
}

#[test]
fn the_key_is_refused_where_no_file_is_laid_out() {
    for row in [
        "[site.\"embedded-files/embedded-file-is-itself-pdfa\"]\nremedy = \"discard\"\n\
         attached-pdf = \"convert\"\n",
        "[site.\"embedded-files/associated-file-media-type\"]\nremedy = \"discard\"\n\
         attached-pdf = \"convert\"\n",
        "[site.\"embedded-files/embedded-file-is-itself-pdfa\"]\nremedy = \"preserve\"\n\
         placement = \"append\"\nattached-pdf = \"keep\"\n",
    ] {
        let read = pdf_archive_convert::Configuration::read(row, Target::Two(Level::B));
        assert!(read.is_err(), "{row}");
    }
}
