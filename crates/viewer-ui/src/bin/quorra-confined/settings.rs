//! The settings, and what this document may do, on cards of this window's own (ADR 11346), and a setting
//! that changes: from a card, from what is read once page one is up, and from another window.
//!
//! **A choice never waits on the worker.** A restriction chosen here is `Restrictions::chose`'s command,
//! sent to the worker, which computes the verdicts (ADR 3042); what the worker's viewer has to know of the
//! other settings crosses as a command too; an act's level is read on this side.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use viewer_host::kept_settings::{Name, Value};
use viewer_host::settings_dialogue::{
    Page, Which, answered, chosen_for_the_document, of_the_document, pages,
};
use viewer_host::{Act, ActLevel, Chose, Restrictions, Scope};
use viewer_ui::chrome::{Done, SettingsPress};
use winit::event::MouseScrollDelta;
use winit::keyboard::Key;

use crate::Host;
use crate::exchange::Woken;

/// Why this window cannot do what a setting is about, where it cannot.
///
/// §O.2.1's embedded document is refused at every level here (`arguments::not_carried`) and a script's
/// level is pinned (`doc/questions/A193`); neither is offered as a choice this window would not obey.
const fn cannot(name: Name) -> Option<&'static str> {
    match name {
        Name::Act(Act::OpeningEmbedded) => {
            Some("This window opens no second document, so it never opens one held in another.")
        }
        Name::Act(Act::RunningScripts) => Some("This window never runs a document's scripts."),
        Name::Act(Act::ImportingData) => Some("This window reads no other file into a form."),
        Name::Act(Act::EnteringFullScreen) => Some("This window has no full screen."),
        Name::EarlierText => Some("This window does not say this."),
        Name::RememberFiles => Some("This window does not remember files."),
        Name::Typing => Some("This window makes no new file the language would go into."),
        _ => None,
    }
}

impl Host {
    /// The levels of a document's restrictions, as the one value the other windows hold them in.
    fn standing(&self) -> Restrictions {
        let mut standing = Restrictions::new(self.restrictions);
        standing.depart(self.departures);
        standing
    }

    fn settings_pages(&self, which: Which) -> Vec<Page> {
        match which {
            Which::Settings => pages(&self.keeper, cannot),
            Which::ThisDocument => of_the_document(self.standing()),
        }
    }

    /// Puts `which` up at the page at `page`.
    pub(super) fn put_up_the_settings(&mut self, which: Which, page: usize) {
        if !self.can_draw_a_card() {
            return;
        }
        self.read_the_rest_of_the_settings();
        self.commands.search.shown = false;
        let pages = self.settings_pages(which);
        self.settings.show(which, pages, page);
        self.card_changed();
    }

    /// The card's own keys while it is up, and the keys that put it up, ahead of the wait.
    ///
    /// **`r` waits as `q` does while it is not known whether a field has the keyboard** (ADR 10371), and
    /// then is the field's, or the card's by [`Self::restrictions_letter`].
    pub(super) fn settings_key(&mut self, key: &Key) -> bool {
        if self.settings.shown {
            let shift = self.modifiers.shift_key();
            let did = self.settings.key(&key.as_ref(), shift);
            self.settings_pressed(did);
            return true;
        }
        if matches!(
            self.meaning(&key.as_ref()),
            Some(viewer_host::Meaning::Window(
                viewer_host::WindowAct::Preferences
            ))
        ) {
            self.put_up_the_settings(Which::Settings, 0);
            return true;
        }
        self.typing.is_none() && !self.may_be_a_fields() && self.restrictions_letter(key)
    }

    /// The letter that puts up what this document may do.
    pub(super) fn restrictions_letter(&mut self, key: &Key) -> bool {
        if !matches!(key.as_ref(), Key::Character("r" | "R")) {
            return false;
        }
        self.put_up_the_settings(Which::ThisDocument, 0);
        true
    }

