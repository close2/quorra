//! `attachments --attach`: §7.5.6's incremental update carrying one new embedded file, held to
//! the clauses it writes against — the source's bytes intact under the update, the file read
//! back by this tree's own reader with Table 45's size and checksum agreeing with the bytes,
//! §7.9.6's order in the name tree, and determinism (RFC 0002 section 9). `qpdf --check`, where
//! it is installed, is evidence about the reading and never its definition (principle 5).

#![expect(
    clippy::expect_used,
    clippy::print_stderr,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and a \
              skipped test says so"
)]

mod support;

use std::fmt::Write as _;

use pdf_model::attachment::attachments;
use pdf_syntax::{Document, Object};
use pdf_transform::attachments::{Action, AttachmentsPlan, OnPage, Payload, parse_iso_8601};
use pdf_transform::range::Selection;
use pdf_transform::render::{ImageFormat, RenderPlan, Sizing};
use pdf_transform::{
    Budget, Exit, Level, MemorySinks, Origin, Plan, Policy, Refusal, Source, apply,
};

use support::committed;

/// Attaches `payload` under `name` to `bytes`, answering the whole updated file.
fn attach(
    bytes: &[u8],
    payload: &[u8],
    name: &str,
    description: Option<&str>,
    date: Option<&str>,
) -> Result<Vec<u8>, Refusal> {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::Attach {
                payload: Payload::new(payload.to_vec()),
                name: name.to_owned(),
                description: description.map(str::to_owned),
                date: date.map(|text| parse_iso_8601(text).expect("a well-formed date")),
                names: "out.pdf".parse().expect("a pattern"),
                on_page: None,
            },
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    // What a corpus file had to have mended is said (ADR 11065), and nothing else is.
    assert!(
        report
            .warnings
            .iter()
            .all(|warning| warning.detail.starts_with("the file had to be mended")),
        "{report:?}"
    );
    assert_eq!(report.exit(false, true), Exit::Success, "{report:?}");
    assert!(matches!(
        &report.outputs[..],
        [pdf_transform::Output {
            origin: Origin::Updated { source: 0, attached },
            ..
        }] if attached == name
    ));
    let mut outputs = sinks.into_outputs();
    assert_eq!(outputs.len(), 1);
    Ok(outputs.remove(0).1)
}

/// The names §7.7.4's tree files the document's embedded files under, in tree order.
fn tree_names(document: &Document) -> Vec<String> {
    attachments(document)
        .into_iter()
        .map(|attachment| attachment.name)
        .collect()
}

/// §7.9.6's tree is all its leaves, and an edit writes it again as one node. Where the reader stops
/// at its bound the files past it are unread, so both edits are refused by name rather than
/// written without them: here 1 025 keys share one string of 64 KiB, a file in the last.
#[test]
fn an_edit_of_a_name_tree_past_the_bound_is_refused() {
    let mut pairs = "4 0 R null ".repeat(1024);
    pairs.push_str("4 0 R 5 0 R");
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in [
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 3 0 R >> >>".to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        format!("<< /Names [{pairs}] >>"),
        format!("({})", "k".repeat(1 << 16)),
        "<< /Type /Filespec /F (last.txt) /UF (last.txt) /EF << /F 6 0 R >> >>".to_owned(),
        "<< /Type /EmbeddedFile /Length 4 >>\nstream\nlast\nendstream".to_owned(),
    ]
    .iter()
    .enumerate()
    {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let start = bytes.len();
    let mut tail = "xref\n0 7\n0000000000 65535 f \n".to_owned();
    for offset in offsets {
        writeln!(tail, "{offset:010} 00000 n ").expect("a string takes it");
    }
    write!(
        tail,
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("a string takes it");
    bytes.extend_from_slice(tail.as_bytes());

    let refused = attach(&bytes, b"new", "new.txt", None, None)
        .map(|_| ())
        .expect_err("it is refused");
    assert!(refused.to_string().contains("§7.9.6"), "{refused}");
    let refused = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::Remove {
                name: "k".repeat(1 << 16),
                names: "out.pdf".parse().expect("a pattern"),
            },
        }),
        &[Source::new(bytes)],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .map(|_| ())
    .expect_err("it is refused");
    assert!(refused.to_string().contains("§7.9.6"), "{refused}");
}

