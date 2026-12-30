//! The dialogue of settings over this window, and what another window changed of them (ADRs 11346,
//! 11347): [`crate::settings`] draws it.

use std::rc::Rc;

use viewer_host::native_window::NativeWindow as _;
use viewer_host::settings_dialogue::{Given, Which};

use super::{Host, with};
use crate::settings::{Asks, Dialogue};

impl Host {
    /// Puts up `which` at the page at `page`, or brings it to the front where it is up.
    pub(super) fn put_up_the_settings(&mut self, which: Which, page: usize) {
        self.ui.settings.retain(Dialogue::is_up);
        self.settings_offered(which);
        let pages = self.settings_pages(which);
        if let Some(up) = self.ui.settings.iter().find(|up| up.which() == which) {
            up.show(&pages);
            up.turn_to(page);
            return;
        }
        let me = self.me.clone();
        let given = me.clone();
        let anew = me.clone();
        let back = me.clone();
        let leads = me.clone();
        let asks = Asks {
            given: Rc::new(move |name, value: Given<'_>| {
                let mut refused = Ok(());
                with(&given, |host| {
                    refused = host.setting_given(which, name, value);
                });
                refused
            }),
            pages: Rc::new(move || {
                let mut pages = Vec::new();
                with(&anew, |host| pages = host.settings_pages(which));
                pages
            }),
            back: Rc::new(move |page| {
                with(&back, |host| host.page_as_delivered(which, page));
            }),
            leads: Rc::new(move |page| {
                with(&leads, |host| {
                    host.put_up_the_settings(Which::Settings, page);
                });
            }),
            say: Rc::new(move |said| with(&me, |host| host.say(said))),
        };
        let up = Dialogue::put_up(&self.ui.window, which, &pages, page, &asks);
        self.ui.settings.push(up);
    }

    /// The dialogues that are up show what holds now.
    pub(super) fn show_the_settings_anew(&mut self) {
        self.ui.settings.retain(Dialogue::is_up);
        for up in self.ui.settings.clone() {
            up.show(&self.settings_pages(up.which()));
        }
    }
}
