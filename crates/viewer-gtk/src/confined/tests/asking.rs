//! A restriction's *ask* and a script's beep and console through the confined worker, put and said
//! as the in-process window puts and says them (ADRs 5445, 5446).

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::restriction::Operation;
use pdf_model::view::Sound;
use viewer_core::{
    Command, Committing, Edit, Event, QuestionNumber, RestrictionLevel, RestrictionPolicy,
};

use super::archiving::{button, put_up};
use super::filling::settled;
use super::{
    ConfinedWindow, a_window_confined, nothing_restricted, said, shown, turn_until, written,
};
use crate::confined::DOCUMENT;
use crate::worker_programs;

/// A one-page document whose `/Requirements` cost more than ISO 32000-2 §12.11.3's threshold of
/// 100 — a form `XObject` media clip at 60 and `Markup`'s modification at 55, both unmet — so §12.11.6
/// holds its processing at the reader's level.
const OVER_THE_THRESHOLD: &[u8] = b"%PDF-2.0\n\
     1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Requirements [\
     << /S /Multimedia /Penalty 60 >> << /S /Markup /Penalty 55 >>] >>\nendobj\n\
     2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
     3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n\
     trailer\n<< /Root 1 0 R /Size 4 >>\n";

/// A confined window on the witness, with §12.11.6's processing at *ask*, and the question it puts.
fn asked(name: &str) -> (Rc<RefCell<ConfinedWindow>>, gtk4::Window) {
    let mut confining = nothing_restricted();
    confining.restrictions = RestrictionPolicy::uniform(RestrictionLevel::Off)
        .with(Operation::Process, RestrictionLevel::Ask);
    let window = a_window_confined(&written(name, OVER_THE_THRESHOLD), None, confining);
    (window, put_up(viewer_host::Subject::Restricted.title()))
}

/// **A restriction's *ask* is the in-process window's question, and its `yes` opens the document**
/// (ADR 5446): the worker's viewer holds the processing and raises `Event::Asking`, the window puts
/// `viewer_host::asked`'s question, and the answer crosses as `Command::Answer`, after which the
/// page the worker had held reaches the screen.
#[gtk4::test]
fn a_restriction_s_question_is_put_and_its_yes_shows_the_page() {
    let (window, question) = asked("asking-yes");
    assert!(
        !shown(&window.borrow(), 0),
        "nothing shown before the answer"
    );
    button(&question, viewer_host::restriction::GO_AHEAD).emit_clicked();
    turn_until(&window, "showed the page the answer released", |window| {
        shown(window, 0)
    });
}

/// **Its `no` is said by name and forgets what was held** (ADR 5446): the in-process window's
/// sentence, because the viewer says nothing on a `no` (ADR 0814), and no page.
#[gtk4::test]
fn a_restriction_s_no_is_said_and_nothing_is_shown() {
    let (window, question) = asked("asking-no");
    button(&question, viewer_host::restriction::DO_NOT).emit_clicked();
    let declined = viewer_host::declined(Operation::Process);
    turn_until(&window, "said the decline", |window| {
        said(window, &declined)
    });
    settled(&window);
    assert!(!shown(&window.borrow(), 0), "nothing shown after a no");
}

/// **A yes about a file that has gone from the tab is said and carried out nowhere** (ADR 9837): the
/// question stands in a window of its own, so it outlives the file that raised it.
#[gtk4::test]
fn a_yes_about_a_file_that_was_replaced_is_said_and_answers_nothing() {
    let path = written("asking-replaced", OVER_THE_THRESHOLD);
    let window = a_window_confined(&path, None, nothing_restricted());
    turn_until(&window, "showed the page", |window| shown(window, 0));
    window.borrow_mut().ask_whether_to_proceed(
        DOCUMENT,
        Operation::Modify,
        &[],
        QuestionNumber::new(7),
    );
    let question = put_up(viewer_host::Subject::Restricted.title());
    window.borrow_mut().follow_the_file(&Event::Opened {
        document: DOCUMENT,
        pages: 1,
    });
    button(&question, viewer_host::restriction::GO_AHEAD).emit_clicked();
    turn_until(&window, "said whose question it was", |window| {
        said(window, viewer_host::asker::ASKER_GONE)
    });
}

