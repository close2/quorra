//! A file that takes another's place in its tab is asked about in its own words (ADR 9837), through
//! the C interface's window, which is the Windows host's too.

use viewer_host::policy::{Level, Policy, Words};

use super::{OwedKind, Window};

#[path = "../../../../tools/conformance/test-support/runs_and_replaces.rs"]
mod runs_and_replaces;

/// The one question the window owes, by number and words, and what is said beside it, once the
/// page is drawn: the open sequence, and the scripts with it, follows the first frame.
fn owed(window: &mut Window) -> ((u64, String), Vec<String>) {
    for _ in 0..60_000 {
        if window.interval().is_none() {
            break;
        }
        window.tick();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(window.interval().is_none(), "the window comes to rest");
    let owed = window.take_owed();
    let (mut questions, mut said) = (Vec::new(), Vec::new());
    for index in 0..owed.len() {
        let text = || owed.text(index).expect("a record with a text").to_owned();
        match owed.kind(index) {
            Some(OwedKind::Question) => {
                questions.push((owed.question(index).expect("a number"), text()));
            }
            Some(OwedKind::Said) => said.push(text()),
            _ => {}
        }
    }
    assert_eq!(questions.len(), 1, "one question is up: {questions:?}");
    (questions.remove(0), said)
}

/// The first file's open action asks to run its script and to open the second in its place. A yes
/// to the second question withdraws the first, out loud, and the yes that follows is to the words
/// then up: the second file's.
#[test]
fn a_yes_after_the_file_was_replaced_is_to_the_new_files_own_question() {
    let directory = std::env::temp_dir().join(format!("quorra-replaced-{}", std::process::id()));
    let path = runs_and_replaces::written(&directory);
    let mut words = Words::default();
    for policy in [Policy::Scripts, Policy::RemoteDocuments] {
        words.set(policy, Level::Ask).expect("a level it has");
    }
    let mut window = Window::open(&path, None, words).expect("open");
    window.resize(400, 400, 1.0).expect("resize");

    let ((jump, words), _) = owed(&mut window);
    assert!(words.contains("b.pdf"), "{words}");
    window.answer_question(jump, true).expect("it is up");

    let ((scripts, words), said) = owed(&mut window);
    assert!(
        words.contains(runs_and_replaces::SECOND) && !words.contains(runs_and_replaces::FIRST),
        "the new file's own question: {words}"
    );
    assert!(
        said.contains(&viewer_host::asker::withdrawn(1)),
        "the first file's is withdrawn out loud: {said:?}"
    );
    window.answer_question(scripts, true).expect("it is up");
    assert!(
        window.answer_question(scripts, true).is_err(),
        "and answered once"
    );
    std::fs::remove_dir_all(&directory).expect("the fixture is removed");
}
