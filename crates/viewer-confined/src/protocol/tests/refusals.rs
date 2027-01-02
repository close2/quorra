//! What the decoders refuse, by name, and that no corruption makes one panic.

use super::*;

/// A §7.11.6 value Table 47 does not describe is refused, and the refusal names the answer.
#[test]
fn a_collection_value_outside_table_47_is_refused_by_name() {
    use pdf_model::collection::{Collection, Folder, Item, Value};

    let mut values = std::collections::BTreeMap::new();
    values.insert(
        "odd".to_owned(),
        Value {
            // An array is not the text string, date string or number Table 47 describes.
            data: pdf_syntax::Object::Array(vec![pdf_syntax::Object::Integer(1)].into()),
            prefix: None,
        },
    );
    let collection = Collection {
        folders: Some(Folder {
            id: 0,
            name: "root".to_owned(),
            description: None,
            item: Item { values },
            has_thumbnail: false,
            children: Vec::new(),
        }),
        ..Collection::default()
    };
    let refused = encode_answer(
        &Answer::Collection {
            collection,
            initial: pdf_model::collection::Initial::Container,
            order: Vec::new(),
        },
        &Marks::default(),
    )
    .unwrap_err();
    assert_eq!(refused.message, "Answer::Collection");
}

/// A tree that nests past what this reader follows is a refusal, not a deep recursion.
///
/// Written by hand rather than by encoding a deep outline, because `pdf_model::outline` will
/// not build one — which is the point: these bytes cannot have come from that reader, and the
/// bound is on the *message*.
#[test]
fn a_tree_nested_past_the_bound_is_refused_rather_than_followed() {
    let mut bytes = vec![answer_kind::LAYERS];
    // One layer collection inside another, over and over: a count of one, the collection
    // discriminant, no label, and no runs of language.
    bytes.extend_from_slice(&1u64.to_be_bytes());
    for _ in 0..(panels::MAX_TREE_DEPTH + 2) {
        bytes.push(1);
        bytes.push(0);
        bytes.extend_from_slice(&0u64.to_be_bytes());
        bytes.extend_from_slice(&1u64.to_be_bytes());
    }
    let error = decode_answer(&bytes).unwrap_err();
    assert!(
        matches!(error, ProtocolError::TooDeep { .. }),
        "a tree past the bound is refused: {error}"
    );
}

/// A structure tree whose parent links do not point backwards is refused.
///
/// A host walking the answer follows `parent` upwards; a node naming itself, or naming one it
/// has not read yet, is a loop rather than a tree — and the confined side produces the answer
/// parent-first, so a single comparison is the whole check.
#[test]
fn a_structure_node_whose_parent_is_not_behind_it_is_refused() {
    let mut bytes = vec![answer_kind::ACCESSIBILITY];
    // One page on the screen, which is page one: the answer has been a list of pages since
    // Table 29's arrangements were obeyed, and the check below is inside one of its entries.
    bytes.extend_from_slice(&1u64.to_be_bytes());
    bytes.extend_from_slice(&0u64.to_be_bytes());
    bytes.extend_from_slice(&1u64.to_be_bytes());
    bytes.push(1);
    bytes.extend_from_slice(&0u64.to_be_bytes());
    let error = decode_answer(&bytes).unwrap_err();
    assert!(
        matches!(error, ProtocolError::Unrecognised { .. }),
        "a node that is its own parent is refused: {error}"
    );
}

