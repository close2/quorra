//! The timer that looks for a server's answer on GTK's loop: what a document sends or fetches is
//! carried out by `viewer_host::native_window` for every window, and this window's part of it is
//! the main loop's timeout (ADR 2105).

use gtk4::glib;
use viewer_host::native_window::NativeWindow;

use super::Host;

impl Host {
    /// Looks for the answers on GTK's main loop, at `viewer_host::submit::LOOK`, until none is out.
    ///
    /// One timer at most. Whether it runs is this window's to know: what is out also says so, but it may come
    /// to be out without anybody having asked for a look.
    pub(super) fn look_for_answers(&mut self) {
        if std::mem::replace(&mut self.looks_for_answers, true) {
            return;
        }
        let me = self.me.clone();
        glib::timeout_add_local(viewer_host::submit::LOOK, move || {
            let Some(host) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            // A look that finds the host at work is one look lost and not the last one: what ended meanwhile
            // would otherwise be collected by nobody.
            let Ok(mut host) = host.try_borrow_mut() else {
                return glib::ControlFlow::Continue;
            };
            // A conversion's report is collected inside it too (ADR 1954).
            host.take_the_answers();
            // What an answer has to say, which no key or click brings to the line.
            host.show_the_line();
            host.show_the_tools();
            host.looks_for_answers = host.state.looking();
            if host.looks_for_answers {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }
}
