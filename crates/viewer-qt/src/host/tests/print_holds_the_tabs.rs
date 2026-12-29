//! Qt's standing print holds the tab strip, and the print dialogue holds the window from its
//! first question to its last word (ADRs 4363 and 4379).
//!
//! The job prints the document in front. Qt's preview stands while the window's loop runs, so a
//! tab chosen, the next document or a close would change what prints; each is refused while
//! `WindowState::printing` stands, said in the shared sentence, and the strip is told to show the
//! focused tab again.

use viewer_host::native_window::NativeWindow as _;

use super::{Host, drawn, opened, untitled};

/// A window over two documents, the first in front, and the directory that holds them.
fn two_documents(label: &str) -> (Host, std::path::PathBuf) {
    let directory = std::env::temp_dir().join(format!(
        "quorra-qt-print-hold-{label}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let (first, second) = (directory.join("first.pdf"), directory.join("second.pdf"));
    std::fs::write(&first, untitled()).expect("the first document is written");
    std::fs::write(&second, untitled()).expect("the second document is written");
    let mut host = opened(&first);
    host.state
        .arrivals
        .wait(viewer_host::Named::file(second), true);
    host.open_the_next();
    drawn(&mut host);
    assert_eq!(host.documents().len(), 2, "the second document has its tab");
    assert_eq!(host.focused_document(), 0, "the first is in front");
    (host, directory)
}

/// A print of the document in front, granted and standing.
fn printing(host: &mut Host) {
    host.key(0x50, true, false, false);
    assert!(
        host.take_update().print_dialogue,
        "the grant asks for a dialogue"
    );
    assert!(host.state.printing.is_some(), "the print stands");
}

#[test]
fn a_tab_chosen_while_the_print_stands_waits_and_the_strip_is_put_back() {
    let (mut host, directory) = two_documents("choose");
    printing(&mut host);

    host.choose_document(1);
    assert_eq!(
        host.focused_document(),
        0,
        "the printed document stays in front"
    );
    assert_eq!(host.status(), viewer_host::printing::HELD);
    assert!(
        host.take_update().documents,
        "the strip is told to show the focused tab again"
    );

    host.key(0x57, false, true, false);
    assert_eq!(host.documents().len(), 2, "a close waits for the job too");
    assert_eq!(host.focused_document(), 0);

    host.print_finish();
    assert!(host.state.printing.is_none(), "the job is over");
    host.choose_document(1);
    drawn(&mut host);
    assert_eq!(
        host.focused_document(),
        1,
        "after the job a tab is chosen again"
    );
    std::fs::remove_dir_all(&directory).expect("the temporary directory is removed");
}

/// §7.6.4.1's password, typed while the print stands for a file already on its way, waits for the
/// job as the file would have, and is tried once the job is over (ADR 9930).
#[test]
fn a_password_typed_while_the_print_stands_waits_for_the_job() {
    let (mut host, directory) = two_documents("password");
    let third = directory.join("third.pdf");
    std::fs::write(&third, untitled()).expect("the third document is written");
    host.state
        .arrivals
        .wait(viewer_host::Named::file(third), false);
    assert!(
        host.state
            .arrivals
            .start(&mut host.state.documents)
            .is_some()
    );
    printing(&mut host);
    host.open_arriving("typed".to_owned().into());
    drawn(&mut host);
    assert_eq!(host.documents().len(), 2, "nothing opened over the job");
    assert_eq!(host.focused_document(), 0, "the printed document stays");
    assert_eq!(host.status(), viewer_host::printing::HELD);

    host.print_finish();
    host.open_the_next();
    drawn(&mut host);
    assert_eq!(host.documents().len(), 3, "the job over, it opens");
    std::fs::remove_dir_all(&directory).expect("the temporary directory is removed");
}

/// The dialogue's guard is taken before the job's first question to the host, and nothing else
/// in the function takes one, so the dialogue's nested loop and the pages' draw are held alike.
#[test]
fn the_print_dialogue_holds_the_window_before_its_first_question() {
    let window = include_str!("../../../cpp/window.cpp");
    let begins = window
        .find("void MainWindow::runThePrintDialogue()")
        .expect("window.cpp defines the print dialogue");
    let body = &window[begins..];
    let body = &body[..body.find("\n}\n").expect("the function ends")];
    let guard = body
        .find("Busy guard(busy_);")
        .expect("the print dialogue holds the window");
    let first_question = body.find("host_->").expect("the dialogue asks the host");
    assert!(
        guard < first_question,
        "the guard is taken after the host is first asked, so the window is not held while the \
         dialogue's loop runs"
    );
    assert_eq!(
        body.matches("Busy guard(busy_);").count(),
        1,
        "one guard, held from the first question to the last word"
    );
    assert!(
        include_str!("../../../cpp/parts.h").contains("~Busy() { flag_ = was_; }"),
        "a guard taken inside the dialogue's would let the dialogue's go"
    );
}
