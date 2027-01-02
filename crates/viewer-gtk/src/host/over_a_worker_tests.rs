//! What only a window whose documents are read elsewhere meets: a page that never ends, a worker that dies
//! under what is being typed, a password that goes to another process, a link whose document has a worker of
//! its own, and a close before a change is answered. Built on a display, under `Xvfb` in the gates.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;
use pdf_model::view::WidgetAppearances;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, Query};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::policy::{Level, Policy, Words};
use viewer_host::trace::Trace;

use super::chrome_tests::{a_window_on, click, descendant, dialogue, turn_until};
use super::hearing::Later;
use super::late_answers_tests::{a_form, rests};
use super::print_losses_tests::written;
use super::worker_process;
use super::{Host, Opening};
use crate::scratch_dir::{ScratchDir, ScratchFile};

#[path = "../../../viewer-confined/tests/support/three_pages.rs"]
#[expect(
    dead_code,
    reason = "these tests need a page that never ends, and none that takes long"
)]
mod three_pages;

/// The shared adapter's lock, held by the device of the test below for its life (ADR 2675).
#[path = "../../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

/// What the prompt for a password is called.
const PASSWORD: &str = "Password";

/// The window over `document`, named with `fragment`, which opens the files its links name.
fn a_window_named(document: &Path, fragment: Option<&str>) -> Rc<RefCell<Host>> {
    a_window_saying(document, fragment, |words| {
        words
            .set(Policy::RemoteDocuments, Level::Proceed)
            .expect("a level it has");
    })
}

/// The window over `document`, named with `fragment`, of a person whose words are what `say` makes of them.
fn a_window_saying(
    document: &Path,
    fragment: Option<&str>,
    say: impl FnOnce(&mut Words),
) -> Rc<RefCell<Host>> {
    let mut words = Words::default();
    say(&mut words);
    let opening = Opening::start(
        document,
        fragment.map(str::to_owned),
        WidgetAppearances::Delegated,
        words.settings(),
        words.reader().clone(),
    )
    .expect("the document is on disk");
    let app = super::test_application::registered();
    let host = Host::open(&app, opening, Trace::off(Instant::now()));
    host.borrow_mut().state.look.save = viewer_host::saving::SaveTo::Beside;
    host.borrow_mut().resized(400, 400);
    host
}

/// The page in front and how many its document has, as the window has heard.
fn stands(host: &Host) -> Option<(usize, usize)> {
    host.state.viewer.page_of(host.state.documents.focused())
}

fn press(host: &Rc<RefCell<Host>>, key: gtk4::gdk::Key) {
    host.borrow_mut().key(key, viewer_host::Modifiers::NONE);
}

/// The workers that are not among `others`.
fn mine(others: &[u32]) -> Vec<u32> {
    let mut workers = worker_process::workers();
    workers.retain(|worker| !others.contains(worker));
    workers
}

/// Types `password` into the prompt that is up, and sends it.
fn answers_the_prompt(host: &Rc<RefCell<Host>>, password: &str) {
    let prompt = dialogue(host, PASSWORD);
    let entry = descendant::<gtk4::PasswordEntry>(prompt.upcast_ref(), &|_| true)
        .expect("the prompt has a line");
    entry.set_text(password);
    entry.emit_by_name::<()>("activate", &[]);
}

