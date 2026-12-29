//! The reader's levels in this window: a document's restrictions in the window's scope and the
//! open document's (`CLAUDE.md` principle 3, ADR 1145), and the machine-side policies — a form
//! sent to a server, a launched document and a media clip handed to this machine's own program, a
//! link's address handed to its opener, and a file a document names opened beside it.
//!
//! The menu is `viewer_host::Restrictions`' own, the one every other window draws: a restriction
//! chosen here is `Restrictions::chose`'s command sent to the worker, which computes the verdicts
//! (ADR 3042); an act chosen here is a level this side reads, with no round trip to the worker.

use viewer_host::{Act, ActLevel, Restrictions, Row};
use winit::keyboard::{Key, NamedKey};

use super::Host;

/// The acts this window performs itself, and therefore the ones whose levels it offers (ADR
/// 1190's rule: a host owes the control for an operation exactly when it can perform it). §O.2.1's
/// embedded document is refused at every level here (`arguments::not_carried`) and a script's
/// level is pinned (`doc/questions/A193`); neither is offered as a choice this window would not
/// obey.
const OFFERED: [Act; 5] = [
    Act::Submitting,
    Act::LaunchedDocuments,
    Act::HandingMedia,
    Act::OpeningLinks,
    Act::OpeningRemote,
];

impl Host {
    /// Every level this window holds, as the one value the other windows hold them in.
    fn standing(&self) -> Restrictions {
        let mut standing = Restrictions::new(self.restrictions)
            .with(ActLevel::Submissions(self.submissions))
            .with(ActLevel::LaunchedDocuments(self.launched_documents))
            .with(ActLevel::MediaFiles(self.media_files))
            .with(ActLevel::Links(self.links))
            .with(ActLevel::RemoteDocuments(self.remote_documents));
        standing.depart(self.departures);
        standing
    }

    /// `Restrictions::rows`' two scopes whole and its machine heading, then the acts in
    /// [`OFFERED`].
    pub(super) fn permissions_rows(&self) -> Vec<Row> {
        let standing = self.standing();
        let mut rows = Vec::new();
        for row in standing.rows() {
            let machine = matches!(row, Row::Machine { .. });
            rows.push(row);
            if machine {
                break;
            }
        }
        for act in OFFERED {
            rows.extend(standing.act_rows(act));
        }
        rows
    }

    /// The menu's own keys while it is up, and the letter that puts it up, ahead of the wait: a menu
    /// choice never waits on the worker.
    ///
    /// **`r` waits as `q` does while it is not known whether a field has the keyboard** (ADR 10371), and
    /// then is the field's, or the menu's by [`Self::menu_letter`].
    pub(super) fn permissions_key(&mut self, key: &Key) -> bool {
        if self.typing.is_some() || (!self.permissions.shown && self.may_be_a_fields()) {
            return false;
        }
        if self.menu_letter(key) {
            return true;
        }
        if !self.permissions.shown {
            return false;
        }
        match key {
            Key::Named(NamedKey::Escape) => self.permissions.hide(),
            Key::Named(NamedKey::ArrowDown) => {
                self.permissions.move_by(1);
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.permissions.move_by(-1);
            }
            Key::Named(NamedKey::Enter) => self.permissions_choose(),
            _ => {}
        }
        self.card_changed();
        true
    }

    /// The letter that puts the menu up and takes it down.
    pub(super) fn menu_letter(&mut self, key: &Key) -> bool {
        if !matches!(key.as_ref(), Key::Character("r" | "R")) {
            return false;
        }
        self.show_the_permissions();
        true
    }

    /// The menu goes up or down.
    pub(super) fn show_the_permissions(&mut self) {
        if self.can_draw_a_card() {
            self.permissions.toggle(self.permissions_rows());
            self.card_changed();
        }
    }