/// A committed document that states no `/Names` at all: the catalog is the holder that is
/// rewritten. The source's bytes stay byte for byte under the update, the reader reads the
/// file back with Table 45's `/Size` and `/CheckSum` agreeing with the bytes, and no date is
/// written unless one was given.
#[test]
fn a_file_is_attached_by_an_update_the_source_stays_under_and_this_reader_reads_back() {
    let source = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let payload = b"hello, attachment\n";
    let updated = attach(&source, payload, "notes.txt", Some("a note"), None).expect("attached");

    // §7.5.6: "leaving its original contents intact".
    assert!(updated.len() > source.len());
    assert_eq!(&updated[..source.len()], &source[..]);
    assert!(
        !updated[source.len()..].windows(8).any(|w| w == b"/ModDate"),
        "no date was given, so none is written"
    );

    let document = Document::open(updated.clone()).expect("the update opens");
    let files = attachments(&document);
    let [file] = &files[..] else {
        panic!("one embedded file, and the reader found {files:?}");
    };
    assert_eq!(file.name, "notes.txt");
    assert_eq!(file.file_name.as_deref(), Some("notes.txt"));
    assert_eq!(file.description.as_deref(), Some("a note"));
    assert_eq!(
        file.size,
        Some(i64::try_from(payload.len()).expect("small"))
    );
    assert_eq!(file.created, None);
    let read_back = document
        .decoded_stream_data(&file.stream)
        .expect("the stream decodes");
    assert_eq!(&read_back[..], &payload[..]);
    assert_eq!(
        file.checksum_matches(&read_back),
        Some(true),
        "Table 45's /CheckSum is MD5 of the bytes"
    );

    // RFC 0002 section 9: the same plan is the same bytes.
    let again = attach(&source, payload, "notes.txt", Some("a note"), None).expect("attached");
    assert_eq!(updated, again);

    support::assert_file_structure(&updated, "the update");
}

/// `--date`: Table 45's `/CreationDate` and `/ModDate` in §7.9.4's form, read back as the
/// instant that was typed.
#[test]
fn a_date_given_is_written_in_the_clauses_form_and_read_back() {
    let source = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let updated = attach(
        &source,
        b"x",
        "dated.bin",
        None,
        Some("2026-09-01T12:34:56+02:00"),
    )
    .expect("attached");
    let document = Document::open(updated).expect("opens");
    let [file] = &attachments(&document)[..] else {
        panic!("one file");
    };
    assert_eq!(file.modified.as_deref(), Some("D:20260901123456+02'00"));
    assert_eq!(file.created, file.modified);
    let date = file.modified_date().expect("§7.9.4 parses it");
    assert_eq!((date.year, date.month, date.day), (2026, 9, 1));
    assert_eq!((date.hour, date.minute, date.second), (12, 34, 56));
    assert_eq!(date.offset, Some(120));

    assert_eq!(
        parse_iso_8601("2026-09-01T00:00:00Z").map(|d| d.offset),
        Some(Some(0))
    );
    assert_eq!(
        parse_iso_8601("2026-09-01T00:00:00-05:30").map(|d| d.offset),
        Some(Some(-330))
    );
    assert_eq!(
        parse_iso_8601("2026-09-01T00:00:00").map(|d| d.offset),
        Some(None)
    );
    for malformed in [
        "2026-09-01",
        "2026-13-01T00:00:00",
        "yesterday",
        "2026-09-01T25:00:00Z",
    ] {
        assert!(parse_iso_8601(malformed).is_none(), "{malformed:?}");
    }
}

/// A corpus document that already has an `/EmbeddedFiles` tree: two updates in a row, each
/// leaving its input intact, the tree read back in §7.9.6's order — "[t]he keys shall be sorted
/// in lexical order" — whatever order the files were added in; and a name the tree already
/// holds is refused rather than doubled.
#[test]
fn attaching_into_an_existing_tree_keeps_its_files_and_the_clauses_order() {
    let Some(path) = support::corpus("attachment.pdf") else {
        eprintln!("skipped: the pdf.js corpus is not checked out");
        return;
    };
    let source = std::fs::read(path).expect("a corpus document");
    let before = tree_names(&Document::open(source.clone()).expect("opens"));
    assert_eq!(before, ["foo.txt"], "the fixture files one");

    let once = attach(&source, b"last", "zzz.txt", None, None).expect("attached");
    assert_eq!(&once[..source.len()], &source[..]);
    let twice = attach(&once, b"first", "aaa.txt", None, None).expect("attached again");
    assert_eq!(&twice[..once.len()], &once[..]);

    let document = Document::open(twice.clone()).expect("opens");
    assert_eq!(tree_names(&document), ["aaa.txt", "foo.txt", "zzz.txt"]);
    let foo = attachments(&document)
        .into_iter()
        .find(|file| file.name == "foo.txt")
        .expect("the fixture's own file is still filed");
    assert_eq!(foo.size, Some(9), "as the fixture stated it");

    match attach(&twice, b"again", "foo.txt", None, None) {
        Err(Refusal::AttachmentExists { name, .. }) => assert_eq!(name, "foo.txt"),
        other => panic!("a name the tree holds is refused: {other:?}"),
    }

    support::assert_file_structure(&twice, "the chained updates");
}

