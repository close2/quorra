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
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] \
         /NM (note) /Contents (a note of its own) /Open true /F {flags} >>\nendobj\n"
    );
    written(&body)
}

/// `body`'s objects, numbered from 1 in order, with the header, table and trailer of a file.
fn written(body: &str) -> Vec<u8> {
    use std::fmt::Write as _;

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

/// Table 167's bit 8 withholds a change of an annotation's "properties" as well as its deletion, and a
/// subordinate of the group whose primary an import replaces has its `/IRT` written again (§12.5.6.2,
/// ADR 10034): locked, it is what the level is asked about, though the note replaced is not.
#[test]
fn a_locked_subordinate_of_the_annotation_replaced_is_asked_about() {
    let page = |flags: i64| {
        written(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
             /Resources << >> /Annots [5 0 R 4 0 R] >>\nendobj\n\
             4 0 obj\n<< /Type /Annot /Subtype /Square /Rect [10 200 30 220] /IRT 5 0 R /RT /Group \
             /F {flags} >>\nendobj\n\
             5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] \
             /NM (note) /Contents (a note of its own) /Open true >>\nendobj\n"
        ))
    };
    let mut locked = opened(page(LOCKED), Some(RestrictionLevel::On));
    let events = import(&mut locked);
    assert!(
        any(&events, |event| matches!(event, Event::Refused { .. })),
        "{events:?}"
    );
    assert!(shows(&locked, NOTE));
    let mut free = opened(page(0), Some(RestrictionLevel::On));
    let events = import(&mut free);
    assert!(
        !any(&events, |event| matches!(event, Event::Refused { .. })),
        "{events:?}"
    );
    assert!(!shows(&free, NOTE));
}

/// One page with one text field `a`, and one page template `stamp` with no form of its own
/// (§12.7.7), certified by §12.8.2.2's `/DocMDP` at Table 257's level `p`.
fn certified(p: i64) -> Vec<u8> {
    written(&format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> \
         /Names << /Templates << /Names [(stamp) 5 0 R] >> >> /Perms << /DocMDP 6 0 R >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Annots [4 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /V (old) /DA (/Helv 10 Tf) \
         /Rect [10 10 90 30] /F 4 /P 3 0 R >>\nendobj\n\
         5 0 obj\n<< /Type /Template /MediaBox [0 0 300 300] /Resources << >> >>\nendobj\n\
         6 0 obj\n<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
         /Reference [<< /Type /SigRef /TransformMethod /DocMDP \
         /TransformParams << /Type /TransformParams /P {p} /V /1.2 >> >>] >>\nendobj\n"
    ))
}

/// The document certified at level `p` with the reader's level `ask` for filling in and for
/// assembling, sent an FDF of one page of the template, with `fields` as Table 252's `/Fields`
/// and a `/Rename` of false.
fn pages_sent(p: i64, fields: &str) -> (Viewer, Vec<Event>) {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let policy = RestrictionPolicy::default()
        .with(Operation::FillInForm, RestrictionLevel::Ask)
        .with(Operation::Assemble, RestrictionLevel::Ask);
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(policy)))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: certified(p).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let events = viewer
        .handle(Command::Respond {
            document: DOCUMENT,
            answers: Answered::Import,
            source: "pages.fdf".to_owned(),
            format: pdf_model::action::DataFormat::Fdf,
            bytes: format!(
                "%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [<< /Templates [<< /TRef << /Name (stamp) >> \
                 /Rename false {fields} >>] >>] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
            )
            .into_bytes(),
        })
        .collect();
    (viewer, events)
}

/// The FDF of one page whose template `far` is in `library.pdf` (Table 253's `/F`), let through at
/// `off`, and then `level` set for assembling before that file comes.
fn page_from_another_file(level: RestrictionLevel) -> (Viewer, Vec<Event>) {
    let policy = |level| {
        Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default().with(Operation::Assemble, level),
        ))
    };
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer.handle(policy(RestrictionLevel::Off)).for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: certified(1).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let asked: Vec<Event> = viewer
        .handle(Command::Respond {
            document: DOCUMENT,
            answers: Answered::Import,
            source: "pages.fdf".to_owned(),
            format: pdf_model::action::DataFormat::Fdf,
            bytes: b"%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [<< /Templates [<< /TRef << /F \
                     (library.pdf) /Name (far) >> /Rename false >>] >>] >> >>\nendobj\ntrailer\n\
                     << /Root 1 0 R >>\n%%EOF\n"
                .to_vec(),
        })
        .collect();
    assert!(
        any(&asked, |event| matches!(event, Event::NeedsFile { .. })),
        "{asked:?}"
    );
    viewer.handle(policy(level)).for_each(drop);
    let events = viewer
        .handle(Command::Supply {
            purpose: viewer_core::Purpose::NamedPage,
            bytes: Some(written(
                "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Names << /Templates << /Names \
                 [(far) 3 0 R] >> >> >>\nendobj\n\
                 2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n\
                 3 0 obj\n<< /Type /Template /MediaBox [0 0 300 300] /Resources << >> >>\nendobj\n",
            )),
        })
        .collect();
    (viewer, events)
}

