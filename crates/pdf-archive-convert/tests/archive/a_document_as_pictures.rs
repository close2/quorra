//! A document no other answer brings to its target is written as a new file of one picture a page
//! (ADR 11577), where the profile takes `document-as-images`.
//!
//! `doc/scope-ratifications.md`, *A page, or a document, archived as the picture this reader draws of
//! it*: the marks are the producer's as this reader draws them, the characters the file names lie
//! under them in text rendering mode 3 (ISO 32000-2 §9.3.6), and it is the last step.

use super::annotation_flags::shipped;
use super::the_picture_is_always_had::{drawn_at, read_back};
use super::*;

const TARGETS: [Target; 4] = [
    Target::Two(Level::B),
    Target::Two(Level::U),
    Target::Four(Flavour::Plain),
    Target::Four(Flavour::E),
];

/// A file of `objects`, its trailer naming `root` and object 6 as the document information.
fn file(objects: &[&str], root: &str) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut table = format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for (index, object) in objects.iter().enumerate() {
        writeln!(table, "{:010} 00000 n ", bytes.len()).expect("a string takes it");
        bytes.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let at = bytes.len();
    bytes.extend_from_slice(
        format!(
            "{table}trailer\n<< /Size {} /Root {root} /Info 6 0 R >>\nstartxref\n{at}\n%%EOF\n",
            objects.len().saturating_add(1)
        )
        .as_bytes(),
    );
    bytes
}

/// `profile`'s plan, `state-every-loss` with the last step added that it says a profile of a person's
/// own may write.
fn taking_it(profile: &str, target: Target) -> ArchivePlan {
    if profile == "at-least-a-scan" {
        return shipped(profile, target);
    }
    let text = pdf_archive_convert::profiles::named(profile)
        .expect("shipped")
        .text
        .replacen(
            "\npicture-incomplete =",
            "\ndocument-as-images = \"append-statement\"\npicture-incomplete =",
            1,
        );
    under_its_text(&text, target)
}