    fn permissions_choose(&mut self) {
        if let Some(chose) = self.permissions.chosen() {
            // A restriction's level: the arithmetic is `Restrictions::chose`'s, and the worker is
            // told, because it is the worker that answers filling, saving, selecting and copying.
            let mut standing = self.standing();
            let command = standing.chose(chose);
            self.restrictions = standing.window();
            self.departures = standing.document();
            self.dispatch(command);
            viewer_host::say!("{}", viewer_host::chosen(chose));
            if let Some(value) = viewer_host::kept_settings::Value::of_a_choice(chose) {
                self.keep(value);
            }
        } else if let Some(chosen) = self.permissions.act_level() {
            match chosen {
                ActLevel::Submissions(level) => self.submissions = level,
                ActLevel::LaunchedDocuments(level) => self.launched_documents = level,
                ActLevel::MediaFiles(level) => self.media_files = level,
                ActLevel::Links(level) => self.links = level,
                ActLevel::RemoteDocuments(level) => self.remote_documents = level,
                // Not in `OFFERED`, so not on the card.
                ActLevel::EmbeddedDocuments(_)
                | ActLevel::Scripts(_)
                | ActLevel::ImportedData(_)
                | ActLevel::FullScreen(_)
                | ActLevel::PrintLosses(_) => {
                    return;
                }
            }
            viewer_host::say!("{}", viewer_host::act_chosen(chosen));
            self.keep(viewer_host::kept_settings::Value::Act(chosen));
        } else {
            return;
        }
        self.permissions.refill(self.permissions_rows());
    }

