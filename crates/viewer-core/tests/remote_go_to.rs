//! ISO 32000-2 §12.6.4.3's remote go-to across the one thing this crate cannot do itself.
//!
//! Table 203's `/F` is "[t]he file in which the destination shall be located", so it names a file
//! on somebody's disk; `doc/ui-boundary.md`'s rule 2 keeps paths out of this crate and
//! `CLAUDE.md` principle 3 keeps a filesystem away from the process that parses a PDF. The jump
//! therefore suspends at `/F`, the name crosses as `Event::NeedsFile`, and the destination is
//! read in the document the host sends back — which is §12.6.4.4's shape one clause over, and
//! §12.7.6.4's before it.
//!
//! Two documents, hand-built, differing in what is supplied and in nothing else (trap 8): the
//! source holding the link, and the file its `/F` names. Every assertion excludes a *named* wrong
//! answer — a page index that is the source's, a destination read in the wrong document, a jump
//! made from an action whose own file was never opened — because a test that only wanted an
//! answer would pass on the document staying where it was.

use pdf_model::restriction::Operation;
use std::fmt::Write as _;
use viewer_core::{
    Command, DocumentId, Event, Purpose, RestrictionLevel, RestrictionPolicy, RestrictionScope,
    Viewer,
};

/// The document under test.
const DOCUMENT: DocumentId = DocumentId(1);

/// Assembles a document from object bodies given as bytes, with object 1 the catalog.
fn assembled(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// A document of `pages` pages and nothing else.
fn plain(pages: usize) -> Vec<u8> {
    let kids = (0..pages).fold(String::new(), |mut kids, index| {
        let _ = write!(kids, "{} 0 R ", index.saturating_add(3));
        kids
    });
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Count {pages} /Kids [{kids}] >>").into_bytes(),
    ];
    objects.extend(
        (0..pages).map(|_| b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec()),
    );
    assembled(&objects)
}

/// The source: two pages, one link on the first, whose action names another file and a page in it.
///
/// `[2 /Fit]` is §12.3.2.2's remote form — "the page parameter specifies an integer page number
/// within the remote document instead of a page object in the current document" — and the number
/// is the third page, which this document does not have. That is deliberate: a reader that read
/// the destination here rather than there would find no page 2 at all.
fn source(action: &str) -> Vec<u8> {
    assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [5 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /A {action} >>").into_bytes(),
    ])
}

/// The action under test in every case but one.
const REMOTE: &str = "<< /Type /Action /S /GoToR /D [2 /Fit] /F (chapter2.pdf) /NewWindow false >>";

/// Opens the source and clicks its link, returning the viewer and what the click said.
fn asked(action: &str) -> (Viewer, Vec<Event>) {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: source(action).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let events = viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .collect();
    (viewer, events)
}

/// Every sentence an event list carries, in order.
fn notes(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .flat_map(|event| match event {
            Event::Reported { notes, .. } => notes.clone(),
            _ => Vec::new(),
        })
        .collect()
}

/// Table 203's `/F` asks the host for a file, by the name the *document* wrote.
#[test]
fn the_file_an_action_names_is_asked_of_the_host() {
    let (_, events) = asked(REMOTE);
    let asked_for: Vec<(Purpose, String)> = events
        .iter()
        .filter_map(|event| match event {
            Event::NeedsFile { purpose, name, .. } => Some((*purpose, name.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        asked_for,
        [(Purpose::RemoteDocument, "chapter2.pdf".to_owned())],
        "the name is the document's own words and the purpose says which clause wants it"
    );
    assert!(
        notes(&events).is_empty(),
        "nothing is refused yet: the question has been asked, not answered"
    );
}

/// Table 203's `/NewWindow` travels with the question, so a host asking a person can say whether
/// the file would open beside the document or in place of it (ADR 1335).
///
/// Table 203: "If this flag is false , the destination document replaces the current document in
/// the same window." The named wrong answer is a question that says the same thing for both.
#[test]
fn the_question_carries_whether_the_file_opens_beside() {
    for (action, beside) in [
        (REMOTE, false),
        (
            "<< /Type /Action /S /GoToR /D [2 /Fit] /F (chapter2.pdf) /NewWindow true >>",
            true,
        ),
        (
            "<< /Type /Action /S /GoToR /D [2 /Fit] /F (chapter2.pdf) >>",
            false,
        ),
    ] {
        let (_, events) = asked(action);
        let carried: Vec<bool> = events
            .iter()
            .filter_map(|event| match event {
                Event::NeedsFile { beside, .. } => Some(*beside),
                _ => None,
            })
            .collect();
        assert_eq!(carried, [beside], "{action}");
    }
}

/// The supplied file is opened, and the destination is read in **it**.
#[test]
fn a_supplied_file_is_opened_at_the_page_the_action_names() {
    let (mut viewer, _) = asked(REMOTE);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(plain(4)),
        })
        .collect();
    let opened: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::Opened { pages, .. } => Some(*pages),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        [4],
        "the document on the screen is the file the action named, not the one holding it"
    );
    let turned: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::PageChanged { index, .. } => Some(*index),
            _ => None,
        })
        .collect();
    assert_eq!(
        turned.last(),
        Some(&2),
        "§12.3.2.2: the first element is a page number in the remote document and \"[t]he first \
         page shall be numbered 0\", so [2 /Fit] is its third page"
    );
}