/// The plan a profile's `text` answers `target` with.
fn under_its_text(text: &str, target: Target) -> ArchivePlan {
    let config = pdf_archive_convert::Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

const CONTENT: &str = "<< /Length 71 >>\nstream\n0 0 1 rg 20 20 60 60 re f BT /F 12 Tf 20 200 Td \
                       (Hello there) Tj ET      \nendstream";
const FONT: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";
const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [10 20 210 320] /Rotate 90 /Contents 4 0 R \
                    /Resources << /Font << /F 5 0 R >> >> /Annots [7 0 R] >>";

/// A document whose form field holds a character of the last private plane, which no face draws, and
/// states no appearance: ISO 19005-2 section 6.3.3 asks one, and no answer constructs it whole.
fn a_value_nobody_draws() -> Vec<u8> {
    file(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Lang (en) /AcroForm << /Fields [7 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            PAGE,
            CONTENT,
            FONT,
            "<< /Title (Its title) >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /V <FEFFDBFFDFFD> /DA (/Helv 9 Tf) \
             /Rect [100 100 150 120] /F 4 >>",
        ],
        "1 0 R",
    )
}

/// A document whose trailer names no catalog, so that no writer may restate its page tree
/// (ISO 32000-2 Table 15), and which holds the page this reader finds and draws.
fn without_a_catalog() -> Vec<u8> {
    file(
        &[
            "42",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            PAGE,
            CONTENT,
            FONT,
            "<< /Title (Its title) >>",
            "null",
        ],
        "1 0 R",
    )
}

/// How far the first pages of two files are from one another at 72 dots an inch: the mean of the
/// differences of their samples.
fn apart(one: &[u8], other: &[u8]) -> f64 {
    let (one, other) = (drawn_at(one, 72.0), drawn_at(other, 72.0));
    assert_eq!((one.width, one.height), (other.width, other.height));
    let sum: u64 = one
        .data
        .iter()
        .zip(&other.data)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    #[expect(clippy::cast_precision_loss, reason = "a small page's samples")]
    let mean = sum as f64 / one.data.len() as f64;
    mean
}

#[test]
fn a_document_nothing_else_answers_is_written_as_pictures_with_its_text_under_them() {
    let source = a_value_nobody_draws();
    for profile in ["at-least-a-scan", "state-every-loss"] {
        for target in TARGETS {
            let (report, output) = convert_with_plan(&source, &taking_it(profile, target));
            let said = conversion(&report);
            let output = output.unwrap_or_else(|| panic!("{profile} {target}: {}", said.render()));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            let note = said.document_as_pictures.as_ref().expect("the note");
            assert_eq!(note.pages, 1);
            assert_eq!(note.carried, pdf_archive_convert::Carried::Everything);
            assert!(
                note.because
                    .contains("annotations/appearance-dictionary-present"),
                "{}",
                note.because
            );
            assert!(said.losses().contains(Loss::DocumentAsImages));
            assert_eq!(said.photographed.len(), 1);
            assert_eq!(read_back(&output).trim(), "Hello there");
            assert!(apart(&source, &output) < 2.0, "{profile} {target}");
            let packet = String::from_utf8(document_packet(&output)).expect("UTF-8");
            assert!(packet.contains("document-as-images"), "{packet}");
            // Part 4 admits no information dictionary here (section 6.1.3): the packet has its title.
            let held =
                Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
            let information = held.get_key(held.trailer(), "Info");
            let title = information
                .as_dict()
                .map(|information| held.get_key(information, "Title"));
            match target {
                Target::Four(_) => assert!(packet.contains("Its title"), "{packet}"),
                Target::Two(_) => assert_eq!(
                    title
                        .as_ref()
                        .and_then(pdf_syntax::object::Object::as_string),
                    Some(&b"Its title"[..])
                ),
            }
            assert_eq!(
                said.statement.is_some(),
                profile == "state-every-loss",
                "the profile that promises every loss on a page states this one"
            );
        }
    }
}

#[test]
fn a_structure_no_writer_restates_is_answered_by_the_pictures_alone() {
    let source = without_a_catalog();
    let mut plan = plan_from("", Target::Two(Level::B));
    plan.authorised.authorise(Loss::DocumentAsImages);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the pictures are written");
    let note = conversion(&report)
        .document_as_pictures
        .clone()
        .expect("the note");
    assert!(note.because.contains("Table 15"), "{}", note.because);
    assert!(conversion(&report).recovered_structure.is_none());
    assert_eq!(read_back(&output).trim(), "Hello there");
    assert!(apart(&source, &output) < 2.0);
}

#[test]
fn a_profile_that_stops_at_the_row_or_takes_no_pictures_keeps_its_refusal() {
    let source = a_value_nobody_draws();
    for profile in [
        "as-shown",
        "state-every-loss",
        "no-data-loss",
        "keep-everything",
        "refuse-any-loss",
    ] {
        let (report, output) = convert_with_plan(&source, &shipped(profile, Target::Two(Level::B)));
        assert!(output.is_none(), "{profile}");
        assert!(conversion(&report).document_as_pictures.is_none());
    }
    // A `stop` a person wrote at the row that failed is an answer, whatever the last step is.
    let stopping = pdf_archive_convert::profiles::named("at-least-a-scan")
        .expect("shipped")
        .text
        .replace(
            "[site.\"annotations/appearance-dictionary-present\"]\nremedy = \"discard\"",
            "[site.\"annotations/appearance-dictionary-present\"]\nremedy = \"stop\"",
        );
    let (_, output) = convert_with_plan(&source, &under_its_text(&stopping, Target::Two(Level::B)));
    assert!(output.is_none(), "the row answered stop stops the document");
}

#[test]
fn neither_level_a_nor_level_f_without_a_file_is_offered_pictures() {
    let source = a_value_nobody_draws();
    for target in [Target::Two(Level::A), Target::Four(Flavour::F)] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        assert!(output.is_none(), "{target}");
        assert!(
            !report
                .report
                .refused
                .iter()
                .any(|declined| declined.subject.contains("document-as-images")),
            "{target}: nothing was tried"
        );
    }
}