/// The four levels against the two kinds of restriction, asked once in `apply`.
///
/// `bug1815476.pdf` is encrypted with `/P -1084` — Table 22 bit 4 clear — and
/// `xfa_filled_imm1344e.pdf` carries the corpus's one `/Perms /DocMDP`, at Table 257's level 2,
/// "filling in forms, instantiating page templates, and signing"; writing a file into it is
/// none of those, so the certification withholds `Modify` while §12.8.6 says nothing about
/// reading it back. `Level::Ask` is the level a pipe cannot answer, and the answer it gives
/// instead is its own refusal rather than `On`'s.
#[test]
fn every_level_is_answered_against_encryption_and_certification() {
    let (Some(encrypted), Some(certified)) = (
        support::corpus("bug1815476.pdf"),
        support::corpus("xfa_filled_imm1344e.pdf"),
    ) else {
        eprintln!("skipped: the pdf.js corpus is not checked out");
        return;
    };
    let encrypted = std::fs::read(encrypted).expect("a corpus document");
    let certified = std::fs::read(certified).expect("a corpus document");

    let attach_under = |bytes: &[u8], level: Level| {
        let sinks = MemorySinks::new();
        let report = apply(
            &Plan::Attachments(AttachmentsPlan {
                source: 0,
                action: Action::Attach {
                    payload: Payload::new(b"x".to_vec()),
                    name: "level.txt".to_owned(),
                    description: None,
                    date: None,
                    names: "out.pdf".parse().expect("a pattern"),
                    on_page: None,
                },
            }),
            &[Source::new(bytes.to_vec())],
            &sinks,
            &Policy::uniform(level),
            &Budget::default(),
        );
        (report, sinks.into_outputs().len())
    };

    // Encryption, Table 22 bit 4.
    match attach_under(&encrypted, Level::On) {
        (Err(Refusal::Restricted { operation, reasons }), 0) => {
            assert_eq!(operation, "modifying the document");
            assert_eq!(reasons, "Table 22 bit 4 is clear");
        }
        other => panic!("`on` refuses by name: {other:?}"),
    }
    match attach_under(&encrypted, Level::Ask) {
        (Err(Refusal::Unanswered { reasons, .. }), 0) => {
            assert_eq!(reasons, "Table 22 bit 4 is clear");
        }
        other => panic!("`ask` in a pipe is a question nobody answered: {other:?}"),
    }
    let (report, written) = attach_under(&encrypted, Level::Warn);
    let report = report.expect("`warn` proceeds");
    assert_eq!(written, 1);
    assert_eq!(report.exit(false, false), Exit::Warnings);
    assert_eq!(
        report
            .warnings
            .iter()
            .map(|w| w.detail.as_str())
            .collect::<Vec<_>>(),
        ["this document restricts modifying the document: Table 22 bit 4 is clear"]
    );
    let (report, written) = attach_under(&encrypted, Level::Off);
    assert_eq!(
        report.expect("`off` proceeds").exit(false, false),
        Exit::Success
    );
    assert_eq!(written, 1);

    // Certification, Table 257's /P 2.
    match attach_under(&certified, Level::On) {
        (Err(Refusal::Restricted { reasons, .. }), 0) => assert_eq!(
            reasons,
            "its author's certification permits only form filling and signing (§12.8.2.2's \
             /P 2), not modifying the document"
        ),
        other => panic!("a certification is a restriction §12.8.6 makes binding: {other:?}"),
    }
    let (report, written) = attach_under(&certified, Level::Warn);
    assert_eq!(
        report.expect("`warn` proceeds").exit(false, false),
        Exit::Warnings
    );
    assert_eq!(written, 1);

    // Reading the certified document back is not a change, so no level withholds it.
    let sinks = MemorySinks::new();
    let listing = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::SaveAll {
                names: "%d".parse().expect("a pattern"),
            },
        }),
        &[Source::new(certified)],
        &sinks,
        &Policy::uniform(Level::On),
        &Budget::default(),
    )
    .expect("extraction is not a change Table 257 names");
    assert!(listing.warnings.is_empty(), "{listing:?}");
}

/// Page 1 of a document rendered at 150 dpi, with or without its annotations.
fn rendered(bytes: &[u8], annotations: bool) -> (u32, u32, Vec<u8>) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Render(RenderPlan {
            source: 0,
            pages: "1".parse::<Selection>().expect("a selection"),
            size: Sizing::Dpi(150.0),
            format: ImageFormat::Png,
            page_box: None,
            annotations,
            names: "p.png".parse().expect("a pattern"),
            // One strip, stated: the two sides of the comparison are two lists, the annotation's
            // and the bare page's, so a count asked of the machine can plan their cuts at other
            // rows, and a cut moves a pixel by a rounding level (ADR 0219) — on a runner of two to
            // twelve processors, one pixel outside the rectangle.
            strips: Some(1),
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("renders");
    assert_eq!(report.exit(false, false), Exit::Success, "{report:?}");
    let mut outputs = sinks.into_outputs();
    support::decode_png(&outputs.remove(0).1)
}

/// `--to-page`: the file filed by a §12.5.6.15 annotation on the page, which this reader lists
/// under that page and draws with its own icon; the name tree gains nothing; the prefix stays.
///
/// The drawing is checked against the same page interpreted without its `/Annots`: the pixels
/// that differ lie inside the rectangle the annotation states and nowhere else, which is what
/// Table 166's `/Rect` — "[t]he annotation rectangle, defining the location of the annotation
/// on the page" — promises about it.
/// Attaches a small CSV to page 1 of `source` by annotation, answering the updated file.
fn attach_to_page(source: &[u8], rect: Option<[f32; 4]>, icon: Option<&str>) -> Vec<u8> {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::Attach {
                payload: Payload::new(b"a,b\n1,2\n".to_vec()),
                name: "table.csv".to_owned(),
                description: Some("the table's data".to_owned()),
                date: None,
                names: "out.pdf".parse().expect("a pattern"),
                on_page: Some(OnPage {
                    page: 1,
                    rect,
                    icon: icon.map(str::to_owned),
                    language: None,
                }),
            },
        }),
        &[Source::new(source.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("attached");
    assert_eq!(report.exit(false, false), Exit::Success, "{report:?}");
    sinks.into_outputs().remove(0).1
}

/// A user-space rectangle on a 150 dpi raster whose y runs down from `top`: the device pixels
/// it covers, inclusive, as `(x0, x1, y0, y1)`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a test's rectangle is inside the page, and floor/ceil make the bounds inclusive"
)]
fn device_box(rect: [f32; 4], top: f32) -> (u32, u32, u32, u32) {
    // ISO 32000-2 §8.3.2.3: 72 user-space units to the inch, so 150 dpi is 150/72.
    let scale = 150.0 / 72.0;
    (
        (rect[0] * scale).floor() as u32,
        (rect[2] * scale).ceil() as u32,
        ((top - rect[3]) * scale).floor() as u32,
        ((top - rect[1]) * scale).ceil() as u32,
    )
}

