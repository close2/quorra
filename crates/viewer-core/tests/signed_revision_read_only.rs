//! A signed revision's view is read-only for every path that changes a value, not only for an
//! edit and a save (ADR 3992, ADR 8183; review 2388, Y02).
//!
//! ISO 32000-2 §12.8.1 NOTE 1: "if the signature is valid, the state of the document can be
//! recreated as it existed at the time of signing". The view shows that state under the
//! signature's name, so §12.7.6.3's reset, §12.7.6.4's import and §12.7.8's answer to a submission
//! are each declined there out loud, while the current revision performs them. The fixture is two
//! revisions: the first holds a text field whose `/V` is `Signed`, a push button whose `/A` is a
//! reset of every field, a second whose `/A` imports a file, and a signature whose `/ByteRange` covers it; the second, an incremental
//! update, restates the text field with `/V (Changed)`. Whether the signature verifies is not this
//! test's subject.

#![expect(
    clippy::panic,
    reason = "a test asserts; a failed assertion is the point"
)]

use pdf_model::restriction::Operation;
use viewer_core::{
    Answer, Answered, Command, DocumentId, Event, PointerAction, Purpose, Query, RestrictionLevel,
    RestrictionPolicy, RestrictionScope, Viewer,
};

/// The two-revision document.
const CURRENT: DocumentId = DocumentId(1);
/// The view of its signed revision.
const AS_SIGNED: DocumentId = DocumentId(2);
/// The reset button's `/Rect`, on a page 200 high.
const RESET: [f32; 4] = [20.0, 20.0, 80.0, 50.0];
/// The import button's.
const IMPORT: [f32; 4] = [120.0, 20.0, 180.0, 50.0];

/// A text field `name`, object 8, stating `value`.
fn text_field(value: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V ({value}) /P 3 0 R /F 4 \
         /Rect [20 150 180 170] /DA (/F1 12 Tf 0 g) >>"
    )
}

/// The fixture's bytes: a signed first revision and an update restating the text field.
fn two_revisions() -> Vec<u8> {
    two_revisions_with("")
}

/// [`two_revisions`] with `stated` among the catalog's entries.
fn two_revisions_with(stated: &str) -> Vec<u8> {
    two_revisions_stating(stated, "")
}

/// [`two_revisions`] with `stated` among the catalog's entries and `in_trailers` among those of each
/// revision's trailer.
fn two_revisions_stating(stated: &str, in_trailers: &str) -> Vec<u8> {
    let content = "BT /F1 12 Tf 20 100 Td (Form) Tj ET";
    let contents_hex = "0".repeat(64);
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 8 0 R 9 0 R 10 0 R] \
             /SigFlags 3 /DA (/F1 12 Tf 0 g) /DR << /Font << /F1 7 0 R >> >> >> {stated} >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /Font << /F1 7 0 R >> >> /Annots [5 0 R 8 0 R 9 0 R 10 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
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
        text_field("Signed"),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (reset) /P 3 0 R /F 4 \
         /Rect [20 20 80 50] /A << /S /ResetForm >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (import) /P 3 0 R /F 4 \
         /Rect [120 20 180 50] /A << /S /ImportData /F (answers.fdf) >> >>"
            .to_owned(),
    ];
    let mut out: Vec<u8> = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let size = objects.len().saturating_add(1);
    let first_xref = out.len();
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {size} /Root 1 0 R {in_trailers} >>\nstartxref\n{first_xref}\n%%EOF\n"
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

    // §7.5.6's incremental update: the text field restated with another value.
    let replaced = out.len();
    out.extend_from_slice(format!("8 0 obj\n{}\nendobj\n", text_field("Changed")).as_bytes());
    let second_xref = out.len();
    out.extend_from_slice(
        format!(
            "xref\n0 1\n0000000000 65535 f \n8 1\n{replaced:010} 00000 n \ntrailer\n<< /Size \
             {size} /Root 1 0 R {in_trailers} /Prev {first_xref} >>\nstartxref\n{second_xref}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

/// The document opened, and its signed revision opened beside it and focused.
fn opened() -> Viewer {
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
            signature: 0,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { document, .. } if *document == AS_SIGNED)),
        "{events:?}"
    );
    viewer
}

/// The value the focused document's text field shows.
fn shown(viewer: &Viewer) -> String {
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the page has a form");
    };
    let field = fields
        .into_iter()
        .find(|candidate| candidate.name.qualified == "name")
        .unwrap_or_else(|| panic!("the text field is on the page"));
    field.value.map_or_default(|value| value.text)
}

