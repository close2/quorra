//! Pages deleted, moved, turned and duplicated in an open document, each one step of its log
//! (ISO 32000-2 §7.7.3, Table 22's bit 11; ADR 11675).
//!
//! Each page of the fixture has its number in its label, which is what a window is told, and in its
//! width, which is what is read in the file a save makes, opened again by itself.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::panic,
    reason = "test code, over a fixture of small numbers"
)]

use std::fmt::Write as _;

use pdf_model::restriction::Operation;
use pdf_syntax::serialize::{Form, Options};
use pdf_syntax::write::{CopyEncryption, standing_copy};
use pdf_syntax::{Access, Dictionary, Protection, SystemEntropy};
use viewer_core::{
    Answer, Command, Deed, DocumentId, Edit, Event, Find, FindDirection, HeldBy, PageTarget,
    PageWork, PagesDone, Query, RestrictionLevel, RestrictionPolicy, RestrictionScope, Retrace,
    ViewTurn, Viewer, WhichPages,
};

const ONE: DocumentId = DocumentId(1);

/// Six pages, 101 to 106 wide. Page 1 has links to pages 2 and 3, and page 2 one to page 3; a bookmark
/// leads to page 3, one to page 5.
fn file() -> Vec<u8> {
    let content = "BT /F1 12 Tf 10 100 Td (word) Tj ET";
    let page = |number: u32, more: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} 200] /Contents 9 0 R /Resources << \
             /Font << /F1 10 0 R >> >> {more} >>",
            number + 100
        )
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 14 0 R \
         /PageLabels << /Nums [0 << /S /D /P (p) >>] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] /Count 6 >>".to_owned(),
        page(1, "/Annots [11 0 R 12 0 R]"),
        page(2, "/Annots [13 0 R]"),
        page(3, ""),
        page(4, ""),
        page(5, ""),
        page(6, ""),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /Dest [4 0 R /Fit] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /Dest [5 0 R /Fit] >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /Dest [5 0 R /Fit] >>".to_owned(),
        "<< /Type /Outlines /First 15 0 R /Last 16 0 R /Count 2 >>".to_owned(),
        "<< /Title (three) /Parent 14 0 R /Next 16 0 R /Dest [5 0 R /Fit] >>".to_owned(),
        "<< /Title (five) /Parent 14 0 R /Prev 15 0 R /Dest [7 0 R /Fit] >>".to_owned(),
    ];
    let mut file = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        write!(
            file,
            "{} 0 obj\n{object}\nendobj\n",
            index.saturating_add(1)
        )
        .expect("a string takes it");
    }
    let (table, size) = (file.len(), objects.len().saturating_add(1));
    write!(file, "xref\n0 {size}\n0000000000 65535 f \n").expect("the same");
    for offset in offsets {
        writeln!(file, "{offset:010} 00000 n ").expect("the same");
    }
    write!(
        file,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("the same");
    file.into_bytes()
}

fn does(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

fn opened(bytes: impl Into<pdf_syntax::FileBytes>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    open_in(&mut viewer, bytes);
    viewer
}

fn open_in(viewer: &mut Viewer, bytes: impl Into<pdf_syntax::FileBytes>) {
    does(
        viewer,
        Command::Open {
            id: ONE,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        },
    );
}

fn work(viewer: &mut Viewer, pages: &[usize], work: PageWork) -> Vec<Event> {
    let which = WhichPages::These(pages.to_vec());
    does(viewer, Command::Edit(Edit::Pages { which, work }))
}

/// The fixture's number of each page, in the order they stand, and the one in front.
fn stands(viewer: &Viewer) -> (Vec<u32>, usize) {
    let Answer::Count(pages) = viewer.query(Query::PageCount) else {
        panic!("a document is open");
    };
    let numbers = (0..pages)
        .map(|page| match viewer.query(Query::PageLabel(page)) {
            Answer::Label(label) => label
                .strip_prefix('p')
                .and_then(|number| number.parse().ok())
                .expect("the fixture's own label"),
            other => panic!("{other:?}"),
        })
        .collect();
    let Answer::Page { index, .. } = viewer.query(Query::CurrentPage) else {
        panic!("a page is in front");
    };
    (numbers, index)
}

fn said(events: &[Event]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes.iter().map(String::as_str)),
            _ => None,
        })
        .flatten()
        .collect()
}

