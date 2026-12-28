//! ISO 32000-2 §12.7.8's Table 253 `/F` and §12.6.4.7's Table 209 `/F`: two more files a
//! document names, asked for the way Table 203's already was.
//!
//! Both entries say the same thing in the same shape. Table 253: "[t]he file containing the named
//! page. If this entry is absent, it shall be assumed that the page resides in the associated PDF
//! file." Table 209: "[t]he file containing the thread. If this entry is absent, the thread is in
//! the current file." So the presence of the entry is the whole test, and what its presence means
//! is a second PDF — which `doc/ui-boundary.md`'s rule 2 keeps out of this crate and `CLAUDE.md`
//! principle 3 keeps away from the process that parses one.
//!
//! The named page is the harder of the two and is why this file exists: it is a **second** host
//! question raised while §12.7.6.4's first is being applied, so the assertions below are about
//! ordering as much as about content — the import answers, and only then does the next question
//! go out. Every one of them excludes a named wrong answer: a page drawn from the document that
//! asked rather than from the one that arrived, an appearance left standing after a decline, a
//! thread resolved against the source's own `/Threads`.

use std::sync::Arc;

use pdf_model::view::{ScriptEdit, ScriptEvent, ScriptResult, ScriptRunner};
use viewer_core::{
    Answer, Command, DocumentId, Event, FocusMove, PageTarget, Purpose, Query, ScriptRunners,
    Scripting, Viewer,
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

/// Every file an event list asked for, with the purpose that asked.
fn asked_for(events: &[Event]) -> Vec<(Purpose, String)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::NeedsFile { purpose, name, .. } => Some((*purpose, name.clone())),
            _ => None,
        })
        .collect()
}

/// A form with one push button, and a link whose action imports §12.7.8's form data.
fn form() -> Vec<u8> {
    assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
          /DR << /Font << /Helv 6 0 R >> >> >> >>"
            .to_vec(),
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [4 0 R 5 0 R] >>".to_vec(),
        b"<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Btn /Ff 65536 \
          /T (press) /DA (/Helv 12 Tf 0 g) >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] \
          /A << /Type /Action /S /ImportData /F (data.fdf) >> >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ])
}

/// §12.7.8's form data, whose one field's `/APRef` names a page in a second file.
fn data() -> Vec<u8> {
    b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [ << /T (press) /APRef \
      << /N << /Name (stamp) /F (library.pdf) >> >> >> ] >> >>\nendobj\n\
      trailer\n<< /Root 1 0 R >>\n%%EOF\n"
        .to_vec()
}

/// The second file: §12.7.7's `/Templates` tree names one page, which carries visible marks.
fn library() -> Vec<u8> {
    let marks = b"BT /Helv 12 Tf 0 g 2 8 Td (elsewhere) Tj ET\n".to_vec();
    assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R \
          /Names << /Templates << /Names [(stamp) 4 0 R] >> >> >>"
            .to_vec(),
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        b"<< /Type /Template /MediaBox [0 0 160 30] \
          /Resources << /Font << /Helv 6 0 R >> >> /Contents 5 0 R >>"
            .to_vec(),
        {
            let mut stream = format!("<< /Length {} >>\nstream\n", marks.len()).into_bytes();
            stream.extend_from_slice(&marks);
            stream.extend_from_slice(b"endstream");
            stream
        },
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ])
}

/// Opens the form, clicks the link and answers §12.7.6.4's question with [`data`].
fn importing() -> (Viewer, Vec<Event>) {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: form().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(5, 0)))
        .for_each(drop);
    let events = viewer
        .handle(Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(data()),
        })
        .collect();
    (viewer, events)
}

