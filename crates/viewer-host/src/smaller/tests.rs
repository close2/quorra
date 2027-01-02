//! What is asked and in which order, what a dialogue shows at each moment, and one document made smaller
//! in the real worker: `cargo build -p quorra-transform --bins` comes first.

use std::path::Path;

use super::*;

const TOLD: Told = Told {
    signed: false,
    password: false,
    unwished: false,
};

/// A document of `bytes` bytes, which nothing here reads.
fn making(bytes: usize) -> Making {
    Making::of(DocumentId(1), TOLD, false, vec![0; bytes].into(), None)
}

/// The shares of a file of 1000 bytes with one picture, and a page that may be heavy where `heavy`.
fn shares(heavy: bool) -> Answer {
    let share = |share, bytes| Fact::Share {
        share,
        bytes,
        count: 1,
    };
    let mut facts = vec![
        Fact::File(1000),
        share(Share::Pictures, 640),
        Fact::Largest {
            share: Share::Pictures,
            one: Weighed {
                object: 4,
                bytes: 640,
                page: Some(3),
                what: "20 x 10 dots".to_owned(),
            },
        },
        share(Share::Fonts, 0),
        share(Share::Painting, 5),
        share(Share::Attached, 0),
        Fact::Rest(355),
    ];
    facts.extend(heavy.then_some(Fact::MayBeHeavy));
    Answer { facts, file: None }
}

fn file(bytes: usize, facts: Vec<Fact>) -> Answer {
    Answer {
        facts,
        file: Some(vec![1; bytes]),
    }
}

fn plain(loss: Loss) -> Asked {
    Asked::File(Way {
        loss,
        grey: false,
        draw: None,
    })
}

/// Answers whatever is asked next with a file of as many bytes as `sizes` has for it.
fn answer_all(making: &mut Making, size: impl Fn(Way) -> usize) {
    while let Some(asked) = making.wanted().into_iter().next() {
        let answer = match &asked {
            Asked::Shares => shares(false),
            Asked::File(way) => file(size(*way), Vec::new()),
        };
        making.landed(asked, Ok(answer));
    }
}

fn row(making: &Making, id: Id) -> Row {
    let shown = making.shown();
    let found = shown.rows.iter().find(|row| row.id == id).cloned();
    found.unwrap_or_else(|| panic!("{id:?} in {shown:#?}"))
}

/// The shares come first, then the way that is chosen, then the others; and one that is chosen meanwhile
/// goes before them.
#[test]
fn what_is_chosen_is_worked_out_first() {
    let mut making = making(1000);
    assert_eq!(making.wanted(), [Asked::Shares]);
    assert_eq!(making.shown().rows[0].id, Id::Choice(Choice::Nothing));
    making.landed(Asked::Shares, Ok(shares(false)));
    let three = [Loss::Nothing, Loss::Good, Loss::Least].map(plain);
    assert_eq!(making.wanted(), three);
    making.did(Did::Pressed(Id::Choice(Choice::Least)));
    assert_eq!(
        making.wanted(),
        [Loss::Least, Loss::Nothing, Loss::Good].map(plain)
    );
    making.landed(plain(Loss::Least), Ok(file(250, Vec::new())));
    assert_eq!(making.wanted(), [Loss::Nothing, Loss::Good].map(plain));
    assert!(making.is_ready(), "the others need not be there");
    assert_eq!(
        row(&making, Id::Choice(Choice::Least)).value,
        "250 bytes, 75 % less"
    );
    assert_eq!(row(&making, Id::Choice(Choice::Good)).value, "comes next");
    assert_eq!(making.shown().says, "1.0 kB becomes 250 bytes.");
}