/// A one-page form: `A`, a text field, and `Total`, whose §12.6.3 calculation script is
/// `calculation` and which §12.7.3's `/CO` names.
fn a_form_calculating(calculation: &str) -> Vec<u8> {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] /CO [5 0 R] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (A) /V (1) /Rect [10 10 210 40] \
         /DA (/Helv 10 Tf 0 g) >>"
            .to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Total) /V (0) /Rect [10 50 210 80] \
             /DA (/Helv 10 Tf 0 g) /AA << /C << /S /JavaScript /JS ({calculation}) >> >> >>"
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A confined window at `on` on a form whose calculation is `calculation`, with `A` typed and
/// committed through it: the window's name for the document, and what it said last once a script
/// had asked for something.
fn calculated(name: &str, calculation: &str) -> (String, Option<String>) {
    worker_programs::require(&worker_programs::SCRIPT);
    let mut confining = nothing_restricted();
    confining.reader.scripts = viewer_host::Scripts::On;
    let path = written(name, &a_form_calculating(calculation));
    let window = a_window_confined(&path, None, confining);
    settled(&window);
    // What the run asks for is the claim, not how soon it asks (ADR 8822).
    for command in super::form_scripts::unhurried() {
        window.borrow_mut().dispatch(command);
    }
    window.borrow_mut().dispatch(Command::Edit(Edit::SetField {
        field: "A".into(),
        value: pdf_model::view::Entered::Text("21".to_owned()),
    }));
    window.borrow_mut().dispatch(Command::CommitField {
        field: "A".into(),
        by: Committing::Enter,
    });
    turn_until(&window, "said what the script asked for", |window| {
        window
            .said
            .as_deref()
            .is_some_and(|said| said.starts_with("a script in"))
    });
    let window = window.borrow();
    (window.file.name().to_owned(), window.said.clone())
}

/// **A script's beep is sounded and said as in process** (ADR 5445): the run is the window's
/// runner's, the worker's viewer raises `Event::Beep` from its outcome, and the window sounds the
/// display's bell and says the in-process window's line for the reference's sound.
#[gtk4::test]
fn a_script_s_beep_through_the_worker_is_said_as_in_process() {
    let (name, said) = calculated("beep", "app.beep\\(2\\); event.value = '7';");
    assert_eq!(
        said,
        Some(viewer_host::plain::plain(&crate::host::beep(&name, Sound::Question)).into_owned())
    );
}

/// **A script's console request is said as in process** (ADR 5445): `console.show` through the
/// worker's viewer is `Event::Console`, and the window's console is its log, as the in-process
/// window's is (ADR 1771).
#[gtk4::test]
fn a_script_s_console_request_through_the_worker_is_said_as_in_process() {
    let (name, said) = calculated("console", "console.show\\(\\); event.value = '7';");
    let request = pdf_model::view::ConsoleRequest {
        command: pdf_model::view::ConsoleCommand::Show,
        at: 0,
    };
    assert_eq!(
        said,
        Some(
            viewer_host::plain::plain(&viewer_host::script_timers::console(&name, request))
                .into_owned()
        )
    );
}

/// The questions on the screen about a link.
fn links_asked_about() -> Vec<gtk4::Window> {
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
        .filter(|dialog| {
            dialog.title().as_deref() == Some(viewer_host::Subject::Link.title())
                && dialog.is_visible()
        })
        .collect()
}