/// A host that will not supply the file is answered by name rather than by silence.
#[test]
fn a_file_the_host_will_not_supply_is_declined_by_name() {
    let (mut viewer, _) = asked(REMOTE);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: None,
        })
        .collect();
    assert_eq!(
        notes(&events),
        ["this link was not followed — GoToR: chapter2.pdf was not supplied".to_owned()],
        "trap 5: a click that silently did nothing would look like a click on nothing"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "and nothing was opened"
    );
}

/// Bytes that are not a PDF name themselves rather than opening as an empty document.
#[test]
fn a_supplied_file_that_is_not_a_pdf_names_itself() {
    let (mut viewer, _) = asked(REMOTE);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(b"not a PDF at all".to_vec()),
        })
        .collect();
    let said = notes(&events);
    assert_eq!(said.len(), 1, "one sentence, not none and not two");
    assert!(
        said[0].starts_with("this link was not followed — GoToR: cannot read chapter2.pdf: "),
        "the file is named and so is what went wrong: {}",
        said[0]
    );
}

/// Table 203's `/SD` takes precedence over `/D`, and it is resolved in the remote document.
///
/// The `/D` names page 1 and the `/SD` names a structure element whose only content item is on
/// page 3, so a reader that ignored `/SD` — or that looked for the element in the document
/// holding the action — lands somewhere this assertion names.
#[test]
fn a_structure_destination_is_resolved_in_the_remote_document() {
    let tagged = assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>".to_vec(),
        b"<< /Type /Pages /Count 3 /Kids [3 0 R 4 0 R 5 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [7 0 R] /IDTree 9 0 R >>".to_vec(),
        b"<< /Type /StructElem /S /Sect /ID (Chap2) /K [8 0 R] >>".to_vec(),
        b"<< /Type /MCR /Pg 5 0 R /MCID 0 >>".to_vec(),
        b"<< /Names [(Chap2) 7 0 R] >>".to_vec(),
    ]);
    let (mut viewer, _) =
        asked("<< /Type /Action /S /GoToR /D [0 /Fit] /SD [(Chap2) /Fit] /F (chapter2.pdf) >>");
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(tagged),
        })
        .collect();
    let turned: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::PageChanged { index, .. } => Some(*index),
            _ => None,
        })
        .collect();
    assert_eq!(
        turned.last(),
        Some(&2),
        "Table 203: \"[i]f present, the structure destination should take precedence over \
         destination in the D entry\", and the element's content item is on the third page"
    );
}

/// §7.11.2.2's forbidden relative URL asks for no file at all.
///
/// Asking would mean having resolved it, which is the hazard that sentence is about: a relative
/// reference carrying an authority resolves against a different host from the document's.
#[test]
fn a_relative_url_the_clause_forbids_asks_for_nothing() {
    let (_, events) = asked(
        "<< /Type /Action /S /GoToR /D [0 /Fit] /F << /Type /Filespec /FS /URL \
         /F (//elsewhere/b.pdf) >> >>",
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::NeedsFile { .. })),
        "nothing is asked for on its account"
    );
    assert_eq!(
        notes(&events).len(),
        1,
        "and it is said rather than dropped (trap 5)"
    );
}