/// The second question is raised by applying the answer to the first.
#[test]
fn a_named_page_in_another_file_is_asked_for_while_the_import_is_applied() {
    let (_, events) = importing();
    assert_eq!(
        asked_for(&events),
        [(Purpose::NamedPage, "library.pdf".to_owned())],
        "the name is the FDF file's own words, and the purpose is not the import's"
    );
    let said = notes(&events);
    assert!(
        said.iter().any(|note| note.contains("waiting")
            && note.contains("library.pdf")
            && note.contains("/APRef /N")),
        "the person is told what is being asked for and why: {said:?}"
    );
    assert!(
        !said.iter().any(|note| note.contains("declined")),
        "nothing is refused yet: {said:?}"
    );
}

/// The supplied file's page becomes the button's appearance, said out loud.
#[test]
fn a_supplied_file_gives_the_button_its_appearance() {
    let (mut viewer, _) = importing();
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(library()),
        })
        .collect();
    let said = notes(&events);
    assert!(
        said.iter()
            .any(|note| note.contains("library.pdf gave 1 appearance(s) and 0 page(s)")),
        "{said:?}"
    );
    assert!(
        !said.iter().any(|note| note.contains("declined")),
        "{said:?}"
    );
    assert!(
        asked_for(&events).is_empty(),
        "nothing is left outstanding, so no further question goes out"
    );
}

/// A host that supplies nothing leaves the button its own artwork and says which button.
#[test]
fn a_file_nobody_supplies_is_named_rather_than_forgotten() {
    let (mut viewer, _) = importing();
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: None,
        })
        .collect();
    let said = notes(&events);
    assert!(
        said.iter().any(|note| note.contains("declined")
            && note.contains("library.pdf")
            && note.contains("was not supplied")),
        "{said:?}"
    );
    assert!(
        asked_for(&events).is_empty(),
        "one file was declined and there was no second"
    );
}

/// Bytes that are not a PDF are a refusal with the file named, not a silent nothing.
#[test]
fn a_supplied_file_that_is_not_a_pdf_is_named() {
    let (mut viewer, _) = importing();
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(b"not a PDF at all".to_vec()),
        })
        .collect();
    let said = notes(&events);
    assert!(
        said.iter()
            .any(|note| note.contains("cannot read library.pdf")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|note| note.contains("declined") && note.contains("/APRef /N")),
        "and the reference it was for is named too: {said:?}"
    );
}

/// A source document whose link follows §12.6.4.7's thread into another file.
fn threading(action: &str) -> Vec<u8> {
    assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".to_vec(),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /A {action} >>").into_bytes(),
    ])
}

/// The second file: three pages and one §12.4.3 thread whose first bead is on the third.
fn articles() -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /Threads [6 0 R] >>".to_vec(),
        b"<< /Type /Pages /Count 3 /Kids [3 0 R 4 0 R 5 0 R] >>".to_vec(),
    ];
    for _ in 0..3 {
        objects.push(b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec());
    }
    objects.push(b"<< /I << /Title (the article) >> /F 7 0 R >>".to_vec());
    objects.push(b"<< /T 6 0 R /P 5 0 R /R [10 10 90 90] /N 7 0 R /V 7 0 R >>".to_vec());
    assembled(&objects)
}

/// Opens the source and clicks the link that names a thread in another file.
fn threaded(action: &str) -> (Viewer, Vec<Event>) {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: threading(action).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let events = viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(4, 0)))
        .collect();
    (viewer, events)
}

/// The question about a thread action's file says beside where the document holds an edit no save has
/// written, since nothing replaces it (ADR 9569), and in place where it holds none. Table 209 has no
/// `/NewWindow`, so the choice is this program's.
#[test]
fn a_thread_s_file_is_asked_for_beside_unsaved_edits() {
    let (mut viewer, clicked) = threaded("<< /Type /Action /S /Thread /F (articles.pdf) /D 0 >>");
    let places = |events: &[Event]| -> Vec<bool> {
        events
            .iter()
            .filter_map(|event| match event {
                Event::NeedsFile { beside, .. } => Some(*beside),
                _ => None,
            })
            .collect()
    };
    assert_eq!(places(&clicked), [false]);
    viewer
        .handle(Command::Edit(viewer_core::Edit::Note {
            at: (200.0, 200.0),
            text: "read this".to_owned(),
        }))
        .for_each(drop);
    let clicked: Vec<Event> = viewer
        .handle(Command::Activate(pdf_syntax::ObjectId::new(4, 0)))
        .collect();
    assert_eq!(places(&clicked), [true]);
}