/// [`a_value_nobody_draws`] holding three files: a PDF/A-2b file and a text in the name tree, and a
/// text an annotation attaches; the first is the catalog's associated file too, as PDF/A-3's writers
/// name one.
fn holding_files() -> Vec<u8> {
    let archive = Conforming::part_two().build();
    let mut digits = String::new();
    for byte in &archive {
        write!(digits, "{byte:02x}").expect("a string takes it");
    }
    let attached = format!(
        "<< /Type /EmbeddedFile /Subtype /application#2Fpdf /Filter /ASCIIHexDecode /Length {} \
         /Params << /ModDate (D:20200102030405Z) >> >>\nstream\n{digits}>\nendstream",
        digits.len().saturating_add(1)
    );
    file(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Lang (en) /AcroForm << /Fields [7 0 R] >> \
             /Names << /EmbeddedFiles << /Names [(a.pdf) 8 0 R (b.txt) 10 0 R] >> >> /AF [8 0 R] >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [10 20 210 320] /Contents 4 0 R \
             /Resources << /Font << /F 5 0 R >> >> /Annots [7 0 R 12 0 R] >>",
            CONTENT,
            FONT,
            "<< /Title (Its title) >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /V <FEFFDBFFDFFD> /DA (/Helv 9 Tf) \
             /Rect [100 100 150 120] /F 4 >>",
            "<< /Type /Filespec /F (a.pdf) /UF (a.pdf) /AFRelationship /Source /EF << /F 9 0 R >> >>",
            &attached,
            "<< /Type /Filespec /F (b.txt) /UF (b.txt) /EF << /F 11 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /text#2Fplain /Length 5 >>\nstream\nhello\nendstream",
            "<< /Type /Annot /Subtype /FileAttachment /Rect [20 30 40 50] /F 4 /FS 13 0 R >>",
            "<< /Type /Filespec /F (c.txt) /UF (c.txt) /EF << /F 14 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /text#2Fplain /Length 7 >>\nstream\ngoodbye\nendstream",
        ],
        "1 0 R",
    )
}

/// The files of a document written as pictures are answered as any document's are: one that is itself
/// PDF/A stays at every target (ISO 19005-2 section 6.8, ISO 19005-4 section 6.9), a text stays where
/// Annexes A and B of ISO 19005-4 admit any file, and elsewhere it is set on a page or named.
#[test]
fn the_attached_files_are_answered_by_the_rows_for_attached_files() {
    let source = holding_files();
    for (target, every_file) in [
        (Target::Two(Level::B), false),
        (Target::Four(Flavour::Plain), false),
        (Target::Four(Flavour::F), true),
    ] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let said = conversion(&report);
        let output = written(&report, output);
        let note = said.document_as_pictures.as_ref().expect("the note");
        assert_eq!(note.files.filed, 3, "{target}: {}", said.render());
        assert!(note.files.left_out.is_empty(), "{target}");
        let held = holds(&output, target);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{target}: {}",
            held.render()
        );
        for_verapdf(
            &format!(
                "pictures-with-files-{}.pdf",
                target.to_string().replace('/', "-")
            ),
            &output,
        );
        let document = Document::open(output).expect("it opens");
        let files = pdf_model::attachment::attachments(&document);
        let archive = files
            .iter()
            .find(|file| file.name == "a.pdf")
            .expect("the archive is kept");
        assert_eq!(
            document.decoded_stream_data(&archive.stream).as_deref(),
            Some(Conforming::part_two().build().as_slice()),
            "{target}: byte for byte"
        );
        assert_eq!(
            archive.relationship,
            pdf_model::attachment::Relationship::Source,
            "{target}"
        );
        assert_eq!(
            archive.modified.as_deref(),
            Some("D:20200102030405Z"),
            "{target}"
        );
        let texts = files
            .iter()
            .filter(|file| ["b.txt", "c.txt"].contains(&file.name.as_str()));
        assert_eq!(texts.count(), if every_file { 2 } else { 0 }, "{target}");
        if !every_file {
            // What is set on a page or removed is named by its own row's answer.
            let text = said.render();
            assert!(text.contains("b.txt") && text.contains("c.txt"), "{text}");
        }
    }
}