/// How many pixels of `drawn` differ from `bare` inside the device box, and how many outside.
fn differing(
    drawn: &[u8],
    bare: &[u8],
    width: u32,
    height: u32,
    within: (u32, u32, u32, u32),
) -> (usize, usize) {
    let (x0, x1, y0, y1) = within;
    let (mut inside, mut outside) = (0_usize, 0_usize);
    let row = usize::try_from(width).expect("a width").saturating_mul(4);
    for (y, (drawn_row, bare_row)) in drawn
        .chunks_exact(row)
        .zip(bare.chunks_exact(row))
        .enumerate()
    {
        let y = u32::try_from(y).expect("a row");
        for (x, (drawn_px, bare_px)) in drawn_row
            .as_chunks::<4>()
            .0
            .iter()
            .zip(bare_row.as_chunks::<4>().0)
            .enumerate()
        {
            let x = u32::try_from(x).expect("a column");
            if drawn_px != bare_px {
                if (x0..=x1).contains(&x) && (y0..=y1).contains(&y) {
                    inside = inside.saturating_add(1);
                } else {
                    outside = outside.saturating_add(1);
                }
            }
        }
    }
    assert!(y0 < height, "the box is on the page");
    (inside, outside)
}

#[test]
fn a_file_attached_to_a_page_is_listed_there_and_its_icon_is_drawn_inside_its_rectangle() {
    let source = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let rect = [100.0_f32, 600.0, 140.0, 640.0];
    let updated = attach_to_page(&source, Some(rect), Some("Graph"));
    assert_eq!(&updated[..source.len()], &source[..]);

    let document = Document::open(updated.clone()).expect("the update opens");
    assert!(
        attachments(&document).is_empty(),
        "filed on the page, not in the tree"
    );
    assert_eq!(
        support::annotation_file_names(&document),
        [(1, "table.csv".to_owned())]
    );
    let sinks = MemorySinks::new();
    let listing = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::List,
        }),
        &[Source::new(updated.clone())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    let [pdf_transform::Listed::Attachment(entry)] = &listing.listed[..] else {
        panic!("one file: {listing:?}");
    };
    assert_eq!(entry.page, Some(1));
    assert_eq!(
        entry.description.as_deref(),
        Some("the table's data"),
        "§12.5.6.15: the annotation's /Contents is the description a reader shows"
    );
    // `/Annots` is a reference in this document, so the array's own object was rewritten and
    // the page dictionary says what it said; either way the resolved array ends with the new one.
    let page = &support::page_dictionaries(&document)[0];
    let annots = document.get_key(page, "Annots");
    let annotation = document.resolve(
        annots
            .as_array()
            .and_then(<[Object]>::last)
            .expect("the page's /Annots ends with the new annotation"),
    );
    let annotation = annotation.as_dict().cloned().expect("a dictionary");
    assert_eq!(
        document
            .get_key(&annotation, "Name")
            .as_name()
            .and_then(|n| n.as_str()),
        Some("Graph")
    );
    // ISO 32000-2 §12.5.2's Table 166: "A PDF writer shall include an appearance dictionary when
    // writing or updating the PDF file except for the two cases listed below", and a file
    // attachment annotation with a square of area is neither. §12.5.5 makes the stream a form
    // XObject placed on `/Rect`; the construction's box is the rectangle itself.
    let appearances = document.get_key(&annotation, "AP");
    let appearances = appearances
        .as_dict()
        .expect("an appearance dictionary is written");
    let normal = document.get_key(appearances, "N");
    let normal = normal.as_stream().expect("its /N is a stream");
    assert_eq!(
        normal
            .dict
            .get("Subtype")
            .and_then(Object::as_name)
            .and_then(|n| n.as_str()),
        Some("Form"),
        "§12.5.5: an appearance stream is a form XObject"
    );
    let bbox: Vec<f64> = document
        .get_key(&normal.dict, "BBox")
        .as_array()
        .expect("§8.10.2's required /BBox")
        .iter()
        .map(|value| value.as_number().expect("a number"))
        .collect();
    assert_eq!(
        bbox,
        rect.map(f64::from),
        "the box is the annotation's /Rect"
    );

    // Trap 1 in miniature: the icon is on the page, and only where the rectangle says.
    let (width, height, drawn) = rendered(&updated, true);
    let (_, _, bare) = rendered(&updated, false);
    assert_ne!(drawn, bare, "the annotation draws something");
    let page = support::page_dictionaries(&document);
    let media = document.get_key(&page[0], "MediaBox");
    let media = media.as_array().expect("a media box");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a page height is a small integer in every committed document"
    )]
    let top = media[3].as_number().expect("a number") as f32;
    let (inside, outside) = differing(&drawn, &bare, width, height, device_box(rect, top));
    assert!(inside > 0);
    assert_eq!(outside, 0, "nothing outside /Rect changed");

    support::assert_file_structure(&updated, "the update");
}