/// Table 203's `/NewWindow true`, with a host that has a second place to put a document.
///
/// The entry says the destination is opened "in a new window" and defers the absent case to the
/// processor's preference; what this program's preference *is* depends on the window, which is
/// why the name a second document would take arrives from out here. Both documents stay open,
/// the one the link named is focused, and the source is still the source — a reader that
/// replaced it would fail the page assertion below, which names the source's own page count.
#[test]
fn a_new_window_opens_the_destination_beside_the_document_it_was_reached_from() {
    const BESIDE: DocumentId = DocumentId(9);
    let (mut viewer, _) =
        asked("<< /Type /Action /S /GoToR /D [2 /Fit] /F (chapter2.pdf) /NewWindow true >>");
    viewer.handle(Command::Beside(Some(BESIDE))).for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(plain(4)),
        })
        .collect();
    let opened: Vec<(DocumentId, usize)> = events
        .iter()
        .filter_map(|event| match event {
            Event::Opened { document, pages } => Some((*document, *pages)),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        [(BESIDE, 4)],
        "the remote document opened under the name the host offered, not under the source's"
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("opens beside the document it was reached from")),
        "and the difference is said out loud (trap 5): {:?}",
        notes(&events)
    );
    // The source is still open, and still the source: going back to it finds the two pages it
    // has rather than the four the remote document has.
    let back: Vec<Event> = viewer.handle(Command::Focus(DOCUMENT)).collect();
    let of: Vec<usize> = back
        .iter()
        .filter_map(|event| match event {
            Event::PageChanged { of, .. } => Some(*of),
            _ => None,
        })
        .collect();
    assert_eq!(
        of.last(),
        Some(&2),
        "the document holding the link was not replaced by the one it named"
    );
}

/// The same action with no name in reserve replaces, and says so.
///
/// The `true` case is not a `shall` — Table 203 states none — so a window with one view is still
/// conforming; what it may not do is pass the request over in silence.
#[test]
fn a_new_window_with_nowhere_to_put_it_replaces_and_says_so() {
    let (mut viewer, _) =
        asked("<< /Type /Action /S /GoToR /D [2 /Fit] /F (chapter2.pdf) /NewWindow true >>");
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(plain(4)),
        })
        .collect();
    let opened: Vec<DocumentId> = events
        .iter()
        .filter_map(|event| match event {
            Event::Opened { document, .. } => Some(*document),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        [DOCUMENT],
        "it replaced the document it was reached from"
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("this view has one, so the destination replaces")),
        "{:?}",
        notes(&events)
    );
}

/// A name is used **once**: the second `/NewWindow true` replaces unless a second name is offered.
///
/// The reserve is what stops a second remote go-to opening under the first one's identity, which
/// `Command::Open`'s own rule would make a replacement of a tab somebody is reading.
#[test]
fn a_reserved_name_is_spent_by_the_document_that_opens_under_it() {
    const BESIDE: DocumentId = DocumentId(9);
    let (mut viewer, _) =
        asked("<< /Type /Action /S /GoToR /D [2 /Fit] /F (chapter2.pdf) /NewWindow true >>");
    viewer.handle(Command::Beside(Some(BESIDE))).for_each(drop);
    viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(plain(4)),
        })
        .for_each(drop);
    // Back to the source, and the same link again with nothing offered this time.
    viewer.handle(Command::Focus(DOCUMENT)).for_each(drop);
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(plain(4)),
        })
        .collect();
    let opened: Vec<DocumentId> = events
        .iter()
        .filter_map(|event| match event {
            Event::Opened { document, .. } => Some(*document),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        [DOCUMENT],
        "the spent name was not reused, so the destination replaced the source"
    );
}

/// A file Table 203's `/F` names that asks for §7.6.4.1's password is asked about, under the name
/// it would open under, and opens at the action's page once `Command::Open` brings the password.
///
/// §7.6.4.1: "If this authentication attempt fails, the interactive PDF processor should prompt
/// for a password." The named wrong answers: a decline where a prompt is owed, a prompt about the
/// document holding the link, a retry that lands on the source's two pages, and a document that
/// opened at its own first page rather than at the one the action names (ADR 1332). The file is
/// pdf.js's `issue6010_1.pdf`, one page under the user password `abc`, so the test is skipped
/// where that checkout is absent, as `pdf-syntax`'s own encryption tests are.
#[test]
fn a_remote_file_that_asks_for_a_password_is_asked_about_under_its_own_name() {
    const BESIDE: DocumentId = DocumentId(9);
    let Ok(locked) = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/pdf.js/test/pdfs/issue6010_1.pdf"),
    ) else {
        return;
    };
    let (mut viewer, _) =
        asked("<< /Type /Action /S /GoToR /D [0 /Fit] /F (locked.pdf) /NewWindow true >>");
    viewer.handle(Command::Beside(Some(BESIDE))).for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(locked.clone()),
        })
        .collect();
    let asked_about: Vec<DocumentId> = events
        .iter()
        .filter_map(|event| match event {
            Event::PasswordRequired { document } => Some(*document),
            _ => None,
        })
        .collect();
    assert_eq!(
        asked_about,
        [BESIDE],
        "the prompt is about the name the remote document opens under: {:?}",
        notes(&events)
    );
    assert!(
        !notes(&events).iter().any(|note| note.contains("declines")),
        "a document that wants a password is not one this reader cannot read"
    );

    // A wrong password is asked about again, under the same name.
    let wrong: Vec<Event> = viewer
        .handle(Command::Open {
            id: BESIDE,
            bytes: locked.clone().into(),
            password: Some("wrong".to_owned().into()),
            fragment: None,
        })
        .collect();
    assert!(
        wrong.iter().any(
            |event| matches!(event, Event::PasswordRequired { document } if *document == BESIDE)
        )
    );

    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: BESIDE,
            bytes: locked.into(),
            password: Some("abc".to_owned().into()),
            fragment: None,
        })
        .collect();
    let opened: Vec<(DocumentId, usize)> = events
        .iter()
        .filter_map(|event| match event {
            Event::Opened { document, pages } => Some((*document, *pages)),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        [(BESIDE, 1)],
        "the remote document's one page, not the source's two"
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("opened locked.pdf, 1 page(s), at page 1")),
        "{:?}",
        notes(&events)
    );
    let back: Vec<Event> = viewer.handle(Command::Focus(DOCUMENT)).collect();
    let of: Vec<usize> = back
        .iter()
        .filter_map(|event| match event {
            Event::PageChanged { of, .. } => Some(*of),
            _ => None,
        })
        .collect();
    assert_eq!(
        of.last(),
        Some(&2),
        "the document holding the link is untouched"
    );
}

