//! The document edited **in place** — ISO 32000-2 §7.5.6's update, and what each edit claims.
//!
//! The property every case here rests on is the clause's own, and it is checked rather than
//! assumed: "changes shall be appended to the end of the file, leaving its original contents
//! intact", so every output begins with the source's bytes, byte for byte.

#![expect(
    clippy::expect_used,
    reason = "a test states what it needs and stops where it is not there"
)]
#![expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture's object numbers are sums of a handful of small counts"
)]

mod support;

use pdf_model::Pages;
use pdf_model::metadata::Information;
use pdf_model::page_label::PageLabels;
use pdf_model::xmp;
use pdf_syntax::Document;
use pdf_transform::update::{Edit, InfoEntry, UpdatePlan};
use pdf_transform::{Budget, Level, MemorySinks, Plan, Policy, Refusal, Source, apply};

/// Runs one in-place edit and hands back the whole updated file.
fn amend(bytes: &[u8], edit: Edit, also: Option<&[u8]>) -> Result<(Vec<u8>, Vec<String>), Refusal> {
    amend_at(Level::Off, bytes, edit, also)
}

/// [`amend`] with the documents' restrictions held to `level`.
fn amend_at(
    level: Level,
    bytes: &[u8],
    edit: Edit,
    also: Option<&[u8]>,
) -> Result<(Vec<u8>, Vec<String>), Refusal> {
    let sinks = MemorySinks::new();
    let mut sources = vec![Source::new(bytes.to_vec())];
    if let Some(other) = also {
        sources.push(Source::new(other.to_vec()));
    }
    let report = apply(
        &Plan::Update(UpdatePlan {
            source: 0,
            edit,
            names: "out.pdf".parse().expect("a pattern"),
        }),
        &sources,
        &sinks,
        &Policy::uniform(level),
        &Budget::default(),
    )?;
    let out = sinks
        .into_outputs()
        .into_iter()
        .next()
        .expect("one output")
        .1;
    Ok((
        out,
        report
            .warnings
            .into_iter()
            .map(|warning| warning.detail)
            .collect(),
    ))
}

/// §7.5.6's own sentence, as a property: the update is *appended*, so the source is a prefix.
fn appended(source: &[u8], updated: &[u8]) {
    assert!(
        updated.len() > source.len(),
        "§7.5.6 appends, so the file grows"
    );
    assert_eq!(
        &updated[..source.len()],
        source,
        "§7.5.6: \"changes shall be appended to the end of the file, leaving its original \
         contents intact\""
    );
}

/// The document, opened.
fn read(bytes: &[u8]) -> Document {
    Document::open(bytes.to_vec()).expect("the update reads back")
}

/// A page taken out is a page the tree no longer holds, and every other page is where it was.
///
/// §7.7.3.2's `/Count` is "[t]he number of leaf nodes (page objects) that are descendants of
/// this node within the page tree", so the count falls by one; §12.4.2's indices "shall be
/// fixed, running consecutively through the document starting from 0 for the first page", so a
/// surviving page keeps the label it had at the position it now holds.
#[test]
fn a_deleted_page_leaves_the_tree_and_the_others_keep_their_labels() {
    let source = std::fs::read(support::committed("PDF20_AN001-BPC.pdf")).expect("a document");
    let before = read(&source);
    let count = Pages::new(&before).len();
    assert!(count >= 3, "the witness has pages to take one out of");
    let labels_before: Vec<Option<String>> = {
        let labels = PageLabels::read(&before);
        (0..count).map(|index| labels.label(index)).collect()
    };
    let texts_before: Vec<String> = {
        let pages = Pages::new(&before);
        (0..count)
            .map(|index| {
                let page = pages.get(index).expect("a page");
                pdf_model::interpret(&before, &page).text
            })
            .collect()
    };

    let (updated, warnings) = amend(&source, Edit::DeletePage { page: 2 }, None).expect("deleted");
    appended(&source, &updated);
    let after = read(&updated);
    assert_eq!(Pages::new(&after).len(), count - 1);
    assert!(
        warnings.iter().any(|detail| detail.contains("§7.5.6")),
        "the deletion says out loud that the bytes stay in the file: {warnings:?}"
    );

    let pages = Pages::new(&after);
    let labels = PageLabels::read(&after);
    let kept: Vec<usize> = (0..count).filter(|index| *index != 1).collect();
    for (position, source_index) in kept.into_iter().enumerate() {
        let page = pages.get(position).expect("a surviving page");
        assert_eq!(
            pdf_model::interpret(&after, &page).text,
            texts_before[source_index],
            "the page that was at {source_index} is now at {position}"
        );
        assert_eq!(
            labels.label(position),
            labels_before[source_index],
            "§12.4.2's label follows its page rather than its position"
        );
    }
}

/// The pages of another document arrive at the position the caller names, and everything that
/// was there moves down.
///
/// Table 31 gives a page one `/Parent`, so the carried pages are new objects in this document's
/// numbering; §7.7.3.4's four inheritable attributes are flattened onto them, because the
/// ancestors they would be inherited from are not coming with them.
#[test]
fn inserted_pages_arrive_at_the_position_named_and_the_incumbent_moves() {
    let source = std::fs::read(support::committed("PDF20_AN001-BPC.pdf")).expect("a document");
    let other = std::fs::read(support::committed("PDF20_AN002-AF.pdf")).expect("a document");
    let before = read(&source);
    let incoming = read(&other);
    let count = Pages::new(&before).len();
    let carried = Pages::new(&incoming).len();
    assert!(count >= 3 && carried >= 1);

    let text_of = |document: &Document, index: usize| {
        let pages = Pages::new(document);
        let page = pages.get(index).expect("a page");
        pdf_model::interpret(document, &page).text
    };
    let incumbent = text_of(&before, 2);
    let first_carried = text_of(&incoming, 0);

    let (updated, _) =
        amend(&source, Edit::InsertPages { from: 1, at: 3 }, Some(&other)).expect("inserted");
    appended(&source, &updated);
    let after = read(&updated);
    assert_eq!(Pages::new(&after).len(), count + carried);
    assert_eq!(
        text_of(&after, 2),
        first_carried,
        "the carried block starts where the name said"
    );
    assert_eq!(
        text_of(&after, 2 + carried),
        incumbent,
        "the page that was third is now after the block"
    );
}

/// One past the end appends, and a position outside the list is a refusal by name.
#[test]
fn a_position_past_one_past_the_end_is_refused() {
    let source = std::fs::read(support::committed("PDF20_AN001-BPC.pdf")).expect("a document");
    let other = std::fs::read(support::committed("PDF20_AN002-AF.pdf")).expect("a document");
    let count = Pages::new(&read(&source)).len();

    let (updated, _) = amend(
        &source,
        Edit::InsertPages {
            from: 1,
            at: count + 1,
        },
        Some(&other),
    )
    .expect("one past the end appends");
    assert_eq!(
        Pages::new(&read(&updated)).len(),
        count + Pages::new(&read(&other)).len()
    );

    match amend(
        &source,
        Edit::InsertPages {
            from: 1,
            at: count + 2,
        },
        Some(&other),
    ) {
        Err(Refusal::Position { position, .. }) => assert_eq!(position, count + 2),
        other => panic!("a position the list does not have is refused: {other:?}"),
    }
}