/// Where nobody states a rectangle or an icon: `OnPage`'s documented default square, and Table
/// 187's default name written out, because the table asks writers to include the entry.
#[test]
fn where_nobody_states_a_rectangle_the_default_square_and_icon_are_written() {
    let source = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let defaulted = Document::open(attach_to_page(&source, None, None)).expect("opens");
    let page = support::page_dictionaries(&defaulted);
    let annots = defaulted.get_key(&page[0], "Annots");
    let last = defaulted.resolve(annots.as_array().expect("an array").last().expect("one"));
    let last = last.as_dict().expect("a dictionary");
    assert_eq!(
        defaulted
            .get_key(last, "Name")
            .as_name()
            .and_then(|n| n.as_str()),
        Some(OnPage::DEFAULT_ICON)
    );
    let stated: Vec<f64> = defaulted
        .get_key(last, "Rect")
        .as_array()
        .expect("a rectangle")
        .iter()
        .map(|v| v.as_number().expect("a number"))
        .collect();
    let side = f64::from(OnPage::DEFAULT_SIDE);
    assert!((stated[2] - stated[0] - side).abs() < 1e-3, "{stated:?}");
    assert!((stated[3] - stated[1] - side).abs() < 1e-3, "{stated:?}");
}

/// The number of the indirect object whose body holds `needle` — an unfiltered stream `attach`
/// wrote, found by its bytes.
fn object_number_holding(bytes: &[u8], needle: &[u8]) -> u32 {
    let at = bytes
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("the payload is in the file");
    let head = &bytes[..at];
    let obj = head
        .windows(4)
        .rposition(|w| w == b" obj")
        .expect("an object header");
    let line_start = head[..obj]
        .iter()
        .rposition(|&c| c == b'\n')
        .map_or(0, |at| at.saturating_add(1));
    std::str::from_utf8(&head[line_start..obj])
        .expect("ascii")
        .split(' ')
        .next()
        .and_then(|n| n.parse::<u32>().ok())
        .expect("an object number")
}

/// `--remove`: the entry gone from the tree, the other entries as they were, every byte of the
/// source under the update, and the objects the entry alone reached marked free — §7.5.6's
/// "shall be marked as deleted by means of their cross-reference entries" — with the generation
/// §7.5.4 gives an entry outside the linked list.
#[test]
fn a_file_removed_is_gone_from_the_tree_and_its_objects_are_marked_free_in_place() {
    let source = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let once = attach(&source, b"first", "a.txt", None, None).expect("attached");
    let twice = attach(&once, b"second", "b.txt", None, None).expect("attached");
    let before = Document::open(twice.clone()).expect("opens");
    assert_eq!(tree_names(&before), ["a.txt", "b.txt"]);
    let a = attachments(&before)
        .into_iter()
        .find(|file| file.name == "a.txt")
        .expect("a.txt");

    let remove = |bytes: &[u8], name: &str| -> Result<Vec<u8>, Refusal> {
        let sinks = MemorySinks::new();
        let report = apply(
            &Plan::Attachments(AttachmentsPlan {
                source: 0,
                action: Action::Remove {
                    name: name.to_owned(),
                    names: "out.pdf".parse().expect("a pattern"),
                },
            }),
            &[Source::new(bytes.to_vec())],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )?;
        // `Warnings` rather than `Success`, and the warning is the point: RFC 0003 section 5.3
        // asks that §7.5.6's own consequence be said where a person deletes, and a removal
        // leaves the file's bytes in the document, unreferenced.
        assert_eq!(report.exit(false, false), Exit::Warnings, "{report:?}");
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.detail.contains("§7.5.6")),
            "{report:?}"
        );
        Ok(sinks.into_outputs().remove(0).1)
    };
    let removed = remove(&twice, "a.txt").expect("removed");
    assert_eq!(
        &removed[..twice.len()],
        &twice[..],
        "every byte of the source stays"
    );

    let after = Document::open(removed.clone()).expect("opens");
    assert_eq!(tree_names(&after), ["b.txt"]);
    let b = attachments(&after).into_iter().next().expect("b.txt");
    assert_eq!(
        after.decoded_stream_data(&b.stream).expect("decodes")[..],
        b"second"[..],
        "the other entry is untouched"
    );
    // The removed file's stream is still in the file — its bytes are under the update — and
    // the newest cross-reference section says its number names nothing now.
    let stream_id = object_number_holding(&twice, b"stream\nfirst\nendstream");
    assert!(before.xref().location(stream_id).is_some());
    assert!(
        after.xref().location(stream_id).is_none(),
        "object {stream_id} is free in the newest section"
    );
    assert!(
        after
            .xref()
            .object_numbers()
            .all(|number| number != stream_id),
        "a freed number is not an object"
    );
    assert!(
        a.stream.data.windows(5).any(|w| w == b"first"),
        "and the bytes are still in the file, under the update"
    );
    // The section's form is the file's own; the table form's free line is §7.5.4's, and the
    // stream form's type-0 entry is what `crates/pdf-syntax/tests/incremental_update.rs` holds
    // to Table 18 — here the reader's answer above is the statement.
    let tail = String::from_utf8_lossy(&removed[twice.len()..]);
    if tail.contains("trailer") {
        assert!(
            tail.contains("0000000000 65535 f"),
            "§7.5.4's free entry outside the linked list: {tail}"
        );
    }

    match remove(&removed, "a.txt") {
        Err(Refusal::NoSuchAttachment { name, .. }) => assert_eq!(name, "a.txt"),
        other => panic!("a name the tree no longer holds is refused: {other:?}"),
    }

    support::assert_file_structure(&removed, "the update");
}

