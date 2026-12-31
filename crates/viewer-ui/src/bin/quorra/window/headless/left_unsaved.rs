//! What a person changed is there after the window has gone without a word (ADR 10983): written a few
//! seconds after the change, offered when the document is opened again, and put back as changes.
//!
//! A window that is dropped here is one that was killed: nobody was asked, and nothing was saved. A
//! killed process and a dropped window leave the same behind, a list on the disk whose lock nobody holds.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use viewer_core::{Command, Edit};
use viewer_host::left_unsaved::Shelf;
use viewer_host::message_line::{ActDoes, Reply, Subject};
use viewer_host::saving::SaveTo;
use winit::keyboard::{Key, NamedKey};

use super::{at, file_of, password_file, value_of, window_on};
use crate::app::App;

/// A directory of its own, with the document in it and a place for lists beside it.
struct Desk {
    directory: PathBuf,
    document: PathBuf,
}

impl Desk {
    fn new(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("left-unsaved-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a directory");
        let document = directory.join("form.pdf");
        std::fs::write(&document, form()).expect("the document");
        Self {
            directory,
            document,
        }
    }

    /// A window on the document that keeps lists here, its first page seen and what it asks answered.
    fn window(&self) -> App {
        let mut app = window_on(&self.document, viewer_host::ReaderWords::default());
        app.shelf = Some(Shelf {
            directory: self.lists(),
            codec: viewer_host::left_unsaved::Codec {
                encode: viewer_confined::wire::encode_command,
                decode: viewer_confined::wire::decode_command,
            },
        });
        // The size again, which the window without a screen has nowhere to ask for.
        app.dispatch(Command::Resize {
            width: 800,
            height: 1000,
            scale: 1.0,
        });
        app.first_page_seen();
        while app.look_at_the_unsaved_changes().is_some() {
            std::thread::sleep(Duration::from_millis(5));
        }
        app
    }

    fn lists(&self) -> PathBuf {
        self.directory.join("state/unsaved")
    }

    /// The lists there are.
    fn listed(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.lists())
            .into_iter()
            .flatten()
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "list"))
            .collect()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// A form of two fields.
fn form() -> Vec<u8> {
    let field = |name: &str, y: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T ({name}) /DA (/Helv 12 Tf 0 g) \
             /Rect [20 {y} 220 {}] >>",
            y.saturating_add(30)
        )
    };
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>",
        &field("name", 300),
        &field("town", 200),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ])
}

/// What a field says, where it says anything.
fn said_in(app: &App, field: &str) -> Option<String> {
    value_of(app, field).filter(|text| !text.is_empty())
}

/// The words the page on the screen is drawn with, its fields' among them.
fn drawn(app: &App) -> String {
    let viewer_core::Answer::Text(pages) = app.viewer.query(viewer_core::Query::Text) else {
        panic!("the page is read");
    };
    pages.iter().map(|page| page.text.to_string()).collect()
}

/// Goes to the next field and types.
fn types(app: &mut App, text: &str) {
    app.pressed(&Key::Named(NamedKey::Tab));
    for letter in text.chars() {
        app.pressed(&Key::Character(letter.to_string().as_str()));
    }
}