/// §14.3.3's entries set, and read back as the entries they were set to.
///
/// Table 349 makes eight of the nine text strings and `/Trapped` "a name object"; §7.9.4 makes a
/// date "a text string value" whose "prefix ' D: ' shall be present". Each of those is a refusal
/// where it is broken, and none of them is a value this writes anyway.
#[test]
fn the_information_dictionary_is_set_and_read_back() {
    // PDF 1.7, where the dictionary is every entry's home; a 2.0 file's is the test after next.
    let source = support::with_metadata("1.7", Some("/Author (Somebody)"), None);
    let (updated, _) = amend(
        &source,
        Edit::SetInformation {
            entries: vec![
                InfoEntry {
                    key: "Title".to_owned(),
                    value: Some("A title with a — dash".to_owned()),
                },
                InfoEntry {
                    key: "Trapped".to_owned(),
                    value: Some("True".to_owned()),
                },
                InfoEntry {
                    key: "ModDate".to_owned(),
                    value: Some("D:20260903120000Z".to_owned()),
                },
                InfoEntry {
                    key: "Author".to_owned(),
                    value: None,
                },
            ],
        },
        None,
    )
    .expect("set");
    appended(&source, &updated);
    let information = Information::read(&read(&updated));
    assert_eq!(information.title.as_deref(), Some("A title with a — dash"));
    assert_eq!(information.modified.as_deref(), Some("D:20260903120000Z"));
    assert_eq!(information.author, None);
    assert_eq!(
        information.trapped,
        pdf_model::metadata::Trapped::Fully,
        "Table 349: \"This shall be the name True , not the boolean value true .\""
    );
}

/// A key Table 349 does not define, a `/Trapped` that is not one of its three names, and a date
/// that is not §7.9.4's: three refusals rather than three values written into somebody's file.
#[test]
fn table_349_is_a_closed_list_and_two_of_its_types_are_checked() {
    let source = std::fs::read(support::committed("PDF20_AN001-BPC.pdf")).expect("a document");
    for entry in [
        InfoEntry {
            key: "Publisher".to_owned(),
            value: Some("nobody".to_owned()),
        },
        InfoEntry {
            key: "Trapped".to_owned(),
            value: Some("true".to_owned()),
        },
        InfoEntry {
            key: "CreationDate".to_owned(),
            value: Some("2026-09-03".to_owned()),
        },
    ] {
        let key = entry.key.clone();
        match amend(
            &source,
            Edit::SetInformation {
                entries: vec![entry],
            },
            None,
        ) {
            Err(Refusal::Pattern(_)) => {}
            other => panic!("{key} is refused by name: {other:?}"),
        }
    }
}

/// In a PDF 2.0 file every entry but the two dates goes into §14.3.2's packet alone.
///
/// §14.3.1: "Except for the `CreationDate` and `ModDate` entries, the use of the document
/// information dictionary for document metadata is deprecated in PDF 2.0", and §3.15 defines the
/// word as "a part of ISO 32000 that should not be written into a PDF 2.0 document". So a title
/// stated on a 2.0 file with no packet creates one, the catalog names it, the dictionary's old
/// title goes, and the date — which the clause excepts — is stated in both, as the same instant
/// (§14.3.4). An entry the operator did not state is the producer's and is left alone (ADR 1473).
#[test]
fn in_a_pdf_2_0_file_the_deprecated_entries_go_into_the_packet_alone() {
    let source = support::with_metadata(
        "2.0",
        Some("/Title (An old title) /Author (A producer's author)"),
        None,
    );
    let (updated, _) = amend(
        &source,
        Edit::SetInformation {
            entries: vec![
                InfoEntry {
                    key: "Title".to_owned(),
                    value: Some("A new title".to_owned()),
                },
                InfoEntry {
                    key: "Trapped".to_owned(),
                    value: Some("False".to_owned()),
                },
                InfoEntry {
                    key: "ModDate".to_owned(),
                    value: Some("D:20261001120000Z".to_owned()),
                },
            ],
        },
        None,
    )
    .expect("set");
    appended(&source, &updated);
    let document = read(&updated);
    assert_eq!(support::info_text(&document, "Title"), None);
    assert_eq!(support::info_text(&document, "Trapped"), None);
    assert_eq!(
        support::info_text(&document, "Author").as_deref(),
        Some("A producer's author"),
        "an entry nobody stated is the producer's"
    );
    assert_eq!(
        support::info_text(&document, "ModDate").as_deref(),
        Some("D:20261001120000Z")
    );
    let packet = support::document_packet(&document).expect("the catalog names a packet");
    assert_eq!(packet.text(xmp::DC, "title"), Some("A new title"));
    assert_eq!(packet.text(xmp::PDF, "Trapped"), Some("False"));
    assert_eq!(
        packet.text(xmp::XMP, "ModifyDate"),
        Some("2026-10-01T12:00:00Z"),
        "§14.3.4: \"fully equivalent\""
    );
}

/// In a file of an earlier version both sources state each entry, and say the same thing.
///
/// The dictionary is not deprecated before 2.0, so it keeps every entry; a packet the document
/// already holds is restated beside it under Table 349's NOTEs — NOTE 1's `dc:title`, NOTE 4's
/// `pdf:Keywords`, NOTE 5's `xmp:CreatorTool` — so the two never name two titles. The old title's
/// other language alternative goes with it, an entry removed leaves both, and a date is one
/// instant in each.
#[test]
fn in_an_earlier_file_both_sources_state_each_entry_and_agree() {
    let source = support::with_metadata(
        "1.7",
        Some("/Title (Old) /Keywords (old, words)"),
        Some(&support::packet(
            "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Old</rdf:li>\
             <rdf:li xml:lang=\"de\">Alt</rdf:li></rdf:Alt></dc:title>\n\
             <pdf:Keywords>old, words</pdf:Keywords>\n\
             <xmp:CreatorTool>An old tool</xmp:CreatorTool>\n\
             <pdf:Producer>Kept as it was</pdf:Producer>",
        )),
    );
    let (updated, warnings) = amend(
        &source,
        Edit::SetInformation {
            entries: vec![
                InfoEntry {
                    key: "Title".to_owned(),
                    value: Some("New & <escaped>".to_owned()),
                },
                InfoEntry {
                    key: "Creator".to_owned(),
                    value: Some("A new tool".to_owned()),
                },
                InfoEntry {
                    key: "Keywords".to_owned(),
                    value: None,
                },
                InfoEntry {
                    key: "ModDate".to_owned(),
                    value: Some("D:20261001083000-05'00".to_owned()),
                },
            ],
        },
        None,
    )
    .expect("set");
    appended(&source, &updated);
    assert!(warnings.is_empty(), "nothing to say: {warnings:?}");
    let document = read(&updated);
    let packet = support::document_packet(&document).expect("the packet is still there");
    for (key, namespace, local) in [
        ("Title", xmp::DC, "title"),
        ("Creator", xmp::XMP, "CreatorTool"),
        ("Keywords", xmp::PDF, "Keywords"),
    ] {
        assert_eq!(
            support::info_text(&document, key).as_deref(),
            packet.text(namespace, local),
            "/{key} and its Table 349 counterpart agree"
        );
    }
    assert_eq!(packet.text(xmp::DC, "title"), Some("New & <escaped>"));
    assert_eq!(packet.text_in(xmp::DC, "title", "de"), None);
    assert_eq!(packet.text(xmp::PDF, "Keywords"), None);
    assert_eq!(packet.text(xmp::PDF, "Producer"), Some("Kept as it was"));
    // §14.3.4's fourth rule: "a PDF processor shall ensure that the data in the document
    // information dictionary and the document level metadata stream -if both are written -are
    // fully equivalent" — one instant in each text's own spelling.
    assert_eq!(
        support::info_text(&document, "ModDate").as_deref(),
        Some("D:20261001083000-05'00")
    );
    assert_eq!(
        packet.text(xmp::XMP, "ModifyDate"),
        Some("2026-10-01T08:30:00-05:00")
    );
}

/// An earlier file with no packet is given none: its dictionary is the version's own method.
#[test]
fn an_earlier_file_with_no_packet_is_given_none() {
    let source = support::with_metadata("1.7", None, None);
    let (updated, _) = amend(
        &source,
        Edit::SetInformation {
            entries: vec![InfoEntry {
                key: "Subject".to_owned(),
                value: Some("A subject".to_owned()),
            }],
        },
        None,
    )
    .expect("set");
    let document = read(&updated);
    assert_eq!(
        support::info_text(&document, "Subject").as_deref(),
        Some("A subject")
    );
    assert!(support::document_packet(&document).is_none());
}

