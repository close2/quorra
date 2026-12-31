//! A signature's signed revision, shown as a read-only document of its own
//! (`doc/questions/A1198`, ADR 3992).
//!
//! ISO 32000-2 §12.8.1 NOTE 1: "if the signature is valid, the state of the document can be
//! recreated as it existed at the time of signing", because §7.5.6 appends every update and the
//! signed bytes stay a prefix of the file. The fixture is two revisions: the first draws `Signed`
//! and is covered by a signature's `/ByteRange` up to its `%%EOF`, and the second, an incremental
//! update, replaces the page's content stream with one drawing `Changed`. Whether the signature
//! verifies is not this test's subject: the revision is the prefix the byte range names.

#![expect(
    clippy::panic,
    reason = "a test asserts; a failed assertion is the point"
)]

use viewer_core::{Answer, Command, DocumentId, Event, Query, Viewer, Zoom};

/// The two-revision document.
const CURRENT: DocumentId = DocumentId(1);
/// The view of its signed revision.
const AS_SIGNED: DocumentId = DocumentId(2);

/// The fixture's bytes: a signed first revision and an update after it.
fn two_revisions() -> Vec<u8> {
    let first_content = "BT /F1 12 Tf 20 100 Td (Signed) Tj ET";
    let contents_hex = "0".repeat(64);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /Font << /F1 7 0 R >> >> /Annots [5 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{first_content}\nendstream",
            first_content.len()
        ),
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Sig1) /Rect [0 0 0 0] /P 3 0 R /V 6 0 R \
         /F 132 >>"
            .to_owned(),
        format!(
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /Name (Jane Doe) \
             /M (D:20261128000000Z) /ByteRange [0 AAAAAAAAAA BBBBBBBBBB CCCCCCCCCC] \
             /Contents <{contents_hex}> >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut out: Vec<u8> = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let first_xref = out.len();
    out.extend_from_slice(
        format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        )
        .as_bytes(),
    );
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{first_xref}\n%%EOF\n",
            objects.len().saturating_add(1)
        )
        .as_bytes(),
    );
    // §12.8.1's byte range: everything but the `/Contents` value, delimiters included, up to the
    // end of the first revision's `%%EOF` line.
    let text = String::from_utf8_lossy(&out).into_owned();
    let opening = text
        .find(&format!("<{contents_hex}>"))
        .unwrap_or_else(|| panic!("the value"));
    let closing = opening.saturating_add(contents_hex.len()).saturating_add(2);
    let end = out.len();
    let patched = text
        .replacen("AAAAAAAAAA", &format!("{opening:010}"), 1)
        .replacen("BBBBBBBBBB", &format!("{closing:010}"), 1)
        .replacen(
            "CCCCCCCCCC",
            &format!("{:010}", end.saturating_sub(closing)),
            1,
        );
    let mut out = patched.into_bytes();
    assert_eq!(out.len(), end, "the byte range is patched in place");

    // §7.5.6's incremental update: the page's content replaced, a new section appended.
    let second_content = "BT /F1 12 Tf 20 100 Td (Changed) Tj ET";
    let replaced = out.len();
    out.extend_from_slice(
        format!(
            "4 0 obj\n<< /Length {} >>\nstream\n{second_content}\nendstream\nendobj\n",
            second_content.len()
        )
        .as_bytes(),
    );
    let second_xref = out.len();
    out.extend_from_slice(
        format!(
            "xref\n0 1\n0000000000 65535 f \n4 1\n{replaced:010} 00000 n \ntrailer\n<< /Size 8 \
             /Root 1 0 R /Prev {first_xref} >>\nstartxref\n{second_xref}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

/// The signed state can be had as a file: the bytes the signature's range ends with, and not one more.
#[test]
fn a_signed_state_gives_the_bytes_that_were_signed() {
    let bytes = two_revisions();
    let mut viewer = Viewer::new(400, 400, 1.0);
    for command in [
        Command::Open {
            id: CURRENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        },
        Command::OpenSignedRevision {
            id: AS_SIGNED,
            of: CURRENT,
            signature: 0,
        },
    ] {
        viewer.handle(command).for_each(drop);
    }
    assert!(viewer.as_it_was(CURRENT).is_none(), "it is as it is");
    let was = viewer
        .as_it_was(AS_SIGNED)
        .map(|was| was.whole().map(<[u8]>::to_vec));
    // The first revision ends with its `%%EOF` line, and the range with it.
    let text = String::from_utf8_lossy(&bytes);
    let end = text.find("%%EOF\n").map(|at| at.saturating_add(6));
    assert_eq!(was, end.map(|end| Ok(bytes[..end].to_vec())));
}

/// The text of the page on the screen of the focused document.
fn shown_text(viewer: &Viewer) -> String {
    let Answer::Text(pages) = viewer.query(Query::Text) else {
        panic!("an open document answers with its text");
    };
    pages.into_iter().map(|page| page.text).collect()
}

/// A signed file that goes on behind its signature is given to be compared, once its report was
/// answered; its signed state is not, which ends where the signature does (ADR 11436).
#[test]
fn a_file_is_compared_where_something_stands_behind_a_signature() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let bytes = two_revisions();
    viewer
        .handle(Command::Open {
            id: CURRENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    assert!(viewer.file_to_compare(CURRENT).is_none(), "nothing before");
    viewer.handle(Command::Report).for_each(drop);
    let file = viewer.file_to_compare(CURRENT);
    assert_eq!(file.map(|file| file.len()), Some(bytes.len()));

    viewer
        .handle(Command::OpenSignedRevision {
            id: AS_SIGNED,
            of: CURRENT,
            signature: 0,
        })
        .for_each(drop);
    viewer.handle(Command::Report).for_each(drop);
    assert!(viewer.file_to_compare(AS_SIGNED).is_none());
    assert!(viewer.file_to_compare(DocumentId(9)).is_none());
}

/// The signature is named, its revision opens as a document of its own drawn by the ordinary page
/// path, and that page differs from the current revision's where the update changed it.
#[test]
fn a_signatures_signed_revision_opens_and_shows_the_page_as_signed() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: CURRENT,
            bytes: two_revisions().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    assert!(
        shown_text(&viewer).contains("Changed"),
        "the current revision"
    );
    let Answer::Signatures(named) = viewer.query(Query::Signatures) else {
        panic!("an open document answers with its signatures");
    };
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(
        named[0].contains("signature 1") && named[0].contains("Jane Doe"),
        "{named:?}"
    );

    let events: Vec<Event> = viewer
        .handle(Command::OpenSignedRevision {
            id: AS_SIGNED,
            of: CURRENT,
            signature: 0,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { document, .. } if *document == AS_SIGNED)),
        "{events:?}"
    );
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Reported { document, notes, .. }
                if *document == AS_SIGNED
                    && notes.iter().any(|note| note.contains("Jane Doe") && note.contains("can be \
                        read and not changed"))
        )),
        "{events:?}"
    );
    let signed = shown_text(&viewer);
    assert!(
        signed.contains("Signed") && !signed.contains("Changed"),
        "{signed}"
    );

    viewer.handle(Command::Focus(CURRENT)).for_each(drop);
    assert!(
        shown_text(&viewer).contains("Changed"),
        "the current revision is unchanged"
    );
}

