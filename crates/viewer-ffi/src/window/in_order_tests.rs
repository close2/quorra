//! A box turned and a key on it while a page is read start from what the box says once everything
//! before them is done (ADR 10192).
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

/// Six pages of 400 by 400, a check box on the first, on under the name `Yes`.
fn document(path: &std::path::Path) {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".to_owned(),
        "<< /Type /Pages /Kids [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] /Count 6 >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (b) /V /Off /AS /Off /Rect [20 20 60 60] \
         /AP << /N << /Yes 4 0 R /Off 4 0 R >> >> >>"
            .to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [3 0 R] >>".to_owned(),
    ];
    for _ in 0..5 {
        objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>".to_owned());
    }
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 11\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 11 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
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
fn something_waits(window: &mut Window, dy: f32) {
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

/// Whether the box is on.
fn is_on(window: &Window) -> bool {
    let Answer::Fields(fields) = window.state.viewer.query(Query::Fields) else {
        panic!("a form is open");
    };
    let field = fields.first().expect("page one's box");
    matches!(field.control, Control::CheckBox { on: true, .. })
}

#[test]
fn a_box_is_turned_after_what_waits_and_at_once() {
    let mut window = window("box");
    something_waits(&mut window, 20.0);
    window.toggle_field(3, 0, true).expect("the box is there");
    assert!(window.state.behind_the_turn.is_empty());
    assert!(is_on(&window), "the caller's control and the field agree");
}

#[test]
fn two_keys_on_a_box_leave_it_as_it_was() {
    let mut window = window("keys");
    let space = |window: &mut Window| {
        window.press(Key::Space, Modifiers::default());
    };
    something_waits(&mut window, 20.0);
    space(&mut window);
    assert!(is_on(&window), "the first turns it on");
    space(&mut window);
    assert!(!is_on(&window), "and the second off");
}

/// The page turned first takes the box away from under the key, which then turns nothing and scrolls
/// nothing: it is said.
#[test]
fn a_key_on_a_box_that_a_turn_takes_away_is_said() {
    let mut window = window("gone");
    something_waits(&mut window, 20.0);
    window.dispatch(Command::GoTo(PageTarget::Last));
    window.press(Key::Space, Modifiers::default());
    assert!(window.state.behind_the_turn.is_empty());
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
