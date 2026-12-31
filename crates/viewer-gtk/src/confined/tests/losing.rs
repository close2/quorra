//! What a confined tab says of work that is not saved, and what it ends, as it closes or its
//! worker goes (ADR 9568).

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use pdf_model::view::QualifiedName;
use viewer_core::{Command, Edit, Event};
use viewer_host::unsaved;

use super::super::printing::PrintJob;
use super::archiving::{button, ended, put_up};
use super::filling::{a_form, settled};
use super::printing::{Recorded, granted};
use super::{a_window, shown, the_workers_process, turn_until, written};
use crate::confined::{ConfinedWindow, DOCUMENT};
use crate::host::printing::{PrintingWindow as _, Spooling};
use crate::host::typing_question;

/// A window on the form with its page shown and its field `name` filled in, which no save has
/// written.
fn an_edited_window(stem: &str) -> (Rc<RefCell<ConfinedWindow>>, crate::scratch_dir::ScratchFile) {
    let path = written(stem, &a_form());
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    edit(&window, "Grace");
    (window, path)
}

/// Fills the field `name` with `value`.
pub(super) fn edit(window: &Rc<RefCell<ConfinedWindow>>, value: &str) {
    window.borrow_mut().dispatch(Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: viewer_core::Entered::Text(value.to_owned()),
    }));
    settled(window);
}

/// The toplevel's title.
fn title(window: &Rc<RefCell<ConfinedWindow>>) -> String {
    window
        .borrow()
        .window
        .title()
        .map_or_else(String::new, String::from)
}

/// The last sentence the document said.
fn said(window: &Rc<RefCell<ConfinedWindow>>) -> Option<String> {
    window.borrow().said.clone()
}

/// **An unsaved edit is on the title and is said** (review 3174's H04): the mark every window
/// puts first, and the sentence as it goes on.
#[gtk4::test]
fn an_unsaved_edit_is_marked_and_said() {
    let (window, path) = an_edited_window("unsaved-mark");
    assert!(
        title(&window).starts_with(unsaved::MARK),
        "{}",
        title(&window)
    );
    assert_eq!(said(&window).as_deref(), Some(unsaved::UNSAVED));
    let _ = std::fs::remove_file(&path);
}

/// **A tab or a window that closes over unsaved work says so** (review 3174's H04).
#[gtk4::test]
fn a_close_over_unsaved_work_is_said() {
    let (first, first_path) = an_edited_window("unsaved-first");
    let second_path = written("unsaved-second", &a_form());
    let second = first.borrow().open_beside(&second_path);
    turn_until(&second, "showed page one", |window| shown(window, 0));
    edit(&second, "Ada Lovelace");
    let strip = Rc::clone(&first.borrow().strip);
    assert!(strip.pressed(Key::w, ModifierType::CONTROL_MASK));
    assert_eq!(strip.len(), 1);
    assert_eq!(
        said(&second).as_deref(),
        Some(unsaved::Closing::Tab.unsaved())
    );
    first.borrow_mut().said = None;
    strip.window.close();
    assert_eq!(
        said(&first).as_deref(),
        Some(unsaved::Closing::Window.unsaved())
    );
    let _ = std::fs::remove_file(&first_path);
    let _ = std::fs::remove_file(&second_path);
}

/// **So does one that closes before the worker has answered the change** (ADR 10320): the mark comes from
/// the worker, and the change goes with it as any other does.
#[gtk4::test]
fn a_close_over_a_change_that_is_out_or_waits_is_said() {
    let path = written("unsaved-out", &a_form());
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    settled(&window);
    let change = |value: &str| {
        Command::Edit(Edit::SetField {
            field: QualifiedName::root("name"),
            value: viewer_core::Entered::Text(value.to_owned()),
        })
    };
    window.borrow_mut().dispatch(change("Grace"));
    assert!(!window.borrow().edits.unsaved(), "control: no answer yet");
    window.borrow_mut().closes(unsaved::Closing::Tab);
    assert_eq!(
        said(&window).as_deref(),
        Some(unsaved::Closing::Tab.unsaved())
    );
    let _ = std::fs::remove_file(&path);
}