/// What each of the eleven costs to cross, on a document that has one of each.
///
/// A measurement rather than a threshold, and it prints rather than asserts for a reason: the
/// numbers are a property of the *document*, so a bound written here would be a bound on
/// whichever file this test happens to open. What it does assert is the thing a number cannot
/// say — that each of them round trips on real content.
///
/// Run it with `cargo test -p viewer-confined --lib -- --nocapture panels`.
#[test]
fn what_each_panel_costs_to_cross() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in [
        "doc/PDF20_AN002-AF.pdf",
        "doc/PDF-Declarations.pdf",
        "doc/ISO_32000-2_sponsored_EC3.pdf",
    ] {
        let Ok(bytes) = std::fs::read(root.join(name)) else {
            panic!("{name} is committed");
        };
        let mut viewer = viewer_core::Viewer::new(900, 1200, 1.0);
        for _ in viewer.handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        }) {}

        println!("{name}");
        for (label, query) in [
            ("outline", Query::Outline),
            ("layers", Query::Layers),
            ("hidden annotations", Query::HiddenAnnotations),
            ("attachments", Query::Attachments),
            ("external files", Query::ExternalFiles),
            ("collection", Query::Collection),
            ("articles", Query::Articles),
            ("thumbnail", Query::Thumbnail(0)),
            ("properties", Query::Properties),
            ("opening", Query::Opening),
            ("preferences", Query::Preferences),
            ("popups", Query::Popups),
            ("fields", Query::Fields),
            ("structure", Query::AccessibilityTree),
        ] {
            let answer = viewer.query(query);
            let at = std::time::Instant::now();
            let encoded = encode_answer(&answer, &Marks::default()).expect("this answer crosses");
            let encoded_in = at.elapsed();
            let at = std::time::Instant::now();
            let read = decode_answer(&encoded).expect("what was written reads back");
            println!(
                "  {label:12} {:>9} bytes  encode {:>7.3} ms  decode {:>7.3} ms  {}",
                encoded.len(),
                encoded_in.as_secs_f64() * 1e3,
                at.elapsed().as_secs_f64() * 1e3,
                if matches!(read, Reply::None) {
                    "(nothing to answer with)"
                } else {
                    ""
                }
            );
        }
    }
}

#[test]
fn a_truncated_message_is_a_refusal_that_says_where() {
    let encoded = encode_command(&Command::Resize {
        width: 800,
        height: 1000,
        scale: 1.0,
    })
    .unwrap();
    let short = &encoded[..encoded.len() - 1];
    let error = decode_command(short).unwrap_err();
    assert!(
        matches!(error, ProtocolError::Truncated { what } if what == "a display scale"),
        "{error}"
    );
}

#[test]
fn a_discriminant_this_build_does_not_define_is_refused() {
    let error = decode_command(&[200]).unwrap_err();
    assert!(
        matches!(
            error,
            ProtocolError::Unrecognised {
                what: "a command",
                value: 200
            }
        ),
        "{error}"
    );
}

/// A length is a claim, and a claim from the other side of the pipe is checked.
///
/// The shape of a message from a worker that has been subverted: it says the string is four
/// gigabytes long and sends none of it. Allocating from that number is the failure.
#[test]
fn a_length_larger_than_the_message_is_refused_before_anything_is_allocated() {
    let mut bytes = vec![command_kind::EXTRACT];
    bytes.extend_from_slice(&(1u64 << 32).to_be_bytes());
    let error = decode_command(&bytes).unwrap_err();
    assert!(matches!(error, ProtocolError::Overlong { .. }), "{error}");
}

/// A save's number takes the bytes it needs (ADR 10618): one for the saves a person makes, ten for the
/// greatest number there is, and what was written is what is read.
#[test]
fn a_save_number_takes_the_bytes_it_needs() {
    let written = |number: u64| Command::Written {
        document: DocumentId(1),
        save: viewer_core::SaveNumber::new(number),
    };
    let none = encode_command(&Command::OnDisk {
        document: DocumentId(1),
    })
    .unwrap()
    .len();
    for (number, bytes) in [
        (0, 1),
        (1, 1),
        (127, 1),
        (128, 2),
        (16_383, 2),
        (16_384, 3),
        (u64::from(u32::MAX), 5),
        (u64::MAX, 10),
    ] {
        let encoded = encode_command(&written(number)).unwrap();
        assert_eq!(encoded.len(), none + bytes, "{number}");
        let read = decode_command(&encoded).unwrap();
        assert!(
            matches!(read, Command::Written { save, .. } if save == viewer_core::SaveNumber::new(number)),
            "{number}: {read:?}"
        );
    }
}