/// §14.12's hierarchy in the document being edited: a page list edit that would make it false
/// is refused by name, because an update appends and does not rebuild the hierarchy (ADR 1461).
///
/// "Each page object defined in the PDF file shall be included in the page range defined by one
/// and only one `DPart` dictionary", so a page inserted is in no leaf's range; and a page a leaf
/// names as its `/Start` cannot be taken out without that range naming nothing.
#[test]
fn an_edit_that_would_falsify_the_document_parts_is_refused() {
    let parts = support::document_parts();
    let other = std::fs::read(support::committed("PDF20_AN002-AF.pdf")).expect("a document");

    match amend(&parts, Edit::InsertPages { from: 1, at: 2 }, Some(&other)) {
        Err(Refusal::Assembly(reason)) => assert!(reason.contains("§14.12"), "{reason}"),
        other => panic!("an insertion into a document with parts is refused: {other:?}"),
    }
    match amend(&parts, Edit::DeletePage { page: 1 }, None) {
        Err(Refusal::Assembly(reason)) => assert!(reason.contains("/Start"), "{reason}"),
        other => panic!("taking out a part's first page is refused: {other:?}"),
    }
}

/// A page carried in from a document with parts states no `/DPart` in its new holder.
///
/// Table 31 permits the entry only "if this page is within the range of a `DPart`", and the
/// incoming hierarchy does not come with the page.
#[test]
fn a_carried_page_leaves_its_document_part_behind() {
    let source = std::fs::read(support::committed("PDF20_AN001-BPC.pdf")).expect("a document");
    let parts = support::document_parts();
    let (updated, _) =
        amend(&source, Edit::InsertPages { from: 1, at: 1 }, Some(&parts)).expect("it inserts");
    appended(&source, &updated);
    assert!(!support::states_document_parts(&read(&updated)));
}

/// An entry that changes nothing the document states touches neither source.
///
/// `pdf-vfs`'s `meta/info.json` is `update::stated_information`'s view, written back whole, so
/// restating what it read has to leave the producer's packet byte for byte: here a title the
/// packet states and the dictionary does not, and an `/Author` the dictionary states.
#[test]
fn restating_what_the_document_says_leaves_the_packet_alone() {
    let source = support::with_metadata(
        "2.0",
        Some("/Author (Somebody)"),
        Some(&support::packet(
            "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">The producer's title</rdf:li>\
             </rdf:Alt></dc:title>",
        )),
    );
    let (updated, warnings) = amend(
        &source,
        Edit::SetInformation {
            entries: vec![
                InfoEntry {
                    key: "Title".to_owned(),
                    value: Some("The producer's title".to_owned()),
                },
                InfoEntry {
                    key: "Author".to_owned(),
                    value: Some("Somebody".to_owned()),
                },
            ],
        },
        None,
    )
    .expect("set");
    assert!(warnings.is_empty(), "{warnings:?}");
    let document = read(&updated);
    assert_eq!(
        pdf_transform::update::stated_information(&document),
        pdf_transform::update::stated_information(&read(&source))
    );
    let packet = support::document_packet(&document).expect("the packet");
    assert_eq!(packet.text(xmp::DC, "title"), Some("The producer's title"));
    assert_eq!(packet.text(xmp::DC, "creator"), None);
    assert_eq!(
        support::info_text(&document, "Author").as_deref(),
        Some("Somebody")
    );
}

/// A file whose table states object 3 with an entry this reader cannot read, under a `/Size` that
/// understates it, or states it free; `/Keep` names it from the catalog either way.
///
/// `entry` is the cross-reference line for object 3 and `body` the object itself, if there is one.
/// The catalog names it so that a writer reusing the number is visible as the catalog's reference
/// changing what it points at (ADR 2362).
fn with_object_three(entry: &str, body: &str) -> Vec<u8> {
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for object in [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Keep 3 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n",
        body,
    ] {
        offsets.push(file.len());
        file.extend_from_slice(object.as_bytes());
    }
    let xref = file.len();
    let table = format!(
        "xref\n0 4\n0000000000 65535 f \n{:010} 00000 n \n{:010} 00000 n \n{entry}\n\
         trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets[0], offsets[1]
    );
    file.extend_from_slice(table.as_bytes());
    file
}

/// A title set on a file with no information dictionary, which gives the dictionary a new number.
fn title_set(source: &[u8]) -> Vec<u8> {
    amend(
        source,
        Edit::SetInformation {
            entries: vec![InfoEntry {
                key: "Title".to_owned(),
                value: Some("A title".to_owned()),
            }],
        },
        None,
    )
    .expect("set")
    .0
}

/// An object whose cross-reference entry was declared and not read keeps its number.
///
/// §7.5.4's subsection header states "the number of entries in the subsection", so object 3 is a
/// number the file stated even where its entry will not lex, and the object is still found by its
/// own `N G obj` header (ADR 0789). Table 15's `/Size` 3 understates it. A new object numbered from
/// the numbers the reader kept would be object 3, and the catalog's `/Keep 3 0 R` would then name
/// the new information dictionary.
#[test]
fn an_unread_entry_s_number_is_not_given_to_a_new_object() {
    let source = with_object_three("xxxxxxxxxx 00000 n ", "3 0 obj\n(kept)\nendobj\n");
    let three = pdf_syntax::ObjectId::new(3, 0);
    assert!(
        read(&source).get(three).as_string().is_some(),
        "the plant: object 3 resolves through its own header"
    );
    let updated = title_set(&source);
    appended(&source, &updated);
    let document = read(&updated);
    assert_eq!(
        document.get(three).as_string().map(<[u8]>::to_vec),
        Some(b"kept".to_vec()),
        "the catalog's /Keep 3 0 R still names the object the file wrote"
    );
    assert_eq!(
        Information::read(&document).title.as_deref(),
        Some("A title")
    );
}

/// A number whose entry is free is not given to a new object at generation 0.
///
/// §7.5.4: "[t]he entry's generation number shall be incremented by 1 to indicate the generation
/// number to be used the next time an object with that object number is created." Object 3 was
/// freed with its next generation 1 and `/Size` 3 understates it, so a new object 3 0 would both
/// break that sentence and turn the catalog's dangling `/Keep 3 0 R` into a reference to it.
#[test]
fn a_free_entry_s_number_is_not_given_to_a_new_object() {
    let source = with_object_three("0000000000 00001 f ", "");
    let three = pdf_syntax::ObjectId::new(3, 0);
    let updated = title_set(&source);
    appended(&source, &updated);
    let document = read(&updated);
    assert_eq!(
        document.get(three),
        pdf_syntax::Object::Null,
        "the catalog's /Keep 3 0 R still names nothing"
    );
    assert_eq!(
        Information::read(&document).title.as_deref(),
        Some("A title")
    );
}

/// A one-page document whose page shows `word` in Helvetica through an unfiltered content stream.
fn one_page_showing(word: &str) -> Vec<u8> {
    one_page_with(word, "")
}

/// [`one_page_showing`], its content stream's dictionary stating `entries` before `/Length`.
fn one_page_with(word: &str, entries: &str) -> Vec<u8> {
    let content = format!("BT /F1 12 Tf 20 100 Td ({word}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< {entries}/Length {} >>\nstream\n{content}\nendstream",
            content.len().saturating_add(1)
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = bytes.len();
    bytes.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    bytes
}

/// `clear` written again under §7.6.4's standard security handler at `/V` 5 (AES-256), with the
/// empty user password, so that it opens without one.
fn under_aes(clear: &[u8], owner: &str) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let document = read(clear);
    let mut assembly = Assembly::new(vec![&document]);
    for number in 1..=5 {
        assembly
            .copy(0, pdf_syntax::ObjectId::new(number, 0))
            .expect("the fixture's object copies");
    }
    assembly.set_root(pdf_syntax::ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&document)),
        &pdf_syntax::Protection::owner_only(owner),
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