/// Table 209's `/F` asks the host for a file, under its own purpose.
#[test]
fn the_file_a_thread_action_names_is_asked_of_the_host() {
    let (_, events) = threaded("<< /Type /Action /S /Thread /F (articles.pdf) /D 0 >>");
    assert_eq!(
        asked_for(&events),
        [(Purpose::ThreadDocument, "articles.pdf".to_owned())],
        "the purpose says which clause wants it, so a host names the right one to a person"
    );
    assert!(notes(&events).is_empty(), "{:?}", notes(&events));
}

/// The thread is resolved in the file that arrived, at the page its bead is on.
#[test]
fn a_supplied_file_is_opened_at_the_bead_the_thread_names() {
    let (mut viewer, _) = threaded("<< /Type /Action /S /Thread /F (articles.pdf) /D 0 >>");
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::ThreadDocument,
            bytes: Some(articles()),
        })
        .collect();
    let opened: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            Event::Opened { pages, .. } => Some(*pages),
            _ => None,
        })
        .collect();
    assert_eq!(opened, [3], "the document that arrived is the one now open");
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
        "§12.4.3's bead names its page through Table 163's `/P`, and this one is the third of \
         the file that arrived — a page the source document does not have at all: {turned:?}"
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("opened articles.pdf") && note.contains("at page 3")),
        "{:?}",
        notes(&events)
    );
}

/// A host that supplies nothing says so rather than leaving the click reporting nothing.
#[test]
fn a_thread_file_nobody_supplies_is_named() {
    let (mut viewer, _) = threaded("<< /Type /Action /S /Thread /F (articles.pdf) /D 0 >>");
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::ThreadDocument,
            bytes: None,
        })
        .collect();
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("Thread: articles.pdf was not supplied")),
        "{:?}",
        notes(&events)
    );
}

/// §7.11.2.2's forbidden relative URL asks for nothing, because asking would mean resolving it.
///
/// The clause limits a URL-based relative specification to "paths as defined in Internet RFC
/// 3986", and a query is one of the sections it names — so this one is refused before anything is
/// asked of a host, which is the same reading §12.6.4.3 is answered with.
#[test]
fn a_thread_whose_file_is_a_forbidden_relative_url_asks_for_nothing() {
    let (_, events) = threaded(
        "<< /Type /Action /S /Thread /D 0 \
         /F << /FS /URL /F (articles.pdf?take=everything) >> >>",
    );
    assert!(
        asked_for(&events).is_empty(),
        "nothing is asked for: {:?}",
        asked_for(&events)
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("Thread") && note.contains("§7.11.2.2")),
        "{:?}",
        notes(&events)
    );
}

/// A randomness source that counts, so that an encrypted fixture is a function of its plan.
///
/// It stands where the platform's source stands, as in `pdf-syntax`'s own writer tests; nothing
/// here depends on the bytes being unpredictable, only on the file asking for a password.
struct Counter(u8);

impl pdf_syntax::serialize::Entropy for Counter {
    fn fill(&mut self, out: &mut [u8]) -> bool {
        for byte in out.iter_mut() {
            *byte = self.0;
            self.0 = self.0.wrapping_add(1);
        }
        true
    }
}

/// The user password every locked fixture below is written under.
const PASSWORD: &str = "abc";