/// §12.6.4.6's launch action naming a file: the corpus's own case, `issue17846.pdf`'s object 28.
const LAUNCH: &str = "<< /S /Launch /F (file1.pdf) /NewWindow true >>";

/// Table 207's `/F` — "[t]he application that shall be launched or the document that shall be
/// opened or printed" — is asked of the host under a purpose of its own, with `/NewWindow` beside
/// it, because only the bytes can say which of the two it names (ADRs 1368, 1358).
#[test]
fn a_launch_action_naming_a_file_asks_for_it_under_its_own_purpose() {
    let (_, events) = asked(LAUNCH);
    let asked_for: Vec<(Purpose, String, bool)> = events
        .iter()
        .filter_map(|event| match event {
            Event::NeedsFile {
                purpose,
                name,
                beside,
                ..
            } => Some((*purpose, name.clone(), *beside)),
            _ => None,
        })
        .collect();
    assert_eq!(
        asked_for,
        [(Purpose::LaunchDocument, "file1.pdf".to_owned(), true)],
        "the purpose is the launch's, not a remote go-to's, and Table 207's /NewWindow travels"
    );
    assert!(
        notes(&events).is_empty(),
        "nothing is refused before the bytes say what they are"
    );
}

/// A launched file whose §7.5.2 header says it is a PDF is opened, where opening it puts it.
///
/// Table 207 names no destination, so the named wrong answer is a jump to a page the action never
/// named — the third, which [`REMOTE`] would have gone to.
#[test]
fn a_launched_pdf_is_opened_where_opening_it_puts_it() {
    let (mut viewer, _) = asked(LAUNCH);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::LaunchDocument,
            bytes: Some(plain(4)),
        })
        .collect();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { pages: 4, .. })),
        "the file the launch named is the document now open"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::PageChanged { index, .. } if *index != 0)),
        "and it opens at its first page, since Table 207 names none"
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note == "opened file1.pdf, 4 page(s), as the launch action asked"),
        "{:?}",
        notes(&events)
    );
}

/// A launched file that is not a PDF is not this reader's to open, and the core says only that:
/// whether it is a program or a document handed to this machine's own handler is the host's
/// (ADRs 1358, 2171).
#[test]
fn a_launched_file_that_is_not_a_pdf_is_not_opened_in_this_reader() {
    let (mut viewer, _) = asked(LAUNCH);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::LaunchDocument,
            bytes: Some(b"MZ\x90\x00 an executable".to_vec()),
        })
        .collect();
    assert_eq!(
        notes(&events),
        [
            "this link was not followed — Launch: file1.pdf is not a PDF document (§7.5.2's \
             header), so this reader does not open it (Table 207)"
                .to_owned()
        ],
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "and nothing was opened"
    );
}

/// A host that will not supply a launch's file is answered in the launch's own name.
#[test]
fn a_launch_file_the_host_will_not_supply_is_declined_by_name() {
    let (mut viewer, _) = asked(LAUNCH);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::LaunchDocument,
            bytes: None,
        })
        .collect();
    assert_eq!(
        notes(&events),
        ["this link was not followed — Launch: file1.pdf was not supplied".to_owned()],
    );
}

/// The source with a text field in it, filled and not saved, and its link clicked.
fn asked_over_an_edit(new_window: &str) -> (Viewer, Vec<Event>) {
    acted_over_an_edit(&format!(
        "<< /Type /Action /S /GoToR /D [2 /Fit] /F (chapter2.pdf) {new_window} >>"
    ))
}