/// **One question stands at a time** (review 3208's B09, ADR 9741). The worker sends two links in one
/// answer, as §12.6.2's `/Next` lets one press do: the first is asked about and the second waits, and
/// goes up, about itself, once the first is answered. Then it sends forty: one is up, sixteen wait,
/// and each of the rest is answered no, said, and opened nowhere.
#[gtk4::test]
fn a_second_question_waits_for_the_answer_to_the_first() {
    use viewer_host::question_queue::{BEHIND, MOST_WAITING, TOO_MANY};

    let mut confining = nothing_restricted();
    confining.links = viewer_host::Links::Ask;
    let path = written("two-links", &super::a_page_of_each_arm());
    let window = a_window_confined(&path, None, confining);
    turn_until(&window, "showed the page", |window| shown(window, 0));
    let says = |sentence: &str| {
        let sentence = super::shown_of_the_worker(sentence.to_owned());
        assert_eq!(window.borrow().said.as_deref(), Some(sentence.as_str()));
    };
    let link = |at: usize| Event::OpenUri {
        document: DOCUMENT,
        uri: format!("https://example.com/{at}"),
    };
    let declined = |at: usize| viewer_host::answered(&format!("https://example.com/{at}"), false);
    window.borrow_mut().event(link(1));
    window.borrow_mut().event(link(2));
    says(BEHIND);
    assert_eq!(links_asked_about().len(), 1);
    for at in [1, 2] {
        turn_until(&window, "asked about the link", |_| {
            links_asked_about().len() == 1
        });
        links_asked_about()[0].close();
        says(&declined(at));
    }
    let context = gtk4::glib::MainContext::default();
    while context.iteration(false) {}
    assert_eq!(links_asked_about().len(), 0);

    for at in 0..40 {
        window.borrow_mut().event(link(at));
    }
    says(TOO_MANY);
    let mut answered = 0_usize;
    loop {
        // After a few in a row the window asks whether the document may go on.
        if let Some(may_it) = titled(viewer_host::question_queue::IN_A_ROW_TITLE) {
            assert_eq!(links_asked_about().len(), 0);
            button(&may_it, viewer_host::restriction::GO_AHEAD).emit_clicked();
            idle();
        }
        let asked = links_asked_about();
        let Some(dialog) = asked.first() else {
            break;
        };
        assert_eq!(asked.len(), 1);
        dialog.close();
        answered = answered.saturating_add(1);
        while context.iteration(false) {}
    }
    assert_eq!(answered, MOST_WAITING.saturating_add(1));
}

/// A window that asks about links, on the screen, with nothing out to its worker.
fn a_window_that_asks(name: &str) -> Rc<RefCell<ConfinedWindow>> {
    let mut confining = nothing_restricted();
    confining.links = viewer_host::Links::Ask;
    let path = written(name, &super::a_page_of_each_arm());
    let window = a_window_confined(&path, None, confining);
    turn_until(&window, "showed the page", |window| shown(window, 0));
    settled(&window);
    window
}

/// The link's question, raised by the worker.
fn a_link() -> Event {
    Event::OpenUri {
        document: DOCUMENT,
        uri: "https://example.com/".to_owned(),
    }
}

/// A script's alert, raised by the worker as its question `number`.
fn an_alert(number: u64) -> Event {
    Event::ScriptAsking {
        document: DOCUMENT,
        question: viewer_core::ScriptQuestion::Alert {
            message: "Go on?".to_owned(),
            icon: viewer_core::AlertIcon::Question,
            buttons: viewer_core::AlertButtons::YesNo,
            title: None,
        },
        number: QuestionNumber::new(number),
    }
}

/// What GTK has to do is done.
fn idle() {
    let context = gtk4::glib::MainContext::default();
    while context.iteration(false) {}
}

