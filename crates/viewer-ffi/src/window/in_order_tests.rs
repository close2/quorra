//! A box turned and a key on it while a page is read start from what the box says once everything
//! before them is done (ADR 10192), and reach the box they were meant for or none (ADR 10262).
//!
//! `Window::holding` keeps a read out until something takes it in, as in `turn_tests`. The two ways a
//! caller turns a box are here: the control it placed over it, and a key on the page.

use super::Window;
use pdf_model::form::Control;
use pdf_model::viewer_preferences::PageLayout;
use pdf_syntax::ObjectId;
use std::fmt::Write as _;
use viewer_core::{Answer, Command, FocusMove, PageTarget, Query, Zoom};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::{Key, Modifiers};

/// Six pages of 400 by 400, a check box on the first, on under the name `Yes`, and a text field `t`.
fn document(path: &std::path::Path) {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /DA (/Helv 12 Tf 0 g) /Fields [3 0 R 11 0 R] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] /Count 6 >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (b) /V /Off /AS /Off /Rect [20 20 60 60] \
         /AP << /N << /Yes 4 0 R /Off 4 0 R >> >> >>"
            .to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [3 0 R 11 0 R] >>"
            .to_owned(),
    ];
    for _ in 0..5 {
        objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>".to_owned());
    }
    objects.push(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (t) /V (old) /Rect [80 20 280 60] >>"
            .to_owned(),
    );
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 12\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 12 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    std::fs::write(path, pdf).expect("fixture");
}

/// A window on the form, its pages in one column, the box with the focus.
fn window(name: &str) -> Window {
    let path = std::env::temp_dir().join(format!("quorra-{name}-{}.pdf", std::process::id()));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    std::fs::remove_file(path).expect("the form is removed");
    window.resize(400, 400, 1.0).expect("resize");
    window.dispatch(Command::Layout(PageLayout::OneColumn));
    window.dispatch(Command::Zoom {
        zoom: Zoom::Scale(1.0),
        at: None,
    });
    window.dispatch(Command::Focused(FocusMove::Next));
    window
}

/// The view moved by `dy` until a page's read is out, and something that may change the document
/// behind it.
pub(super) fn something_waits(window: &mut Window, dy: f32) {
    window.holding = true;
    for _ in 0..40 {
        if window.state.turning.is_some() {
            break;
        }
        window.dispatch(Command::Scroll { dx: 0.0, dy });
    }
    assert!(window.state.turning.is_some(), "the control: a read is out");
    window.dispatch(Command::Activate(ObjectId::new(5, 0)));
    assert_eq!(window.state.behind_the_turn.len(), 1, "and this waits");
}

impl Window {
    /// Every read that something waits behind has ended and is taken in, as the caller's ticks do it.
    pub(super) fn reads_end(&mut self) {
        while self.state.turning.is_some() && !self.state.behind_the_turn.is_empty() {
            let mut queue = std::collections::VecDeque::new();
            self.land_the_turn(&mut queue);
            self.drain(queue);
        }
    }
}

/// Which fields the caller is told are waiting for a change of theirs.
fn marked(window: &Window) -> Vec<bool> {
    let form = window.form().expect("a form is open");
    (0..form.len())
        .map(|field| {
            let (_, flags) = form.control(field).expect("a field");
            flags & crate::form::FLAG_CHANGE_WAITS != 0
        })
        .collect()
}

/// Whether the box is on.
fn is_on(window: &Window) -> bool {
    let Answer::Fields(fields) = window.state.viewer.query(Query::Fields) else {
        panic!("a form is open");
    };
    let field = fields.first().expect("page one's box");
    matches!(field.control, Control::CheckBox { on: true, .. })
}

#[test]
fn a_box_is_turned_after_what_waits() {
    let mut window = window("box");
    something_waits(&mut window, 20.0);
    window.toggle_field(3, 0, true).expect("the box is there");
    assert!(!is_on(&window), "the window did not stand still for it");
    assert_eq!(marked(&window), [true, false], "and says that it waits");
    window.reads_end();
    assert!(window.state.behind_the_turn.is_empty());
    assert!(is_on(&window), "the caller's control and the field agree");
}