/// [`asked_over_an_edit`] with a link whose action the caller spells.
fn acted_over_an_edit(action: &str) -> (Viewer, Vec<Event>) {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let bytes = assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] >> >>".to_vec(),
        b"<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [5 0 R 6 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /A {action} >>").into_bytes(),
        b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /P 3 0 R /Rect [50 50 90 90] >>"
            .to_vec(),
    ]);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    fill(&mut viewer);
    let clicked = viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .collect();
    (viewer, clicked)
}

fn fill(viewer: &mut Viewer) {
    viewer
        .handle(Command::Edit(viewer_core::Edit::SetField {
            field: pdf_model::view::QualifiedName::root("name"),
            value: viewer_core::Entered::Text("Grace".to_owned()),
        }))
        .for_each(drop);
    assert!(unsaved(viewer), "the field is filled and not saved");
}

/// Whether the document in front holds the field as [`fill`] left it, asked as what a save writes.
fn unsaved(viewer: &mut Viewer) -> bool {
    viewer.handle(Command::Save).any(|event| {
        matches!(event, Event::Saved { bytes, .. }
            if bytes.windows(b"(Grace)".len()).any(|at| at == b"(Grace)"))
    })
}

/// The documents an event list opened, by name.
fn opened(events: &[Event]) -> Vec<DocumentId> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Opened { document, .. } => Some(*document),
            _ => None,
        })
        .collect()
}

fn supplied(viewer: &mut Viewer, bytes: Vec<u8>) -> Vec<Event> {
    supplied_for(viewer, Purpose::RemoteDocument, bytes)
}

fn supplied_for(viewer: &mut Viewer, purpose: Purpose, bytes: Vec<u8>) -> Vec<Event> {
    viewer
        .handle(Command::Supply {
            purpose,
            bytes: Some(bytes),
        })
        .collect()
}

/// **A link never replaces a document holding edits no save has written** (ADR 9569). Table 203:
/// "If this flag is false , the destination document replaces the current document in the same
/// window", and with no second place an absent or a `true` flag comes to the same — so the link is
/// declined, says why, and does not say that anything opened. Once the edit is undone, the same
/// link is followed.
#[test]
fn a_link_that_would_replace_unsaved_edits_is_declined() {
    for new_window in ["/NewWindow false", "/NewWindow true", ""] {
        let (mut viewer, clicked) = asked_over_an_edit(new_window);
        // Where the file would open is on the question: beside the edits, or, for an action that
        // asks for this window, nowhere, and then there is no question (ADR 10607).
        let asked: Vec<bool> = clicked
            .iter()
            .filter_map(|event| match event {
                Event::NeedsFile { beside, .. } => Some(*beside),
                _ => None,
            })
            .collect();
        let expected: &[bool] = if new_window == "/NewWindow false" {
            &[]
        } else {
            &[true]
        };
        assert_eq!(asked, expected, "{new_window}");
        let events = supplied(&mut viewer, plain(4));
        assert_eq!(opened(&events), [], "{new_window}: nothing took its place");
        let mut said = notes(&clicked);
        said.extend(notes(&events));
        assert!(
            said.iter().any(|note| note.contains("are not saved")),
            "{new_window}: {said:?}"
        );
        assert!(
            !said
                .iter()
                .any(|note| note.starts_with("opened") || note.contains("replaces what")),
            "{new_window}: {said:?}"
        );
        assert!(
            unsaved(&mut viewer),
            "{new_window}: the edit is still there"
        );

        viewer.handle(Command::Undo).for_each(drop);
        viewer
            .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
            .for_each(drop);
        assert_eq!(opened(&supplied(&mut viewer, plain(4))), [DOCUMENT]);
    }
}

/// With a name in reserve, an action that states no `/NewWindow` opens beside the edits — Table
/// 203: "If this entry is absent, the interactive PDF processor should behave in accordance with
/// its preference." — and one that states `false` is still declined.
#[test]
fn a_link_over_unsaved_edits_opens_beside_them_where_the_action_leaves_the_choice() {
    const BESIDE: DocumentId = DocumentId(9);
    for (new_window, expected) in [("", vec![BESIDE]), ("/NewWindow false", vec![])] {
        let (mut viewer, _) = asked_over_an_edit(new_window);
        viewer.handle(Command::Beside(Some(BESIDE))).for_each(drop);
        let events = supplied(&mut viewer, plain(4));
        assert_eq!(opened(&events), expected, "{new_window}");
        viewer.handle(Command::Focus(DOCUMENT)).for_each(drop);
        assert!(
            unsaved(&mut viewer),
            "{new_window}: the edit is still there"
        );
    }
}