/// The page is asked about when its own file comes, at the level the reader has set by then: added
/// after a `yes`, and declined by name after a `no` (ADR 10046).
#[test]
fn a_page_from_another_file_is_asked_about_when_that_file_comes() {
    for proceed in [true, false] {
        let (mut viewer, events) = page_from_another_file(RestrictionLevel::Ask);
        assert!(
            any(&events, |event| matches!(
                event,
                Event::Asking {
                    operation: Operation::Assemble,
                    ..
                }
            )),
            "{events:?}"
        );
        assert_eq!(pages(&viewer), 1, "held: no page added");
        let answered: Vec<Event> = viewer
            .handle(Command::Answer {
                document: DOCUMENT,
                proceed,
            })
            .collect();
        assert_eq!(pages(&viewer), if proceed { 2 } else { 1 }, "{answered:?}");
        assert_eq!(
            said(&answered)
                .contains("the page far is in library.pdf, which was given and not applied"),
            !proceed,
            "{answered:?}"
        );
    }
}

/// The other three levels, of that moment: `on` refuses the page and says so, `warn` adds it and says
/// why, `off` adds it.
#[test]
fn a_page_from_another_file_meets_every_level_when_that_file_comes() {
    let (viewer, events) = page_from_another_file(RestrictionLevel::On);
    assert!(
        any(&events, |event| matches!(event, Event::Refused { .. })),
        "{events:?}"
    );
    assert_eq!(pages(&viewer), 1);
    let (viewer, events) = page_from_another_file(RestrictionLevel::Warn);
    assert!(
        any(&events, |event| matches!(event, Event::Warned { .. })),
        "{events:?}"
    );
    assert_eq!(pages(&viewer), 2);
    let (viewer, events) = page_from_another_file(RestrictionLevel::Off);
    assert_eq!(pages(&viewer), 2, "{events:?}");
}

/// How many pages the open document has.
fn pages(viewer: &Viewer) -> usize {
    let Answer::Count(count) = viewer.query(Query::PageCount) else {
        panic!("a page count query answers with a count");
    };
    count
}

/// §12.8.2.2's Table 257, level 1: "No changes to the document shall be permitted". An import that
/// only adds a page is held at `ask` as every other import is, and adds the page after a `yes`
/// (ADR 10040).
#[test]
fn an_import_that_adds_a_page_is_held_while_the_reader_is_asked() {
    let (mut viewer, events) = pages_sent(1, "");
    assert!(
        any(&events, |event| matches!(
            event,
            Event::Asking {
                operation: Operation::Assemble,
                ..
            }
        )),
        "{events:?}"
    );
    assert_eq!(pages(&viewer), 1, "held: no page added");
    let answered: Vec<Event> = viewer
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: true,
        })
        .collect();
    assert_eq!(pages(&viewer), 2, "{answered:?}");
}

/// Table 252's `/Fields` under a `/Rename` of false set this document's own fields, so the question
/// is about filling in too, asked first.
#[test]
fn a_templates_fields_that_set_this_documents_are_filling_in() {
    let (viewer, events) = pages_sent(1, "/Fields [<< /T (a) /V (new) >>]");
    assert!(
        any(&events, |event| matches!(
            event,
            Event::Asking {
                operation: Operation::FillInForm,
                ..
            }
        )),
        "{events:?}"
    );
    assert_eq!(pages(&viewer), 1, "held: nothing applied");
}

/// Table 257's level 2 names "instantiating page templates" among its permitted changes, so a
/// document certified at it asks about neither.
#[test]
fn a_certification_that_permits_page_templates_asks_nothing() {
    let (viewer, events) = pages_sent(2, "/Fields [<< /T (a) /V (new) >>]");
    assert!(
        !any(&events, |event| matches!(event, Event::Asking { .. })),
        "{events:?}"
    );
    assert_eq!(pages(&viewer), 2, "{events:?}");
}
