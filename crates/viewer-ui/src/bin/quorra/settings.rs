//! The dialogue of settings on a card of this window's own, and a setting that changes (ADR 11346): from
//! the card, from what is read once page one is up, and from another window.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use viewer_core::{Answer, Command, Query};
use viewer_host::kept_settings::{Name, Value};
use viewer_host::settings_dialogue::{
    Page, Which, answered, chosen_for_the_document, of_the_document,
};
use viewer_host::{Chose, Scope};
use viewer_ui::chrome::{Done, SettingsPress};
use winit::keyboard::Key;

use crate::app::App;

impl App {
    /// Puts `which` up at the page at `page`.
    pub(crate) fn put_up_the_settings(&mut self, which: Which, page: usize) {
        self.read_the_rest_of_the_settings();
        self.commands.search.shown = false;
        let pages = self.settings_pages(which);
        self.menu.show(which, pages, page);
        self.redraw();
    }

    fn settings_pages(&self, which: Which) -> Vec<Page> {
        match which {
            Which::Settings => viewer_host::settings_dialogue::pages(&self.keeper, |_| None),
            Which::ThisDocument => of_the_document(self.restrictions),
        }
    }

    /// A key while the card is up. Every key is the card's, which is modal.
    pub(crate) fn menu_key(&mut self, key: &Key<&str>) {
        let shift = self.held_now().shift;
        let did = self.menu.key(key, shift);
        self.settings_pressed(did);
    }

    /// A press while the card is up.
    pub(crate) fn pressed_the_menu(&mut self, at: (f32, f32)) {
        let Some((window, chrome)) = self.window().zip(self.chrome.as_ref()) else {
            return;
        };
        let did = self.menu.press(chrome, at, window);
        self.settings_pressed(did);
    }

    /// The wheel while the card is up.
    pub(crate) fn wheel_the_menu(&mut self, down: bool) {
        let did = self.menu.wheel(down);
        self.settings_pressed(did);
    }

    fn settings_pressed(&mut self, did: SettingsPress) {
        let which = self.menu.which();
        match did {
            SettingsPress::Nothing => return,
            SettingsPress::Moved | SettingsPress::Closed => {}
            SettingsPress::Did(name, done) => {
                if let Err(why) = self.setting_done(which, name, &done) {
                    match done {
                        Done::Text(written) => self.menu.refuse(written, why),
                        Done::Word(_) | Done::Switch(_) => viewer_host::tell!("note: {why}"),
                    }
                }
                self.menu.refill(self.settings_pages(which));
            }
            SettingsPress::Back(page) => {
                self.page_as_delivered(which, page);
                self.menu.refill(self.settings_pages(which));
            }
            SettingsPress::Leads(page) => self.put_up_the_settings(Which::Settings, page),
        }
        self.redraw();
    }

    /// What a person did in the row of `name`, held from now on and kept, or why it is not.
    fn setting_done(&mut self, which: Which, name: Name, done: &Done) -> Result<(), String> {
        match which {
            Which::Settings => {
                let value = answered(name, done.given())?;
                if let Some(fixed) = self.keeper.fixed(name) {
                    return Err(fixed.sentence());
                }
                if self.keeper.value(name) != value {
                    self.setting_chosen(value);
                }
            }
            Which::ThisDocument => {
                if let Some(chose) = chosen_for_the_document(self.restrictions, name, done.given())
                {
                    self.level_chosen(chose);
                }
            }
        }
        Ok(())
    }

    fn setting_chosen(&mut self, value: Value) {
        self.setting_holds(&value);
        self.keep_setting(value);
    }

    /// A level a person chose for the document in front.
    fn level_chosen(&mut self, chose: Chose) {
        let command = self.restrictions.chose(chose);
        self.dispatch(command);
        viewer_host::tell!("note: {}", viewer_host::chosen(chose));
    }

    fn page_as_delivered(&mut self, which: Which, page: usize) {
        let Some(page) = self.settings_pages(which).into_iter().nth(page) else {
            return;
        };
        for row in page.rows {
            match (which, row.name) {
                (Which::Settings, name) => {
                    let value = self.keeper.given(name);
                    if row.fixed.is_none() && self.keeper.value(name) != value {
                        self.setting_chosen(value);
                    }
                }
                (Which::ThisDocument, Name::Restriction(operation)) => self.level_chosen(Chose {
                    scope: Scope::Document,
                    operation,
                    level: None,
                }),
                (Which::ThisDocument, _) => {}
            }
        }
    }