/// `bytes` rewritten under §7.6.4's standard security handler with [`PASSWORD`] as the user
/// password, so that §7.6.4.1's empty-password attempt fails and a prompt is owed.
#[expect(
    clippy::panic,
    reason = "a fixture that cannot be built must fail the test loudly rather than test nothing"
)]
fn locked(bytes: Vec<u8>, objects: u32) -> Vec<u8> {
    use pdf_syntax::serialize::{Access, Assembly, Form, Options, Protection};

    let Ok(source) = pdf_syntax::Document::open(bytes) else {
        panic!("the plaintext fixture opens");
    };
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=objects {
        let Ok(_) = assembly.copy(0, pdf_syntax::ObjectId::new(number, 0)) else {
            panic!("the assembly takes object {number}");
        };
    }
    assembly.set_root(pdf_syntax::ObjectId::new(1, 0));
    let mut out = Vec::new();
    let Ok(_) = pdf_syntax::serialize::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 2, minor: 0 },
        Options::new(Form::Table),
        &Protection {
            user_password: PASSWORD,
            owner_password: "owner",
            access: Access::ALL,
            encrypt_metadata: true,
        },
        &mut Counter(0),
        &mut out,
    ) else {
        panic!("the locked fixture is written");
    };
    assert!(
        matches!(
            pdf_syntax::Document::open(out.clone()),
            Err(pdf_syntax::SyntaxError::PasswordRequired)
        ),
        "the fixture asks for a password, or the tests below test nothing"
    );
    out
}

/// Every name §7.6.4.1's prompt was raised under, in order.
fn prompts(events: &[Event]) -> Vec<DocumentId> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::PasswordRequired { document } => Some(*document),
            _ => None,
        })
        .collect()
}

/// `Command::Open` with a password, which is how a host answers §7.6.4.1's prompt.
fn retry(viewer: &mut Viewer, id: DocumentId, bytes: &[u8], password: &str) -> Vec<Event> {
    viewer
        .handle(Command::Open {
            id,
            bytes: bytes.to_vec().into(),
            password: Some(password.to_owned().into()),
            fragment: None,
        })
        .collect()
}

/// §12.6.4.7's file that asks for §7.6.4.1's password is asked about under the name the thread
/// replaces — the document the link was in, since Table 209 states no `/NewWindow` — and opens at
/// its bead once the password is given.
///
/// §7.6.4.1: "If this authentication attempt fails, the interactive PDF processor should prompt
/// for a password." The named wrong answers: a decline where a prompt is owed, a prompt under the
/// name a host offered for a window of its own, a retry that opens at the file's first page, and
/// a wrong password that ends the hold (ADR 1335).
#[test]
fn a_thread_file_that_asks_for_a_password_is_asked_about_and_opened_at_its_bead() {
    const OFFERED: DocumentId = DocumentId(9);
    let bytes = locked(articles(), 7);
    let (mut viewer, _) = threaded("<< /Type /Action /S /Thread /F (articles.pdf) /D 0 >>");
    viewer.handle(Command::Beside(Some(OFFERED))).for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::ThreadDocument,
            bytes: Some(bytes.clone()),
        })
        .collect();
    assert_eq!(prompts(&events), [DOCUMENT], "{:?}", notes(&events));
    assert!(
        !notes(&events).iter().any(|note| note.contains("declines")),
        "a file that wants a password is not one this reader cannot read: {:?}",
        notes(&events)
    );

    let wrong = retry(&mut viewer, DOCUMENT, &bytes, "wrong");
    assert_eq!(
        prompts(&wrong),
        [DOCUMENT],
        "asked again, under the same name"
    );

    let events = retry(&mut viewer, DOCUMENT, &bytes, PASSWORD);
    let opened: Vec<(DocumentId, usize)> = events
        .iter()
        .filter_map(|event| match event {
            Event::Opened { document, pages } => Some((*document, *pages)),
            _ => None,
        })
        .collect();
    assert_eq!(opened, [(DOCUMENT, 3)], "the file's three pages, in place");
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
        "the bead's page, the third: {turned:?}"
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("opened articles.pdf") && note.contains("at page 3")),
        "{:?}",
        notes(&events)
    );
}

