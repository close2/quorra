//! Every panel answer and the located point, round-tripped.

use super::*;

/// The reader's place, out and back, in both directions and every magnification.
///
/// **The one answer whose bytes a host hands straight back**, so this round trip is what the
/// exactness of a restore across a worker's death rests on: a magnification rounded or a
/// scroll truncated here would put the reader somewhere near where they were (ADR 0737).
#[test]
fn a_view_crosses_and_comes_back_unchanged() {
    for zoom in [
        Zoom::FitPage,
        Zoom::FitWidth,
        Zoom::FitHeight,
        Zoom::Scale(1.0 / 3.0),
        Zoom::In,
        Zoom::Out,
    ] {
        let view = viewer_core::Viewing {
            page: 41,
            layout: Some(pdf_model::viewer_preferences::PageLayout::OneColumn),
            turned: Some(viewer_core::ViewTurn::Half),
            zoom,
            scroll: (-1.5, 1.0 / 7.0),
        };
        let Reply::View(read) = round_trip(&Answer::View(view)) else {
            panic!("a view comes back as one");
        };
        assert_eq!(read, view, "a view changed on the way through");
    }
}

/// A value for every field of every type the eleven panel answers are made of.
///
/// **Nothing here is a default.** A round trip over `Default::default()` would pass with an
/// encoder that wrote nothing and a decoder that read nothing, which is the exact defect this
/// module has to be free of: an encoding that drops a field is a panel showing less on the
/// confined path than off it, and no gate in this tree looks at a panel. So every `Option` is
/// `Some`, every `bool` is the opposite of its default where the clause states one, and every
/// list has more than one element.
fn a_populated_outline() -> pdf_model::outline::Outline {
    use pdf_model::destination::{Destination, Target, View};
    use pdf_model::outline::{Item, Outline};

    let leaf = Item {
        id: ObjectId::new(9, 2),
        title: "a leaf".to_owned(),
        title_languages: Vec::new(),
        destination: Some(Destination {
            target: Target::Number(11),
            view: View::FitR {
                rect: [1.0, 2.0, 3.0, 4.0],
            },
        }),
        open: false,
        italic: true,
        bold: false,
        colour: [0.25, 0.5, 0.75],
        children: Vec::new(),
    };
    Outline {
        items: vec![
            Item {
                id: ObjectId::new(4, 0),
                title: "a section".to_owned(),
                title_languages: vec![(0, "en".to_owned()), (2, "de".to_owned())],
                destination: Some(Destination {
                    target: Target::Object(ObjectId::new(5, 0)),
                    view: View::Xyz {
                        left: Some(10.0),
                        top: None,
                        zoom: Some(2.0),
                    },
                }),
                open: true,
                italic: false,
                bold: true,
                colour: [1.0, 0.0, 0.0],
                children: vec![leaf],
            },
            Item {
                id: ObjectId::new(6, 0),
                title: "an item with no destination".to_owned(),
                title_languages: Vec::new(),
                destination: None,
                open: false,
                italic: false,
                bold: false,
                colour: [0.0, 0.0, 0.0],
                children: Vec::new(),
            },
        ],
        stated_count: Some(-3),
        language: Some("de-DE".to_owned()),
    }
}

/// One of every shape §12.3.5's collection dictionary can take.
fn a_populated_collection() -> pdf_model::collection::Collection {
    use pdf_model::collection::{
        Collection, Colours, Field, FieldKind, Folder, Item, Layout, NameRestriction, Navigator,
        Sort, Split, SplitDirection, Value, View,
    };

    let mut values = std::collections::BTreeMap::new();
    values.insert(
        "author".to_owned(),
        Value {
            data: pdf_syntax::Object::String(b"a name".as_slice().into()),
            prefix: Some("by ".to_owned()),
        },
    );
    values.insert(
        "revision".to_owned(),
        Value {
            data: pdf_syntax::Object::Real(1.5),
            prefix: None,
        },
    );

    let mut schema = std::collections::BTreeMap::new();
    schema.insert(
        "author".to_owned(),
        Field {
            kind: FieldKind::Text,
            name: "Author".to_owned(),
            order: Some(2),
            visible: false,
            editable: true,
        },
    );
    schema.insert(
        "custom".to_owned(),
        Field {
            kind: FieldKind::Other("Widget".to_owned()),
            name: "Custom".to_owned(),
            order: None,
            visible: true,
            editable: false,
        },
    );

    Collection {
        schema,
        initial: Some("first.pdf".to_owned()),
        view: View::Navigator,
        sort: Some(Sort {
            fields: vec!["author".to_owned(), "revision".to_owned()],
            ascending: vec![true, false],
        }),
        navigator: Some(Navigator {
            layouts: vec![
                Layout::View(View::Tile),
                Layout::FilmStrip,
                Layout::FreeForm,
                Layout::Linear,
                Layout::Tree,
                Layout::Custom("Mosaic".to_owned()),
            ],
        }),
        colours: Colours {
            background: Some([0.1, 0.2, 0.3]),
            card_background: Some([0.4, 0.5, 0.6]),
            card_border: None,
            primary_text: Some([0.7, 0.8, 0.9]),
            secondary_text: Some([1.0, 1.0, 1.0]),
        },
        split: Some(Split {
            direction: SplitDirection::Vertical,
            position: Some(30.0),
        }),
        folders: Some(Folder {
            id: 0,
            name: "root".to_owned(),
            description: Some("everything".to_owned()),
            item: Item {
                values: values.clone(),
            },
            has_thumbnail: true,
            children: vec![Folder {
                id: 7,
                name: "drafts".to_owned(),
                description: None,
                item: Item {
                    values: values.clone(),
                },
                has_thumbnail: false,
                children: Vec::new(),
            }],
        }),
        // §12.3.5.2's six restrictions, one entry each, so that the codec is exercised on
        // every variant rather than on whichever one a fixture happened to break.
        invalid_names: vec![
            name_defect(NameRestriction::TextString),
            name_defect(NameRestriction::EmbeddedNull),
            name_defect(NameRestriction::Length { characters: 0 }),
            name_defect(NameRestriction::Special { character: ':' }),
            name_defect(NameRestriction::TrailingFullStop),
            name_defect(NameRestriction::Duplicate {
                normalised: "drafts".to_owned(),
            }),
        ],
        items: collection_items(values),
    }
}

/// A file with values and a file stating no `/CI`, so the codec carries both shapes.
fn collection_items(
    values: std::collections::BTreeMap<String, pdf_model::collection::Value>,
) -> std::collections::BTreeMap<String, pdf_model::collection::Item> {
    use pdf_model::collection::Item;
    [
        ("first.pdf".to_owned(), Item { values }),
        ("second.pdf".to_owned(), Item::default()),
    ]
    .into_iter()
    .collect()
}

