//! The two acts a document asks of this machine that `doc/questions/A1157` gave four levels to,
//! each at every level in a real window (ADR 3991): §12.7.6.4's import of a file beside the
//! document, and Table 29's `/PageMode /FullScreen`.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use viewer_core::{Command, Event, Purpose};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::policy::{Level, Policy};

use super::{OwedKind, Window};

/// One empty page, with `catalog` added to the catalog.
fn document(path: &Path, catalog: &str) {
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> >>".to_owned(),
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(
            pdf,
            "{} 0 obj\n{object}\nendobj",
            index.checked_add(1).expect("three fixture objects")
        )
        .expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    std::fs::write(path, pdf).expect("fixture");
}

/// A window on a document in a directory of its own, with `policy` at `level`.
fn window(name: &str, catalog: &str, policy: Policy, level: Level) -> (Window, PathBuf) {
    let directory = std::env::temp_dir().join(format!("quorra-acts-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("form.pdf");
    document(&path, catalog);
    std::fs::write(directory.join("data.fdf"), b"%FDF-1.2\n").expect("the file beside it");
    let mut words = viewer_host::policy::Words::default();
    words.set(policy, level).expect("a four-level act");
    let mut window = Window::open(&path, None, words).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    (window, directory)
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

/// The document asks for `data.fdf`, as a click on an import-data action makes it, and answers
/// what the window queued for the core.
fn import(window: &mut Window) -> VecDeque<Command> {
    let document = window.state.documents.focused();
    let mut queue = VecDeque::new();
    window.react(
        Event::NeedsFile {
            document,
            purpose: Purpose::ImportData,
            name: "data.fdf".to_owned(),
            beside: false,
            number: viewer_core::QuestionNumber::new(1),
        },
        &mut queue,
    );
    queue
}

/// Whether the queue supplies the import with the file's bytes, without them, or not at all.
fn supplied(queue: &VecDeque<Command>) -> Option<bool> {
    queue.iter().find_map(|command| match command.bare() {
        Command::SupplyFor {
            purpose: Purpose::ImportData,
            bytes,
            ..
        } => Some(bytes.is_some()),
        _ => None,
    })
}

/// Refuse supplies nothing and says so; ask asks and supplies nothing yet; warn reads and says so;
/// read reads.
#[test]
fn the_import_beside_the_document_at_each_level() {
    let (mut refused, directory) = window("import-refuse", "", Policy::ImportData, Level::Refuse);
    let _ = owed(&mut refused);
    assert_eq!(supplied(&import(&mut refused)), Some(false));
    let said = owed(&mut refused);
    assert!(
        said.iter()
            .any(|(_, text)| text.contains("data.fdf") && text.contains("not read")),
        "{said:?}"
    );
    let _ = std::fs::remove_dir_all(directory);

    let (mut asking, directory) = window("import-ask", "", Policy::ImportData, Level::Ask);
    let _ = owed(&mut asking);
    assert_eq!(
        supplied(&import(&mut asking)),
        None,
        "nothing is read before the answer"
    );
    let asked = owed(&mut asking);
    assert!(
        asked
            .iter()
            .any(|(kind, text)| *kind == OwedKind::Question && text.contains("data.fdf")),
        "{asked:?}"
    );
    asking.answer_what_waits(false).expect("a question waits");
    let declined = owed(&mut asking);
    assert!(
        declined
            .iter()
            .any(|(_, text)| text.contains("was not read")),
        "{declined:?}"
    );
    let _ = std::fs::remove_dir_all(directory);

    let (mut warned, directory) = window("import-warn", "", Policy::ImportData, Level::Warn);
    let _ = owed(&mut warned);
    assert_eq!(supplied(&import(&mut warned)), Some(true));
    let said = owed(&mut warned);
    assert!(
        said.iter().any(|(_, text)| text.contains("without asking")),
        "{said:?}"
    );
    let _ = std::fs::remove_dir_all(directory);

    let (mut read, directory) = window("import-read", "", Policy::ImportData, Level::Proceed);
    let _ = owed(&mut read);
    assert_eq!(supplied(&import(&mut read)), Some(true));
    let _ = std::fs::remove_dir_all(directory);
}

/// Refuse keeps the window and says so; ask keeps it and asks, and a `yes` presents full screen;
/// warn presents it and says so, with the status line shown for the sentence (ADR 3981); enter
/// presents it.
#[test]
fn a_document_asking_for_full_screen_at_each_level() {
    const ASKS: &str = "/PageMode /FullScreen";
    let (mut refused, directory) = window("fs-refuse", ASKS, Policy::FullScreen, Level::Refuse);
    assert!(!refused.state.presenting.full_screen());
    let said = owed(&mut refused);
    assert!(
        said.iter()
            .any(|(_, text)| text.contains("asks to open full screen")),
        "{said:?}"
    );
    let _ = std::fs::remove_dir_all(directory);

    let (mut asking, directory) = window("fs-ask", ASKS, Policy::FullScreen, Level::Ask);
    assert!(
        !asking.state.presenting.full_screen(),
        "not before the answer"
    );
    let asked = owed(&mut asking);
    assert!(
        asked
            .iter()
            .any(|(kind, text)| *kind == OwedKind::Question
                && text.contains("asks to open full screen")),
        "{asked:?}"
    );
    asking.answer_what_waits(true).expect("a question waits");
    assert!(asking.state.presenting.full_screen(), "a yes presents it");
    assert_eq!(
        asking.state.presenting.on_exit(),
        Some(pdf_model::viewer_preferences::PageMode::UseNone),
        "and §12.2's way back out is the catalog's"
    );
    let _ = std::fs::remove_dir_all(directory);

    let (mut warned, directory) = window("fs-warn", ASKS, Policy::FullScreen, Level::Warn);
    assert!(warned.state.presenting.full_screen());
    assert!(
        warned.state.presenting.chrome().window_ui,
        "the warning brings the status line back in full screen (ADR 3981)"
    );
    let said = owed(&mut warned);
    assert!(
        said.iter().any(|(_, text)| text.contains("without asking")),
        "{said:?}"
    );
    let _ = std::fs::remove_dir_all(directory);

    let (entered, directory) = window("fs-enter", ASKS, Policy::FullScreen, Level::Proceed);
    assert!(entered.state.presenting.full_screen());
    let _ = std::fs::remove_dir_all(directory);
}

/// A signed document stays in the window at the level that lets every other one in, and a person puts it
/// on the whole screen as any other (ADR 11490).
#[test]
fn a_signed_document_does_not_take_the_screen_by_itself() {
    const SIGNED: &str = "/PageMode /FullScreen /AcroForm << /SigFlags 1 /Fields [<< /FT /Sig \
                          /T (one) /V << /Type /Sig /Filter /Adobe.PPKLite /SubFilter \
                          /adbe.pkcs7.detached /ByteRange [0 10 20 10] /Contents <00> >> >>] >>";
    let (mut held, directory) = window("fs-signed", SIGNED, Policy::FullScreen, Level::Proceed);
    assert!(!held.state.presenting.full_screen());
    let said = owed(&mut held);
    assert!(
        said.iter().any(|(_, text)| text.contains("it is signed")),
        "{said:?}"
    );
    held.presentation(false);
    assert!(
        held.state.presenting.full_screen(),
        "a person can always present it"
    );
    let _ = std::fs::remove_dir_all(directory);
}

/// The default is `ask` for both (`doc/questions/A1157`).
#[test]
fn both_acts_ask_by_default_in_a_window() {
    let path = std::env::temp_dir().join(format!("quorra-acts-{}-default.pdf", std::process::id()));
    document(&path, "/PageMode /FullScreen");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    assert!(!window.state.presenting.full_screen());
    assert_eq!(
        window.state.restrictions.import_data(),
        viewer_host::ImportedData::Ask
    );
    let _ = std::fs::remove_file(path);
}

/// A question names its three words for a host's dialogue — the act as its title, and the two
/// answers — so that no host writes them down, or titles every question alike.
#[test]
fn a_question_carries_its_own_title_and_the_words_of_its_two_answers() {
    use crate::QuestionLabelKind;

    let (mut asking, directory) = window("labels", "", Policy::ImportData, Level::Ask);
    let _ = owed(&mut asking);
    let _ = import(&mut asking);
    let records = asking.take_owed();
    let index = (0..records.len())
        .find(|index| records.kind(*index) == Some(OwedKind::Question))
        .expect("ask puts a question");
    let label = |kind| {
        records
            .question_label(index, kind)
            .expect("a question's words")
    };
    assert_eq!(
        label(QuestionLabelKind::Title),
        viewer_host::restriction::Subject::Import.title()
    );
    assert_eq!(
        label(QuestionLabelKind::GoAhead),
        viewer_host::restriction::GO_AHEAD
    );
    assert_eq!(
        label(QuestionLabelKind::DoNot),
        viewer_host::restriction::DO_NOT
    );
    let _ = std::fs::remove_dir_all(directory);
}
