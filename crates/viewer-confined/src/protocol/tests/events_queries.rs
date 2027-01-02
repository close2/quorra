//! Every event and every question, round-tripped.

use super::*;

/// Every event that crosses, encoded and read back.
#[expect(
    clippy::too_many_lines,
    reason = "test code: one fixture per variant of a `viewer-core` enum, and the count is \
                  that enum's"
)]
#[test]
fn every_carried_event_round_trips() {
    let document = DocumentId(2);
    let events = vec![
        Event::Opened {
            document,
            pages: 1023,
        },
        Event::OpenFailed {
            document,
            reason: "unsupported encryption".to_owned(),
        },
        Event::PasswordRequired { document },
        Event::RecipientRequired { document },
        Event::Closed(document),
        Event::ListOpens {
            document,
            field: "Lines.Choice".into(),
        },
        Event::PageChanged {
            document,
            index: 3,
            label: Some("iv".to_owned()),
            of: 5,
            section: None,
        },
        Event::Damage(Rect {
            min: Point::new(0.0, 1.0),
            max: Point::new(2.0, 3.0),
        }),
        Event::Searched {
            document,
            found: Some(Found {
                page: 7,
                range: (12, 30),
            }),
            remaining: 0,
            wrapped: true,
        },
        Event::Searched {
            document,
            found: None,
            remaining: 1022,
            wrapped: false,
        },
        Event::OpenUri {
            document,
            uri: "https://example.invalid/".to_owned(),
        },
        Event::NeedsFile {
            document,
            purpose: Purpose::ImportData,
            name: "data.fdf".to_owned(),
            beside: false,
            number: viewer_core::QuestionNumber::new(1),
        },
        Event::NeedsFile {
            document,
            purpose: Purpose::TargetRoot,
            name: "target.pdf".to_owned(),
            beside: false,
            number: viewer_core::QuestionNumber::new(2),
        },
        Event::NeedsFile {
            document,
            purpose: Purpose::RemoteDocument,
            name: "chapter2.pdf".to_owned(),
            beside: true,
            number: viewer_core::QuestionNumber::new(3),
        },
        Event::NeedsFile {
            document,
            purpose: Purpose::NamedPage,
            name: "library.pdf".to_owned(),
            beside: false,
            number: viewer_core::QuestionNumber::new(4),
        },
        Event::NeedsFile {
            document,
            purpose: Purpose::ThreadDocument,
            name: "articles.pdf".to_owned(),
            beside: false,
            number: viewer_core::QuestionNumber::new(5),
        },
        Event::NeedsFile {
            document,
            purpose: Purpose::LaunchDocument,
            name: "file1.pdf".to_owned(),
            beside: true,
            number: viewer_core::QuestionNumber::new(6),
        },
        // §12.8.3.4.4: each of the three commitments and the three specification shapes.
        Event::SignaturePoliciesPublished {
            document,
            policies: vec![
                pdf_signature::policy::PublishedPolicy {
                    identifier: "2.16.724.1.3.1.1.2.1.9".to_owned(),
                    url: "https://sede.060.gob.es/politica_de_firma_anexo_1.pdf".to_owned(),
                    commitment: pdf_signature::policy::Commitment::Stated {
                        digest: pdf_signature::cms::Digest::Sha1,
                        value: vec![0x5a; 20],
                    },
                    specification: None,
                },
                pdf_signature::policy::PublishedPolicy {
                    identifier: "1.2.3".to_owned(),
                    url: "http://127.0.0.1/p.pdf".to_owned(),
                    commitment: pdf_signature::policy::Commitment::UnderAnotherFunction {
                        algorithm: "1.2.840.113549.2.5".to_owned(),
                    },
                    specification: Some(pdf_signature::policy::Specification::ObjectIdentifier(
                        "0.4.0.19122.2.1".to_owned(),
                    )),
                },
                pdf_signature::policy::PublishedPolicy {
                    identifier: "1.2.4".to_owned(),
                    url: "http://127.0.0.1/q.pdf".to_owned(),
                    commitment: pdf_signature::policy::Commitment::NotKnown,
                    specification: Some(pdf_signature::policy::Specification::Uri(
                        "http://127.0.0.1/spec".to_owned(),
                    )),
                },
            ],
        },
        Event::Transition {
            document,
            transition: Transition {
                style: Style::Fly,
                duration: 1.5,
                dimension: Dimension::Vertical,
                motion: Motion::Outward,
                direction: Direction::Degrees(315.0),
                scale: 0.5,
                opaque: true,
            },
        },
        Event::Transition {
            document,
            transition: Transition {
                style: Style::Unrecognised(Name::new(b"Swirl".to_vec())),
                duration: 1.0,
                dimension: Dimension::Horizontal,
                motion: Motion::Inward,
                direction: Direction::None,
                scale: 1.0,
                opaque: false,
            },
        },
        Event::AskingToRunScripts {
            document,
            script: "the calculate script of Total".to_owned(),
            first_line: "event.value = 1;".to_owned(),
            number: viewer_core::QuestionNumber::new(7),
        },
        Event::ScriptAsking {
            document,
            number: viewer_core::QuestionNumber::new(8),
            question: viewer_core::ScriptQuestion::Alert {
                message: "Submit now?".to_owned(),
                icon: viewer_core::AlertIcon::Question,
                buttons: viewer_core::AlertButtons::YesNoCancel,
                title: Some("Form".to_owned()),
            },
        },
        Event::ScriptAsking {
            document,
            number: viewer_core::QuestionNumber::new(9),
            question: viewer_core::ScriptQuestion::Response {
                question: "Your name?".to_owned(),
                title: None,
                default: "Ada".to_owned(),
                label: Some("Name".to_owned()),
                password: true,
            },
        },
        Event::Dirty {
            document,
            dirty: true,
        },
        Event::Saved {
            document,
            save: viewer_core::SaveNumber::new(0x0102_0304_0506_0708),
            bytes: b"%PDF-2.0 ...".to_vec(),
        },
        Event::Appended {
            document,
            save: viewer_core::SaveNumber::new(0x0102_0304_0506_0708),
            update: viewer_core::Appended {
                prefix: viewer_core::Prefix {
                    length: 67_109_609,
                    digest: std::array::from_fn(|at| u8::try_from(at).expect("32 of them")),
                },
                section: b"\n4 0 obj\n<< >>\nendobj\n".to_vec(),
            },
        },
        // Each cipher a document's own handler can name, and none (ADR 4331).
        Event::FreshCopyOffered {
            document,
            refusal: "no update keys this file the same way".to_owned(),
            carried: Some(viewer_core::HandlerCipher::Rc4 { key_bits: 40 }),
        },
        Event::FreshCopyOffered {
            document,
            refusal: String::new(),
            carried: Some(viewer_core::HandlerCipher::Aes128),
        },
        Event::FreshCopyOffered {
            document,
            refusal: String::new(),
            carried: Some(viewer_core::HandlerCipher::Aes256),
        },
        Event::FreshCopyOffered {
            document,
            refusal: String::new(),
            carried: None,
        },
        Event::FreshCopy {
            document,
            save: viewer_core::SaveNumber::new(0x0102_0304_0506_0708),
            bytes: b"%PDF-1.4 ...".to_vec(),
        },
        // §13.2.4.2's three places a clip's data can be, each on the wire.
        Event::Media {
            document,
            content_type: Some("video/mp4".to_owned()),
            media: viewer_core::Media::Embedded {
                name: "clip.mp4".to_owned(),
                bytes: b"moov".to_vec(),
            },
            sound: None,
        },
        // §13.3's own samples beside the written file, Table 305's four entries on the wire.
        Event::Media {
            document,
            content_type: Some("audio/vnd.wave; codec=7".to_owned()),
            media: viewer_core::Media::Embedded {
                name: "sound.wav".to_owned(),
                bytes: b"RIFF".to_vec(),
            },
            sound: Some(Box::new(viewer_core::SoundData {
                recording: viewer_core::Recording::Samples {
                    format: pdf_model::media::SampleFormat {
                        rate: 8000,
                        channels: 2,
                        bits: 8,
                        encoding: pdf_model::media::Encoding::ALaw,
                    },
                    data: b"ab".to_vec(),
                },
                playing: pdf_model::media::Playing {
                    level: 0.5,
                    duration: pdf_model::media::SimpleDuration::Seconds(1.25),
                    repeat: 0.0,
                    synchronous: true,
                    fit: pdf_model::media::Fit::Slice,
                    controls: true,
                    quarter_turns: 3,
                    backward: true,
                    palindrome: true,
                    ..pdf_model::media::Playing::default()
                },
                screen: None,
                rendition: None,
                window: None,
            })),
        },
        // A rendition's WAVE clip playing in its screen annotation's rectangle (ADR 3407).
        Event::Media {
            document,
            content_type: Some("audio/wav".to_owned()),
            media: viewer_core::Media::Embedded {
                name: "chime.wav".to_owned(),
                bytes: b"RIFF".to_vec(),
            },
            sound: Some(Box::new(viewer_core::SoundData {
                recording: viewer_core::Recording::Wave(b"RIFF".to_vec()),
                playing: pdf_model::media::Playing::default(),
                screen: Some(viewer_core::Screen {
                    annotation: ObjectId::new(4, 0),
                    background: pdf_model::media::Background {
                        colour: [1.0, 0.5, 0.0],
                        opacity: 0.25,
                    },
                }),
                rendition: Some(viewer_core::Associated {
                    annotation: ObjectId::new(4, 0),
                    or_resume: true,
                    snapshot: true,
                }),
                window: None,
            })),
        },
        // A clip's pictures in a floating window and in a full-screen one (ADR 3587).
        Event::Media {
            document,
            content_type: Some("video/mp4".to_owned()),
            media: viewer_core::Media::Embedded {
                name: "clip.mp4".to_owned(),
                bytes: b"ftyp".to_vec(),
            },
            sound: Some(Box::new(viewer_core::SoundData {
                recording: viewer_core::Recording::Mp4Video(b"ftyp".to_vec()),
                playing: pdf_model::media::Playing::default(),
                screen: None,
                rendition: None,
                window: Some(pdf_model::media::Window {
                    kind: pdf_model::media::WindowKind::Floating(pdf_model::media::Floating {
                        size: (320, 240),
                        relative: pdf_model::media::Relative::Monitor,
                        position: pdf_model::media::Position::of_value(7).expect("listed"),
                        offscreen: pdf_model::media::Offscreen::NonViable,
                        title_bar: false,
                        user_close: true,
                        resize: pdf_model::media::Resize::KeepingAspect,
                        title: Some("A clip".to_owned()),
                        held_within: Some((-18, 18)),
                    }),
                    monitor: pdf_model::media::MonitorSpecifier::ColourDepth,
                    colour: [0.0, 0.5, 1.0],
                }),
            })),
        },
        Event::Media {
            document,
            content_type: Some("video/mp4".to_owned()),
            media: viewer_core::Media::Embedded {
                name: "clip.mp4".to_owned(),
                bytes: b"ftyp".to_vec(),
            },
            sound: Some(Box::new(viewer_core::SoundData {
                recording: viewer_core::Recording::Mp4Video(b"ftyp".to_vec()),
                playing: pdf_model::media::Playing::default(),
                screen: None,
                rendition: None,
                window: Some(pdf_model::media::Window {
                    kind: pdf_model::media::WindowKind::FullScreen,
                    monitor: pdf_model::media::MonitorSpecifier::Width,
                    colour: [0.0, 0.0, 0.0],
                }),
            })),
        },
        // §13.4's poster retrieved from the movie file (ADR 3609).
        Event::Poster {
            document,
            annotation: ObjectId::new(6, 0),
            movie: b"ftypmoov".to_vec(),
            fit: pdf_model::media::Fit::Meet,
            quarter_turns: 1,
        },
        // §12.6.4.14's three operations on an associated rendition (ADR 3433).
        Event::OperateMedia {
            document,
            annotation: ObjectId::new(4, 0),
            operation: viewer_core::MediaOperation::Stop,
        },
        Event::OperateMedia {
            document,
            annotation: ObjectId::new(4, 0),
            operation: viewer_core::MediaOperation::Pause,
        },
        Event::OperateMedia {
            document,
            annotation: ObjectId::new(5, 1),
            operation: viewer_core::MediaOperation::Resume,
        },
        Event::Media {
            document,
            content_type: None,
            media: viewer_core::Media::Url("https://example.org/clip.mp4".to_owned()),
            sound: None,
        },
        Event::Media {
            document,
            content_type: Some("audio/mpeg".to_owned()),
            media: viewer_core::Media::File("clip.mp3".to_owned()),
            sound: None,
        },
        Event::Extracted {
            document,
            asked: Extraction::Asked,
            name: "readme.txt".to_owned(),
            bytes: b"hello".to_vec(),
            fragment: None,
        },
        // Both of §O.2.1's provenances on the wire, because the byte that carries them is what
        // lets the host on the other side decline one and write the other.
        Event::Extracted {
            document,
            asked: Extraction::Fragment,
            name: "readme.txt".to_owned(),
            bytes: b"hello".to_vec(),
            // §O.2.1's remainder, on the wire: `#ef=readme.txt&page=3` is the case the far
            // side has to be able to carry out rather than only to be told about.
            fragment: Some("page=3".to_owned()),
        },
        Event::Refused {
            document,
            operation: Operation::Annotate,
            notes: vec!["this document's author certified it".to_owned()],
        },
        // The *ask* and *warn* levels' events and the list moving (ADR 0814).
        Event::Asking {
            document,
            operation: Operation::Modify,
            notes: vec!["bit 4 is clear".to_owned(), "and /P 1".to_owned()],
            number: viewer_core::QuestionNumber::new(10),
        },
        Event::Warned {
            document,
            operation: Operation::Extract,
            notes: Vec::new(),
        },
        Event::AttachmentsChanged { document },
        Event::PagesRearranged {
            document,
            went: vec![Some(1), None, Some(0)],
        },
        // A named place, and a structure element's page with a view of its own (Table 203).
        Event::ReachedElsewhere {
            document,
            into: DocumentId(8),
            link: Box::new(pdf_model::action::RemoteGoTo {
                file: pdf_model::action::TargetRoot::Url {
                    url: "https://example.org/a.pdf".to_owned(),
                    relative: false,
                },
                destination: pdf_syntax::Object::String(b"here".to_vec().into()),
                structure_destination: Some(b"id".to_vec()),
                structure_view: Some(pdf_model::destination::View::Fit),
                new_window: None,
                act: pdf_model::action::RemoteAct::Launch,
            }),
        },
        Event::LayersChanged { document },
        Event::PassedNoEdit { document },
        Event::HeldInPlace {
            document,
            by: viewer_core::HeldBy::Later(viewer_core::Moment { edits: 7, acts: 1 }),
        },
        Event::HeldInPlace {
            document,
            by: viewer_core::HeldBy::AScript,
        },
        Event::HeldInPlace {
            document,
            by: viewer_core::HeldBy::ItsReach,
        },
        Event::HeldInPlace {
            document,
            by: viewer_core::HeldBy::NoChange,
        },
        Event::HeldInPlace {
            document,
            by: viewer_core::HeldBy::Gone,
        },
        // §12.7.6.2. `owed` is deliberately empty on the far side — `interact::perform` has
        // already sent those sentences as an `Event::Reported`, so the encoder drops them
        // rather than have a host print them twice, and this pins that rather than hiding
        // it: an `owed` built here would come back empty and fail the comparison.
        Event::Submit {
            document,
            submission: Box::new(Submission {
                url: "https://example.invalid/cgi?x=1".to_owned(),
                method: Method::Post,
                format: Format::Fdf,
                media_type: "application/fdf".to_owned(),
                body: b"%FDF-1.2\n".to_vec(),
                fields: 3,
                owed: vec![
                    "one thing the form asked for".to_owned(),
                    "another".to_owned(),
                ],
            }),
        },
        Event::Submit {
            document,
            submission: Box::new(Submission {
                url: "https://example.invalid/cgi".to_owned(),
                method: Method::Get,
                format: Format::HtmlForm,
                media_type: "multipart/form-data; boundary=quorra-form-data-0".to_owned(),
                body: Vec::new(),
                fields: 0,
                owed: Vec::new(),
            }),
        },
        // XFA 3.3 page 859's two XML packagings a hybrid form's own `submit` asks for (ADR 2771).
        Event::Submit {
            document,
            submission: Box::new(Submission {
                url: "https://example.invalid/xdp".to_owned(),
                method: Method::Post,
                format: Format::Xdp,
                media_type: "application/vnd.adobe.xdp+xml".to_owned(),
                body: b"<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"/>".to_vec(),
                fields: 0,
                owed: Vec::new(),
            }),
        },
        Event::Submit {
            document,
            submission: Box::new(Submission {
                url: "https://example.invalid/xml".to_owned(),
                method: Method::Post,
                format: Format::Xml,
                media_type: "text/xml".to_owned(),
                body: b"<form1/>".to_vec(),
                fields: 0,
                owed: Vec::new(),
            }),
        },
        Event::Reported {
            document,
            page: Some(0),
            notes: vec!["one".to_owned(), "two".to_owned()],
        },
        Event::Reported {
            document,
            page: None,
            notes: Vec::new(),
        },
    ];
    for event in &events {
        let encoded = encode_event(event).unwrap();
        let read = decode_event(&encoded).unwrap();
        assert_eq!(
            format!("{read:?}"),
            format!("{event:?}"),
            "an event changed on the way through"
        );
    }
}

