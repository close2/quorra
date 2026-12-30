//! The dialogue of settings in this window, and a setting that changes (ADR 11346): from the dialogue,
//! from what is read once page one is up, and from another window.
//!
//! A setting is the window's, so it reaches each of its documents: what a document's viewer has to know
//! crosses to that document's worker as a command, and the levels this side reads are read where they
//! always were, from the document's [`Confining`].

use std::rc::Rc;

use viewer_core::Command;
use viewer_host::ActLevel;
use viewer_host::kept_settings::{Name, Value};
use viewer_host::settings_dialogue::{Given, Page, Which, answered};

use super::tabs::Strip;
use super::{ConfinedWindow, Confining};
use crate::settings::{Asks, Dialogue};

/// Why this window cannot do what a setting is about.
const NOT_HERE: &str = "This window reads the document in a locked process and has no full screen.";

/// Why it remembers no file (ADR 11402).
const REMEMBERS_NOTHING: &str = "This window does not remember files.";

/// Which settings this window has no use for, with the reason that stands in their rows.
fn cannot(name: Name) -> Option<&'static str> {
    match name {
        Name::Act(viewer_host::Act::EnteringFullScreen) => Some(NOT_HERE),
        Name::RememberFiles => Some(REMEMBERS_NOTHING),
        _ => None,
    }
}

impl Confining {
    /// `value` is what a document is opened with, and what its next question is put under.
    fn takes(&mut self, value: &Value) {
        match value {
            Value::Restriction(operation, level) => {
                self.restrictions = self.restrictions.with(*operation, *level);
            }
            Value::Act(ActLevel::Submissions(level)) => self.submissions = *level,
            Value::Act(ActLevel::EmbeddedDocuments(level)) => self.embedded_documents = *level,
            Value::Act(ActLevel::LaunchedDocuments(level)) => self.launched_documents = *level,
            Value::Act(ActLevel::MediaFiles(level)) => self.media_files = *level,
            Value::Act(ActLevel::ImportedData(level)) => self.import_data = *level,
            Value::Act(ActLevel::PrintLosses(level)) => self.print_losses = *level,
            Value::Act(ActLevel::Links(level)) => self.links = *level,
            Value::Act(ActLevel::RemoteDocuments(level)) => self.remote_documents = *level,
            _ => value.put(&mut viewer_host::Settings::default(), &mut self.reader),
        }
    }
}

impl ConfinedWindow {
    /// Puts the dialogue up over the window this document is a tab of.
    pub(super) fn put_up_the_settings(&mut self) {
        self.read_the_rest_of_the_settings();
        self.strip.put_up_the_settings();
    }

    /// `value` holds for this document from now on.
    pub(super) fn setting_holds(&mut self, value: &Value) {
        self.confining.takes(value);
        if let Value::Restriction(..) = value {
            self.dispatch(Command::Restrict(viewer_core::RestrictionScope::Window(
                self.confining.restrictions,
            )));
        }
        let (commands, refused) = value.commands(&self.confining.reader);
        for refused in refused {
            self.say(&refused);
        }
        for command in commands {
            self.dispatch(command);
        }
    }
}

impl Strip {
    /// `value` holds for what this window does itself and for each document opened from now on.
    pub(super) fn setting_holds(&self, value: &Value) {
        self.confining.borrow_mut().takes(value);
        match value {
            Value::Save(to) => self.save.set(*to),
            Value::Typing(typing) => {
                // A save that waits for the answer goes on waiting for it: the question is up.
                let mut stands = self.typing.borrow_mut();
                if *stands != viewer_host::typing::Typing::Asking {
                    stands.clone_from(typing);
                }
            }
            _ => {}
        }
    }

    /// `value` holds in the window and in every document that is open in it. Called from GTK's loop and
    /// never from inside one of those documents.
    fn holds_everywhere(&self, value: &Value) {
        self.setting_holds(value);
        for document in self.documents.borrow().clone() {
            document.borrow_mut().setting_holds(value);
        }
    }

