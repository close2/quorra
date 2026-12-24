//! A close over work that is in no file is asked about first (ADR 10054).

use viewer_host::native_window::NativeWindow as _;

/// The close button and Control + W each ask; a no keeps the window, a yes closes it.
#[test]
fn a_close_over_unsaved_work_asks_first() {
    let document =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    let mut host = super::opened_under(&document, viewer_core::RestrictionLevel::Off);
    assert!(host.may_close_the_window(), "nothing is unsaved");
    host.state.showing.dirty = true;
    host.close_document();
    assert!(!host.closing_the_window() && host.question.is_some());
    let (about, _) = host.question.take().expect("the question is up");
    host.answer_the_question(about, false);
    assert!(!host.closing_the_window(), "a no keeps it open");
    assert!(!host.may_close_the_window(), "the button asks too");
    let (about, _) = host.question.take().expect("the question is up");
    host.answer_the_question(about, true);
    assert!(host.closing_the_window(), "a yes closes without saving");
}