/// A share shows its largest with their pages when it is pressed, and one that has nothing cannot be
/// opened. Nothing is worked out again for it.
#[test]
fn a_share_shows_its_largest() {
    let mut making = making(1000);
    answer_all(&mut making, |_| 500);
    assert_eq!(
        row(&making, Id::Share(Share::Pictures)).value,
        "640 bytes, 64 %"
    );
    assert_eq!(
        row(&making, Id::Share(Share::Painting)).value,
        "5 bytes, under 1 %"
    );
    let fonts = row(&making, Id::Share(Share::Fonts));
    assert_eq!(fonts.value, "none");
    assert!(matches!(fonts.kind, Kind::Rest { .. }));
    let Kind::Bar(slices) = row(&making, Id::Bar).kind else {
        panic!("a bar");
    };
    assert_eq!(
        slices.iter().map(|slice| slice.wide).collect::<Vec<_>>(),
        [640, 0, 5, 0, 355]
    );
    making.did(Did::Pressed(Id::Share(Share::Pictures)));
    let one = row(&making, Id::One(Share::Pictures, 0));
    assert_eq!(one.aloud(), "Page 3. 640 bytes. 20 x 10 dots");
    assert_eq!(making.wanted(), []);
    making.did(Did::Pressed(Id::Share(Share::Pictures)));
    assert!(
        making
            .shown()
            .rows
            .iter()
            .all(|row| row.id != Id::One(Share::Pictures, 0))
    );
}

/// Where nothing makes the document smaller there is nothing to save, and the dialogue says so.
#[test]
fn a_file_that_is_not_smaller_is_not_offered() {
    let mut making = making(1000);
    answer_all(&mut making, |_| 1000);
    assert!(!making.is_ready());
    assert_eq!(row(&making, Id::Choice(Choice::Good)).value, "not smaller");
    assert_eq!(
        making.shown().says,
        "There is nothing to save: this document has 1.0 kB, and no way makes it smaller."
    );
    let (saying, written) = making.saved(Path::new("/nowhere/a.pdf"));
    assert!(written.is_none());
    assert!(saying.sentence.contains("No smaller copy was made"));

    let mut other = self::making(1000);
    answer_all(
        &mut other,
        |way| if way.loss == Loss::Least { 900 } else { 1001 },
    );
    assert_eq!(
        other.shown().says,
        "There is nothing to save this way: the document has 1.0 kB already."
    );
}

/// The person stops it: nothing is asked until they choose something.
#[test]
fn stopped_is_stopped_until_something_is_chosen() {
    let mut making = making(1000);
    making.landed(Asked::Shares, Ok(shares(false)));
    making.did(Did::Stopped);
    assert_eq!(making.wanted(), []);
    assert_eq!(making.interval(), None);
    assert_eq!(making.shown().says, "Stopped. Choose a way to go on.");
    making.did(Did::Pressed(Id::Share(Share::Pictures)));
    assert_eq!(making.wanted(), [], "to look at the shares chooses nothing");
    making.did(Did::Pressed(Id::Choice(Choice::Good)));
    assert_eq!(making.wanted().first(), Some(&plain(Loss::Good)));
}

/// Types `text` for *At most*, long enough ago for it to be meant.
fn at_most(making: &mut Making, text: &str) {
    making.did(Did::Pressed(Id::Choice(Choice::AtMost)));
    making.did(Did::Typed(Id::Size, text.to_owned()));
    assert_eq!(making.way(), None, "it may be typed still");
    assert!(making.interval().is_some(), "and is looked at again");
    making.typed.1 = None;
}

/// A size that is reached says with what, one that is not how near one comes, and one that is reached
/// without loss is the file that is there.
#[test]
fn a_size_is_typed_and_the_least_loss_reaches_it() {
    let mut making = making(3_000_000);
    answer_all(&mut making, |way| match way.loss {
        Loss::Nothing => 2_500_000,
        _ => 1_000_000,
    });
    at_most(&mut making, "");
    assert_eq!(
        making.shown().says,
        "Type how many megabytes the file may have."
    );
    at_most(&mut making, "2,5");
    assert_eq!(making.wanted(), [], "that is the first way");
    making.typed.1 = Instant::now().checked_sub(SETTLES);
    assert!(making.look(|| None), "a size is shown once it is one");
    assert_eq!(making.wanted(), []);
    assert!(making.is_ready());
    let tried = |setting: &str, bytes| Tried {
        paths: true,
        setting: Some(setting.to_owned()),
        bytes,
    };
    at_most(&mut making, "2");
    let asked = plain(Loss::AtMost(2_000_000));
    assert_eq!(making.wanted(), std::slice::from_ref(&asked));
    let taken = Fact::Taken(tried("downsample=200,above=300,quality=80", 1_900_000));
    making.landed(asked, Ok(file(1_900_000, vec![taken])));
    assert_eq!(making.shown().says, "3.0 MB becomes 1.9 MB.");
    assert!(
        row(&making, Id::Losses)
            .sentence
            .contains("200 dots an inch")
    );
    at_most(&mut making, "0.5");
    let nearest = Fact::Nearest(tried("downsample=110,above=165,quality=70", 900_000));
    let answer = Answer {
        facts: vec![nearest],
        file: None,
    };
    making.landed(plain(Loss::AtMost(500_000)), Ok(answer));
    assert!(!making.is_ready());
    assert_eq!(
        row(&making, Id::Choice(Choice::AtMost)).value,
        "at best 900.0 kB"
    );
    assert!(
        making
            .shown()
            .says
            .starts_with("No way gets there. The nearest has 900.0 kB")
    );
}