/// §12.7.8's second file that asks for §7.6.4.1's password is asked about under the name a host
/// offered for it, and once the password is given it is drawn into the document that asked — which
/// stays open and stays itself — and the offered name is closed.
///
/// The named wrong answers: a decline where a prompt is owed, the next file asked for while this
/// one is unsettled, the template file opened as a document in place of the form, and a host left
/// holding a name nothing will ever open under (ADR 1335).
#[test]
fn a_named_page_file_that_asks_for_a_password_is_drawn_in_once_it_is_given() {
    const OFFERED: DocumentId = DocumentId(9);
    let bytes = locked(library(), 6);
    let (mut viewer, _) = importing();
    viewer.handle(Command::Beside(Some(OFFERED))).for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(bytes.clone()),
        })
        .collect();
    assert_eq!(prompts(&events), [OFFERED], "{:?}", notes(&events));
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("library.pdf asks for a password")),
        "{:?}",
        notes(&events)
    );
    assert!(
        !notes(&events).iter().any(|note| note.contains("declined")),
        "nothing is declined while the prompt stands: {:?}",
        notes(&events)
    );
    assert!(asked_for(&events).is_empty(), "one file at a time");

    let wrong = retry(&mut viewer, OFFERED, &bytes, "wrong");
    assert_eq!(
        prompts(&wrong),
        [OFFERED],
        "asked again, under the same name"
    );

    let events = retry(&mut viewer, OFFERED, &bytes, PASSWORD);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Closed(document) if *document == OFFERED)),
        "the name the prompt was raised under is closed: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. })),
        "the template file is not opened as a document"
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("library.pdf gave 1 appearance(s) and 0 page(s)")),
        "{:?}",
        notes(&events)
    );

    // A host that offered no name is asked under the form's own, and the form is not replaced.
    let (mut viewer, _) = importing();
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(bytes.clone()),
        })
        .collect();
    assert_eq!(prompts(&events), [DOCUMENT]);
    let events = retry(&mut viewer, DOCUMENT, &bytes, PASSWORD);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. } | Event::Closed(_))),
        "the form stays open and stays itself: {events:?}"
    );
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("library.pdf gave 1 appearance(s)")),
        "{:?}",
        notes(&events)
    );
}

/// §12.7.8's second file whose password prompt a person cancels is declined with the reason, the
/// references into it are let go with a sentence each, and the name the prompt was raised under
/// is given back.
///
/// §7.6.4.1 says only that the processor "should prompt for a password"; a prompt declined is the
/// file not supplied, which is `Command::Supply` with no bytes under the purpose it was supplied
/// for. The named wrong answers: the references left waiting until some later import asks for the
/// file again, a hold a later `Command::Open` under the offered name would still draw into the
/// form, and a decline that says nothing about why (ADR 1345).
#[test]
fn a_named_page_file_whose_password_is_not_given_is_declined_and_let_go() {
    const OFFERED: DocumentId = DocumentId(9);
    let bytes = locked(library(), 6);
    let (mut viewer, _) = importing();
    viewer.handle(Command::Beside(Some(OFFERED))).for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(bytes.clone()),
        })
        .collect();
    assert_eq!(prompts(&events), [OFFERED], "{:?}", notes(&events));

    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: None,
        })
        .collect();
    let said = notes(&events);
    assert!(
        said.iter()
            .any(|note| note.contains("library.pdf was not opened")
                && note.contains("password it asks for was not given")),
        "the reason is the password: {said:?}"
    );
    assert!(
        said.iter()
            .any(|note| note.contains("declined") && note.contains("/APRef /N")),
        "the reference it was for is let go by name: {said:?}"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Closed(document) if *document == OFFERED)),
        "the name the prompt was raised under is given back: {events:?}"
    );
    assert!(asked_for(&events).is_empty(), "there was no second file");

    // Nothing is waiting any more: the same file supplied again gives nothing, and the password
    // retried under the offered name is no longer drawn into the form.
    let again: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(library()),
        })
        .collect();
    assert!(
        !notes(&again).iter().any(|note| note.contains("gave")),
        "{:?}",
        notes(&again)
    );
    let retried = retry(&mut viewer, OFFERED, &bytes, PASSWORD);
    assert!(
        !notes(&retried)
            .iter()
            .any(|note| note.contains("library.pdf gave")),
        "the hold ended with the decline: {:?}",
        notes(&retried)
    );
}