/// Table 207's `/NewWindow` "shall be ignored if the file designated by the F entry is not a PDF
/// document", which only its bytes tell: a launch that says `false` over unsaved edits asks for its
/// file all the same (ADR 10607). A table is the host's to hand on, with no word of the edits; a PDF
/// would replace them and is declined because of them.
#[test]
fn a_launch_over_unsaved_edits_asks_for_its_file_whatever_window_it_names() {
    for (bytes, over_the_edits) in [(b"a;b\n1;2\n".to_vec(), false), (plain(4), true)] {
        let (mut viewer, clicked) =
            acted_over_an_edit("<< /S /Launch /F (table.csv) /NewWindow false >>");
        let asked: Vec<Purpose> = clicked
            .iter()
            .filter_map(|event| match event {
                Event::NeedsFile { purpose, .. } => Some(*purpose),
                _ => None,
            })
            .collect();
        assert_eq!(asked, [Purpose::LaunchDocument], "{clicked:?}");
        let events = supplied_for(&mut viewer, Purpose::LaunchDocument, bytes);
        assert_eq!(opened(&events), []);
        let mut said = notes(&clicked);
        said.extend(notes(&events));
        assert_eq!(
            said.iter().any(|note| note.contains("are not saved")),
            over_the_edits,
            "{said:?}"
        );
        assert!(unsaved(&mut viewer), "the edit is still there");
    }
}

/// `clear` encrypted by §7.6.4's standard security handler under the user password `user`.
#[expect(
    clippy::expect_used,
    reason = "a fixture this file writes: one that cannot be written fails the test naming it"
)]
fn encrypted(clear: Vec<u8>, user: &str) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source = pdf_syntax::Document::open_with_limits(clear, pdf_syntax::Limits::DEFAULT)
        .expect("the fixture opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=64 {
        let id = pdf_syntax::ObjectId::new(number, 0);
        if matches!(source.get(id), pdf_syntax::Object::Null) {
            break;
        }
        assembly.copy(0, id).expect("the assembly takes it");
    }
    assembly.set_root(pdf_syntax::ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&source)),
        &pdf_syntax::Protection {
            user_password: user,
            owner_password: "the owner's",
            access: pdf_syntax::Access::ALL,
            encrypt_metadata: true,
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

fn open_with(viewer: &mut Viewer, bytes: Vec<u8>, password: Option<&str>) -> Vec<Event> {
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: password.map(|password| password.to_owned().into()),
            fragment: None,
        })
        .collect()
}

/// **A file held for §7.6.4.1's password replaces no edit made while the prompt was up** (ADR
/// 9569): the right password opens nothing over it, and says why.
#[test]
fn a_locked_file_opens_over_no_edit_made_since_its_prompt() {
    let (mut viewer, _) = asked_over_an_edit("/NewWindow false");
    viewer.handle(Command::Undo).for_each(drop);
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .for_each(drop);
    let locked = encrypted(plain(4), "user");
    let asked = supplied(&mut viewer, locked.clone());
    assert!(
        asked.iter().any(
            |event| matches!(event, Event::PasswordRequired { document } if *document == DOCUMENT)
        ),
        "{asked:?}"
    );
    fill(&mut viewer);
    let events = open_with(&mut viewer, locked, Some("user"));
    assert_eq!(opened(&events), []);
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("are not saved")),
        "{events:?}"
    );
    assert!(unsaved(&mut viewer), "the edit is still there");
}

/// **A document stays open while §12.11.6's question about another under its name is up, and after
/// a `no`** (ADR 9569): what is asked about has been read and nothing more, so it has replaced
/// nothing. A `yes` opens it.
#[test]
fn a_question_about_another_file_leaves_the_open_document_open() {
    use viewer_core::{RestrictionLevel, RestrictionPolicy, RestrictionScope};
    let demanding = b"%PDF-2.0\n\
         1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Requirements [\
         << /S /Multimedia /Penalty 60 >> << /S /Markup /Penalty 55 >>] >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n\
         trailer\n<< /Root 1 0 R /Size 4 >>\n";
    for proceed in [false, true] {
        let (mut viewer, _) = asked_over_an_edit("/NewWindow false");
        viewer
            .handle(Command::Restrict(RestrictionScope::Window(
                RestrictionPolicy::default().with(Operation::Process, RestrictionLevel::Ask),
            )))
            .for_each(drop);
        let asked = open_with(&mut viewer, demanding.to_vec(), None);
        assert!(
            asked
                .iter()
                .any(|event| matches!(event, Event::Asking { .. })),
            "{asked:?}"
        );
        assert!(unsaved(&mut viewer), "a question replaces nothing");
        let answered: Vec<Event> = viewer
            .handle(Command::Answer {
                document: DOCUMENT,
                proceed,
            })
            .collect();
        assert_eq!(!opened(&answered).is_empty(), proceed, "{answered:?}");
        assert_eq!(unsaved(&mut viewer), !proceed);
    }
}

