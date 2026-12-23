//! What a restricted operation writes, prints or opens is the asking document's, whichever tab is
//! in front when the answer arrives (ADR 9789): `restriction`'s rule that an answer acts on exactly
//! what was asked.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pdf_model::restriction::Operation;
use viewer_core::{Answer, DocumentId, Event, Query, RestrictionLevel};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::policy::Words;
use viewer_host::{Key, Modifiers};

use super::print_losses_tests::written;
use super::{OwedKind, Window};

/// A page of 300 by 300 points whose ISO 32000-2 §12.2 `/Enforce` holds its print scaling, which a
/// print at the *ask* level for that preference puts a question about.
const ENFORCING: &[&str] = &[
    "<< /Type /Catalog /Pages 2 0 R \
     /ViewerPreferences << /PrintScaling /None /Enforce [/PrintScaling] >> >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
];

/// A page of 200 by 200 points that restricts nothing.
const PLAIN: &[&str] = &[
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
];

/// `one.pdf` and `two.pdf`, each in a directory of its own, the first in front.
struct Two {
    /// The window.
    window: Window,
    /// The directory both directories are in.
    root: PathBuf,
    /// The first document's file.
    first: PathBuf,
    /// The second document's file.
    second: PathBuf,
}

impl Two {
    /// A window on `first` written by `write`, with [`PLAIN`] beside it.
    fn open(name: &str, write: impl FnOnce(&Path)) -> Self {
        let root =
            std::env::temp_dir().join(format!("quorra-answered-for-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (first, second) = (root.join("a/one.pdf"), root.join("b/two.pdf"));
        for path in [&first, &second] {
            std::fs::create_dir_all(path.parent().expect("a directory")).expect("a directory");
        }
        write(&first);
        written(&second, PLAIN);
        let mut words = Words::default();
        words.restrict(Operation::OverridePreference, RestrictionLevel::Ask);
        words.archive(Some(
            viewer_host::archiving::chosen("2b:at-least-a-scan").expect("a shipped profile"),
        ));
        let mut window = Window::open(&first, None, words).expect("open");
        window.resize(400, 400, 1.0).expect("resize");
        let until = Instant::now()
            .checked_add(Duration::from_mins(2))
            .expect("a bounded deadline");
        while window.state.anticipated.is_some() && Instant::now() < until {
            window.tick();
        }
        window.open_beside(&second);
        window.choose_document(0).expect("the first tab");
        drop(window.take_owed());
        Self {
            window,
            root,
            first,
            second,
        }
    }

    /// The names of the files beside `document`, itself among them.
    fn beside(document: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(document.parent().expect("a directory"))
            .expect("the directory lists")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

impl Drop for Two {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Every record the window owes since it was last asked, as kind and text.
fn owed(window: &mut Window) -> Vec<(OwedKind, String)> {
    let owed = window.take_owed();
    (0..owed.len())
        .filter_map(|index| {
            let kind = owed.kind(index)?;
            Some((kind, owed.text(index).unwrap_or_default().to_owned()))
        })
        .collect()
}

/// How many of `records` are of `kind`.
fn count(records: &[(OwedKind, String)], kind: OwedKind) -> usize {
    records.iter().filter(|(of, _)| *of == kind).count()
}

/// The core granted `granted` while the other tab was in front.
fn granted(window: &mut Window, event: Event) {
    window.choose_document(1).expect("the second tab");
    let mut queue = VecDeque::new();
    window.react(event, &mut queue);
    window.drain(queue);
}

/// ISO 32000-2 §7.11.4's embedded file goes beside the document it was embedded in.
#[test]
fn an_extracted_file_is_written_beside_the_document_it_came_out_of() {
    let mut two = Two::open("extract", |path| written(path, PLAIN));
    let document = two.window.state.documents.focused();
    granted(
        &mut two.window,
        Event::Extracted {
            document,
            asked: viewer_core::Extraction::Asked,
            name: "notes.txt".to_owned(),
            bytes: b"a line".to_vec(),
            fragment: None,
        },
    );
    assert_eq!(Two::beside(&two.first), ["notes.txt", "one.pdf"]);
    assert_eq!(Two::beside(&two.second), ["two.pdf"]);
}

/// A document taken out of another opens under a name in that one's directory, which its own
/// relative names and its save resolve against.
#[test]
fn an_embedded_document_is_named_beside_the_document_it_came_out_of() {
    let mut two = Two::open("embedded", |path| written(path, PLAIN));
    let document = two.window.state.documents.focused();
    let bytes = std::fs::read(&two.second).expect("a document");
    two.window.choose_document(1).expect("the second tab");
    two.window.open_embedded(document, "inner.pdf", bytes, None);
    two.window.open_the_next();
    let index = two
        .window
        .state
        .documents
        .iter()
        .position(|(_, label)| label == "inner.pdf")
        .expect("the embedded document has a tab");
    two.window.choose_document(index).expect("its tab");
    assert_eq!(
        two.window.state.showing.path,
        two.first.with_file_name("inner.pdf")
    );
}

/// ISO 19005's converted copy goes beside the document it is a copy of.
#[test]
fn a_converted_copy_is_written_beside_the_document_it_is_of() {
    super::worker_programs::require(&super::worker_programs::TRANSFORM);
    let mut two = Two::open("archive", |path| {
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
            path,
        )
        .expect("the application note is copied");
    });
    let document = two.window.state.documents.focused();
    let asked = viewer_host::archiving::chosen("2b:at-least-a-scan").expect("a shipped profile");
    let bytes = std::fs::read(&two.first).expect("the document");
    granted(
        &mut two.window,
        Event::Archiving {
            document,
            bytes: bytes.into(),
            asked: asked.clone(),
        },
    );
    let until = Instant::now()
        .checked_add(Duration::from_mins(5))
        .expect("a bounded deadline");
    while two.window.state.converter.is_running() && Instant::now() < until {
        two.window.tick();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(Two::beside(&two.second), ["two.pdf"]);
    assert!(
        viewer_host::archiving::beside(&two.first, asked.target).exists(),
        "{:?} and {:?}",
        Two::beside(&two.first),
        owed(&mut two.window)
    );
}

/// The width of the page a print operation of the document in front would put on the paper.
fn printed_width(window: &Window) -> Option<f32> {
    match window.state.viewer.query(Query::PrintSize(0)) {
        Answer::PrintSize(size) => Some(size.width),
        _ => None,
    }
}

/// The question [`ENFORCING`]'s print puts, by its number, with the second tab then in front.
fn asked_and_left(two: &mut Two) -> (DocumentId, u64) {
    let first = two.window.state.documents.focused();
    let _ = two.window.press(Key::P, Modifiers::CTRL);
    let batch = two.window.take_owed();
    let question = (0..batch.len())
        .find_map(|index| batch.question(index).ok())
        .expect("the held scaling is asked about");
    assert_eq!(two.window.state.printing, None, "nothing granted yet");
    two.window.choose_document(1).expect("the second tab");
    drop(two.window.take_owed());
    (first, question)
}

/// The job a host draws is the document in front's, so the one granted comes to the front to be
/// printed (§8.11.4.5's print operation is one document's).
#[test]
fn a_print_granted_late_is_of_the_document_it_was_asked_for() {
    let mut two = Two::open("print", |path| written(path, ENFORCING));
    let (first, question) = asked_and_left(&mut two);
    two.window
        .answer_question(question, true)
        .expect("the question waits");
    assert_eq!(count(&owed(&mut two.window), OwedKind::Print), 1);
    assert_eq!(two.window.state.printing, Some(first));
    assert_eq!(two.window.state.documents.focused(), first, "its own tab");
    assert_eq!(printed_width(&two.window), Some(300.0));
}

/// A print answered while another document's job stands starts once that job is over: the job on
/// the paper keeps the front (ADR 4363).
#[test]
fn a_print_answered_during_another_waits_for_it() {
    let mut two = Two::open("two-prints", |path| written(path, ENFORCING));
    let (first, question) = asked_and_left(&mut two);
    let second = two.window.state.documents.focused();
    let _ = two.window.press(Key::P, Modifiers::CTRL);
    assert_eq!(two.window.state.printing, Some(second));
    drop(two.window.take_owed());

    two.window
        .answer_question(question, true)
        .expect("the question waits");
    let records = owed(&mut two.window);
    assert_eq!(count(&records, OwedKind::Print), 0, "{records:?}");
    assert!(
        records
            .iter()
            .any(|(_, text)| text == viewer_host::printing::HELD),
        "{records:?}"
    );
    assert_eq!(printed_width(&two.window), Some(200.0), "the job standing");

    two.window.print_finish().expect("the second's job ends");
    assert_eq!(two.window.state.printing, Some(first));
    assert_eq!(count(&owed(&mut two.window), OwedKind::Print), 1);
    assert_eq!(printed_width(&two.window), Some(300.0));
}