/// Inserts `incoming`'s page in front of `destination`'s and answers the updated file, after
/// checking the carried page's content stream: the `/Length` the update states is the number of
/// bytes it wrote, its `/Filter` names no §7.4.10 crypt filter, and the page shows `word`.
fn insert_and_check(destination: &[u8], destination_encrypted: bool, incoming: &[u8], word: &str) {
    let (updated, _) = amend(
        destination,
        Edit::InsertPages { from: 1, at: 1 },
        Some(incoming),
    )
    .expect("inserted");
    appended(destination, &updated);
    let after = read(&updated);
    let pages = Pages::new(&after);
    assert_eq!(pages.len(), 2);
    let page = pages.get(0).expect("the carried page");
    let contents = page
        .dict
        .get("Contents")
        .and_then(pdf_syntax::Object::as_reference)
        .expect("the carried page's contents are one stream");
    let stream = after.get(contents);
    let stream = stream.as_stream().expect("a stream");
    // The reader hands the data back out of §7.6's encryption, so what the file holds is that
    // plaintext in the clear, or — under the destination's AES — §7.6.3.1's sixteen-byte
    // initialisation vector and the plaintext padded to whole sixteen-byte blocks.
    let plaintext = stream.data.len();
    let written = if destination_encrypted {
        plaintext
            .div_euclid(16)
            .saturating_add(1)
            .saturating_mul(16)
            .saturating_add(16)
    } else {
        plaintext
    };
    assert_eq!(
        stream
            .dict
            .get("Length")
            .and_then(pdf_syntax::Object::as_integer),
        i64::try_from(written).ok(),
        "§7.3.8.2: the /Length states the bytes written, not the encrypted source's"
    );
    assert!(
        stream.dict.get("Filter").is_none(),
        "the source's stream was unfiltered, and §7.6's encryption is not a /Filter it carries"
    );
    assert!(
        after.repairs().is_empty(),
        "the update reads back with nothing repaired: {:?}",
        after.repairs()
    );
    assert_eq!(pdf_model::interpret(&after, &page).text.trim(), word);
}

/// ISO 32000-2 §7.3.8.2: "Every stream dictionary shall have a Length entry that indicates how
/// many bytes of the PDF file are used for the stream's data". A page carried out of an
/// AES-encrypted document holds its data decrypted (§7.6.2), sixteen bytes of initialisation
/// vector and the padding shorter than the source's `/Length` counted; into an unencrypted
/// document that plaintext is what is written, under a `/Length` that counts it.
#[test]
fn a_page_carried_out_of_an_encrypted_document_states_its_plaintext_length() {
    insert_and_check(
        &one_page_showing("HERE"),
        false,
        &under_aes(&one_page_showing("CARRIED"), "source-owner"),
        "CARRIED",
    );
}

/// The same page carried into a document encrypted under another key: the update encrypts it
/// under the destination's key (§7.6.2 on the way out), and its `/Length` counts that ciphertext.
#[test]
fn a_page_carried_between_two_encrypted_documents_states_its_ciphertext_length() {
    insert_and_check(
        &under_aes(&one_page_showing("HERE"), "destination-owner"),
        true,
        &under_aes(&one_page_showing("CARRIED"), "source-owner"),
        "CARRIED",
    );
}

/// `encrypted` with its page's content stream naming its crypt filter itself: §7.4.10's `/Crypt`
/// first in `/Filter`, Table 14's `/Name` the document's own `/StdCF`, written back by an update
/// that encrypts it under that filter (§7.6.6).
fn with_own_crypt_filter(encrypted: &[u8]) -> Vec<u8> {
    use pdf_syntax::{Dictionary, Name, Object, Stream};
    let document = read(encrypted);
    let page = Pages::new(&document).get(0).expect("a page");
    let id = page
        .dict
        .get("Contents")
        .and_then(Object::as_reference)
        .expect("one content stream");
    let read = document.get(id);
    let stream = read.as_stream().expect("a stream");
    let mut dict = stream.dict.clone();
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Array(vec![Object::Name(Name::new(&b"Crypt"[..]))].into()),
    );
    let mut parms = Dictionary::new();
    parms.insert(
        Name::new(&b"Name"[..]),
        Object::Name(Name::new(&b"StdCF"[..])),
    );
    dict.insert(
        Name::new(&b"DecodeParms"[..]),
        Object::Array(vec![Object::Dictionary(parms)].into()),
    );
    let replacement = Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: stream.data.clone(),
        decryption_failed: false,
    }));
    let updated = pdf_syntax::write::incremental_update(
        &document,
        &std::collections::BTreeMap::from([(id, replacement)]),
    )
    .expect("the fixture's update is written");
    assert!(
        read_text(&updated).contains("CARRIED"),
        "the plant: the stream decrypts through its own /Crypt filter"
    );
    updated
}

/// Page one's text.
fn read_text(bytes: &[u8]) -> String {
    let document = read(bytes);
    let page = Pages::new(&document).get(0).expect("a page");
    pdf_model::interpret(&document, &page).text
}

/// ISO 32000-2 §7.4.10: the `Crypt` filter "allows the document-level security handler (see 7.6,
/// "Encryption") to determine which algorithms should be used to decrypt the input data", and
/// Table 14's `/Name` "shall correspond to an entry in the CF entry of the encryption
/// dictionary". The carried data is already out of the source's crypt filter, and the
/// destination's `/CF` is not the source's, so the stage goes and the destination's own §7.6.2
/// decides how the bytes are written. Kept, it names a filter an unencrypted destination does
/// not define, and the page reads back with no content.
#[test]
fn a_carried_stream_s_own_crypt_filter_stays_with_its_source() {
    insert_and_check(
        &one_page_showing("HERE"),
        false,
        &with_own_crypt_filter(&under_aes(&one_page_showing("CARRIED"), "source-owner")),
        "CARRIED",
    );
}

/// The same into an encrypted destination, which writes the bytes under its own `/StmF`.
#[test]
fn a_carried_stream_s_own_crypt_filter_gives_way_to_the_destination_s() {
    insert_and_check(
        &under_aes(&one_page_showing("HERE"), "destination-owner"),
        true,
        &with_own_crypt_filter(&under_aes(&one_page_showing("CARRIED"), "source-owner")),
        "CARRIED",
    );
}

/// A stream §7.6's decryption refused is refused by name rather than carried empty.
///
/// The document carried in states no encryption dictionary, and its content stream's `/Crypt`
/// stage names `/Secret`, which Table 14's `/Name` "shall correspond to an entry in the CF entry
/// of the encryption dictionary": there is none, so the reader holds the stream empty and marks
/// it, and writing it would replace the page's content with nothing.
#[test]
fn a_stream_whose_decryption_failed_is_refused_rather_than_carried_empty() {
    let bytes = one_page_with(
        "CARRIED",
        "/Filter /Crypt /DecodeParms << /Name /Secret >> ",
    );
    assert!(
        read_text(&bytes).trim().is_empty(),
        "the plant: the reader holds the stream empty"
    );
    let refused = amend(
        &one_page_showing("HERE"),
        Edit::InsertPages { from: 1, at: 1 },
        Some(&bytes),
    );
    assert!(
        matches!(&refused, Err(Refusal::Assembly(detail)) if detail.contains("decryption")),
        "{refused:?}"
    );
}