/// **A script's dialogue and the password prompt wait with the questions** (review 3400's C02, ADR
/// 10445): over the question of a link the worker raises a script's alert and asks for a password,
/// and neither stands over it. Each goes up as the one before it is answered, and a second alert or
/// a second password while the first is owed is answered and said.
#[gtk4::test]
fn a_script_and_a_password_wait_behind_a_question() {
    let window = a_window_that_asks("one-dialogue");
    let says = |sentence: &str| {
        let sentence = super::shown_of_the_worker(sentence.to_owned());
        assert_eq!(window.borrow().said.as_deref(), Some(sentence.as_str()));
    };
    let up = || {
        let window = window.borrow();
        (window.script_dialogue.is_some(), window.prompt.is_some())
    };
    window.borrow_mut().event(a_link());
    window.borrow_mut().event(an_alert(1));
    window
        .borrow_mut()
        .event(Event::PasswordRequired { document: DOCUMENT });
    assert_eq!(links_asked_about().len(), 1);
    assert_eq!(up(), (false, false), "nothing stands over the link's");
    window.borrow_mut().event(an_alert(2));
    says(viewer_host::question_queue::ALREADY_ASKED);
    window
        .borrow_mut()
        .event(Event::PasswordRequired { document: DOCUMENT });
    says(viewer_host::password::ALREADY_ASKED);

    links_asked_about()[0].close();
    idle();
    assert_eq!(up(), (true, false), "the script's is next");
    let alert = window.borrow().script_dialogue.clone().expect("it is up").0;
    alert.close();
    idle();
    assert_eq!(up(), (false, true), "and the prompt last");
    let prompt = window.borrow().prompt.clone().expect("it is up");
    prompt.close();
    idle();
    assert_eq!(up(), (false, false));
    says(viewer_host::password::CANCELLED);
}

/// **A dialogue that is withdrawn makes way for the next, and one that waits is withdrawn unseen**:
/// a script's question whose runner took it back, on the screen and behind another.
#[gtk4::test]
fn a_withdrawn_dialogue_makes_way() {
    let window = a_window_that_asks("withdrawn-dialogue");
    let withdrawn = || Event::ScriptQuestionWithdrawn { document: DOCUMENT };
    window.borrow_mut().event(an_alert(1));
    assert!(window.borrow().script_dialogue.is_some());
    window.borrow_mut().event(a_link());
    assert_eq!(links_asked_about().len(), 0, "the alert stands");
    window.borrow_mut().event(withdrawn());
    idle();
    assert_eq!(links_asked_about().len(), 1);

    window.borrow_mut().event(an_alert(2));
    window.borrow_mut().event(withdrawn());
    links_asked_about()[0].close();
    idle();
    assert!(window.borrow().script_dialogue.is_none());
    window.borrow_mut().event(a_link());
    assert_eq!(links_asked_about().len(), 1, "nothing is left standing");
    links_asked_about()[0].close();
    idle();
}

/// The label of `within` that holds `words`, wherever it stands.
fn says_somewhere(within: &impl IsA<gtk4::Widget>, words: &str) -> bool {
    if let Some(label) = within.dynamic_cast_ref::<gtk4::Label>()
        && label.text().contains(words)
    {
        return true;
    }
    let mut child = within.first_child();
    while let Some(widget) = child {
        if says_somewhere(&widget, words) {
            return true;
        }
        child = widget.next_sibling();
    }
    false
}

/// **A question of any length is put** (finding 3404-C01): its middle is left out, and it says so. An
/// address names its host first, which no length hides (finding 3404-C05).
#[gtk4::test]
fn a_question_too_long_to_read_is_put_and_says_what_is_left_out() {
    let window = a_window_that_asks("long-question");
    window.borrow_mut().event(Event::OpenUri {
        document: DOCUMENT,
        uri: format!(
            "https://www.bank.example:{}@evil.example/",
            "a".repeat(100_000)
        ),
    });
    let asked = links_asked_about();
    assert_eq!(asked.len(), 1);
    assert!(says_somewhere(&asked[0], "\u{2068}evil.example\u{2069}"));
    assert!(says_somewhere(&asked[0], "are left out here"));
    asked[0].close();
    idle();
}

/// **A print that leaves out much is asked about** (finding 3404-C01): four hundred marks are a line in
/// the question and four hundred in the list under it, and the yes lets the job through.
#[gtk4::test]
fn a_print_with_many_losses_is_asked_about() {
    let window = a_window_that_asks("many-losses");
    let losses = (0..400)
        .map(|at| viewer_host::printing::Loss {
            page: at,
            sentence: format!(
                "page {}: an annotation (object {at}) was not drawn: it states no appearance this \
                 program draws",
                at.saturating_add(1)
            ),
        })
        .collect();
    window.borrow_mut().confining.print_losses = viewer_host::printing::PrintLosses::Ask;
    window.borrow_mut().print_counted(losses);
    let question = put_up(viewer_host::printing::PRINT_LOSSES_TITLE);
    assert!(says_somewhere(&question, "400 times on pages 1–400"));
    assert!(says_somewhere(&question, "(object 399)"));
    question.close();
    idle();
}