/// One of §12.3.5.2's restrictions, against a folder and against a file in turn.
fn name_defect(
    restriction: pdf_model::collection::NameRestriction,
) -> pdf_model::collection::NameDefect {
    use pdf_model::collection::{NameDefect, NameRestriction, Named};

    let folder = matches!(
        restriction,
        NameRestriction::TextString
            | NameRestriction::Length { .. }
            | NameRestriction::TrailingFullStop
    );
    NameDefect {
        name: "a:b".to_owned(),
        owner: if folder {
            Named::Folder { id: 7 }
        } else {
            Named::File {
                key: "<7>a:b".to_owned(),
            }
        },
        restriction,
    }
}

/// One of every thing a link does, each string another.
fn link_acts() -> Vec<viewer_core::LinkTarget> {
    use viewer_core::LinkTarget;
    let text = |text: &str| text.to_owned();
    vec![
        LinkTarget::Uri(text("https://example.org/a\u{1b}b")),
        LinkTarget::Page(41),
        LinkTarget::File(text("other.pdf")),
        LinkTarget::Submission(text("https://example.org/take")),
        LinkTarget::Import(text("values.fdf")),
        LinkTarget::Embedded(Some(text("outer.pdf"))),
        LinkTarget::Article(Some(text("news.pdf"))),
        LinkTarget::Script,
        LinkTarget::More,
    ]
}