/// A document of one page per word, in Helvetica, whose page tree has an intermediate node over
/// every two pages, so that an edit has a `/Count` to keep true at two heights.
fn pages_showing(words: &[&str]) -> Vec<u8> {
    let groups = words.len().div_ceil(2);
    // 1 catalog, 2 root, 3 the font, then the intermediate nodes, then a page and its content
    // per word.
    let first_node = 4;
    let first_page = first_node + groups;
    let page_of = |index: usize| first_page + 2 * index;
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            (0..groups)
                .map(|group| format!("{} 0 R", first_node + group))
                .collect::<Vec<_>>()
                .join(" "),
            words.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    for group in 0..groups {
        let members: Vec<usize> = (2 * group..(2 * group + 2).min(words.len())).collect();
        objects.push(format!(
            "<< /Type /Pages /Parent 2 0 R /Kids [{}] /Count {} >>",
            members
                .iter()
                .map(|index| format!("{} 0 R", page_of(*index)))
                .collect::<Vec<_>>()
                .join(" "),
            members.len()
        ));
    }
    for (index, word) in words.iter().enumerate() {
        let content = format!("BT /F1 12 Tf 20 100 Td ({word}) Tj ET");
        objects.push(format!(
            "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 \
             3 0 R >> >> /Contents {} 0 R >>",
            first_node + index / 2,
            page_of(index) + 1
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len().saturating_add(1)
        ));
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

/// Every page's text, in the order the tree gives them.
fn every_text(bytes: &[u8]) -> Vec<String> {
    let document = read(bytes);
    let pages = Pages::new(&document);
    (0..pages.len())
        .map(|index| {
            let page = pages.get(index).expect("a page");
            pdf_model::interpret(&document, &page)
                .text
                .trim()
                .to_owned()
        })
        .collect()
}

/// A page replaced is the page taken out and the incoming pages put where it was, in one update.
///
/// RFC 0003 section 5.2 as A1532 amended it: an overwrite of an existing `pages/NNNN.pdf` is a
/// replacement. §7.7.3.2's Table 30 is what has to stay true — `/Kids` loses the one reference
/// and gains the carried block at its place, and every ancestor's `/Count` moves by the
/// difference — and §7.5.6 is how it is written: "changes shall be appended to the end of the
/// file, leaving its original contents intact", in **one** update, so the file gains exactly one
/// `%%EOF`.
#[test]
fn a_replaced_page_is_the_incoming_pages_at_its_place_in_one_update() {
    let source = pages_showing(&["ONE", "TWO", "THREE"]);
    let incoming = pages_showing(&["NEWA", "NEWB"]);
    let (updated, warnings) = amend(
        &source,
        Edit::ReplacePage { from: 1, page: 2 },
        Some(&incoming),
    )
    .expect("replaced");
    appended(&source, &updated);
    let eofs = |bytes: &[u8]| bytes.windows(5).filter(|w| w == b"%%EOF").count();
    assert_eq!(eofs(&updated), eofs(&source) + 1, "one §7.5.6 update");
    assert_eq!(every_text(&updated), ["ONE", "NEWA", "NEWB", "THREE"]);

    // Table 30's `/Count`, read off every node rather than trusted from the page list.
    let after = read(&updated);
    let catalog = after.catalog().expect("a catalog");
    let root = after.resolve(catalog.get("Pages").expect("/Pages"));
    let count_of = |node: &pdf_syntax::object::Object| {
        after
            .resolve(
                node.as_dict()
                    .and_then(|dict| dict.get("Count"))
                    .expect("/Count"),
            )
            .as_integer()
            .expect("an integer")
    };
    assert_eq!(count_of(&root), 4);
    let kids = after.resolve(
        root.as_dict()
            .and_then(|dict| dict.get("Kids"))
            .expect("/Kids"),
    );
    let first = after.resolve(&kids.as_array().expect("an array")[0]);
    assert_eq!(
        count_of(&first),
        3,
        "the node that held page 2 holds its two replacements"
    );

    // §7.5.6: the replaced page's bytes are unreferenced, not erased, and that is said.
    assert!(
        warnings.iter().any(|detail| detail.contains("§7.5.6")),
        "{warnings:?}"
    );
}

/// The last page and the only page are replaced like any other, and a page the document does
/// not have is refused by name.
#[test]
fn the_only_page_is_replaced_and_a_missing_one_is_refused() {
    let (updated, _) = amend(
        &one_page_showing("HERE"),
        Edit::ReplacePage { from: 1, page: 1 },
        Some(&pages_showing(&["NEWA", "NEWB"])),
    )
    .expect("replaced");
    assert_eq!(every_text(&updated), ["NEWA", "NEWB"]);

    let refused = amend(
        &pages_showing(&["ONE", "TWO"]),
        Edit::ReplacePage { from: 1, page: 3 },
        Some(&one_page_showing("HERE")),
    );
    assert!(
        matches!(
            refused,
            Err(Refusal::NoSuchPage {
                page: 3,
                count: 2,
                ..
            })
        ),
        "{refused:?}"
    );
}

/// A file of these objects, numbered from 1, with object 1 as its catalog.
fn file_of(objects: &[&str]) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
    }
    let xref = bytes.len();
    let size = objects.len() + 1;
    bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    bytes
}

/// Three pages, and page 3 named by every kind of referrer §12.3.2.1 lists: two links and a link
/// written straight into `/Annots` on page 1 (one keeping Table 176's `/PA`), an outline item
/// through a named destination, the catalog's `/Dests`, and `/OpenAction`. Page 3 also holds the
/// only widget of the field `Only`, and one of the two widgets of the field `Both`.
fn named_from_everywhere() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 9 0 R /Dests << /Three [5 0 R /Fit] /One [3 0 \
         R /Fit] >> /OpenAction [5 0 R /Fit] /AcroForm << /Fields [12 0 R 13 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R 7 0 R 8 0 R << \
         /Type /Annot /Subtype /Link /Rect [0 0 5 5] /Dest /Three >>] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [14 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [12 0 R 15 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Dest [5 0 R /Fit] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /GoTo /D [5 0 R /XYZ 0 0 0] \
         >> /PA << /S /URI /URI (https://example.org/) >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Dest [4 0 R /Fit] >>",
        "<< /Type /Outlines /First 10 0 R /Last 11 0 R /Count 2 >>",
        "<< /Title (Three) /Parent 9 0 R /Next 11 0 R /Dest /Three >>",
        "<< /Title (Two) /Parent 9 0 R /Prev 10 0 R /A << /S /GoTo /D [4 0 R /Fit] >> >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Only) /Ff 2 /Rect [0 0 10 10] /P 5 0 R >>",
        "<< /FT /Tx /T (Both) /Kids [14 0 R 15 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /Parent 13 0 R /Rect [0 0 10 10] /P 4 0 R >>",
        "<< /Type /Annot /Subtype /Widget /Parent 13 0 R /Rect [0 0 10 10] /P 5 0 R >>",
    ])
}

/// The one warning whose text holds `needle`.
fn warned<'a>(warnings: &'a [String], needle: &str) -> &'a str {
    assert!(
        warnings.iter().any(|detail| detail.contains(needle)),
        "a warning holding {needle:?}: {warnings:?}"
    );
    warnings
        .iter()
        .find(|detail| detail.contains(needle))
        .map(String::as_str)
        .expect("a warning holding the needle")
}

/// Every referrer to a deleted page is kept as §7.3.10's null and counted by kind.
///
/// §12.3.2.2 makes a destination's page "an indirect reference to a page object", and §7.5.6
/// frees the deleted one, so each referrer names nothing; §7.3.10 has a reader treat that as
/// null, and RFC 0002 section 6.1 has it said rather than left silent (ADR 7469). The outline
/// item stays — Table 151's `/Title` is still a heading — and the link to page 2 is untouched.
#[test]
fn every_referrer_to_a_deleted_page_is_counted_by_kind() {
    let source = named_from_everywhere();
    let (updated, warnings) = amend(&source, Edit::DeletePage { page: 3 }, None).expect("deleted");
    appended(&source, &updated);
    let line = warned(&warnings, "§12.3.2.2");
    for kind in [
        "2 annotation(s) on the pages that stay",
        "1 outline item(s)",
        "1 named destination(s) (\"Three\")",
        "the catalog's /OpenAction",
    ] {
        assert!(line.contains(kind), "{kind:?} in {line:?}");
    }
    let after = read(&updated);
    let object = |number| pdf_syntax::object::ObjectId {
        number,
        generation: 0,
    };
    let outline = after.get(object(9));
    assert_eq!(
        outline.as_dict().and_then(|dict| dict.get("First")),
        Some(&pdf_syntax::Object::Reference(object(10))),
        "the outline item keeps its place: deleting it would rebuild the producer's chain"
    );
    assert_eq!(
        after
            .get_key_of(object(10), "Title")
            .and_then(|title| title.as_string().map(<[u8]>::to_vec)),
        Some(b"Three".to_vec()),
        "and its heading"
    );
}

