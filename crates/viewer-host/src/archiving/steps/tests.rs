//! What each step shows and what a press in it does, what stands in the way as questions, and two documents
//! archived in the real worker: `cargo build -p quorra-transform --bins` comes first.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use super::*;
use crate::archiving::tests::{test_document, test_document_with};
use crate::smaller::{Kind, Shown};

const A_SCRIPT: &str = "/OpenAction << /S /JavaScript /JS (app.beep\\(0\\)) >>";

fn steps_over(bytes: Vec<u8>, last: Option<&str>, kept: Option<&Kept>) -> Steps {
    let last = last.map(|words| crate::archiving::chosen(words).expect("shipped"));
    let of = Of {
        document: DocumentId(1),
        bytes: bytes.into(),
        password: None,
        unsaved: false,
        path: PathBuf::new(),
        is_read_here: true,
    };
    Steps::of(of, last.as_ref(), kept)
}

fn steps(last: Option<&str>) -> Steps {
    steps_over(test_document(), last, None)
}

fn press(steps: &mut Steps, title: &str) {
    let shown = steps.shown();
    let row = shown.rows.iter().find(|row| row.title == title);
    let id = row.unwrap_or_else(|| panic!("no {title}: {shown:#?}")).id;
    steps.did(&Did::Pressed(id));
}

fn chosen(shown: &Shown) -> Vec<&str> {
    let on = shown
        .rows
        .iter()
        .filter(|row| matches!(row.kind, Kind::Choice { on: true, .. }));
    on.map(|row| row.title.as_str()).collect()
}