#[test]
fn two_keys_on_a_box_leave_it_as_it_was() {
    let mut once = window("keys");
    let space = |window: &mut Window| {
        window.press(Key::Space, Modifiers::default());
    };
    something_waits(&mut once, 20.0);
    space(&mut once);
    assert!(once.state.turning.is_some(), "the read is still out");
    once.reads_end();
    assert!(is_on(&once), "the first turns it on");
    let mut twice = window("keys-twice");
    something_waits(&mut twice, 20.0);
    space(&mut twice);
    space(&mut twice);
    twice.reads_end();
    assert!(!is_on(&twice), "and the second, behind the same read, off");
}

/// **A press never holds the window, and is done or said not to have been, never both** (ADR 10734): the
/// read stays out, the window goes on, and after [`viewer_host::in_order::KEPT_FOR`] what was pressed is
/// given up with the page named. The page that comes then finds nothing to do.
#[test]
fn a_press_that_waits_too_long_is_given_up_and_never_done() {
    let mut window = window("given-up");
    something_waits(&mut window, 20.0);
    let pressed = std::time::Instant::now();
    window.press(Key::Space, Modifiers::default());
    window.press(Key::S, Modifiers::default());
    assert_eq!(window.status(), viewer_host::in_order::KEYBOARD_NOT_SETTLED);
    let page = window.state.turning.as_ref().expect("a read is out").page();
    let said = viewer_host::in_order::given_up(Some(page));
    window.give_up_the_presses();
    assert_ne!(window.status(), said, "not before its time");
    assert_eq!(window.state.behind_the_turn.len(), 2);
    assert!(pressed.elapsed() < viewer_host::in_order::KEPT_FOR);
    std::thread::sleep(viewer_host::in_order::KEPT_FOR);
    window.give_up_the_presses();
    assert_eq!(window.status(), said);
    assert!(window.state.turning.is_some(), "and the read goes on");
    window.reads_end();
    back_on_page_one(&mut window);
    assert!(!is_on(&window), "what was said not to be done is not done");
    window.press(Key::Space, Modifiers::default());
    assert!(is_on(&window), "the control: pressed again it is");
}

/// A click on the caller's control over a box is a press as well.
#[test]
fn a_box_clicked_that_waits_too_long_is_given_up() {
    let mut window = window("click-given-up");
    something_waits(&mut window, 20.0);
    window.toggle_field(3, 0, true).expect("the box is there");
    let _ = window.take_owed();
    std::thread::sleep(viewer_host::in_order::KEPT_FOR);
    window.give_up_the_presses();
    assert_eq!(marked(&window), [false, false], "it waits no more");
    let owed = window.take_owed();
    assert!(
        (0..owed.len()).any(|at| owed.kind(at) == Some(super::OwedKind::Controls)),
        "the caller's tick is read again, and is off"
    );
    window.reads_end();
    assert!(!is_on(&window));
}

/// The page turned first takes the box away from under the key, which then turns nothing and scrolls
/// nothing: it is said.
#[test]
fn a_key_on_a_box_that_a_turn_takes_away_is_said() {
    let mut window = window("gone");
    something_waits(&mut window, 20.0);
    window.dispatch(Command::GoTo(PageTarget::Last));
    window.press(Key::Space, Modifiers::default());
    window.reads_end();
    assert!(
        window
            .status()
            .contains(viewer_host::in_order::NOT_THERE_ANY_MORE),
        "{}",
        window.status()
    );
    let Answer::Page { index, .. } = window.state.viewer.query(Query::CurrentPage) else {
        panic!("a document is open");
    };
    assert_eq!(index, 5, "the turn was made and the key did not move on");
    window.dispatch(Command::GoTo(PageTarget::First));
    window.holding = false;
    while window.interval().is_some() {
        window.tick();
    }
    assert!(!is_on(&window), "and the box is as it was");
}