/// Four pages whose catalog states `action` as its `/OpenAction`.
fn opening_with(action: &str) -> Vec<u8> {
    let mut objects =
        vec![format!("<< /Type /Catalog /Pages 2 0 R /OpenAction {action} >>").into_bytes()];
    objects.push(b"<< /Type /Pages /Count 4 /Kids [3 0 R 4 0 R 5 0 R 6 0 R] >>".to_vec());
    objects.extend(
        (0..4).map(|_| b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec()),
    );
    assembled(&objects)
}

/// The page shown, counted from nought.
fn page_shown(viewer: &Viewer) -> Option<usize> {
    match viewer.query(viewer_core::Query::CurrentPage) {
        viewer_core::Answer::Page { index, .. } => Some(index),
        _ => None,
    }
}

/// The URIs a document asked a host to resolve.
fn uris(events: &[Event]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::OpenUri { uri, .. } => Some(uri.as_str()),
            _ => None,
        })
        .collect()
}

/// An open action that asks for a URI and then for the last page.
const URI_THEN_LAST: &str =
    "<< /S /URI /URI (https://example.org/) /Next << /S /Named /N /LastPage >> >>";

/// **A document opened by another's go-to performs its open action** (ISO 32000-2 §7.7.2, Table 29:
/// "an action that shall be performed when the document is opened"), before its page's own events
/// and without leaving the place the go-to named, which is Table 203's "destination to jump to"
/// (3238-S1, ADR 9987). The same through §7.6.4.1's prompt.
#[test]
fn a_document_a_go_to_opens_performs_its_open_action_where_the_go_to_left_it() {
    let (mut viewer, _) = asked(REMOTE);
    let events = supplied(&mut viewer, opening_with(URI_THEN_LAST));
    assert_eq!(opened(&events), [DOCUMENT]);
    assert_eq!(uris(&events), ["https://example.org/"]);
    assert_eq!(page_shown(&viewer), Some(2), "the page the go-to names");

    let (mut viewer, _) = asked(REMOTE);
    let locked = encrypted(opening_with(URI_THEN_LAST), "user");
    supplied(&mut viewer, locked.clone());
    let events = open_with(&mut viewer, locked, Some("user"));
    assert_eq!(uris(&events), ["https://example.org/"]);
    assert_eq!(page_shown(&viewer), Some(2), "the page the go-to names");
}

/// A launch action names a document and no place in it (Table 207), so the open action's page is the
/// one shown, as when a person opens the file.
#[test]
fn a_document_a_launch_opens_is_shown_where_its_open_action_says() {
    let (mut viewer, _) =
        asked("<< /Type /Action /S /Launch /F (chapter2.pdf) /NewWindow false >>");
    let events = supplied_for(
        &mut viewer,
        Purpose::LaunchDocument,
        opening_with(URI_THEN_LAST),
    );
    assert_eq!(uris(&events), ["https://example.org/"]);
    assert_eq!(page_shown(&viewer), Some(3));
}

/// Two files whose open actions name each other would replace one another without end, so a document
/// reached by an action goes on to no other by itself, and says so. Opened by a person it does.
#[test]
fn a_document_reached_by_an_action_goes_on_to_no_further_document() {
    let onward = opening_with(REMOTE);
    let asks = |events: &[Event]| {
        events
            .iter()
            .any(|event| matches!(event, Event::NeedsFile { .. }))
    };
    for (action, purpose) in [
        (REMOTE, Purpose::RemoteDocument),
        (
            "<< /Type /Action /S /Launch /F (chapter2.pdf) /NewWindow false >>",
            Purpose::LaunchDocument,
        ),
    ] {
        let (mut viewer, _) = asked(action);
        let events = supplied_for(&mut viewer, purpose, onward.clone());
        assert_eq!(opened(&events), [DOCUMENT]);
        assert!(!asks(&events), "{events:?}");
        assert!(
            notes(&events).iter().any(|note| note.contains(
                "what the document asks for as it opens was not done — \
                    GoToR"
            )),
            "{events:?}"
        );
    }
    let mut viewer = Viewer::new(400, 400, 1.0);
    assert!(asks(&open_with(&mut viewer, onward, None)));
}

/// [`opening_with`]'s document, stating two requirements this program does not meet, priced past
/// §12.11.6's threshold of 100.
fn demanding() -> Vec<u8> {
    opening_with(&format!(
        "{URI_THEN_LAST} /Requirements [<< /S /Multimedia /Penalty 60 >> << /S /Markup /Penalty 55 >>]"
    ))
}