    /// `values` were read by `reader`, a document inside a turn of its own, and hold in it: the others
    /// have them on GTK's next turn.
    pub(super) fn others_hold(
        self: &Rc<Self>,
        reader: &std::rc::Weak<std::cell::RefCell<ConfinedWindow>>,
        values: Vec<Value>,
    ) {
        if values.is_empty() || self.len() < 2 {
            return;
        }
        let (me, reader) = (Rc::downgrade(self), reader.clone());
        gtk4::glib::idle_add_local_once(move || {
            let Some(strip) = me.upgrade() else { return };
            for document in strip.documents.borrow().clone() {
                if reader
                    .upgrade()
                    .is_some_and(|it| Rc::ptr_eq(&it, &document))
                {
                    continue;
                }
                for value in &values {
                    document.borrow_mut().setting_holds(value);
                }
            }
        });
    }

    /// A person chose `value`: it holds, and it is kept.
    fn chosen(&self, value: Value) {
        self.holds_everywhere(&value);
        let said = self.keeper.borrow_mut().keep_or_say(value);
        if let Some(said) = said {
            self.says(&said);
        }
    }

    /// `said` in the document in front, whose line it is.
    fn says(&self, said: &str) {
        if let Some(front) = self.front() {
            front.borrow_mut().say(said);
        }
    }

    fn settings_pages(&self) -> Vec<Page> {
        viewer_host::settings_dialogue::pages(&self.keeper.borrow(), cannot)
    }

    fn put_up_the_settings(self: &Rc<Self>) {
        let pages = self.settings_pages();
        if let Some(up) = self.settings.borrow().as_ref().filter(|up| up.is_up()) {
            up.show(&pages);
            up.turn_to(0);
            return;
        }
        let me = Rc::downgrade(self);
        let (given, anew, back) = (me.clone(), me.clone(), me.clone());
        let asks = Asks {
            given: Rc::new(move |name, value: Given<'_>| {
                let Some(strip) = given.upgrade() else {
                    return Ok(());
                };
                let value = answered(name, value)?;
                if let Some(fixed) = strip.keeper.borrow().fixed(name) {
                    return Err(fixed.sentence());
                }
                if strip.keeper.borrow().value(name) != value {
                    strip.chosen(value);
                }
                Ok(())
            }),
            pages: Rc::new(move || {
                anew.upgrade()
                    .map_or_default(|strip| strip.settings_pages())
            }),
            back: Rc::new(move |page| {
                let Some(strip) = back.upgrade() else { return };
                let rows = strip.settings_pages().into_iter().nth(page);
                for row in rows.into_iter().flat_map(|page| page.rows) {
                    let value = strip.keeper.borrow().given(row.name);
                    if row.fixed.is_none() && strip.keeper.borrow().value(row.name) != value {
                        strip.chosen(value);
                    }
                }
            }),
            // There is one dialogue here, and it is the settings.
            leads: Rc::new(|_| {}),
            say: Rc::new(move |said| {
                if let Some(strip) = me.upgrade() {
                    strip.says(said);
                }
            }),
        };
        let up = Dialogue::put_up(&self.window, Which::Settings, &pages, 0, &asks);
        *self.settings.borrow_mut() = Some(up);
    }

    /// From now on this window hears what another one changes of the settings.
    pub(super) fn hears_the_settings(self: &Rc<Self>) {
        let Some(folder) = self
            .keeper
            .borrow()
            .folder()
            .map(std::path::Path::to_path_buf)
        else {
            return;
        };
        if self.hears_settings.replace(true) {
            return;
        }
        let heard = crate::settings::hears(&Rc::downgrade(self), |strip: &Rc<Self>| {
            strip.settings_heard();
            true
        });
        if let Err(why) = viewer_host::kept_settings::watch::watch(folder, heard) {
            viewer_host::say!(
                "note: what another window changes of the settings is not heard here: {why}"
            );
        }
    }

    fn settings_heard(&self) {
        let news = self.keeper.borrow_mut().read_again();
        for value in &news {
            self.holds_everywhere(value);
        }
        if let Some(up) = self.settings.borrow().as_ref().filter(|up| up.is_up()) {
            up.show(&self.settings_pages());
        }
    }
}
