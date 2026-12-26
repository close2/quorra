//! A dialogue is answered only by a key pressed at it (ADR 10370).
//!
//! GTK hands a key to the modal dialogue on top whatever window it was typed into, so a key that was in the
//! queue as a document's question went up would answer it: an Enter typed into a form could send the form.
//! And a key held down since before goes on repeating into the dialogue. The windows this program draws
//! its own cards in follow the same rule through `viewer_host::card_keys`; here a dialogue is a window,
//! and what is watched is the window's.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;

thread_local! {
    /// The keys, by hardware code, that are down in any of this program's windows. GTK 4 says of no
    /// press that it is a repeat, so one that comes while its key is here is.
    static DOWN: RefCell<BTreeSet<u32>> = const { RefCell::new(BTreeSet::new()) };
}

/// Keeps count of the keys down in `window`, which holds documents and may have a dialogue put over it.
pub(crate) fn watch(window: &impl IsA<gtk4::Window>) {
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    keys.connect_key_pressed(|_, _, code, _| {
        DOWN.with_borrow_mut(|down| down.insert(code));
        glib::Propagation::Proceed
    });
    keys.connect_key_released(|_, _, code, _| {
        DOWN.with_borrow_mut(|down| down.remove(&code));
    });
    window.as_ref().add_controller(keys);
}

/// Keeps from `dialog`, about to be presented over `parent`, every key that was not pressed at it.
///
/// One that comes before the dialogue's first frame goes to what has the keyboard in `parent`, which is
/// what the person was looking at; the repeats of one that was down by then go nowhere.
pub(crate) fn guard(dialog: &gtk4::Window, parent: &impl IsA<gtk4::Window>) {
    let drawn = Rc::new(Cell::new(false));
    let before = Rc::new(RefCell::new(DOWN.with_borrow(Clone::clone)));
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let under = parent.as_ref().downgrade();
    let (seen, held) = (Rc::clone(&drawn), Rc::clone(&before));
    keys.connect_key_pressed(move |keys, _, code, _| {
        DOWN.with_borrow_mut(|down| down.insert(code));
        if !seen.get() {
            held.borrow_mut().insert(code);
            let meant_for = under
                .upgrade()
                .and_then(|window| GtkWindowExt::focus(&window));
            if let Some(widget) = meant_for
                && keys.current_event().is_some()
            {
                keys.forward(&widget);
            }
            return glib::Propagation::Stop;
        }
        if held.borrow().contains(&code) {
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    keys.connect_key_released(move |_, _, code, _| {
        DOWN.with_borrow_mut(|down| down.remove(&code));
        before.borrow_mut().remove(&code);
    });
    dialog.add_controller(keys);
    if dialog.is_mapped() {
        after_a_frame(dialog, drawn);
    } else {
        dialog.connect_map(move |dialog| after_a_frame(dialog, Rc::clone(&drawn)));
    }
}

/// Sets `drawn` once `dialog`, which is mapped, has painted a frame.
fn after_a_frame(dialog: &gtk4::Window, drawn: Rc<Cell<bool>>) {
    let Some(clock) = dialog.frame_clock() else {
        // A window with no frame clock paints nothing this program is told of; its keys are its own.
        drawn.set(true);
        return;
    };
    let painted = Rc::new(Cell::new(None));
    let handler = Rc::clone(&painted);
    let id = clock.connect_after_paint(move |clock| {
        drawn.set(true);
        if let Some(id) = handler.take() {
            clock.disconnect(id);
        }
    });
    painted.set(Some(id));
}

/// [`guard`] for the dialogue GTK's print operation puts over `parent` when it is run, which nothing else
/// of this program ever holds: looked for ahead of any key, once the operation has put it up.
pub(super) fn guard_the_print_dialogue(parent: &gtk4::Window) {
    let parent = parent.clone();
    glib::idle_add_local_full(glib::Priority::HIGH, move || {
        for widget in gtk4::Window::list_toplevels() {
            if let Ok(dialog) = widget.downcast::<gtk4::Window>()
                && dialog.is_modal()
                && dialog.transient_for().as_ref() == Some(&parent)
            {
                guard(&dialog, &parent);
            }
        }
        glib::ControlFlow::Break
    });
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gtk4::glib;
    use gtk4::glib::translate::IntoGlib as _;
    use gtk4::prelude::*;

    /// A press or a release of Return as GTK's own delivery hands it to `window`'s capture phase, and
    /// whether the window's widgets would still see it.
    fn hand(window: &gtk4::Window, pressed: bool) -> bool {
        const RETURN: u32 = 36;
        let controllers = window.observe_controllers();
        let keys = (0..controllers.n_items())
            .filter_map(|index| {
                controllers
                    .item(index)?
                    .downcast::<gtk4::EventControllerKey>()
                    .ok()
            })
            .filter(|keys| keys.propagation_phase() == gtk4::PropagationPhase::Capture);
        let mut goes_on = true;
        for keys in keys {
            let key = gtk4::gdk::Key::Return.into_glib();
            let state = gtk4::gdk::ModifierType::empty();
            if pressed {
                goes_on &= !keys.emit_by_name::<bool>("key-pressed", &[&key, &RETURN, &state]);
            } else {
                keys.emit_by_name::<()>("key-released", &[&key, &RETURN, &state]);
            }
        }
        goes_on
    }

    /// Runs the main loop until `done`.
    fn until(done: impl Fn() -> bool) {
        let began = std::time::Instant::now();
        let context = glib::MainContext::default();
        while !done() {
            assert!(
                began.elapsed().as_secs() < 30,
                "the dialogue painted nothing"
            );
            context.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// **A question takes no key that was there before it** (review 3367's C01, ADR 10370). Return goes
    /// down in the document's window; the question goes up; Return again before its first frame, and its
    /// repeat after: none reaches the question's widgets. Let go and pressed again, it does.
    #[gtk4::test]
    fn a_question_takes_no_key_pressed_before_it_was_drawn() {
        let window = gtk4::Window::new();
        super::watch(&window);
        window.present();
        assert!(hand(&window, true));
        let answered = Rc::new(Cell::new(None));
        let given = Rc::clone(&answered);
        crate::host::questions::question_window(
            &window,
            "a question",
            &viewer_host::Question {
                reasons: "It asks.".to_owned(),
                choice: "Go ahead?".to_owned(),
            },
            Rc::new(move |proceed| given.set(Some(proceed))),
        );
        let dialog = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
            .find(|dialog| dialog.transient_for().as_ref() == Some(&window))
            .expect("the question is up");
        assert!(!hand(&dialog, true), "taken before it was drawn");
        let painted = Rc::new(Cell::new(false));
        let seen = Rc::clone(&painted);
        dialog
            .frame_clock()
            .expect("a mapped window has a clock")
            .connect_after_paint(move |_| seen.set(true));
        until(|| painted.get());
        assert!(!hand(&dialog, true), "a repeat was taken");
        hand(&dialog, false);
        assert!(hand(&dialog, true), "a press at the question is its answer");
        assert_eq!(answered.get(), None);
        dialog.close();
        assert_eq!(answered.get(), Some(false));
        window.destroy();
    }
}