/// A number is written one way: one longer than it need be, past what a number holds, or that never
/// ends is refused, and the refusal names the save's number.
#[test]
fn a_save_number_written_too_long_is_refused_by_name() {
    let mut start = encode_command(&Command::Written {
        document: DocumentId(1),
        save: viewer_core::SaveNumber::new(0),
    })
    .unwrap();
    assert_eq!(start.pop(), Some(0), "the number is the last field");
    let mut past = vec![0xFF; 9];
    past.push(0x02);
    for number in [
        vec![0x80, 0x00],
        vec![0x81, 0x80, 0x00],
        past,
        vec![0x80; 64],
    ] {
        let mut hostile = start.clone();
        hostile.extend_from_slice(&number);
        let error = decode_command(&hostile).unwrap_err();
        assert!(
            matches!(
                error,
                ProtocolError::Unbuildable {
                    what: "a save's number",
                    ..
                }
            ),
            "{number:x?}: {error}"
        );
    }
    start.push(0x80);
    assert!(matches!(
        decode_command(&start).unwrap_err(),
        ProtocolError::Truncated {
            what: "a save's number"
        }
    ));
}

#[test]
fn bytes_left_over_are_a_refusal_rather_than_a_silence() {
    let mut encoded = encode_command(&Command::Save).unwrap();
    encoded.push(0);
    let error = decode_command(&encoded).unwrap_err();
    assert!(
        matches!(error, ProtocolError::Trailing { left: 1, .. }),
        "{error}"
    );
}

/// A frame's length field is three bytes shorter than the message it heads on purpose.
/// Every truncation and every single-byte change of a valid message, decoded.
///
/// **The confined side is the untrusted side of this boundary**, so its messages are a parser
/// over hostile input in the same sense a content stream is — and this project's rule is that
/// a parser is fuzzed. This is the deterministic half of that: every prefix of a valid
/// message and every one-byte change to it, which is where a length that is a claim, a
/// discriminant this build does not define and a `usize` that does not fit all live. The
/// requirement is not that any particular one is refused; it is that **none of them panics**,
/// because a panic here is the confined process reaching into the host.
#[test]
fn no_truncation_or_flip_of_a_message_makes_a_decoder_panic() {
    let messages = [
        encode_command(&Command::Open {
            id: DocumentId(3),
            bytes: b"%PDF-2.0\n1 0 obj".to_vec().into(),
            password: Some("p".to_owned().into()),
            fragment: None,
        })
        .unwrap(),
        encode_command(&Command::Edit(Edit::Markup {
            kind: Markup::Highlight,
            colour: [1.0, 1.0, 0.0],
        }))
        .unwrap(),
        encode_events(&[
            Event::Opened {
                document: DocumentId(3),
                pages: 5,
            },
            Event::Reported {
                document: DocumentId(3),
                page: Some(0),
                notes: vec!["a note".to_owned()],
            },
        ])
        .unwrap(),
        encode_answer(
            &Answer::Selected(viewer_core::Selected {
                text: std::borrow::Cow::Borrowed("selected"),
                quads: vec![[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]],
            }),
            &Marks::default(),
        )
        .unwrap(),
        encode_query(Query::Find("needle")).unwrap(),
    ];

    for message in &messages {
        for cut in 0..=message.len() {
            let Some(prefix) = message.get(..cut) else {
                continue;
            };
            let _ = decode_command(prefix);
            let _ = decode_events(prefix);
            let _ = decode_answer(prefix);
            let _ = decode_query(prefix);
        }
        for at in 0..message.len() {
            for value in [0x00u8, 0x01, 0x7F, 0x80, 0xFF] {
                let mut changed = message.clone();
                if let Some(byte) = changed.get_mut(at) {
                    *byte = value;
                }
                let _ = decode_command(&changed);
                let _ = decode_events(&changed);
                let _ = decode_answer(&changed);
                let _ = decode_query(&changed);
            }
        }
    }
}

