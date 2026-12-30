//! Which file a confined tab says it has open (ADR 9567): the one its worker opened, from the
//! moment it opened and not before, whatever a link offered on the way.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::view::QualifiedName;
use viewer_core::{Command, Edit, Event, PointerAction, Purpose};

use super::filling::{a_form, settled};
use super::opening::{encrypted, the_entry};
use super::panels::a_document;
use super::pointer::{both_sides, on_page_one};
use super::{a_window_confined, nothing_restricted, turn_until, written};
use crate::confined::{ConfinedWindow, DOCUMENT};

/// One page of 300 by 200 points holding a text field named `name` over [160 140 280 180] and a
/// §12.5.6.5 link over [20 20 120 50] whose Table 203 remote go-to names `target`'s first page.
fn a_form_linking_to(target: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DR << /Font << /F1 6 0 R >> \
         >> /DA (/F1 12 Tf 0 g) >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R 5 0 R] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [20 20 120 50] /Border [0 0 0] /A << /S /GoToR \
             /F ({target}) /D [0 /Fit] >> >>"
        ),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /DA (/F1 12 Tf 0 g) \
         /Rect [160 140 280 180] /P 3 0 R >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    a_document(&objects, None)
}

/// `pages` empty pages of 300 by 200 points.
fn empty_pages(pages: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..pages)
        .map(|page| format!("{} 0 R", page.saturating_add(3)))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Count {pages} /Kids [{}] >>",
            kids.join(" ")
        ),
    ];
    objects.extend(
        (0..pages).map(|_| "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned()),
    );
    a_document(&objects, None)
}

/// The two files, `from` linking to `target`, which holds `linked`; and a window at the
/// remote-documents level `open` on the first, with where its link is.
struct Linked {
    from: crate::scratch_dir::ScratchFile,
    target: crate::scratch_dir::ScratchFile,
    window: Rc<RefCell<ConfinedWindow>>,
    at: (f32, f32),
}

impl Linked {
    fn to(stem: &str, linked: &[u8]) -> Self {
        Self::between(stem, a_form_linking_to, linked)
    }

    /// The first file as `linking` makes it, of the second's name.
    fn between(stem: &str, linking: fn(&str) -> Vec<u8>, linked: &[u8]) -> Self {
        let target = written(&format!("{stem}-target"), linked);
        let from = target.beside(&format!("{stem}.pdf"), linking(&name_of(&target)));
        let (measured, viewer) = both_sides(&from);
        measured.borrow().window.close();
        let window = a_window_confined(
            &from,
            None,
            crate::confined::Confining {
                remote_documents: viewer_host::RemoteDocuments::Open,
                ..nothing_restricted()
            },
        );
        turn_until(&window, "showed page one", |window| {
            window.viewport.is_some() && window.at.is_some()
        });
        settled(&window);
        Self {
            from,
            target,
            window,
            at: on_page_one(&viewer, (70.0, 35.0)),
        }
    }

    /// A press and a release on the link, which asks this side for the file it names.
    fn follow(&self) {
        for action in [PointerAction::Pressed, PointerAction::Released] {
            self.window.borrow_mut().dispatch(Command::Pointer {
                at: self.at,
                action,
            });
        }
    }

    /// Follows the link to a file that asks for §7.6.4.1's password, up to the prompt.
    fn follow_to_the_prompt(&self) {
        self.follow();
        turn_until(&self.window, "put the prompt", |window| {
            window.prompt.is_some()
        });
        settled(&self.window);
    }

    /// Types `password` into the prompt that is up.
    fn answer(&self, password: &str) {
        let entry = the_entry(&self.window.borrow());
        entry.set_text(password);
        entry.emit_by_name::<()>("activate", &[]);
    }

    fn shows_its_own_file(&self) {
        let window = self.window.borrow();
        assert_eq!(window.file.path(), &*self.from, "the tab's own file");
        assert_eq!(
            window.file.name(),
            name_of(&self.from),
            "under its own name"
        );
    }
}

impl Drop for Linked {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.from);
        let _ = std::fs::remove_file(&self.target);
    }
}

fn name_of(path: &std::path::Path) -> String {
    path.file_name()
        .expect("a written file has a name")
        .to_string_lossy()
        .into_owned()
}

