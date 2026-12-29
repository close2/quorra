//! ISO 32000-2 §12.3.4's panel: one row per page, with the producer's miniature where there is one.
//!
//! > A PDF document may contain thumbnail images representing the contents of its pages in
//! > miniature form. An interactive PDF processor may display these images on the screen, allowing
//! > the user to navigate to a page by clicking its thumbnail image
//!
//! Both halves of that sentence are here: the pictures, and the click.
//!
//! # The list is virtual, and that is the requirement rather than the technique
//!
//! `CLAUDE.md` section 2 forbids thumbnail generation on the launch path by name, and
//! [`viewer_core::Query::Thumbnail`] answers one page at a time so that a host can obey it — *"the
//! panel knows which eight it is showing; this crate does not"*. A [`gtk4::ListView`] binds a row
//! only when it is about to be shown, so the decode happens in [`bind`] and nowhere else: opening
//! this tab on a thousand-page document asks for the dozen rows on the screen, and scrolling asks
//! for the rows it scrolls onto. What is held afterwards is [`viewer_host::Miniatures`]' business
//! and is bounded there.
//!
//! **A page with no `/Thumb` is still a row.** The clause's NOTE says thumbnails "are not required,
//! and can be included for some pages and not for others", so a list of only the pages carrying one
//! would be a list of the document's *thumbnails* rather than of its pages — and the row still
//! navigates, because §12.4.2's label is what identifies a page to a reader whatever the producer
//! chose to draw.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};

use viewer_host::Held;

/// How tall a row's picture is allowed to be, in logical pixels.
///
/// A choice, and the same one the tier-2 host's sidebar makes: about 140 logical pixels shows a
/// portrait page's miniature at roughly the size a producer writes one — Table 87's examples are a
/// few score samples on a side — with a line for the page's label under it. A `GtkPicture` scales
/// to fit within it, so a landscape miniature is narrower and not cropped.
const PICTURE_HEIGHT: i32 = 140;

/// What one row needs, once the host has decoded it.
pub(crate) type Row = Rc<Held<gdk::MemoryTexture>>;

/// The host's answer for one row.
pub(crate) enum Answer {
    /// The row's label and miniature.
    Row(Row),
    /// The host cannot answer yet — it is held by a command, or the confined window has asked
    /// the worker and its answer has not arrived (ADR 5294) — and can answer later.
    Busy,
    /// The host is gone, and no answer will come.
    Gone,
}

/// The first wait between asking a busy host again, after the one retry the idle queue makes.
///
/// One frame at sixty a second: a row asked again inside the frame it was first drawn in is drawn
/// with its picture before a reader could see it without one.
const FIRST_WAIT: Duration = Duration::from_millis(16);

/// The longest wait between asking a busy host again.
///
/// A choice, and what it buys is stated in [`wait_before`]: a row whose host stays busy is asked
/// once a second, which is a dozen wakeups a second for a screen of rows and nothing a processor
/// notices, and its picture appears within a second of the host coming free.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

/// How long to wait before asking a busy host for a row the `retry`th time, counting from zero:
/// the idle queue for the first, then [`FIRST_WAIT`] doubled each time up to [`LONGEST_WAIT`].
///
/// **Bounded, because a host that never answers must not keep the main loop busy.** The host is
/// held only inside a command, and the idle queue runs after a command unwinds, so the first retry
/// is answered; but a command that runs a main loop of its own — a modal question asked inside it
/// — dispatches the idle queue while it is still held, and a retry that re-queued itself on idle
/// would then spin a processor for as long as the question stood open. Doubling to a ceiling costs
/// a handful of wakeups to reach the ceiling and one a second after it, whatever the wait.
pub(crate) fn wait_before(retry: u32) -> Option<Duration> {
    let doublings = retry.checked_sub(1)?;
    // not a repair: the doubling saturates at the ceiling, so a long wait costs nothing more.
    Some(
        2_u32
            .checked_pow(doublings)
            .and_then(|factor| FIRST_WAIT.checked_mul(factor))
            .map_or(LONGEST_WAIT, |wait| wait.min(LONGEST_WAIT)),
    )
}