/// The view back on page one and nothing out.
fn back_on_page_one(window: &mut Window) {
    window.dispatch(Command::GoTo(PageTarget::First));
    window.holding = false;
    while window.interval().is_some() {
        window.tick();
    }
}

/// Whether the window's last word is that what was meant has gone.
fn is_said(window: &Window) -> bool {
    window
        .status()
        .contains(viewer_host::in_order::NOT_THERE_ANY_MORE)
}

/// The same through the control the caller placed over the box: its page goes first.
#[test]
fn a_click_on_a_control_that_a_turn_takes_away_is_said() {
    let mut window = window("control");
    something_waits(&mut window, 20.0);
    window.dispatch(Command::GoTo(PageTarget::Last));
    window
        .toggle_field(3, 0, true)
        .expect("the box is shown yet");
    window.reads_end();
    assert!(is_said(&window), "{}", window.status());
    back_on_page_one(&mut window);
    assert!(!is_on(&window), "and the box is as it was");
}

/// A click that waits itself, because the read that is out moves the view: the page it leaves takes the
/// box with it, and the click is asked about when its turn comes.
#[test]
fn a_click_that_waits_is_asked_about_when_its_turn_comes() {
    let mut window = window("late");
    window.holding = true;
    something_waits(&mut window, 20.0);
    window.state.behind_the_turn.clear();
    let widget = ObjectId::new(3, 0);
    let turn = viewer_host::form::turned(
        widget,
        "b".into(),
        viewer_core::Entered::Text("Yes".to_owned()),
        None,
    );
    let front = window.state.documents.focused();
    for command in [Command::GoTo(PageTarget::Last), turn] {
        let waiting = viewer_host::in_order::Behind::new(command, &window.state.viewer, front);
        window.state.behind_the_turn.push_back(waiting);
    }
    window.reads_end();
    assert!(is_said(&window), "{}", window.status());
    back_on_page_one(&mut window);
    assert!(!is_on(&window));
}

/// A tab chosen while a page is read is in front in the window at once and in the viewer after the read:
/// until then the controls on the screen are the other document's, a copy with the same names here, and
/// what is done to them reaches neither (ADR 10262).
#[test]
fn a_control_of_the_tab_that_was_left_changes_neither_document() {
    let mut window = window("left");
    let copy = std::env::temp_dir().join(format!("quorra-copy-{}.pdf", std::process::id()));
    document(&copy);
    window.open_beside(&copy);
    std::fs::remove_file(copy).expect("the copy is removed");
    window
        .choose_document(0)
        .expect("the first is brought back");
    let _ = window.take_owed();
    something_waits(&mut window, 20.0);
    let text = |window: &Window| {
        let form = window.form().expect("a form is open");
        form.value(1).expect("the text field").to_owned()
    };

    window.choose_document(1).expect("the copy is chosen");
    assert!(window.state.waits_for_its_document());
    assert!(!is_said(&window));
    window
        .set_field_text("t", "typed".to_owned())
        .expect("shown");
    assert!(is_said(&window), "{}", window.status());
    window.toggle_field(3, 0, true).expect("shown");
    window.reads_end();
    assert!(!window.state.waits_for_its_document());
    assert_eq!((text(&window).as_str(), is_on(&window)), ("old", false));
    window.choose_document(0).expect("and the first again");
    window.reads_end();
    assert_eq!((text(&window).as_str(), is_on(&window)), ("old", false));
}

