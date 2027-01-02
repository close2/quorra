//! A dialogue is answered only by a key or a press of the pointer made at it (ADR 10370).
//!
//! GTK hands a key to the modal dialogue on top whatever window it was typed into, so a key that was in the
//! queue as a document's question went up would answer it: an Enter typed into a form could send the form.
//! And a key held down since before goes on repeating into the dialogue. The windows this program draws
//! its own cards in follow the same rule through `viewer_host::card_keys`; here a dialogue is a window,
//! and what is watched is the window's.
//!
//! The second press of a double click belongs to the window the first was made in, whatever has gone up
//! under the pointer meanwhile ([`Presses`], ADR 10658).

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_host::card_keys::Presses;

thread_local! {
    /// The run of presses the last one belongs to, over all this program's windows.
    static PRESSES: RefCell<Presses> = RefCell::new(Presses::default());
    /// How many dialogues have been guarded, which numbers them from one; a window that is none is 0.
    static GUARDED: Cell<u64> = const { Cell::new(0) };
    /// The keys, by hardware code, that are down in any of this program's windows. GTK 4 says of no
    /// press that it is a repeat, so one that comes while its key is here is.
    static DOWN: RefCell<BTreeSet<u32>> = const { RefCell::new(BTreeSet::new()) };
    /// The windows whose keys are heard.
    static HEARD: RefCell<Vec<glib::WeakRef<gtk4::Window>>> = const { RefCell::new(Vec::new()) };
    /// Whether what the person did last is the repeat of a key held down.
    static REPEATS: Cell<bool> = const { Cell::new(false) };
}

/// The key `code` has come down, or repeats.
pub(crate) fn comes_down(code: u32) {
    let is_new = DOWN.with_borrow_mut(|down| down.insert(code));
    REPEATS.set(!is_new);
}

/// How long the keyboard may be on its way from one of this program's windows to the next.
const ON_ITS_WAY: std::time::Duration = std::time::Duration::from_millis(300);

/// Once the keyboard has left `window` for none of the windows heard here, no key is held.
///
/// A file dialogue hears the release of the Return that opened it, and nobody here does: that Return would
/// count as held for good, and the next question would take its first press for a repeat.
fn forgets_when_left(window: &gtk4::Window) {
    HEARD.with_borrow_mut(|heard| {
        heard.retain(|window| window.upgrade().is_some());
        heard.push(window.downgrade());
    });
    window.connect_is_active_notify(|window| {
        if !window.is_active() {
            glib::timeout_add_local_once(ON_ITS_WAY, forget_where_none_is_active);
        }
    });
}

/// Forgets the keys held where the keyboard is in no window heard here.
fn forget_where_none_is_active() {
    let here = HEARD.with_borrow(|heard| {
        heard
            .iter()
            .filter_map(glib::WeakRef::upgrade)
            .any(|window| window.is_active())
    });
    if !here {
        DOWN.with_borrow_mut(BTreeSet::clear);
    }
}

/// The key `code` is let go.
pub(crate) fn goes_up(code: u32) {
    DOWN.with_borrow_mut(|down| down.remove(&code));
    REPEATS.set(false);
}

/// Whether the key press being delivered is the repeat of one held down, in whichever of this program's
/// windows it came down: the Escape that closes a question goes on in the window under it, and is no
/// second act there.
pub(crate) fn repeats() -> bool {
    REPEATS.get()
}

/// Whether a press made at `time` is that of the window numbered `whose`.
fn is_its_own(time: u32, whose: u64) -> bool {
    let setting = gtk4::Settings::default().map_or(0, |settings| settings.gtk_double_click_time());
    // not a repair: the setting has no negative value, and one would say that no press goes on with another.
    let double_click = u32::try_from(setting).unwrap_or(0);
    PRESSES.with_borrow_mut(|presses| presses.pressed(time, double_click, whose))
}