/// A press and release on the focused document's button at `button`, and every event they raised.
fn press_the_button(viewer: &mut Viewer, button: [f32; 4]) -> Vec<Event> {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the first page has geometry");
    };
    let at = (
        geometry.origin.0 + f32::midpoint(button[0], button[2]) * geometry.scale,
        geometry.origin.1 + (200.0 - f32::midpoint(button[1], button[3])) * geometry.scale,
    );
    let mut events: Vec<Event> = viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Pressed,
        })
        .collect();
    events.extend(viewer.handle(Command::Pointer {
        at,
        action: PointerAction::Released,
    }));
    events
}

/// Whether `events` say out loud that the view is read-only.
fn says_read_only(events: &[Event], word: &str) -> bool {
    events.iter().any(|event| match event {
        Event::Reported {
            document, notes, ..
        }
        | Event::Refused {
            document, notes, ..
        } => {
            *document == AS_SIGNED
                && notes.iter().any(|note| {
                    (note.contains("read-only") || note.contains("read and not changed"))
                        && note.contains(word)
                })
        }
        _ => false,
    })
}

/// §12.7.6.3's reset performed on the current revision, the control that the press reaches the
/// button, and declined out loud on the signed revision's view, whose field keeps the value the
/// signer signed.
#[test]
fn a_reset_button_on_a_signed_revision_resets_nothing_and_says_so() {
    let mut viewer = opened();
    assert_eq!(shown(&viewer), "Signed", "the revision as signed");
    let events = press_the_button(&mut viewer, RESET);
    assert_eq!(
        shown(&viewer),
        "Signed",
        "ADR 3992: the view is the file as signed: {events:?}"
    );
    assert!(says_read_only(&events, "ResetForm"), "{events:?}");

    viewer.handle(Command::Focus(CURRENT)).for_each(drop);
    assert_eq!(shown(&viewer), "Changed", "the current revision");
    press_the_button(&mut viewer, RESET);
    assert_eq!(
        shown(&viewer),
        "",
        "§12.7.6.3: the field states no /DV, so the reset removes its value"
    );
}

/// Form data giving the text field the value `value`.
fn form_data(value: &str) -> Vec<u8> {
    format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (name) /V ({value}) >>] >> >>\n\
         endobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
    )
    .into_bytes()
}

/// §12.7.6.4's import is declined out loud on the signed revision's view: no file is asked for,
/// and one a host supplies all the same changes no value. The current revision, the control that
/// the press reaches the button, asks for the file and takes its value.
#[test]
fn an_import_button_on_a_signed_revision_reads_no_file_and_says_so() {
    let mut viewer = opened();
    let asks_for_a_file = |events: &[Event]| {
        events
            .iter()
            .any(|event| matches!(event, Event::NeedsFile { .. }))
    };
    let supply = |viewer: &mut Viewer| -> Vec<Event> {
        viewer
            .handle(Command::Supply {
                purpose: Purpose::ImportData,
                bytes: Some(form_data("Imported")),
            })
            .collect()
    };
    let events = press_the_button(&mut viewer, IMPORT);
    assert!(says_read_only(&events, "ImportData"), "{events:?}");
    assert!(!asks_for_a_file(&events), "{events:?}");
    let events = supply(&mut viewer);
    assert_eq!(shown(&viewer), "Signed", "ADR 3992: {events:?}");

    viewer.handle(Command::Focus(CURRENT)).for_each(drop);
    let events = press_the_button(&mut viewer, IMPORT);
    assert!(asks_for_a_file(&events), "{events:?}");
    let events = supply(&mut viewer);
    assert_eq!(shown(&viewer), "Imported", "{events:?}");
}

/// §12.7.8's answer to a submission is not imported into the signed revision's view: it would be
/// a value nobody signed shown under the signature's name (ADR 8183).
#[test]
fn a_submissions_answer_is_refused_on_a_signed_revision() {
    let mut viewer = opened();
    let events: Vec<Event> = viewer
        .handle(Command::Respond {
            document: AS_SIGNED,
            answers: Answered::Submission,
            source: "https://example.invalid/submit".to_owned(),
            format: pdf_model::action::DataFormat::Fdf,
            bytes: form_data("Answered"),
        })
        .collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Refused { document, .. } if *document == AS_SIGNED
        )),
        "{events:?}"
    );
    assert_eq!(shown(&viewer), "Signed", "ADR 3992: no value nobody signed");
}