#[test]
fn a_frame_header_names_its_kind_and_length() {
    let framed = frame(FRAME_COMMAND, b"payload");
    let header: [u8; FRAME_HEADER_LEN] = framed[..FRAME_HEADER_LEN].try_into().unwrap();
    assert_eq!(parse_frame_header(header), Some((FRAME_COMMAND, 7)));
    assert_eq!(parse_frame_header([200, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    // A length past `MAX_MESSAGE` is refused at the header, before a buffer is sized from it.
    let mut absurd = [0u8; FRAME_HEADER_LEN];
    absurd[0] = FRAME_EVENTS;
    absurd[1..].copy_from_slice(&(confined_transport::frame::MAX_MESSAGE + 1).to_be_bytes());
    assert_eq!(parse_frame_header(absurd), None);
}

/// A string field that is not UTF-8 is refused with where the decoder stopped, and a generation
/// number past a `u16` with the value the message stated.
#[test]
fn a_refused_field_carries_what_the_message_stated() {
    let mut writer = Writer::new();
    writer.bytes(b"a\xFFb");
    let bytes = writer.finish();
    match Reader::new(&bytes).string("a title") {
        Err(ProtocolError::NotText { what, cause }) => {
            assert_eq!(what, "a title");
            assert_eq!(cause.valid_up_to(), 1);
        }
        other => panic!("expected NotText, read {other:?}"),
    }
    let mut writer = Writer::new();
    writer.u32(7).u32(70_000);
    let bytes = writer.finish();
    assert_eq!(
        Reader::new(&bytes).object("an object"),
        Err(ProtocolError::Unrecognised {
            what: "a generation number",
            value: 70_000,
        })
    );
}

/// A page whose marks do not cross says which of the display list's refusals stopped it.
#[test]
fn an_uncarried_list_names_the_display_lists_refusal() {
    let refused = Uncarried {
        message: "Answer::PrintPage",
        reason: "the page's marks are a list this format does not carry",
        cause: Some(display_list::Uncodable::TransferChannel),
    };
    let sentence = refused.to_string();
    assert!(sentence.contains("transfer channel"), "{sentence}");
}

/// **A page count no document can have is refused where it is read** (ADR 9570): one would
/// size a list to `usize::MAX` in the window, which ends it, and one would drive a loop of that
/// length. The most a document is read as having crosses.
#[test]
fn a_page_count_past_any_document_s_is_refused() {
    let document = DocumentId(1);
    let counting = |pages: usize| {
        [
            Event::Opened { document, pages },
            Event::PageChanged {
                document,
                index: 0,
                label: None,
                of: pages,
                section: None,
            },
            Event::Printing {
                document,
                pages,
                fidelity: viewer_core::Fidelity::Faithful,
                scaling_held: false,
            },
        ]
    };
    let most = pdf_model::page::MOST_PAGES;
    for claimed in [most.saturating_add(1), usize::MAX] {
        for event in counting(claimed) {
            let bytes = encode_events(std::slice::from_ref(&event)).expect("it is written");
            assert!(
                matches!(
                    decode_events(&bytes),
                    Err(ProtocolError::Impossible { claimed: read, .. }) if read == claimed
                ),
                "{event:?}"
            );
        }
        let reply =
            encode_answer(&Answer::Count(claimed), &Marks::default()).expect("it is written");
        assert!(matches!(
            decode_answer(&reply),
            Err(ProtocolError::Impossible { .. })
        ));
    }
    for event in counting(most) {
        let bytes = encode_events(std::slice::from_ref(&event)).expect("it is written");
        assert!(decode_events(&bytes).is_ok(), "{event:?}");
    }
}

/// Review 3208's B06. A page's elements, and its annotations beside them, are held to the number
/// and the depth `viewer_core` answers with, on the side that builds a tree out of them: past them
/// two of that tree's nodes would have one identifier.
#[test]
fn a_structure_past_what_the_core_answers_with_is_refused() {
    use viewer_core::{AccessibilityNode, PageStructure, StructureCut, Tagging};

    let crosses = |nodes: Vec<AccessibilityNode>, widgets: Vec<AccessibilityNode>| {
        let page = PageStructure {
            page: 0,
            nodes,
            widgets,
            tagging: Tagging::Reached,
            drawn: None,
            cut: StructureCut::default(),
        };
        let encoded = encode_answer(&Answer::Accessibility(vec![page]), &Marks::default())
            .expect("this answer crosses");
        decode_answer(&encoded)
    };
    let flat = |count: usize| vec![panel_answers::a_node(None); count];
    let chain = |levels: usize| -> Vec<AccessibilityNode> {
        (0..levels)
            .map(|at| panel_answers::a_node(at.checked_sub(1)))
            .collect()
    };
    let most = StructureCut::NODES;
    assert!(crosses(flat(most), flat(most)).is_ok());
    for (nodes, widgets) in [(flat(most + 1), flat(0)), (flat(0), flat(most + 1))] {
        let refused = crosses(nodes, widgets).unwrap_err();
        assert!(
            matches!(refused, ProtocolError::Impossible { claimed, .. } if claimed == most + 1),
            "{refused}"
        );
    }
    // The deepest element the core walks to, with one of its several widgets below it.
    assert!(crosses(chain(StructureCut::DEPTH + 1), flat(0)).is_ok());
    let refused = crosses(chain(StructureCut::DEPTH + 2), flat(0)).unwrap_err();
    assert!(
        matches!(refused, ProtocolError::TooDeep { .. }),
        "{refused}"
    );
}

/// What a message's lists take in memory is bounded over the whole message, however it is divided:
/// a string of no bytes is eight on the wire and three times that here, and an event is a message
/// inside the message.
#[test]
fn the_lists_of_one_message_share_one_bound() {
    let string = size_of::<String>();
    let half = MOST_LISTED / string / 2 + 1;
    let mut bytes = Vec::new();
    for _ in 0..2 {
        bytes.extend_from_slice(&(half as u64).to_be_bytes());
        bytes.resize(bytes.len() + half * 8, 0);
    }
    let mut reader = Reader::new(&bytes);
    assert_eq!(reader.strings("half").expect("half fits").len(), half);
    let refused = reader.strings("the other half").unwrap_err();
    assert!(
        matches!(refused, ProtocolError::TooMuch { .. }),
        "{refused}"
    );

    let (first, second) = bytes.split_at(bytes.len() / 2);
    let mut reader = Reader::new(&[]);
    let read = |reader: &mut Reader<'_>| reader.strings("half").map(|read| read.len());
    assert_eq!(reader.inside(first, read), Ok(half));
    assert!(reader.inside(second, read).is_err());
}

/// A list whose elements are `least` bytes on the wire, all zero, one past what `most` holds of
/// `here` bytes each: its count and its bytes.
fn one_too_many(most: usize, here: usize, least: usize) -> Vec<u8> {
    let count = most.div_euclid(here).saturating_add(1);
    let mut bytes = (count as u64).to_be_bytes().to_vec();
    bytes.resize(bytes.len().saturating_add(count.saturating_mul(least)), 0);
    bytes
}

/// Review 3400's C01: the links a page's field names are made of are counted as every list is. One is
/// nine bytes on the wire and an `Arc` of its own here.
#[test]
fn the_links_of_field_names_are_counted() {
    // One partial name of no bytes, which every link of zeros names, and no parent.
    let mut bytes = [1_u64.to_be_bytes(), 0_u64.to_be_bytes()].concat();
    bytes.extend(one_too_many(MOST_LISTED, 64, 9));
    let refused = panels::decode_qualified(&mut Reader::new(&bytes)).unwrap_err();
    assert!(
        matches!(refused, ProtocolError::TooMuch { .. }),
        "{refused}"
    );
}

/// Review 3400's C01: what this side holds of a page is named again in eighteen bytes, so a page is in
/// one frame once.
#[test]
fn a_page_is_in_one_frame_once() {
    let framed = crate::Framed {
        page: 3,
        payload: crate::Payload::Raster(std::sync::Arc::new(
            Raster {
                width: 1,
                height: 1,
                format: RasterFormat::Rgba8,
                data: vec![0; 4],
            }
            .into(),
        )),
        bytes: 0,
        again: false,
        origin: (0.0, 0.0),
        declined: false,
        ink: 0,
    };
    let naming = |pages: &[u64]| {
        let mut held = HeldLists::default();
        held.took(1, std::slice::from_ref(&framed));
        let mut bytes = vec![answer_kind::FRAME];
        bytes.extend_from_slice(&2_u64.to_be_bytes());
        bytes.extend_from_slice(&(pages.len() as u64).to_be_bytes());
        for page in pages {
            bytes.extend_from_slice(&page.to_be_bytes());
            bytes.push(PAYLOAD_PIXELS_AGAIN);
            // The origin, that nothing was declined, and the ink.
            bytes.extend_from_slice(&[0; 17]);
        }
        decode_answer_reusing(&bytes, &mut held)
    };
    assert!(naming(&[3]).is_ok());
    let refused = naming(&[3, 3]).unwrap_err();
    assert!(
        matches!(
            refused,
            ProtocolError::Unbuildable {
                what: "a frame",
                ..
            }
        ),
        "{refused}"
    );
}

/// The marks of a display list are counted too: a step that closes a path is one byte on the wire and
/// the size of a curve here.
#[test]
fn the_steps_of_a_path_are_counted() {
    // A page of no size, no overprinting and no clip, and one path.
    let mut bytes = vec![0; 10];
    bytes.extend_from_slice(&1_u64.to_be_bytes());
    bytes.extend(one_too_many(
        MOST_DRAWN,
        size_of::<pdf_render::geom::PathCommand>(),
        1,
    ));
    let refused = display_list::decode(&bytes).unwrap_err();
    assert!(
        matches!(refused, ProtocolError::TooMuch { .. }),
        "{refused}"
    );
}

/// What the bound leaves an honest document: a form of two million fields, each with a widget and a
/// name of its own.
#[test]
fn an_honest_message_is_far_inside_the_bound() {
    let field = size_of::<viewer_core::FormField>() + size_of::<viewer_core::FormWidget>();
    // A link and a partial name (`panels::decode_name_links`).
    let named = field + 64 + 32;
    assert!(MOST_LISTED / named >= 2_000_000, "{named} bytes a field");
}

/// The document of one page whose content is `content`, with a standard font to show text in.
fn a_page_of(content: &str) -> pdf_syntax::Document {
    let bytes = format!(
        "%PDF-2.0\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 600] /Contents 4 0 R \
         /Resources << /Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> \
         /Shading << /S << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 9 9] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 0 0] /N 1 >> >> >> >> >>\n\
         endobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         trailer\n<< /Root 1 0 R /Size 5 >>\n",
        content.len()
    );
    pdf_syntax::Document::open(bytes.into_bytes()).expect("the page opens")
}

/// The bytes the marks of `list` take where they were made: each command, and once each path and shading
/// the commands share, with the counts in front of it. Clips and masks are left out, so this is a floor.
fn held_by(list: &pdf_render::DisplayList) -> usize {
    use pdf_render::{Command, Paint, Path, Shading, ShadingKind, geom::PathCommand};
    let mut shared = std::collections::BTreeMap::new();
    for command in list.commands() {
        let (Command::Fill { path, paint, .. } | Command::Stroke { path, paint, .. }) = command
        else {
            continue;
        };
        let segments = path
            .commands()
            .len()
            .saturating_mul(size_of::<PathCommand>());
        shared.insert(
            std::sync::Arc::as_ptr(path).addr(),
            size_of::<(Counts, Path)>().saturating_add(segments),
        );
        if let Paint::Shading(shading) = paint {
            shared.insert(
                std::sync::Arc::as_ptr(shading).addr(),
                size_of::<(Counts, Shading, Counts, ShadingKind)>(),
            );
        }
    }
    let commands = list.commands().len().saturating_mul(size_of::<Command>());
    commands.saturating_add(shared.values().sum())
}

/// Finding 3404-C07. What the reader counts of an honest list is what the list took where it was made, and
/// at most half as much again for the tables the reader keeps while it reads. The interpreter that made it
/// had an address space of [`MOST_DRAWN`] for the list and everything beside it, so a count that keeps to
/// this refuses no page that could be sent; an element counted at a wrong size does not keep to it.
///
/// A few thousand marks of a kind stand for a page's worth: both counts grow with their number.
#[test]
fn an_honest_mark_is_counted_as_what_it_takes() {
    let kinds = [
        ("rectangles", "1 1 9 9 re f\n"),
        ("lines", "0 0 m 9 9 l S\n"),
        ("dashes", "[1 2 3 4 5 6] 0 d 0 0 m 9 9 l S\n"),
        ("curves", "0 0 m 1 1 2 2 3 3 c 4 4 5 5 6 6 c h B\n"),
        ("clips", "q 0 0 9 9 re W n 1 1 8 8 re f Q\n"),
        (
            "clips in clips",
            "q 0 0 9 9 re W n q 1 1 8 8 re W n 1 1 2 2 re f Q Q\n",
        ),
        ("text", "BT /F 9 Tf 9 9 Td (Honest) Tj ET\n"),
        ("stroked text", "BT 1 Tr /F 9 Tf 9 9 Td (Honest) Tj ET\n"),
        (
            "clipping text",
            "q BT 7 Tr /F 9 Tf 9 9 Td (Honest) Tj ET 1 1 9 9 re f Q\n",
        ),
        ("shadings", "q 0 0 9 9 re W n /S sh Q\n"),
    ];
    let mut past = Vec::new();
    for (kind, mark) in kinds {
        let document = a_page_of(&mark.repeat(3_000));
        let pages = pdf_model::Pages::new(&document);
        let page = pages.get(0).expect("the page");
        let read = pdf_model::interpret(&document, &page);
        assert!(read.display_list.commands().len() >= 3_000, "{kind}");
        let bytes = display_list::encode(&read.display_list).expect("it crosses");
        let mut message = Reader::new(&[]);
        display_list::decode_sharing_within(
            &mut message,
            &bytes,
            &mut display_list::Shared::default(),
        )
        .expect("an honest list is read");
        assert!(message.drawn() > 0, "{kind}: the reader counts");
        let held = held_by(&read.display_list);
        if message.drawn() > held.saturating_add(held / 2) {
            past.push((kind, message.drawn(), held));
        }
    }
    assert!(past.is_empty(), "read, held: {past:?}");
}

/// Every list this protocol reads comes through [`Reader::run`], the one loop over a count the other
/// side chose (ADR 10444): no other source here loops over a number it read or reserves room by one.
#[test]
fn every_list_goes_through_the_one_reader() {
    fn sources(under: &std::path::Path, into: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(under).expect("the sources stand here") {
            let path = entry.expect("the directory lists").path();
            if path.is_dir() {
                if !path.ends_with("tests") {
                    sources(&path, into);
                }
            } else if !path.ends_with("wire.rs") {
                into.push(path);
            }
        }
    }
    /// The lines of `source` that go round it. A writer's loop and room are by what it holds, or a byte's.
    fn round(source: &str) -> Vec<usize> {
        let program = source.split("\nmod tests {").next().unwrap_or(source);
        let by_what_it_holds = ["0..list.", ".len()", "0..=u8::MAX"];
        program
            .lines()
            .enumerate()
            .filter(|(_, line)| {
                let line = line.trim_start();
                !line.starts_with("//")
                    && (line.starts_with("while ")
                        || [
                            "in 0..",
                            "(0..",
                            "loop {",
                            "with_capacity(",
                            "reserve(",
                            "reserve_exact(",
                        ]
                        .iter()
                        .any(|way| line.contains(way)))
                    && !by_what_it_holds.iter().any(|held| line.contains(held))
            })
            .map(|(at, _)| at + 1)
            .collect()
    }
    assert_eq!(round("a\n    for _ in 0..count {\n"), [2]);
    assert_eq!(round("let out = Vec::with_capacity(steps);"), [1]);
    assert_eq!(round("(0..count).map(read)"), [1]);
    assert_eq!(round("for at in 0..list.clip_count() {"), [0_usize; 0]);

    let mut files = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/protocol"),
        &mut files,
    );
    assert!(files.len() > 15, "the sources are read: {}", files.len());
    let mut found = Vec::new();
    for path in files {
        let source = std::fs::read_to_string(&path).expect("a source is text");
        found.extend(
            round(&source)
                .into_iter()
                .map(|line| format!("{}:{line}", path.display())),
        );
    }
    assert!(found.is_empty(), "not through `Reader::run`: {found:#?}");
}