/// `clear` under a user password (ISO 32000-2 §7.6.4).
fn encrypted(clear: &[u8], password: &str) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source =
        pdf_syntax::Document::open_with_limits(clear.to_vec(), pdf_syntax::Limits::DEFAULT)
            .expect("the fixture opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=64 {
        let id = ObjectId::new(number, 0);
        if matches!(source.get(id), pdf_syntax::Object::Null) {
            break;
        }
        assembly.copy(0, id).expect("the assembly takes it");
    }
    assembly.set_root(ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&source)),
        &pdf_syntax::Protection {
            user_password: password,
            owner_password: "the owner's",
            access: pdf_syntax::Access::ALL,
            encrypt_metadata: true,
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

/// A document of `pages` pages with a line of text each, a text field on the first that holds nothing, and
/// over the rest of that page a link to `file`'s second page in a window of its own, where there is one.
fn linked(pages: u32, file: Option<&str>) -> Vec<u8> {
    let mut kids = String::new();
    for page in 0..pages {
        let _written = write!(kids, "{} 0 R ", page.saturating_add(7));
    }
    let line = "BT /F 20 Tf 20 200 Td (a line) Tj ET";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/F 12 Tf 0 g) \
         /DR << /Font << /F 3 0 R >> >> >> >>"
            .to_owned(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        format!("<< /Length {} >>\nstream\n{line}\nendstream", line.len()),
        "<< /Type /Annot /Subtype /Widget /P 7 0 R /F 4 /FT /Tx /T (name) \
         /Rect [20 250 220 280] /DA (/F 12 Tf 0 g) >>"
            .to_owned(),
        file.map_or_else(
            || "<< >>".to_owned(),
            |file| {
                format!(
                    "<< /Type /Annot /Subtype /Link /P 7 0 R /F 4 /Rect [0 0 300 100] \
                     /A << /S /GoToR /F ({file}) /D [1 /Fit] /NewWindow true >> >>"
                )
            },
        ),
    ];
    for page in 0..pages {
        let annotations = match (page, file) {
            (0, Some(_)) => "/Annots [5 0 R 6 0 R]",
            (0, None) => "/Annots [5 0 R]",
            _ => "",
        };
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R {annotations} \
             /Resources << /Font << /F 3 0 R >> >> >>"
        ));
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    written(&objects)
}

/// **A page that never ends holds nothing else back, and the key that is offered ends its worker.** The page
/// behind it is a turn away, which takes the offer back; on the page itself the window says after a while
/// that it takes long, and Escape ends the process, whose document is then said to be no longer read.
#[gtk4::test]
fn a_page_without_end_is_left_and_its_worker_is_ended() {
    let _later = Later::from_now_on();
    let document = ScratchFile::holding(
        "viewer-gtk-over",
        "endless.pdf",
        three_pages::three_pages(true),
    );
    let others = worker_process::workers();
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame and rests", |host| {
        host.state.presented && rests(host)
    });
    let says_so = |host: &Host| {
        host.ui
            .status
            .text()
            .contains(viewer_host::status::ESCAPE_ENDS_IT)
    };
    press(&host, gtk4::gdk::Key::Right);
    turn_until(&host, "turned to page two", |host| {
        stands(host) == Some((1, 3))
    });
    turn_until(&host, "said that it takes long", |host| says_so(host));
    press(&host, gtk4::gdk::Key::Right);
    turn_until(&host, "turned to page three", |host| {
        stands(host) == Some((2, 3)) && rests(host)
    });
    let withdrawn = |host: &Host| host.waiting() == viewer_host::Waiting::Nothing;
    turn_until(&host, "took the offer back", |host| withdrawn(host));
    assert_eq!(mine(&others).len(), 1);

    press(&host, gtk4::gdk::Key::Left);
    turn_until(&host, "offered the key again", |host| !withdrawn(host));
    press(&host, gtk4::gdk::Key::Escape);
    turn_until(&host, "said what became of it", |host| {
        host.state.viewer.ended().is_some()
            && host
                .state
                .messages
                .all(host.state.documents.focused())
                .iter()
                .any(|message| message.saying.sentence.contains("is no longer read"))
    });
    turn_until(&host, "ended the worker", |_| mine(&others).is_empty());
    assert!(withdrawn(&host.borrow()));
}

