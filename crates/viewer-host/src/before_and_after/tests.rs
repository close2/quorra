//! Two documents in the real worker, read from the rows a person is shown, and the words for a place:
//! `cargo build -p pdf-difference-worker --bins` comes first.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use pdf_difference_worker::Expected;
use pdf_render::{Point, Rect};

use super::*;

/// A document whose pages, a hundred points wide and high, each draw one of `pages`.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a few hundred objects are counted"
)]
pub(crate) fn document(pages: &[&str]) -> Vec<u8> {
    let mut kids = String::new();
    for at in 0..pages.len() {
        write!(kids, "{} 0 R ", 3 + at * 2).expect("a string takes it");
    }
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Count {} /MediaBox [0 0 100 100] /Kids [{kids}] >>",
            pages.len(),
        ),
    ];
    for (at, marks) in pages.iter().enumerate() {
        let contents = 4 + at * 2;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {contents} 0 R >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{marks}\nendstream",
            marks.len()
        ));
    }
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        file.extend(format!("{} 0 obj\n{object}\nendobj\n", at + 1).bytes());
    }
    let xref = file.len();
    file.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        file.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    file.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    file
}

fn one(pages: &[&str]) -> One {
    One {
        bytes: document(pages).into(),
        password: None,
    }
}

/// A black square of twenty points in the upper left corner.
const SQUARE: &str = "5 75 20 20 re f";