/// **So does one whose worker says that nothing is unsaved** (3401-N01): the window has counted what the
/// person did, and only a save it wrote takes that back (ADR 11196).
#[gtk4::test]
fn a_close_over_a_change_the_worker_denies_is_said() {
    let (window, path) = an_edited_window("unsaved-denied");
    settled(&window);
    window.borrow_mut().edits = unsaved::Edits::default();
    window.borrow_mut().said = None;
    window.borrow_mut().closes(unsaved::Closing::Tab);
    assert_eq!(
        said(&window).as_deref(),
        Some(unsaved::Closing::Tab.unsaved())
    );
    let _ = std::fs::remove_file(&path);
}

/// **Escape over an idle worker ends nothing**: no wait is said to be long, so the key has its
/// shared meaning, and the worker that holds the edit is still there with it (ADR 9747).
#[gtk4::test]
fn escape_with_nothing_drawing_keeps_the_worker_and_the_edit() {
    let (window, path) = an_edited_window("unsaved-escape");
    let pid = the_workers_process(&window.borrow()).expect("it has a worker");
    window
        .borrow_mut()
        .pressed(Key::Escape, ModifierType::empty());
    settled(&window);
    assert!(
        window.borrow().stopped.is_none(),
        "{:?}",
        window.borrow().stopped
    );
    assert_eq!(the_workers_process(&window.borrow()), Some(pid));
    assert!(window.borrow().edits.unsaved(), "the edit is still there");
    let _ = std::fs::remove_file(&path);
}

/// **`z` undoes and `y` does again**, as in every other window (ADR 9748): the worker's log goes
/// back to the file as it was, which has nothing unsaved, and forward to the edit.
#[gtk4::test]
fn undo_and_redo_reach_the_worker() {
    let (window, path) = an_edited_window("unsaved-undo");
    assert!(window.borrow().edits.unsaved(), "control");
    assert!(window.borrow_mut().pressed(Key::z, ModifierType::empty()));
    settled(&window);
    assert!(!window.borrow().edits.unsaved(), "undone");
    assert!(window.borrow_mut().pressed(Key::y, ModifierType::empty()));
    settled(&window);
    assert!(window.borrow().edits.unsaved(), "done again");
    let _ = std::fs::remove_file(&path);
}

/// A key the shared table binds and this window does not carry out is said, not passed over
/// (ADR 9748): `m`, §12.9's measuring.
#[gtk4::test]
fn a_key_this_window_does_not_carry_out_is_said() {
    let (window, path) = an_edited_window("unsaved-measure");
    window.borrow_mut().said = None;
    assert!(window.borrow_mut().pressed(Key::m, ModifierType::empty()));
    let said = said(&window).expect("the window says something");
    assert!(said.contains("does not do"), "{said}");
    let _ = std::fs::remove_file(&path);
}

/// **The abort says what went with the worker** (review 3174's H04), and the mark, which would
/// claim work that is no longer anywhere, comes off.
#[gtk4::test]
fn an_abort_over_unsaved_work_says_it_is_lost() {
    let (window, path) = an_edited_window("unsaved-abort");
    window.borrow_mut().abort();
    assert!(window.borrow().stopped.is_some());
    assert_eq!(said(&window).as_deref(), Some(unsaved::LOST));
    let title = title(&window);
    assert!(!title.starts_with(unsaved::MARK), "{title}");
    assert!(title.contains(unsaved::LOST), "{title}");
    let _ = std::fs::remove_file(&path);
}

/// Kills the window's worker, and waits until another has the document open and has been sent what
/// it is owed.
pub(super) fn kill_the_worker(window: &Rc<RefCell<ConfinedWindow>>) {
    kill_the_worker_with(window, Command::Report);
}

/// [`kill_the_worker`], `held` being what the window finds the death with.
pub(super) fn kill_the_worker_with(window: &Rc<RefCell<ConfinedWindow>>, held: Command) {
    let pid = the_workers_process(&window.borrow()).expect("it has a worker");
    let next = window.borrow().workers.saturating_add(1);
    let kill = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(kill.success());
    // An idle worker's death is found, and its process reaped, by the next batch alone, so until one is
    // sent the process may stay a zombie.
    turn_until(window, "saw the killed worker end", |_| ended(pid));
    window.borrow_mut().dispatch(held);
    turn_until(window, "started another worker", |window| {
        window.workers == next && window.file.is_open() && !window.kept.is_restoring()
    });
    settled(window);
}