/// **What is being typed stays while another worker takes a dead one's place**, and is in the document
/// then, unsaved as it was.
#[gtk4::test]
fn words_being_typed_outlive_their_worker() {
    let _later = Later::from_now_on();
    let document = a_form("dies-typing");
    let others = worker_process::workers();
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame and rests", |host| {
        host.state.presented && rests(host)
    });
    let tool = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Text Box")
        .expect("the table has it");
    host.borrow_mut().choose_command(tool);
    press(&host, gtk4::gdk::Key::Return);
    turn_until(&host, "put up the editor", |host| {
        host.text_box_editor.is_some()
    });
    let buffer = host
        .borrow()
        .text_box_editor
        .as_ref()
        .expect("it came up above")
        .buffer();
    buffer.insert_at_cursor("one");
    turn_until(&host, "heard of the words", rests);
    for worker in mine(&others) {
        worker_process::kill(worker);
    }
    buffer.insert_at_cursor(" two");
    turn_until(&host, "has another worker", |host| {
        mine(&others).len() == 1 && rests(host)
    });
    assert_eq!(super::notes::all_of(&buffer), "one two");
    assert!(host.borrow().text_box_editor.is_some(), "it stays up");
    turn_until(&host, "has the words unsaved in the new one", |host| {
        let viewer = &host.state.viewer;
        let words = viewer.ask(Query::Text).is_ok_and(|answer| {
            matches!(answer, Answer::Text(pages) if format!("{pages:?}").contains("one two"))
        });
        words && matches!(viewer.ask(Query::Dirty), Ok(Answer::Dirty(true)))
    });
}

/// **The password typed into the prompt opens the document in its worker, at the page its name asks for**
/// (ISO 32000-2 §7.6.4.1 and Annex O's `page`), and the worker that takes a dead one's place is given it
/// without the person being asked.
#[gtk4::test]
fn a_password_and_a_page_reach_every_worker_of_the_document() {
    let _later = Later::from_now_on();
    let document = ScratchFile::holding(
        "viewer-gtk-over",
        "locked.pdf",
        encrypted(&linked(3, None), "open"),
    );
    let others = worker_process::workers();
    let host = a_window_named(&document, Some("page=2"));
    answers_the_prompt(&host, "wrong");
    turn_until(&host, "counted the attempt", |host| {
        host.state.showing.asking.attempts() == 2
    });
    answers_the_prompt(&host, "open");
    turn_until(&host, "opened on page two", |host| {
        stands(host) == Some((1, 3)) && host.state.presented && rests(host)
    });
    let first = mine(&others);
    assert_eq!(first.len(), 1);
    worker_process::kill(first[0]);
    // What is at rest notices at the next thing that is asked of it.
    host.borrow_mut()
        .dispatch(Command::Scroll { dx: 0.0, dy: 0.0 });
    turn_until(&host, "has another worker", |host| {
        mine(&others).first().is_some_and(|now| *now != first[0]) && rests(host)
    });
    assert_eq!(stands(&host.borrow()), Some((1, 3)));
    let asked = gtk4::Window::list_toplevels().into_iter().any(|toplevel| {
        toplevel
            .downcast::<gtk4::Window>()
            .is_ok_and(|up| up.is_visible() && up.title().as_deref() == Some(PASSWORD))
    });
    assert!(!asked, "nobody is asked again");
}

/// **A link that asks for a window of its own opens a tab whose document has a worker of its own**
/// (ISO 32000-2 §12.6.4.3, Table 203's `/NewWindow`), under its own name and at the page the link names; its
/// password is asked about it, what is saved there is its own, and the document the link is in stands.
#[gtk4::test]
fn a_link_opens_a_tab_with_a_worker_of_its_own() {
    let _later = Later::from_now_on();
    let directory = ScratchDir::new("viewer-gtk-beside");
    let (from, to) = (directory.join("from.pdf"), directory.join("to.pdf"));
    std::fs::write(&from, linked(1, Some("to.pdf"))).expect("the first file is written");
    let other = encrypted(&linked(3, None), "open");
    std::fs::write(&to, &other).expect("the second file is written");
    let others = worker_process::workers();
    let host = a_window_named(&from, None);
    turn_until(&host, "put up its first frame and rests", |host| {
        host.state.presented && rests(host)
    });
    let source = host.borrow().state.documents.focused();
    host.borrow_mut()
        .dispatch(Command::Activate(ObjectId::new(6, 0)));
    answers_the_prompt(&host, "open");
    turn_until(&host, "opened the other file", |host| {
        stands(host) == Some((1, 3)) && rests(host)
    });
    {
        let host = host.borrow();
        let front = host.state.documents.focused();
        assert_ne!(front, source);
        assert_eq!(host.state.documents.len(), 2);
        assert_eq!(host.state.documents.label_of(front), "to.pdf");
        assert_eq!(host.state.viewer.page_of(source), Some((0, 1)));
    }
    assert_eq!(mine(&others).len(), 2);

    host.borrow_mut()
        .dispatch(Command::Edit(viewer_core::Edit::SetField {
            field: pdf_model::view::QualifiedName::root("name"),
            value: pdf_model::view::Entered::Text("here".to_owned()),
        }));
    host.borrow_mut()
        .key(gtk4::gdk::Key::s, viewer_host::Modifiers::CTRL);
    let saved = directory.join("to.edited.pdf");
    turn_until(&host, "saved beside the other file", |host| {
        saved.exists() && rests(host)
    });
    let saved = std::fs::read(&saved).expect("it was written");
    assert!(saved.starts_with(&other), "an update of the other file");
    assert_eq!(
        std::fs::read(&from).expect("it is there"),
        linked(1, Some("to.pdf"))
    );
}