fn rearranged(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::PagesRearranged { .. }))
        .count()
}

fn bookmarks(viewer: &Viewer) -> Vec<(String, bool)> {
    match viewer.query(Query::Outline) {
        Answer::Outline(outline) => outline
            .items
            .iter()
            .map(|item| (item.title.clone(), item.destination.is_some()))
            .collect(),
        other => panic!("{other:?}"),
    }
}

/// What the file a save makes shows, opened by itself: the order, and its bookmarks.
fn saved(viewer: &mut Viewer) -> (Vec<u32>, Vec<(String, bool)>) {
    let bytes = does(viewer, Command::Save)
        .into_iter()
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes),
            _ => None,
        })
        .expect("a save that made bytes");
    let document = pdf_syntax::Document::open(bytes.clone()).expect("the file opens");
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fixture's own small whole numbers"
    )]
    let widths: Vec<u32> = pdf_model::Pages::new(&document)
        .every()
        .into_iter()
        .map(|page| page.expect("a page").media_box[2] as u32 - 100)
        .collect();
    let again = opened(bytes);
    assert_eq!(stands(&again).0, widths, "a label stays with its page");
    (widths, bookmarks(&again))
}

/// Each deed is one step, an undo takes it back whole and a redo does it again; the page in front stays
/// in front, and the saved file shows what the window showed.
#[test]
fn each_is_one_step_and_the_saved_file_shows_it() {
    let quarter = PageWork::Turn(ViewTurn::Quarter);
    for (pages, what, wanted, front) in [
        (vec![0, 2], PageWork::Delete, vec![2, 4, 5, 6], 2),
        (vec![1, 2], PageWork::Down, vec![1, 4, 2, 3, 5, 6], 4),
        (vec![3, 4], PageWork::Up, vec![1, 2, 4, 5, 3, 6], 3),
        (vec![5], PageWork::Before(0), vec![6, 1, 2, 3, 4, 5], 5),
        (vec![4], PageWork::Before(6), vec![1, 2, 3, 4, 6, 5], 5),
        (
            vec![5, 1],
            PageWork::Duplicate,
            vec![1, 2, 2, 3, 4, 5, 6, 6],
            5,
        ),
        (
            vec![5, 1],
            PageWork::CopyBefore(3),
            vec![1, 2, 3, 2, 6, 4, 5, 6],
            6,
        ),
        (vec![1, 4], quarter, vec![1, 2, 3, 4, 5, 6], 4),
    ] {
        let mut viewer = opened(file());
        does(&mut viewer, Command::GoTo(PageTarget::Index(4)));
        let before = viewer.undo_and_redo(ONE);
        let events = work(&mut viewer, &pages, what);
        assert_eq!(rearranged(&events), 1, "{what:?}");
        assert_eq!(stands(&viewer), (wanted.clone(), front), "{what:?}");
        let marked = bookmarks(&viewer);
        assert_eq!(saved(&mut viewer), (wanted.clone(), marked), "{what:?}");
        assert_eq!(rearranged(&does(&mut viewer, Command::Undo)), 1);
        assert_eq!(stands(&viewer), (vec![1, 2, 3, 4, 5, 6], 4), "{what:?}");
        assert_eq!(viewer.undo_and_redo(ONE).0, before.0);
        does(&mut viewer, Command::Redo);
        assert_eq!(stands(&viewer), (wanted, front), "{what:?}");
    }
}