/// Megabytes are millions of bytes, with a point or a comma; anything else is no size.
#[test]
fn a_size_is_a_number() {
    for (typed, bytes) in [
        ("10", Some(10_000_000)),
        (" 1.5 ", Some(1_500_000)),
        (",25", Some(250_000)),
        ("0", None),
        ("", None),
        (".", None),
        ("ten", None),
        ("-1", None),
        ("1.2.3", None),
        ("99999999999999999999", None),
    ] {
        assert_eq!(megabytes(typed), bytes, "{typed:?}");
    }
}

/// The heavy pages are named with what drawing them gives and what it costs, not ticked; the tick makes
/// the file that is there already; a page the check refused says so.
#[test]
fn heavy_pages_are_offered_and_not_taken() {
    let mut making = making(10_000_000);
    making.landed(Asked::Shares, Ok(shares(true)));
    for loss in Loss::THREE {
        making.landed(plain(loss), Ok(file(9_000_000, Vec::new())));
    }
    let drawn = Way {
        loss: Loss::Nothing,
        grey: false,
        draw: Some(200),
    };
    assert_eq!(making.wanted(), [Asked::File(drawn)]);
    let heavy = |page, instructions, stays: Option<&str>| Fact::Heavy {
        page,
        instructions,
        before: 4_200_000,
        after: stays.is_none().then_some(150_000),
        stays: stays.map(str::to_owned),
    };
    let facts = vec![
        heavy(7, 1_700_000, None),
        heavy(
            9,
            12_345,
            Some("this reader does not draw all of it: Image { name: 1 }"),
        ),
        heavy(12, 999, None),
    ];
    making.landed(Asked::File(drawn), Ok(file(600_000, facts)));
    let tick = row(&making, Id::Draw);
    assert_eq!(tick.kind, Kind::Tick(false));
    assert_eq!(tick.title, "Draw 2 pages as pictures");
    assert_eq!(tick.value, "8.4 MB becomes 300.0 kB");
    assert!(
        tick.sentence.starts_with(
            "Page 7 (1.7 million instructions), page 12 (999 instructions). Enlarged, the lines"
        ),
        "{}",
        tick.sentence
    );
    assert_eq!(
        row(&making, Id::Heavy).sentence,
        "Page 9 takes 4.2 MB of drawing and stays as it is: this reader does not draw all of it."
    );
    assert_eq!(making.shown().says, "10.0 MB becomes 9.0 MB.");
    making.did(Did::Pressed(Id::Draw));
    assert_eq!(making.shown().says, "10.0 MB becomes 600.0 kB.");
    assert!(
        shown::lost(making.way(), making.came_of(drawn).expect("made")).contains("page 7, page 12")
    );
    // The others are worked out with the pages drawn too, and the row stays meanwhile.
    making.did(Did::Pressed(Id::Choice(Choice::Good)));
    assert_eq!(row(&making, Id::Draw).kind, Kind::Tick(true));
}

/// The resolutions and the grey are behind *More*, and what they change is worked out anew.
#[test]
fn more_is_behind_more() {
    let mut making = making(1000);
    answer_all(&mut making, |_| 500);
    let has = |making: &Making, id| making.shown().rows.iter().any(|row| row.id == id);
    assert!(!has(&making, Id::Grey));
    making.did(Did::Pressed(Id::More));
    assert!(has(&making, Id::Grey));
    assert_eq!(making.wanted(), []);
    making.did(Did::Pressed(Id::Grey));
    let wanted = making.wanted();
    assert_eq!(wanted.len(), 2, "what loses nothing keeps its colour");
    let words = runner::command_line(&wanted[0], true).join(" ");
    assert_eq!(
        words,
        "optimize --report=facts --paths shorten --images downsample=150,above=225,quality=80,grey \
         --encrypt-user-fd 4 -o smaller.pdf --password-fd 3 document.pdf"
    );
}