/// A document whose catalog's `/Names` is an indirect object and whose `/EmbeddedFiles` tree
/// is a *direct* dictionary inside it: the third of the holder shapes `attach` rewrites — the
/// name dictionary's own object — which neither committed document nor `attachment.pdf` has
/// (ADR 0802 stated the gap). Built here in the form `crates/pdf-syntax/tests/incremental_update.rs`
/// builds its fixtures, with one file already filed so that the rewrite has an entry to keep.
fn names_dictionary_indirect() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Names 5 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /EmbeddedFiles << /Names [(old.txt) 6 0 R] >> >>\nendobj\n\
         6 0 obj\n<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 7 0 R >> >>\nendobj\n\
         7 0 obj\n<< /Type /EmbeddedFile /Length 9 /Params << /Size 9 >> >>\nstream\nold bytes\nendstream\nendobj\n";
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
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
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Where an object's body is in the file, or `None` for a number the newest section frees.
/// Every object of this fixture and of the update is at an offset, so an object stream is
/// answered as `None` too, and the assertions below would then fail loudly.
fn offset_of(document: &Document, number: u32) -> Option<u64> {
    match document.xref().location(number)? {
        pdf_syntax::xref::Location::Offset(at) => u64::try_from(at).ok(),
        pdf_syntax::xref::Location::InStream { .. } | pdf_syntax::xref::Location::Supplied => None,
    }
}

/// The holder case with no fixture until this round: the catalog's `/Names` indirect, the
/// tree direct inside it. `attach` rewrites the name dictionary's object and nothing above it
/// — the catalog's bytes stay where they were — and the rewritten dictionary points at the new
/// tree, which holds the old entry as the leaf stated it and the new one after it in §7.9.6's
/// order. `remove` then takes each out in turn, and the last removal leaves Table 36's form
/// with no pairs.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one fixture through attach, two removals and the page route, each checked by object"
)]
fn a_names_dictionary_that_is_indirect_is_the_object_rewritten_and_the_catalog_is_not() {
    let source = names_dictionary_indirect();
    let before = Document::open(source.clone()).expect("the fixture opens");
    assert_eq!(tree_names(&before), ["old.txt"], "the fixture files one");
    let catalog = before.catalog().expect("a catalog");
    assert!(
        matches!(catalog.get("Names"), Some(Object::Reference(_))),
        "the fixture's /Names is indirect"
    );
    let names = before.get_key(&catalog, "Names");
    assert!(
        matches!(
            names.as_dict().and_then(|d| d.get("EmbeddedFiles")),
            Some(Object::Dictionary(_))
        ),
        "and its tree is direct"
    );

    let payload = b"a second file\n";
    let updated = attach(&source, payload, "new.txt", None, None).expect("attached");
    assert_eq!(
        &updated[..source.len()],
        &source[..],
        "§7.5.6: the source intact"
    );

    let after = Document::open(updated.clone()).expect("the update opens");
    assert_eq!(tree_names(&after), ["new.txt", "old.txt"]);
    let source_len = u64::try_from(source.len()).expect("a length");
    assert!(
        offset_of(&after, 1).is_some_and(|at| at < source_len),
        "the catalog was not rewritten: its object is still the source's"
    );
    assert!(
        offset_of(&after, 5).is_some_and(|at| at >= source_len),
        "the name dictionary was: its object is in the update"
    );
    let catalog = after.catalog().expect("a catalog");
    let names = after.get_key(&catalog, "Names");
    let names = names.as_dict().expect("the name dictionary");
    let Some(Object::Reference(tree_id)) = names.get("EmbeddedFiles") else {
        panic!("the rewritten dictionary points at the new tree by reference: {names:?}");
    };
    assert!(
        offset_of(&after, tree_id.number).is_some_and(|at| at >= source_len),
        "and the tree is a new object"
    );
    let new = attachments(&after)
        .into_iter()
        .find(|file| file.name == "new.txt")
        .expect("filed");
    let read_back = after
        .decoded_stream_data(&new.stream)
        .expect("the stream decodes");
    assert_eq!(&read_back[..], &payload[..]);
    assert_eq!(new.checksum_matches(&read_back), Some(true));

    let remove = |bytes: &[u8], name: &str| -> Vec<u8> {
        let sinks = MemorySinks::new();
        let report = apply(
            &Plan::Attachments(AttachmentsPlan {
                source: 0,
                action: Action::Remove {
                    name: name.to_owned(),
                    names: "out.pdf".parse().expect("a pattern"),
                },
            }),
            &[Source::new(bytes.to_vec())],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )
        .expect("removed");
        // As above: a removal says what §7.5.6 leaves behind.
        assert_eq!(report.exit(false, false), Exit::Warnings, "{report:?}");
        sinks.into_outputs().remove(0).1
    };
    let one_left = remove(&updated, "new.txt");
    assert_eq!(&one_left[..updated.len()], &updated[..]);
    let document = Document::open(one_left.clone()).expect("opens");
    assert_eq!(tree_names(&document), ["old.txt"]);
    let old = attachments(&document).into_iter().next().expect("old.txt");
    assert_eq!(
        document.decoded_stream_data(&old.stream).expect("decodes")[..],
        b"old bytes"[..],
        "the fixture's own file is untouched"
    );
    let none_left = remove(&one_left, "old.txt");
    let document = Document::open(none_left.clone()).expect("opens");
    assert_eq!(tree_names(&document), [] as [String; 0]);
    assert!(
        offset_of(&document, 6).is_none() && offset_of(&document, 7).is_none(),
        "the fixture's specification and stream are free in the newest section"
    );
    assert!(
        offset_of(&document, 1).is_some_and(|at| at < source_len),
        "and the catalog is still the source's"
    );

    // The same fixture, filed on its page rather than in the tree: the tree is untouched.
    let on_page = attach_to_page(&source, None, None);
    let document = Document::open(on_page).expect("opens");
    assert_eq!(tree_names(&document), ["old.txt"]);
    assert_eq!(
        support::annotation_file_names(&document),
        [(1, "table.csv".to_owned())]
    );

    for (file, bytes) in [("attached.pdf", &updated), ("removed.pdf", &none_left)] {
        support::assert_file_structure(bytes, file);
    }
}