/// A caller that writes the fields' values into controls of its own is told which of them are from
/// before what the person did last, and when to read them again (ADR 10263).
#[test]
fn a_field_whose_change_waits_says_so() {
    let mut window = window("marked");
    let told = |window: &mut Window| -> Option<Vec<bool>> {
        let owed = window.take_owed();
        let at = (0..owed.len()).find(|at| owed.kind(*at) == Some(super::OwedKind::Controls))?;
        Some(
            (0..2)
                .map(|control| owed.control_remade(at, control).expect("two controls"))
                .collect(),
        )
    };
    something_waits(&mut window, 20.0);
    assert_eq!(marked(&window), [false, false]);
    let _ = window.take_owed();
    window.set_field_text("t", "s".to_owned()).expect("shown");
    assert_eq!(marked(&window), [false, true]);
    assert_eq!(told(&mut window), None, "nothing to read yet");
    window.reads_end();
    assert_eq!(marked(&window), [false, false]);
    assert_eq!(
        told(&mut window),
        Some(vec![false, false]),
        "read again, and none made again"
    );
    let form = window.form().expect("a form is open");
    assert_eq!(form.value(1), Ok("s"));
}

/// **A search goes on while every read meets a change** (ADR 10192): the read after the one taken in is
/// put off for a step of it, and handed out by that step.
#[test]
fn a_search_has_its_step_between_two_reads() {
    let mut window = window("search");
    window.find("nowhere", false);
    assert!(window.state.showing.search.runs());
    something_waits(&mut window, 20.0);
    window.state.behind_the_turn.clear();
    window.dispatch(Command::Separations(true));
    let mut queue = std::collections::VecDeque::new();
    window.land_the_turn(&mut queue);
    window.drain(queue);
    assert!(window.state.turning.is_none() && window.state.viewer.puts_off_a_read());
    assert!(
        window.interval().is_some(),
        "the window comes back for both"
    );
    let step = window.state.search_step().expect("a step is due");
    window.dispatch(step);
    assert!(window.state.turning.is_some(), "the read goes out after it");
}

/// Two tabs on copies of the form, the first in front with a read out and something waiting behind it.
fn two_tabs(name: &str) -> Window {
    let mut window = window(name);
    let copy = std::env::temp_dir().join(format!("quorra-{name}-copy-{}.pdf", std::process::id()));
    document(&copy);
    window.open_beside(&copy);
    std::fs::remove_file(copy).expect("the copy is removed");
    window
        .choose_document(0)
        .expect("the first is brought back");
    let _ = window.take_owed();
    something_waits(&mut window, 20.0);
    window
}

/// **What a drain has in hand still waits** (ADR 10349): while the command before it is carried out, the
/// tab that was chosen is not in the viewer's front yet, and a drain begun inside that one builds no
/// panel out of the other document's answers.
#[test]
fn a_command_in_the_hands_of_a_drain_still_waits() {
    let mut window = two_tabs("in-hand");
    window.choose_document(1).expect("the copy is chosen");
    let state = &mut window.state;
    state.turning = None;
    state.due.append(&mut state.behind_the_turn);
    let mut held = std::collections::VecDeque::new();
    let first = window.next_command(&mut std::collections::VecDeque::new(), &mut held);
    assert!(matches!(first, Some(Command::Activate(_))), "{first:?}");
    assert!(!held.is_empty(), "the control: the drain holds the rest");
    assert!(window.state.waits_for_its_document());
    assert_eq!(window.state.take_the_panels_owed(), []);
    let mut focused = false;
    while let Some(command) = window.next_command(&mut std::collections::VecDeque::new(), &mut held)
    {
        focused |= matches!(command, Command::Focus(_));
        window.dispatch(command);
    }
    assert!(focused, "the change of tab was among them");
    assert!(!window.state.waits_for_its_document());
}