/// §12.6.4.7's file whose password prompt a person cancels declines the link with the reason,
/// and the source document stays itself (ADR 1345).
#[test]
fn a_thread_file_whose_password_is_not_given_declines_the_link_with_the_reason() {
    let bytes = locked(articles(), 7);
    let (mut viewer, _) = threaded("<< /Type /Action /S /Thread /F (articles.pdf) /D 0 >>");
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::ThreadDocument,
            bytes: Some(bytes),
        })
        .collect();
    assert_eq!(prompts(&events), [DOCUMENT]);
    let events: Vec<Event> = viewer
        .handle(Command::Supply {
            purpose: Purpose::ThreadDocument,
            bytes: None,
        })
        .collect();
    let said = notes(&events);
    assert!(
        said.iter()
            .any(|note| note.contains("Thread: articles.pdf was not opened")
                && note.contains("(§7.6.4.1)")),
        "{said:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Closed(_) | Event::Opened { .. })),
        "the source is neither closed nor replaced: {events:?}"
    );
}

/// A second file whose template holds a text field, for a form that comes with its page.
fn library_with_a_field() -> Vec<u8> {
    library_whose_field_states("")
}

/// What the page shown says of its fields.
fn fields(viewer: &Viewer) -> Vec<(String, Option<String>)> {
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        return Vec::new();
    };
    fields
        .into_iter()
        .map(|field| {
            (
                field.name.qualified.to_string(),
                field.value.map(|shown| shown.text),
            )
        })
        .collect()
}

fn pages(viewer: &Viewer) -> usize {
    let Answer::Count(pages) = viewer.query(Query::PageCount) else {
        return 0;
    };
    pages
}

/// ISO 32000-2 §12.7.8.3.3: the template of a second file is added with its field, which a person
/// fills and saves as any other; an undo takes the page back and its field with it, and a redo
/// brings back both, and what was typed after them (ADR 10082).
#[test]
fn a_page_of_a_second_file_is_filled_undone_and_saved() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let fdf = b"%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [ << /Templates [ \
        << /TRef << /Name (stamp) /F (library.pdf) >> >> ] >> ] >> >>\nendobj\n\
        trailer\n<< /Root 1 0 R >>\n%%EOF\n";
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes: form().into(),
            password: None,
            fragment: None,
        },
        Command::Activate(pdf_syntax::ObjectId::new(5, 0)),
        Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(fdf.to_vec()),
        },
        Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(library_with_a_field()),
        },
        Command::GoTo(PageTarget::Last),
    ] {
        viewer.handle(command).for_each(drop);
    }
    let order = |value: &str| vec![("order".to_owned(), Some(value.to_owned()))];
    assert_eq!(pages(&viewer), 2);
    assert_eq!(fields(&viewer), order("stated"));
    viewer
        .handle(Command::Edit(viewer_core::Edit::SetField {
            field: "order".into(),
            value: viewer_core::Entered::Text("typed".to_owned()),
        }))
        .for_each(drop);
    assert_eq!(fields(&viewer), order("typed"));

    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!((pages(&viewer), fields(&viewer)), (2, order("stated")));
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(pages(&viewer), 1, "the page went");
    assert_eq!(
        fields(&viewer)
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>(),
        ["press"],
        "and the reader is on the page there is"
    );
    viewer.handle(Command::Redo).for_each(drop);
    viewer.handle(Command::Redo).for_each(drop);
    viewer
        .handle(Command::GoTo(PageTarget::Last))
        .for_each(drop);
    assert_eq!((pages(&viewer), fields(&viewer)), (2, order("typed")));

    let bytes = viewer
        .handle(Command::Save)
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes),
            _ => None,
        })
        .expect("the document is saved");
    let mut again = Viewer::new(400, 400, 1.0);
    again
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    again.handle(Command::GoTo(PageTarget::Last)).for_each(drop);
    assert_eq!((pages(&again), fields(&again)), (2, order("typed")));
}

