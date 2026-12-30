//! The states a file was saved in (ADR 11332), read back from files that ISO 32000-2 §7.5.6's updates
//! made: what each did is known here, because the test did it.

#![expect(
    clippy::expect_used,
    reason = "a test's fixture and its expectations fail loudly"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_syntax::write::incremental_update;
use pdf_syntax::{Document, Object, ObjectId};
use viewer_core::{Command, Did, DocumentId, Edit, Event, Viewer};

const FILE: DocumentId = DocumentId(1);
const THEN: DocumentId = DocumentId(2);

/// The objects of `bodies`, numbered from one, with the information dictionary at `info`.
fn file(bodies: &[&str], info: usize) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut places = Vec::new();
    for (number, body) in (1_u32..).zip(bodies) {
        places.push(out.len());
        let _ = writeln!(out, "{number} 0 obj\n{body}\nendobj");
    }
    let table = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for place in places {
        let _ = writeln!(out, "{place:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{table}\n%%EOF\n"
    );
    out.into_bytes()
}

const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] /Contents 4 0 R >>";
const NOTED: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] /Contents 4 0 R /Annots \
                     [6 0 R 7 0 R] >>";

/// A letter: `page`, what paints it, what is known of it, a note and a field.
fn letter(page: &str, painted: &str, about: &str, note: &str, value: &str) -> Vec<u8> {
    let painted = format!(
        "<< /Length {} >>\nstream\n{painted}\nendstream",
        painted.len()
    );
    let note = format!("<< /Type /Annot /Subtype /Text /Rect [1 1 9 9] /Contents ({note}) >>");
    let field = format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [20 1 60 9] /V ({value}) >>"
    );
    file(
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            page,
            &painted,
            about,
            &note,
            &field,
        ],
        5,
    )
}

/// `bytes` with the objects `numbers` as `other` has them, as one update.
fn updated(bytes: Vec<u8>, other: Vec<u8>, numbers: &[u32]) -> Vec<u8> {
    let document = Document::open(bytes).expect("a file");
    let other = Document::open(other).expect("a file");
    let changed: BTreeMap<ObjectId, Object> = numbers
        .iter()
        .map(|number| {
            let id = ObjectId::new(*number, 0);
            (id, other.get(id))
        })
        .collect();
    incremental_update(&document, &changed).expect("an update")
}

/// The letter in four states: written; a note put on it and its field there; the note, the field and
/// the title changed; and other words painted, with the title and the day written again as they were.
fn four_states() -> Vec<u8> {
    let first = "<< /Title (Letter) /CreationDate (D:20260101100000Z) >>";
    let second = "<< /Title (Letter) /ModDate (D:20260202110000Z) >>";
    let third = "<< /Title (Offer) /ModDate (D:20260303120000Z) >>";
    let bytes = letter(PAGE, "0 0 9 9 re f", first, "one", "Ada");
    let noted = letter(NOTED, "0 0 9 9 re f", second, "one", "Ada");
    let bytes = updated(bytes, noted, &[3, 5]);
    let changed = letter(NOTED, "0 0 9 9 re f", third, "two", "Grace");
    let bytes = updated(bytes, changed, &[5, 6, 7]);
    let painted = letter(NOTED, "0 0 5 5 re f", third, "two", "Grace");
    updated(bytes, painted, &[4, 5])
}

fn opened(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(200, 200, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: FILE,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "{events:?}"
    );
    viewer
}

/// The newest first, each with what the update did and its day; the last has only the day of the one
/// before it, which is not its own.
#[test]
fn each_state_says_when_and_what() {
    let viewer = opened(four_states());
    assert_eq!(viewer.states_of(FILE), 4);
    let listed = viewer.earlier_states(FILE);
    assert_eq!(listed.older, 0);
    let states: Vec<_> = listed
        .states
        .iter()
        .map(|state| {
            (
                state.state,
                state.at.map(|at| (at.month, at.hour)),
                state.did,
            )
        })
        .collect();
    let same = Did {
        pages: (1, 1),
        ..Did::default()
    };
    assert_eq!(
        states,
        [
            (
                3,
                None,
                Some(Did {
                    pages_changed: 1,
                    ..same
                })
            ),
            (
                2,
                Some((3, 12)),
                Some(Did {
                    notes_changed: 1,
                    fields: 1,
                    about: true,
                    ..same
                })
            ),
            (
                1,
                Some((2, 11)),
                Some(Did {
                    notes_added: 1,
                    ..same
                })
            ),
            (0, Some((1, 10)), None),
        ]
    );
}

/// A state opens as a document of its own that says what the file said then, and that nobody can
/// change or save; one that is not there does not open.
#[test]
fn a_state_opens_to_be_read() {
    let mut viewer = opened(four_states());
    let events: Vec<Event> = viewer
        .handle(Command::OpenEarlierState {
            id: THEN,
            of: FILE,
            state: 1,
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { document, .. } if *document == THEN)),
        "{events:?}"
    );
    let then = viewer.file_of(THEN).expect("it is open");
    let then = Document::open(then).expect("a file of its own");
    let title = then
        .get(ObjectId::new(5, 0))
        .as_dict()
        .and_then(|about| about.get("Title").cloned());
    assert_eq!(
        title.as_ref().and_then(Object::as_string),
        Some(&b"Letter"[..])
    );
    assert_eq!(viewer.states_of(THEN), 2, "its own past goes with it");
    for command in [
        Command::Save,
        Command::Edit(Edit::Delete {
            annotation: ObjectId::new(6, 0),
        }),
    ] {
        let events: Vec<Event> = viewer.handle(command).collect();
        assert!(
            matches!(events.as_slice(), [Event::Refused { document, .. }] if *document == THEN),
            "{events:?}"
        );
    }
    let events: Vec<Event> = viewer
        .handle(Command::OpenEarlierState {
            id: DocumentId(3),
            of: FILE,
            state: 4,
        })
        .collect();
    assert!(
        matches!(events.as_slice(), [Event::OpenFailed { .. }]),
        "{events:?}"
    );
}

/// A file nobody added to has the one state it is in, and one that is not open has none.
#[test]
fn a_file_written_once_has_one_state() {
    let viewer = opened(letter(PAGE, "", "<< >>", "", ""));
    assert_eq!((viewer.states_of(FILE), viewer.states_of(THEN)), (1, 0));
    assert_eq!(viewer.earlier_states(FILE).states.len(), 1);
}
