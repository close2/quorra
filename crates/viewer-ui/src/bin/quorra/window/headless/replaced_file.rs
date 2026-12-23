//! A file that takes another's place in its tab is asked about in its own words, on the window's one
//! card (ADR 9837).

use viewer_core::{Command, RestrictionLevel, RestrictionPolicy};
use viewer_host::{ActLevel, ReaderWords, RemoteDocuments, Scripts};
use winit::keyboard::{Key, NamedKey};

use super::temporary;
use crate::app::Pending;

#[path = "../../../../../../../tools/conformance/test-support/runs_and_replaces.rs"]
mod runs_and_replaces;

/// The first file's open action asks to run its script and to open the second in its place. A yes
/// to the second question withdraws the first, and the yes that follows is to the words then up:
/// the second file's.
#[test]
fn a_yes_after_the_file_was_replaced_is_to_the_new_files_own_question() {
    let directory = temporary("replaced");
    let path = runs_and_replaces::written(&directory);
    let reader = ReaderWords {
        scripts: Scripts::Ask,
        ..ReaderWords::default()
    };
    let mut app = super::window_at(
        &path,
        reader,
        viewer_host::Restrictions::new(RestrictionPolicy::uniform(RestrictionLevel::Off))
            .with(ActLevel::RemoteDocuments(RemoteDocuments::Ask)),
    );
    // The open sequence, and the scripts with it, follows the first frame, which a window with no
    // screen says it has shown.
    app.dispatch(Command::Presented);
    app.put_up_what_was_held();
    assert!(
        matches!(&app.asked, Some(Pending::RemoteDocument { name, .. }) if name == "b.pdf"),
        "{:?}",
        app.asked
    );
    assert_eq!(app.held.len(), 1, "the first file's scripts wait");
    let Some(Pending::RemoteDocument { wanted, .. }) = &app.asked else {
        panic!("matched above");
    };
    let document = wanted.document;

    app.pressed(&Key::Named(NamedKey::Enter));
    app.dispatch(Command::Presented);
    app.put_up_what_was_held();
    assert!(
        app.held.is_empty(),
        "the first file's question went with it"
    );
    let Some(Pending::Scripts { document: asks, .. }) = &app.asked else {
        panic!("the new file's scripts are asked about: {:?}", app.asked);
    };
    assert_eq!(*asks, document, "under the same name");
    let words = format!("{:?}", app.question);
    assert!(
        words.contains(runs_and_replaces::SECOND) && !words.contains(runs_and_replaces::FIRST),
        "{words}"
    );
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.asked.is_none(), "{:?}", app.asked);
    std::fs::remove_dir_all(&directory).expect("the fixture is removed");
}