/// **What waits twice keeps what it was given for** (ADR 10349). A file is attached to the first tab,
/// the second is chosen, and another is attached there. The turn before them puts a second read out,
/// behind which all three wait again: each file is still for the tab that was in front when it was given.
#[test]
fn files_that_wait_for_a_second_read_go_to_the_tabs_they_were_given_for() {
    let mut window = two_tabs("second-read");
    window.dispatch(Command::GoTo(PageTarget::Last));
    window.dispatch(Command::Activate(ObjectId::new(5, 0)));
    let filed = std::env::temp_dir().join(format!("quorra-second-{}.txt", std::process::id()));
    std::fs::write(&filed, b"for each tab\n").expect("the test's file writes");
    window.attach_chosen(&filed, false);
    window.choose_document(1).expect("the copy is chosen");
    window.attach_chosen(&filed, false);
    std::fs::remove_file(filed).expect("the test's file is removed");
    let attached = |window: &Window| {
        viewer_host::attaching::detachable(&window.state.viewer)
            .expect("a viewer in this process knows")
            .len()
    };

    let mut queue = std::collections::VecDeque::new();
    window.land_the_turn(&mut queue);
    window.drain(queue);
    assert!(
        window.state.turning.is_some() && window.state.behind_the_turn.len() > 1,
        "the control: the turn put a second read out, and the rest waits again"
    );
    assert_eq!(
        attached(&window),
        0,
        "the control: the files are among them"
    );

    window.reads_end();
    assert!(!is_said(&window), "{}", window.status());
    assert_eq!(attached(&window), 1, "the copy has its own");
    window
        .choose_document(0)
        .expect("the first is brought back");
    window.reads_end();
    assert_eq!(attached(&window), 1, "and the first its own");
}

/// The document whose tab is in front, and the one the viewer answers about.
fn fronts(window: &Window) -> [Option<viewer_core::DocumentId>; 2] {
    [
        Some(window.state.documents.focused()),
        window.state.viewer.in_front().map(|front| front.document()),
    ]
}

/// **The tab that is selected is the document that is shown** (ADR 10372; review 3359's C01). While a read
/// is out in the first tab a third file is opened, in front or behind, and then the second tab is
/// chosen: its `Command::Focus` waits after the open. The open brought the window to the third, or back to
/// the first, and the change of tab the viewer to the second.
#[test]
fn a_tab_chosen_after_an_open_that_waits_is_the_one_in_front() {
    for behind in [false, true] {
        let mut window = two_tabs(&format!("open-choose-{behind}"));
        let second = window.state.documents.id_at(1);
        let third =
            std::env::temp_dir().join(format!("quorra-third-{behind}-{}.pdf", std::process::id()));
        document(&third);
        window
            .state
            .arrivals
            .wait(viewer_host::Named::file(third.clone()), behind);
        window.later_open_the_next();
        window.tick();
        window.choose_document(1).expect("the second is chosen");
        window.reads_end();
        std::fs::remove_file(third).expect("the third is removed");
        assert_eq!(window.state.documents.len(), 3, "the control: it opened");
        assert_eq!(fronts(&window), [second, second], "behind: {behind}");
        assert!(!window.state.waits_for_its_document());
    }
}

/// The other order: the second tab is chosen, and then the third is opened. The last thing asked for is
/// what is read; and one opened behind gives the front back to the tab chosen and not to the document the
/// viewer had in front as it opened.
#[test]
fn an_open_after_a_tab_chosen_that_waits_leaves_one_front() {
    for behind in [false, true] {
        let mut window = two_tabs(&format!("choose-open-{behind}"));
        let second = window.state.documents.id_at(1);
        window.choose_document(1).expect("the second is chosen");
        let third =
            std::env::temp_dir().join(format!("quorra-last-{behind}-{}.pdf", std::process::id()));
        document(&third);
        window
            .state
            .arrivals
            .wait(viewer_host::Named::file(third.clone()), behind);
        window.later_open_the_next();
        window.tick();
        window.reads_end();
        std::fs::remove_file(third).expect("the third is removed");
        assert_eq!(window.state.documents.len(), 3, "the control: it opened");
        let expected = if behind {
            second
        } else {
            window.state.documents.id_at(2)
        };
        assert_eq!(fronts(&window), [expected, expected], "behind: {behind}");
    }
}