/// Every panel answer, encoded and read back, field for field.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "eleven answers with every field of each one populated; the length is the \
                  vocabulary's, and splitting it would hide which of the eleven a failure is in"
)]
fn every_panel_answer_round_trips() {
    use pdf_model::article::{Bead, Thread};
    use pdf_model::attachment::{Attachment as FileAttachment, Relationship};
    use pdf_model::metadata::{Information, Trapped};
    use pdf_model::page::Boundary;
    use pdf_model::thumbnail::Thumbnail;
    use pdf_model::viewer_preferences::{
        Direction as TextDirection, Duplex, Opening, PageLayout, PageMode, PrintScaling,
        ViewerPreferences,
    };
    use pdf_model::xmp::{Name as XmpName, Value as XmpValue, Xmp};
    use viewer_core::{AccessibilityNode, Character, Layer, PopupWindow, TextLine};

    // §12.3.3.
    let outline = a_populated_outline();
    let Reply::Outline(read) = round_trip(&Answer::Outline(outline.clone())) else {
        panic!("an outline comes back as one");
    };
    assert_eq!(read, outline, "an outline changed on the way through");

    // §8.11.4.3.
    let layers = vec![
        Layer::Collection {
            label: Some("a heading".to_owned()),
            languages: vec![(0, "fr".to_owned())],
            children: vec![Layer::Group {
                group: ObjectId::new(12, 0),
                name: Some("a layer".to_owned()),
                languages: vec![(0, "de-AT".to_owned()), (2, "en".to_owned())],
                on: false,
                locked: true,
            }],
        },
        Layer::Group {
            group: ObjectId::new(13, 1),
            name: None,
            languages: Vec::new(),
            on: true,
            locked: false,
        },
    ];
    let Reply::Layers(read) = round_trip(&Answer::Layers(layers.clone())) else {
        panic!("a layer order comes back as one");
    };
    assert_eq!(read, layers, "a layer order changed on the way through");

    // §7.11.4. The stream is the one thing that does not cross, which is why the expected
    // value is written out rather than derived from the input: an assertion that compared
    // the two types field by field could not have been written at all.
    let attachments = vec![FileAttachment {
        name: "readme.txt".to_owned(),
        file_name: Some("readme.txt".to_owned()),
        description: Some("what this is".to_owned()),
        media_type: Some("text/plain".to_owned()),
        size: Some(42),
        created: Some("D:20240101120000Z".to_owned()),
        modified: Some("D:20240202120000Z".to_owned()),
        checksum: Some(vec![0u8; 16]),
        relationship: Relationship::Other("Annex".to_owned()),
        stream: std::sync::Arc::new(pdf_syntax::Stream {
            dict: pdf_syntax::Dictionary::new(),
            data: b"hello".as_slice().into(),
            decryption_failed: false,
        }),
        thumbnail: None,
        payload: None,
        related: None,
    }];
    let Reply::Attachments(read) = round_trip(&Answer::Attachments(attachments)) else {
        panic!("an attachment list comes back as one");
    };
    assert_eq!(
        read,
        vec![crate::Attachment {
            name: "readme.txt".to_owned(),
            file_name: Some("readme.txt".to_owned()),
            description: Some("what this is".to_owned()),
            media_type: Some("text/plain".to_owned()),
            size: Some(42),
            created: Some("D:20240101120000Z".to_owned()),
            modified: Some("D:20240202120000Z".to_owned()),
            checksum: Some(vec![0u8; 16]),
            relationship: Relationship::Other("Annex".to_owned()),
            // Table 155's `CompressedSize` of a stream whose dictionary states no `/Length`: the
            // five bytes it holds, measured where the stream is.
            compressed_size: 5,
        }],
        "an attachment changed on the way through"
    );

    // §14.13.2's external form: a name and Table 43's relationship, both of which cross whole,
    // including an Annex E second-class name and a specification that names nothing.
    let external = vec![
        pdf_model::attachment::ExternalAssociatedFile {
            name: "survey.csv".to_owned(),
            relationship: Relationship::Data,
        },
        pdf_model::attachment::ExternalAssociatedFile {
            name: String::new(),
            relationship: Relationship::Other("Annex".to_owned()),
        },
    ];
    let Reply::ExternalFiles(read) = round_trip(&Answer::ExternalFiles(external.clone())) else {
        panic!("an external file list comes back as one");
    };
    assert_eq!(
        read, external,
        "an external file changed on the way through"
    );

    // §12.3.5.
    let collection = a_populated_collection();
    // §12.3.5.1's resolved `/D` crosses beside the dictionary: `Initial::Embedded` is the
    // variant that carries a name, so a codec that dropped the name would show here.
    let initial = pdf_model::collection::Initial::Embedded("<1>letter.pdf".to_owned());
    // Table 153's `/Sort` crosses as its *answer*, the keys in order, so a codec that
    // dropped it would leave a panel sorting by nothing and saying so nowhere.
    let order = vec!["<1>letter.pdf".to_owned(), "notes.txt".to_owned()];
    let Reply::Collection {
        collection: read,
        initial: read_initial,
        order: read_order,
    } = round_trip(&Answer::Collection {
        collection: collection.clone(),
        initial: initial.clone(),
        order: order.clone(),
    })
    else {
        panic!("a collection comes back as one");
    };
    assert_eq!(*read, collection, "a collection changed on the way through");
    assert_eq!(
        read_initial, initial,
        "the initial document changed on the way through"
    );
    assert_eq!(
        read_order, order,
        "the /Sort order changed on the way through"
    );

    // §12.4.3.
    let threads = vec![Thread {
        id: ObjectId::new(20, 0),
        title: Some("a thread".to_owned()),
        beads: vec![
            Bead {
                id: ObjectId::new(21, 0),
                page: Some(ObjectId::new(3, 0)),
                rect: Some([0.0, 1.0, 2.0, 3.0]),
            },
            Bead {
                id: ObjectId::new(22, 0),
                page: None,
                rect: None,
            },
        ],
    }];
    let Reply::Articles(read) = round_trip(&Answer::Articles(threads.clone())) else {
        panic!("article threads come back as themselves");
    };
    assert_eq!(
        read, threads,
        "an article thread changed on the way through"
    );

    // §12.3.4.
    let thumbnail = Thumbnail {
        image: pdf_render::Image {
            width: 2,
            height: 3,
            data: (0u8..24).collect::<Vec<u8>>().into(),
            interpolate: true,
            // What `decode_thumbnail` states for every thumbnail; see its comment.
            sample_alpha: pdf_render::SampleAlpha::Shape,
            layout: pdf_render::SampleLayout::Rgba,
        },
        permitted_colour_space: false,
        permitted_subtype: false,
    };
    let Reply::Thumbnail(read) = round_trip(&Answer::Thumbnail(thumbnail.clone())) else {
        panic!("a thumbnail comes back as one");
    };
    assert_eq!(read, thumbnail, "a thumbnail changed on the way through");

    // §14.3.3 and §14.3.2.
    let information = Information {
        title: Some("a title".to_owned()),
        author: Some("an author".to_owned()),
        subject: Some("a subject".to_owned()),
        keywords: Some("keywords".to_owned()),
        creator: Some("a creator".to_owned()),
        producer: Some("a producer".to_owned()),
        created: Some("D:20200101000000Z".to_owned()),
        modified: Some("D:20210101000000Z".to_owned()),
        trapped: Trapped::Fully,
        own: vec![("Shelf".to_owned(), "B 12".to_owned())],
    };
    let xmp = Xmp::from_properties(vec![
        (
            XmpName {
                namespace: "http://purl.org/dc/elements/1.1/".to_owned(),
                local: "title".to_owned(),
            },
            XmpValue::Alt(vec![
                (Some("x-default".to_owned()), "a title".to_owned()),
                (None, "no language".to_owned()),
            ]),
        ),
        (
            XmpName {
                namespace: "http://purl.org/dc/elements/1.1/".to_owned(),
                local: "creator".to_owned(),
            },
            XmpValue::Seq(vec!["one".to_owned(), "two".to_owned()]),
        ),
        (
            XmpName {
                namespace: String::new(),
                local: "unqualified".to_owned(),
            },
            XmpValue::Bag(vec!["a".to_owned()]),
        ),
        (
            XmpName {
                namespace: "urn:x".to_owned(),
                local: "simple".to_owned(),
            },
            XmpValue::Text("plain".to_owned()),
        ),
        (
            XmpName {
                namespace: "urn:x".to_owned(),
                local: "structured".to_owned(),
            },
            XmpValue::Structure,
        ),
    ]);
    let Reply::Properties {
        information: read_information,
        metadata,
    } = round_trip(&Answer::Properties {
        information: information.clone(),
        metadata: Some(Ok(xmp.clone())),
    })
    else {
        panic!("properties come back as properties");
    };
    assert_eq!(*read_information, information);
    assert_eq!(metadata, Some(Ok(xmp)));

    // Every `XmpError` this build names, including the four budgets whose `&'static str` is
    // reconstructed rather than allocated.
    for error in [
        pdf_model::xmp::XmpError::Undecodable,
        pdf_model::xmp::XmpError::TooLarge { bytes: 1 << 21 },
        pdf_model::xmp::XmpError::NotText,
        pdf_model::xmp::XmpError::Malformed {
            line: 3,
            column: 7,
            detail: "unexpected token".to_owned(),
        },
        pdf_model::xmp::XmpError::Unbalanced {
            detail: "<a></b>".to_owned(),
        },
        pdf_model::xmp::XmpError::TooMuch {
            what: "nesting depth",
        },
        pdf_model::xmp::XmpError::TooMuch { what: "properties" },
        pdf_model::xmp::XmpError::TooMuch {
            what: "array items",
        },
        pdf_model::xmp::XmpError::TooMuch {
            what: "value length",
        },
    ] {
        let Reply::Properties { metadata, .. } = round_trip(&Answer::Properties {
            information: Information::default(),
            metadata: Some(Err(error.clone())),
        }) else {
            panic!("properties come back as properties");
        };
        assert_eq!(metadata, Some(Err(error)));
    }

    // Table 29 and Table 147.
    let opening = Opening {
        mode: PageMode::UseAttachments,
        layout: PageLayout::TwoPageRight,
    };
    let Reply::Opening(read) = round_trip(&Answer::Opening(opening)) else {
        panic!("an opening pair comes back as one");
    };
    assert_eq!(read, opening);

    let preferences = ViewerPreferences {
        hide_toolbar: true,
        hide_menubar: true,
        hide_window_ui: true,
        fit_window: true,
        center_window: true,
        display_doc_title: true,
        non_full_screen_page_mode: PageMode::UseOptionalContent,
        direction: TextDirection::RightToLeft,
        view_area: Boundary::Media,
        view_clip: Boundary::Bleed,
        print_area: Boundary::Trim,
        print_clip: Boundary::Art,
        print_scaling: PrintScaling::NoScaling,
        duplex: Some(Duplex::FlipShortEdge),
        pick_tray_by_pdf_size: Some(true),
        print_page_range: vec![(1, 4), (9, 9)],
        num_copies: Some(3),
        enforce_print_scaling: true,
    };
    let Reply::Preferences(read) = round_trip(&Answer::Preferences(preferences.clone())) else {
        panic!("preferences come back as preferences");
    };
    assert_eq!(*read, preferences);

    // §12.5.6.14.
    let popups = vec![
        PopupWindow {
            annotation: ObjectId::new(30, 0),
            parent: Some(ObjectId::new(31, 0)),
            note: Some(ObjectId::new(31, 0)),
            quad: [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
            title: Some("a title".to_owned()),
            text: Some("a note".to_owned()),
            modified: Some("D:20240101000000Z".to_owned()),
            // Table 172's `/Subj` and `/CreationDate`, which cross with the rest.
            subject: Some("a subject".to_owned()),
            created: Some("D:20231231000000Z".to_owned()),
            colour: Some(pdf_render::Color {
                r: 0.1,
                g: 0.2,
                b: 0.3,
                a: 0.4,
            }),
            // Table 172's `/RC` with its formatting, every field of a run set (ADR 1642).
            rich: Some(pdf_model::popup::RichNote {
                paragraphs: vec![pdf_model::popup::RichParagraph {
                    align: Some(pdf_model::popup::RichAlign::Centre),
                    level: 2,
                    tag: Some(pdf_model::popup::RichRun {
                        text: "1.".to_owned(),
                        families: Vec::new(),
                        size: pdf_model::popup::Measure {
                            per_base: 1.0,
                            points: 0.0,
                        },
                        bold: false,
                        italic: false,
                        colour: None,
                        underlines: 0,
                        underline_by_word: false,
                        line_through: false,
                        rise: pdf_model::popup::Measure::default(),
                        letter_spacing: pdf_model::popup::RichSpacing::default(),
                        horizontal_scale: 1.0,
                        vertical_scale: 1.0,
                    }),
                    runs: vec![pdf_model::popup::RichRun {
                        text: "bold\nred".to_owned(),
                        families: vec!["Times".to_owned(), "serif".to_owned()],
                        size: pdf_model::popup::Measure {
                            per_base: 0.66,
                            points: 3.0,
                        },
                        bold: true,
                        italic: true,
                        colour: Some(pdf_render::Color {
                            r: 1.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        underlines: 2,
                        underline_by_word: true,
                        line_through: true,
                        rise: pdf_model::popup::Measure {
                            per_base: 0.31,
                            points: -1.0,
                        },
                        letter_spacing: pdf_model::popup::RichSpacing::OfSpace(0.25),
                        horizontal_scale: 1.5,
                        vertical_scale: 0.75,
                    }],
                    // The paragraph's tab stops, which cross with it (ADR 1666).
                    tab_interval: Some(pdf_model::popup::Measure {
                        per_base: 0.0,
                        points: 36.0,
                    }),
                    // Each of a leader's three patterns crosses with its stop (ADR 1679).
                    tab_stops: vec![
                        pdf_model::popup::RichTabStop {
                            align: pdf_model::popup::RichTabAlign::Decimal,
                            at: pdf_model::popup::Measure {
                                per_base: 2.0,
                                points: 1.5,
                            },
                            leader: None,
                        },
                        pdf_model::popup::RichTabStop {
                            align: pdf_model::popup::RichTabAlign::Right,
                            at: pdf_model::popup::Measure {
                                per_base: 0.0,
                                points: 144.0,
                            },
                            leader: Some(pdf_model::popup::RichLeader {
                                pattern: pdf_model::popup::RichLeaderPattern::Dots,
                                width: None,
                            }),
                        },
                        pdf_model::popup::RichTabStop {
                            align: pdf_model::popup::RichTabAlign::After,
                            at: pdf_model::popup::Measure {
                                per_base: 0.0,
                                points: 216.0,
                            },
                            leader: Some(pdf_model::popup::RichLeader {
                                pattern: pdf_model::popup::RichLeaderPattern::Rule {
                                    style: pdf_model::popup::RichRuleStyle::Dashed,
                                    thickness: Some(pdf_model::popup::Measure {
                                        per_base: 0.0,
                                        points: 0.5,
                                    }),
                                },
                                width: None,
                            }),
                        },
                        pdf_model::popup::RichTabStop {
                            align: pdf_model::popup::RichTabAlign::Left,
                            at: pdf_model::popup::Measure {
                                per_base: 0.0,
                                points: 288.0,
                            },
                            leader: Some(pdf_model::popup::RichLeader {
                                pattern: pdf_model::popup::RichLeaderPattern::Content(
                                    "-~".to_owned(),
                                ),
                                width: Some(pdf_model::popup::Measure {
                                    per_base: 1.0,
                                    points: 0.0,
                                }),
                            }),
                        },
                    ],
                }],
                unapplied: vec!["a font scale in a popup window".to_owned()],
            }),
            // §12.5.6.2's thread, which Table 172 makes part of what this window shows.
            replies: vec![
                pdf_model::popup::Comment {
                    annotation: ObjectId::new(33, 0),
                    parent: Some(ObjectId::new(34, 0)),
                    depth: 1,
                    title: Some("a reviewer".to_owned()),
                    text: Some("a reply".to_owned()),
                    modified: Some("D:20240102000000Z".to_owned()),
                    subject: Some("a reply's subject".to_owned()),
                    created: Some("D:20240101120000Z".to_owned()),
                    rich: None,
                    answers: Some(ObjectId::new(32, 0)),
                    state: Some("Completed".to_owned()),
                },
                pdf_model::popup::Comment {
                    annotation: ObjectId::new(35, 0),
                    parent: None,
                    depth: 2,
                    title: None,
                    text: None,
                    modified: None,
                    subject: None,
                    created: None,
                    rich: None,
                    answers: None,
                    state: None,
                },
            ],
        },
        PopupWindow {
            annotation: ObjectId::new(32, 0),
            parent: None,
            note: None,
            quad: [0.0; 8],
            title: None,
            text: None,
            modified: None,
            subject: None,
            created: None,
            colour: None,
            rich: None,
            replies: Vec::new(),
        },
    ];
    let Reply::Popups(read) = round_trip(&Answer::Popups(popups.clone())) else {
        panic!("popups come back as popups");
    };
    assert_eq!(read, popups);

    // §14.7.
    let mut nodes = vec![
        a_node(None),
        // A `Table` whose `/Summary` crossed, because §14.8.5.7 wrote it "[f]or use in
        // non-visual rendering" and the only non-visual renderer is on the host's side of
        // this boundary.
        AccessibilityNode {
            parent: Some(0),
            role: "Table".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::Table),
            name: String::new(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: Some("sales by region and quarter".to_owned()),
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        // A `Figure` marks no text, so Table 379's `/BBox` is the only place it has — and
        // a rectangle that did not cross would leave a magnifier nothing to point at.
        AccessibilityNode {
            parent: Some(0),
            role: "Figure".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::Figure),
            name: "a chart of sales".to_owned(),
            substituted: true,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: vec![[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]],
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: Some([8.0, 9.0, 10.0, 11.0]),
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            // §14.8.3.3's content rectangle beside the stated one, because the host chooses
            // between them and a boundary that carried only one would make that choice here.
            drawn: Some([7.5, 8.5, 10.5, 11.5]),
            // And the refusal flag, because an element the host cannot point at and a host
            // that cannot say why is exactly what this boundary would otherwise hide.
            enclosed_a_refusal: true,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        // A `TH` whose axis Table 384 states, because a header cell that crossed as a
        // column's when the document called it a row's would be read out backwards.
        AccessibilityNode {
            parent: Some(0),
            role: "TH".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::TableHeader),
            name: "Region".to_owned(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: Some(pdf_model::structure::HeaderScope::Row),
            // §14.8.5.4.5's grid place, which is what a host equalises a row's cells by: a
            // header at row 0 column 1 spanning two columns, in the page's second table.
            cell: Some(viewer_core::TableCell {
                table: 1,
                place: pdf_model::structure::CellPlacement {
                    row: 0,
                    column: 1,
                    row_span: 1,
                    column_span: 2,
                },
                progression: pdf_model::structure::BlockProgression::RightToLeft,
            }),
            summary: None,
            // And its `/Short`, the author's abbreviation for the repetition a screen
            // reader makes of it in front of every cell it describes.
            short: Some("Reg.".to_owned()),
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        // §14.8.4.7.2's `Form`, which is one widget annotation: the control it names is
        // what makes a screen reader say "check box, ticked" instead of "group", so a
        // field that did not cross would be the whole of this feature lost on this
        // boundary.
        AccessibilityNode {
            parent: Some(0),
            role: "Form".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::Form),
            name: String::new(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: Some([12.0, 13.0, 14.0, 15.0]),
            allocation: None,
            artifact: None,
            print_field: None,
            control: Some(pdf_model::form::Control::CheckBox { on: true }),
            field_flags: viewer_core::FieldFlags {
                read_only: true,
                required: true,
            },
            value: None,
            value_lines: Vec::new(),
            annotation: Some(ObjectId::new(7, 0)),
            annotation_place: Some([310.0, 92.0, 340.0, 108.0]),
            link_target: Some(viewer_core::LinkTarget::Page(41)),
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        // And a `TD` that §14.8.4.8.3's search gave the header beside it, because a cell
        // whose headers did not cross would be announced with nothing in front of it.
        AccessibilityNode {
            parent: Some(0),
            role: "TD".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::TableData),
            name: "north".to_owned(),
            substituted: false,
            titled: false,
            language: None,
            // §14.9.2.3's change of language inside the name, away from the default so that the
            // round trip is seen to carry it, with the empty tag for the unknown language before
            // it (ADR 8950).
            name_languages: vec![(0, String::new()), (1, "fr-FR".to_owned())],
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: vec![3],
            continues_a_list: false,
            continued_from: None,
            // The lines a caret moves through, which are the only field of this answer whose
            // two halves have to agree: the characters' byte counts sum to the text's length,
            // and `read_lines` refuses a message where they do not. A `TD` whose lines did not
            // cross would be a cell an assistive technology could hear and not move through.
            interleaving: vec![1],
            lines: vec![TextLine {
                text: "north".to_owned(),
                characters: vec![
                    Character {
                        bytes: 1,
                        bounds: [0.0, 0.0, 4.0, 10.0],
                    },
                    Character {
                        bytes: 4,
                        bounds: [4.0, 0.0, 20.0, 10.0],
                    },
                ],
                languages: vec![(0, String::new()), (1, "fr-FR".to_owned())],
            }],
            // A cell whose only place is what its content drew, which is the population
            // §14.8.3.3's content rectangle exists for and the one this field carries.
            drawn: Some([0.0, 0.0, 20.0, 10.0]),
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        // Two `L` elements, the second continuing the first: §14.8.5.5's two entries live in
        // §14.7.6's attribute objects, which only the confined side reads, and nothing a host
        // can see says a list carries an earlier one on.
        AccessibilityNode {
            parent: Some(0),
            role: "L".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::List),
            name: String::new(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        AccessibilityNode {
            parent: Some(0),
            role: "L".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::List),
            name: String::new(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: true,
            continued_from: Some(6),
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        // §14.8.4.8.7's `Artifact`, with Table 385's three entries and §14.8.5.4.5's second
        // rectangle. Both are read out of §14.7.6's attribute objects, which only the
        // confined side sees, so a wire that dropped either would leave a host with a
        // nameless container and a paragraph that reserved no room.
        AccessibilityNode {
            parent: Some(0),
            role: "Artifact".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::Artifact),
            name: String::new(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: Some([10.0, 5.0, 90.0, 20.0]),
            allocation: Some([10.0, 1.0, 90.0, 26.0]),
            artifact: Some(pdf_model::structure::Artifact {
                kind: Some(pdf_model::structure::ArtifactKind::Pagination),
                subtype: Some("PageNum".to_owned()),
                bbox: Some([10.0, 5.0, 90.0, 20.0]),
                attached: [false, true, false, false],
            }),
            // Table 383's attributes cross beside the artifact's: the wire carries each
            // independently, so one node exercises both codecs.
            print_field: Some(pdf_model::structure::PrintField {
                role: Some(pdf_model::structure::FieldRole::CheckBox),
                checked: pdf_model::structure::Checked::Neutral,
                description: Some("Agree".to_owned()),
            }),
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        // A `Form` naming a text field, with §12.7.4.3's value beside its control: what a screen
        // reader reads as the field's contents (ADR 1489). A wire that dropped it would publish
        // a field filled on the confined side as an empty one on the host's.
        AccessibilityNode {
            parent: Some(0),
            role: "Form".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::Form),
            name: "A".to_owned(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: Some([12.0, 30.0, 64.0, 42.0]),
            allocation: None,
            artifact: None,
            print_field: None,
            control: Some(pdf_model::form::Control::Text(
                pdf_model::form::TextControl::default(),
            )),
            field_flags: viewer_core::FieldFlags::default(),
            value: Some(pdf_model::view::ShownValue {
                text: "1".to_owned(),
                obscured: false,
            }),
            // ADR 1501: where the layout placed the character crosses beside the value.
            value_lines: vec![TextLine {
                text: "1".to_owned(),
                characters: vec![Character {
                    bytes: 1,
                    bounds: [14.0, 31.0, 20.0, 41.0],
                }],
                languages: Vec::new(),
            }],
            annotation: Some(ObjectId::new(9, 0)),
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        // Two elements that are not standard types, each with the reason the reading side
        // gave, because the reason is what a host cannot work out from the name: a foreign
        // namespace's `Table` is a homonym, and it must not arrive as a table (ADR 2028).
        AccessibilityNode {
            parent: Some(0),
            role: "Table".to_owned(),
            standard: Err(pdf_model::structure::Nonstandard::Foreign),
            name: String::new(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            decoration: pdf_model::structure::TextDecoration::None,
            decoration_colour: None,
            position: pdf_model::structure::TextPosition::Normal,
            alignment: None,
            background: None,
        },
        AccessibilityNode {
            parent: Some(0),
            role: "Left".to_owned(),
            standard: Err(pdf_model::structure::Nonstandard::Circular),
            name: String::new(),
            substituted: false,
            titled: false,
            language: None,
            name_languages: Vec::new(),
            quads: Vec::new(),
            header_scope: None,
            cell: None,
            summary: None,
            short: None,
            bounds: None,
            allocation: None,
            artifact: None,
            print_field: None,
            control: None,
            field_flags: viewer_core::FieldFlags::default(),
            value: None,
            value_lines: Vec::new(),
            annotation: None,
            annotation_place: None,
            link_target: None,
            headers: Vec::new(),
            continues_a_list: false,
            continued_from: None,
            interleaving: Vec::new(),
            lines: Vec::new(),
            drawn: None,
            enclosed_a_refusal: false,
            // Table 380's three, Table 379's alignment and Table 378's background, away from their
            // defaults so that the round trip is seen to carry each (ADRs 2384, 3191, 3278).
            decoration: pdf_model::structure::TextDecoration::LineThrough,
            decoration_colour: Some([0.25, 0.5, 1.0]),
            position: pdf_model::structure::TextPosition::Sub,
            alignment: Some(viewer_core::LineAlignment::Justify),
            background: Some([0.0, 0.75, 0.125]),
        },
    ];
    // And §14.8.6.3's namespace, which is no defect and must not arrive as a foreign one's
    // (ADR 8926).
    let mathml = AccessibilityNode {
        role: "mi".to_owned(),
        standard: Err(pdf_model::structure::Nonstandard::MathMl),
        ..nodes.last().cloned().expect("the list above is not empty")
    };
    nodes.push(mathml);
    // Each thing a link does, one node for each and one for all of them: an arm of the wire that no
    // node needs could name another act, or drop the address (ADR 10718).
    let acts = link_acts();
    let others = [
        viewer_core::LinkTarget::InTurn(acts.clone()),
        viewer_core::LinkTarget::Embedded(None),
        viewer_core::LinkTarget::Article(None),
        viewer_core::LinkTarget::Here,
    ];
    for link_target in acts.into_iter().chain(others) {
        let link = AccessibilityNode {
            role: "Link".to_owned(),
            standard: Ok(pdf_model::structure::StandardType::Link),
            link_target: Some(link_target),
            ..nodes.last().cloned().expect("the list above is not empty")
        };
        nodes.push(link);
    }
    // Two pages, because a column crosses several and a decoder that read one page's list
    // and stopped would pass with one. The second is deliberately **untagged**: an empty
    // list is an answer (§14.7 lets a page state no structure) and a wire that dropped the
    // entry would turn "this page says nothing" into "there is no such page".
    // Its widgets cross as a list of their own, ADR 1369's, so the untagged page carries
    // the nodes the tagged one does in the other list.
    let pages = vec![
        viewer_core::PageStructure {
            page: 3,
            nodes: nodes.clone(),
            widgets: Vec::new(),
            tagging: viewer_core::Tagging::Reached,
            drawn: None,
            // ADR 8974: a cut crosses with its page, every flag in its own bit.
            cut: viewer_core::StructureCut {
                depth: true,
                nodes: false,
                children: true,
                page_route: false,
                recovered: true,
                options: false,
                table_rows: true,
                field_text: false,
                cell_headers: true,
                stated_text: true,
            },
        },
        viewer_core::PageStructure {
            page: 4,
            nodes: Vec::new(),
            widgets: nodes.clone(),
            tagging: viewer_core::Tagging::Untagged,
            drawn: None,
            cut: viewer_core::StructureCut::default(),
        },
        // ADR 1393: a tagged document's page its structure reaches nothing on is empty too,
        // and has to arrive as that rather than as the untagged page above.
        viewer_core::PageStructure {
            page: 5,
            nodes: Vec::new(),
            widgets: Vec::new(),
            tagging: viewer_core::Tagging::Unreached { marked: true },
            drawn: None,
            cut: viewer_core::StructureCut {
                depth: false,
                nodes: true,
                children: false,
                page_route: true,
                recovered: false,
                options: true,
                table_rows: false,
                field_text: true,
                cell_headers: false,
                stated_text: false,
            },
        },
    ];
    let Reply::Accessibility(read) = round_trip(&Answer::Accessibility(pages.clone())) else {
        panic!("a structure tree comes back as one");
    };
    assert_eq!(read.len(), pages.len());
    for (read, ours) in read.iter().zip(&pages) {
        assert_eq!(read.page, ours.page);
        assert_eq!(read.nodes, ours.nodes);
        assert_eq!(read.widgets, ours.widgets);
        assert_eq!(read.tagging, ours.tagging);
        assert_eq!(read.cut, ours.cut);
    }

    // §12.7, and one of every control §12.7.5 defines: a host on this boundary builds the
    // same form as one off it or it builds a different program.
    let fields = a_populated_form();
    let Reply::Fields(read) = round_trip(&Answer::Fields(fields.clone())) else {
        panic!("form fields come back as form fields");
    };
    assert_eq!(read, fields);
    // A name compares as its text; the partial name is the link's own, and crosses as one.
    let partials = |fields: &[viewer_core::FormField]| {
        fields
            .iter()
            .map(|field| field.partial().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(partials(&read), partials(&fields));

    // The nine per-code counts, each a different number: an encoder that wrote them in the
    // wrong order would pass with any two of them equal, and a host reading "3 codes no
    // /ToUnicode named" for "3 codes an Identity ordering left unaddressable" would be told
    // the wrong thing about whose gap it is. The page's own number is distinct from all nine
    // for the same reason.
    let shortfall = pdf_model::content::Shortfall {
        unnamed: pdf_model::content::UnnamedCodes {
            empty_mapping: 1,
            incomplete_to_unicode: 2,
            unlisted_name: 3,
            unnamed_cid: 4,
            unaddressable_cid: 5,
            unnamed_glyph: 6,
        },
        without_a_glyph: 7,
        reaching_a_blank_glyph: 8,
        without_a_vertical_form: 9,
    };
    let counted = vec![viewer_core::PageReadback {
        page: 10,
        shortfall,
    }];
    let Reply::Readback(read) = round_trip(&Answer::Readback(counted)) else {
        panic!("a readback shortfall comes back as one");
    };
    let [read] = read.as_slice() else {
        panic!("one page's counts crossed");
    };
    assert_eq!(read.page, 10);
    assert_eq!(read.shortfall, shortfall);
    assert_eq!(read.shortfall.unnamed.total(), 21);

    // §9.10.1's text, per page, with the page named and every character intact — a host
    // exporting a page's text across the confinement reads the worker's readback, not a copy
    // that dropped what is past ASCII.
    let shown = vec![
        viewer_core::PageText {
            page: 3,
            text: "Caf\u{e9}\nna\u{ef}ve".into(),
        },
        viewer_core::PageText {
            page: 4,
            text: "".into(),
        },
    ];
    let Reply::Text(read) = round_trip(&Answer::Text(shown)) else {
        panic!("a page's text comes back as one");
    };
    assert_eq!(
        read,
        vec![
            crate::PageText {
                page: 3,
                text: "Caf\u{e9}\nna\u{ef}ve".to_owned(),
            },
            crate::PageText {
                page: 4,
                text: String::new(),
            },
        ],
        "both pages, in order, each naming its page"
    );

    // The trusted lists a bound policy references, in order and every location intact: a window
    // asks the reader about exactly these before a refresh (ADR 2936).
    let locations = vec![
        "https://tl.example/a.xml".to_owned(),
        "http://tl.example/b%20c.xml".to_owned(),
    ];
    let Reply::TrustedListReferences(read) =
        round_trip(&Answer::TrustedListReferences((&locations).into()))
    else {
        panic!("the references come back as themselves");
    };
    assert_eq!(read, locations, "every location, in order");

    // The certificates whose status is wanted, each with its serial number and all three lists intact:
    // a window puts exactly these URLs to the reader before a fetch (ADR 4201).
    let wanted = vec![pdf_signature::revocation::wanted::Wanted {
        position: 1,
        serial_number: vec![0x10, 0x00],
        crls: vec!["http://crl.example.test/root.crl".to_owned()],
        ocsp: vec!["http://ocsp.example.test/r/MEMw%2BA%3D%3D".to_owned()],
        certificates: vec!["http://ca.example.test/signer.der".to_owned()],
    }];
    let Reply::RevocationLocations(read) =
        round_trip(&Answer::RevocationLocations((&wanted).into()))
    else {
        panic!("the locations come back as themselves");
    };
    assert_eq!(read, wanted, "every certificate, every location");

    // And the sentences, per page, with the pages named: a status bar under a column that
    // took the first entry for all of them would say one page's refusals about four.
    let first: Vec<String> = vec!["a shading this reader could not draw".to_owned()];
    let second: Vec<String> = vec!["one font".to_owned(), "one image".to_owned()];
    let said = vec![
        viewer_core::PageReports {
            page: 2,
            notes: (&first).into(),
        },
        viewer_core::PageReports {
            page: 5,
            notes: (&second).into(),
        },
    ];
    let Reply::Reports(read) = round_trip(&Answer::Reports(said)) else {
        panic!("reports come back as reports");
    };
    assert_eq!(
        read,
        vec![
            crate::Reported {
                page: 2,
                notes: first,
            },
            crate::Reported {
                page: 5,
                notes: second,
            },
        ]
    );
}

/// One field per control §12.7.5 defines, with no default among them.
///
/// Seven, because §12.7.5.2 splits its own type three ways and Table 226 lets a file state no
/// `/FT` at all. Every flag is the opposite of the standard's default, every `Option` is
/// `Some` and every list has more than one element — see the note on
/// [`a_populated_outline`]: a round trip over defaults would pass with an encoder that wrote
/// nothing.
fn a_populated_form() -> Vec<viewer_core::FormField> {
    use pdf_model::form::{Choice, ChoiceControl, Control, TextControl};
    use pdf_model::view::FieldName;
    use viewer_core::{FormField, FormWidget};

    let widget = |serial: u16, on_state: Option<&str>, export: Option<&str>| FormWidget {
        annotation: ObjectId::new(u32::from(serial), 0),
        quad: [
            f32::from(serial),
            1.0,
            2.0,
            3.0,
            4.0,
            5.0,
            6.0,
            f32::from(serial),
        ],
        on_state: on_state.map(str::to_owned),
        export: export.map(str::to_owned),
        on: on_state.is_some(),
        words_turned: false,
    };
    let field = |name: &str, control: Control, widgets: Vec<FormWidget>| FormField {
        name: FieldName {
            qualified: pdf_model::view::QualifiedName::root("outer").child(name),
            alternative: Some(format!("the {name}")),
        },
        control,
        value: Some(pdf_model::view::ShownValue {
            text: format!("{name}'s value"),
            obscured: false,
        }),
        displayed: Some(format!("{name}'s value, formatted")),
        read_only: true,
        required: true,
        no_export: true,
        widgets,
    };

    vec![
        field(
            "text",
            Control::Text(TextControl {
                multiline: true,
                password: true,
                file_select: true,
                do_not_spell_check: true,
                do_not_scroll: true,
                comb: Some(9),
                max_len: Some(12),
                rich_text: true,
            }),
            vec![widget(40, None, None), widget(41, None, None)],
        ),
        field(
            "choice",
            Control::Choice(ChoiceControl {
                combo: true,
                editable: true,
                multi_select: true,
                do_not_spell_check: true,
                commit_on_selection: true,
                options: vec![
                    Choice {
                        export: Some("r".to_owned()),
                        label: "Red".to_owned(),
                    },
                    Choice {
                        export: None,
                        label: "Blue".to_owned(),
                    },
                ],
                selected: vec![0, 1],
                top: 1,
            }),
            vec![widget(42, None, None)],
        ),
        field(
            "box",
            Control::CheckBox { on: true },
            vec![widget(43, Some("Yes"), Some("yes"))],
        ),
        field(
            "radio",
            Control::RadioButton {
                on: true,
                no_toggle_to_off: true,
                in_unison: true,
            },
            vec![
                widget(44, Some("visa"), Some("Visa")),
                widget(45, None, None),
            ],
        ),
        field("push", Control::PushButton, vec![widget(46, None, None)]),
        field("sign", Control::Signature, vec![widget(47, None, None)]),
        field("odd", Control::Unstated, vec![widget(48, None, None)]),
    ]
}

/// Encodes an answer and reads it back, failing loudly rather than returning a `Result`.
/// A language run a host could not slice its text by is refused where the confined side's word is
/// read (ADR 8950): an offset inside a character, one that does not rise, and a first run that
/// does not start the text would each put a host's slice in the wrong place or in the middle of a
/// code point.
#[test]
fn a_language_run_a_host_could_not_slice_by_is_refused() {
    use viewer_core::{AccessibilityNode, Character, TextLine};
    let line = |languages: Vec<(usize, String)>| TextLine {
        text: "né".to_owned(),
        characters: vec![
            Character {
                bytes: 1,
                bounds: [0.0, 0.0, 4.0, 10.0],
            },
            Character {
                bytes: 2,
                bounds: [4.0, 0.0, 8.0, 10.0],
            },
        ],
        languages,
    };
    let page = |name_languages: Vec<(usize, String)>, lines: Vec<TextLine>| {
        vec![viewer_core::PageStructure {
            page: 0,
            nodes: vec![AccessibilityNode {
                parent: None,
                role: "TD".to_owned(),
                standard: Ok(pdf_model::structure::StandardType::TableData),
                name: "né".to_owned(),
                substituted: false,
                titled: false,
                language: None,
                name_languages,
                quads: Vec::new(),
                header_scope: None,
                cell: None,
                summary: None,
                short: None,
                bounds: None,
                allocation: None,
                artifact: None,
                print_field: None,
                control: None,
                field_flags: viewer_core::FieldFlags::default(),
                value: None,
                value_lines: Vec::new(),
                annotation: None,
                annotation_place: None,
                link_target: None,
                headers: Vec::new(),
                continues_a_list: false,
                continued_from: None,
                interleaving: Vec::new(),
                lines,
                drawn: Some([0.0, 0.0, 20.0, 10.0]),
                enclosed_a_refusal: false,
                decoration: pdf_model::structure::TextDecoration::None,
                decoration_colour: None,
                position: pdf_model::structure::TextPosition::Normal,
                alignment: None,
                background: None,
            }],
            widgets: Vec::new(),
            tagging: viewer_core::Tagging::Reached,
            drawn: None,
            cut: viewer_core::StructureCut::default(),
        }]
    };
    let reads = |pages: Vec<viewer_core::PageStructure>| {
        let encoded = encode_answer(&Answer::Accessibility(pages), &Marks::default())
            .expect("this answer crosses");
        decode_answer(&encoded).is_ok()
    };
    let french = |at: usize| (at, "fr".to_owned());
    // Positive control: runs on character boundaries, rising from 0, cross.
    assert!(reads(page(
        vec![french(0), (1, String::new())],
        vec![line(vec![french(0), (1, String::new())])]
    )));
    for bad in [vec![french(2)], vec![french(1)], vec![french(0), french(0)]] {
        assert!(!reads(page(bad.clone(), Vec::new())), "name runs {bad:?}");
        assert!(
            !reads(page(Vec::new(), vec![line(bad.clone())])),
            "line runs {bad:?}"
        );
    }
}

fn round_trip(answer: &Answer<'_>) -> Reply {
    let encoded = encode_answer(answer, &Marks::default()).expect("this answer crosses");
    decode_answer(&encoded).expect("what was written reads back")
}

/// §12.10's position crosses in each of Table 269's `/DCS` shapes — none named, degrees, an
/// easting and a northing in the system's own unit, and the refusal's sentence — and a
/// point that is refused crosses as its sentence (ADRs 1593, 1678).
#[test]
fn a_located_point_crosses_in_every_display_shape() {
    use pdf_model::geospatial::{Displayed, GeographicPosition};
    let at = |display| viewer_core::Located::At {
        latitude: 47.5,
        longitude: 9.0,
        display,
        departure: 0.000_25,
    };
    for located in [
        None,
        Some(at(None)),
        Some(at(Some(Ok(Displayed::Geographic(GeographicPosition {
            latitude: 47.5,
            longitude: -0.5,
        }))))),
        Some(at(Some(Ok(Displayed::Projected {
            easting: 500_000.0,
            northing: 5_260_729.733,
            unit: "US survey foot".to_owned(),
            metres_per_unit: 1200.0 / 3937.0,
        })))),
        Some(at(Some(Err("the datums differ".to_owned())))),
        Some(viewer_core::Located::Refused(
            "the points are shaped as degrees".to_owned(),
        )),
    ] {
        let traced = pdf_model::measurement::Traced::default();
        let reply = round_trip(&Answer::Measured {
            traced: traced.clone(),
            located: located.clone(),
        });
        assert_eq!(
            reply,
            Reply::Measured {
                traced: Box::new(traced),
                located,
            }
        );
    }
}

/// Whether text is under a point, both ways round: a host on this side of the pipe chooses its
/// cursor from the same flag a host beside the viewer reads (ADR 2856).
#[test]
fn whether_text_is_under_a_point_crosses_both_ways() {
    for over in [true, false] {
        let Reply::OverText(read) = round_trip(&Answer::OverText(over)) else {
            panic!("the flag comes back as itself");
        };
        assert_eq!(read, over, "the flag changed on the way through");
    }
}

/// §12.2's `/PickTrayByPDFSize` chooses a sheet from a page's size, and the worker is the side that
/// knows it: the size crosses whole, and a size no sheet could have is refused rather than handed
/// to a print system (ADR 2919).
#[test]
fn a_printed_pages_size_crosses_and_an_impossible_one_does_not() {
    let size = Size::new(595.0, 842.0);
    let Reply::PrintSize(read) = round_trip(&Answer::PrintSize(size)) else {
        panic!("a printed page's size comes back as one");
    };
    assert_eq!(
        read, size,
        "a printed page's size changed on the way through"
    );
    for impossible in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let encoded = encode_answer(
            &Answer::PrintSize(Size::new(impossible, 842.0)),
            &Marks::default(),
        )
        .expect("the encoder carries what it is handed");
        assert!(
            decode_answer(&encoded).is_err(),
            "a width of {impossible} is not a sheet's, so the window refuses it"
        );
    }
}

/// A page's cut is a word of eight flags, and a word with a bit this side never writes is refused
/// rather than read as a page read whole (ADR 8974).
#[test]
fn a_cut_with_a_bit_no_build_writes_is_refused() {
    let page = |cut: viewer_core::StructureCut| {
        vec![viewer_core::PageStructure {
            page: 0,
            nodes: Vec::new(),
            widgets: Vec::new(),
            tagging: viewer_core::Tagging::Unreached { marked: false },
            drawn: None,
            cut,
        }]
    };
    let every = viewer_core::StructureCut {
        depth: true,
        nodes: true,
        children: true,
        page_route: true,
        recovered: true,
        options: true,
        table_rows: true,
        field_text: true,
        cell_headers: true,
        stated_text: true,
    };
    let mut encoded = encode_answer(&Answer::Accessibility(page(every)), &Marks::default())
        .expect("this answer crosses");
    assert_eq!(
        encoded.last_chunk(),
        Some(&0b11_1111_1111_u32.to_be_bytes()),
        "the cut is the page's last word"
    );
    let Ok(Reply::Accessibility(read)) = decode_answer(&encoded) else {
        panic!("every flag at once crosses");
    };
    assert_eq!(read.first().map(|page| page.cut), Some(every));
    if let Some(last) = encoded.last_chunk_mut() {
        *last = (1_u32 << 10).to_be_bytes();
    }
    assert!(
        decode_answer(&encoded).is_err(),
        "an eleventh flag is no cut this build knows"
    );
}

/// An element with a role and nothing else said of it but its language.
pub(super) fn a_node(parent: Option<usize>) -> viewer_core::AccessibilityNode {
    viewer_core::AccessibilityNode {
        parent,
        role: "Document".to_owned(),
        standard: Ok(pdf_model::structure::StandardType::Document),
        name: String::new(),
        substituted: false,
        titled: false,
        language: Some("en-GB".to_owned()),
        name_languages: Vec::new(),
        quads: Vec::new(),
        header_scope: None,
        cell: None,
        summary: None,
        short: None,
        bounds: None,
        allocation: None,
        artifact: None,
        print_field: None,
        control: None,
        field_flags: viewer_core::FieldFlags::default(),
        value: None,
        value_lines: Vec::new(),
        annotation: None,
        annotation_place: None,
        link_target: None,
        headers: Vec::new(),
        continues_a_list: false,
        continued_from: None,
        interleaving: Vec::new(),
        lines: Vec::new(),
        drawn: None,
        enclosed_a_refusal: false,
        decoration: pdf_model::structure::TextDecoration::None,
        decoration_colour: None,
        position: pdf_model::structure::TextPosition::Normal,
        alignment: None,
        background: None,
    }
}