/// **A window closed right behind a change asks about it, though no worker has answered it yet.**
#[gtk4::test]
fn a_close_right_behind_a_change_asks() {
    let _later = Later::from_now_on();
    let document = a_form("closes");
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame and rests", |host| {
        host.state.presented && rests(host)
    });
    host.borrow_mut()
        .dispatch(Command::Edit(viewer_core::Edit::SetField {
            field: pdf_model::view::QualifiedName::root("name"),
            value: pdf_model::view::Entered::Text("unanswered".to_owned()),
        }));
    assert!(
        host.borrow().state.viewer.waits(),
        "the worker has not answered"
    );
    let window = host.borrow().ui.window.clone();
    window.close();
    turn_until(&host, "asked", |host| host.state.close_asked);
    assert!(window.is_visible(), "nothing closes unasked");
}

/// **A worker that hands over a file which is not the document with something after it has nothing written**
/// (ISO 32000-2 §7.5.6, where an update leaves the original contents intact): a worker's word is not trusted,
/// and the window says that it wrote nothing.
#[gtk4::test]
fn a_file_of_the_worker_s_own_is_not_written() {
    let _later = Later::from_now_on();
    let document = a_form("forged");
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame and rests", |host| {
        host.state.presented && rests(host)
    });
    let front = host.borrow().state.documents.focused();
    host.borrow_mut().react(
        viewer_core::Event::Saved {
            document: front,
            save: viewer_core::SaveNumber::new(1),
            bytes: b"%PDF-1.7\nnot the document's bytes\n".to_vec(),
        },
        &mut std::collections::VecDeque::new(),
    );
    assert!(!document.with_extension("edited.pdf").exists());
    let said = format!("{:?}", host.borrow().state.messages.all(front));
    assert!(said.contains("nothing was written"), "{said}");
}

/// One page whose field `name` holds `Ada`, to which the document's own script (Table 32's `/JavaScript` name
/// tree) adds an `x` as it opens.
fn a_form_that_opens_with_a_script() -> Vec<u8> {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DR << /Font << /F1 5 0 R >> >> \
         /DA (/F1 12 Tf 0 g) >> /Names << /JavaScript << /Names [(open) 6 0 R] >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /P 3 0 R \
         /DA (/F1 12 Tf 0 g) /Rect [10 10 210 40] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /S /JavaScript /JS (var f = this.getField\\(\"name\"\\); f.value = f.value + \"x\";) >>",
    ])
}

/// What the field `name` holds, as the window has heard.
fn name_holds(host: &Host) -> Option<String> {
    let field = pdf_model::view::QualifiedName::root("name");
    Some(host.state.viewer.field_holds(&field)?.text)
}

