//! What a person is told of changes that were not saved.

use std::time::{Duration, SystemTime};

use super::{Fits, Found};
use crate::message_line::{Saying, about};

/// What is offered for `found`, as of `now`.
pub(super) fn offered(found: &Found, now: SystemTime) -> Saying {
    // not a repair: a clock set back since says no time that has passed, and a moment ago is said.
    let when = ago(now.duration_since(found.at).unwrap_or_default());
    let list = match &found.list {
        Ok(list) => list,
        Err(why) => return about::left_unsaved(
            format!("Changes from {when} were not saved, and cannot be put back."),
            match why {
                super::Unreadable::Damaged => {
                    "What was written down of them is damaged. Half of it could be put back wrongly, so \
                     nothing of it is."
                }
                super::Unreadable::OfAnotherVersion => {
                    "Another version of this program wrote them down, and this one cannot be sure to make \
                     the same changes from it. The version that wrote it can put them back."
                }
            }
            .to_owned(),
            None,
        ),
    };
    let changes = list.changes();
    let (count, were) = (counted(changes), if changes == 1 { "was" } else { "were" });
    let mut longer = list
        .names()
        .map_or_else(String::new, |names| format!("Not saved: {names}. "));
    let sentence = match found.fits {
        Fits::Changed => {
            longer.push_str(
                "The file is not the one they were made in: another program has written to it since, or \
                 another file has its name. A change is to a place in the file as it was, so they cannot \
                 be made in this one.",
            );
            format!("{count} from {when} {were} not saved, and the file has changed since.")
        }
        Fits::AsOpened | Fits::AsSaved(_) => {
            longer.push_str(if changes == 1 {
                "Put back, it is a change like any other: Undo takes it out, and it is not in the file \
                 until you save."
            } else {
                "Put back, they are changes like any other: Undo takes them out one by one, and nothing \
                 is in the file until you save."
            });
            format!("{count} from {when} {were} not saved.")
        }
    };
    if list.hides_words() {
        longer.push_str(
            " What was typed into a field that hides it was not written down, and has to be typed again.",
        );
    }
    let label = if changes == 1 {
        "Put It Back"
    } else {
        "Put Them Back"
    };
    about::left_unsaved(
        sentence,
        longer,
        (found.fits != Fits::Changed).then_some(label),
    )
}

/// What is asked about `waiting`, a list whose document has not been opened again (ADR 11364).
pub(super) fn still_waiting(waiting: &super::elsewhere::Waiting) -> Saying {
    let when = ago(waiting.ago);
    let (what, were) = waiting.changes.map_or_else(
        || ("Changes".to_owned(), "were"),
        |changes| (counted(changes), if changes == 1 { "was" } else { "were" }),
    );
    let name = waiting
        .document
        .as_deref()
        .and_then(std::path::Path::file_name);
    let to = name.map_or_else(
        || "another document".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let and = if waiting.gone {
        ", and the file is not where it was"
    } else {
        ""
    };
    let place = waiting
        .document
        .as_deref()
        .map_or_else(String::new, |path| {
            format!("The file: {}. ", crate::place::shown(path))
        });
    about::left_unsaved(
        format!("{what} to {to} from {when} {were} never saved{and}."),
        format!(
            "{place}What was changed is written down on this computer and stays there until you throw it \
             away. If the file is only away, on a drive for example, leave it: the changes are offered \
             again when that file is opened."
        ),
        None,
    )
}

/// `Eleven changes`, and past twelve `13 changes`.
fn counted(changes: usize) -> String {
    const WORDS: [&str; 12] = [
        "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven",
        "Twelve",
    ];
    let noun = if changes == 1 { "change" } else { "changes" };
    match changes.checked_sub(1).and_then(|at| WORDS.get(at)) {
        Some(word) => format!("{word} {noun}"),
        None => format!("{changes} {noun}"),
    }
}

/// How long ago something was. The day of the week would be this machine's clock and time zone, and the
/// zone is not asked for.
fn ago(passed: Duration) -> String {
    let minutes = passed.as_secs() / 60;
    let (count, unit) = match minutes {
        0..=1 => return "a moment ago".to_owned(),
        2..=119 => (minutes, "minutes"),
        120..=2879 => (minutes / 60, "hours"),
        _ => (minutes / (24 * 60), "days"),
    };
    format!("{count} {unit} ago")
}

#[cfg(test)]
mod tests {
    use super::{Duration, ago, counted};

    /// The words a person reads for a number and for a time.
    #[test]
    fn numbers_and_times_are_said_as_a_person_says_them() {
        assert_eq!(counted(1), "One change");
        assert_eq!(counted(11), "Eleven changes");
        assert_eq!(counted(13), "13 changes");
        assert_eq!(ago(Duration::from_secs(20)), "a moment ago");
        assert_eq!(ago(Duration::from_secs(600)), "10 minutes ago");
        assert_eq!(ago(Duration::from_hours(3)), "3 hours ago");
        assert_eq!(ago(Duration::from_hours(49)), "2 days ago");
    }
}