/// Fills the field `name` with `value` in the worker's document.
fn fill(window: &Rc<RefCell<ConfinedWindow>>, value: &str) {
    window.borrow_mut().dispatch(Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: viewer_core::Entered::Text(value.to_owned()),
    }));
    settled(window);
}

/// What the field `name` holds in the worker's document.
fn filled(window: &ConfinedWindow) -> Option<String> {
    viewer_host::form::fields(&window.heard)
        .into_iter()
        .find(|field| field.name.qualified == QualifiedName::root("name"))
        .and_then(|field| field.value)
        .map(|value| value.text)
}

/// **The password typed for a linked file opens that file** (review 3174's H01): §7.6.4.1's
/// prompt names the encrypted file, the password goes with its bytes, and the tab then shows its
/// three pages under its name — not the linking document's one page opened again under it.
#[gtk4::test]
fn a_password_typed_for_a_linked_file_opens_the_linked_file() {
    let linked = Linked::to("linked-locked", &encrypted(&empty_pages(3), "user"));
    linked.follow_to_the_prompt();
    linked.shows_its_own_file();
    linked.answer("wrong");
    turn_until(&linked.window, "asked again", |window| {
        window.prompt.is_some() && window.asking.attempts() == 2
    });
    settled(&linked.window);
    linked.shows_its_own_file();
    linked.answer("user");
    turn_until(&linked.window, "opened a document", |window| {
        window.prompt.is_none() && window.asking.attempts() == 0
    });
    settled(&linked.window);
    let window = linked.window.borrow();
    assert_eq!(
        window.at.as_ref().map(|at| at.2),
        Some(3),
        "the linked file's pages"
    );
    assert_eq!(window.file.path(), &*linked.target);
    assert_eq!(window.file.name(), name_of(&linked.target));
}

/// **A prompt closed for a linked file declines that file** (review 3174's H01, ADR 1345): the
/// worker is told the file will not be given, which ends its hold, and the tab keeps its own file
/// and what was typed into it.
#[gtk4::test]
fn a_prompt_closed_for_a_linked_file_declines_it() {
    let linked = Linked::to("linked-declined", &encrypted(&empty_pages(3), "user"));
    linked.follow_to_the_prompt();
    fill(&linked.window, "Grace");
    let prompt = linked.window.borrow().prompt.clone().expect("it is up");
    // The worker held busy, so that what the decline sends is there to be read.
    if let Some(worker) = linked.window.borrow_mut().worker.as_mut() {
        worker.busy = true;
    }
    prompt.close();
    {
        let mut window = linked.window.borrow_mut();
        assert!(
            window.held.iter().any(|command| matches!(
                command,
                Command::Supply {
                    purpose: Purpose::RemoteDocument,
                    bytes: None
                }
            )),
            "the decline crosses: {:?}",
            window.held
        );
        window.worker.as_mut().expect("it is there").busy = false;
        window.send_held();
    }
    settled(&linked.window);
    linked.shows_its_own_file();
    assert_eq!(filled(&linked.window.borrow()).as_deref(), Some("Grace"));
}

/// **A linked file that opens nothing leaves no name behind** (review 3174's H02): the bytes
/// `junk` are no PDF file (§7.5.2), so the worker's viewer declines them in a note, and the next
/// `Event::Opened` — a restarted worker's, say — is still about the tab's own file.
#[gtk4::test]
fn a_linked_file_that_does_not_open_leaves_the_tab_its_own_name() {
    let linked = Linked::to("linked-junk", b"junk");
    linked.follow();
    settled(&linked.window);
    linked.window.borrow_mut().event(Event::Opened {
        document: DOCUMENT,
        pages: 1,
    });
    linked.shows_its_own_file();
}