    pub(super) fn permissions_pointer(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let extent = window.inner_size();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale is a small ratio"
        )]
        let scale = window.scale_factor() as f32;
        if self
            .permissions
            .press(self.cursor, extent.width, extent.height, scale)
        {
            self.permissions_choose();
            self.redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_model::restriction::Operation;
    use std::{path::PathBuf, time::Instant};
    use viewer_core::{Command, RestrictionLevel, RestrictionPolicy, RestrictionScope};
    use viewer_host::{Chose, Scope};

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

    /// Moves the card's keyboard down until it is on `wanted`, and answers whether it got there.
    fn walk_to(host: &mut Host, wanted: Chose) -> bool {
        loop {
            if host.permissions.chosen() == Some(wanted) {
                return true;
            }
            if !host.permissions.move_by(1) {
                return false;
            }
        }
    }

    /// The card holds what `Restrictions::rows` offers in both scopes: every operation, its
    /// four levels, and under the document scope the way back (ADRs 1145, 7221).
    #[test]
    fn the_card_offers_every_operation_in_both_scopes() {
        let host = a_host();
        let rows = host.permissions_rows();
        for scope in Scope::ALL {
            for operation in RestrictionPolicy::OPERATIONS {
                let offered = rows
                    .iter()
                    .filter(|row| {
                        matches!(row, Row::Level(entry)
                            if entry.chose.scope == scope && entry.chose.operation == operation)
                    })
                    .count();
                let owed = if scope == Scope::Document { 5 } else { 4 };
                assert_eq!(offered, owed, "{scope:?} {operation:?}");
            }
        }
        let acts: Vec<ActLevel> = rows
            .iter()
            .filter_map(|row| match row {
                Row::ActLevel(entry) => Some(entry.level),
                _ => None,
            })
            .collect();
        assert_eq!(
            acts.len(),
            OFFERED.len() * 4,
            "four levels of each act offered"
        );
        assert!(
            acts.iter()
                .any(|level| matches!(level, ActLevel::Submissions(_)))
        );
        assert!(
            !acts.iter().any(|level| matches!(
                level,
                ActLevel::EmbeddedDocuments(_) | ActLevel::Scripts(_)
            )),
            "no level this window would not obey"
        );
    }

    /// Choosing `copy: ask` in the window's scope sets the window's level and sends
    /// `Command::Restrict` with it to the worker; a worker started again is told it too.
    #[test]
    fn a_window_level_chosen_on_the_card_reaches_the_worker() {
        let mut host = a_host();
        let _open = opening(&mut host);
        assert!(host.permissions_key(&Key::Character("r".into())));
        let wanted = Chose {
            scope: Scope::Window,
            operation: Operation::Extract,
            level: Some(RestrictionLevel::Ask),
        };
        assert!(walk_to(&mut host, wanted), "copy: ask is on the card");
        assert!(host.permissions_key(&Key::Named(NamedKey::Enter)));
        assert_eq!(
            host.restrictions.level(Operation::Extract),
            RestrictionLevel::Ask
        );
        let sent: Vec<String> = host.held.iter().map(|held| format!("{held:?}")).collect();
        let expected = format!(
            "{:?}",
            Command::Restrict(RestrictionScope::Window(
                RestrictionPolicy::default().with(Operation::Extract, RestrictionLevel::Ask)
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
        assert!(
            host.permissions.shown,
            "the card stays up for the next choice"
        );
    }

    /// Choosing a level for this document only departs from the window's, crosses as the
    /// document scope's command, can be taken back, and goes when a document opens.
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

    #[test]
    fn a_document_level_departs_and_goes_with_the_document() {
        let mut host = a_host();
        let _open = opening(&mut host);
        host.permissions_key(&Key::Character("r".into()));
        let on = Chose {
            scope: Scope::Document,
            operation: Operation::FillInForm,
            level: Some(RestrictionLevel::On),
        };
        assert!(walk_to(&mut host, on));
        host.permissions_key(&Key::Named(NamedKey::Enter));
        assert_eq!(
            host.departures.level(Operation::FillInForm),
            Some(RestrictionLevel::On)
        );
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
        // INHERIT, the fifth entry under the document scope, takes the departure back.
        let inherit = Chose { level: None, ..on };
        assert!(walk_to(&mut host, inherit));
        host.permissions_key(&Key::Named(NamedKey::Enter));
        assert!(!host.departures.departs());
        host.permissions_key(&Key::Named(NamedKey::Escape));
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

    #[test]
    fn launch_menu_changes_the_policy_without_a_worker() {
        let mut host = a_host();
        assert!(host.permissions_key(&Key::Character("r".into())));
        assert!(host.permissions.shown);
        // Down past the two scopes to the machine's acts, the first of which is a submission.
        while host.permissions.act_level().is_none() {
            assert!(host.permissions.move_by(1), "the acts follow the scopes");
        }
        assert_eq!(host.submissions, viewer_host::Submissions::Ask);
        for level in viewer_host::Submissions::ALL {
            assert!(host.permissions_key(&Key::Named(NamedKey::Enter)));
            assert_eq!(host.submissions, level);
            host.permissions_key(&Key::Named(NamedKey::ArrowDown));
        }
        for level in viewer_host::LaunchedDocuments::ALL {
            assert!(host.permissions_key(&Key::Named(NamedKey::Enter)));
            assert_eq!(host.launched_documents, level);
            host.permissions_key(&Key::Named(NamedKey::ArrowDown));
        }
        // The media level's four follow the launch's, `ask` standing until one is chosen
        // (ADR 3201).
        assert_eq!(host.media_files, viewer_host::MediaFiles::Ask);
        for level in viewer_host::MediaFiles::ALL {
            assert!(host.permissions_key(&Key::Named(NamedKey::Enter)));
            assert_eq!(host.media_files, level);
            host.permissions_key(&Key::Named(NamedKey::ArrowDown));
        }
        // A link's four and a file beside's four follow, each `ask` until one is chosen, so a
        // window started with no command line can still refuse either (ADR 6693).
        assert_eq!(host.links, viewer_host::Links::Ask);
        for level in viewer_host::Links::ALL {
            assert!(host.permissions_key(&Key::Named(NamedKey::Enter)));
            assert_eq!(host.links, level);
            host.permissions_key(&Key::Named(NamedKey::ArrowDown));
        }
        assert_eq!(host.remote_documents, viewer_host::RemoteDocuments::Ask);
        for level in viewer_host::RemoteDocuments::ALL {
            assert!(host.permissions_key(&Key::Named(NamedKey::Enter)));
            assert_eq!(host.remote_documents, level);
            host.permissions_key(&Key::Named(NamedKey::ArrowDown));
        }
        assert_eq!(
            host.launched_documents,
            viewer_host::LaunchedDocuments::Open,
            "choosing a media level leaves the launch's"
        );
        assert_eq!(host.media_files, viewer_host::MediaFiles::Open);
        assert_eq!(
            host.restrictions,
            RestrictionPolicy::default(),
            "an act's level leaves the restrictions"
        );
        host.permissions_key(&Key::Named(NamedKey::Escape));
        assert!(!host.permissions.shown);
    }
}