/// **The opening scripts run once in each worker, and over nothing a person typed** (ISO 32000-2 §12.6.4.17):
/// the worker that takes a dead one's place runs them ahead of the edits that are made again, and what the
/// document says of itself is not asked for and said a second time.
#[gtk4::test]
fn the_opening_scripts_run_once_in_each_worker_and_over_no_edit() {
    crate::worker_programs::require(&crate::worker_programs::SCRIPT);
    let _later = Later::from_now_on();
    let document = ScratchFile::holding(
        "viewer-gtk-over",
        "opens-with-a-script.pdf",
        a_form_that_opens_with_a_script(),
    );
    let others = worker_process::workers();
    let host = a_window_saying(&document, None, |words| {
        words
            .set(Policy::Scripts, Level::Proceed)
            .expect("a level it has");
    });
    let another = |host: &Rc<RefCell<Host>>| {
        let first = mine(&others)[0];
        worker_process::kill(first);
        // What is at rest notices at the next thing that is asked of it.
        host.borrow_mut()
            .dispatch(Command::Scroll { dx: 0.0, dy: 0.0 });
        turn_until(host, "has another worker", |host| {
            mine(&others).first().is_some_and(|now| *now != first) && rests(host)
        });
    };
    turn_until(&host, "ran the script", |host| {
        name_holds(host).as_deref() == Some("Adax") && rests(host)
    });
    assert!(!host.borrow().state.showing.dirty, "no work of a person's");
    another(&host);
    turn_until(&host, "ran it again", |host| {
        name_holds(host).as_deref() == Some("Adax")
    });
    assert!(!host.borrow().state.showing.report_due.is_owed());

    host.borrow_mut()
        .dispatch(Command::Edit(viewer_core::Edit::SetField {
            field: pdf_model::view::QualifiedName::root("name"),
            value: pdf_model::view::Entered::Text("Grace".to_owned()),
        }));
    turn_until(&host, "has the edit", |host| {
        name_holds(host).as_deref() == Some("Grace") && rests(host)
    });
    another(&host);
    assert_eq!(name_holds(&host.borrow()).as_deref(), Some("Grace"));
    assert!(host.borrow().state.showing.dirty);
}

/// A lane that counts the pages it drew and keeps what it says of itself.
#[derive(Debug)]
struct Counted {
    lane: viewer_device::renderer::ReadBack,
    drew: Rc<std::cell::Cell<usize>>,
    traced: Rc<RefCell<Vec<String>>>,
}

impl viewer_host::drawing::PageLane for Counted {
    fn offer(
        &mut self,
        request: viewer_core::RenderRequest,
        shown: Option<viewer_host::oversize::Window>,
    ) -> Option<viewer_core::RenderRequest> {
        self.lane.offer(request, shown)
    }

    fn collect(
        &mut self,
        settle: Option<std::time::Duration>,
    ) -> viewer_host::drawing::Handed<viewer_core::RenderRequest> {
        let handed = self.lane.collect(settle);
        let drew = handed.finished.iter().filter(|page| page.outcome.is_some());
        self.drew.set(self.drew.get().saturating_add(drew.count()));
        self.traced
            .borrow_mut()
            .extend(handed.traced.iter().cloned());
        handed
    }

    fn processor_drew(&mut self, request: &viewer_core::RenderRequest, cost: std::time::Duration) {
        self.lane.processor_drew(request, cost);
    }

    fn interval(&self) -> Option<std::time::Duration> {
        self.lane.interval()
    }

    fn title(&self) -> Option<&str> {
        self.lane.title()
    }
}