/// **A linked file that fails to open ends nothing** (review 3174's H03): the right password opens
/// a file with no page to show, which the worker's viewer answers with `Event::OpenFailed` while
/// the linking document stays open in it. The tab says the reason and keeps its worker, its file
/// and what was typed into it.
#[gtk4::test]
fn a_linked_file_that_fails_to_open_does_not_end_the_tab() {
    let linked = Linked::to("linked-empty", &encrypted(&empty_pages(0), "user"));
    linked.follow_to_the_prompt();
    linked.answer("user");
    turn_until(&linked.window, "said why the file did not open", |window| {
        window.stopped.is_some()
            || window
                .said
                .as_ref()
                .is_some_and(|said| said.contains("could not be opened"))
    });
    {
        let window = linked.window.borrow();
        assert_eq!(window.stopped, None, "the tab goes on");
        assert!(window.worker.is_some(), "with its worker");
        assert!(
            window
                .said
                .as_ref()
                .is_some_and(|said| said.contains(&name_of(&linked.target))),
            "the file that did not open is the one named: {:?}",
            window.said
        );
    }
    linked.shows_its_own_file();
    fill(&linked.window, "Grace");
    assert_eq!(filled(&linked.window.borrow()).as_deref(), Some("Grace"));
}

/// **A linked copy of a form has controls of its own** (§12.7.4.2: a field's name is its
/// document's; ADR 9752): the two files have one field each, of one name over one object, so
/// nothing the worker answers tells them apart, and the control placed for the first holds what
/// was typed there. What was typed while the link's file was on its way was typed for the first.
#[gtk4::test]
fn a_linked_copy_of_a_form_has_controls_of_its_own() {
    let linked = Linked::to("linked-copy", &a_form_linking_to("nowhere.pdf"));
    let first = linked.window.borrow().placed[0].widget.clone();
    linked.follow();
    turn_until(&linked.window, "showed the linked file", |window| {
        window.file.path() == &*linked.target
    });
    settled(&linked.window);
    let second = linked.window.borrow().placed[0].widget.clone();
    assert!(second != first, "the second file's own control");

    let mut window = linked.window.borrow_mut();
    window.worker.as_mut().expect("it is there").busy = true;
    window.dispatch(Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: viewer_core::Entered::Text("Grace".to_owned()),
    }));
    assert_eq!(window.held.len(), 1, "it waits behind the batch");
    // §12.6.4.4's embedded go-to: the worker's viewer opened a file this side was not asked for.
    window.event(Event::Opened {
        document: DOCUMENT,
        pages: 1,
    });
    assert!(window.held.is_empty(), "{:?}", window.held);
    assert!(window.placed[0].widget != second, "a control of its own");
    window.worker.as_mut().expect("it is there").busy = false;
}

/// **A save after a link is the linked file's** (review 3170's C16): the update the worker writes
/// extends the file the link opened (§7.5.6), so it is checked against those bytes and written
/// beside that file.
#[gtk4::test]
fn a_save_after_a_link_is_written_beside_the_linked_file() {
    let linked = Linked::to("linked-save", &a_form());
    linked.follow();
    turn_until(&linked.window, "showed the linked file", |window| {
        window.file.path() == &*linked.target
    });
    settled(&linked.window);
    fill(&linked.window, "Grace");
    linked.window.borrow_mut().save();
    settled(&linked.window);
    let beside = linked.target.with_extension("edited.pdf");
    let update = std::fs::read(&beside).unwrap_or_else(|error| {
        panic!(
            "{}: {error}; the window said {:?}",
            beside.display(),
            linked.window.borrow().said
        )
    });
    let _ = std::fs::remove_file(&beside);
    assert!(update.starts_with(&a_form()));
}

/// One page of 300 by 200 points with a link to `target` over [20 20 120 50] and a note that says `text`,
/// whose window is open over [160 40 280 130] (ISO 32000-2 §12.5.6.14's `/Open`).
fn a_note_saying(text: &str, target: &str) -> Vec<u8> {
    a_document(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R 5 0 R 6 0 R] >>"
                .to_owned(),
            format!(
                "<< /Type /Annot /Subtype /Link /Rect [20 20 120 50] /Border [0 0 0] /A << /S \
                 /GoToR /F ({target}) /D [0 /Fit] >> >>"
            ),
            format!(
                "<< /Type /Annot /Subtype /Text /Rect [20 150 44 174] /Contents ({text}) /T (Ada) \
                 /Popup 6 0 R /P 3 0 R >>"
            ),
            "<< /Type /Annot /Subtype /Popup /Rect [160 40 280 130] /Parent 5 0 R /Open true >>"
                .to_owned(),
        ],
        None,
    )
}