/// What the field `name` holds, as the worker last answered.
pub(super) fn name_holds(window: &ConfinedWindow) -> Option<String> {
    viewer_host::form::fields(&window.heard)
        .into_iter()
        .find(|field| field.name.qualified == QualifiedName::root("name"))
        .and_then(|field| field.value)
        .map(|value| value.text)
}

/// **A worker's death leaves the edits where they were** (review 3170's C06, `doc/questions/A2670`,
/// ADR 9821): the tab goes on in another worker that was sent them again, still marked unsaved and
/// with no loss said, and what was undone can still be done again.
#[gtk4::test]
fn a_worker_that_dies_over_unsaved_work_is_followed_by_one_that_has_it() {
    let (window, path) = an_edited_window("unsaved-again");
    edit(&window, "Hedy");
    assert!(window.borrow_mut().pressed(Key::z, ModifierType::empty()));
    settled(&window);
    assert_eq!(
        name_holds(&window.borrow()).as_deref(),
        Some("Grace"),
        "control"
    );
    kill_the_worker(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Grace"));
    let again = title(&window);
    assert!(again.starts_with(unsaved::MARK), "{again}");
    assert!(!again.contains(unsaved::LOST), "{again}");
    assert!(window.borrow_mut().pressed(Key::y, ModifierType::empty()));
    settled(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Hedy"));
    let _ = std::fs::remove_file(&path);
}

/// **A window that ends with changes in it leaves them written down, and the next one puts them back**
/// (ADRs 10983, 11293), behind what a save put into the file: unsaved again, with their undo.
#[gtk4::test]
fn what_a_window_that_ended_had_not_saved_is_put_back_by_the_next() {
    use viewer_host::left_unsaved::{Asks, ByQuestion, Shelf};
    let directory = crate::scratch_dir::ScratchDir::new("confined-left");
    let shelf = || {
        ByQuestion::on(Some(Shelf {
            directory: directory.to_path_buf(),
            codec: crate::CODEC,
        }))
    };
    let path = written("unsaved-left", &a_form());
    let window = a_window(&path);
    window.borrow_mut().left = shelf();
    let into = viewer_host::saving::SaveTo::IntoTheFile;
    window.borrow().strip.save.set(into);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    edit(&window, "Grace");
    window.borrow_mut().dispatch(Command::Save);
    settled(&window);
    turn_until(&window, "was saved", |window| !window.edits.unsaved());
    edit(&window, "Hedy");
    window.borrow_mut().closes(unsaved::Closing::Window);
    assert_eq!(
        said(&window).as_deref(),
        Some(viewer_host::left_unsaved::WRITTEN_DOWN)
    );
    drop(window);

    let window = a_window(&path);
    window.borrow_mut().left = shelf();
    turn_until(&window, "found the list", |window| {
        window.strip.questions.standing.get()
    });
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Grace"));
    let next = window.borrow().workers.saturating_add(1);
    let answered = window.borrow_mut().left.answered(Asks::PutBack, true);
    assert_eq!(answered, viewer_host::left_unsaved::Answered::PutBack);
    window.borrow_mut().keep_looking_at_the_list();
    turn_until(&window, "put them back", |window| {
        window.workers == next && window.file.is_open() && !window.kept.is_restoring()
    });
    settled(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Hedy"));
    assert!(title(&window).starts_with(unsaved::MARK));
    assert!(window.borrow_mut().pressed(Key::z, ModifierType::empty()));
    settled(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Grace"));
    assert!(!window.borrow().edits.unsaved(), "as the file is");
    let _ = std::fs::remove_file(&path);
}

/// **Edits are not made in a file that changed under them** (ADR 9823): the window opens the file
/// as it is now, says which changes it did not make again, and its title loses the mark and says
/// the loss until there is an edit again.
#[gtk4::test]
fn a_file_changed_before_the_worker_died_is_not_given_the_edits() {
    let (window, path) = an_edited_window("unsaved-changed");
    let mut other = a_form();
    other.extend_from_slice(b"% another program's\n");
    std::fs::write(&path, other).expect("written");
    kill_the_worker(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Ada"));
    let lost = title(&window);
    assert!(!lost.starts_with(unsaved::MARK), "{lost}");
    assert!(lost.contains(unsaved::LOST), "{lost}");
    edit(&window, "Hedy");
    let edited = title(&window);
    assert!(edited.starts_with(unsaved::MARK), "{edited}");
    assert!(!edited.contains(unsaved::LOST), "{edited}");
    let _ = std::fs::remove_file(&path);
}

/// **An edit waiting in the window is not made in a file that changed either** (review 3263's C10,
/// ADR 9938): it was made to the document as it was, so it goes with the ones the worker had.
#[gtk4::test]
fn a_waiting_edit_is_not_made_in_a_file_that_changed() {
    let (window, path) = an_edited_window("unsaved-waiting");
    let mut other = a_form();
    other.extend_from_slice(b"% another program's\n");
    std::fs::write(&path, other).expect("written");
    // Held behind an exchange the worker's death answers.
    window
        .borrow_mut()
        .worker
        .as_mut()
        .expect("it has a worker")
        .busy = true;
    window.borrow_mut().dispatch(Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: viewer_core::Entered::Text("Hedy".to_owned()),
    }));
    window
        .borrow_mut()
        .died(&viewer_confined::ConfinedError::WorkerDied {
            detail: "killed by signal 9".to_owned(),
        });
    turn_until(&window, "opened the file again", |window| {
        window.file.is_open() && !window.kept.is_restoring()
    });
    settled(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Ada"));
    assert!(!window.borrow().edits.unsaved());
    let _ = std::fs::remove_file(&path);
}

/// **A no to a dead worker's question answers no other's** (review 3242's C04, ADR 9826): the
/// question's number is the new worker's first as it was the old one's, so the answer is said and
/// sent nowhere.
#[gtk4::test]
fn a_no_to_a_dead_workers_question_is_not_sent_to_the_next() {
    let (window, path) = an_edited_window("unsaved-no");
    window.borrow_mut().event(Event::AskingToRunScripts {
        document: DOCUMENT,
        script: "a script".to_owned(),
        first_line: "1".to_owned(),
        number: viewer_core::QuestionNumber::new(1),
    });
    let question = put_up(viewer_host::Subject::Scripts.title());
    {
        let mut window = window.borrow_mut();
        window.follow_the_file(&Event::Closed(DOCUMENT));
        // A busy worker, so that a command sent would be held here to be seen.
        window.worker.as_mut().expect("it has a worker").busy = true;
    }
    button(&question, viewer_host::restriction::DO_NOT).emit_clicked();
    turn_until(&window, "said whose question it was", |window| {
        super::said(window, viewer_host::asker::ASKER_GONE)
    });
    assert!(nothing_is_held(&window));
    let _ = std::fs::remove_file(&path);
}

/// Whether nothing waits for the worker but the pointer's own moves, which the display sends as a
/// question's window goes.
fn nothing_is_held(window: &Rc<RefCell<ConfinedWindow>>) -> bool {
    window
        .borrow()
        .held
        .iter()
        .all(|held| matches!(held, Command::Pointer { .. }))
}

/// The document is asked for the file `asked` names at the level `confining` puts to the person;
/// its worker ends, and the question is then answered no.
fn a_no_after_the_worker_ended(
    stem: &str,
    confining: crate::confined::Confining,
    asked: (viewer_core::Purpose, &str),
    title: &str,
) {
    let path = written(stem, &a_form());
    let window = super::a_window_confined(&path, None, confining);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    settled(&window);
    window.borrow_mut().event(Event::NeedsFile {
        document: DOCUMENT,
        purpose: asked.0,
        name: asked.1.to_owned(),
        beside: false,
        number: viewer_core::QuestionNumber::new(1),
    });
    let question = put_up(title);
    kill_the_worker(&window);
    // A busy worker, so that a command sent would be held here to be seen.
    window
        .borrow_mut()
        .worker
        .as_mut()
        .expect("it has a worker")
        .busy = true;
    button(&question, viewer_host::restriction::DO_NOT).emit_clicked();
    turn_until(&window, "said whose question it was", |window| {
        super::said(window, viewer_host::asker::ASKER_GONE)
    });
    assert!(nothing_is_held(&window), "{stem}");
    let _ = std::fs::remove_file(&path);
}

/// The no to a linked file is the dead worker's too (ADR 9826).
#[gtk4::test]
fn a_no_to_a_dead_workers_linked_file_is_not_sent_to_the_next() {
    let linked = written("unsaved-no-linked", &a_form());
    let name = linked
        .file_name()
        .expect("a written file has a name")
        .to_string_lossy()
        .into_owned();
    a_no_after_the_worker_ended(
        "unsaved-no-link",
        crate::confined::Confining {
            remote_documents: viewer_host::RemoteDocuments::Ask,
            ..super::nothing_restricted()
        },
        (viewer_core::Purpose::RemoteDocument, &name),
        viewer_host::Subject::Document.title(),
    );
    let _ = std::fs::remove_file(&linked);
}

/// And the no to form data fetched from a server.
#[gtk4::test]
fn a_no_to_a_dead_workers_fetched_import_is_not_sent_to_the_next() {
    a_no_after_the_worker_ended(
        "unsaved-no-fetch",
        crate::confined::Confining {
            submissions: viewer_host::Submissions::Ask,
            ..super::nothing_restricted()
        },
        (
            viewer_core::Purpose::ImportData,
            "https://example.invalid/answers.fdf",
        ),
        viewer_host::Subject::Fetch.title(),
    );
}

/// And the no to form data in a file beside the document.
#[gtk4::test]
fn a_no_to_a_dead_workers_import_is_not_sent_to_the_next() {
    a_no_after_the_worker_ended(
        "unsaved-no-import",
        crate::confined::Confining {
            import_data: viewer_host::ImportedData::Ask,
            ..super::nothing_restricted()
        },
        (viewer_core::Purpose::ImportData, "answers.fdf"),
        viewer_host::Subject::Import.title(),
    );
}

/// **Edit, save, edit, a death, save** (ADR 9822): each file written beside the document holds what
/// the window showed as it was written, and the document itself is as it was.
#[gtk4::test]
fn both_saves_about_a_death_hold_what_the_window_shows() {
    let document = typing_question::claiming_document("confined-died", &a_form());
    let window = a_window(&document);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    let save = |count: usize| {
        window.borrow_mut().save();
        turn_until(&window, "wrote the update", |window| {
            typing_question::updates(&document).len() == count && !window.edits.unsaved()
        });
        settled(&window);
    };
    // The values of `name` and `colour` in each file written, sorted since a directory is not.
    let files = || {
        let mut held: Vec<(Option<String>, Option<String>)> = typing_question::updates(&document)
            .into_iter()
            .map(|bytes| {
                let mut viewer = viewer_core::Viewer::new(300, 200, 1.0);
                super::filling::give(
                    &mut viewer,
                    vec![Command::Open {
                        id: viewer_core::DocumentId(1),
                        bytes: bytes.into(),
                        password: None,
                        fragment: None,
                    }],
                );
                let fields = viewer_host::form::fields(&viewer);
                (
                    super::filling::value_of(&fields, "name"),
                    super::filling::value_of(&fields, "colour"),
                )
            })
            .collect();
        held.sort();
        held
    };
    let holds = |name: &str, colour: &str| (Some(name.to_owned()), Some(colour.to_owned()));
    edit(&window, "Grace");
    save(1);
    assert_eq!(files(), [holds("Grace", "Red")]);
    window.borrow_mut().dispatch(Command::Edit(Edit::SetField {
        field: QualifiedName::root("colour"),
        value: viewer_core::Entered::Chosen(vec![2]),
    }));
    settled(&window);
    kill_the_worker(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Grace"));
    assert!(window.borrow().edits.unsaved(), "the choice is in no file");
    save(2);
    assert_eq!(files(), [holds("Grace", "Blue"), holds("Grace", "Red")]);
    assert_eq!(std::fs::read(&document).expect("it reads"), a_form());
}

/// **One document's worker dies and the other's goes on**: each tab keeps its own edits, and only
/// the tab whose worker died is sent them again.
#[gtk4::test]
fn a_death_in_one_tab_leaves_the_others_edits_alone() {
    let (first, first_path) = an_edited_window("unsaved-tab-first");
    let second_path = written("unsaved-tab-second", &a_form());
    let second = first.borrow().open_beside(&second_path);
    turn_until(&second, "showed page one", |window| shown(window, 0));
    edit(&second, "Hedy");
    let going_on = the_workers_process(&second.borrow());
    kill_the_worker(&first);
    assert_eq!(name_holds(&first.borrow()).as_deref(), Some("Grace"));
    assert_eq!(name_holds(&second.borrow()).as_deref(), Some("Hedy"));
    assert_eq!(the_workers_process(&second.borrow()), going_on);
    kill_the_worker(&second);
    assert_eq!(name_holds(&second.borrow()).as_deref(), Some("Hedy"));
    assert!(first.borrow().edits.unsaved() && second.borrow().edits.unsaved());
    let _ = std::fs::remove_file(&first_path);
    let _ = std::fs::remove_file(&second_path);
}

/// **An encrypted file is opened again with the password already typed**, and holds its edits
/// again, with nothing asked.
#[gtk4::test]
fn an_encrypted_files_edits_come_back_without_its_password_being_asked() {
    let path = written(
        "unsaved-encrypted",
        &super::opening::encrypted(&a_form(), "confined"),
    );
    let window = a_window(&path);
    turn_until(&window, "put the prompt", |window| window.prompt.is_some());
    let entry = super::opening::the_entry(&window.borrow());
    entry.set_text("confined");
    entry.emit_by_name::<()>("activate", &[]);
    turn_until(&window, "showed page one", |window| {
        window.prompt.is_none() && shown(window, 0)
    });
    edit(&window, "Grace");
    kill_the_worker(&window);
    assert!(window.borrow().prompt.is_none());
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Grace"));
    assert!(window.borrow().edits.unsaved());
    let _ = std::fs::remove_file(&path);
}

/// **A markup over a search's result is said, as it is made, to end the keeping** (ADR 9821), and
/// the edits are then named as lost if the worker dies.
#[gtk4::test]
fn a_markup_over_a_searchs_result_says_the_edits_are_no_longer_kept() {
    let (window, path) = an_edited_window("unsaved-found");
    window
        .borrow_mut()
        .dispatch(Command::Find(viewer_core::Find::Start {
            needle: "Hello".to_owned(),
            direction: viewer_core::FindDirection::Forward,
        }));
    settled(&window);
    window.borrow_mut().dispatch(Command::Edit(Edit::Markup {
        kind: pdf_model::view::Markup::Highlight,
        colour: [1.0, 1.0, 0.0],
    }));
    settled(&window);
    assert_eq!(
        said(&window).as_deref(),
        Some(viewer_host::kept_edits::Stopped::Selected.said())
    );
    kill_the_worker(&window);
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("Ada"));
    assert!(title(&window).contains(unsaved::LOST), "{}", title(&window));
    let _ = std::fs::remove_file(&path);
}

/// **An import of form data is said, as it is made, to end the keeping** (ADR 9821).
#[gtk4::test]
fn an_import_says_the_edits_are_no_longer_kept() {
    let (window, path) = an_edited_window("unsaved-imported");
    let data = b"%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T (name) /V (Hedy) >>] >> >>\nendobj\n\
                 trailer\n<< /Root 1 0 R >>\n%%EOF\n";
    window.borrow_mut().dispatch(Command::Respond {
        document: DOCUMENT,
        answers: viewer_core::Answered::Submission,
        source: "https://example.invalid/form".to_owned(),
        format: pdf_model::action::DataFormat::Fdf,
        bytes: data.to_vec(),
    });
    settled(&window);
    assert_eq!(
        name_holds(&window.borrow()).as_deref(),
        Some("Hedy"),
        "control"
    );
    assert_eq!(
        said(&window).as_deref(),
        Some(viewer_host::kept_edits::Stopped::Imported.said())
    );
    let _ = std::fs::remove_file(&path);
}

/// A window whose print job has page one deferred, and the sheet that records what became of it.
fn a_deferred_page(stem: &str) -> (Rc<RefCell<ConfinedWindow>>, Rc<Recorded>) {
    let (window, side) = granted(stem, viewer_host::printing::PrintLosses::Print);
    let sheet = Rc::new(Recorded::default());
    side.draw(Rc::clone(&sheet) as Rc<dyn Spooling>, 0);
    turn_until(&window, "deferred the page", |window| {
        window.print.as_ref().is_some_and(PrintJob::has_deferred)
    });
    (window, sheet)
}

/// **A print job holds the key that closes its tab, and a tab or a window that closes over one
/// ends it** (review 3174's H05): cancelled and then finished, which is what lets GTK's operation
/// end (ADR 5261).
#[gtk4::test]
fn a_close_over_a_print_job_ends_the_job() {
    let (first, sheet) = a_deferred_page("closing-tab");
    let path = written("closing-beside", &a_form());
    let strip = Rc::clone(&first.borrow().strip);
    let _second = strip.open(&path, None, true);
    assert_eq!(strip.len(), 2);
    assert!(strip.pressed(Key::w, ModifierType::CONTROL_MASK));
    assert_eq!(strip.len(), 2, "Ctrl+W is held while the job runs");
    assert_eq!(sheet.done(), ["defer"], "and the job goes on");
    strip.close_the_front();
    assert_eq!(strip.len(), 1);
    assert_eq!(sheet.done(), ["defer", "cancel", "finish"]);

    let (window, sheet) = a_deferred_page("closing-window");
    let toplevel = window.borrow().window.clone();
    toplevel.close();
    assert_eq!(sheet.done(), ["defer", "cancel", "finish"]);
    let _ = std::fs::remove_file(&path);
}

/// One page with a §12.5.6.4 text note, `old`, that the file opens (Table 175's `/Open`), and the text
/// field `name`, `old` as well.
fn a_note_and_a_field(open: bool) -> Vec<u8> {
    let note = format!(
        "<< /Type /Annot /Subtype /Text /P 3 0 R /Rect [20 250 40 270] /Open {open} /Contents (old) >>"
    );
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DR << /Font << /F1 6 0 R >> \
         >> /DA (/F1 12 Tf 0 g) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R] >>",
        note.as_str(),
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (name) /V (old) /F 4 \
         /DA (/F1 12 Tf 0 g) /Rect [20 20 160 50] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let (xref, size) = (out.len(), objects.len().saturating_add(1));
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// What the note says, as the worker last answered.
fn note_says(window: &ConfinedWindow) -> Option<String> {
    viewer_host::popup::open(&window.heard)
        .into_iter()
        .find(|popup| popup.note.is_some())
        .and_then(|popup| popup.text)
}

/// **What was typed stays in its editor while another worker takes a dead one's place** (review 3419's
/// C01): the new worker's first answers are the file's own words, the changes come behind them, and a key
/// pressed meanwhile adds to what the person sees. In a note's editor and in a field's control.
#[gtk4::test]
fn a_restart_writes_the_files_words_over_nothing_that_was_typed() {
    typed_over_a_restart(true);
}

/// **And the editor itself stands where a click opened its window** (review 3429's C01): the new worker
/// has the window closed, as the file states it, and is asked to open it before the editor goes by what
/// is open. The control of the field is the one the person types into throughout.
#[gtk4::test]
fn a_restart_takes_no_editor_whose_window_a_click_opened() {
    typed_over_a_restart(false);
}

/// Types into a note and a field, ends the worker, types on at the next one's first answer, and judges what
/// the controls showed and the document holds; the note's window open as the file states, or by a click.
fn typed_over_a_restart(open: bool) {
    let path = written(
        &format!("typed-over-a-restart-{open}"),
        &a_note_and_a_field(open),
    );
    let window = a_window(&path);
    if !open {
        turn_until(&window, "showed the page", |window| shown(window, 0));
        settled(&window);
        window
            .borrow_mut()
            .dispatch(Command::Activate(pdf_syntax::ObjectId::new(4, 0)));
    }
    let entry = super::filling::control::<gtk4::Entry>(&window, "name");
    turn_until(&window, "opened the note", |window| {
        note_says(window).as_deref() == Some("old")
    });
    let note = window
        .borrow()
        .popups_shown
        .iter()
        .find_map(|popup| popup.note)
        .expect("the note can be retyped");
    window.borrow_mut().edit_note(note, None);
    let buffer = window
        .borrow()
        .note_editor
        .as_ref()
        .expect("it has an editor")
        .buffer();
    settled(&window);
    buffer.set_text("hello");
    settled(&window);
    entry.set_text("hello");
    settled(&window);
    assert_eq!(note_says(&window.borrow()).as_deref(), Some("hello"));
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("hello"));

    // Everything either control shows from here on.
    let seen: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = Rc::clone(&seen);
    buffer.connect_changed(move |buffer| {
        let (start, end) = buffer.bounds();
        log.borrow_mut()
            .push(format!("note {}", buffer.text(&start, &end, true)));
    });
    let log = Rc::clone(&seen);
    entry.connect_changed(move |entry| log.borrow_mut().push(format!("field {}", entry.text())));
    let pid = the_workers_process(&window.borrow()).expect("it has a worker");
    let next = window.borrow().workers.saturating_add(1);
    let kill = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(kill.success());
    turn_until(&window, "saw the killed worker end", |_| ended(pid));
    window.borrow_mut().dispatch(Command::Report);
    turn_until(&window, "heard the new worker's first answer", |window| {
        window.workers == next && window.file.is_open()
    });
    buffer.insert(&mut buffer.end_iter(), "x");
    entry.insert_text("x", &mut -1);
    turn_until(&window, "sent the list", |window| {
        !window.kept.is_restoring()
    });
    settled(&window);
    assert!(
        window
            .borrow()
            .note_editor
            .as_ref()
            .is_some_and(|editor| editor.buffer() == buffer),
        "the editor typed into is gone"
    );
    assert!(entry.parent().is_some(), "or the control");
    assert_eq!(note_says(&window.borrow()).as_deref(), Some("hellox"));
    assert_eq!(name_holds(&window.borrow()).as_deref(), Some("hellox"));
    let seen = seen.borrow();
    assert!(
        seen.iter()
            .all(|shown| shown.contains("hello") || shown.ends_with(' ')),
        "the file's words came back: {seen:?}"
    );
    let _ = std::fs::remove_file(&path);
}

/// **A box drawn on a page still being read is that page's in the next worker too** (review 3453's
/// C01): the turn was answered with no frame, and the list the window keeps states the page it was made
/// on all the same.
#[gtk4::test]
fn a_box_on_a_page_still_being_read_is_made_again_on_that_page() {
    use super::three_pages::three_pages;

    let document = three_pages(true);
    let path = typing_question::claiming_document("unsaved-unread", &document);
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    settled(&window);
    window
        .borrow_mut()
        .pressed(Key::Page_Down, ModifierType::empty());
    // Page two has no end, so nothing here waits for it.
    let answered = |window: &ConfinedWindow| {
        window.held.is_empty()
            && !window.kept.is_behind()
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| !worker.busy && worker.reading_since.is_some())
            && window.at.as_ref().is_some_and(|at| at.0 == 1)
    };
    turn_until(&window, "answered the turn", answered);
    window.borrow_mut().dispatch(Command::Edit(Edit::FreeText {
        from: (100.0, 100.0),
        to: (200.0, 200.0),
        colour: [0.0; 3],
    }));
    turn_until(&window, "made the box", |window| {
        answered(window) && window.edits.unsaved()
    });
    let pid = the_workers_process(&window.borrow()).expect("it has a worker");
    let kill = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(kill.success());
    turn_until(&window, "gave another worker the box", |window| {
        window.workers == 2 && answered(window) && window.edits.unsaved()
    });
    let strip = Rc::clone(&window.borrow().strip);
    assert!(strip.pressed(Key::s, ModifierType::CONTROL_MASK));
    turn_until(&window, "wrote the update", |_| {
        typing_question::updates(&path).len() == 1
    });
    // The document, and the update behind it.
    let update = typing_question::updates(&path)
        .remove(0)
        .split_off(document.len());
    let states = |page: &[u8]| update.windows(page.len()).any(|there| there == page);
    assert!(states(b"\n5 0 obj"), "page two has the box");
    assert!(!states(b"\n3 0 obj"), "and page one has not");
}