/// A file no filter decodes is no reason to lose the others, and is named.
#[test]
fn a_file_that_cannot_be_filed_is_named() {
    let source = String::from_utf8(holding_files())
        .expect("text")
        .replacen(
            "/Subtype /text#2Fplain /Length 5",
            "/Filter /FlateDecode     /Length 5",
            1,
        )
        .into_bytes();
    let (report, output) =
        convert_with_plan(&source, &shipped("at-least-a-scan", Target::Two(Level::B)));
    let said = conversion(&report);
    assert!(output.is_some(), "{}", said.render());
    let note = said.document_as_pictures.as_ref().expect("the note");
    assert_eq!(note.files.filed, 2);
    assert_eq!(
        note.files.left_out,
        ["b.txt, whose data no filter decodes"],
        "{}",
        note.sentence()
    );
}

#[test]
fn a_form_whose_pages_are_built_when_it_opens_is_not_archived_as_the_page_it_holds() {
    // ISO 32000-2 Table 29's NeedsRendering says the document "shall be regenerated when the document
    // is first opened", so the page in the file, a request for another viewer as a rule, is not the
    // document's. A picture of it would be an archive of that request.
    let source = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R /NeedsRendering true /AcroForm << /Fields [] /XFA 7 0 R >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Contents 4 0 R /Resources << /Font \
             << /F 5 0 R >> >> >>",
            CONTENT,
            FONT,
            "<< /Title (Its title) >>",
            "<< /Length 11 >>\nstream\n<template/>\nendstream",
        ],
        "1 0 R",
    );
    let (report, output) =
        convert_with_plan(&source, &shipped("at-least-a-scan", Target::Two(Level::B)));
    assert!(output.is_none());
    // Its data would go on a page, and it holds none (ADR 11619).
    assert!(matches!(
        decision(&report, "forms/no-xfa-key"),
        Decision::Refused(Because::NotBuiltYet(_))
    ));
}

/// Two pages, the first turned a quarter and cropped by its media box to an origin of (10, 20), under
/// the form field that makes the file pictures: bookmarks, labels and links that still lead somewhere
/// beside ones that do not.
fn with_ways_through_it() -> Vec<u8> {
    file(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Lang (en) /AcroForm << /Fields [7 0 R] >> \
             /Outlines 9 0 R /PageLabels << /Nums [0 << /S /r /St 4 >> 1 << /S /D /P (A-) >>] >> >>",
            "<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [10 20 210 320] /Rotate 90 /Contents 4 0 R \
             /Resources << /Font << /F 5 0 R >> >> /Annots [7 0 R 13 0 R 14 0 R 15 0 R 16 0 R \
             17 0 R << /Type /Annot /Subtype /Link /Rect [20 30 60 70] /Dest [8 0 R /FitH 70] >>] >>",
            CONTENT,
            FONT,
            "<< /Title (Its title) >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /V <FEFFDBFFDFFD> /DA (/Helv 9 Tf) \
             /Rect [100 100 150 120] /F 4 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Contents 4 0 R \
             /Resources << /Font << /F 5 0 R >> >> >>",
            "<< /Type /Outlines /First 10 0 R /Last 12 0 R /Count 3 >>",
            "<< /Title (Part) /Parent 9 0 R /Next 12 0 R /First 11 0 R /Last 11 0 R /Count 1 /F 2 >>",
            "<< /Title (Here) /Parent 10 0 R /Dest [3 0 R /FitH 70] >>",
            "<< /Title (Runs) /Parent 9 0 R /Prev 10 0 R /A << /S /JavaScript /JS (1) >> >>",
            // The first page itself, a web address, a script, a page the tree does not hold, and a
            // link the window does not show.
            "<< /Type /Annot /Subtype /Link /Rect [20 30 60 70] /Dest [3 0 R /XYZ 20 70 null] >>",
            "<< /Type /Annot /Subtype /Link /Rect [20 30 60 70] \
             /A << /S /URI /URI (https://example.org/) >> >>",
            "<< /Type /Annot /Subtype /Link /Rect [20 30 60 70] /A << /S /JavaScript /JS (1) >> >>",
            "<< /Type /Annot /Subtype /Link /Rect [20 30 60 70] /Dest [5 0 R /Fit] >>",
            "<< /Type /Annot /Subtype /Link /Rect [20 30 60 70] /F 2 /Dest [3 0 R /Fit] >>",
        ],
        "1 0 R",
    )
}