/// One page and an attached file, `theirs.txt` (ISO 32000-2 §7.11.4).
fn a_file_with_an_attachment() -> Vec<u8> {
    a_document(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(theirs.txt) 4 0 R] >> \
             >> >>"
                .to_owned(),
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned(),
            "<< /Type /Filespec /F (theirs.txt) /UF (theirs.txt) /EF << /F 5 0 R >> >>".to_owned(),
            "<< /Type /EmbeddedFile /Length 6 >>\nstream\ntheirs\nendstream".to_owned(),
        ],
        None,
    )
}

/// **What waited for the worker's answers does not take another file's** (review 3359's C07). The link is
/// pressed; its release goes out and asks for the file; the list of attached files is asked for while it is
/// out, and goes beside the file, so the one exchange that opens it answers the list too. That list is the new
/// file's, and nobody asked for it: it is not put up.
#[gtk4::test]
fn a_list_asked_for_in_one_file_is_not_put_up_over_the_next() {
    let linked = Linked::to("linked-list", &a_file_with_an_attachment());
    for action in [PointerAction::Moved, PointerAction::Pressed] {
        linked.window.borrow_mut().dispatch(Command::Pointer {
            at: linked.at,
            action,
        });
        settled(&linked.window);
    }
    let detach = viewer_host::attaching::Files::Detach;
    {
        let mut window = linked.window.borrow_mut();
        window.dispatch(Command::Pointer {
            at: linked.at,
            action: PointerAction::Released,
        });
        assert!(window.held.is_empty(), "the control: the release is out");
        window.ask_for_files(detach);
    }
    turn_until(&linked.window, "opened the linked file", |window| {
        window.file.path() == &*linked.target
    });
    settled(&linked.window);
    let window = linked.window.borrow();
    assert!(!window.arranging.typing.removal_owed);
    let list_is_up = gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
        .any(|shown| shown.title().as_deref() == Some(detach.title()));
    assert!(
        !list_is_up,
        "the new file's list was taken for the old one's"
    );
}

/// **The pointer may arrive over the page while the window is at work**: a note's editor taken down with its
/// file leaves the pointer over the page, and GTK raises the arrival inside the call that takes it down. The
/// window was borrowed there, and the program ended.
#[gtk4::test]
fn a_pointer_that_arrives_while_the_window_is_at_work_ends_nothing() {
    let linked = Linked::to("linked-arrival", &a_file_with_an_attachment());
    let area = linked.window.borrow().area.clone();
    let motion = area
        .observe_controllers()
        .into_iter()
        .find_map(|controller| {
            controller
                .ok()?
                .downcast::<gtk4::EventControllerMotion>()
                .ok()
        })
        .expect("the page area listens to the pointer");
    let at_work = linked.window.borrow_mut();
    motion.emit_by_name::<()>("enter", &[&1.0_f64, &1.0_f64]);
    drop(at_work);
}

/// **A note's editor goes with its file** (review 3359's C08, ADR 9603): a note is being typed into and a
/// link opens another version of the document in this tab, whose note has the same object number and is
/// open too. The editor held the old note's text over the new note.
#[gtk4::test]
fn a_note_s_editor_is_not_left_up_over_another_file() {
    let linked = Linked::between(
        "linked-note",
        |target| a_note_saying("the first version", target),
        &a_note_saying("the second version", "none.pdf"),
    );
    turn_until(&linked.window, "showed the note's window", |window| {
        super::filling::popups_placed(window) == 1
    });
    settled(&linked.window);
    let opened = viewer_host::popup::open(&linked.window.borrow().heard);
    let (x, y, width, height) = viewer_host::bounds(opened[0].quad);
    let middle = (x + width / 2.0, y + height / 2.0);
    for action in [PointerAction::Pressed, PointerAction::Released] {
        super::arranging::pointer(&linked.window, middle, action);
    }
    assert!(linked.window.borrow().note_editor.is_some(), "the control");
    linked.follow();
    turn_until(&linked.window, "opened the linked file", |window| {
        window.file.path() == &*linked.target
    });
    settled(&linked.window);
    assert!(linked.window.borrow().note_editor.is_none());
    assert_eq!(
        viewer_host::popup::open(&linked.window.borrow().heard)
            .first()
            .and_then(|open| open.text.clone())
            .as_deref(),
        Some("the second version"),
        "the control: the new note is open under the old one's number"
    );
}