/// The document a page is brought into: a text field `own`, a link that imports, a button whose
/// script asks for the focus on `order`, and on the page itself the reset of `own` as it opens.
fn receiving() -> Vec<u8> {
    assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 7 0 R] \
          /DR << /Font << /Helv 6 0 R >> >> /DA (/Helv 12 Tf 0 g) >> >>"
            .to_vec(),
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [5 0 R 7 0 R 4 0 R] \
          /AA << /O << /S /ResetForm /Fields [(own)] >> >> >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx /T (own) \
          /V (first) /DV (first) >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Link /Rect [0 0 20 20] \
          /A << /Type /Action /S /ImportData /F (data.fdf) >> >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
        b"<< /Type /Annot /Subtype /Widget /Rect [100 0 180 20] /F 4 /FT /Btn /Ff 65536 \
          /T (there) /A << /S /JavaScript /JS (focus) >> >>"
            .to_vec(),
    ])
}

/// The same with `entries` more in the field.
fn library_whose_field_states(entries: &str) -> Vec<u8> {
    assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] \
          /DR << /Font << /Helv 6 0 R >> >> /DA (/Helv 12 Tf 0 g) >> \
          /Names << /Templates << /Names [(stamp) 4 0 R] >> >> >>"
            .to_vec(),
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        b"<< /Type /Template /MediaBox [0 0 160 30] /Annots [5 0 R] >>".to_vec(),
        format!(
            "<< /Type /Annot /Subtype /Widget /Rect [5 5 150 25] /F 4 /P 4 0 R /FT /Tx \
             /T (order) /V (stated) /DV (stated) {entries} >>"
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ])
}

/// Carries out `command` and answers what it said.
fn does(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

/// Imports into the document open the page of `library`, and answers what the last supply said.
fn brings(viewer: &mut Viewer, library: Vec<u8>) -> Vec<Event> {
    does(viewer, Command::Activate(pdf_syntax::ObjectId::new(5, 0)));
    let fdf = b"%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [ << /Templates [ \
        << /TRef << /Name (stamp) /F (library.pdf) >> >> ] >> ] >> >>\nendobj\n\
        trailer\n<< /Root 1 0 R >>\n%%EOF\n";
    does(
        viewer,
        Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(fdf.to_vec()),
        },
    );
    does(
        viewer,
        Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(library),
        },
    )
}

/// [`receiving`] open under `scripting`.
fn received(scripting: Option<Scripting>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    if let Some(scripting) = scripting {
        does(&mut viewer, Command::Scripts(scripting));
    }
    does(
        &mut viewer,
        Command::Open {
            id: DOCUMENT,
            bytes: receiving().into(),
            password: None,
            fragment: None,
        },
    );
    does(&mut viewer, Command::Presented);
    viewer
}

fn types(viewer: &mut Viewer, field: &str, text: &str) {
    does(
        viewer,
        Command::Edit(viewer_core::Edit::SetField {
            field: field.into(),
            value: viewer_core::Entered::Text(text.to_owned()),
        }),
    );
}

/// The value a field of the page shown holds.
fn holds(viewer: &Viewer, field: &str) -> Option<String> {
    fields(viewer)
        .into_iter()
        .find(|(name, _)| name == field)
        .and_then(|(_, value)| value)
}

/// Each page the events say the reader is on now, and of how many.
fn announced(events: &[Event]) -> Vec<(usize, usize)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::PageChanged { index, of, .. } => Some((*index, *of)),
            _ => None,
        })
        .collect()
}

/// The widget with the focus, where it is one of the file brought: its objects are numbered after
/// this document's seven (ADR 10082).
fn focus_is_brought(viewer: &Viewer) -> bool {
    matches!(viewer.query(Query::Focus), Answer::Focus { object, .. } if object.number > 7)
}