/// **The marks a worker hands over are drawn on the graphics device** as the viewer's own are: a small page is
/// priced under the bound, so nothing sends it to the processor. Where no device comes up the lane hands each
/// page back and it is shown all the same.
///
/// On the adapter the environment selects, which is printed: it is the record of what drew it (ADR 2663).
#[gtk4::test]
fn a_page_that_crossed_is_drawn_on_the_graphics_device() {
    gpu_lock_hook::install();
    let _later = Later::from_now_on();
    let document = a_form("on-the-device");
    let host = a_window_on(&document);
    let (drew, traced) = (Rc::default(), Rc::default());
    let mut lane = viewer_device::renderer::ReadBack::new(None);
    lane.bring_up();
    host.borrow_mut().state.lane = Some(Box::new(Counted {
        lane,
        drew: Rc::clone(&drew),
        traced: Rc::clone(&traced),
    }));
    // Page one may have been drawn before the lane was there.
    host.borrow_mut().dispatch(Command::Zoom {
        zoom: viewer_core::Zoom::In,
        at: None,
    });
    let no_device = || {
        traced
            .borrow()
            .iter()
            .any(|said| said.contains("no graphics device"))
    };
    turn_until(&host, "drew on the device that came up", |host| {
        (drew.get() > 0 || no_device()) && host.state.presented && rests(host)
    });
    println!("{}", traced.borrow().join("; "));
    // The device goes before this process leaves `main`: one still compiling at exit dies in the driver's
    // exit handlers (ADR 5245).
    let lane = host.borrow_mut().state.lane.take();
    drop(lane);
}

/// The dialogues titled `title` that are up.
fn titled(title: &str) -> Vec<gtk4::Window> {
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
        .filter(|up| up.title().as_deref() == Some(title) && up.is_visible())
        .collect()
}

/// What GTK has to do is done.
fn idle() {
    let context = gtk4::glib::MainContext::default();
    while context.iteration(false) {}
}

/// A window at rest over a worker, whose person is asked about each link.
fn a_window_that_asks(document: &Path) -> Rc<RefCell<Host>> {
    let host = a_window_saying(document, None, |words| {
        words
            .set(Policy::Links, Level::Ask)
            .expect("a level it has");
    });
    turn_until(&host, "put up its first frame and rests", |host| {
        host.state.presented && rests(host)
    });
    host
}

/// The worker says that the document in front asks for a link to be opened.
fn a_link(host: &Rc<RefCell<Host>>) {
    let document = host.borrow().state.documents.focused();
    said(
        host,
        viewer_core::Event::OpenUri {
            document,
            uri: "https://example.com/".to_owned(),
        },
    );
}

/// The worker says that a script of the document in front asks its question `number`.
fn an_alert(host: &Rc<RefCell<Host>>, number: u64) {
    let document = host.borrow().state.documents.focused();
    said(
        host,
        viewer_core::Event::ScriptAsking {
            document,
            question: viewer_core::ScriptQuestion::Alert {
                message: "Go on?".to_owned(),
                icon: viewer_core::AlertIcon::Question,
                buttons: viewer_core::AlertButtons::YesNo,
                title: None,
            },
            number: viewer_core::QuestionNumber::new(number),
        },
    );
}

/// `event`, said by the worker.
fn said(host: &Rc<RefCell<Host>>, event: viewer_core::Event) {
    let mut queue = std::collections::VecDeque::new();
    host.borrow_mut().react(event, &mut queue);
    host.borrow_mut().pump(queue);
}

/// The link's dialogues that are up.
fn links_asked_about() -> Vec<gtk4::Window> {
    titled(viewer_host::Subject::Link.title())
}

/// Closes the one link's dialogue that is up, which is a no.
fn closes_the_link() {
    let up = links_asked_about();
    assert_eq!(up.len(), 1, "the link is asked about once");
    up[0].close();
    idle();
}

/// The window's own question whether the document may go on, where it is up.
fn may_it_go_on() -> Option<gtk4::Window> {
    titled(viewer_host::Subject::InARow.title())
        .into_iter()
        .next()
}

