//! Two questions one press raises go up one after the other on the window's one card (ADR 9741).

use viewer_host::{ActLevel, Links, ReaderWords, Submissions};
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::{at, file_of, temporary, window_on};
use crate::app::Pending;

/// A page that is one link whose ISO 32000-2 §12.6.2 `/Next` sends the form — §12.6.4.8's URI
/// action and then §12.7.6.2's submission: the card asks about the link, and about the submission
/// once the link is answered.
#[test]
fn the_submission_is_asked_about_once_the_link_is_answered() {
    let path = temporary("two-questions.pdf");
    let document = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 0 Tf 0 g) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
         /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 40 200 200] /Border [0 0 0] \
         /A << /S /URI /URI (https://example.org/read) \
         /Next << /S /SubmitForm /F << /FS /URL /F (https://example.net/send) >> /Flags 4 >> >> >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (typed) /V (hello) /Rect [10 10 90 30] /F 4 >>",
    ]);
    std::fs::write(&path, document).expect("the fixture is written");
    let mut app = window_on(&path, ReaderWords::default());
    app.restrictions = app
        .restrictions
        .with(ActLevel::Links(Links::Ask))
        .with(ActLevel::Submissions(Submissions::Ask));
    let middle = at(&app, 100.0, 120.0);
    app.click_page(middle, ElementState::Pressed);
    app.click_page(middle, ElementState::Released);
    assert!(
        matches!(&app.asked, Some(Pending::Link { uri, .. }) if uri == "https://example.org/read"),
        "the first question raised is the one on the card: {:?}",
        app.asked
    );
    assert_eq!(app.held.len(), 1, "the submission waits for the answer");

    app.pressed(&Key::Named(NamedKey::Escape));
    // The event loop's own turn, which every key ends in.
    app.put_up_what_was_held();
    assert!(
        matches!(&app.asked, Some(Pending::Submit { .. })),
        "{:?}",
        app.asked
    );
    assert!(app.held.is_empty());

    app.pressed(&Key::Named(NamedKey::Escape));
    app.put_up_what_was_held();
    assert!(app.asked.is_none(), "{:?}", app.asked);
    std::fs::remove_file(&path).expect("the fixture is removed");
}