/// Calls `entered` with the list and the row's place where a row is activated by Enter.
///
/// GTK says a row was activated and not by what: a double click says the same, whose first half has
/// acted already. The key is therefore marked on its way down and forgotten as it comes up.
pub(crate) fn by_enter(list: &gtk4::ListView, entered: impl Fn(&gtk4::ListView, u32) + 'static) {
    use gtk4::gdk::Key;

    let down = Rc::new(Cell::new(false));
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let marked = Rc::clone(&down);
    keys.connect_key_pressed(move |_, key, _, _| {
        marked.set(matches!(key, Key::Return | Key::KP_Enter | Key::ISO_Enter));
        glib::Propagation::Proceed
    });
    let marked = Rc::clone(&down);
    keys.connect_key_released(move |_, _, _, _| marked.set(false));
    list.add_controller(keys);
    list.connect_activate(move |list, position| {
        if down.replace(false) {
            entered(list, position);
        }
    });
}

/// A scrollable list of `count` pages.
///
/// `row` is asked for a page's label and miniature the first time GTK binds that row, and `show` is
/// called with the page index when a person activates one, and `leave` after it where that was by Enter.
/// All are the host, reached weakly, so
/// neither keeps the window alive.
pub(crate) fn page_list(
    count: usize,
    row: &Rc<dyn Fn(usize) -> Answer>,
    show: &Rc<dyn Fn(usize)>,
    leave: &Rc<dyn Fn()>,
) -> gtk4::Widget {
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    for index in 0..count {
        store.append(&glib::BoxedAnyObject::new(index));
    }

    let factory = gtk4::SignalListItemFactory::new();
    let row = Rc::clone(row);
    factory.connect_bind(move |_, item| bind(item, &row, 0));

    let selection = gtk4::SingleSelection::new(Some(store));
    selection.set_autoselect(false);
    selection.set_can_unselect(true);
    let list = gtk4::ListView::new(Some(selection), Some(factory));
    // §12.3.4's own sentence: "allowing the user to navigate to a page by clicking its thumbnail
    // image". `activate` is GTK's name for that gesture, and it carries the row's position, which
    // *is* the page index — a thumbnail is not a destination to resolve, it is the page.
    // GTK activates a row on a double click unless told otherwise, and the clause's gesture is one
    // click — the other two windows take one (ADR 1453).
    list.set_single_click_activate(true);
    let show = Rc::clone(show);
    list.connect_activate(move |_, position| {
        show(position as usize);
    });
    let leave = Rc::clone(leave);
    by_enter(&list, move |_, _| leave());

    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_child(Some(&list));
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    scroller.upcast()
}

/// Builds the widgets for one row, asking the host for that page and no other.
///
/// A row the host could not answer for — which is a re-entrant call and nothing else, since every
/// page of an open document has a label — draws its number rather than nothing, because a blank row
/// in a list of pages is a page a reader cannot find their way to.
///
/// **And it is asked again once the host is free**, because that first draw is the only one GTK
/// makes: a list binds a row when it lays it out and not again until it scrolls away and back. A
/// document arriving in a tab moves the view between notebook pages from inside a command, which
/// lays out the list while the host is held, and a row answered then would keep no Table 31
/// `/Thumb`. The retry is on the idle queue, which runs after the command has unwound, and only
/// while the item still holds the same page (ADR 1303); a host still busy then is asked again at
/// the waits [`wait_before`] gives, and a host that is gone is not asked again (ADR 4594).
/// `retry` counts the times this row has been asked again.
fn bind(item: &glib::Object, row: &Rc<dyn Fn(usize) -> Answer>, retry: u32) {
    let Some(item) = item.downcast_ref::<gtk4::ListItem>() else {
        return;
    };
    let Some(index) = index_of(item) else {
        return;
    };

    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    column.set_margin_top(4);
    column.set_margin_bottom(4);
    let answered = match row(index) {
        Answer::Row(answered) => Some(answered),
        Answer::Busy => {
            let (again, row) = (item.clone(), Rc::clone(row));
            let next = retry.saturating_add(1);
            let ask = move || {
                if index_of(&again) == Some(index) {
                    bind(again.upcast_ref(), &row, next);
                }
            };
            match wait_before(retry) {
                None => {
                    glib::idle_add_local_once(ask);
                }
                Some(wait) => {
                    glib::timeout_add_local_once(wait, ask);
                }
            }
            None
        }
        Answer::Gone => None,
    };
    if let Some(texture) = answered.as_ref().and_then(|row| row.picture.as_ref()) {
        let picture = gtk4::Picture::for_paintable(texture);
        picture.set_size_request(-1, PICTURE_HEIGHT);
        picture.set_can_shrink(true);
        column.append(&picture);
    }
    let named = answered.as_ref().map_or_else(
        || format!("Page {}", index.saturating_add(1)),
        |row| row.label.clone(),
    );
    let label = gtk4::Label::new(Some(&named));
    label.set_ellipsize(pango::EllipsizeMode::End);
    column.append(&label);
    item.set_child(Some(&column));
}