fn until_done(held: &mut BeforeAndAfter) {
    crate::worker_programs::require(&crate::worker_programs::DIFFERENCE);
    let begun = Instant::now();
    while held.is_at_work() {
        held.look();
        assert!(begun.elapsed() < Duration::from_mins(2), "it never ended");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Of three pages the first and the last lose their square, and the last was not announced.
fn held() -> BeforeAndAfter {
    let announced = Announced {
        everywhere: Expected::Nothing,
        on: [(0, Expected::Anything)].into(),
    };
    let (was, is) = (one(&[SQUARE, SQUARE, SQUARE]), one(&["", SQUARE, ""]));
    let mut held = BeforeAndAfter::of(was, is, announced, None);
    until_done(&mut held);
    held
}

fn titles(rows: &[Shows]) -> Vec<&str> {
    rows.iter().map(|row| row.title.as_str()).collect()
}

fn page(held: &BeforeAndAfter) -> (Vec<Shows>, Picture) {
    let (rows, first) = held.page().expect("a page is looked at");
    let picture = rows.iter().find(|row| row.id == first).expect("its row");
    let Kind::Picture(picture) = picture.kind.clone() else {
        panic!("the keyboard is on the picture first: {picture:?}");
    };
    (rows, picture)
}

fn press(held: &mut BeforeAndAfter, title: &str) {
    let rows = held.page().map_or_else(|| held.rows(), |page| page.0);
    let row = rows.iter().find(|row| row.title == title);
    held.did(&Did::Pressed(
        row.unwrap_or_else(|| panic!("no {title}")).id,
    ));
}

/// ADR 11054: the pages that look different are a list, and one nobody announced is marked.
#[test]
fn what_looks_different_is_a_list_and_what_nobody_announced_is_marked() {
    let held = held();
    let rows = held.rows();
    assert_eq!(
        titles(&rows),
        [
            "2 of 3 pages look different",
            "Of one of them nothing above says so",
            "Page 1",
            "Page 3"
        ]
    );
    assert_eq!(
        (&rows[2].value[..], &rows[2].sentence[..]),
        ("in 1 place", "")
    );
    assert_eq!(rows[3].sentence, "Nothing above says so.");
}

/// What nobody announced is one press away, however far down the list it stands, and one goes through those
/// pages alone.
#[test]
fn what_nobody_announced_is_opened_from_its_row() {
    let mut held = held();
    press(&mut held, "Of one of them nothing above says so");
    until_done(&mut held);
    let rows = page(&held).0;
    assert_eq!(rows[1].title, "Page 3 as it will be");
    assert!(!titles(&rows).contains(&"Previous page of the list"));
}

/// A page is opened as it will be; the key held down, or the tick, shows it as it is now.
#[test]
fn a_page_is_shown_as_it_will_be_and_as_it_is_now() {
    let mut held = held();
    press(&mut held, "Page 1");
    assert!(
        page(&held).1.drawn.is_none(),
        "nothing is shown before it is drawn"
    );
    until_done(&mut held);
    let (rows, picture) = page(&held);
    assert_eq!(rows[1].title, "Page 1 as it will be");
    assert_eq!(rows[1].sentence, "It looks different at the top left.");
    let in_the_square = |picture: &Picture| {
        let (wide, _, dots) = picture.in_sight().expect("it is drawn");
        // Ten points from the left and from the top, at two dots to a point.
        let at = (20 * wide as usize + 20) * 4;
        dots[at]
    };
    assert_eq!(in_the_square(&picture), 255);
    held.did(&Did::Held(rows[1].id, true));
    let (rows, was) = page(&held);
    assert_eq!(rows[1].title, "Page 1 as it is now");
    assert_eq!(in_the_square(&was), 0);
    assert_ne!(picture, was);
    held.did(&Did::Held(rows[1].id, false));
    assert_eq!(page(&held).1, picture);
    press(&mut held, "Show the page as it is now");
    assert_eq!(page(&held).1, was);
}

/// From a page one goes through the list and back to the row one came from.
#[test]
fn the_pages_of_the_list_are_gone_through() {
    let mut held = held();
    press(&mut held, "Page 1");
    assert!(!titles(&page(&held).0).contains(&"Previous page of the list"));
    press(&mut held, "Next page of the list");
    until_done(&mut held);
    let (rows, _) = page(&held);
    assert_eq!(rows[1].title, "Page 3 as it will be");
    assert!(!titles(&rows).contains(&"Next page of the list"));
    press(&mut held, "Previous page of the list");
    until_done(&mut held);
    assert_eq!(page(&held).0[1].title, "Page 1 as it will be");
    assert!(held.goes_back());
    assert!(!held.goes_back());
    let from = held.came_from().expect("a row");
    let rows = held.rows();
    assert_eq!(
        rows.iter().find(|row| row.id == from).unwrap().title,
        "Page 1"
    );
}

/// What is stopped says how much of it is not known, and what was added is not called different.
#[test]
fn what_is_not_known_is_said() {
    let mut held = BeforeAndAfter::of(
        one(&[SQUARE; 300]),
        one(&[SQUARE; 302]),
        Announced::default(),
        None,
    );
    held.stop();
    until_done(&mut held);
    let sum = held.rows().remove(0);
    assert!(sum.title.ends_with("looks different so far"), "{sum:?}");
    assert!(sum.sentence.contains("not compared."), "{sum:?}");
    assert!(
        sum.sentence.ends_with("2 pages added at the end."),
        "{sum:?}"
    );
    let mut nothing = BeforeAndAfter::of(
        one(&[SQUARE]),
        One {
            bytes: b"no document".to_vec().into(),
            password: None,
        },
        Announced::default(),
        None,
    );
    until_done(&mut nothing);
    let rows = nothing.rows();
    assert_eq!(titles(&rows), ["The pages could not be compared"]);
}

/// A place is named by the third of the page its middle is in, counted from the page's upper left corner.
#[test]
fn a_place_has_a_name() {
    let drawn = Drawn {
        width: 600,
        height: 1200,
        dots: 2.0,
        was: Vec::new(),
        is: Vec::new(),
    };
    let at = |middles: &[(f32, f32)]| Beside {
        places: (middles.iter())
            .map(|(x, y)| {
                let corner = |by: f32| Point::new(x + by, y + by);
                Rect::from_corners(corner(-1.0), corner(1.0))
            })
            .collect(),
        ..Beside::default()
    };
    let named = |middles: &[(f32, f32)]| where_it_differs(&at(middles), &drawn);
    // The page is 300 points wide and 600 high.
    assert_eq!(
        named(&[(50.0, 550.0)]),
        "It looks different at the top left."
    );
    assert_eq!(
        named(&[(150.0, 300.0), (290.0, 10.0), (151.0, 301.0)]),
        "It looks different in the middle, at the bottom right."
    );
    assert_eq!(named(&[]), "The two look the same.");
    let all_over = [
        (50.0, 50.0),
        (150.0, 50.0),
        (250.0, 50.0),
        (50.0, 300.0),
        (150.0, 300.0),
    ];
    assert!(named(&all_over).ends_with("all over the page."));
}