/// **A document that meets each answer with its next alert is asked about** (ADR 10445). After three in a row
/// the window asks whether the document may go on, and after a no puts no more of them, whatever the person
/// does in the document; a question of another kind that comes after such an act is put.
#[gtk4::test]
fn a_document_that_keeps_asking_does_not_hold_the_window() {
    let _later = Later::from_now_on();
    let document = a_form("one-alert-after-another");
    let host = a_window_that_asks(&document);
    let alert_up = || {
        let host = host.borrow();
        host.script_dialogue.as_ref().map(|(_, up, _)| up.clone())
    };
    let mut number = 0_u64;
    let mut next = || {
        number = number.saturating_add(1);
        an_alert(&host, number);
    };
    for _ in 0..3 {
        next();
        alert_up().expect("it is put").close();
        idle();
    }
    next();
    assert!(alert_up().is_none(), "the person is asked first");
    click(
        &may_it_go_on().expect("the window asks"),
        viewer_host::restriction::GO_AHEAD,
    );
    idle();
    for _ in 0..3 {
        alert_up().expect("it goes on").close();
        idle();
        next();
    }
    let may_it = may_it_go_on().expect("the window asks again");
    a_link(&host);
    assert!(links_asked_about().is_empty(), "it waits for that answer");
    click(&may_it, viewer_host::restriction::DO_NOT);
    idle();
    assert!(alert_up().is_none() && links_asked_about().is_empty());
    for _ in 0..5 {
        next();
        assert!(alert_up().is_none());
    }
    a_link(&host);
    assert!(links_asked_about().is_empty(), "nobody did anything");

    press(&host, gtk4::gdk::Key::Home);
    next();
    assert!(alert_up().is_none(), "a script's stay stopped");
    a_link(&host);
    closes_the_link();
}

/// **A key held down is one act**: the key that answers "Do not" goes on repeating in the window under the
/// dialogue, and does not take the no back.
#[gtk4::test]
fn a_key_held_down_does_not_take_back_a_no() {
    let _later = Later::from_now_on();
    let document = a_form("a-key-held-down");
    let host = a_window_that_asks(&document);
    for _ in 0..3 {
        a_link(&host);
        closes_the_link();
    }
    a_link(&host);
    may_it_go_on().expect("the window asks").close();
    idle();
    super::pressed_at::comes_down(9);
    super::pressed_at::comes_down(9);
    press(&host, gtk4::gdk::Key::Home);
    a_link(&host);
    assert!(links_asked_about().is_empty(), "the no stands");
    super::pressed_at::goes_up(9);
    super::pressed_at::comes_down(9);
    press(&host, gtk4::gdk::Key::Home);
    super::pressed_at::goes_up(9);
    a_link(&host);
    closes_the_link();
}

/// **A field that loses the keyboard gives the document no more questions** (ADR 10654): each dialogue takes
/// the keyboard from the field that has it, and the control commits the field.
#[gtk4::test]
fn a_field_that_a_dialogue_leaves_does_not_begin_the_count_again() {
    let _later = Later::from_now_on();
    let document = a_form("alerts-over-a-field");
    let host = a_window_that_asks(&document);
    let left = || {
        host.borrow_mut().dispatch(Command::CommitField {
            field: pdf_model::view::QualifiedName::root("name"),
            by: viewer_core::Committing::Unstated,
        });
    };
    for _ in 0..3 {
        a_link(&host);
        left();
        closes_the_link();
    }
    a_link(&host);
    assert!(links_asked_about().is_empty(), "the person is asked first");
    left();
    click(
        &may_it_go_on().expect("the window asks"),
        viewer_host::restriction::DO_NOT,
    );
    idle();
    left();
    a_link(&host);
    assert!(links_asked_about().is_empty(), "nobody did anything");
}

/// **A click in the side panel and a command chosen are the person's acts**: an outline entry clicked again
/// and again puts its link's question each time.
#[gtk4::test]
fn a_click_in_the_side_panel_is_an_act() {
    let _later = Later::from_now_on();
    let document = a_form("outline-links");
    let host = a_window_that_asks(&document);
    let row = host.borrow().row_sink();
    // An entry of no object in this document: what is asked here is what the click counts for.
    let entry = viewer_host::panel::RowAction::Activate(ObjectId::new(999, 0));
    for _ in 0..5 {
        row(&entry);
        a_link(&host);
        assert!(may_it_go_on().is_none());
        closes_the_link();
    }
    let larger = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Zoom In")
        .expect("the table has it");
    for _ in 0..5 {
        host.borrow_mut().choose_command(larger);
        a_link(&host);
        assert!(may_it_go_on().is_none());
        closes_the_link();
    }
}
