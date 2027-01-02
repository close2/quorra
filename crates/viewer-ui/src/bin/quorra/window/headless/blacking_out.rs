//! *Take Them Out…* as a person goes through it (ADRs 11451, 11452): the dialogue, the place, the new
//! file made in the worker, and what the line above the page says of it.

use viewer_core::{Command, Edit, Marking};
use viewer_host::answering::NOT_ANSWERED_YET;
use viewer_host::blackout::Act;
use viewer_host::clean::Copying;
use viewer_host::message_line::{ActDoes, Reply, Subject};
use viewer_seat::unheard::Asked;
use winit::keyboard::{Key, NamedKey};

use super::{file_of, window_on};
use crate::app::App;

/// The line about `subject`: its sentence and the answers it takes.
fn line(app: &App, subject: Subject) -> Option<(String, Vec<Reply>)> {
    let all = app.messages.all(app.documents.focused());
    let saying = &all
        .iter()
        .find(|message| message.saying.subject == subject)?
        .saying;
    let replies = saying.acts.iter().flatten();
    let replies = replies.filter_map(|act| match act.does {
        ActDoes::Reply(reply) => Some(reply),
        _ => None,
    });
    Some((saying.sentence.clone(), replies.collect()))
}

#[test]
fn what_is_marked_goes_into_a_new_file_without_it() {
    let directory = std::env::temp_dir().join(format!("blacking-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    let document = directory.join("letter.pdf");
    let content = "BT /F1 16 Tf 20 100 Td (Miller) Tj 0 60 Td (Dear) Tj ET";
    let before = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Font \
         << /F1 5 0 R >> >> >>",
        &format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]);
    std::fs::write(&document, &before).expect("the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.first_page_seen();

    app.black_out_act(Act::TakeOut);
    assert!(
        app.copy_to.is_none() && app.smaller.is_none(),
        "nothing is marked"
    );
    assert!(line(&app, Subject::NotYet).is_some());

    let places = app
        .viewer
        .words()
        .expect("a document")
        .places(0, "Miller", viewer_core::Matching::default())
        .expect("a page");
    app.dispatch(Command::Edit(Edit::Redact {
        at: Marking::Places {
            words: "Miller".to_owned(),
            places: places.into(),
        },
        fill: pdf_model::view::MarkFill::Black,
    }));
    // Whether the document may be changed, or what is marked in it, is not known yet: that is said, and not
    // that nothing is marked (ADR 11566).
    for unknown in [
        |asked: Asked<'_>| matches!(asked, Asked::Allowed),
        |asked: Asked<'_>| matches!(asked, Asked::MarkedPages),
    ] {
        let _silence = viewer_seat::unheard::for_the_next(1, unknown);
        app.black_out_act(Act::TakeOut);
        assert!(app.smaller.is_none());
        let said = line(&app, Subject::NotYet).map(|(said, _)| said);
        assert_eq!(said.as_deref(), Some(NOT_ANSWERED_YET));
    }
    app.black_out_act(Act::TakeOut);
    assert!(app.smaller_card.shown());
    app.smaller_key(&Key::Named(NamedKey::Escape));
    assert!(!app.smaller_card.shown() && app.smaller.is_none());

    app.black_out_act(Act::TakeOut);
    let begun = std::time::Instant::now();
    while app
        .smaller
        .as_ref()
        .is_some_and(|up| up.interval().is_some())
    {
        assert!(begun.elapsed() < std::time::Duration::from_mins(1));
        std::thread::sleep(std::time::Duration::from_millis(5));
        let _ = app.look_at_the_smaller();
    }
    let up = app.smaller.as_ref().expect("the card");
    let rows = up.shown().rows;
    assert_eq!(rows[0].title, "1 of 1 page looks different", "{rows:?}");
    assert!(rows.iter().all(|row| row.sentence.is_empty()), "{rows:?}");
    let place = directory.join("letter.blacked-out.pdf");
    let copying = up.copying();
    app.smaller_card.close();
    app.ask_for_a_copy(Some(copying));
    assert_eq!(app.filing.line.needle, place.to_string_lossy());
    app.save_a_copy(place.clone(), Some(Copying::BlackedOut));
    let (sentence, replies) = line(&app, Subject::CleanCopy).expect("a line");
    assert_eq!(
        sentence,
        "1 place on 1 page taken out, and its words are nowhere else in the new file."
    );
    assert_eq!(replies.first(), Some(&Reply::OpenTheNewFile));
    assert!(
        line(&app, Subject::Marks).is_none(),
        "it said that nothing is removed yet"
    );
    assert_eq!(std::fs::read(&document).expect("the document"), before);
    assert!(app.dirty, "the marks are not saved");
    let new = std::fs::read(&place).expect("the new file");
    let holds = |word: &[u8]| new.windows(word.len()).any(|part| part == word);
    assert!(!holds(b"Miller") && holds(b"Dear"));
    let _ = std::fs::remove_dir_all(&directory);
}