/// ISO 19005's grant crosses with its document, target and profile and without the bytes, which
/// the window reads from the file it holds (ADR 4444).
#[test]
fn a_conversion_s_grant_crosses_without_the_document_s_bytes() {
    let asked = viewer_core::Archiving {
        target: pdf_archive::Target::parse("2b").expect("a target"),
        profile: "at-least-a-scan".to_owned(),
    };
    let sent = Event::Archiving {
        document: DocumentId(7),
        bytes: b"%PDF-1.7 the document".to_vec().into(),
        asked: asked.clone(),
    };
    let wire = encode_event(&sent).expect("carried");
    assert!(
        !wire.windows(b"%PDF".len()).any(|window| window == b"%PDF"),
        "the bytes stayed on the worker's side"
    );
    match decode_event(&wire).expect("decoded") {
        Event::Archiving {
            document,
            bytes,
            asked: read,
        } => {
            assert_eq!(document, DocumentId(7));
            assert_eq!(read, asked);
            assert_eq!(bytes.len(), 0);
        }
        other => panic!("{other:?}"),
    }
}

/// The two messages that do not cross, refused by name rather than dropped.
///
/// This is the property the whole module is built around: a message that stays on one side
/// is an error a caller can read, because a boundary that silently swallowed one would be
/// indistinguishable from a viewer that did nothing.
#[test]
fn the_two_messages_that_stay_where_they_are_say_so() {
    // A real render request, with the token the viewer gave it: that is the confined process's own
    // bookkeeping, which has no business on the wire.
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
    )
    .unwrap();
    let mut viewer = viewer_core::Viewer::new(400, 500, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request.clone()),
            _ => None,
        })
        .unwrap();

    let refused = encode_command(&Command::RenderReady {
        token: request.token,
        rendered: viewer_core::Rendered::Presented,
    })
    .unwrap_err();
    assert_eq!(refused.message, "Command::RenderReady");

    let refused = encode_event(&Event::NeedsRender(request)).unwrap_err();
    assert_eq!(refused.message, "Event::NeedsRender");
}