/// A link whose `/PA` kept the URI action it had is given that action back, as Table 176 says a
/// processor may: "so that it can be changed back in case the target page for the go-to action
/// is subsequently deleted".
#[test]
fn a_link_that_kept_its_uri_action_is_given_it_back() {
    let source = named_from_everywhere();
    let (updated, warnings) = amend(&source, Edit::DeletePage { page: 3 }, None).expect("deleted");
    warned(
        &warnings,
        "1 link(s) to page 3 now perform that action again",
    );
    let after = read(&updated);
    let link = after.get(pdf_syntax::object::ObjectId {
        number: 7,
        generation: 0,
    });
    let link = link.as_dict().expect("the link is still an annotation");
    let action = after.get_key(link, "A");
    let action = action.as_dict().expect("an action");
    assert_eq!(
        after
            .get_key(action, "S")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"URI".to_vec()),
        "the action is the URI one /PA kept"
    );
    assert!(
        link.get("Dest").is_none(),
        "Table 176: /Dest is \"not permitted if an A entry is present\""
    );
    let untouched = after.get(pdf_syntax::object::ObjectId {
        number: 8,
        generation: 0,
    });
    assert!(
        untouched
            .as_dict()
            .is_some_and(|link| link.get("Dest").is_some()),
        "a link to a page that stays is not touched"
    );
}

/// A field whose every widget was on the deleted page is named; a field with a widget left on
/// another page is not (§12.7.4.1, `doc/questions/A1227`'s rule read the other way round).
#[test]
fn a_field_left_without_a_widget_is_named() {
    let (_, warnings) =
        amend(&named_from_everywhere(), Edit::DeletePage { page: 3 }, None).expect("deleted");
    let line = warned(&warnings, "§12.7.4.1");
    assert!(
        line.contains("1 form field(s)") && line.contains("\"Only\""),
        "{line}"
    );
    assert!(
        !line.contains("Both"),
        "Both keeps its widget on page 2: {line}"
    );
}

/// A replaced page is freed as a deleted one is, so its referrers are counted the same way.
#[test]
fn a_replaced_page_s_referrers_are_counted_too() {
    let (_, warnings) = amend(
        &named_from_everywhere(),
        Edit::ReplacePage { from: 1, page: 3 },
        Some(&one_page_showing("HERE")),
    )
    .expect("replaced");
    let line = warned(&warnings, "§12.3.2.2");
    assert!(line.contains("the catalog's /OpenAction"), "{line}");
    warned(&warnings, "\"Only\"");
}

/// ADR 8672: the tree an update rebuilds restates each page's range as the producer stated it.
/// `/S /r /St 4000` is past ADR 3967's bound on Roman numerals, which this reader spells in
/// decimal, and a page deleted from it must leave the others numbered `/S /r` from their own
/// values rather than frozen as `/P` text of this reader's spelling. A prefix is carried as `/P`.
#[test]
fn a_label_past_this_reader_s_bound_is_rebuilt_as_its_producer_stated_it() {
    let source = support::labelled_pages(3, "<< /S /r /St 4000 /P (p-) >>");
    let (updated, _) = amend(&source, Edit::DeletePage { page: 2 }, None).expect("deleted");
    assert_eq!(
        support::stated_label_ranges(&read(&updated)),
        vec![
            (Some(b"r".to_vec()), Some(4000), Some(b"p-".to_vec())),
            (Some(b"r".to_vec()), Some(4002), Some(b"p-".to_vec())),
        ],
    );
}

/// A carried page's named destination is said to resolve among this document's names, from the
/// catalog's `/Dests` dictionary as well as from `/Names`.
///
/// ISO 32000-2 §12.3.2.4 defines names for destinations in the catalog's `/Dests` dictionary (PDF
/// 1.1) and, "alternatively", in the `/Dests` name tree of its `/Names` dictionary (PDF 1.2). An
/// in-place insertion carries neither, so the incoming page's link `/Dest /intro`
/// is looked up in the holder, whose own `/intro` names its own page 1. Both homes are the same
/// namespace, so the warning names the dictionary the incoming document used.
#[test]
fn a_carried_link_s_name_is_said_to_resolve_among_this_document_s_names() {
    let holder = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /intro [3 0 R /Fit] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
    ]);
    let incoming = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /Dests << /intro [3 0 R /Fit] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Dest /intro >>",
    ]);
    let (_, warnings) = amend(
        &holder,
        Edit::InsertPages { from: 1, at: 2 },
        Some(&incoming),
    )
    .expect("inserted");
    let line = warned(&warnings, "states /Dests");
    assert!(
        line.contains("§12.3.2.4") && line.contains("resolved among this document's names"),
        "{line}"
    );
}

/// A page that states only `medium` and `entries`, under a tree node that states nothing more.
fn one_page_stating(medium: &str, entries: &str) -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &format!("<< /Type /Page /Parent 2 0 R {medium} {entries} >>"),
    ])
}

/// One page stating a medium of its own, under a root node that states every one of §7.7.3.4's
/// four entries for the pages below it.
fn under_a_node_stating_everything() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /Rotate 90 /CropBox [0 0 100 100] \
         /MediaBox [0 0 300 300] /Resources << /Font << /F1 4 0 R >> >> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ])
}

/// The edits that put the pages of a second document into the first one's tree, at page 1.
fn carrying() -> [Edit; 2] {
    [
        Edit::InsertPages { from: 1, at: 1 },
        Edit::ReplacePage { from: 1, page: 1 },
    ]
}

/// ISO 32000-2 §7.7.3.4: "If the attribute is optional and no inherited value is specified, the
/// default value shall be used." The incoming tree states no `/Rotate` and no `/CropBox`, so the
/// page is upright and cropped to its medium by Table 31's two defaults, and it is the same page in
/// a tree whose root states both.
#[test]
fn a_carried_page_keeps_the_defaults_its_own_tree_left_it() {
    let holder = under_a_node_stating_everything();
    let incoming = one_page_stating("/MediaBox [0 0 200 200]", "/Resources << >>");
    for edit in carrying() {
        let (updated, _) = amend(&holder, edit.clone(), Some(&incoming)).expect("carried");
        appended(&holder, &updated);
        let after = read(&updated);
        let page = Pages::new(&after).get(0).expect("the carried page");
        assert_eq!(page.rotate, 0, "{edit:?}");
        assert_eq!(page.crop_box, [0.0, 0.0, 200.0, 200.0], "{edit:?}");
    }
}

/// The two required entries in the same place. Table 31: "If the page requires no resources, the
/// value of this entry shall be an empty dictionary." A page read with none in its own document
/// has none in another, rather than names that find the other document's fonts; and a page whose
/// tree states no medium stays on the sheet this reader shows such a page on.
#[test]
fn a_carried_page_takes_no_medium_and_no_resources_from_the_tree_it_joins() {
    let holder = under_a_node_stating_everything();
    let incoming = one_page_stating("", "");
    for edit in carrying() {
        let (updated, _) = amend(&holder, edit.clone(), Some(&incoming)).expect("carried");
        let after = read(&updated);
        let page = Pages::new(&after).get(0).expect("the carried page");
        assert!(page.resources.is_empty(), "{edit:?}: {:?}", page.resources);
        assert_eq!(
            page.media_box,
            pdf_model::page::Page::DEFAULT_MEDIA_BOX,
            "{edit:?}"
        );
        assert_eq!(page.crop_box, page.media_box, "{edit:?}");
    }
}

/// A tree that states none of the four, or states the default itself, contradicts nothing: the
/// carried page is written as its producer stated it.
#[test]
fn a_default_nothing_contradicts_is_left_unstated() {
    let incoming = one_page_stating("/MediaBox [0 0 200 200]", "/Resources << >>");
    for node in ["", "/Rotate 0"] {
        let holder = file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            &format!("<< /Type /Pages /Kids [3 0 R] /Count 1 {node} >>"),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> >>",
        ]);
        for edit in carrying() {
            let (updated, _) = amend(&holder, edit.clone(), Some(&incoming)).expect("carried");
            let after = read(&updated);
            let page = Pages::new(&after).get(0).expect("the carried page");
            assert!(page.dict.get("Rotate").is_none(), "{node} {edit:?}");
            assert!(page.dict.get("CropBox").is_none(), "{node} {edit:?}");
        }
    }
}