fn until_done(steps: &mut Steps) {
    let begun = Instant::now();
    while steps.interval().is_some() {
        steps.look(|| None);
        assert!(begun.elapsed() < Duration::from_mins(2), "it never ended");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn stands(site: &str, losses: Losses, page: usize) -> Fact {
    Fact::Stands {
        site: site.to_owned(),
        places: 1,
        pages: vec![page],
        losses,
        says: "the converter's words".to_owned(),
    }
}

fn admits(site: &str, answer: Answer) -> Fact {
    Fact::Admits {
        site: site.to_owned(),
        answer,
    }
}

#[test]
fn a_row_is_its_number() {
    let mut rows = vec![
        Row::MoreTargets,
        Row::MoreProfiles,
        Row::Words,
        Row::AllPictures,
        Row::Keep,
        Row::Line,
    ];
    rows.extend(Step::ALL.map(Row::Step));
    rows.extend((0..Target::ALL.len()).map(Row::Target));
    rows.extend((0..200).map(Row::Profile));
    rows.extend((0..Loss::ALL.len()).map(Row::Lost));
    for at in 0..MOST_PROBLEMS {
        rows.push(Row::Problem(at));
        rows.extend((0..MOST_ANSWERS).map(|answer| Row::Answer(at, answer)));
    }
    let mut numbers = BTreeSet::new();
    for row in rows {
        let number = row.id().number();
        assert!(numbers.insert(number), "{row:?}");
        assert_eq!(Id::numbered(number).and_then(Row::of), Some(row));
    }
}

/// Enter goes through the steps with what stands there, and nothing is converted before the third.
#[test]
fn the_steps_go_on_with_what_stands_there() {
    let mut steps = steps(None);
    let shown = steps.shown();
    assert_eq!(chosen(&shown), ["It looks the same in fifty years"]);
    assert_eq!((shown.go, shown.good), (NEXT, true));
    assert!(!shown.asks_where());
    let barred: Vec<_> = (shown.rows.iter())
        .filter(|row| row.kind == Kind::Barred)
        .map(|row| row.sentence.as_str())
        .collect();
    assert_eq!(barred, [shown::UNTAGGED], "the document has no tags");
    press(&mut steps, "And it can be read aloud");
    assert_eq!(steps.target(), Target::Two(Level::B));

    assert!(steps.goes_on());
    let shown = steps.shown();
    assert_eq!(chosen(&shown), ["No loss at all"]);
    assert!(shown.rows.iter().all(|row| row.kind != Kind::Barred));
    press(&mut steps, "As shown");
    assert!(steps.interval().is_none() && steps.kept().is_none());

    assert!(steps.goes_on());
    assert!(steps.interval().is_some());
    let asked = steps.kept().expect("past both").asked;
    assert_eq!(asked, crate::archiving::chosen("2b:as-shown").expect("one"));
    let shown = steps.shown();
    assert!(shown.asks_where() && !shown.good);
    assert!(!steps.goes_on(), "the place is next");
    let (saying, written) = steps.saved(Path::new("/nowhere"));
    assert_eq!(written, None);
    assert_eq!(
        saying,
        about::no_archive_copy("Nothing was finished to be saved.")
    );

    // Back at the first step the others stand in a row each, and the choice is as it was.
    press(&mut steps, "1. For what?");
    assert!(steps.interval().is_none());
    assert_eq!(steps.asked(), asked);
}

/// What was chosen last is in sight, also where it stands under *More*.
#[test]
fn it_begins_on_what_was_chosen_last() {
    let mut steps = steps(Some("4f:refuse-any-loss"));
    assert_eq!(chosen(&steps.shown()), ["Newer kind, with attached files"]);
    steps.goes_on();
    assert_eq!(chosen(&steps.shown()), ["Refuse any loss"]);
}

/// Sites that stop over the same losses are one question, asked before what nobody can answer.
#[test]
fn what_stands_in_the_way_is_asked_once() {
    let lose = Answer::Lose(Losses::one(Loss::EmbeddedFile));
    let (problems, pictures) = problems(vec![
        stands("fonts/a", Losses::default(), 9),
        stands("embedded-files/a", Losses::one(Loss::EmbeddedFile), 2),
        admits("embedded-files/a", lose),
        stands("embedded-files/b", Losses::one(Loss::EmbeddedFile), 1),
        admits("embedded-files/b", lose),
        admits("", Answer::PicturesOfAllPages),
    ]);
    assert!(pictures);
    let [asked, unanswered] = &problems[..] else {
        panic!("{problems:#?}");
    };
    assert_eq!(asked.sites, ["embedded-files/a", "embedded-files/b"]);
    assert_eq!(
        (&asked.pages[..], &asked.answers[..]),
        (&[1, 2][..], &[lose][..])
    );
    assert_eq!(unanswered.first, "fonts/a");
    assert_eq!(unanswered.answers, []);
}

/// A target that stops at what nobody can answer is greyed with the reason from then on, and another is
/// chosen in its place.
#[test]
fn a_target_out_of_reach_is_barred() {
    let mut steps = steps(Some("4f:as-shown"));
    steps.goes_on();
    steps.goes_on();
    steps.landed(Ok(runner::Came {
        facts: vec![stands(
            pdf_archive_convert::facts::NO_FILE,
            Losses::default(),
            1,
        )],
        file: None,
    }));
    assert!(steps.interval().is_none());
    assert!(steps.shown().says.contains("cannot become"));
    press(&mut steps, "1. For what?");
    let shown = steps.shown();
    assert!(!shown.good);
    let row = shown
        .rows
        .iter()
        .find(|row| row.title == "Newer kind, with attached files");
    let row = row.expect("in sight");
    assert_eq!(row.kind, Kind::Barred);
    assert!(
        row.sentence.contains("this document has none"),
        "{}",
        row.sentence
    );
    press(&mut steps, "And its text can be found");
    assert!(steps.shown().good);
}

/// Stopped is stopped until something is pressed.
#[test]
fn stopped_is_stopped() {
    let mut steps = steps(Some("2b:as-shown"));
    steps.goes_on();
    steps.goes_on();
    steps.did(&Did::Stopped);
    assert!(steps.interval().is_none());
    assert!(steps.shown().says.contains("you stopped it"));
    press(&mut steps, "3. What will be lost");
    assert!(steps.interval().is_some());
}

/// The real worker makes the archive into memory, and the file that is saved is the one it told of.
#[test]
fn a_document_is_archived_in_the_worker() {
    crate::worker_programs::require(&crate::worker_programs::TRANSFORM);
    let mut steps = steps(None);
    steps.goes_on();
    steps.goes_on();
    until_done(&mut steps);
    let shown = steps.shown();
    assert!(steps.is_ready() && shown.good, "{shown:#?}");
    let directory = crate::scratch_dir::ScratchDir::until_the_test_ends("archive-steps");
    let place = directory.join("archive.pdf");
    let (saying, written) = steps.saved(&place);
    let saved = std::fs::read(&place).expect("saved");
    let written = written.unwrap_or_else(|| panic!("{saying:?}"));
    assert_eq!((written.made, written.bytes), (Made::Archive, saved.len()));
    assert_eq!(written.before, Some(test_document().len()));
    assert_eq!(saying.sentence, written.sentence());
    assert!(saying.longer.starts_with("Nothing is lost. "), "{saying:?}");
    assert!(
        shown
            .says
            .contains(&pdf_transform::smaller::size(saved.len()))
    );
    pdf_syntax::Document::open(saved).expect("a document");
}

/// Where the profile refuses, the third step asks; the answer runs it again, the file is then there with
/// what it lost, and the answer holds for this document when the dialogue is opened again.
#[test]
fn an_answer_lets_it_go_on() {
    crate::worker_programs::require(&crate::worker_programs::TRANSFORM);
    let document = test_document_with(A_SCRIPT);
    let mut steps = steps_over(document.clone(), None, None);
    steps.goes_on();
    steps.goes_on();
    until_done(&mut steps);
    let shown = steps.shown();
    assert!(!shown.good, "{shown:#?}");
    let answer = shown.rows.iter().find(|row| {
        matches!(row.kind, Kind::Choice { on: false, .. }) && row.title.starts_with("Go on: ")
    });
    let answer = answer.unwrap_or_else(|| panic!("no answer: {shown:#?}"));
    assert_ne!(answer.sentence, "");
    steps.did(&Did::Pressed(answer.id));
    assert!(!steps.is_ready());
    until_done(&mut steps);
    let shown = steps.shown();
    assert!(shown.good, "{shown:#?}");
    assert!(
        (shown.rows.iter()).any(|row| matches!(Row::of(row.id), Some(Row::Lost(_)))),
        "{shown:#?}"
    );

    let kept = steps.kept().expect("an answer");
    let mut again = steps_over(document.clone(), Some("2u:as-shown"), Some(&kept));
    again.goes_on();
    again.goes_on();
    until_done(&mut again);
    assert!(again.is_ready(), "{:#?}", again.shown());
    let elsewhere = kept.without_the_answers();
    let other = steps_over(document, Some("2u:as-shown"), Some(&elsewhere));
    assert_eq!(&other.asked(), elsewhere.asked());
    assert_eq!(other.answers, [], "the answers are of one document");
}

/// What `line` writes where it says, run by this system's shell with the command line of this build.
#[cfg(unix)]
fn run(line: &str, output: &Path) -> Vec<u8> {
    let program = crate::worker_programs::require(&crate::worker_programs::TRANSFORM_PROGRAM);
    let path = std::env::join_paths(
        std::iter::once(program.parent().expect("a folder").to_owned()).chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
        ),
    );
    let ran = std::process::Command::new("sh")
        .args(["-c", line])
        .env("PATH", path.expect("a path"))
        .output()
        .expect("a shell");
    // 3 says that something was lost, which the answers allowed.
    assert!(matches!(ran.status.code(), Some(0 | 3)), "{line}: {ran:?}");
    let written = std::fs::read(output).expect("written");
    std::fs::remove_file(output).expect("its own");
    written
}

/// ADR 11053's points 4 and 5: the line a person copies writes the file the dialogue shows, byte for byte,
/// without answers and with them; a tick keeps the answers as a profile of the person's own, which the next
/// dialogue offers, which says the same again only once, and which nothing is written over.
#[cfg(unix)]
#[test]
fn a_copied_line_writes_the_same_file() {
    crate::worker_programs::require(&crate::worker_programs::TRANSFORM);
    let directory = crate::scratch_dir::ScratchDir::until_the_test_ends("archive-line");
    *own::FOLDER_OF_A_TEST
        .write()
        .expect("no test panics with it") = Some(directory.clone());
    // An operator's folder is the whole process's, so another test's profiles may be offered beside these.
    let own_profiles = || {
        let own = offered()
            .into_iter()
            .filter(|one| (one.from.as_ref()).is_some_and(|from| from.starts_with(&*directory)));
        own.map(|one| one.name).collect::<Vec<_>>()
    };
    let path = directory.join("it's a letter.pdf");
    let output = directory.join("it's a letter.pdfa-2b.pdf");

    for (catalog, answers) in [("", false), (A_SCRIPT, true)] {
        let bytes = test_document_with(catalog);
        std::fs::write(&path, &bytes).expect("written");
        let made = |answers: bool| {
            let mut steps = steps_over(bytes.clone(), None, None);
            steps.of.path.clone_from(&path);
            steps.goes_on();
            steps.goes_on();
            until_done(&mut steps);
            if answers {
                let shown = steps.shown();
                let answer = shown
                    .rows
                    .iter()
                    .find(|row| row.title.starts_with("Go on: "));
                steps.did(&Did::Pressed(answer.expect("an answer").id));
                until_done(&mut steps);
            }
            assert!(steps.is_ready(), "{:#?}", steps.shown());
            steps
        };
        let mut steps = made(answers);
        let keeps = "Keep my answers for other documents";
        assert_eq!(titles(&steps.shown()).contains(&keeps), answers);
        assert_eq!(steps.for_the_clipboard(), None);
        press(&mut steps, "Copy as a command");
        let line = steps.for_the_clipboard().expect("a line");
        assert_eq!(steps.for_the_clipboard(), None, "it is copied once");
        let Some(Came::File(shown, _)) = &steps.came else {
            panic!("no file");
        };
        let shown = shown.whole().expect("read").to_vec();
        assert!(run(&line, &output) == shown, "{line} writes another file");
        if !answers {
            assert_eq!(own_profiles(), Vec::<String>::new());
            continue;
        }
        let kept = ["no-data-loss-with-answers"];
        assert_eq!(own_profiles(), kept);
        assert!(!titles(&steps.shown()).contains(&keeps));

        // The tick says the same again, so nothing more is written; a profile of that name that says
        // something else stays as it is.
        let place = directory.join("saved.pdf");
        let mut again = made(true);
        press(&mut again, keeps);
        let (saying, written) = again.saved(&place);
        assert!(
            written.is_some() && saying.longer.contains(kept[0]),
            "{saying:?}"
        );
        assert_eq!(own_profiles(), kept);
        let file = directory.join("archive-profiles/no-data-loss-with-answers.toml");
        let text = std::fs::read_to_string(&file).expect("kept");
        let changed = format!("{text}\n# mine\n");
        std::fs::write(&file, &changed).expect("changed");
        let (_, written) = again.saved(&place);
        assert!(written.is_some());
        assert_eq!(std::fs::read_to_string(&file).expect("there"), changed);
        assert_eq!(own_profiles(), ["no-data-loss-with-answers-2", kept[0]]);

        // Chosen, it answers what stood in the way.
        let mut with = steps_over(bytes.clone(), None, None);
        with.goes_on();
        press(&mut with, "More");
        press(&mut with, "no-data-loss-with-answers-2");
        with.goes_on();
        until_done(&mut with);
        assert!(with.is_ready(), "{:#?}", with.shown());
    }
    *own::FOLDER_OF_A_TEST
        .write()
        .expect("no test panics with it") = None;
}

/// ADR 11054: a loss opens its page over the list, Escape goes back to the loss, a page nobody announced is
/// marked, and the file is there to be saved while the pages are still compared.
#[test]
fn a_loss_opens_its_page() {
    crate::worker_programs::require(&crate::worker_programs::DIFFERENCE);
    let mut steps = steps(Some("2b:as-shown"));
    steps.step = Step::Will;
    let told = Fact::Lost {
        loss: Loss::ImageSmoothing,
        count: 1,
        pages: vec![1],
    };
    steps.landed(Ok(runner::Came {
        file: Some(test_document()),
        facts: vec![told],
    }));
    steps.look(|| None);
    let shown = steps.shown();
    assert!(shown.good && shown.works, "{shown:#?}");
    until_done(&mut steps);
    let shown = steps.shown();
    assert!(!shown.works, "{shown:#?}");
    let of_the_loss = shown.rows.iter().find(|row| row.value == "page 1");
    let opens = of_the_loss.expect("the loss names its page").clone();
    assert_eq!(opens.kind, Kind::Opens { back: false });
    assert!(titles(&shown).contains(&"No page looks different"));

    steps.did(&Did::Pressed(opens.id));
    until_done(&mut steps);
    let page = steps.shown();
    assert!(page.good, "what is looked at can be saved");
    assert_eq!(
        titles(&page),
        [
            "Back to the list",
            "Page 1 as it will be",
            "Show the page as it is now"
        ]
    );
    assert!(steps.goes_back());
    assert!(!steps.goes_back());
    assert_eq!(steps.shown().first, opens.id);
    press(&mut steps, "2. What may be lost?");
    assert!(!titles(&steps.shown()).contains(&"No page looks different"));
}

/// A loss that is a part of the file and names no page opens where pages look different, and where none does
/// it has nothing to open.
#[test]
fn a_loss_without_a_page_opens_what_looks_different() {
    crate::worker_programs::require(&crate::worker_programs::DIFFERENCE);
    let blank = {
        let whole = String::from_utf8_lossy(&test_document()).into_owned();
        whole.replace("re f", "re n").into_bytes()
    };
    for (made, opens) in [(blank, true), (test_document(), false)] {
        let mut steps = steps(Some("2b:as-shown"));
        steps.step = Step::Will;
        steps.landed(Ok(runner::Came {
            file: Some(made),
            facts: vec![Fact::Lost {
                loss: Loss::ImageSmoothing,
                count: 1,
                pages: Vec::new(),
            }],
        }));
        steps.look(|| None);
        until_done(&mut steps);
        let row = steps
            .shown()
            .rows
            .into_iter()
            .find(|row| row.id == Row::Lost(0).id());
        let row = row.expect("the loss");
        assert_eq!(row.kind == Kind::Opens { back: false }, opens);
        steps.did(&Did::Pressed(row.id));
        assert_eq!(
            titles(&steps.shown()).contains(&"Page 1 as it will be"),
            opens
        );
    }
}

fn titles(shown: &Shown) -> Vec<&str> {
    shown.rows.iter().map(|row| row.title.as_str()).collect()
}