/// The view is read-only: a save is refused and names why, whatever the reader's levels.
#[test]
fn a_signed_revision_refuses_a_save() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: CURRENT,
            bytes: two_revisions().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::OpenSignedRevision {
            id: AS_SIGNED,
            of: CURRENT,
            signature: 0,
        })
        .for_each(drop);
    let events: Vec<Event> = viewer.handle(Command::Save).collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Refused { document, notes, .. }
                if *document == AS_SIGNED && notes.iter().any(|note| note.contains("read-only"))
        )),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Saved { .. })),
        "{events:?}"
    );
}

/// A signature that is not there is said, and nothing opens.
#[test]
fn a_signature_the_document_does_not_carry_opens_nothing() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: CURRENT,
            bytes: two_revisions().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::OpenSignedRevision {
            id: AS_SIGNED,
            of: CURRENT,
            signature: 3,
        })
        .collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::OpenFailed { document, reason } if *document == AS_SIGNED && reason.contains("1 signature")
        )),
        "{events:?}"
    );
}

/// A later revision that takes the signature out of the form does not take it out of the list.
///
/// ISO 32000-2 §7.5.6 has an update appended, "leaving its original contents intact", so the signed revision is
/// still a prefix of the file, and a list that read the last revision's form alone would call the
/// document unsigned beside notes that name its signature.
#[test]
fn a_signature_a_later_revision_took_out_is_still_named() {
    let mut bytes = two_revisions();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let previous: usize = text
        .rsplit("startxref\n")
        .next()
        .and_then(|tail| tail.lines().next())
        .and_then(|line| line.parse().ok())
        .unwrap_or_else(|| panic!("the last section's place"));
    let catalogue = bytes.len();
    bytes.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    let page = bytes.len();
    bytes.extend_from_slice(
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
          /Resources << /Font << /F1 7 0 R >> >> >>\nendobj\n",
    );
    let section = bytes.len();
    bytes.extend_from_slice(
        format!(
            "xref\n0 2\n0000000000 65535 f \n{catalogue:010} 00000 n \n3 1\n{page:010} 00000 n \n\
             trailer\n<< /Size 8 /Root 1 0 R /Prev {previous} >>\nstartxref\n{section}\n%%EOF\n"
        )
        .as_bytes(),
    );
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: CURRENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Signatures(named) = viewer.query(Query::Signatures) else {
        panic!("an open document answers with its signatures");
    };
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(named[0].contains("Jane Doe"), "{named:?}");
}

