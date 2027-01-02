//! The table of errands, what is offered at the end of one, and an errand done without a window.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use viewer_core::DocumentId;

use super::desk::{Desk, Stage};
use super::ending::{Endings, Made, Written};
use super::hands::Hands;
use super::{Errand, WORD, without_it};
use crate::list_dialogue::{ListAnswer, Typed};
use crate::message_line::{ActDoes, Reply, about};
use crate::smaller::{Choice, Did, Id};

const HANDS: Hands = Hands {
    shows: true,
    sends: true,
    goes_on: true,
};

fn written(made: Made) -> Written {
    Written {
        path: PathBuf::from("/home/a/letter-small.pdf"),
        bytes: 1_200_000,
        before: Some(14_000_000),
        made,
    }
}

/// A tile is a command of the menus: its name stands there, with a picture, and the command is one that is
/// there (ADR 11130, "never as a promise").
#[test]
fn every_errand_is_a_command_with_a_picture() {
    for errand in Errand::ALL {
        let there = crate::menu::ENTRIES
            .iter()
            .any(|entry| entry.label == errand.command());
        assert!(there, "{errand:?}");
        assert!(
            crate::picture::picture(errand.command()).is_some(),
            "{errand:?}"
        );
        assert!(errand.sentence().ends_with('.'));
        assert_eq!(Errand::named(Some(errand.word())), Ok(errand));
    }
    let refused = Errand::named(Some("fold")).expect_err("no such errand");
    assert!(refused.contains("smaller, archive, black-out"), "{refused}");
    assert!(Errand::named(None).is_err());
}

/// What is opened after an errand of the command line begins no errand again.
#[test]
fn the_errand_leaves_the_command_line() {
    let typed = ["--cpu", WORD, "smaller", "a.pdf#page=2"].map(OsString::from);
    assert_eq!(without_it(&typed, Some(Path::new("a.pdf"))), ["--cpu"]);
    assert_eq!(without_it(&typed, None), ["--cpu", "a.pdf#page=2"]);
}

/// The line of the end says what ADR 11130 has it say, and offers what the window can do and what makes
/// sense.
#[test]
fn the_end_is_one_line_and_what_can_be_done() {
    let file = written(Made::Smaller);
    assert_eq!(
        file.sentence(),
        "Written: letter-small.pdf, 1.2 MB (was 14.0 MB)."
    );
    let says = |file: &Written, hands| -> Vec<&str> {
        file.offers(hands).iter().map(|act| act.label).collect()
    };
    assert_eq!(
        says(&file, HANDS),
        ["Open", "Show in Folder", "Send…", "Next…"]
    );
    assert_eq!(says(&file, Hands::NONE), ["Open"]);
    // An archive file is one only as it is, so nothing is next.
    assert_eq!(
        says(&written(Made::Archive), HANDS),
        ["Open", "Show in Folder", "Send…"]
    );
    let next = ListAnswer {
        row: 1,
        ..ListAnswer::default()
    };
    assert_eq!(file.next_asked().rows.len(), 2);
    assert_eq!(file.next_chosen(&next), Some(Errand::BlackOut));
}

/// The line keeps what it offered, and has the file's own after it.
#[test]
fn the_offers_stand_after_those_of_the_line() {
    let mut endings = Endings::with(HANDS);
    let mut saying = about::a_new_file(&written(Made::Locked), "");
    saying.acts[0] = Some(crate::message_line::Act::reply(
        "Copy as a Command",
        Reply::CopyTheCommand,
    ));
    let saying = endings.ended(DocumentId(1), written(Made::Locked), saying);
    assert!(!saying.goes_by_itself(), "it is what the person waited for");
    let does: Vec<_> = saying.acts.iter().flatten().map(|act| act.does).collect();
    assert_eq!(
        does,
        [
            Reply::CopyTheCommand,
            Reply::OpenTheNewFile,
            Reply::ShowInFolder,
            Reply::SendTheFile,
            Reply::NextErrand
        ]
        .map(ActDoes::Reply)
    );
    assert!(endings.of(DocumentId(1)).is_some());
    endings.forget(DocumentId(1));
    assert!(endings.of(DocumentId(1)).is_none());
}