/// The page in front taken out: the next one comes in its place, or the last; what the document says
/// of the page's place is said again.
#[test]
fn the_next_page_comes_in_front() {
    let mut viewer = opened(file());
    does(&mut viewer, Command::GoTo(PageTarget::Index(2)));
    let events = does(
        &mut viewer,
        Command::Edit(Edit::Pages {
            which: WhichPages::InFront,
            work: PageWork::Delete,
        }),
    );
    assert!(events.iter().any(|event| matches!(
        event,
        Event::PageChanged {
            index: 2,
            of: 5,
            ..
        }
    )));
    assert_eq!(stands(&viewer), (vec![1, 2, 4, 5, 6], 2));
    work(&mut viewer, &[2, 3, 4], PageWork::Delete);
    assert_eq!(stands(&viewer), (vec![1, 2], 1));
    does(&mut viewer, Command::Undo);
    assert_eq!(stands(&viewer).0, [1, 2, 4, 5, 6]);
}

/// The way back leads to the pages that were read, wherever they stand, and past those that went.
#[test]
fn the_way_back_follows_the_pages() {
    let mut viewer = opened(file());
    for page in [1, 3, 5] {
        does(&mut viewer, Command::GoTo(PageTarget::Index(page)));
    }
    work(&mut viewer, &[3], PageWork::Delete);
    work(&mut viewer, &[1], PageWork::Before(0));
    assert_eq!(stands(&viewer), (vec![2, 1, 3, 5, 6], 4));
    does(&mut viewer, Command::History(Retrace::Back));
    assert_eq!(stands(&viewer).1, 0, "page 2, which stands first now");
}

/// What a deletion breaks is said once, in numbers; the bookmark goes with its page and the links stay.
#[test]
fn what_led_there_is_said_once() {
    let mut viewer = opened(file());
    assert_eq!(
        said(&work(&mut viewer, &[2], PageWork::Delete)),
        ["2 links and 1 bookmark led there"]
    );
    does(&mut viewer, Command::Undo);
    let led = work(&mut viewer, &[2], PageWork::Delete)
        .into_iter()
        .find_map(|event| match event {
            Event::PagesRearranged { led, .. } => Some(led),
            _ => None,
        })
        .expect("the pages changed");
    assert_eq!((led.links, led.bookmarks), (2, 1));
    assert_eq!(led.on, [0, 1], "the pages the links are on");
    assert_eq!(bookmarks(&viewer), [("five".to_owned(), true)]);
    does(
        &mut viewer,
        Command::Activate(pdf_syntax::ObjectId::new(16, 0)),
    );
    assert_eq!(stands(&viewer).1, 3, "where page 5 stands now");
    does(&mut viewer, Command::Undo);
    assert_eq!(said(&does(&mut viewer, Command::Redo)), [""; 0]);
    assert_eq!(
        said(&work(&mut viewer, &[1], PageWork::Delete)),
        ["1 link led there"]
    );
    assert_eq!(said(&work(&mut viewer, &[3], PageWork::Delete)), [""; 0]);
}

/// A window that keeps something of each page is told where each of them went, and by an undo where from.
#[test]
fn a_window_is_told_where_each_page_went() {
    let went = |events: &[Event]| -> Vec<Option<usize>> {
        events
            .iter()
            .find_map(|event| match event {
                Event::PagesRearranged { went, .. } => Some(went.clone()),
                _ => None,
            })
            .expect("the pages changed")
    };
    let mut viewer = opened(file());
    assert_eq!(
        went(&work(&mut viewer, &[1, 4], PageWork::Delete)),
        [Some(0), None, Some(1), Some(2), None, Some(3)]
    );
    assert_eq!(
        went(&does(&mut viewer, Command::Undo)),
        [Some(0), Some(2), Some(3), Some(5)]
    );
    assert_eq!(
        went(&work(&mut viewer, &[2], PageWork::Up)),
        [0, 2, 1, 3, 4, 5].map(Some)
    );
}

