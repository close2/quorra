//! What is said of the lines, and what a copy is locked with.

use pdf_transform::protect::Withheld;
use viewer_core::{Allowed, Secret};

use super::{COMMAND, Told, chosen, judged};
use crate::clean::{CopyTo, Copying};
use crate::list_dialogue::{ListAnswer, ListOf, Role, Typed};
use crate::message_line::about;

/// Three words nobody puts together, which must be seen nowhere.
const SECRET: &str = "zither anchovy bulldozer";

fn typed(lines: [&str; 4], ticked: &[bool]) -> ListAnswer {
    ListAnswer {
        ticked: ticked.to_vec(),
        row: 0,
        typed: Typed(
            lines
                .iter()
                .map(|line| Secret::from((*line).to_owned()))
                .collect(),
        ),
        other: false,
    }
}

/// A copy is made of two lines that agree, and of nothing that would lock a person out or nobody.
#[test]
fn two_lines_that_agree_are_a_password() {
    for (lines, ticked, says) in [
        (["", "", "", ""], [false; 4], "Type the password twice."),
        (["", "x", "", ""], [false; 4], "not the same"),
        ([SECRET, "", "", ""], [false; 4], "a second time"),
        ([SECRET, "zither", "", ""], [false; 4], "a second time"),
        ([SECRET, "zither x", "", ""], [false; 4], "not the same"),
        (
            ["a\u{1f600}", "a\u{1f600}", "", ""],
            [false; 4],
            "Leave it out",
        ),
        (
            [SECRET, SECRET, SECRET, SECRET],
            [false; 4],
            "Choose another",
        ),
        ([SECRET, SECRET, "two", "tow"], [false; 4], "not the same"),
        (
            [SECRET, SECRET, "", ""],
            [true, false, false, false],
            "second password",
        ),
    ] {
        let answer = typed(lines, &ticked);
        let judged = judged(&answer);
        assert!(!judged.good, "{lines:?}");
        assert!(judged.says.contains(says), "{lines:?}: {}", judged.says);
        assert_eq!(chosen(&answer), None);
    }
    let answer = typed([SECRET, SECRET, "", ""], &[false; 4]);
    let good = judged(&answer);
    assert!(good.good);
    assert!(good.says.contains("guesses it in"), "{}", good.says);
    let lock = chosen(&answer).expect("a password");
    assert_eq!(lock.first().reveal(), SECRET);
    assert!(lock.second().is_none() && lock.withheld().is_empty());
}

/// The ticks hold back what their words name, in the order of the rows.
#[test]
fn the_ticks_hold_back_what_they_name() {
    let asked = Told::default().asked();
    let ticks: Vec<_> = asked
        .rows
        .iter()
        .filter(|row| matches!(row.role, Role::Tick(_)))
        .collect();
    assert_eq!(ticks.len(), Withheld::ALL.len());
    for (place, (held, word)) in [
        (Withheld::Print, "Printing"),
        (Withheld::Copy, "Copying"),
        (Withheld::Change, "Changing"),
        (Withheld::Fill, "filling in"),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(ticks.get(place).is_some_and(|row| row.title.contains(word)));
        let ticked: Vec<bool> = (0..4).map(|at| at == place).collect();
        let lock = chosen(&typed([SECRET, SECRET, "other", "other"], &ticked)).expect("good");
        assert_eq!(lock.withheld(), [held]);
        assert_eq!(lock.second().expect("a second").reveal(), "other");
    }
}

/// The dialogue says that a lost password is lost for everybody, and of this document what is so.
#[test]
fn what_is_said_before() {
    let says = |told: Told, words: &str| told.asked().about.iter().any(|line| line.contains(words));
    assert!(says(
        Told::default(),
        "Nobody can open this copy without it. We cannot either."
    ));
    assert!(!says(Told::default(), "Signatures"));
    let signed = Told::of(true, true, Allowed::Asked).expect("asked, not refused");
    assert!(says(signed, "Signatures will not hold"));
    assert!(says(signed, "It is for you to decide"));
    assert!(says(signed, "not with the one it has now"));
    assert_eq!(signed.asked_without().rows, []);
    let refused = Told::of(false, false, Allowed::Refused(vec!["because".to_owned()]));
    assert_eq!(refused, Err(vec!["because".to_owned()]));
}

/// No type that holds the password on its way prints it, and no sentence about the copy has it.
#[test]
fn the_password_is_printed_nowhere() {
    let answer = typed(
        [SECRET, SECRET, "the other one", "the other one"],
        &[true; 4],
    );
    let copying = ListOf::LockedCopy(Told::default())
        .copying(&answer)
        .expect("a copy");
    let to = CopyTo {
        document: viewer_core::DocumentId(1),
        place: "copy.pdf".into(),
        copying: Some(copying.clone()),
    };
    let mut said = format!("{answer:?} {copying:?} {to:?} {:?}", judged(&answer));
    for saying in [
        about::copy_begun(&copying),
        about::copy_stopped(&copying),
        about::no_copy(&copying, "the disk is full"),
    ] {
        said = format!("{said} {saying:?}");
    }
    assert!(
        !said.contains(SECRET) && !said.contains("the other one"),
        "{said}"
    );
    assert!(matches!(copying, Copying::Locked(_)));
    assert!(COMMAND.starts_with("Save a Copy"));
}