    /// `value` is this window's from now on, wherever it comes from. Nothing is kept.
    pub(crate) fn setting_holds(&mut self, value: &Value) {
        // The levels are held in `restrictions`; the rest of the words are the reader's.
        value.put(&mut viewer_host::Settings::default(), &mut self.reader);
        // The box of a note asks these for the name. Their commands are among the value's own, below.
        self.preferences.take(value);
        match value {
            Value::PageLayout(layout) => return self.lays_out_from_now_on(*layout),
            Value::Save(to) => self.look.save = *to,
            Value::RememberFiles(remember) => self.files_are_remembered(*remember),
            Value::EarlierText(on) => self.look.earlier_text_known = !on,
            Value::FontSubstitute(on) => self.null_font_substitute = *on,
            Value::Typing(typing) => self.typing_language.clone_from(typing),
            Value::Restriction(operation, level) => {
                let command = self.restrictions.chose(Chose {
                    scope: Scope::Window,
                    operation: *operation,
                    level: Some(*level),
                });
                self.dispatch(command);
            }
            Value::Act(level) => self.restrictions.set(*level),
            Value::Anchors(_) | Value::Lists(_) | Value::UnknownRevocation(_) => {
                self.trusting = self.reader.trusting();
                return self.read_whom_to_believe();
            }
            Value::WindowSize(..)
            | Value::Tools(_)
            | Value::Author(_)
            | Value::Language(_)
            | Value::Memory(_) => {}
        }
        for command in value.commands(&self.reader).0 {
            self.dispatch(command);
        }
    }

    /// The arrangement of documents that state none, the one in front among them (ADR 11241).
    pub(crate) fn lays_out_from_now_on(
        &mut self,
        layout: pdf_model::viewer_preferences::PageLayout,
    ) {
        let opened_in = |app: &Self| match app.viewer.query(Query::Opening) {
            Answer::Opening(opening) => Some(opening.layout),
            _ => None,
        };
        let before = opened_in(self);
        self.look.layout = Some(layout);
        self.dispatch(Command::LayoutWhereUnstated(layout));
        if before.is_some() && opened_in(self) != before {
            self.layout = layout;
            self.dispatch(Command::Layout(layout));
        }
    }

    /// Whom to believe is read from its folders beside the window, and taken in when it is there
    /// ([`Self::trust_was_read`]).
    fn read_whom_to_believe(&mut self) {
        let wake = self.waker.clone().map(|waker| -> Box<dyn Fn() + Send> {
            Box::new(move || {
                // A loop that has already exited has nobody to wake.
                let _ = waker.send_event(());
            })
        });
        if let Err(said) = self.refresher.read_again(self.trusting.clone(), wake) {
            viewer_host::tell!("note: {said}");
        }
    }

    /// Whom to believe has been read, unless under words that are no longer this window's: then their own
    /// reading is still to come.
    pub(crate) fn trust_was_read(&mut self, read: viewer_host::trusted_list_fetch::Refreshed) {
        if read.trusting == self.trusting {
            self.dispatch(Command::Trust(read.trust));
            let document = self.documents.focused();
            self.use_kept_answers(document);
            let name = self.documents.label_of(document);
            viewer_host::issuers::signatures_anew(
                &mut self.messages,
                &self.signatures.changes,
                &self.viewer,
                document,
                &name,
            );
        } else if self.refresher.interval().is_none() {
            self.read_whom_to_believe();
        }
    }

    /// Page one is up: from now on this window hears what another one changes.
    pub(crate) fn listen_for_the_settings(&mut self) {
        if self.settings_news.is_some() {
            return;
        }
        let Some((folder, waker)) = self.keeper.folder().zip(self.waker.clone()) else {
            return;
        };
        let news = Arc::new(AtomicBool::new(false));
        let tells = Arc::clone(&news);
        let heard = move || {
            tells.store(true, Ordering::Release);
            waker.send_event(()).is_ok()
        };
        if let Err(why) = viewer_host::kept_settings::watch::watch(folder.to_path_buf(), heard) {
            viewer_host::tell!(
                "note: what another window changes of the settings is not heard here: {why}"
            );
        }
        self.settings_news = Some(news);
    }

    /// The loop was woken: another window's change is taken in, where there is one.
    pub(crate) fn hear_the_settings(&mut self) {
        let news = self
            .settings_news
            .as_ref()
            .is_some_and(|news| news.swap(false, Ordering::AcqRel));
        if !news {
            return;
        }
        for value in self.keeper.read_again() {
            self.setting_holds(&value);
        }
        if self.menu.shown {
            self.menu.refill(self.settings_pages(self.menu.which()));
            self.redraw();
        }
    }
}