#[test]
fn bookmarks_labels_and_links_that_still_lead_somewhere_are_written_for_the_new_pages() {
    use pdf_model::destination::View;

    let source = with_ways_through_it();
    for target in TARGETS {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let said = conversion(&report);
        let output = output.unwrap_or_else(|| panic!("{target}: {}", said.render()));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        for_verapdf(
            &format!(
                "pictures-with-ways-{}.pdf",
                target.to_string().replace('/', "-")
            ),
            &output,
        );
        let ways = said.document_as_pictures.as_ref().expect("the note").ways;
        assert_eq!(
            ways,
            pdf_archive_convert::Ways {
                links: 3,
                links_left_out: 2,
                bookmarks: 2,
                headings: 1,
                bookmarks_left_out: 1,
                labels: true,
            }
        );
        assert!(
            said.render()
                .contains("3 link(s) are kept and 2 whose page")
        );

        let document = Document::open(output).expect("it opens");
        let pages = pdf_model::Pages::new(&document);
        let first = pages.get(0).expect("a page");
        // The turned page's space: (x, y) of the source is (y - 20, 210 - x), so the rectangle
        // (20, 30, 60, 70) is (10, 150, 50, 190) and the point (20, 70) is (50, 190).
        let links = pdf_model::link::links(&document, &first);
        assert_eq!(links.len(), 3);
        for link in &links {
            assert_eq!(link.rect, [10.0, 150.0, 50.0, 190.0]);
        }
        let leads = |link: &pdf_model::link::Link| {
            let there = link.destination?;
            Some((there.page_index(&document, &pages)?, there.view))
        };
        assert_eq!(
            leads(&links[0]),
            Some((
                0,
                View::Xyz {
                    left: Some(50.0),
                    top: Some(190.0),
                    zoom: None
                }
            ))
        );
        assert!(matches!(
            links[1].actions.as_slice(),
            [pdf_model::action::Action::Uri(address)] if address.uri == "https://example.org/"
        ));
        assert_eq!(leads(&links[2]), Some((1, View::FitH { top: Some(70.0) })));

        let outline = pdf_model::outline::Outline::read(&document, &pages);
        let [part] = outline.items.as_slice() else {
            panic!("{outline:?}");
        };
        assert_eq!(
            (part.title.as_str(), part.bold, part.open, part.destination),
            ("Part", true, true, None)
        );
        let here = part.children.first().expect("a child");
        assert_eq!(here.title, "Here");
        // A line across the page is a line down it once the page is turned.
        let there = here.destination.expect("it leads somewhere");
        assert_eq!(there.page_index(&document, &pages), Some(0));
        assert_eq!(there.view, View::FitV { left: Some(50.0) });
        assert_eq!(outline.stated_count, Some(2));

        let labels = pdf_model::page_label::PageLabels::read(&document);
        assert_eq!(labels.label(0).as_deref(), Some("iv"));
        assert_eq!(labels.label(1).as_deref(), Some("A-1"));
    }
}