/// A one-page document whose §7.7.4 `/EmbeddedFiles` tree states a null key between two real
/// ones.
///
/// Built rather than found (trap 4's other half): Errata Collection 3's Issue #307 adds *Keys
/// shall not be the null object.* to Table 36's `/Names` row, so a file that states one is by
/// that erratum's own words a file that should not exist, and no corpus document has one.
fn null_key_document() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names \
                [(aa) 5 0 R null 5 0 R (ac) 5 0 R] >> >> >>\nendobj\n\
                2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
                /Contents 4 0 R >>\nendobj\n\
                4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
                5 0 obj\n<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 6 0 R >> \
                >>\nendobj\n\
                6 0 obj\n<< /Length 3 >>\nstream\nold\nendstream\nendobj\n";
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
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
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A null key in the source's `/EmbeddedFiles` tree does not reach the updated document's.
///
/// Errata Collection 3's Issue #307 adds *Keys shall not be the null object.* to Table 36's
/// `/Names` row — a prohibition on whoever writes the file. This tree meets it by construction:
/// `pdf_syntax::tree`'s reader drops a null key's pair, and `filing::tree_root`, the one place
/// this tree writes a §7.9.6 node, takes its keys as bytes. What neither half asserts on its own
/// is that a null cannot *cross* an attach, which is what this is (ADR 1211).
#[test]
fn a_sources_null_name_tree_key_does_not_cross_an_attach() {
    let source = null_key_document();
    let updated = attach(&source, b"new\n", "new.txt", None, None).expect("attached");
    let document = Document::open(updated).expect("the update opens");

    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let names = names.as_dict().expect("a name dictionary");
    let node = document.get_key(names, "EmbeddedFiles");
    let node = node.as_dict().expect("an /EmbeddedFiles tree");
    let array = document.get_key(node, "Names");
    let array = array.as_array().expect("a single-node tree states /Names");

    let keys: Vec<&Object> = array.iter().step_by(2).collect();
    assert!(
        !keys.iter().any(|key| matches!(key, Object::Null)),
        "no key of a written tree is the null object: {keys:?}"
    );
    assert_eq!(
        tree_names(&document),
        vec!["aa".to_owned(), "ac".to_owned(), "new.txt".to_owned()],
        "the pairs either side of the null keep their own keys, the null keeps nothing, and the \
         new file is filed in §7.9.6's order"
    );
}