/// What is said over the rows: that the document stays, that what is not saved is in the copy, that a
/// signature is not.
#[test]
fn what_will_not_hold_is_said_beforehand() {
    let told = Told {
        signed: true,
        password: true,
        unwished: false,
    };
    let making = Making::of(DocumentId(1), told, true, vec![0].into(), None);
    let about = making.shown().about.join(" ");
    for words in [
        "stays as it is",
        "have not saved is in the copy",
        "password stays",
        "no signatures",
    ] {
        assert!(about.contains(words), "{words} in {about}");
    }
    assert!(
        !self::making(1)
            .shown()
            .about
            .join(" ")
            .contains("not saved")
    );
}

/// An answer that never comes, and a worker that ended, each have a sentence, and nothing else is asked
/// of a document that cannot be read.
#[test]
fn no_answer_is_said() {
    let mut making = making(1000);
    making.landed(Asked::Shares, Ok(shares(false)));
    making.landed(plain(Loss::Nothing), Err(NoAnswer::TookTooLong));
    assert_eq!(
        making.shown().says,
        "This took more than 5 minutes and was given up."
    );
    assert_eq!(making.wanted(), [Loss::Good, Loss::Least].map(plain));
    let mut broken = self::making(1000);
    broken.landed(Asked::Shares, Err(NoAnswer::Died));
    assert_eq!(broken.wanted(), []);
    assert!(broken.shown().says.contains("more memory"));
    assert_eq!(broken.shown().rows, []);
}

/// Every row has a number, and is found by it.
#[test]
fn a_row_is_its_number() {
    let ids = Share::ALL
        .into_iter()
        .flat_map(|share| (0..10).map(move |at| Id::One(share, at)))
        .chain(Share::ALL.map(Id::Share))
        .chain(Choice::ALL.map(Id::Choice))
        .chain(DRAWN_AT.map(Id::Dots))
        .chain([
            Id::Bar,
            Id::Rest,
            Id::Size,
            Id::Losses,
            Id::Draw,
            Id::Heavy,
            Id::More,
            Id::Grey,
        ]);
    let mut seen = std::collections::BTreeSet::new();
    for id in ids {
        assert_eq!(Id::numbered(id.number()), Some(id));
        assert!(seen.insert(id.number()), "{id:?}");
    }
    assert_eq!(Id::numbered(8), None);
    assert_eq!(Id::numbered(u32::MAX), None);
}

/// A page with six hundred lines, written without a filter.
const LOOSE: &[u8] = include_bytes!("../../tests/fixtures/packed-loosely.pdf");