/// The document looked at as it was signed, in its place: the page of then at the place of now, under
/// the one name the host knows, and the present page again afterwards, or as soon as anything is done.
#[test]
fn a_document_is_looked_at_as_it_was_signed_in_its_own_place() {
    let mut viewer = Viewer::new(300, 100, 1.0);
    let mut does = |command| viewer.handle(command).collect::<Vec<Event>>();
    does(Command::Open {
        id: CURRENT,
        bytes: two_revisions().into(),
        password: None,
        fragment: None,
    });
    does(Command::Zoom {
        zoom: Zoom::FitWidth,
        at: None,
    });
    does(Command::Scroll { dx: 0.0, dy: 37.0 });
    let is_of_the_document = |events: &[Event]| {
        let mut drawn = 0;
        for event in events {
            match event {
                Event::NeedsRender(request) => {
                    assert_eq!(request.document, CURRENT);
                    drawn += 1;
                }
                Event::Damage(_) => {}
                other => panic!("a host is told only what to draw: {other:?}"),
            }
        }
        drawn == 1
    };
    let looked = does(Command::AsSigned(Some(0)));
    let again = does(Command::AsSigned(Some(0)));
    let let_go = does(Command::AsSigned(None));
    assert!(is_of_the_document(&looked));
    assert!(again.is_empty(), "a key held repeats itself: {again:?}");
    assert!(is_of_the_document(&let_go));

    let Answer::View(before) = viewer.query(Query::View) else {
        panic!("a view");
    };
    assert_eq!(shown_text(&viewer), "Changed");
    viewer.handle(Command::AsSigned(Some(0))).for_each(drop);
    assert!(viewer.looks_as_signed());
    assert_eq!(shown_text(&viewer), "Signed");
    assert!(matches!(viewer.query(Query::View), Answer::View(now) if now == before));
    assert_eq!(
        viewer.in_front().map(|front| front.document()),
        Some(CURRENT)
    );

    // The view moves in the document as it is.
    viewer
        .handle(Command::Scroll { dx: 0.0, dy: 5.0 })
        .for_each(drop);
    assert!(!viewer.looks_as_signed());
    assert_eq!(shown_text(&viewer), "Changed");
    let Answer::View(after) = viewer.query(Query::View) else {
        panic!("a view");
    };
    assert!((after.scroll.1 - before.scroll.1 - 5.0).abs() < 0.01);

    viewer.handle(Command::AsSigned(Some(0))).for_each(drop);
    viewer.handle(Command::Close(CURRENT)).for_each(drop);
    assert!(!viewer.looks_as_signed());
    assert_eq!(viewer.in_front(), None, "what was signed went with it");
}

/// A signature the document does not have leaves it as it is, and says so.
#[test]
fn nobody_is_shown_what_no_signature_signed() {
    let mut viewer = Viewer::new(300, 100, 1.0);
    viewer
        .handle(Command::Open {
            id: CURRENT,
            bytes: two_revisions().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let events: Vec<Event> = viewer.handle(Command::AsSigned(Some(4))).collect();
    assert!(
        matches!(
            &events[..],
            [Event::Reported {
                document: CURRENT,
                ..
            }]
        ),
        "{events:?}"
    );
    assert!(!viewer.looks_as_signed());
    assert_eq!(shown_text(&viewer), "Changed");
}