/// The one dialogue titled `title`, if one is on the screen.
fn titled(title: &str) -> Option<gtk4::Window> {
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
        .find(|dialog| dialog.title().as_deref() == Some(title) && dialog.is_visible())
}

/// **A document that meets each answer with its next alert is asked about** (finding 3404-C04). A script's
/// alert passes at `off`, and is modal over every tab. After three in a row the window asks whether the
/// document may go on, and after a no puts no more of them, whatever the person does in the document; a
/// question that comes after such an act is put.
#[gtk4::test]
fn a_document_that_keeps_asking_does_not_hold_the_window() {
    let window = a_window_that_asks("one-alert-after-another");
    let alert_up = || window.borrow().script_dialogue.clone();
    let mut number = 0_u64;
    let mut next = || {
        number = number.saturating_add(1);
        window.borrow_mut().event(an_alert(number));
    };
    for _ in 0..3 {
        next();
        alert_up().expect("it is put").0.close();
        idle();
    }
    next();
    assert!(alert_up().is_none(), "the person is asked first");
    let may_it = titled("This document keeps asking").expect("the window asks");
    button(&may_it, viewer_host::restriction::GO_AHEAD).emit_clicked();
    idle();
    for _ in 0..3 {
        alert_up().expect("it goes on").0.close();
        idle();
        next();
    }
    let may_it = titled("This document keeps asking").expect("the window asks again");
    // One the script takes back meanwhile is not put.
    window.borrow_mut().event(a_link());
    button(&may_it, viewer_host::restriction::DO_NOT).emit_clicked();
    idle();
    assert!(alert_up().is_none() && links_asked_about().is_empty());
    for _ in 0..5 {
        next();
        assert!(alert_up().is_none());
    }
    window.borrow_mut().event(a_link());
    assert!(links_asked_about().is_empty(), "nobody did anything");

    window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::Home, gtk4::gdk::ModifierType::empty());
    next();
    assert!(alert_up().is_none(), "a script's stay stopped");
    window.borrow_mut().event(a_link());
    assert_eq!(links_asked_about().len(), 1, "it may be about the key");
    links_asked_about()[0].close();
    idle();
}

/// **A key held down is one act** (finding 3442-C07). The key that answers "Do not" to the document's
/// questions goes on repeating in the window under the dialogue, and does not take the no back.
#[gtk4::test]
fn a_key_held_down_does_not_take_back_a_no() {
    let window = a_window_that_asks("a-key-held-down");
    for _ in 0..3 {
        window.borrow_mut().event(a_link());
        links_asked_about()[0].close();
        idle();
    }
    window.borrow_mut().event(a_link());
    titled(viewer_host::question_queue::IN_A_ROW_TITLE)
        .expect("the window asks")
        .close();
    idle();
    crate::host::pressed_at::comes_down(9);
    crate::host::pressed_at::comes_down(9);
    let press = |window: &Rc<RefCell<ConfinedWindow>>| {
        window
            .borrow_mut()
            .pressed(gtk4::gdk::Key::Home, gtk4::gdk::ModifierType::empty());
    };
    press(&window);
    window.borrow_mut().event(a_link());
    assert!(links_asked_about().is_empty(), "the no stands");
    crate::host::pressed_at::goes_up(9);
    crate::host::pressed_at::comes_down(9);
    press(&window);
    crate::host::pressed_at::goes_up(9);
    window.borrow_mut().event(a_link());
    assert_eq!(links_asked_about().len(), 1, "another press is an act");
    links_asked_about()[0].close();
    idle();
}