/// **A file that opens in the tab behind is not taken in as the front tab's** (review 3359's C02). Another
/// file is asked for in the first tab, which waits behind the read, and the second is chosen. The layout,
/// the levels and what is held there stay the second's, and the first is shown as opened behind.
#[test]
fn a_file_opened_in_the_tab_behind_changes_nothing_of_the_front() {
    let mut window = two_tabs("replaced-behind");
    let first = window.state.documents.focused();
    let second = window.state.documents.id_at(1);
    let other = std::env::temp_dir().join(format!("quorra-other-{}.pdf", std::process::id()));
    document(&other);
    window.dispatch(Command::Open {
        id: first,
        bytes: std::fs::read(&other).expect("written").into(),
        password: None,
        fragment: None,
    });
    std::fs::remove_file(other).expect("the other is removed");
    window.choose_document(1).expect("the second is chosen");
    window.state.showing.layout = PageLayout::TwoColumnLeft;
    window.state.showing.signed_shown = 7;
    let departures = viewer_core::RestrictionOverride::NONE.with(
        pdf_model::restriction::Operation::Print,
        Some(viewer_core::RestrictionLevel::Warn),
    );
    window.state.restrictions.depart(departures);
    window.reads_end();
    assert_eq!(fronts(&window), [second, second]);
    let showing = &window.state.showing;
    assert_eq!(showing.layout, PageLayout::TwoColumnLeft);
    assert_eq!(showing.signed_shown, 7);
    assert_eq!(window.state.restrictions.document(), departures);
    let behind = window.state.documents.parked_mut(first).expect("the first");
    assert_eq!(behind.signed_shown, 0);
    assert!(behind.catalog_due, "it is taken in as its tab is chosen");
}

/// **A print that waited prints its own document, and the tab chosen since comes after it** (ADR 10375;
/// review 3359's C03). Control+P waits behind the read, then the second tab is chosen. The job is the first
/// document's, whose tab is in front while it stands; the second is in front once it is over.
#[test]
fn a_tab_chosen_after_a_print_that_waits_comes_to_the_front_after_the_job() {
    let mut window = two_tabs("print-choose");
    let first = Some(window.state.documents.focused());
    let second = window.state.documents.id_at(1);
    let _ = window.press(Key::P, Modifiers::CTRL);
    assert_eq!(window.state.printing, None, "the control: it waits");
    window.choose_document(1).expect("the second is chosen");
    window.reads_end();
    assert_eq!(window.state.printing, first);
    assert_eq!(fronts(&window), [first, first]);
    window.print_finish().expect("the job is over");
    window.reads_end();
    assert_eq!(fronts(&window), [second, second]);
}

/// **What a print job holds back waits as well** (review 3419's C04): the words typed into a note and the
/// change to a field are not in the viewer's answers while the job stands, so neither control is written
/// over by them.
#[test]
fn a_change_held_behind_a_print_job_waits() {
    let mut window = window("behind-a-print");
    let note = ObjectId::new(5, 0);
    something_waits(&mut window, 20.0);
    window.dispatch(Command::Edit(viewer_core::Edit::SetNoteText {
        annotation: note,
        text: "typed".to_owned(),
    }));
    window.dispatch(Command::Edit(viewer_core::Edit::SetField {
        field: pdf_model::view::QualifiedName::root("t"),
        value: pdf_model::view::Entered::Text("typed".to_owned()),
    }));
    let waits = |window: &Window| (window.state.note_waits(note), marked(window));
    assert_eq!(waits(&window), (true, vec![false, true]), "behind the read");
    window.state.printing = Some(window.state.documents.focused());
    window.state.turning = None;
    let state = &mut window.state;
    state.due.append(&mut state.behind_the_turn);
    window.drain(std::collections::VecDeque::new());
    assert!(window.state.behind_the_turn.is_empty() && window.state.due.is_empty());
    assert_eq!(waits(&window), (true, vec![false, true]), "behind the job");
    window.state.printing = None;
    window.drain(std::collections::VecDeque::new());
    assert_eq!(waits(&window), (false, vec![false, false]), "carried out");
}