    /// A press while the card is up.
    pub(super) fn pressed_the_settings(&mut self) {
        let Some((extent, chrome)) = self
            .window
            .as_ref()
            .map(|window| window.inner_size())
            .zip(self.chrome.as_ref())
        else {
            return;
        };
        let window = (extent.width, extent.height, self.scale());
        let did = self.settings.press(chrome, self.cursor, window);
        self.settings_pressed(did);
    }

    /// The wheel while the card is up.
    pub(super) fn wheel_the_settings(&mut self, delta: MouseScrollDelta) {
        let (_, by) = viewer_ui::winit_input::wheel_travel(delta, self.scale()).distance();
        let did = self.settings.wheel(by < 0.0);
        self.settings_pressed(did);
    }

    fn settings_pressed(&mut self, did: SettingsPress) {
        let which = self.settings.which();
        match did {
            SettingsPress::Nothing => return,
            SettingsPress::Moved | SettingsPress::Closed => {}
            SettingsPress::Did(name, done) => {
                if let Err(why) = self.setting_done(which, name, &done) {
                    match done {
                        Done::Text(written) => self.settings.refuse(written, why),
                        Done::Word(_) | Done::Switch(_) => viewer_host::say!("note: {why}"),
                    }
                }
                self.settings.refill(self.settings_pages(which));
            }
            SettingsPress::Back(page) => {
                self.page_as_delivered(which, page);
                self.settings.refill(self.settings_pages(which));
            }
            SettingsPress::Leads(page) => self.put_up_the_settings(Which::Settings, page),
        }
        self.card_changed();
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
                    self.setting_holds(&value);
                    self.keep(value);
                }
            }
            Which::ThisDocument => {
                if let Some(chose) = chosen_for_the_document(self.standing(), name, done.given()) {
                    self.level_chosen(chose);
                }
            }
        }
        Ok(())
    }

    /// A level a person chose for this document.
    fn level_chosen(&mut self, chose: Chose) {
        self.level_holds(chose);
        viewer_host::say!("{}", viewer_host::chosen(chose));
    }

    /// The arithmetic is `Restrictions::chose`'s, and the worker is told, because it is the worker that
    /// answers filling, saving, selecting and copying.
    fn level_holds(&mut self, chose: Chose) {
        let mut standing = self.standing();
        let command = standing.chose(chose);
        self.restrictions = standing.window();
        self.departures = standing.document();
        self.dispatch(command);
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
                        self.setting_holds(&value);
                        self.keep(value);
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
    pub(super) fn setting_holds(&mut self, value: &Value) {
        let scripts = self.reader.scripts;
        value.put(&mut viewer_host::Settings::default(), &mut self.reader);
        // Pinned here whatever another window's level is (`doc/questions/A193`).
        self.reader.scripts = scripts;
        match value {
            Value::Restriction(operation, level) => {
                return self.level_holds(Chose {
                    scope: Scope::Window,
                    operation: *operation,
                    level: Some(*level),
                });
            }
            Value::Act(ActLevel::Submissions(level)) => self.submissions = *level,
            Value::Act(ActLevel::LaunchedDocuments(level)) => self.launched_documents = *level,
            Value::Act(ActLevel::MediaFiles(level)) => self.media_files = *level,
            Value::Act(ActLevel::Links(level)) => self.links = *level,
            Value::Act(ActLevel::RemoteDocuments(level)) => self.remote_documents = *level,
            Value::Act(ActLevel::PrintLosses(level)) => self.print_losses = *level,
            // What this window never does ([`cannot`]).
            Value::Act(_) => return,
            _ => {}
        }
        let (commands, refused) = value.commands(&self.reader);
        for refused in refused {
            viewer_host::say!("note: {refused}");
        }
        for command in commands {
            self.dispatch(command);
        }
    }

    /// Page one is up: from now on this window hears what another one changes (ADR 11347).
    pub(super) fn listen_for_the_settings(&mut self) {
        if self.settings_news.is_some() {
            return;
        }
        let Some((folder, waker)) = self.keeper.folder().zip(self.waker.clone()) else {
            return;
        };
        let news = Arc::new(AtomicBool::new(false));
        let tells = Arc::clone(&news);
        let heard = move || {
            // Several changes before the loop looks are one look.
            tells.swap(true, Ordering::AcqRel) || waker.send_event(Woken::Settings).is_ok()
        };
        if let Err(why) = viewer_host::kept_settings::watch::watch(folder.to_path_buf(), heard) {
            viewer_host::say!(
                "note: what another window changes of the settings is not heard here: {why}"
            );
        }
        self.settings_news = Some(news);
    }

    /// Another window's change is taken in.
    pub(super) fn hear_the_settings(&mut self) {
        if let Some(news) = &self.settings_news {
            news.store(false, Ordering::Release);
        }
        for value in self.keeper.read_again() {
            self.setting_holds(&value);
        }
        if self.settings.shown {
            self.settings
                .refill(self.settings_pages(self.settings.which()));
            self.card_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_model::restriction::Operation;
    use std::{path::PathBuf, time::Instant};
    use viewer_core::{Command, RestrictionLevel, RestrictionPolicy, RestrictionScope};
    use winit::keyboard::NamedKey;

    fn a_host() -> Host {
        Host::new(
            PathBuf::from("unopened.pdf"),
            0,
            true,
            false,
            Instant::now(),
        )
    }

    /// An open that has not finished until the sender is dropped, so a command is held in order
    /// rather than sent: what is held is what goes over the wire next.
    fn opening(host: &mut Host) -> std::sync::mpsc::Sender<()> {
        let (tell, told) = std::sync::mpsc::channel::<()>();
        host.opening = Some(viewer_host::Loading::start(move || {
            let _ = told.recv();
            Err("no worker in a test".to_owned())
        }));
        tell
    }

    /// Moves the keys down to the row of `name`.
    fn walk_to(host: &mut Host, name: Name) {
        let which = host.settings.which();
        let mut pages = host.settings_pages(which);
        let page = pages
            .iter()
            .position(|page| page.rows.iter().any(|row| row.name == name))
            .expect("the row's page");
        let rows = pages.swap_remove(page).rows;
        host.put_up_the_settings(which, page);
        let at = rows
            .iter()
            .position(|row| row.name == name)
            .expect("the row");
        for _ in 0..at {
            assert!(host.settings_key(&Key::Named(NamedKey::ArrowDown)));
        }
    }

    /// The level after the one a setting has reaches the worker by the settings card, and a worker
    /// started again is told it too.
    #[test]
    fn a_window_level_chosen_on_the_card_reaches_the_worker() {
        let mut host = a_host();
        let _open = opening(&mut host);
        host.put_up_the_settings(Which::Settings, 0);
        walk_to(&mut host, Name::Restriction(Operation::Extract));
        assert!(host.settings_key(&Key::Named(NamedKey::Enter)));
        let level = host.restrictions.level(Operation::Extract);
        assert_ne!(level, RestrictionLevel::Off);
        let sent: Vec<String> = host.held.iter().map(|held| format!("{held:?}")).collect();
        let expected = format!(
            "{:?}",
            Command::Restrict(RestrictionScope::Window(
                RestrictionPolicy::default().with(Operation::Extract, level)
            ))
        );
        assert!(
            sent.iter().any(|held| held.contains(&expected)),
            "{sent:?} carries {expected}"
        );
        assert_eq!(
            format!("{:?}", host.restrict()),
            expected,
            "what a new worker is told before its document"
        );
        assert!(host.settings.shown, "the card stays up for the next choice");
    }

    /// The levels the reader set on the card's document scope survive a crashed worker: the
    /// restart reopens the same document, and its `Opened` tells the new worker the departures
    /// again rather than forgetting them as a newly opened document's (ADR 7254). The document
    /// after it opens at the window's levels, as before.
    #[test]
    fn a_restart_carries_the_documents_departures_to_the_new_worker() {
        let mut host = a_host();
        host.departures = host
            .departures
            .with(Operation::FillInForm, Some(RestrictionLevel::On));
        let departed = host.departures;
        host.died(&viewer_confined::ConfinedError::WorkerDied {
            detail: "killed by signal 6".to_owned(),
        });
        assert!(host.resume.is_some(), "a restart is owed");
        let _open = opening(&mut host);
        host.event(viewer_core::Event::Opened {
            document: viewer_core::DocumentId(0),
            pages: 1,
        });
        assert_eq!(host.departures, departed, "the reader's levels are kept");
        let held = format!("{:?}", host.held);
        assert!(
            held.contains(&format!(
                "{:?}",
                Command::Restrict(RestrictionScope::Document(departed))
            )),
            "the new worker is told them: {held}"
        );
        host.event(viewer_core::Event::Opened {
            document: viewer_core::DocumentId(0),
            pages: 1,
        });
        assert!(
            !host.departures.departs(),
            "the next document opens at the window's levels"
        );
    }

    /// Choosing a level for this document only departs from the window's, crosses as the document
    /// scope's command, can be taken back, and goes when a document opens.
    #[test]
    fn a_document_level_departs_and_goes_with_the_document() {
        let mut host = a_host();
        let _open = opening(&mut host);
        assert!(host.settings_key(&Key::Character("r".into())));
        let row = Name::Restriction(Operation::FillInForm);
        walk_to(&mut host, row);
        host.settings_key(&Key::Named(NamedKey::ArrowRight));
        assert!(host.departures.level(Operation::FillInForm).is_some());
        assert_eq!(
            host.restrictions,
            RestrictionPolicy::default(),
            "the window's levels are left where they were"
        );
        let held = format!("{:?}", host.held);
        assert!(
            held.contains(&format!(
                "{:?}",
                Command::Restrict(RestrictionScope::Document(host.departures))
            )),
            "{held}"
        );
        // The word before the levels is the setting's again.
        host.settings_key(&Key::Named(NamedKey::ArrowLeft));
        assert!(!host.departures.departs());
        assert!(host.settings_key(&Key::Character("r".into())));
        assert!(
            !host.settings.shown,
            "the letter that put it up takes it down"
        );
        host.departures = host
            .departures
            .with(Operation::Save, Some(RestrictionLevel::Ask));
        host.event(viewer_core::Event::Opened {
            document: viewer_core::DocumentId(0),
            pages: 1,
        });
        assert!(
            !host.departures.departs(),
            "a document opens at the window's levels, as the core's `Open` does"
        );
    }

    /// Each act this window does has its four levels, held at once without a word to the worker, so a
    /// window started with no command line can still refuse any (ADR 6693); and what it never does is a
    /// row with its reason.
    #[test]
    fn an_act_s_level_changes_without_a_worker() {
        let mut host = a_host();
        host.put_up_the_settings(Which::Settings, 0);
        let mut changed = Vec::new();
        for act in Act::ALL {
            walk_to(&mut host, Name::Act(act));
            let of = |host: &Host| {
                (
                    host.submissions,
                    host.launched_documents,
                    host.media_files,
                    host.links,
                    host.remote_documents,
                    host.print_losses,
                )
            };
            let before = of(&host);
            host.settings_key(&Key::Named(NamedKey::ArrowRight));
            if of(&host) == before {
                assert!(cannot(Name::Act(act)).is_some(), "{act:?}");
            } else {
                changed.push(act);
            }
            for _ in 0..3 {
                host.settings_key(&Key::Named(NamedKey::ArrowRight));
            }
            assert_eq!(of(&host), before, "{act:?}: four levels");
        }
        assert_eq!(changed.len(), 6, "{changed:?}");
        assert_eq!(host.restrictions, RestrictionPolicy::default());
        assert!(
            !host
                .held
                .iter()
                .any(|held| format!("{held:?}").contains("Restrict"))
        );
    }
}