/// The page index a list item is showing, or `None` for an item holding nothing.
fn index_of(item: &gtk4::ListItem) -> Option<usize> {
    let held = item.item().and_downcast::<glib::BoxedAnyObject>()?;
    let index: usize = *held.borrow::<usize>();
    Some(index)
}

#[cfg(test)]
mod tests {
    use gtk4::glib::translate::IntoGlib as _;

    use super::*;

    /// The first retry is the idle queue's, the next waits a frame, and each after doubles to the
    /// ceiling and stays there.
    #[test]
    fn a_busy_host_is_asked_again_at_doubling_waits_up_to_a_ceiling() {
        assert_eq!(wait_before(0), None);
        assert_eq!(wait_before(1), Some(FIRST_WAIT));
        assert_eq!(wait_before(2), Some(FIRST_WAIT * 2));
        assert_eq!(wait_before(3), Some(FIRST_WAIT * 4));
        assert_eq!(wait_before(7), Some(LONGEST_WAIT));
        assert_eq!(wait_before(u32::MAX), Some(LONGEST_WAIT));
    }

    /// A host that never answers costs a row a few wakeups and then one a second: an hour of it is
    /// about 3 600, where a retry on the idle queue asked once per pass of the main loop for as
    /// long as it ran.
    #[test]
    fn an_hour_of_a_host_that_never_answers_costs_a_row_one_wakeup_a_second() {
        let hour = Duration::from_secs(3600);
        let (mut waited, mut wakeups) = (Duration::ZERO, 0_u32);
        while waited < hour {
            waited += wait_before(wakeups).unwrap_or_default();
            wakeups += 1;
        }
        assert!(wakeups <= 3600 + 8, "{wakeups} wakeups in an hour");
    }

    /// A row activated while Enter is down is Enter's; one activated by a double click, or after the key
    /// came up, is not (ADR 10758 point 5).
    #[gtk4::test]
    fn enter_is_told_from_a_double_click() {
        let rows = gtk4::StringList::new(&["one", "two"]);
        let list = gtk4::ListView::new(
            Some(gtk4::SingleSelection::new(Some(rows))),
            None::<gtk4::SignalListItemFactory>,
        );
        let entered = Rc::new(Cell::new(0_u32));
        let count = Rc::clone(&entered);
        by_enter(&list, move |_, at| {
            count.set(count.get().saturating_add(at).saturating_add(1));
        });
        let keys = list
            .observe_controllers()
            .iter::<glib::Object>()
            .filter_map(Result::ok)
            .filter_map(|controller| controller.downcast::<gtk4::EventControllerKey>().ok())
            .find(|keys| keys.propagation_phase() == gtk4::PropagationPhase::Capture)
            .expect("the list listens for its keys");
        let none = gdk::ModifierType::empty();
        let press = |key: gdk::Key| {
            let _: bool = keys.emit_by_name("key-pressed", &[&key.into_glib(), &0_u32, &none]);
        };
        let activate = || list.emit_by_name::<()>("activate", &[&1_u32]);

        activate();
        assert_eq!(entered.get(), 0, "a double click");
        press(gdk::Key::Return);
        activate();
        assert_eq!(entered.get(), 2, "Enter, on the second row");
        activate();
        assert_eq!(entered.get(), 2, "one press is one");
        press(gdk::Key::Return);
        keys.emit_by_name::<()>(
            "key-released",
            &[&gdk::Key::Return.into_glib(), &0_u32, &none],
        );
        activate();
        assert_eq!(entered.get(), 2, "the key is up again");
    }
}
