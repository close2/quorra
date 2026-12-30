//! ISO 32000-2 §12.8.3.4.5's verification in this window: made on a thread of its own, and named in
//! the title, which is the window's name to an assistive technology, until it lands (ADR 10232).

use pdf_signature::signature::signed_octets_read_here;
use viewer_core::{Answer, Command, Edit, Query};
use viewer_host::ReaderWords;
use viewer_host::context_menu::{CarriedOut, Thing, carry_out, offer, under};
use viewer_host::menu::ENTRIES;
use viewer_host::message_line::Subject;
use viewer_host::status::CHECKING_SIGNATURES;

use super::window_on;

/// The title names the wait from the frame that asks until the report is in, and the thread that
/// answers the reader digests none of the file.
#[test]
fn the_title_names_the_wait_and_the_window_digests_nothing() {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/current_crl_report/current.pdf"
    ));
    let mut app = window_on(path, ReaderWords::default());
    let before = signed_octets_read_here();
    assert!(!app.said_about_the_drawing().contains(CHECKING_SIGNATURES));
    for command in viewer_host::report::owed() {
        app.dispatch(command);
    }
    let title = app.said_about_the_drawing();
    assert!(title.contains(CHECKING_SIGNATURES), "{title}");
    let began = std::time::Instant::now();
    while app.viewer.report_waits() {
        assert!(
            began.elapsed() < std::time::Duration::from_mins(2),
            "the report never landed"
        );
        app.take_the_preparation();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let title = app.said_about_the_drawing();
    assert!(!title.contains(CHECKING_SIGNATURES), "{title}");
    assert_eq!(signed_octets_read_here(), before, "digested on this thread");
}

/// A signed document, from the menu of a signature on its page to the tab that shows what was signed; and
/// the first change to it, which is told once and not again (ADRs 10906, 10926).
#[test]
fn a_signature_opens_what_was_signed_and_the_first_change_is_told_once() {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../pdf-signature/tests/fixtures/signed/06-certified-form-filled-then-approved.pdf"
    ));
    let mut app = window_on(path, ReaderWords::default());
    app.first_page_seen();
    app.dispatch(Command::Report);
    let signed = app.documents.focused();
    let told = |app: &super::App| {
        app.messages
            .all(signed)
            .iter()
            .filter(|message| message.saying.subject == Subject::SignedAndChanged)
            .map(|message| message.saying.sentence.clone())
            .collect::<Vec<_>>()
    };
    assert!(told(&app).is_empty(), "nothing was changed yet");
    let Answer::Fields(fields) = app.viewer.query(Query::Fields) else {
        panic!("the form is on the page");
    };
    let text = fields
        .iter()
        .find(|field| matches!(field.control, pdf_model::form::Control::Text(_)))
        .expect("the form has a field to fill in")
        .name
        .qualified
        .clone();
    let fill = |value: &str| {
        Command::Edit(Edit::SetField {
            field: text.clone(),
            value: pdf_model::view::Entered::Text(value.to_owned()),
        })
    };
    // The change comes while the signatures are still being checked, and is told once they are.
    app.dispatch(fill("Bergen"));
    let began = std::time::Instant::now();
    while app.viewer.report_waits() {
        assert!(began.elapsed() < std::time::Duration::from_mins(2));
        app.take_the_preparation();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let first = told(&app);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(
        first[0].starts_with("Signer One allows only filling in and signing."),
        "{first:?}"
    );
    let number = app
        .messages
        .all(signed)
        .iter()
        .find(|message| message.saying.subject == Subject::SignedAndChanged)
        .expect("it stands")
        .number;
    app.messages.hide(number);
    app.dispatch(Command::Undo);
    app.dispatch(fill("Oslo"));
    assert!(told(&app).is_empty(), "it is said once for a document");

    // The second signature stands at 60 to 300 across and 410 to 465 up.
    let at = super::at(&app, 180.0, 440.0);
    let thing = under(&app.viewer, at);
    let Thing::Signature(place) = thing else {
        panic!("a signature is there: {thing:?}");
    };
    let act = offer(&app.viewer, thing, &|_| true).groups[0][0];
    assert_eq!(ENTRIES[act].label, "Show the Signed Version");
    assert!(matches!(
        carry_out(&app.viewer, thing, act),
        Some(CarriedOut::ShowSigned(shown)) if shown == place
    ));
    app.show_as_signed(place);
    let shown = app.documents.focused();
    assert_ne!(shown, signed, "it opens beside the one in front");
    let facts = app.viewer.facts(shown).expect("it opened");
    let shown = facts.shown_as_signed.expect("as somebody signed it");
    assert!(shown.holds);
    assert_eq!(
        shown.name,
        Some(viewer_core::SignedName::Certificate(
            "Signer Two".to_owned()
        ))
    );
}

/// A document that names no signature is not said to have one checked while its earlier revision is
/// asked for one, though its report waits as well (ADR 10466).
#[test]
fn the_title_says_nothing_of_signatures_nobody_named() -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write as _;
    let mut file = String::from("%PDF-1.7\n");
    let mut placed = Vec::new();
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>"),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>"),
    ] {
        placed.push(file.len());
        write!(file, "{number} 0 obj\n{body}\nendobj\n")?;
    }
    let first = file.len();
    file.push_str("xref\n0 4\n0000000000 65535 f \n");
    for at in &placed {
        writeln!(file, "{at:010} 00000 n ")?;
    }
    write!(
        file,
        "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{first}\n%%EOF\n"
    )?;
    let page = file.len();
    file.push_str("3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 8 8] >>\nendobj\n");
    let second = file.len();
    write!(
        file,
        "xref\n3 1\n{page:010} 00000 n \ntrailer\n<< /Size 4 /Root 1 0 R /Prev {first} >>\n\
         startxref\n{second}\n%%EOF\n"
    )?;
    let path = std::env::temp_dir().join(format!("saved-twice-{}.pdf", std::process::id()));
    std::fs::write(&path, file)?;
    let mut app = window_on(&path, ReaderWords::default());
    for command in viewer_host::report::owed() {
        app.dispatch(command);
    }
    let title = app.said_about_the_drawing();
    std::fs::remove_file(&path)?;
    assert!(app.viewer.report_waits(), "{title}");
    assert!(!title.contains(CHECKING_SIGNATURES), "{title}");
    Ok(())
}
