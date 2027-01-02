//! Where a save goes (ADRs 11288 to 11290): asked once, into the file or beside it, and a copy where the
//! person says; and what a save leaves in the file, said until the person wants no more word of it.

use std::path::{Path, PathBuf};

use viewer_core::{Command, Query};
use viewer_host::clean::Copying;
use viewer_host::message_line::{ActDoes, Reply, Subject};
use viewer_host::saving::SaveTo;
use winit::keyboard::{Key, NamedKey};

use super::{file_of, value_of, window_on};
use crate::app::App;

/// A directory of its own with a form of one field in it, whose value is `value`.
fn desk(name: &str, value: &str) -> (PathBuf, PathBuf) {
    let directory = super::scratch_dir::ScratchDir::until_the_test_ends(&format!("saving-{name}"));
    let document = directory.join("form.pdf");
    let field = format!(
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (name) /V ({value}) \
         /DA (/Helv 12 Tf 0 g) /Rect [20 300 220 330] >>"
    );
    let form = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
        &field,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ]);
    std::fs::write(&document, form).expect("the document");
    (directory, document)
}

/// A window whose person has not said where saves go, with `text` typed into the field.
fn typed(document: &Path, text: &str) -> App {
    let mut app = window_on(document, viewer_host::ReaderWords::default());
    app.look.save = SaveTo::Ask;
    app.first_page_seen();
    app.pressed(&Key::Named(NamedKey::Tab));
    for letter in text.chars() {
        app.pressed(&Key::Character(letter.to_string().as_str()));
    }
    app
}

/// What the person answered in an earlier window stands in this one, also where the save comes before
/// page one; and the file read for page one says nothing of it.
#[test]
fn an_answer_kept_is_not_asked_for_again() {
    let (directory, document) = desk("kept-answer", "old");
    let settings = directory.join("settings.txt");
    let start = || {
        viewer_host::kept_settings::AtLaunch::of(
            settings.clone(),
            viewer_ui::window_size::DELIVERED,
        )
    };
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.look.save = SaveTo::Ask;
    app.keeper = start().keeper();
    app.save_goes(SaveTo::Beside);
    assert!(!settings.exists(), "page one's file has nothing of it");

    let mut next = window_on(&document, viewer_host::ReaderWords::default());
    next.look = start().words().reader().look;
    next.keeper = start().keeper();
    assert_eq!(next.look.save, SaveTo::Ask, "not read yet");
    next.dirty = true;
    assert!(!next.asks_where());
    assert_eq!(next.look.save, SaveTo::Beside);
    drop(std::fs::remove_dir_all(directory));
}

/// The line's subject and the answers it offers.
fn line(app: &App) -> Option<(Subject, Vec<Reply>)> {
    let saying = &app.messages.front(app.documents.focused())?.message.saying;
    let replies = saying.acts.iter().flatten();
    let replies = replies.filter_map(|act| match act.does {
        ActDoes::Reply(reply) => Some(reply),
        _ => None,
    });
    Some((saying.subject, replies.collect()))
}

/// The files beside the document, by name.
fn files(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(directory)
        .expect("the directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .into_string()
                .expect("text")
        })
        .collect();
    names.sort();
    names
}