/// The real worker weighs a document and makes the three files, and the one that is saved is the one whose
/// size was shown. Bytes that are no document are said to be none.
#[test]
fn a_document_is_made_smaller_in_the_worker() {
    let until_done = |making: &mut Making| {
        let begun = Instant::now();
        while making.interval().is_some() {
            making.look(|| None);
            assert!(begun.elapsed() < Duration::from_mins(1), "it never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let document = LOOSE.to_vec();
    let mut making = Making::of(DocumentId(1), TOLD, false, document.clone().into(), None);
    until_done(&mut making);
    assert!(making.is_ready(), "{:#?}", making.shown());
    let painting = row(&making, Id::Share(Share::Painting));
    assert!(painting.value.ends_with(" %"), "{}", painting.value);
    let directory = crate::scratch_dir::ScratchDir::until_the_test_ends("make-smaller");
    let place = directory.join("smaller.pdf");
    let (saying, written) = making.saved(&place);
    assert!(written.is_some(), "{saying:?}");
    let saved = std::fs::read(&place).expect("saved");
    assert!(saved.len() < document.len());
    let size = pdf_transform::smaller::size(saved.len());
    assert!(
        making.shown().says.contains(&size),
        "{}",
        making.shown().says
    );
    assert!(saying.sentence.contains(&size), "{}", saying.sentence);

    let mut none = Making::of(DocumentId(1), TOLD, false, b"none".to_vec().into(), None);
    until_done(&mut none);
    assert!(
        none.shown()
            .says
            .starts_with("This cannot be done with this document"),
        "{}",
        none.shown().says
    );
}

/// What was said of a way is what its pages may look like: fewer dots in the pictures of every page, a page
/// drawn as a picture, and nothing at all of the way that loses nothing.
#[test]
fn a_way_announces_what_it_does_to_a_page() {
    let heavy = |page, stays: Option<&str>| HeavyPage {
        page,
        instructions: 1,
        before: 2,
        after: Some(1),
        stays: stays.map(str::to_owned),
    };
    let came = |taken| Came::To {
        size: 1,
        file: None,
        heavy: vec![heavy(3, None), heavy(4, Some("overprint"))],
        keeps: Vec::new(),
        taken,
    };
    let way = |loss, grey| Way {
        loss,
        grey,
        draw: Some(200),
    };
    let fewer = |everything, grey| Expected::FewerDots { everything, grey };
    let nothing = announced(way(Loss::Nothing, false), &came(None));
    assert_eq!(nothing.everywhere, Expected::Nothing);
    assert_eq!(nothing.on, [(2, fewer(true, false))].into());
    let good = announced(way(Loss::Good, true), &came(None));
    assert_eq!(good.everywhere, fewer(false, true));
    assert_eq!(good.on, [(2, fewer(true, true))].into());
    let tried = |setting: Option<&str>| Tried {
        paths: true,
        setting: setting.map(str::to_owned),
        bytes: 1,
    };
    let fits = |setting| announced(way(Loss::AtMost(1), false), &came(Some(tried(setting))));
    assert_eq!(fits(None).everywhere, Expected::Nothing);
    assert_eq!(
        fits(Some("downsample=150,above=225,quality=80")).everywhere,
        fewer(false, false)
    );
}

/// The file that is chosen is held against the document while the others are still worked out, a page of it is
/// looked at in the place of the rows, and another way is another comparison (ADR 11739).
#[test]
fn the_pages_of_the_way_that_is_chosen_are_looked_at_before_it_is_saved() {
    use crate::before_and_after::tests::document;
    crate::worker_programs::require(&crate::worker_programs::DIFFERENCE);
    let square = "5 75 20 20 re f";
    let padded = format!("{square} % {}", "-".repeat(400));
    let was = document(&[&padded, &padded]);
    let made = |pages: &[&str]| Answer {
        facts: Vec::new(),
        file: Some(document(pages)),
    };
    let mut making = Making::of(DocumentId(1), TOLD, false, was.into(), None);
    making.landed(Asked::Shares, Ok(shares(false)));
    making.landed(plain(Loss::Nothing), Ok(made(&[square, ""])));
    making.landed(plain(Loss::Good), Ok(made(&[square, square])));
    making.landed(plain(Loss::Least), Ok(made(&[square, square])));
    let until_done = |making: &mut Making| {
        let begun = Instant::now();
        while making.interval().is_some() {
            making.look(|| None);
            assert!(begun.elapsed() < Duration::from_mins(1), "it never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let titled = |making: &Making, title: &str| {
        let rows = making.shown().rows;
        rows.into_iter().find(|row| row.title == title)
    };
    assert!(making.look(|| None));
    assert!(making.shown().works && making.is_ready());
    until_done(&mut making);
    assert!(titled(&making, "1 of 2 pages looks different").is_some());
    let page = titled(&making, "Page 2").expect("it lost its square");
    assert_eq!(page.sentence, "Nothing above says so.");
    making.did(Did::Pressed(page.id));
    until_done(&mut making);
    let shown = making.shown();
    assert!(shown.good && matches!(shown.rows[1].kind, Kind::Picture(_)));
    assert!(making.goes_back());
    assert!(!making.goes_back());
    assert_eq!(making.shown().first, page.id);

    making.did(Did::Pressed(Id::Choice(Choice::Good)));
    until_done(&mut making);
    assert!(titled(&making, "No page looks different").is_some());
    assert_eq!(making.shown().first, Id::Choice(Choice::Good));
}

/// A dialogue that is put away while the worker is at work ends it.
#[test]
fn a_dialogue_put_away_ends_the_worker() {
    let mut making = Making::of(DocumentId(1), TOLD, false, LOOSE.to_vec().into(), None);
    assert!(making.look(|| None));
    assert!(making.shown().works);
    making.did(Did::Stopped);
    assert!(!making.shown().works);
    drop(making);
}