/// A signed revision whose §12.11.6 requirements are asked about is opened by the `yes`, and is as
/// read-only then as one opened at once: it says so, a reset changes nothing, and a document
/// already open under the same name is not the one marked while the question stands (ADR 10041).
#[test]
fn a_signed_revision_opened_after_a_question_is_read_only() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    // Two requirements this program does not meet, priced past §12.11.6's threshold of 100.
    let asked_about = two_revisions_with(
        "/Requirements [<< /S /Multimedia /Penalty 60 >> << /S /Markup /Penalty 55 >>]",
    );
    for (id, bytes) in [(CURRENT, asked_about), (AS_SIGNED, two_revisions())] {
        viewer
            .handle(Command::Open {
                id,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
    }
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default().with(Operation::Process, RestrictionLevel::Ask),
        )))
        .for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::OpenSignedRevision {
            id: AS_SIGNED,
            of: CURRENT,
            signature: 0,
        })
        .collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Asking {
                document: AS_SIGNED,
                operation: Operation::Process,
                ..
            }
        )),
        "{events:?}"
    );
    assert!(
        !says_read_only(&events, "later save(s)"),
        "nothing is shown as signed yet: {events:?}"
    );
    press_the_button(&mut viewer, RESET);
    assert_eq!(
        shown(&viewer),
        "",
        "the document already open is not a view"
    );

    let events: Vec<Event> = viewer
        .handle(Command::Answer {
            document: AS_SIGNED,
            proceed: true,
        })
        .collect();
    assert!(
        says_read_only(&events, "That signature does not fit it"),
        "{events:?}"
    );
    assert_eq!(shown(&viewer), "Signed");
    let events = press_the_button(&mut viewer, RESET);
    assert_eq!(shown(&viewer), "Signed", "{events:?}");
    assert!(says_read_only(&events, "ResetForm"), "{events:?}");
}

/// An encryption dictionary under the user password `reader`, and the identifier it is keyed on.
///
/// ISO 32000-2 §7.6.4.4's Algorithms 3 and 5 at revision 4, over the owner password `keeper`, `/P` -4
/// and this `/ID`, worked out apart from this program. Table 20's `/StmF` and `/StrF` are the identity,
/// so the fixture's strings stand in the clear, and Table 25's `/AuthEvent` still asks for the
/// password before the document opens.
const LOCKED: &str = "/ID [<7369676e65642d616e642d7368757421> <7369676e65642d616e642d7368757421>] /Encrypt << /Filter /Standard /V 4 /R 4 \
     /Length 128 /P -4 /StmF /Identity /StrF /Identity \
     /CF << /StdCF << /CFM /AESV2 /AuthEvent /DocOpen /Length 16 >> >> \
     /O <b9d3aff3e87e07f31f25cd9e5d94ca433321f329d62dd92b4cbf0bf166731fa3> \
     /U <23b971825b8f835bcddcbb73eea156e300000000000000000000000000000000> >>";

/// The signed revision of a file its user password opened is shown without another question, as the
/// signer signed it: the prefix is locked by the same dictionary, and the reader has answered for it
/// (ADR 10043).
#[test]
fn a_signed_revision_of_a_locked_file_opens_by_the_password_the_file_did() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let bytes = two_revisions_stating("", LOCKED);
    let mut open = |password: Option<&str>| -> Vec<Event> {
        viewer
            .handle(Command::Open {
                id: CURRENT,
                bytes: bytes.clone().into(),
                password: password.map(|typed| typed.to_owned().into()),
                fragment: None,
            })
            .collect()
    };
    assert!(
        open(None)
            .iter()
            .any(|event| matches!(event, Event::PasswordRequired { .. })),
        "the file is locked"
    );
    open(Some("reader"));
    assert_eq!(shown(&viewer), "Changed", "the current revision");

    let events: Vec<Event> = viewer
        .handle(Command::OpenSignedRevision {
            id: AS_SIGNED,
            of: CURRENT,
            signature: 0,
        })
        .collect();
    assert!(
        says_read_only(&events, "That signature does not fit it"),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::PasswordRequired { .. })),
        "{events:?}"
    );
    assert_eq!(shown(&viewer), "Signed", "the revision as signed");
    press_the_button(&mut viewer, RESET);
    assert_eq!(shown(&viewer), "Signed", "and it is read-only");
}