/// Lets the window rest until nothing is owed: what is due is written.
fn rests(app: &mut App) {
    let began = Instant::now();
    while app.look_at_the_unsaved_changes().is_some() {
        assert!(began.elapsed() < Duration::from_secs(30), "never at rest");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The sentence of the line about unsaved changes, and what it offers.
fn line(app: &App) -> Option<(String, Vec<Reply>)> {
    let front = app.messages.front(app.documents.focused())?;
    if !matches!(
        front.message.saying.subject,
        Subject::LeftUnsaved | Subject::NotKept
    ) {
        return None;
    }
    let saying = &front.message.saying;
    let replies = saying
        .acts
        .iter()
        .flatten()
        .filter_map(|act| match act.does {
            ActDoes::Reply(reply) => Some(reply),
            _ => None,
        })
        .collect();
    Some((saying.sentence.clone(), replies))
}

/// The document as it is saved now, into `place`.
fn saved_copy(app: &mut App, place: &Path) -> Vec<u8> {
    app.copy_to = Some(viewer_host::clean::CopyTo {
        document: app.documents.focused(),
        place: place.to_owned(),
        copying: None,
    });
    app.dispatch(Command::Save);
    std::fs::read(place).expect("a copy")
}

/// The bytes of a file but for when its changes were made, and the identifier that is made from that.
fn undated(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes).into_owned();
    // `D:` in the hexadecimal strings a save writes.
    let dates = text.split("<443A").enumerate();
    dates
        .map(|(at, part)| match part.split_once('>') {
            Some((_, rest)) if at > 0 => rest,
            _ => part,
        })
        .collect::<String>()
        .lines()
        .filter(|line| !line.contains("/ID ["))
        .collect()
}

#[test]
fn what_was_typed_is_there_after_the_window_was_killed() {
    let desk = Desk::new("killed");
    let mut app = desk.window();
    types(&mut app, "Ada");
    types(&mut app, "Wien");
    assert!(desk.listed().is_empty(), "not at the key");
    rests(&mut app);
    assert_eq!(desk.listed().len(), 1, "a few seconds later");
    let expected = saved_copy(
        &mut desk.window_of(&["Ada", "Wien"]),
        &desk.directory.join("a.pdf"),
    );
    drop(app);

    let mut again = desk.window();
    let (sentence, replies) = line(&again).expect("it is offered");
    assert_eq!(sentence, "Two changes from a moment ago were not saved.");
    assert_eq!(replies, [Reply::PutBack, Reply::ThrowAway]);
    assert_eq!(said_in(&again, "name"), None, "not before it is asked for");
    assert!(!drawn(&again).contains("Ada"));
    again.replied(Reply::PutBack);
    assert_eq!(said_in(&again, "name").as_deref(), Some("Ada"));
    assert_eq!(said_in(&again, "town").as_deref(), Some("Wien"));
    let page = drawn(&again);
    assert!(
        page.contains("Ada") && page.contains("Wien"),
        "drawn: {page}"
    );
    assert!(again.dirty, "and not saved");
    assert_eq!(line(&again), None);

    // The same file is saved as would have been without the crash, but for when it was made.
    let saved = saved_copy(&mut again, &desk.directory.join("b.pdf"));
    assert_eq!(undated(&saved), undated(&expected));

    again.dispatch(Command::Undo);
    assert_eq!(said_in(&again, "town"), None, "undo takes the last one out");
    let page = drawn(&again);
    assert!(
        page.contains("Ada") && !page.contains("Wien"),
        "drawn: {page}"
    );
    assert_eq!(said_in(&again, "name").as_deref(), Some("Ada"));
}

impl Desk {
    /// Another window on the document that keeps nothing, with `words` typed into its fields.
    fn window_of(&self, words: &[&str]) -> App {
        let mut app = window_on(&self.document, viewer_host::ReaderWords::default());
        for word in words {
            types(&mut app, word);
        }
        app
    }
}

#[cfg(unix)]
#[test]
fn the_list_is_its_owners_alone_and_lies_nowhere_near_the_document() {
    use std::os::unix::fs::PermissionsExt as _;
    let desk = Desk::new("private");
    let mut app = desk.window();
    types(&mut app, "Ada");
    rests(&mut app);
    let mode = |path: &Path| path.metadata().expect("there").permissions().mode() & 0o777;
    assert_eq!(mode(&desk.lists()), 0o700);
    for entry in std::fs::read_dir(desk.lists()).expect("the lists") {
        assert_eq!(mode(&entry.expect("an entry").path()), 0o600);
    }
    let list = desk.listed().remove(0);
    let name = list.file_name().expect("a name").to_string_lossy();
    assert!(
        !name.contains("form"),
        "{name} says nothing of the document"
    );
    let beside: Vec<_> = std::fs::read_dir(&desk.directory)
        .expect("the directory")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert_eq!(
        beside.len(),
        2,
        "the document and the state alone: {beside:?}"
    );
}

#[test]
fn a_list_goes_with_a_save_an_undo_a_close_and_a_word() {
    let desk = Desk::new("goes");
    // Undone.
    let mut app = desk.window();
    types(&mut app, "A");
    rests(&mut app);
    assert_eq!(desk.listed().len(), 1);
    app.leave_field(None);
    app.dispatch(Command::Undo);
    assert!(desk.listed().is_empty(), "everything was taken back");
    // Closed without saving.
    app.dispatch(Command::Redo);
    rests(&mut app);
    assert_eq!(desk.listed().len(), 1);
    assert!(!app.may_close(viewer_host::unsaved::Closing::Window));
    app.question_answered(true);
    assert!(desk.listed().is_empty(), "the person wants none of it");
    drop(app);
    // Thrown away.
    let mut app = desk.window();
    assert_eq!(line(&app), None);
    types(&mut app, "B");
    rests(&mut app);
    drop(app);
    let mut app = desk.window();
    app.replied(Reply::ThrowAway);
    assert_eq!(desk.listed(), Vec::<PathBuf>::new());
    assert_eq!(line(&app), None);
    // Saved.
    types(&mut app, "C");
    rests(&mut app);
    assert_eq!(desk.listed().len(), 1);
    app.look.save = SaveTo::IntoTheFile;
    app.dispatch(Command::Save);
    assert!(!app.dirty);
    assert!(desk.listed().is_empty(), "the file holds it");
}

/// The bytes a damaged disk could leave: half a list, and one with a bit turned.
#[test]
fn a_damaged_list_is_refused_and_no_half_of_it_is_put_back() {
    let desk = Desk::new("damaged");
    let mut app = desk.window();
    types(&mut app, "Ada");
    types(&mut app, "Wien");
    rests(&mut app);
    drop(app);
    let list = desk.listed().remove(0);
    let whole = std::fs::read(&list).expect("the list");
    let mut turned = whole.clone();
    turned[whole.len() / 2] ^= 1;
    for damaged in [&whole[..whole.len() / 2], &whole[..0], &turned] {
        std::fs::write(&list, damaged).expect("damaged");
        let mut app = desk.window();
        let (sentence, replies) = line(&app).expect("it is said");
        assert!(
            sentence.ends_with("were not saved, and cannot be put back."),
            "{sentence}"
        );
        assert_eq!(replies, [Reply::ThrowAway]);
        app.replied(Reply::PutBack);
        assert_eq!(said_in(&app, "name"), None);
        assert!(!app.dirty);
    }
    std::fs::write(&list, whole).expect("as it was");
    let mut app = desk.window();
    app.replied(Reply::PutBack);
    assert_eq!(
        said_in(&app, "town").as_deref(),
        Some("Wien"),
        "the control"
    );
}

#[test]
fn a_document_that_was_changed_meanwhile_is_only_told_of() {
    let desk = Desk::new("changed");
    let mut app = desk.window();
    types(&mut app, "Ada");
    rests(&mut app);
    drop(app);
    let mut other = std::fs::read(&desk.document).expect("the document");
    other.extend_from_slice(b"% another program was here\n");
    std::fs::write(&desk.document, other).expect("changed");
    let mut app = desk.window();
    let (sentence, replies) = line(&app).expect("it is said");
    assert_eq!(
        sentence,
        "One change from a moment ago was not saved, and the file has changed since."
    );
    assert_eq!(replies, [Reply::ThrowAway]);
    app.replied(Reply::PutBack);
    assert_eq!(said_in(&app, "name"), None);
    assert_eq!(desk.listed().len(), 1, "it stays until it is thrown away");
}

/// Half is saved into the file and half is not: both are there again, an undo goes back past the save,
/// and the next save writes one update.
#[test]
fn what_was_saved_and_what_was_not_are_both_put_back() {
    let desk = Desk::new("half-saved");
    let before = std::fs::read(&desk.document).expect("the document");
    let mut app = desk.window();
    app.look.save = SaveTo::IntoTheFile;
    types(&mut app, "Ada");
    app.dispatch(Command::Save);
    let saved = std::fs::read(&desk.document).expect("saved");
    assert!(saved.starts_with(&before) && saved.len() > before.len());
    types(&mut app, "Wien");
    rests(&mut app);
    drop(app);

    let mut app = desk.window();
    app.look.save = SaveTo::IntoTheFile;
    assert_eq!(said_in(&app, "name").as_deref(), Some("Ada"), "in the file");
    let (sentence, _) = line(&app).expect("it is offered");
    assert_eq!(sentence, "One change from a moment ago was not saved.");
    app.replied(Reply::PutBack);
    assert_eq!(said_in(&app, "name").as_deref(), Some("Ada"));
    assert_eq!(said_in(&app, "town").as_deref(), Some("Wien"));
    assert!(app.dirty);
    let page = drawn(&app);
    assert!(
        page.contains("Ada") && page.contains("Wien"),
        "drawn: {page}"
    );
    app.dispatch(Command::Undo);
    assert!(!app.dirty, "as it was saved");
    app.dispatch(Command::Undo);
    assert_eq!(said_in(&app, "name"), None, "and past the save");
    assert!(!drawn(&app).contains("Ada"));
    assert!(app.dirty);
    app.dispatch(Command::Redo);
    app.dispatch(Command::Redo);
    app.dispatch(Command::Save);
    let both = std::fs::read(&desk.document).expect("saved again");
    assert!(both.starts_with(&before));
    let updates = |bytes: &[u8]| bytes.windows(5).filter(|part| part == b"%%EOF").count();
    assert_eq!(updates(&both), updates(&saved), "one update, written again");
    assert_eq!(desk.listed(), Vec::<PathBuf>::new());
}

/// A note is put at a place of a view, which the window that puts it back does not have.
#[test]
fn a_note_is_put_back_where_it_was_and_an_undo_among_the_changes_holds() {
    let desk = Desk::new("placed");
    let changes = |app: &mut App| {
        app.dispatch(Command::Resize {
            width: 800,
            height: 1000,
            scale: 1.0,
        });
        app.dispatch(Command::Zoom {
            zoom: viewer_core::Zoom::Scale(2.0),
            at: None,
        });
        for (place, text) in [
            ((120.0, 100.0), "seen here"),
            ((10.0, 10.0), "not this one"),
        ] {
            let at = at(app, place.0, place.1);
            app.dispatch(Command::Edit(Edit::Note {
                at,
                text: text.to_owned(),
            }));
        }
        app.dispatch(Command::Undo);
    };
    let mut other = desk.window_of(&[]);
    changes(&mut other);
    let expected = saved_copy(&mut other, &desk.directory.join("a.pdf"));
    let mut app = desk.window();
    changes(&mut app);
    rests(&mut app);
    drop(app);

    let mut app = desk.window();
    let view = format!("{:?}", app.viewer.query(viewer_core::Query::View));
    app.replied(Reply::PutBack);
    let now = format!("{:?}", app.viewer.query(viewer_core::Query::View));
    assert_eq!(view, now, "the reader stays where they are");
    let past = app.viewer.past(app.documents.focused());
    assert_eq!(past.iter().filter(|entry| !entry.taken_back).count(), 1);
    let saved = saved_copy(&mut app, &desk.directory.join("b.pdf"));
    assert_eq!(undated(&saved), undated(&expected));
}

#[test]
fn changes_made_since_are_taken_back_before_the_others_are_put_in() {
    let desk = Desk::new("undo-first");
    let mut app = desk.window();
    types(&mut app, "Ada");
    rests(&mut app);
    drop(app);
    let mut app = desk.window();
    types(&mut app, "Bo");
    app.leave_field(None);
    app.replied(Reply::PutBack);
    assert_eq!(said_in(&app, "name").as_deref(), Some("Bo"));
    let (sentence, replies) = line(&app).expect("it is said");
    assert!(sentence.starts_with("Undo what you changed"), "{sentence}");
    assert!(replies.contains(&Reply::PutBack));
    app.dispatch(Command::Undo);
    app.dispatch(Command::Undo);
    app.replied(Reply::PutBack);
    assert_eq!(said_in(&app, "name").as_deref(), Some("Ada"));
}

/// Two windows on one document each have a list, and neither is offered the other's while both live.
#[test]
fn two_windows_on_one_document_keep_a_list_each() {
    let desk = Desk::new("two");
    let mut one = desk.window();
    types(&mut one, "Ada");
    rests(&mut one);
    let mut two = desk.window();
    assert_eq!(line(&two), None, "the other window lives");
    types(&mut two, "Bo");
    rests(&mut two);
    assert_eq!(desk.listed().len(), 2);
    drop(one);
    drop(two);
    let mut app = desk.window();
    app.replied(Reply::PutBack);
    let first = said_in(&app, "name");
    assert!(first.is_some());
    drop(app);
    assert_eq!(desk.listed().len(), 2, "both are still there");
}

/// §7.6.4: a document that asked for a password.
#[test]
fn a_document_with_a_password_has_a_list_only_where_the_person_agrees() {
    let desk = Desk::new("locked");
    let mut app = desk.window();
    let front = app.documents.focused();
    app.kept
        .keep(front, &viewer_core::Secret::from("open sesame".to_owned()));
    types(&mut app, "Ada");
    rests(&mut app);
    assert_eq!(desk.listed(), Vec::<PathBuf>::new());
    let (_, replies) = line(&app).expect("it is said");
    assert_eq!(replies, [Reply::KeepAnyway]);
    app.replied(Reply::KeepAnyway);
    assert_eq!(line(&app), None);
    rests(&mut app);
    assert_eq!(desk.listed().len(), 1);
    let bytes = std::fs::read(desk.listed().remove(0)).expect("the list");
    assert!(
        !bytes.windows(6).any(|part| part == b"sesame"),
        "the password never"
    );
}

/// Table 231 bit 14: what is typed into a field that hides it is in no list, and has to be typed again.
#[test]
fn what_a_password_field_was_told_is_not_written_down() {
    let desk = Desk::new("hidden");
    let form = password_file("left-hidden.pdf", "/Ff 8192 /Rect [20 300 220 330]");
    std::fs::rename(&form, &desk.document).expect("the document");
    let mut app = desk.window();
    types(&mut app, "swordfish");
    rests(&mut app);
    let bytes = std::fs::read(desk.listed().remove(0)).expect("the list");
    for hidden in [&b"swordfish"[..], b"swordfis", b"sword", b"swo"] {
        assert!(!bytes.windows(hidden.len()).any(|part| part == hidden));
    }
    drop(app);
    let mut app = desk.window();
    app.replied(Reply::PutBack);
    let (sentence, _) = line(&app).expect("it is said");
    assert!(sentence.contains("type that again"), "{sentence}");
}

/// The encoding a list is written in is the one between a window and its worker, which changes with the
/// program. Whoever changes it gives [`viewer_host::left_unsaved::FORMAT`] another number, so that no
/// older list is read as something else, and writes both down here.
#[test]
fn the_number_of_the_format_goes_with_the_bytes_of_the_commands() {
    use viewer_core::{Committing, Moment, RestrictionPolicy, RestrictionScope, Viewing, Zoom};
    let field = pdf_model::view::QualifiedName::from("a.b");
    let commands = [
        Command::Edit(Edit::SetField {
            field: field.clone(),
            value: viewer_core::Entered::Text("x".to_owned()),
        }),
        Command::Edit(Edit::Note {
            at: (1.0, 2.0),
            text: "n".to_owned(),
        }),
        Command::CommitField {
            field,
            by: Committing::Unstated,
        },
        Command::Undo,
        Command::BackTo(Moment::default()),
        Command::Resize {
            width: 1,
            height: 2,
            scale: 1.0,
        },
        Command::View(Viewing {
            page: 0,
            layout: None,
            turned: None,
            zoom: Zoom::FitPage,
            scroll: (0.0, 0.0),
        }),
        Command::Restrict(RestrictionScope::Window(RestrictionPolicy::default())),
    ];
    let bytes: Vec<String> = commands
        .iter()
        .flat_map(|command| viewer_confined::wire::encode_command(command).expect("bytes"))
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let written = "0a00000000000000000200000000000000016100000000000000016200000000000000020000000000000000\
                   0001000000000000000000000000000000010000000000000001010000000000000001780a083f8000004000\
                   000000000000000000016e240000000000000002000000000000000161000000000000000162000000000000\
                   000200000000000000000001000000000000000000000000000000010000000000000001000b4d0000000000\
                   0000000500000001000000023f80000019000000000000000000000000000000000000000900010101010101\
                   0101010103000102";
    assert_eq!(
        (viewer_host::left_unsaved::FORMAT, bytes.concat().as_str()),
        (2, written)
    );
}
