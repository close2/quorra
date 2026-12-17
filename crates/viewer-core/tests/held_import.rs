//! ISO 32000-2 §12.7.6.4's import held while the reader's level is asked, once, and §12.7.8.3.4's
//! annotation that replaces the page's of the same Table 166 `/NM` (ADRs 8327, 8357;
//! `doc/questions/A1347` option 1): each of the four levels for annotating, through `Command::Respond`
//! as a host sends a fetched import, and the replacement as an entry of the edit log that an undo
//! takes back and a save writes by §7.5.6's update.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::restriction::Operation;
use pdf_syntax::{Document, Object, ObjectId};
use viewer_core::{
    Answer, Answered, Command, DocumentId, Event, Query, RestrictionLevel, RestrictionPolicy,
    RestrictionScope, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);
/// The producer's note.
const NOTE: ObjectId = ObjectId::new(5, 0);
/// The imported note: the first number past the file's own (`ViewState::allocate`).
const IMPORTED: ObjectId = ObjectId::new(6, 0);
/// Table 167 bit 8, `Locked`, counted from 1 as the table does.
const LOCKED: i64 = 1 << 7;

/// One page with one open text note of the producer's, named `note` by Table 166's `/NM`, its `/F`
/// as given.
fn fixture(flags: i64) -> Vec<u8> {
    use std::fmt::Write as _;

    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] \
         /NM (note) /Contents (a note of its own) /Open true /F {flags} >>\nendobj\n"
    );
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
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A viewer with the document open, at `level` for annotating where one is given and at the
/// host's default otherwise.
fn opened(bytes: Vec<u8>, level: Option<RestrictionLevel>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    if let Some(level) = level {
        let policy = RestrictionPolicy::default().with(Operation::Annotate, level);
        viewer
            .handle(Command::Restrict(RestrictionScope::Window(policy)))
            .for_each(drop);
    }
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

/// Whether the window of `annotation` is listed, which is whether the page shows it.
fn shows(viewer: &Viewer, annotation: ObjectId) -> bool {
    let Answer::Popups(windows) = viewer.query(Query::Popups) else {
        panic!("a popup query answers with popups");
    };
    windows.iter().any(|window| window.annotation == annotation)
}

/// The bytes a save writes.
fn saved(viewer: &mut Viewer) -> Vec<u8> {
    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = events
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("{events:?}")
    };
    bytes.clone()
}

/// The page's `/Annots` as the saved file states them.
fn annots(document: &Document) -> Vec<ObjectId> {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("page one")
        .dict;
    document
        .get_key(&page, "Annots")
        .as_array()
        .map_or_else(Vec::new, |entries| {
            entries.iter().filter_map(Object::as_reference).collect()
        })
}

/// An FDF file of one open text note on page 0, named `note` as the producer's is.
fn import(viewer: &mut Viewer) -> Vec<Event> {
    viewer
        .handle(Command::Respond {
            document: DOCUMENT,
            answers: Answered::Import,
            source: "comments.fdf".to_owned(),
            format: pdf_model::action::DataFormat::Fdf,
            bytes: b"%FDF-1.2\n1 0 obj\n<< /FDF << /Annots [<< /Type /Annot /Subtype /Text \
                     /Page 0 /NM (note) /Rect [40 40 60 60] /Contents (imported) /Open true >>] \
                     >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
                .to_vec(),
        })
        .collect()
}

/// Whether any event is the one `wanted` matches.
fn any(events: &[Event], wanted: impl Fn(&Event) -> bool) -> bool {
    events.iter().any(wanted)
}

/// Every sentence the events say, in one string.
fn said(events: &[Event]) -> String {
    format!("{events:?}")
}

/// `ask`: the import is held and the question names the annotation it would replace; nothing of
/// it is applied before the answer; a `yes` applies it, the page's note replaced by the imported
/// one, and says so.
#[test]
fn at_ask_the_import_is_held_and_the_question_names_what_it_replaces() {
    let mut viewer = opened(fixture(LOCKED), Some(RestrictionLevel::Ask));
    let events = import(&mut viewer);
    assert!(
        any(&events, |event| matches!(
            event,
            Event::Asking { operation: Operation::Annotate, notes, .. }
                if notes.iter().any(|note| note.contains("\"note\"") && note.contains("would be replaced"))
        )),
        "{events:?}"
    );
    assert!(
        shows(&viewer, NOTE) && !shows(&viewer, IMPORTED),
        "held: nothing applied"
    );

    let answered: Vec<Event> = viewer
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: true,
        })
        .collect();
    assert!(
        !shows(&viewer, NOTE) && shows(&viewer, IMPORTED),
        "{answered:?}"
    );
    assert!(said(&answered).contains("is replaced"), "{answered:?}");
}

