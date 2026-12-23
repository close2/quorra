//! A file that takes another's place in its tab is asked about in its own words (ADR 9837). Drives
//! the Qt host's Rust callbacks as the question's dialogue calls them, without a `QApplication`.

use pdf_model::view::WidgetAppearances;
use viewer_host::native_window::Asked;
use viewer_host::policy::{Level, Policy, Words};
use viewer_host::trace::Trace;

use super::{Host, runs_and_replaces};

/// The first file's open action asks to run its script and to open the second in its place. A yes
/// to the second question withdraws the first, and the yes that follows is to the words then up:
/// the second file's.
#[test]
fn a_yes_after_the_file_was_replaced_is_to_the_new_files_own_question() {
    let directory = std::env::temp_dir().join(format!("qt-replaced-{}", std::process::id()));
    let path = runs_and_replaces::written(&directory);
    let mut words = Words::default();
    for policy in [Policy::Scripts, Policy::RemoteDocuments] {
        words.set(policy, Level::Ask).expect("a level it has");
    }
    let mut host = Host::open(
        &path,
        None,
        WidgetAppearances::Delegated,
        words.settings(),
        words.reader().clone(),
        Trace::off(std::time::Instant::now()),
    )
    .expect("the document is readable");
    host.resized(400, 400, 1.0);
    // The open sequence, and the scripts with it, follows the first frame.
    super::drawn(&mut host);

    assert!(host.take_update().question, "the dialogue is asked for");
    assert!(
        matches!(&host.question, Some((Asked::RemoteDocument { name, .. }, _)) if name == "b.pdf"),
        "{:?}",
        host.question
    );
    host.answer_question(true);
    super::drawn(&mut host);

    assert!(
        host.take_update().question,
        "the new file has its own question"
    );
    let words = host.question_prompt();
    assert!(
        words.contains(runs_and_replaces::SECOND) && !words.contains(runs_and_replaces::FIRST),
        "{words}"
    );
    let Some((Asked::Scripts { asker, .. }, _)) = &host.question else {
        panic!("about its scripts: {:?}", host.question);
    };
    assert_eq!(
        host.state.asker(asker.document()),
        *asker,
        "the question is the file's that is in the tab"
    );
    host.answer_question(true);
    assert!(
        host.question.is_none(),
        "one yes, one question: {:?}",
        host.question
    );
    std::fs::remove_dir_all(&directory).expect("the fixture is removed");
}