/// Every question `viewer-core` states, encoded and read back.
///
/// **Every one crosses** (ADR 0223), so there is no list of questions refused by name. All of
/// them are here, written out rather than generated, so that a question added to `viewer-core`
/// makes `encode_query`'s match fail to compile and somebody then notices there is no round
/// trip for it.
#[test]
fn every_query_is_carried() {
    let carried = [
        Query::PageCount,
        Query::CurrentPage,
        Query::PageGeometry(2),
        Query::PageLabel(2),
        Query::LinkAt((3.0, 4.0)),
        Query::TextAt((3.0, 4.0)),
        Query::FieldAt((3.0, 4.0)),
        Query::Caret {
            at: (3.0, 4.0),
            offset: 5,
        },
        Query::Offset {
            at: (3.0, 4.0),
            point: (11.0, 12.0),
        },
        Query::FieldSelection {
            at: (3.0, 4.0),
            from: 2,
            to: 6,
        },
        Query::FreeTextAt { at: (3.0, 4.0) },
        Query::Dirty,
        Query::SaveReadsTypingLanguage,
        Query::TimerDue,
        Query::Find("needle"),
        Query::Selection,
        Query::LogicalSelection,
        Query::Focus,
        Query::Screen(ObjectId::new(7, 0)),
        Query::Annotation(viewer_core::Holding::At((3.0, 4.0))),
        Query::Annotation(viewer_core::Holding::Object(ObjectId::new(7, 0))),
        Query::Highlight,
        Query::Frame,
        Query::Reports,
        Query::TrustedListReferences,
        Query::RevocationLocations,
        Query::Outline,
        Query::Layers,
        Query::HiddenAnnotations,
        Query::Attachments,
        Query::ExternalFiles,
        Query::Collection,
        Query::Articles,
        Query::Thumbnail(7),
        Query::AttachmentPreview("<3>report.pdf"),
        Query::PrintPage(7),
        Query::PrintSize(7),
        Query::Measure(&[[3.0, 4.0], [11.0, 12.0], [1.0, 2.0]]),
        Query::Properties,
        Query::Opening,
        Query::Preferences,
        Query::Popups,
        Query::Fields,
        Query::AccessibilityTree,
        Query::Readback,
        Query::View,
        Query::Text,
    ];
    assert_eq!(carried.len(), 47, "every question `viewer-core` states");
    for query in carried {
        let encoded = encode_query(query).unwrap();
        let read = decode_query(&encoded).unwrap();
        assert_eq!(
            format!("{:?}", read.as_query()),
            format!("{query:?}"),
            "a query changed on the way through"
        );
    }
}