/// `ask` answered `no`: the file is forgotten and the page is as it was.
#[test]
fn at_ask_a_no_applies_nothing() {
    let mut viewer = opened(fixture(LOCKED), Some(RestrictionLevel::Ask));
    import(&mut viewer);
    viewer
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: false,
        })
        .for_each(drop);
    assert!(shows(&viewer, NOTE) && !shows(&viewer, IMPORTED));
}

/// `on` refuses the whole import out loud; `warn` applies it and says why afterwards; `off`
/// applies it and says nothing of a restriction. Table 167's bit 8 is what each is asked about,
/// as a deletion's is (ADR 8125).
#[test]
fn on_refuses_warn_applies_and_says_off_applies() {
    let mut on = opened(fixture(LOCKED), Some(RestrictionLevel::On));
    let events = import(&mut on);
    assert!(
        any(&events, |event| matches!(
            event,
            Event::Refused {
                operation: Operation::Annotate,
                ..
            }
        )),
        "{events:?}"
    );
    assert!(shows(&on, NOTE) && !shows(&on, IMPORTED));

    let mut warn = opened(fixture(LOCKED), Some(RestrictionLevel::Warn));
    let events = import(&mut warn);
    assert!(
        any(&events, |event| matches!(
            event,
            Event::Warned {
                operation: Operation::Annotate,
                ..
            }
        )),
        "{events:?}"
    );
    assert!(!shows(&warn, NOTE) && shows(&warn, IMPORTED));

    let mut off = opened(fixture(LOCKED), Some(RestrictionLevel::Off));
    let events = import(&mut off);
    assert!(
        !any(&events, |event| matches!(
            event,
            Event::Warned { .. } | Event::Asking { .. } | Event::Refused { .. }
        )),
        "{events:?}"
    );
    assert!(!shows(&off, NOTE) && shows(&off, IMPORTED));
}

/// The replacement is an entry of the edit log: an undo puts the producer's note back and takes the
/// imported one away, a redo replaces it again, and an undo of a later edit leaves the import
/// standing. The save writes the imported note, `/Annots` without the producer's, which §7.5.4
/// marks free, and the producer's bytes in front, byte for byte (§7.5.6).
#[test]
fn a_replacement_is_undone_redone_and_saved_by_an_update() {
    let original = fixture(0);
    let mut viewer = opened(original.clone(), None);
    let events = import(&mut viewer);
    assert!(
        any(&events, |event| matches!(
            event,
            Event::Dirty { dirty: true, .. }
        )),
        "{events:?}"
    );
    viewer.handle(Command::Undo).for_each(drop);
    assert!(
        shows(&viewer, NOTE) && !shows(&viewer, IMPORTED),
        "an undo takes it back"
    );
    viewer.handle(Command::Redo).for_each(drop);
    assert!(
        !shows(&viewer, NOTE) && shows(&viewer, IMPORTED),
        "a redo replaces again"
    );
    viewer
        .handle(Command::Edit(viewer_core::Edit::Move {
            annotation: IMPORTED,
            from: (100.0, 100.0),
            to: (110.0, 100.0),
        }))
        .for_each(drop);
    viewer.handle(Command::Undo).for_each(drop);
    assert!(
        shows(&viewer, IMPORTED),
        "an undo of a later edit keeps the import"
    );

    let bytes = saved(&mut viewer);
    assert!(bytes.starts_with(&original), "§7.5.6 appends");
    let reopened = Document::open(bytes).expect("the saved file opens");
    assert_eq!(annots(&reopened), vec![IMPORTED]);
    assert!(reopened.get(NOTE).is_null(), "§7.5.4: marked free");
    let imported = reopened.get(IMPORTED);
    assert_eq!(
        imported
            .as_dict()
            .and_then(|dict| dict.get("Contents"))
            .and_then(Object::as_string),
        Some(&b"imported"[..])
    );
}
