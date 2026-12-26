//! ISO 32000-2 §12.7.5.4's four choice fields in this window, by the row a person takes: the value
//! the document holds is that row's option, whether it was pressed or an arrow key came to it.
//! Built on a display, under `Xvfb` in the gates.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib::translate::IntoGlib as _;
use gtk4::prelude::*;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, FocusMove, Query};

use super::Host;
use super::chrome_tests::{a_window_on, descendant, turn_until};
use super::print_losses_tests::written;

/// The options of every field below.
const OPTIONS: [&str; 5] = ["one", "two", "three", "four", "five"];

/// A list box of one choice and one of several (Table 233 bit 22), a combo box (bit 18) and one that
/// can be typed into (bit 19), in that order from object 4, each holding `one`.
fn a_form() -> Vec<u8> {
    let field = |name: &str, flags: u32, at: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Ch /Ff {flags} /T ({name}) \
             /Opt [(one) (two) (three) (four) (five)] /V (one) /DA (/Helv 12 Tf 0 g) \
             /Rect [20 {at} 220 {}] >>",
            at.saturating_add(80)
        )
    };
    let fields = [
        field("single", 0, 310),
        field("several", 1 << 21, 210),
        field("combo", 1 << 17, 110),
        field("typed", 3 << 17, 10),
    ];
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R 7 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 8 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>",
    ];
    objects.extend(fields.iter().map(String::as_str));
    objects
        .push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    written(&objects)
}

/// A window on [`a_form`] with its controls placed.
fn a_window(test: &str) -> (Rc<RefCell<Host>>, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "quorra-gtk-choice-{test}-{}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, a_form()).expect("the fixture is written");
    let host = a_window_on(&path);
    turn_until(&host, "placed the four controls", |host| {
        host.placed.len() == 4
    });
    (host, path)
}

/// The option the field of widget `number` holds, as a position in its `/Opt`.
fn held(host: &Host, number: u32) -> Vec<usize> {
    let Answer::Fields(fields) = host.state.viewer.query(Query::Fields) else {
        panic!("the page's fields are answered");
    };
    let field = fields
        .iter()
        .find(|field| field.widgets[0].annotation.number == number)
        .expect("the field is on the page");
    let pdf_model::form::Control::Choice(choice) = &field.control else {
        panic!("a choice field: {field:?}");
    };
    if !choice.selected.is_empty() {
        return choice.selected.clone();
    }
    let shown = field.value.as_ref().map(|value| value.text.as_str());
    OPTIONS
        .iter()
        .position(|option| Some(*option) == shown)
        .into_iter()
        .collect()
}

/// The control over widget `number`.
fn control(host: &Rc<RefCell<Host>>, number: u32) -> gtk4::Widget {
    let host = host.borrow();
    let placed = host
        .placed
        .iter()
        .find(|placed| placed.key.1.number == number);
    placed.expect("a control is placed").widget.clone()
}

/// Tells the controllers of `rows` that an arrow key went down, as GTK does before the key moves a
/// selection.
fn an_arrow_goes_down(rows: &gtk4::Widget) {
    let controllers = rows.observe_controllers();
    let keys: Vec<gtk4::EventControllerKey> = (0..controllers.n_items())
        .filter_map(|at| controllers.item(at).and_downcast())
        .collect();
    for controller in keys {
        controller.emit_by_name::<bool>(
            "key-pressed",
            &[
                &gtk4::gdk::Key::Down.into_glib(),
                &0_u32,
                &gtk4::gdk::ModifierType::empty(),
            ],
        );
    }
}

/// Takes row `row` of the field of widget `number`, with an arrow key or by pressing it.
fn take(host: &Rc<RefCell<Host>>, number: u32, row: u32, arrow: bool) {
    let control = control(host, number);
    if let Some(rows) = descendant::<gtk4::ListBox>(&control, &|_| true) {
        let taken = rows.row_at_index(i32::try_from(row).expect("a small number"));
        let taken = taken.expect("the row is in the list");
        if arrow {
            an_arrow_goes_down(rows.upcast_ref());
            rows.select_row(Some(&taken));
        } else {
            rows.emit_by_name::<()>("row-activated", &[&taken]);
        }
        return;
    }
    let rows = descendant::<gtk4::ListView>(&control, &|_| true).expect("a list");
    if arrow {
        an_arrow_goes_down(rows.upcast_ref());
    } else if let Some(drop) = control.downcast_ref::<gtk4::DropDown>() {
        drop.set_selected(row);
        return;
    }
    rows.model().expect("the rows").select_item(row, true);
}

/// Every kind of choice field holds the option of the row taken, each time one is taken: a control
/// is written back from the field at every answer, and the row before must not be what is sent.
#[gtk4::test]
fn the_row_taken_is_the_option_the_field_holds() {
    let (host, path) = a_window("rows");
    for number in 4..8 {
        for (row, arrow) in [(2, false), (3, true), (4, true), (1, true), (0, false)] {
            take(&host, number, row, arrow);
            let expected = usize::try_from(row).expect("a small number");
            // What the control sends is taken in from the loop, which also ends the key.
            let what = format!("held row {row} of object {number}, by an arrow: {arrow}");
            turn_until(&host, &what, |host| held(host, number) == [expected]);
            let context = gtk4::glib::MainContext::default();
            while context.iteration(false) {}
            assert_eq!(held(&host.borrow(), number), [expected], "{what}");
        }
    }
    let _ = std::fs::remove_file(&path);
}

/// §12.5.1's Tab onto a list box puts the keyboard on its row and not on the scroller round it,
/// from where the arrows would scroll the page.
#[gtk4::test]
fn a_list_reached_by_tab_has_the_keyboard_on_its_selected_row() {
    let (host, path) = a_window("tab");
    take(&host, 4, 3, false);
    turn_until(&host, "held the fourth option", |host| held(host, 4) == [3]);
    host.borrow_mut()
        .dispatch(Command::Focused(FocusMove::Next));
    let Answer::Focus { object, .. } = host.borrow().state.viewer.query(Query::Focus) else {
        panic!("the walk stands somewhere");
    };
    assert_eq!(object, ObjectId::new(4, 0));
    host.borrow_mut().follow_focus();
    let list = descendant::<gtk4::ListView>(&control(&host, 4), &|_| true).expect("a list");
    turn_until(&host, "put the keyboard on the row", |host| {
        let focused = GtkWindowExt::focus(&host.ui.window);
        let row = focused.filter(|focused| focused.is_ancestor(&list));
        row.and_then(|row| descendant::<gtk4::Label>(&row, &|_| true))
            .is_some_and(|label| label.text() == OPTIONS[3])
    });
    let _ = std::fs::remove_file(&path);
}