#[test]
fn the_first_save_asks_and_the_answer_makes_it_and_stands() {
    let (directory, document) = desk("asks", "");
    let before = std::fs::read(&document).expect("the document");
    let mut app = typed(&document, "Ada");
    app.dispatch(Command::Save);
    assert!(app.dirty, "nothing is saved yet");
    assert_eq!(files(&directory), ["form.pdf"]);
    let both = [SaveTo::IntoTheFile, SaveTo::Beside].map(Reply::SaveTo);
    assert_eq!(line(&app), Some((Subject::WhereToSave, both.to_vec())));

    app.replied(Reply::SaveTo(SaveTo::IntoTheFile));
    assert!(!app.dirty);
    assert_eq!(files(&directory), ["form.pdf"], "into the file");
    let saved = std::fs::read(&document).expect("saved");
    assert!(saved.starts_with(&before) && saved.len() > before.len());

    // The document goes on being the one open: its field, and the changes an undo takes back.
    assert_eq!(value_of(&app, "name").as_deref(), Some("Ada"));
    app.dispatch(Command::Undo);
    assert!(app.dirty, "the file holds what was taken back");
    app.dispatch(Command::Redo);
    assert!(!app.dirty);
    app.dispatch(Command::Undo);
    app.dispatch(Command::Save);
    assert!(!app.dirty, "and nobody is asked again");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_file_somebody_else_changed_is_never_written_over() {
    let (directory, document) = desk("changed", "");
    let mut app = typed(&document, "Ada");
    app.look.save = SaveTo::IntoTheFile;
    let theirs = b"%PDF-1.7 another program put this here";
    std::fs::write(directory.join("new.pdf"), theirs).expect("theirs");
    std::fs::rename(directory.join("new.pdf"), &document).expect("in its place");
    app.dispatch(Command::Save);
    assert_eq!(std::fs::read(&document).expect("theirs"), theirs);
    assert_eq!(files(&directory), ["form.edited.pdf", "form.pdf"]);
    assert!(matches!(line(&app), Some((Subject::SavedBeside, _))));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_copy_goes_where_it_is_said_and_asks_nothing() {
    let (directory, document) = desk("copy", "");
    let before = std::fs::read(&document).expect("the document");
    let mut app = typed(&document, "Ada");
    let place = directory.join("a copy.pdf");
    app.copy_to = Some(viewer_host::clean::CopyTo {
        document: app.documents.focused(),
        place: place.clone(),
        copying: None,
    });
    app.dispatch(Command::Save);
    assert_eq!(std::fs::read(&document).expect("the document"), before);
    assert!(
        std::fs::read(&place)
            .expect("the copy")
            .starts_with(&before)
    );
    assert_eq!(files(&directory), ["a copy.pdf", "form.pdf"]);
    let _ = std::fs::remove_dir_all(&directory);
}

/// §7.5.6's update leaves what was there: said where something was, and not where nothing was.
#[test]
fn what_stays_in_the_file_is_said_until_nobody_wants_to_know() {
    let (directory, document) = desk("earlier", "her old name");
    let mut app = typed(&document, "x");
    app.look.save = SaveTo::IntoTheFile;
    app.dispatch(Command::Save);
    let said = |app: &App| {
        let front = app.documents.focused();
        let all = app.messages.all(front);
        all.iter()
            .any(|message| message.saying.subject == Subject::EarlierText)
    };
    assert!(said(&app));
    app.replied(Reply::EarlierTextKnown);
    assert!(!said(&app));
    app.pressed(&Key::Character("y"));
    app.dispatch(Command::Save);
    assert!(!said(&app));
    let _ = std::fs::remove_dir_all(&directory);

    let (directory, document) = desk("nothing-earlier", "");
    let mut app = typed(&document, "x");
    app.look.save = SaveTo::IntoTheFile;
    app.dispatch(Command::Save);
    assert!(!said(&app), "the field was empty");
    assert!(matches!(
        app.viewer.query(Query::Dirty),
        viewer_core::Answer::Dirty(false)
    ));
    let _ = std::fs::remove_dir_all(&directory);
}

/// Turns the window until the clean copy being made has landed (ADR 11330).
fn landed(app: &mut App) {
    let begun = std::time::Instant::now();
    while app.cleaner.is_running() {
        assert!(begun.elapsed() < std::time::Duration::from_mins(1));
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.look_for_the_made_copy();
    }
}

/// *Save a Clean Copy…* as a person goes through it: the ticks, the place, the copy. It holds what they
/// typed and not what stood there before, the document is still unsaved, and the line says how it went.
#[test]
fn a_clean_copy_holds_the_change_and_not_the_past() {
    let (directory, document) = desk("clean", "her old name");
    let before = std::fs::read(&document).expect("the document");
    let mut app = typed(&document, "x");
    app.ask_for_a_clean_copy();
    assert!(app.list_card.shown());
    app.list_key(&Key::Named(NamedKey::Escape));
    assert!(!app.list_card.shown() && app.list_asks.is_none());

    app.ask_for_a_clean_copy();
    app.list_key(&Key::Named(NamedKey::Enter));
    assert!(!app.list_card.shown());
    let place = directory.join("form.clean.pdf");
    assert_eq!(app.filing.line.needle, place.to_string_lossy());
    let clean = Copying::Clean(viewer_host::clean::Without::default());
    app.save_a_copy(place.clone(), Some(clean));
    assert_eq!(
        line(&app),
        Some((Subject::CleanCopy, vec![Reply::StopCleanCopy]))
    );
    landed(&mut app);
    assert!(matches!(line(&app), Some((Subject::CleanCopy, _))));
    assert!(app.dirty, "nothing was written of the document itself");
    assert_eq!(std::fs::read(&document).expect("the document"), before);
    assert_eq!(files(&directory), ["form.clean.pdf", "form.pdf"]);
    let copy = std::fs::read(&place).expect("the copy");
    let copy = pdf_syntax::Document::open(copy).expect("a document");
    let strings: Vec<_> = (1..=copy.xref().len())
        .filter_map(|number| {
            let object = copy.get(pdf_syntax::ObjectId::new(u32::try_from(number).ok()?, 0));
            object.as_dict()?.get("V")?.as_string().map(<[u8]>::to_vec)
        })
        .collect();
    assert_eq!(strings.len(), 1, "one field");
    assert!(
        strings[0].ends_with(b"x") || strings[0] == b"x",
        "{strings:?}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// *Make Smaller…* as a person goes through it with the keys alone: the sizes come, a way is chosen, the
/// place is put away and asked for again, and the copy there is the smaller file. The card is back after a
/// place that was not taken, and gone after one that was.
#[test]
fn a_document_is_made_smaller_by_the_keys() {
    let directory = std::env::temp_dir().join(format!("quorra-smaller-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let document = directory.join("form.pdf");
    let loose = include_bytes!("../../../../../../viewer-host/tests/fixtures/packed-loosely.pdf");
    std::fs::write(&document, loose).expect("the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.first_page_seen();
    app.make_smaller();
    assert!(app.smaller_card.shown());
    let begun = std::time::Instant::now();
    while app.look_at_the_smaller().is_some() {
        assert!(begun.elapsed() < std::time::Duration::from_mins(1));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for key in [NamedKey::ArrowDown, NamedKey::Space, NamedKey::Enter] {
        app.pressed(&Key::Named(key));
    }
    let place = directory.join("form.smaller.pdf");
    assert!(!app.smaller_card.shown());
    assert_eq!(app.filing.line.needle, place.to_string_lossy());
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(app.smaller_card.shown(), "the card is back");
    app.save_a_copy(document.clone(), Some(Copying::Smaller));
    assert!(app.smaller_card.shown(), "a file is there already");
    app.pressed(&Key::Named(NamedKey::Enter));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(!app.smaller_card.shown() && app.smaller.is_none());
    assert!(std::fs::metadata(&place).expect("the copy").len() < loose.len() as u64);
    assert_eq!(files(&directory), ["form.pdf", "form.smaller.pdf"]);

    app.make_smaller();
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(!app.smaller_card.shown() && app.smaller.is_none());
    let _ = std::fs::remove_dir_all(&directory);
}

/// The archive's three steps as a person goes through them in this window: Enter goes on, the archive is made
/// before its place is asked for, and the next time the steps begin on what was chosen.
#[test]
fn an_archive_is_made_in_three_steps() {
    super::super::worker_programs::require(&super::super::worker_programs::TRANSFORM);
    let directory = super::scratch_dir::ScratchDir::until_the_test_ends("archive-steps");
    let document = directory.join("form.pdf");
    let loose = include_bytes!("../../../../../../viewer-host/tests/fixtures/packed-loosely.pdf");
    std::fs::write(&document, loose).expect("the document");
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.first_page_seen();
    let until_done = |app: &mut App| {
        let begun = std::time::Instant::now();
        while app.look_at_the_smaller().is_some() {
            assert!(begun.elapsed() < std::time::Duration::from_mins(1));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    app.archive_or_choose();
    assert!(app.smaller_card.shown(), "the first step");
    for key in [
        NamedKey::Enter,
        NamedKey::ArrowDown,
        NamedKey::Space,
        NamedKey::Enter,
    ] {
        app.pressed(&Key::Named(key));
    }
    until_done(&mut app);
    assert_eq!(files(&directory), ["form.pdf"], "nothing is written yet");
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(!app.smaller_card.shown(), "the place is asked for");
    let place = app.filing.line.needle.clone();
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.smaller.is_none() && !app.smaller_card.shown());
    let written = std::fs::read(&place).expect("the archive");
    pdf_syntax::Document::open(written).expect("a document");

    assert!(app.archive.is_none(), "the key opens the steps again");
    app.archive_or_choose();
    let Some(viewer_host::smaller::InRows::Archive(steps)) = &app.smaller else {
        panic!("the steps are up");
    };
    assert_eq!(steps.asked().profile, "as-shown");
}

/// *Save a Copy with a Password…* as a person goes through it: the password twice, the place, the copy,
/// which holds what they changed and opens with the password alone. Neither the files beside it nor
/// anything the window said or keeps to say has the password.
#[test]
fn a_copy_with_a_password_opens_only_with_it() {
    const SECRET: &str = "zither anchovy bulldozer";
    let (directory, document) = desk("locked", "her old name");
    let mut app = typed(&document, "x");
    app.ask_for_a_lock(false);
    for letters in [SECRET, SECRET] {
        for letter in letters.chars() {
            app.list_key(&Key::Character(letter.to_string().as_str()));
        }
        app.list_key(&Key::Named(NamedKey::Enter));
    }
    assert!(!app.list_card.shown(), "the second Enter takes it");
    let place = directory.join("form.with-password.pdf");
    assert_eq!(app.filing.line.needle, place.to_string_lossy());
    let Some(crate::filing::Asks::Copy(Some(copying))) = app.filing.files.take() else {
        unreachable!("the place of the copy is asked for")
    };
    app.save_a_copy(place.clone(), Some(copying));
    landed(&mut app);
    assert!(app.dirty, "nothing was written of the document itself");
    let copy = std::fs::read(&place).expect("the copy");
    assert!(pdf_syntax::Document::open(copy.clone()).is_err());
    let limits = pdf_syntax::Limits::default();
    let opened = pdf_syntax::Document::open_with_password(copy, limits, SECRET).expect("opens");
    assert_eq!(opened.ends().len(), 1);

    let said = format!("{:?}{:?}", app.messages, app.filing.line);
    assert!(said.contains("opens only with it"), "{said}");
    assert!(!said.contains(SECRET), "{said}");
    for file in files(&directory) {
        let bytes = std::fs::read(directory.join(&file)).expect("a file");
        let holds = bytes
            .windows(SECRET.len())
            .any(|window| window == SECRET.as_bytes());
        assert!(!holds, "{file}");
    }

    app.ask_for_a_lock(true);
    app.list_key(&Key::Named(NamedKey::Escape));
    assert!(app.list_asks.is_none());
    let _ = std::fs::remove_dir_all(&directory);
}

/// *Save a Copy for Certain People…* with the keyboard alone: two certificates by the line for a file, which
/// of them is oneself, the place, and a copy that opens with a key and not without.
#[test]
fn a_copy_for_certain_people_opens_for_them() {
    let people = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pdf-pki/tests/people");
    let (directory, document) = desk("people", "her old name");
    let mut app = typed(&document, "x");
    app.ask_for_the_people();
    for name in ["anna.cer", "ben.cer"] {
        app.list_key(&Key::Character("+"));
        assert!(!app.list_card.shown(), "the line for the file is up");
        app.filing.line.needle.clear();
        app.filing.line.typed(&people.join(name).to_string_lossy());
        app.typed_line_key(&Key::Named(NamedKey::Enter));
        assert!(app.list_card.shown(), "the people are up again");
    }
    // A line that is put away has chosen nobody and lost nobody.
    app.list_key(&Key::Character("+"));
    app.typed_line_key(&Key::Named(NamedKey::Escape));
    app.list_key(&Key::Named(NamedKey::Enter));
    // Ben was added last and is the first; the second is Anna, who is making the copy.
    app.list_key(&Key::Named(NamedKey::ArrowDown));
    app.list_key(&Key::Named(NamedKey::Enter));
    assert!(!app.list_card.shown());
    let place = directory.join("form.for-certain-people.pdf");
    assert_eq!(app.filing.line.needle, place.to_string_lossy());
    let Some(crate::filing::Asks::Copy(Some(copying))) = app.filing.files.take() else {
        unreachable!("the place of the copy is asked for")
    };
    app.save_a_copy(place.clone(), Some(copying));
    landed(&mut app);
    let said = format!("{:?}", app.messages);
    assert!(said.contains("you and Ben Beispiel"), "{said}");
    let copy = std::fs::read(&place).expect("the copy");
    assert!(pdf_syntax::Document::open(copy.clone()).is_err());
    let read = |name: &str| std::fs::read(people.join(name)).expect("a file");
    let key = pdf_syntax::RecipientKey::new(read("ben.cer"), &read("ben.key.der")).expect("Ben's");
    let limits = pdf_syntax::Limits::default();
    assert!(pdf_syntax::Document::open_with_recipient(copy, limits, &key).is_ok());
    let _ = std::fs::remove_dir_all(&directory);
}

/// *Earlier States…*: the state before the save opens in a tab of its own (ADR 11332).
#[test]
fn an_earlier_state_opens_beside_the_document() {
    let (directory, document) = desk("states", "her old name");
    let mut app = typed(&document, "x");
    app.look.save = SaveTo::IntoTheFile;
    app.dispatch(Command::Save);
    drop(app);
    let mut app = window_on(&document, viewer_host::ReaderWords::default());
    app.first_page_seen();
    let of = app.documents.focused();
    assert_eq!(app.viewer.states_of(of), 2);
    app.list_the_earlier_states();
    app.list_key(&Key::Named(NamedKey::ArrowDown));
    app.list_key(&Key::Named(NamedKey::Enter));
    let begun = std::time::Instant::now();
    while app.documents.focused() == of {
        assert!(begun.elapsed() < std::time::Duration::from_mins(1));
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.open_the_next();
    }
    assert_eq!(value_of(&app, "name").as_deref(), Some("her old name"));
    let _ = std::fs::remove_dir_all(&directory);
}

/// The own window holds a print of what is not what was signed any more, and the answer lets it go (ADR
/// 11491).
#[test]
fn a_print_of_what_is_not_what_was_signed_waits_for_an_answer() {
    let sheet = viewer_core::Sheet {
        media: None,
        scale: 1.0,
        page_scale: 1.0,
    };
    let signed = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../pdf-signature/tests/fixtures/signed/05-valid-then-page-text-replaced.pdf"
    ));
    let mut app = window_on(signed, viewer_host::ReaderWords::default());
    app.first_page_seen();
    app.dispatch(Command::Report);
    let began = std::time::Instant::now();
    while app.viewer.report_waits() {
        assert!(began.elapsed().as_secs() < 120, "nothing was checked");
        app.take_the_preparation();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.is_not_what_was_signed(sheet), "it waits");
    let (subject, replies) = line(&app).expect("the question");
    assert_eq!(subject, Subject::OnPaper);
    assert!(matches!(
        replies.as_slice(),
        [Reply::ShowSigned(_), Reply::PrintAsItIs]
    ));
    assert_eq!(
        app.on_paper.goes_as_it_is(app.documents.focused()),
        Some(sheet)
    );
    assert!(!app.is_not_what_was_signed(sheet), "asked once");
}