/// Looks until `done`, or fails where it takes longer than a busy machine needs.
fn until(desk: &mut Desk, done: impl Fn(&Desk) -> bool) {
    let began = Instant::now();
    while !done(desk) {
        let _ = desk.look(|| None);
        assert!(began.elapsed() < Duration::from_secs(60), "{desk:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn a_file(name: &str, bytes: &[u8]) -> PathBuf {
    let directory = crate::scratch_dir::ScratchDir::until_the_test_ends(name);
    let path = directory.join("letter.pdf");
    std::fs::write(&path, bytes).expect("written");
    path
}

/// A desk whose documents this process reads, and one whose documents a worker does: what comes of an errand
/// is the same, and the second reads none here.
fn desks() -> [Desk; 2] {
    crate::worker_programs::require(&crate::worker_programs::VIEW);
    let workers = crate::Side::Confined {
        wake: std::sync::Arc::new(|| {}),
        machine_faces: false,
    };
    [Desk::default(), Desk::default().read_by(workers)]
}

const PLAIN: &[u8] = b"%PDF-1.4\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n2 0 obj\n<</Type/Pages/Kids[3 0 R]/Count 1>>\nendobj\n3 0 obj\n<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]>>\nendobj\ntrailer\n<</Root 1 0 R>>\n";

/// A file named for an errand comes to that errand's own dialogue, whatever is asked before, and closing it
/// leaves nothing.
#[test]
fn a_file_comes_to_the_errands_own_dialogue() {
    let path = a_file("errand-dialogue", PLAIN);
    for mut desk in desks() {
        desk.begin(Errand::Smaller, &path);
        assert!(desk.can_stop() && desk.interval().is_some());
        until(&mut desk, |desk| !desk.can_stop());
        assert!(matches!(desk.stage(), Stage::InRows(_)), "{desk:?}");
        desk.did(Did::Pressed(Id::Choice(Choice::Good)), || None);
        let before = desk.number();
        desk.put_away();
        assert!(matches!(desk.stage(), Stage::Nothing));
        assert_ne!(desk.number(), before);

        desk.begin(Errand::Archive, &path);
        until(&mut desk, |desk| !desk.can_stop());
        let Stage::InRows(shown) = desk.stage() else {
            panic!("no steps: {desk:?}");
        };
        assert_eq!(shown.title, crate::archiving::steps::TITLE);
        assert!(
            !desk.goes_on(|| None),
            "the next step is no place for a file"
        );
        let Stage::InRows(after) = desk.stage() else {
            panic!("no steps: {desk:?}");
        };
        assert_ne!(after.rows, shown.rows);
        desk.put_away();
        assert_eq!(desk.says(), "");
        assert_eq!(desk.offers(), []);
    }
}

/// ADR 11701: an archive begun without a document is made in the three steps, and ends in the one line every
/// written file has, with its losses after it and no errand that would undo it.
#[test]
fn an_archive_ends_in_the_line_of_every_written_file() {
    crate::worker_programs::require(&crate::worker_programs::TRANSFORM);
    let path = a_file(
        "errand-archive",
        &crate::archiving::tests::test_document_with(""),
    );
    let place = path.with_file_name("kept.pdf");
    for mut desk in desks() {
        desk.begin(Errand::Archive, &path);
        until(&mut desk, |desk| !desk.can_stop());
        assert!(!desk.goes_on(|| None) && !desk.goes_on(|| None));
        until(
            &mut desk,
            |desk| matches!(desk.stage(), Stage::InRows(shown) if shown.good),
        );
        assert!(desk.goes_on(|| None), "the place is next");
        let (title, _, name) = desk.asks_where().expect("a place");
        assert_eq!(title, crate::archiving::steps::PLACE_TITLE);
        assert_eq!(name, "letter.pdfa-2b.pdf");
        desk.save(&place);
        let written = desk.written().expect("written").clone();
        assert_eq!((written.made, &written.path), (Made::Archive, &place));
        assert_eq!(desk.says(), written.sentence());
        assert!(desk.longer().ends_with("is as it was."), "{desk:?}");
        assert!(matches!(desk.stage(), Stage::Nothing));
        assert!(
            desk.offers()
                .iter()
                .all(|act| act.does != ActDoes::Reply(Reply::NextErrand))
        );
    }
}

/// What is no file, and what is none of this format, is said and asks nothing.
#[test]
fn a_file_that_does_not_open_is_said() {
    for mut desk in desks() {
        desk.begin(Errand::Smaller, Path::new("/nowhere/a.pdf"));
        assert_eq!(desk.says(), "a.pdf could not be opened.");
        let path = a_file("errand-no-pdf", b"none");
        desk.begin(Errand::Smaller, &path);
        until(&mut desk, |desk| !desk.can_stop());
        assert_eq!(desk.says(), "letter.pdf could not be opened.");
        assert_ne!(desk.longer(), "");
    }
}

/// A file with a password asks for it (ISO 32000-2 §7.6.4.1), counts as every window counts, and says so
/// where none is given.
#[test]
fn a_password_is_asked_for() {
    let sealed =
        crate::archiving::tests::encrypted(&crate::archiving::tests::test_document(), "user");
    let path = a_file("errand-password", &sealed);
    for mut desk in desks() {
        desk.begin(Errand::Smaller, &path);
        until(&mut desk, |desk| !desk.can_stop());
        let typed = |word: &str| {
            let mut secret = viewer_core::Secret::new();
            secret.push_str(word);
            ListAnswer {
                typed: Typed(vec![secret]),
                ..ListAnswer::default()
            }
        };
        let Stage::Asks(asked) = desk.stage() else {
            panic!("no question: {desk:?}");
        };
        assert!(asked.about.iter().any(|line| line.contains("1 of 3")));
        assert!(asked.judged(&typed("wrong")).good && !asked.judged(&typed("")).good);
        desk.answered(typed("wrong"));
        until(&mut desk, |desk| !desk.can_stop());
        assert!(matches!(desk.stage(), Stage::Asks(_)), "{desk:?}");
        desk.put_away();
        assert_eq!(desk.says(), "letter.pdf could not be opened.");
    }
}
