//! What each step asks, what its answer makes of it, and who is kept. The certificates are those of
//! people who do not exist, which `crates/pdf-pki/tests/people/make.sh` writes.

use std::path::{Path, PathBuf};

use pdf_transform::protect::Withheld;
use pdf_transform::protect::people::Person;
use viewer_core::{Allowed, Command, DocumentId};
use viewer_seat::Seat;

use super::{Choosing, FILES_TITLE, ForPeople, NOBODY_CHECKED, NOBODY_YET, Next, kept};
use crate::clean::Copying;
use crate::list_dialogue::{ListAnswer, ListAsked, Role};
use crate::locked::Told;

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pdf-pki/tests/people")
        .join(name)
}

fn person(name: &str) -> Person {
    Person::read(&std::fs::read(file(name)).expect("the file is there")).expect("a person")
}

/// A folder of `test`'s own that is not there yet.
fn folder(test: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("quorra-for-people-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn told() -> Told {
    Told::of(false, false, Allowed::Freely).expect("nothing stands in the way")
}

fn begun(folder: Option<PathBuf>) -> Choosing {
    Choosing::of(told(), &Seat::here(100, 100, 1.0), folder)
}

/// The answer that takes `asked` as it stands.
fn as_it_stands(asked: &ListAsked) -> ListAnswer {
    ListAnswer {
        ticked: asked
            .rows
            .iter()
            .filter_map(|row| match row.role {
                Role::Tick(ticked) => Some(ticked),
                _ => None,
            })
            .collect(),
        ..ListAnswer::default()
    }
}

/// `asked` with the tick of the row that begins with `title` as `to`.
fn with(asked: &ListAsked, title: &str, to: bool) -> ListAnswer {
    let mut asked = asked.clone();
    let row = asked
        .rows
        .iter_mut()
        .find(|row| row.title.starts_with(title))
        .unwrap_or_else(|| panic!("a row for {title}"));
    row.role = Role::Tick(to);
    as_it_stands(&asked)
}

fn next(choosing: &Choosing, answer: &ListAnswer) -> Choosing {
    assert!(
        choosing.judged(answer).good,
        "{}",
        choosing.judged(answer).says
    );
    match choosing.answered(answer) {
        Next::Ask(choosing) => choosing,
        other => panic!("another step, not {other:?}"),
    }
}

fn placed(choosing: &Choosing, answer: &ListAnswer) -> ForPeople {
    match choosing.answered(answer) {
        Next::Place(Copying::For(people)) => people,
        other => panic!("a place, not {other:?}"),
    }
}

fn titles(asked: &ListAsked) -> Vec<&str> {
    asked.rows.iter().map(|row| row.title.as_str()).collect()
}

/// Nobody is there at first but oneself, ticked; that nobody has checked a certificate is said before
/// anything is chosen, and the button waits until somebody is.
#[test]
fn the_first_step_has_oneself_and_says_what_is_not_known() {
    let choosing = begun(None);
    let asked = choosing.asked();
    assert_eq!(titles(&asked), ["You", "More", "Say what each may do"]);
    assert_eq!(
        asked.rows.first().map(|row| row.role),
        Some(Role::Tick(true))
    );
    assert_eq!(asked.about.last().map(String::as_str), Some(NOBODY_CHECKED));
    assert!(asked.about.iter().any(|said| said == NOBODY_YET));
    assert_eq!(choosing.files_title(), Some(FILES_TITLE));
    let nobody = choosing.judged(&with(&asked, "You", false));
    assert!(!nobody.good);
    assert_ne!(nobody.says, "");
}

/// The files that are chosen are in the list, ticked and in their order; one that is nobody's certificate
/// is named with the reason, and one chosen again is there once.
#[test]
fn files_become_people() {
    let mut choosing = begun(None);
    choosing.add(&[
        file("ben.cer"),
        file("signs.cer"),
        file("anna.pem"),
        file("make.sh"),
        file("none"),
    ]);
    let asked = choosing.asked();
    assert_eq!(
        titles(&asked).get(..3),
        Some(["You", "Ben Beispiel", "Anna Beispiel"].as_slice())
    );
    assert_eq!(
        asked.rows.get(1).map(|row| row.role),
        Some(Role::Tick(true))
    );
    let ben = &asked.rows.get(1).expect("Ben").sentence;
    assert!(ben.starts_with("From ben.cer. "), "{ben}");
    assert!(ben.contains("2126"), "{ben}");
    for name in ["signs.cer: ", "make.sh: ", "none: "] {
        assert!(
            asked.about.iter().any(|said| said.starts_with(name)),
            "{:?}",
            asked.about
        );
    }
    assert!(!asked.about.iter().any(|said| said == NOBODY_YET));
    // Who was unticked is ticked again by choosing the file again.
    let Next::Files(mut choosing) = choosing.answered(&ListAnswer {
        other: true,
        ..with(&asked, "Anna", false)
    }) else {
        panic!("the chooser")
    };
    assert_eq!(choosing.ticked().count(), 1);
    choosing.add(&[file("anna.cer")]);
    assert_eq!(choosing.listed.len(), 2);
    assert_eq!(choosing.ticked().count(), 2);
}

/// Which certificate is one's own is asked where it is not known, and what each may do where that is
/// ticked; whoever makes the copy is the first of its people, and nothing is kept back from them.
#[test]
fn the_steps_that_are_wanted_come_one_after_the_other() {
    let mut choosing = begun(None);
    choosing.add(&[file("anna.cer"), file("ben.cer")]);
    let who = choosing.asked();
    let which = next(&choosing, &with(&who, "Say what each", true));
    let asked = which.asked();
    assert_eq!(titles(&asked), ["Anna Beispiel", "Ben Beispiel"]);
    assert!(asked.rows.iter().all(|row| row.role == Role::Choice));
    let what = next(
        &which,
        &ListAnswer {
            row: 1,
            ..ListAnswer::default()
        },
    );
    let asked = what.asked();
    assert_eq!(asked.rows.len(), Withheld::ALL.len());
    assert!(
        titles(&asked)
            .iter()
            .all(|title| title.starts_with("Anna Beispiel: "))
    );
    assert_eq!(what.files_title(), None);
    let mut answer = as_it_stands(&asked);
    *answer.ticked.first_mut().expect("a tick") = true;
    let people = placed(&what, &answer);
    assert!(people.people().mine);
    let chosen: Vec<_> = people
        .people()
        .chosen
        .iter()
        .map(|one| (one.person.clone(), one.withheld.clone()))
        .collect();
    let first = Withheld::ALL.into_iter().take(1).collect();
    assert_eq!(
        chosen,
        [(person("ben.cer"), Vec::new()), (person("anna.cer"), first)]
    );
    assert_eq!(people.names(9), "you and Anna Beispiel");
}

/// Without oneself nothing more is asked, and that the copy may not open for oneself is said.
#[test]
fn a_copy_for_others_alone() {
    let mut choosing = begun(None);
    choosing.add(&[file("past.cer"), file("short.cer"), file("carla.cer")]);
    let answer = with(&choosing.asked(), "You", false);
    let judged = choosing.judged(&answer);
    assert!(judged.good);
    for said in ["you cannot open it", "ran out", "1024 bits"] {
        assert!(judged.says.contains(said), "{}", judged.says);
    }
    let people = placed(&choosing, &answer);
    assert!(!people.people().mine);
    assert_eq!(people.names(3), "Paul Vergangen, Kurt Kurz and Carla Müßig");
    assert_eq!(people.names(1), "Paul Vergangen and 2 more");
}

/// Two people of the same name are told apart by the number of their certificates, and nobody else has
/// one.
#[test]
fn twins_have_a_number() {
    let mut choosing = begun(None);
    choosing.add(&[file("anna.cer"), file("ben.cer")]);
    assert!(
        !choosing
            .asked()
            .rows
            .iter()
            .any(|row| row.sentence.contains("number"))
    );
    let (anna, ben) = (person("anna.cer"), person("ben.cer"));
    assert_ne!(kept::sum(anna.certificate()), kept::sum(ben.certificate()));
    assert_eq!(
        super::plain("Anna  Beispiel"),
        super::plain("ANNA BEISPIEL")
    );
    assert_ne!(super::plain("Anna Beispiel"), super::plain("Ben Beispiel"));
}

/// Whoever signed the document in front is in the list, not ticked, or it is said why not.
#[test]
fn the_signer_is_offered() {
    let mut viewer = Seat::here(100, 100, 1.0);
    let signed = include_bytes!(
        "../../../pdf-signature/tests/fixtures/signed/16-valid-then-comment-added.pdf"
    );
    for command in [
        Command::Open {
            id: DocumentId(1),
            bytes: signed.to_vec().into(),
            password: None,
            fragment: None,
        },
        Command::Report,
    ] {
        let _ = viewer.handle(command).len();
    }
    let signers = viewer.signed().len();
    assert!(signers > 0);
    let choosing = Choosing::of(told(), &viewer, None);
    let asked = choosing.asked();
    let offered = asked
        .rows
        .iter()
        .filter(|row| row.sentence.starts_with("Signed this document. "))
        .count();
    let said = asked
        .about
        .iter()
        .filter(|said| said.starts_with("The signer of this document is not in the list, since "))
        .count();
    assert_eq!(offered + said, 1, "{asked:?}");
    assert_eq!(choosing.ticked().count(), 0);
}

/// Once a copy is written its people are kept, oneself apart from the others, and offered the next time;
/// each can be taken away again, from the list and from the disk.
#[test]
fn people_are_kept_and_taken_away() {
    let folder = folder("kept");
    let mut choosing = begun(Some(folder.clone()));
    choosing.add(&[file("anna.cer"), file("ben.cer"), file("carla.cer")]);
    let which = next(&choosing, &as_it_stands(&choosing.asked()));
    let people = placed(&which, &ListAnswer::default());
    assert!(
        !folder.exists(),
        "nothing is kept before the copy is written"
    );
    people.keep().expect("kept");

    let again = begun(Some(folder.clone()));
    let asked = again.asked();
    let titles_now = titles(&asked);
    assert_eq!(titles_now.first(), Some(&"You: Anna Beispiel"));
    for name in ["Ben Beispiel", "Carla Müßig"] {
        assert!(titles_now.contains(&name), "{titles_now:?}");
    }
    assert_eq!(again.ticked().count(), 0);

    let kept = next(&again, &with(&asked, "Take people", true));
    let row = titles(&kept.asked())
        .iter()
        .position(|title| *title == "Ben Beispiel")
        .expect("Ben");
    let off = |row| ListAnswer {
        row,
        other: true,
        ..ListAnswer::default()
    };
    let kept = next(&kept, &off(row));
    assert!(!titles(&kept.asked()).contains(&"Ben Beispiel"));
    let kept = next(&kept, &off(0));
    assert_eq!(titles(&kept.asked()), ["Carla Müßig"]);
    let back = next(&kept, &off(0));
    // Nobody is left, so it is asked again whom the copy is for.
    assert_eq!(
        titles(&back.asked()),
        ["You", "More", "Say what each may do"]
    );
    let on_disk = kept::read(&folder);
    assert!(on_disk.own.is_none() && on_disk.others.is_empty());
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// The folder holds so many people and no more, passes over what is not a person's under its own name,
/// and has one certificate that is one's own.
#[test]
fn the_folder_is_bounded() {
    let folder = folder("bounded");
    let (anna, ben) = (person("anna.cer"), person("ben.cer"));
    kept::keep(&folder, Some(&anna), [&ben].into_iter()).expect("kept");
    kept::keep(&folder, Some(&ben), std::iter::empty()).expect("kept");
    let kept = kept::read(&folder);
    assert_eq!(kept.own, Some(ben.clone()));
    assert_eq!(kept.others, [], "oneself is not one of the others");
    std::fs::write(folder.join("0123.cer"), anna.certificate()).expect("written");
    let sum = kept::sum(anna.certificate());
    let large = vec![0; usize::try_from(kept::LARGEST).expect("it fits") + 1];
    std::fs::write(folder.join(format!("{sum}.cer")), large).expect("written");
    assert_eq!(kept::read(&folder).others, []);
    for number in 0..kept::MOST + 5 {
        std::fs::write(folder.join(format!("{number}.cer")), b"").expect("written");
    }
    kept::keep(&folder, None, [&anna].into_iter()).expect("kept");
    let files = std::fs::read_dir(&folder).expect("a folder").count();
    assert_eq!(files, kept::MOST);
    assert_eq!(kept::read(&folder).others, [anna]);
    kept::forget_all(&folder).expect("forgotten");
    assert!(!folder.exists());
}