/// One page whose `/Annots` holds `count` `FileAttachment` annotations, each filing a file of
/// its own, `f1.txt` onward.
fn page_of_attachments(count: usize) -> Vec<u8> {
    let mut annots = String::new();
    for at in 0..count {
        let _ = write!(annots, "{} 0 R ", at.saturating_mul(2).saturating_add(4));
    }
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Resources << >> \
             /Annots [{annots}] >>"
        ),
    ];
    for at in 0..count {
        let stream = at.saturating_mul(2).saturating_add(5);
        objects.push(format!(
            "<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 10 10] /FS << /Type /Filespec \
             /F (f{}.txt) /EF << /F {stream} 0 R >> >> >>",
            at.saturating_add(1)
        ));
        objects.push("<< /Type /EmbeddedFile /Length 1 >>\nstream\nx\nendstream".to_owned());
    }
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = bytes.len();
    let size = objects.len().saturating_add(1);
    bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    bytes
}

/// A page past the bound on annotation-borne files is listed to the bound and the cut is said,
/// with the page it fell on: a listing that stopped without a word would tell the reader the
/// document holds 4 096 files (review 2500-W17).
#[test]
fn a_listing_cut_at_the_bound_on_annotation_files_says_so() {
    let source = page_of_attachments(4100);
    let listing = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::List,
        }),
        &[Source::new(source)],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    assert_eq!(listing.listed.len(), 4096);
    let [warning] = &listing.warnings[..] else {
        panic!("one warning, the cut: {:?}", listing.warnings);
    };
    assert_eq!(warning.page, Some(1));
    assert!(
        warning.detail.contains("4096") && warning.detail.contains("not"),
        "the warning names the bound and the files left out: {}",
        warning.detail
    );

    let whole = page_of_attachments(10);
    let listing = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::List,
        }),
        &[Source::new(whole)],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("lists");
    assert_eq!(listing.listed.len(), 10);
    assert!(listing.warnings.is_empty(), "{:?}", listing.warnings);
}

/// A one-page file with one file in its tree, object 5 its specification and 6 its stream, and
/// `source.xml` its name as `key` spells it; `element` is what its one formula states besides.
fn with_a_formula(key: &str, more: &str, element: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> \
         /StructTreeRoot 7 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>\nendobj\n\
         4 0 obj\n<< /Names [{key} 5 0 R {more}] >>\nendobj\n\
         5 0 obj\n<< /Type /Filespec /F (source.xml) /EF << /F 6 0 R >> >>\nendobj\n\
         6 0 obj\n<< /Type /EmbeddedFile /Length 3 >>\nstream\nxml\nendstream\nendobj\n\
         7 0 obj\n<< /Type /StructTreeRoot /K 8 0 R >>\nendobj\n\
         8 0 obj\n<< /Type /StructElem /S /Formula /P 7 0 R /Pg 3 0 R {element} >>\nendobj\n"
    );
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// `source.xml` taken out of `source`, and every sentence said about it.
fn without_source_xml(source: Vec<u8>) -> (Document, String) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Attachments(AttachmentsPlan {
            source: 0,
            action: Action::Remove {
                name: "source.xml".to_owned(),
                names: "out.pdf".parse().expect("a pattern"),
            },
        }),
        &[Source::new(source)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the file is taken out");
    let said: Vec<String> = report.warnings.into_iter().map(|one| one.detail).collect();
    let (_, bytes) = sinks.into_outputs().remove(0);
    (Document::open(bytes).expect("opens"), said.join("\n"))
}

/// §14.13.6 has a structure element's `/AF` represent its files: one taken out of the tree stays an
/// object for the element, and the report names the element and does not call the file unreferenced.
#[test]
fn a_file_a_formula_names_stays_and_the_report_says_so() {
    let (after, said) = without_source_xml(with_a_formula("(source.xml)", "", "/AF [5 0 R]"));
    assert!(attachments(&after).is_empty());
    assert!(matches!(
        after.get(pdf_syntax::ObjectId::new(6, 0)),
        Object::Stream(_)
    ));
    assert!(said.contains("a Formula element's /AF on page 1"), "{said}");
    assert!(!said.contains("unreferenced"), "{said}");

    let (after, said) = without_source_xml(with_a_formula("(source.xml)", "", ""));
    assert_eq!(after.get(pdf_syntax::ObjectId::new(6, 0)), Object::Null);
    assert!(said.contains("unreferenced"), "{said}");
}

/// Of two entries under one name the first goes, and the report says that the other is still there.
#[test]
fn a_second_file_of_the_name_taken_out_is_named_in_the_report() {
    let second = "(source.xml) << /F (source.xml) /EF << /F 6 0 R >> >>";
    let (after, said) = without_source_xml(with_a_formula("(source.xml)", second, ""));
    assert_eq!(tree_names(&after), ["source.xml"]);
    assert!(said.contains("another file under this name"), "{said}");
}

/// The key a name is asked for by is text (§7.9.2.2), in the file as UTF-16BE or not: a second file of
/// one name is refused either way.
#[test]
fn a_name_the_tree_writes_in_utf_16_is_taken() {
    let key = "<FEFF0073006F0075007200630065002E0078006D006C>";
    let source = with_a_formula(key, "", "");
    assert_eq!(
        tree_names(&Document::open(source.clone()).expect("opens")),
        ["source.xml"]
    );
    let refused = attach(&source, b"new", "source.xml", None, None);
    assert!(
        matches!(refused, Err(Refusal::AttachmentExists { .. })),
        "{refused:?}"
    );
}
