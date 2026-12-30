//! The dialogue of settings as the C++ side draws it (ADR 11346): `viewer_host::settings_dialogue`'s
//! pages, and what a person did in a row of them.

use viewer_host::native_window::NativeWindow as _;
use viewer_host::settings_dialogue::{Given, Holds, Page, Row, TextKind, Which};

use super::Host;
use crate::bridge::ffi::{QtSettings, QtSettingsPage, QtSettingsRow};

/// The dialogue of the document in front, or the one of every document.
const fn which(document: bool) -> Which {
    if document {
        Which::ThisDocument
    } else {
        Which::Settings
    }
}

impl Host {
    /// The dialogue as it stands now.
    pub(crate) fn settings_dialogue(&mut self, document: bool) -> QtSettings {
        let which = which(document);
        let (back, back_tip) = which.back();
        // not a repair: a dialogue that leads nowhere has no button for it.
        let (leads, leads_to) = which.leads().unwrap_or_default();
        QtSettings {
            title: which.title().to_owned(),
            back: back.to_owned(),
            back_tip: back_tip.to_owned(),
            leads: leads.to_owned(),
            leads_to,
            choose: viewer_host::settings_dialogue::CHOOSE.to_owned(),
            choose_title: viewer_host::settings_dialogue::CHOOSE_TITLE.to_owned(),
            pages: self.settings_pages(which).iter().map(page).collect(),
        }
    }

    /// The dialogue goes up: what the levels are asked about is the document in front.
    pub(crate) fn settings_go_up(&mut self, document: bool) {
        self.settings_offered(which(document));
    }

    /// The person chose the word at `at`, moved the switch to `at`, or wrote `text`, in the row at `row`
    /// of the page at `page`: why it was not taken, or nothing.
    pub(crate) fn setting_done(
        &mut self,
        document: bool,
        page: usize,
        row: usize,
        at: usize,
        text: &str,
    ) -> String {
        let which = which(document);
        let pages = self.settings_pages(which);
        let Some(row) = pages.get(page).and_then(|page| page.rows.get(row)) else {
            return String::new();
        };
        let given = match &row.holds {
            Holds::Choice { .. } => Given::Word(at),
            Holds::Switch(_) => Given::Switch(at != 0),
            // Left as it was shown, which is nothing written.
            Holds::Text { text: shown, .. } if shown == text.trim() => return String::new(),
            Holds::Text { .. } => Given::Text(text),
        };
        // not a repair: nothing refused has nothing to say.
        self.setting_given(which, row.name, given)
            .err()
            .unwrap_or_default()
    }

    /// The page at `page` as it was before anybody changed it.
    pub(crate) fn settings_as_delivered(&mut self, document: bool, page: usize) {
        self.page_as_delivered(which(document), page);
    }

    /// The folder in which another window's changes appear, empty for a window that keeps none.
    pub(crate) fn settings_folder(&self) -> String {
        self.state
            .keeper
            .folder()
            .map_or_default(|folder| folder.to_string_lossy().into_owned())
    }

    /// A sentence of the dialogue's goes to the window's line.
    pub(crate) fn settings_say(&mut self, said: &str) {
        self.say(said);
    }

    /// Something in that folder changed.
    pub(crate) fn settings_folder_changed(&mut self) {
        self.settings_heard();
    }
}

fn page(page: &Page) -> QtSettingsPage {
    QtSettingsPage {
        title: page.title.to_owned(),
        rows: page.rows.iter().map(row).collect(),
    }
}

fn row(row: &Row) -> QtSettingsRow {
    // not a repair: a row under no heading of its own has none.
    let (heading, heading_sentence) = row.under.unwrap_or_default();
    let mut shown = QtSettingsRow {
        heading: heading.to_owned(),
        heading_sentence: heading_sentence.to_owned(),
        title: row.title.to_owned(),
        sentence: row.sentence.to_owned(),
        description: row.description(),
        kind: 0,
        words: Vec::new(),
        chosen: 0,
        on: false,
        text: String::new(),
        empty: String::new(),
        value: row.value().to_owned(),
        fixed: row.fixed.clone().unwrap_or_default(),
    };
    match &row.holds {
        Holds::Choice { words, chosen } => {
            shown.words.clone_from(words);
            shown.chosen = *chosen;
        }
        Holds::Switch(on) => {
            shown.kind = 1;
            shown.on = *on;
        }
        Holds::Text { text, kind, empty } => {
            shown.kind = match kind {
                TextKind::Words => 2,
                TextKind::Number => 3,
                TextKind::Folder => 4,
            };
            shown.text.clone_from(text);
            (*empty).clone_into(&mut shown.empty);
        }
    }
    shown
}
