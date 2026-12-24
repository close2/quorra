//! An answer reaches the document that asked, whichever tab is in front when it is given (ADR
//! 9742): the file is looked for beside the asking document and supplied to it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use viewer_core::{Answer, PointerAction, Query};
use viewer_host::policy::{Level, Policy, Words};

use super::{OwedKind, Window};

/// `pages` empty pages, the first holding a text field and two links: the upper half imports
/// `data.fdf` (ISO 32000-2 §12.7.6.4) and the band under it goes to `other.pdf` (§12.6.4.3).
fn document(pages: usize) -> String {
    let kids: String = (0..pages).fold(String::new(), |mut kids, page| {
        let number = if page == 0 { 3 } else { page.saturating_add(6) };
        let _ = write!(kids, "{number} 0 R ");
        kids
    });
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /DA (/Helv 12 Tf 0 g) >> >>"
            .to_owned(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
         /Annots [4 0 R 5 0 R 6 0 R] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (named) /Rect [20 20 220 50] /F 4 >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 200 400 400] /Border [0 0 0] \
         /A << /S /ImportData /F (data.fdf) >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 100 400 200] /Border [0 0 0] \
         /A << /S /GoToR /F (other.pdf) /D [0 /Fit] >> >>"
            .to_owned(),
    ];
    for _ in 1..pages {
        objects.push(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> >>".to_owned(),
        );
    }
    let size = objects.len().saturating_add(1);
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    pdf
}

/// A document in the directory `name` of `root`, beside a `data.fdf` that names the directory and
/// a three-page `other.pdf`.
fn folder(root: &Path, name: &str) -> PathBuf {
    let directory = root.join(name);
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("form.pdf");
    std::fs::write(&path, document(1)).expect("the document");
    std::fs::write(directory.join("other.pdf"), document(3)).expect("the file it links to");
    std::fs::write(
        directory.join("data.fdf"),
        format!(
            "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (named) /V ({name}) >>] >> >>\nendobj\n\
             trailer\n<< /Root 1 0 R >>\n%%EOF\n"
        ),
    )
    .expect("the form data beside it");
    path
}

/// Two documents, each in a directory of its own, the first in front; both levels ask.
fn two(name: &str) -> (Window, PathBuf) {
    let root = std::env::temp_dir().join(format!("quorra-asker-{}-{name}", std::process::id()));
    let (first, second) = (folder(&root, "first"), folder(&root, "second"));
    let mut words = Words::default();
    for policy in [Policy::ImportData, Policy::RemoteDocuments] {
        words.set(policy, Level::Ask).expect("a four-level act");
    }
    let mut window = Window::open(&first, None, words).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window.open_beside(&second);
    window.choose_document(0).expect("the first tab");
    let _ = window.take_owed();
    (window, root)
}

/// A press and a release at `at`.
fn click(window: &mut Window, at: (f32, f32)) {
    let _ = window.pointer(at, PointerAction::Pressed);
    let _ = window.pointer(at, PointerAction::Released);
}

/// The number of the one question the window owes.
fn asked(window: &mut Window) -> u64 {
    let owed = window.take_owed();
    let questions: Vec<u64> = (0..owed.len())
        .filter(|&index| owed.kind(index) == Some(OwedKind::Question))
        .map(|index| owed.question(index).expect("a question's number"))
        .collect();
    let [question] = questions.as_slice() else {
        panic!("one question is owed: {questions:?}");
    };
    *question
}

/// What the field of the document in front holds.
fn value(window: &Window) -> Option<String> {
    let Answer::Fields(fields) = window.state.viewer.query(Query::Fields) else {
        panic!("the window answers its fields");
    };
    fields
        .into_iter()
        .find(|field| field.name.qualified == "named")
        .and_then(|field| field.value)
        .map(|value| value.text)
        .filter(|text| !text.is_empty())
}

/// How many pages the document in front has.
fn pages(window: &Window) -> usize {
    match window.state.viewer.query(Query::PageCount) {
        Answer::Count(pages) => pages,
        other => panic!("Query::PageCount answered {other:?}"),
    }
}

#[test]
fn a_yes_imports_the_file_beside_the_document_that_asked_into_that_document() {
    let (mut window, root) = two("import");
    click(&mut window, (200.0, 100.0));
    let question = asked(&mut window);
    window.choose_document(1).expect("the second tab");
    window
        .answer_question(question, true)
        .expect("the first document's question waits");
    assert_eq!(value(&window), None, "nothing asked for the second's");
    window.choose_document(0).expect("the first tab");
    assert_eq!(value(&window).as_deref(), Some("first"));
    std::fs::remove_dir_all(&root).expect("the fixtures are removed");
}

#[test]
fn a_yes_to_another_file_opens_it_in_the_tab_of_the_document_that_named_it() {
    let (mut window, root) = two("remote");
    let first = window.state.documents.focused();
    click(&mut window, (200.0, 250.0));
    let question = asked(&mut window);
    window.choose_document(1).expect("the second tab");
    window
        .set_field_text("named", "typed".to_owned())
        .expect("the second document's field");
    window
        .answer_question(question, true)
        .expect("the first document's question waits");
    assert_eq!(window.state.documents.focused(), first, "the asker's tab");
    assert_eq!(pages(&window), 3, "the file beside the first document");
    window.choose_document(1).expect("the second tab");
    assert_eq!(pages(&window), 1, "the second document stands");
    assert_eq!(value(&window).as_deref(), Some("typed"));
    assert!(
        window.state.showing.typed_paths.commit_all().is_empty(),
        "its field was finished with as the first took the front (ADR 9752)"
    );
    std::fs::remove_dir_all(&root).expect("the fixtures are removed");
}

/// ISO 32000-2 §12.7.5.3's field is finished with as its page is left, whatever turned the page: the
/// caller's control goes with it, and names a field the next page does not have (ADR 9986).
#[test]
fn a_field_being_typed_in_is_finished_with_as_its_page_is_turned() {
    let (mut window, root) = two("turned");
    window.choose_document(1).expect("the second tab");
    click(&mut window, (200.0, 250.0));
    let question = asked(&mut window);
    window
        .answer_question(question, true)
        .expect("the file of three pages");
    window
        .set_field_text("named", "typed".to_owned())
        .expect("the first page's field");
    assert!(!window.state.showing.typed_paths.is_empty());
    window.go_to_page(1).expect("the second page");
    assert!(
        window.state.showing.typed_paths.is_empty(),
        "the field was finished with as its page was left"
    );
    window.go_to_page(0).expect("the first page");
    // The page's fields are answered once the page is read, which another thread does.
    let began = std::time::Instant::now();
    while value(&window).is_none() && began.elapsed() < std::time::Duration::from_mins(2) {
        std::thread::sleep(viewer_host::drawing::POLL);
        window.tick();
    }
    assert_eq!(value(&window).as_deref(), Some("typed"));
    std::fs::remove_dir_all(&root).expect("the fixtures are removed");
}

#[test]
fn a_yes_after_the_asking_document_closed_reads_nothing_and_says_so() {
    let (mut window, root) = two("closed");
    click(&mut window, (200.0, 100.0));
    let question = asked(&mut window);
    assert!(!window.close_document(), "the second document stands");
    window
        .answer_question(question, true)
        .expect("the question outlives the tab");
    assert_eq!(value(&window), None);
    let owed = window.take_owed();
    assert!(
        (0..owed.len()).any(|index| owed
            .text(index)
            .is_ok_and(|text| text.contains("closed before you answered"))),
        "{owed:?}"
    );
    std::fs::remove_dir_all(&root).expect("the fixtures are removed");
}