/// §7.3.7 reads an entry whose value is null as absent, so a page naming an object nobody defined
/// for its `/Rotate` is turned by its ancestor's, and stays turned when it is carried.
#[test]
fn a_null_entry_on_a_carried_page_is_answered_by_its_own_ancestor() {
    let holder = one_page_stating("/MediaBox [0 0 300 300]", "/Resources << >>");
    let incoming = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /Rotate 270 /CropBox [10 10 90 90] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Rotate 9 0 R \
         /CropBox [0 0 0 0] >>",
    ]);
    let before = read(&incoming);
    let shown = Pages::new(&before).get(0).expect("a page");
    assert_eq!(
        (shown.rotate, shown.crop_box),
        (270, [10.0, 10.0, 90.0, 90.0])
    );
    for edit in carrying() {
        let (updated, _) = amend(&holder, edit.clone(), Some(&incoming)).expect("carried");
        let after = read(&updated);
        let page = Pages::new(&after).get(0).expect("the carried page");
        assert_eq!(page.rotate, shown.rotate, "{edit:?}");
        assert_eq!(page.crop_box, shown.crop_box, "{edit:?}");
    }
}

/// A tree node's `/Rotate 90.0` is the integer it spells (ADR 9716), so the page under it is shown
/// turned and is turned in the document that takes it, by §7.7.3.4's inheritance.
#[test]
fn a_rotation_a_node_writes_as_a_real_goes_with_the_page() {
    let holder = one_page_stating("/MediaBox [0 0 300 300]", "/Resources << >>");
    let incoming = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /Rotate 90.0 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>",
    ]);
    let before = read(&incoming);
    assert_eq!(Pages::new(&before).get(0).expect("a page").rotate, 90);
    for edit in carrying() {
        let (updated, _) = amend(&holder, edit.clone(), Some(&incoming)).expect("carried");
        let after = read(&updated);
        let page = Pages::new(&after).get(0).expect("the carried page");
        assert_eq!(page.rotate, 90, "{edit:?}");
    }
}

/// Two pages under a §12.8.2.2 certification whose Table 257 `/P` is `level`.
fn certified(level: u8) -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 5 0 R >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>",
        &format!(
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 10 20 10] /Contents <00112233> \
             /Reference [<< /Type /SigRef /TransformMethod /DocMDP \
             /TransformParams << /Type /TransformParams /P {level} /V /1.2 >> >>] >>"
        ),
    ])
}

/// The three edits that change which pages a document has.
fn page_edits() -> [Edit; 3] {
    [
        Edit::DeletePage { page: 2 },
        Edit::InsertPages { from: 1, at: 1 },
        Edit::ReplacePage { from: 1, page: 1 },
    ]
}

/// ISO 32000-2 §12.8.2.2's Table 257: at level 1 "[n]o changes to the document shall be
/// permitted", and levels 2 and 3 list form filling, page templates, signing and annotations,
/// "other changes shall invalidate the signature". Pages taken out of the certified document and
/// put into it are such changes at every level, as an entry of its information dictionary is.
#[test]
fn a_certified_document_s_pages_are_asked_about_before_they_change() {
    let incoming = one_page_stating("/MediaBox [0 0 200 200]", "/Resources << >>");
    for level in 1..=3 {
        let source = certified(level);
        for edit in page_edits() {
            let refused = amend_at(Level::On, &source, edit.clone(), Some(&incoming))
                .expect_err("the document's word stands");
            assert!(
                matches!(&refused, Refusal::Restricted { reasons, .. }
                    if reasons.contains("§12.8.2.2")),
                "/P {level}, {edit:?}: {refused:?}"
            );
            let unanswered = amend_at(Level::Ask, &source, edit.clone(), Some(&incoming))
                .expect_err("nobody is there to ask");
            assert!(
                matches!(unanswered, Refusal::Unanswered { .. }),
                "/P {level}, {edit:?}: {unanswered:?}"
            );
            let (_, warnings) = amend_at(Level::Warn, &source, edit.clone(), Some(&incoming))
                .expect("a warning lets it through");
            assert!(
                warnings.iter().any(|said| said.contains("§12.8.2.2")),
                "/P {level}, {edit:?}: {warnings:?}"
            );
            amend_at(Level::Off, &source, edit, Some(&incoming)).expect("the reader's own");
        }
    }
}

/// The certification is about changes to the document that carries it. A page taken *out of* a
/// certified document into another leaves the signed bytes where they were, so nothing is asked.
#[test]
fn a_certified_document_s_pages_may_be_put_into_another() {
    let holder = one_page_stating("/MediaBox [0 0 200 200]", "/Resources << >>");
    for edit in carrying() {
        let carried = amend_at(Level::On, &holder, edit.clone(), Some(&certified(1)));
        assert!(carried.is_ok(), "{edit:?}: {:?}", carried.err());
    }
}

/// Three pages of which the first two are one object, listed twice in one `/Kids`.
///
/// ISO 32000-2 §7.7.3.3 forbids the file ("A page tree shall not contain multiple indirect
/// references to the same page object."), and the reader shows a page for each reference, so an edit
/// of the second is an edit of the second reference (ADR 9917).
fn listed_twice() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 3 0 R 4 0 R] /Count 3 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R \
         /Resources << /Font << /F1 7 0 R >> >> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 6 0 R \
         /Resources << /Font << /F1 7 0 R >> >> >>",
        "<< /Length 40 >>\nstream\nBT /F1 12 Tf 20 100 Td (TWICE) Tj ET     \nendstream",
        "<< /Length 40 >>\nstream\nBT /F1 12 Tf 20 100 Td (ONCE) Tj ET      \nendstream",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ])
}

/// Review 3254, C02: an edit of one of two listings of a page leaves the other.
#[test]
fn an_edit_of_a_page_listed_twice_is_of_one_listing() {
    let source = listed_twice();
    assert_eq!(every_text(&source), ["TWICE", "TWICE", "ONCE"]);
    for page in [1, 2] {
        let (updated, warnings) = amend(&source, Edit::DeletePage { page }, None).expect("deleted");
        appended(&source, &updated);
        assert_eq!(every_text(&updated), ["TWICE", "ONCE"], "page {page}");
        assert!(
            warnings
                .iter()
                .any(|detail| detail.contains("more than once")),
            "{warnings:?}"
        );
    }
    let new = one_page_showing("NEW");
    for (edit, expected) in [
        (
            Edit::InsertPages { from: 1, at: 2 },
            ["TWICE", "NEW", "TWICE", "ONCE"].as_slice(),
        ),
        (
            Edit::InsertPages { from: 1, at: 1 },
            &["NEW", "TWICE", "TWICE", "ONCE"],
        ),
        (
            Edit::ReplacePage { from: 1, page: 2 },
            &["TWICE", "NEW", "ONCE"],
        ),
        (
            Edit::ReplacePage { from: 1, page: 1 },
            &["NEW", "TWICE", "ONCE"],
        ),
    ] {
        let shown = format!("{edit:?}");
        let (updated, _) = amend(&source, edit, Some(&new)).expect("edited");
        assert_eq!(every_text(&updated), expected, "{shown}");
    }
}

/// A page object two nodes of the tree hold names one of them as its `/Parent`, which says of one
/// of the two pages only what an edit of it changes: the edit is refused by name (ADR 9917).
#[test]
fn an_edit_of_a_page_two_nodes_list_is_refused() {
    let source = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Pages /Parent 2 0 R /Kids [5 0 R] /Count 1 >>",
        "<< /Type /Pages /Parent 2 0 R /Kids [5 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 200 200] >>",
    ]);
    let new = one_page_showing("NEW");
    for (edit, also) in [
        (Edit::DeletePage { page: 2 }, None),
        (Edit::InsertPages { from: 1, at: 2 }, Some(new.as_slice())),
        (Edit::ReplacePage { from: 1, page: 2 }, Some(&new)),
    ] {
        let shown = format!("{edit:?}");
        let refused = amend(&source, edit, also);
        assert!(
            matches!(&refused, Err(Refusal::Assembly(why)) if why.contains("lists at more places")),
            "{shown}: {:?}",
            refused.map(|(written, _)| written.len())
        );
    }
}