/// **A field that loses the keyboard gives the document no more questions** (finding 3423-C01). Each
/// dialogue takes the keyboard from the field that has it, and the control commits the field: the fourth
/// alert is preceded by the window's question all the same, and a no to it stands.
#[gtk4::test]
fn a_field_that_a_dialogue_leaves_does_not_begin_the_count_again() {
    let mut confining = nothing_restricted();
    confining.links = viewer_host::Links::Ask;
    let path = written("alerts-over-a-field", &a_form_calculating("1"));
    let window = a_window_confined(&path, None, confining);
    turn_until(&window, "showed the page", |window| shown(window, 0));
    settled(&window);
    // What the control says as the keyboard leaves it, which a display without a window manager does not
    // take from it more than once.
    let left = || {
        window
            .borrow_mut()
            .field_changed(crate::controls::FieldChange::Commit {
                field: "A".into(),
                enter: false,
            });
    };
    let alert_up = || window.borrow().script_dialogue.clone();
    for number in 1..=3 {
        window.borrow_mut().event(an_alert(number));
        left();
        alert_up().expect("it is put").0.close();
        idle();
    }
    window.borrow_mut().event(an_alert(4));
    assert!(alert_up().is_none(), "the person is asked first");
    let may_it = titled(viewer_host::question_queue::IN_A_ROW_TITLE).expect("the window asks");
    left();
    button(&may_it, viewer_host::restriction::DO_NOT).emit_clicked();
    idle();
    left();
    window.borrow_mut().event(a_link());
    assert!(links_asked_about().is_empty(), "nobody did anything");
    settled(&window);
}

/// **A click in the side panel is the person's act** (finding 3423-C05): an outline entry clicked again and
/// again puts its link's question each time, also after a no to the document's questions.
#[gtk4::test]
fn a_click_in_the_side_panel_is_an_act() {
    let window = a_window_that_asks("outline-links");
    let row = window.borrow().row_sink();
    // An entry of no object in this document: what is asked here is what the click counts for.
    let entry = viewer_host::panel::RowAction::Activate(pdf_syntax::ObjectId {
        number: 999,
        generation: 0,
    });
    for _ in 0..5 {
        row(&entry);
        window.borrow_mut().event(a_link());
        assert!(titled(viewer_host::question_queue::IN_A_ROW_TITLE).is_none());
        assert_eq!(links_asked_about().len(), 1);
        links_asked_about()[0].close();
        idle();
    }
    settled(&window);
}

/// **Enter twice** (finding 3404-C02): the second search is begun before the first has answered, and each is
/// heard. The first finds its word on this page, and the second has pages to read, which the window asks for.
#[gtk4::test]
fn a_search_begun_twice_goes_on() {
    use viewer_core::{Find, FindDirection};
    let window = a_window_that_asks("search-twice");
    let start = || {
        Command::Find(Find::Start {
            needle: "word".to_owned(),
            direction: FindDirection::Forward,
        })
    };
    window.borrow_mut().steps.sent(&[start(), start()]);
    for remaining in [0, 4] {
        window.borrow_mut().event(Event::Searched {
            document: DOCUMENT,
            found: None,
            remaining,
            wrapped: false,
        });
    }
    let said =
        crate::confined::of_the_worker(viewer_host::finding::searched("word", None, 4, false));
    assert_eq!(window.borrow().said.as_deref(), Some(said.as_str()));
    window.borrow_mut().search_on();
    settled(&window);
    assert!(!window.borrow().steps.runs(), "the worker has no such plan");
}

/// **A step of a search nobody began makes the window send nothing** (review 3400's C08).
#[gtk4::test]
fn a_search_nobody_began_is_not_gone_on_with() {
    let window = a_window_that_asks("unasked-search");
    window.borrow_mut().event(Event::Searched {
        document: DOCUMENT,
        found: None,
        remaining: 1,
        wrapped: false,
    });
    window.borrow_mut().search_on();
    let window = window.borrow();
    assert!(window.held.is_empty());
    assert!(window.worker.as_ref().is_some_and(|worker| !worker.busy));
}