/// ISO 32000-2 Table 31's `/Tabs` is "the tab order that shall be used for annotations on the
/// page", and an added page is one: the tab key reaches its field there and from the page before
/// it (ADR 10227).
#[test]
fn the_tab_key_reaches_the_field_of_an_added_page() {
    let mut viewer = received(None);
    brings(&mut viewer, library_with_a_field());
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    does(&mut viewer, Command::Focused(FocusMove::Next));
    assert!(focus_is_brought(&viewer), "on the page itself");

    does(&mut viewer, Command::Focused(FocusMove::None));
    does(&mut viewer, Command::GoTo(PageTarget::First));
    let mut turned = Vec::new();
    // Page one has three annotations, so the fourth stop is the next page's.
    for _ in 0..4 {
        turned.extend(announced(&does(
            &mut viewer,
            Command::Focused(FocusMove::Next),
        )));
    }
    assert_eq!(turned, [(1, 2)], "from the page before it");
    assert!(focus_is_brought(&viewer));
}

/// Table 197's `/PO` is "\[a]n action that shall be performed when the page containing the
/// annotation is opened", and the page containing it may be an added one.
#[test]
fn the_actions_of_a_brought_field_are_performed_as_its_page_opens() {
    let mut viewer = received(None);
    brings(
        &mut viewer,
        library_whose_field_states("/AA << /PO << /S /ResetForm /Fields [(order)] >> >>"),
    );
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    types(&mut viewer, "order", "typed");
    assert_eq!(holds(&viewer, "order").as_deref(), Some("typed"));
    does(&mut viewer, Command::GoTo(PageTarget::First));
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    assert_eq!(holds(&viewer, "order").as_deref(), Some("stated"));
}

/// A runner that answers the button's script by asking for the focus on `order`.
#[derive(Debug)]
struct Focusing;

impl ScriptRunner for Focusing {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let edits = if event.script == "focus" {
            vec![ScriptEdit::Focus {
                field: "order".to_owned(),
                widget: None,
            }]
        } else {
            Vec::new()
        };
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits,
            report: Vec::new(),
        }
    }
}

impl ScriptRunners for Focusing {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Self)
    }
}

/// A script's `setFocus` on a field of an added page turns to the page, as on any other.
#[test]
fn a_script_that_focuses_a_brought_field_turns_to_its_page() {
    let mut viewer = received(Some(Scripting::Run(Arc::new(Focusing))));
    brings(&mut viewer, library_with_a_field());
    let events = does(
        &mut viewer,
        Command::Activate(pdf_syntax::ObjectId::new(7, 0)),
    );
    assert_eq!(announced(&events), [(1, 2)], "{events:?}");
    assert!(focus_is_brought(&viewer));
}

/// Pages added and taken back are told to the host as they come and go, and an undo that takes
/// the page being read turns the reader to another: Table 198's `/O` is "\[a]n action that shall
/// be performed when the page is opened", whatever opened it, and once (ADR 10228).
#[test]
fn an_undo_that_takes_the_page_being_read_is_a_turn() {
    let mut viewer = received(None);
    types(&mut viewer, "own", "typed");
    let supplied = brings(&mut viewer, library_with_a_field());
    assert_eq!(announced(&supplied), [(0, 2)], "the count is told");
    assert_eq!(holds(&viewer, "own").as_deref(), Some("typed"));

    does(&mut viewer, Command::GoTo(PageTarget::Last));
    let undone = does(&mut viewer, Command::Undo);
    assert_eq!(announced(&undone), [(0, 1)], "{undone:?}");
    assert_eq!(
        holds(&viewer, "own").as_deref(),
        Some("first"),
        "the page arrived at reset it as it opened"
    );

    // The reader stays where they are, on a document of one page more, and then of one less.
    let redone = does(&mut viewer, Command::Redo);
    assert_eq!(announced(&redone), [(0, 2)], "{redone:?}");
    let undone = does(&mut viewer, Command::Undo);
    assert_eq!(announced(&undone), [(0, 1)], "{undone:?}");

    // The same file again, after the first was taken back, is a page like the first.
    let again = brings(&mut viewer, library_with_a_field());
    assert_eq!(announced(&again), [(0, 2)], "{again:?}");
}