/// The document [`asked`] opens, with its link followed at `level` for processing a document.
fn asked_at(level: RestrictionLevel) -> Viewer {
    let (mut viewer, _) = asked(REMOTE);
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default().with(Operation::Process, level),
        )))
        .for_each(drop);
    viewer
}

/// ISO 32000-2 §12.11.6 has requirements evaluated before any script of the document runs, and
/// where they cannot be met, "the processing of the document shall not continue". The reader's level
/// for that is asked of a document a link opens as of one a person opens: refused, nothing of it
/// is performed and the document holding the link stays (ADR 10044).
#[test]
fn a_document_a_link_opens_is_refused_where_the_reader_refuses_its_requirements() {
    let mut viewer = asked_at(RestrictionLevel::On);
    let events = supplied(&mut viewer, demanding());
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Refused {
                document: DOCUMENT,
                operation: Operation::Process,
                ..
            }
        )),
        "{events:?}"
    );
    assert!(opened(&events).is_empty(), "{events:?}");
    assert!(uris(&events).is_empty(), "{events:?}");
    assert!(
        !notes(&events).iter().any(|note| note.contains("opened")),
        "nothing says that it opened: {events:?}"
    );
    assert_eq!(page_shown(&viewer), Some(0), "the document with the link");
}

/// At *ask* it waits for the answer: a no leaves the document holding the link, and a yes opens the
/// other at the place the link names and performs its open action then.
#[test]
fn a_document_a_link_opens_waits_for_the_readers_answer_about_its_requirements() {
    for proceed in [false, true] {
        let mut viewer = asked_at(RestrictionLevel::Ask);
        let events = supplied(&mut viewer, demanding());
        assert!(
            events.iter().any(|event| matches!(
                event,
                Event::Asking {
                    document: DOCUMENT,
                    operation: Operation::Process,
                    ..
                }
            )),
            "{events:?}"
        );
        assert!(
            opened(&events).is_empty() && uris(&events).is_empty(),
            "{events:?}"
        );
        let events: Vec<Event> = viewer
            .handle(Command::Answer {
                document: DOCUMENT,
                proceed,
            })
            .collect();
        assert_eq!(opened(&events).len(), usize::from(proceed), "{events:?}");
        assert_eq!(uris(&events).len(), usize::from(proceed), "{events:?}");
        assert_eq!(
            page_shown(&viewer),
            Some(if proceed { 2 } else { 0 }),
            "the page the go-to names, or the one the link was followed from"
        );
    }
}

/// A host that gives each document a viewer of its own offers the name as
/// [`Command::OpensElsewhere`]: the viewer the link is in says which link took it and opens nothing,
/// and the other one, told of the link, opens the file at the page the link names.
///
/// Table 203's `/D`, `[2 /Fit]`, is the third page of the file, which the source does not have. The
/// named wrong answers: the file opened here as well, and the file opened there at its first page.
#[test]
fn a_document_another_viewer_opens_lands_where_the_link_says() {
    const BESIDE: DocumentId = DocumentId(9);
    let (mut viewer, _) =
        asked("<< /Type /Action /S /GoToR /D [2 /Fit] /F (chapter2.pdf) /NewWindow true >>");
    viewer
        .handle(Command::OpensElsewhere(BESIDE))
        .for_each(drop);
    let supplied = || Command::Supply {
        purpose: Purpose::RemoteDocument,
        bytes: Some(plain(4)),
    };
    let events: Vec<Event> = viewer.handle(supplied()).collect();
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("opens beside the document it was reached from")),
        "{events:?}"
    );
    let opens = |events: &[Event]| {
        events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. }))
    };
    assert!(!opens(&events), "{events:?}");
    let Some((into, link)) = events.into_iter().find_map(|event| match event {
        Event::ReachedElsewhere { into, link, .. } => Some((into, link)),
        _ => None,
    }) else {
        panic!("the link is handed on");
    };
    assert_eq!(into, BESIDE);

    let mut other = Viewer::new(400, 400, 1.0);
    other
        .handle(Command::ReachedBy { id: BESIDE, link })
        .for_each(drop);
    let events: Vec<Event> = other
        .handle(Command::Open {
            id: BESIDE,
            bytes: plain(4).into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::PageChanged {
                document: BESIDE,
                index: 2,
                of: 4,
                ..
            }
        )),
        "{events:?}"
    );

    // The name is used once: with no other, the same link replaces.
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .for_each(drop);
    let events: Vec<Event> = viewer.handle(supplied()).collect();
    assert!(opens(&events), "{events:?}");
}