/// Hands every press in `window` to `takes` before any widget has it, by its time; one it does not take
/// goes nowhere.
fn hear_the_presses(window: &impl IsA<gtk4::Window>, takes: impl Fn(u32) -> bool + 'static) {
    let presses = gtk4::EventControllerLegacy::new();
    presses.set_propagation_phase(gtk4::PropagationPhase::Capture);
    presses.connect_event(move |_, event| {
        let is_a_press = matches!(
            event.event_type(),
            gtk4::gdk::EventType::ButtonPress | gtk4::gdk::EventType::TouchBegin
        );
        if is_a_press {
            REPEATS.set(false);
            if !takes(event.time()) {
                return glib::Propagation::Stop;
            }
        }
        glib::Propagation::Proceed
    });
    window.as_ref().add_controller(presses);
}

/// Keeps count of the keys down and of the presses in `window`, which holds documents and may have a
/// dialogue put over it.
pub(crate) fn watch(window: &impl IsA<gtk4::Window>) {
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    keys.connect_key_pressed(|_, _, code, _| {
        comes_down(code);
        glib::Propagation::Proceed
    });
    keys.connect_key_released(|_, _, code, _| goes_up(code));
    forgets_when_left(window.as_ref());
    window.as_ref().add_controller(keys);
    hear_the_presses(window, |time| {
        is_its_own(time, 0);
        // A double click on the page is the page's, also where a dialogue went and came between.
        true
    });
}

/// Keeps from `dialog`, about to be presented over `parent`, every key and press that was not made at it.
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
        comes_down(code);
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
        goes_up(code);
        before.borrow_mut().remove(&code);
    });
    dialog.add_controller(keys);
    forgets_when_left(dialog);
    let number = GUARDED.get().wrapping_add(1);
    GUARDED.set(number);
    let seen = Rc::clone(&drawn);
    let bell = dialog.downgrade();
    // A run that began before there was anything to see is nobody's answer, and no more its second press.
    hear_the_presses(dialog, move |time| {
        let seen = seen.get();
        let taken = is_its_own(time, if seen { number } else { 0 }) && seen;
        // Heard, so that a button that does nothing is not taken for one that is broken.
        if seen
            && !taken
            && let Some(dialog) = bell.upgrade()
        {
            dialog.error_bell();
        }
        taken
    });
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

    /// **A double click answers one dialogue** (finding 3405-N02): the press that goes on with one made in
    /// the window under it, or in the dialogue before it, is not the dialogue's.
    #[gtk4::test]
    fn a_dialogue_takes_no_press_that_goes_on_with_another() {
        assert!(super::is_its_own(10_000, 0));
        assert!(!super::is_its_own(10_100, 1));
        assert!(super::is_its_own(20_000, 1));
        assert!(!super::is_its_own(20_100, 2));
        assert!(super::is_its_own(30_000, 2));
    }

    /// **A key held down is one act** (finding 3442-C07): what repeats in the window under a question that
    /// closed is the press that closed it, and the next press is another.
    #[gtk4::test]
    fn a_repeat_is_told_from_a_press_across_windows() {
        let (under, over) = (gtk4::Window::new(), gtk4::Window::new());
        super::watch(&under);
        super::watch(&over);
        hand(&over, true);
        assert!(!super::repeats());
        hand(&under, true);
        assert!(super::repeats(), "still held as the window over it went");
        hand(&under, false);
        hand(&under, true);
        assert!(!super::repeats());
        hand(&under, false);
        under.destroy();
        over.destroy();
    }

    /// A key let go in a window that is not heard, as a file dialogue is, is not held for good.
    #[gtk4::test]
    fn a_key_is_forgotten_once_the_keyboard_is_elsewhere() {
        let window = gtk4::Window::new();
        // Every GTK test runs on one thread, so a window another test left active is still heard
        // here, and would keep the key.
        super::HEARD.with_borrow_mut(Vec::clear);
        super::watch(&window);
        hand(&window, true);
        super::forget_where_none_is_active();
        hand(&window, true);
        assert!(!super::repeats(), "a press, for its release was not heard");
        hand(&window, false);
        window.destroy();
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
            viewer_host::restriction::Answers::GO_AHEAD_OR_NOT,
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
        // Every GTK test runs on one thread, so a key left down here is down in the next one.
        hand(&dialog, false);
        assert_eq!(answered.get(), None);
        dialog.close();
        assert_eq!(answered.get(), Some(false));
        window.destroy();
    }
}
