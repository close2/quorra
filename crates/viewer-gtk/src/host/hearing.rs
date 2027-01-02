//! What a worker that reads this window's documents has said, heard on GTK's thread.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use gtk4::glib;
use viewer_host::Side;

use super::Host;

thread_local! {
    /// The window a worker's wake is for, as [`super::drawing`]'s is found: what crosses from the thread
    /// that speaks with the worker is a call to [`said`].
    static HEARS: RefCell<Weak<RefCell<Host>>> = const { RefCell::new(Weak::new()) };
}

/// How long a window that is in the middle of something is left before it is woken again.
const ASKS_AGAIN_AFTER: Duration = Duration::from_millis(8);

/// The documents of a window of this program read by confined workers, which are lent the faces of this
/// machine where `machine_faces` says so.
#[must_use]
pub fn confined_side(machine_faces: bool) -> Side {
    Side::Confined {
        wake: Arc::new(|| super::on_gtk_s_thread(said)),
        machine_faces,
    }
}

/// A worker has said something: one turn of the window's loop hears it.
fn said() {
    let Some(host) = HEARS.with(|me| me.borrow().upgrade()) else {
        return;
    };
    let Ok(mut host) = host.try_borrow_mut() else {
        // What the window is in the middle of may have heard already, or may be a question to a person
        // that stands for minutes.
        glib::timeout_add_local_once(ASKS_AGAIN_AFTER, said);
        return;
    };
    host.pump(VecDeque::new());
    // As after everything a person does: the page's number and what is dimmed follow what was heard.
    host.show_the_tools();
}

/// `host` is the window the workers of its documents wake.
pub(super) fn wakes(host: &Rc<RefCell<Host>>) {
    HEARS.with(|me| *me.borrow_mut() = Rc::downgrade(host));
}

#[cfg(test)]
thread_local! {
    /// Whether this thread's windows have their documents read by workers and wait for none, as the window a
    /// person has.
    static NOBODY_WAITS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The windows opened while this stands are a person's over workers: what was asked is answered later.
#[cfg(test)]
pub(super) struct Later;

#[cfg(test)]
impl Later {
    /// From here on.
    pub(super) fn from_now_on() -> Self {
        NOBODY_WAITS.set(true);
        Self
    }
}

#[cfg(test)]
impl Drop for Later {
    fn drop(&mut self) {
        NOBODY_WAITS.set(false);
    }
}

/// Who reads the documents of the windows this crate's tests open: a run of the whole suite says which, so
/// that every test is one of each side.
#[cfg(test)]
pub(super) fn side_under_test() -> Side {
    if is_tested_confined() || NOBODY_WAITS.get() {
        confined_side(true)
    } else {
        Side::Here
    }
}

/// Whether this run of the tests is one over workers.
#[cfg(test)]
pub(crate) fn is_tested_confined() -> bool {
    std::env::var_os("QUORRA_TESTS_CONFINED").is_some()
}

/// Whether this is a run over workers, of a test that looks at what a window does while its own process
/// works, `why` saying where that is otherwise.
#[cfg(test)]
pub(super) fn is_only_here(why: &str) -> bool {
    let over_workers = is_tested_confined();
    if over_workers {
        viewer_host::tell!("passed over, with a worker reading the document: {why}");
    }
    over_workers
}

#[cfg(test)]
impl Host {
    /// Waits for the workers as no window does, so that a test written for a viewer that answers at once
    /// finds what it looks for as its command returns. Whether something was heard.
    pub(super) fn waits_for_the_worker(
        &mut self,
        queue: &mut VecDeque<viewer_core::Command>,
    ) -> bool {
        use viewer_host::native_window::NativeWindow as _;
        if NOBODY_WAITS.get() {
            return false;
        }
        let began = std::time::Instant::now();
        let mut heard = false;
        while self.state.viewer.waits() || self.state.viewer.owes_an_answer() {
            assert!(
                began.elapsed() < Duration::from_secs(30),
                "the worker answers"
            );
            std::thread::sleep(Duration::from_millis(1));
            self.hear_the_viewer(queue);
            heard = true;
        }
        heard
    }

    /// Tells the viewer `command` past the window, which does nothing of what comes of it.
    pub(super) fn told(&mut self, command: viewer_core::Command) {
        drop(self.came_of(command));
    }

    /// The same, and what came of it.
    pub(super) fn came_of(&mut self, command: viewer_core::Command) -> Vec<viewer_core::Event> {
        let mut events = self.state.viewer.handle(command);
        while self.state.viewer.waits() {
            std::thread::sleep(Duration::from_millis(1));
            events.extend(self.state.viewer.hear());
        }
        events
    }

    /// What `asks` comes to once every question it puts to the viewer has been answered.
    pub(super) fn answered<T>(&mut self, asks: impl Fn(&Self) -> T) -> T {
        loop {
            let asked = asks(self);
            if !self.waits_for_the_worker(&mut VecDeque::new()) {
                return asked;
            }
        }
    }
}
