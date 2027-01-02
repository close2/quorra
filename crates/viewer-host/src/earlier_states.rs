//! *Earlier States…*: the list of the states a file was saved in, in the words every window shows
//! (ADR 11332). The states are [`viewer_core::Viewer::earlier_states`]'s.

use viewer_core::{Did, EarlierState, Listed};

use crate::list_dialogue::{ListAnswer, ListAsked, ListRow, Role};

/// What the list is called.
pub const TITLE: &str = "Earlier States";

/// What stands over it.
pub const ABOUT: &str = "Each save added to this file and took nothing out, so it still holds what it \
                         was before. An earlier state opens in a tab of its own, to be read.";

/// What its button says.
pub const OPEN: &str = "Open";

/// Why the entry is grey for a file that was written once.
pub const ONLY_ONE: &str =
    "This file has no earlier state: nothing was added to it since it was made.";

/// The dialogue as a window shows it, the newest state first.
#[must_use]
pub fn asked(listed: &Listed) -> ListAsked {
    ListAsked {
        title: TITLE.to_owned(),
        about: vec![ABOUT.to_owned()],
        rows: rows(listed),
        go: OPEN.to_owned(),
        other: None,
        people: None,
        pages: None,
    }
}

/// The state that the answer opens, of a file that has `many`: the newest is the first row.
#[must_use]
pub fn answered(answer: &ListAnswer, many: usize) -> Option<usize> {
    many.checked_sub(answer.row.saturating_add(1))
}

/// The rows, the newest first.
fn rows(listed: &Listed) -> Vec<ListRow> {
    let mut rows: Vec<ListRow> = listed
        .states
        .iter()
        .enumerate()
        .map(|(place, state)| row(state, place == 0))
        .collect();
    if listed.older > 0
        && let Some(oldest) = rows.last_mut()
    {
        oldest.sentence = format!(
            "{} {} older states are in the file and not in this list.",
            oldest.sentence, listed.older
        );
    }
    rows
}

fn row(state: &EarlierState, newest: bool) -> ListRow {
    let number = state.state.saturating_add(1);
    let day = crate::panel::stamp(state.at, None);
    let title = match (day, newest) {
        (Some(day), true) => format!("{number}: {day}, the file as it is on the disk"),
        (Some(day), false) => format!("{number}: {day}"),
        (None, true) => format!("{number}: the file as it is on the disk"),
        (None, false) => format!("{number}: no date"),
    };
    let sentence = match (&state.did, state.state) {
        (Some(did), _) => what(did),
        (None, 0) => "The file as it was first made.".to_owned(),
        (None, _) => "What was changed cannot be said.".to_owned(),
    };
    ListRow {
        title,
        sentence,
        role: Role::Choice,
        further: false,
    }
}

/// What a save did, in one sentence.
fn what(did: &Did) -> String {
    let count = |many: usize, one: &str, more: &str| match many {
        0 => None,
        1 => Some(format!("one {one}")),
        many => Some(format!("{many} {more}")),
    };
    let (before, after) = did.pages;
    let mut said: Vec<String> = Vec::new();
    said.extend(did.signed.then(|| "it was signed".to_owned()));
    said.extend(
        count(after.saturating_sub(before), "page", "pages").map(|pages| format!("{pages} added")),
    );
    said.extend(
        count(before.saturating_sub(after), "page", "pages")
            .map(|pages| format!("{pages} taken out")),
    );
    said.extend(count(did.pages_changed, "page", "pages").map(|pages| format!("{pages} changed")));
    said.extend(count(did.notes_added, "note", "notes").map(|notes| format!("{notes} added")));
    said.extend(count(did.notes_changed, "note", "notes").map(|notes| format!("{notes} changed")));
    said.extend(
        count(did.notes_removed, "note", "notes").map(|notes| format!("{notes} taken out")),
    );
    said.extend(count(did.fields, "field", "fields").map(|fields| format!("{fields} filled in")));
    said.extend(did.about.then(|| "title or author changed".to_owned()));
    if said.is_empty() {
        return "Nothing that shows on a page.".to_owned();
    }
    let mut sentence = said.join(", ");
    if let Some(first) = sentence.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    sentence.push('.');
    sentence
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(state: usize, did: Option<Did>) -> EarlierState {
        EarlierState {
            state,
            at: pdf_syntax::Date::parse("D:20260202110000Z"),
            did,
        }
    }

    /// The newest is named as the file itself, the first as how it was made, and each save by what it
    /// did, in words.
    #[test]
    fn a_row_says_which_when_and_what() {
        let did = Did {
            pages: (2, 3),
            notes_added: 1,
            fields: 2,
            signed: true,
            ..Did::default()
        };
        let rows = rows(&Listed {
            states: vec![
                state(2, Some(did)),
                state(1, Some(Did::default())),
                state(0, None),
            ],
            older: 0,
        });
        let last = ListAnswer {
            row: 2,
            ..ListAnswer::default()
        };
        assert_eq!(
            answered(&last, 3),
            Some(0),
            "the last row is the first state"
        );
        assert!(rows[0].title.starts_with("3: "), "{}", rows[0].title);
        assert!(rows[0].title.contains("on the disk"));
        assert!(rows[1].title.contains("2026"), "{}", rows[1].title);
        let said: Vec<&str> = rows.iter().map(|row| row.sentence.as_str()).collect();
        assert_eq!(
            said,
            [
                "It was signed, one page added, one note added, 2 fields filled in.",
                "Nothing that shows on a page.",
                "The file as it was first made.",
            ]
        );
    }

    /// States that were not read are counted.
    #[test]
    fn what_is_not_listed_is_said() {
        let rows = rows(&Listed {
            states: vec![state(150, None)],
            older: 50,
        });
        assert!(
            rows[0].sentence.contains("50 older"),
            "{}",
            rows[0].sentence
        );
    }
}