/// What would change nothing, and what cannot be done, is said and is no step.
#[test]
fn what_changes_nothing_is_no_step() {
    let mut viewer = opened(file());
    let every = [0, 1, 2, 3, 4, 5];
    for (pages, what) in [
        (&every[..], PageWork::Delete),
        (&every[..1], PageWork::Up),
        (&every[5..], PageWork::Down),
        (&[9][..], PageWork::Delete),
        (&every[..1], PageWork::Turn(ViewTurn::None)),
    ] {
        let events = work(&mut viewer, pages, what);
        assert_eq!(said(&events).len(), 1, "{what:?} of {pages:?}");
        assert_eq!(rearranged(&events), 0);
        assert_eq!(viewer.past(ONE), []);
    }
}

/// Table 22's bit 11 is asked at the one place the reader sets: refused, asked about, or let be.
#[test]
fn the_reader_sets_the_restriction() {
    for (level, done) in [
        (RestrictionLevel::On, false),
        (RestrictionLevel::Ask, false),
        (RestrictionLevel::Warn, true),
        (RestrictionLevel::Off, true),
    ] {
        let mut viewer = Viewer::new(400, 400, 1.0);
        let policy = RestrictionPolicy::default().with(Operation::Assemble, level);
        does(
            &mut viewer,
            Command::Restrict(RestrictionScope::Window(policy)),
        );
        open_in(&mut viewer, withheld());
        let events = work(&mut viewer, &[0], PageWork::Delete);
        assert_eq!(rearranged(&events) == 1, done, "{level:?}");
        if level == RestrictionLevel::Ask {
            let answer = Command::Answer {
                document: ONE,
                proceed: true,
            };
            assert_eq!(rearranged(&does(&mut viewer, answer)), 1);
        }
    }
}

/// The fixture encrypted so that no password is asked for and everything Table 22 names is withheld.
fn withheld() -> pdf_syntax::FileBytes {
    let document = pdf_syntax::Document::open(file()).expect("it opens");
    let locked = standing_copy(
        &document,
        &Dictionary::new(),
        Options::new(Form::Table),
        CopyEncryption::Revision6(Protection {
            user_password: "",
            access: Access {
                modify: false,
                assemble: false,
                ..Access::ALL
            },
            ..Protection::owner_only("second")
        }),
        &mut SystemEntropy,
    )
    .expect("a copy");
    locked.bytes.into()
}

/// The list of what was done says it, leads to where its page stands, and takes a deed out alone only
/// where no later one rests on it.
#[test]
fn the_list_of_what_was_done_follows_the_pages() {
    let mut viewer = opened(file());
    work(&mut viewer, &[1, 2], PageWork::Turn(ViewTurn::Half));
    let past = viewer.past(ONE);
    let newest = past.first().expect("an entry");
    let turned = Deed::Pages {
        count: 2,
        done: PagesDone::Turned,
    };
    assert_eq!(newest.step.deed, turned);
    let named: Vec<usize> = newest.step.pages.iter().map(|page| page.index).collect();
    assert_eq!(named, [1, 2]);
    assert_eq!(newest.held_by, None);
    let first = newest.at;

    work(&mut viewer, &[1], PageWork::Before(6));
    let past = viewer.past(ONE);
    let (moved, turned) = (&past[0], &past[1]);
    assert_eq!(turned.held_by, Some(HeldBy::Later(moved.at)));
    does(&mut viewer, Command::ShowChange(first));
    assert_eq!(stands(&viewer), (vec![1, 3, 4, 5, 6, 2], 5));

    let at = moved.at;
    does(&mut viewer, Command::TakeOut(at));
    assert_eq!(stands(&viewer), (vec![1, 2, 3, 4, 5, 6], 1));

    work(&mut viewer, &[1], PageWork::Delete);
    let past = viewer.past(ONE);
    assert!(past[0].page_gone);
}

/// A search under way ends, since the pages it has still to read are not where it counted them.
#[test]
fn a_search_under_way_ends() {
    let mut viewer = opened(file());
    let find = Find::Start {
        needle: "nowhere".to_owned(),
        direction: FindDirection::Forward,
    };
    does(&mut viewer, Command::Find(find));
    let events = work(&mut viewer, &[4], PageWork::Delete);
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Searched {
            found: None,
            remaining: 0,
            ..
        }
    )));
}