/// A file of `objects`, numbered from 1, the first its catalogue.
fn assembled(objects: &[&str]) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
    }
    let xref = bytes.len();
    let size = objects.len() + 1;
    bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    bytes
}

/// **A page nobody chose does not come in through a link.** An inserted page's annotation may name
/// a page its own file's tree no longer lists, and that page names its `/Parent`: what the update
/// holds is the pages inserted and what they draw, and the report says which page's link went.
#[test]
fn a_link_to_a_page_left_out_brings_neither_the_page_nor_its_tree() {
    let page = "/Type /Page /Parent 2 0 R /MediaBox [0 0 90 90]";
    let holder = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &format!("<< {page} >>"),
    ]);
    let first = format!("<< {page} >>");
    let second = format!(
        "<< {page} /Annots [6 0 R 7 0 R 8 0 R 9 0 R \
         << /Type /Annot /Subtype /Link /Rect [1 1 9 9] /Dest [5 0 R /Fit] >>] >>"
    );
    let unlisted = format!("<< {page} /LeftOut true >>");
    let incoming = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        &first,
        &second,
        &unlisted,
        // Two links to the page left out, one naming it through a reference to it.
        "<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /Dest [10 0 R /Fit] >>",
        "<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /A 11 0 R >>",
        // One to a page carried, through a reference, and one whose /P is the page left out.
        "<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /Dest [12 0 R /Fit] >>",
        "<< /Type /Annot /Subtype /Square /Rect [1 1 9 9] /P 5 0 R >>",
        "5 0 R",
        "<< /S /GoTo /D [5 0 R /Fit] >>",
        "3 0 R",
    ]);
    let (updated, warnings) = amend(
        &holder,
        Edit::InsertPages { from: 1, at: 2 },
        Some(&incoming),
    )
    .expect("inserted");
    let after = read(&updated);
    let added = &updated[holder.len()..];
    let count = |needle: &[u8]| {
        added
            .windows(needle.len())
            .filter(|at| *at == needle)
            .count()
    };
    assert_eq!(count(b"LeftOut"), 0, "the page nobody chose is in the file");
    assert_eq!(count(b"/Pages"), 1, "only this document's own node");
    assert_eq!(count(b"/GoTo"), 0, "nor the action that went there");
    assert_eq!(Pages::new(&after).len(), 3);

    let pages = Pages::new(&after);
    let inserted = pages
        .get(1)
        .and_then(|page| page.id)
        .expect("the first carried");
    let annotations = pdf_model::page_annots(&after, &pages.get(2).expect("the second").dict);
    let read: Vec<_> = annotations
        .as_array()
        .expect("its annotations")
        .iter()
        .map(|entry| {
            after
                .resolve(entry)
                .as_dict()
                .cloned()
                .expect("a dictionary")
        })
        .collect();
    let states = |at: usize, key: &str| read[at].get(key).is_some();
    assert!(!states(0, "Dest") && !states(1, "A") && !states(4, "Dest"));
    let kept = after.get_key(&read[2], "Dest");
    assert_eq!(
        kept.as_array().and_then(|dest| dest[0].as_reference()),
        Some(inserted)
    );
    let said = |part: &str| warnings.iter().any(|warning| warning.contains(part));
    assert!(said("3 link(s) on page 2 of source 1"), "{warnings:?}");
    assert!(said("1 other reference(s)"), "{warnings:?}");
}

/// **An action is said to go by its `/D` only where that names a page that came** (Table 202, which
/// ranks `/SD` above `/D` and does not say that they name one place): one that `/Next` or `/AA`
/// reaches, and whose `/D` names a page the tree does not list, goes nowhere.
#[test]
fn an_action_that_lost_both_its_places_is_said_to_go_nowhere() {
    let page = "/Type /Page /Parent 2 0 R /MediaBox [0 0 90 90]";
    let of = |role: &str, extra: &str| {
        assembled(&[
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 4 0 R /MarkInfo << /Marked true >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            &format!("<< {page} {extra} >>"),
            &format!("<< /Type /StructTreeRoot /K 5 0 R /RoleMap << /Mine {role} >> >>"),
            "<< /Type /StructElem /S /Mine /P 4 0 R /Pg 3 0 R >>",
            &format!("<< {page} >>"),
        ])
    };
    let there = "/S /GoTo /D [3 0 R /Fit] /SD [5 0 R /Fit]";
    let nowhere = "/S /GoTo /D [6 0 R /Fit] /SD [5 0 R /Fit]";
    let annotation = "/Type /Annot /Subtype /Link /Rect [1 1 9 9]";
    for entries in [
        format!("/A << {there} /Next << {nowhere} >> >>"),
        format!("/A << {there} >> /AA << /E << {nowhere} >> >>"),
    ] {
        let incoming = of("/H1", &format!("/Annots [<< {annotation} {entries} >>]"));
        let edit = Edit::InsertPages { from: 1, at: 2 };
        let (_, warnings) = amend(&of("/P", ""), edit, Some(&incoming)).expect("inserted");
        let said = |part: &str| warnings.iter().filter(|said| said.contains(part)).count();
        assert_eq!(
            said("1 go-to action(s) on page 1 of source 1 named"),
            1,
            "{warnings:?}"
        );
        assert_eq!(
            said("1 go-to action(s) on page 1 of source 1 go nowhere"),
            1,
            "{warnings:?}"
        );
    }
}

/// **A structure destination does not bring another file's structure tree in** (ISO 32000-2
/// §12.6.4.2, Table 202). The two trees here cannot be made one, their `/RoleMap`s stating one role
/// two ways, so the incoming one is not carried, and a link that names an element of it goes by its
/// `/D` alone, whether the element states its `/Type` or not.
#[test]
fn a_structure_destination_does_not_bring_the_tree_in() {
    let page = "/Type /Page /Parent 2 0 R /MediaBox [0 0 90 90]";
    let tagged = |role: &str, element: &str, extra: &str| {
        assembled(&[
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 4 0 R /MarkInfo << /Marked true >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            &format!("<< {page} {extra} >>"),
            &format!("<< /Type /StructTreeRoot /K 5 0 R /RoleMap << /Mine {role} >> >>"),
            &format!("<< {element} /S /Mine /P 4 0 R /Pg 3 0 R /T (LEFTBEHIND) >>"),
            "<< /S /GoTo /D [3 0 R /Fit] /SD [5 0 R /Fit] /Next << /S /GoTo /D [3 0 R /FitB] /SD \
             [5 0 R /FitB] >> >>",
        ])
    };
    let holder = tagged("/P", "/Type /StructElem", "");
    for element in ["/Type /StructElem", ""] {
        let incoming = tagged(
            "/H1",
            element,
            "/Annots [<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /A 6 0 R >>]",
        );
        let (updated, warnings) = amend(
            &holder,
            Edit::InsertPages { from: 1, at: 2 },
            Some(&incoming),
        )
        .expect("inserted");
        let added = &updated[holder.len()..];
        let count = |needle: &[u8]| {
            added
                .windows(needle.len())
                .filter(|at| *at == needle)
                .count()
        };
        assert_eq!(count(b"LEFTBEHIND"), 0, "an element came in: {warnings:?}");
        assert_eq!(count(b"/SD"), 0, "{warnings:?}");
        assert_eq!(count(b"/GoTo"), 2, "the action and its /Next are kept");
        let after = read(&updated);
        let inserted = Pages::new(&after).get(1).expect("the page inserted");
        let annotations = pdf_model::page_annots(&after, &inserted.dict);
        let link = after.resolve(&annotations.as_array().expect("its link")[0]);
        let action = after.get_key(link.as_dict().expect("a dictionary"), "A");
        let place = after.get_key(action.as_dict().expect("an action"), "D");
        assert_eq!(
            place.as_array().and_then(|place| place[0].as_reference()),
            inserted.id,
            "{element}"
        );
        assert!(
            warnings
                .iter()
                .any(|said| said.contains("2 go-to action(s) on page 1 of source 1")),
            "{warnings:?}"
        );
    }
}
