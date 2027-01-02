//! Two documents held against each other through the worker: which pages look different, the two drawings a
//! person is shown, and what is said where the worker does not come back.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "a handful of objects and of dots, counted in a test"
)]

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use pdf_difference::{Beside, Expected};
use pdf_difference_worker::{Announced, AskedOfTwo, Bounds, LookedAt, One, Two};
use pdf_render::{Point, Rect};
use pdf_syntax::FileBytes;

/// The worker program Cargo built beside this test.
const WORKER: &str = env!("CARGO_BIN_EXE_pdf-difference-worker");

/// Past anything these documents take on a busy machine.
const LONG: Duration = Duration::from_mins(3);

/// A document whose pages are 200 by 100 points, each with the drawing given for it.
fn document(pages: &[&str]) -> Vec<u8> {
    document_with(pages, "")
}

/// As [`document`], with `entries` in the dictionary of every page. The object after the last page's
/// drawing is a black square as a form `XObject`, for an annotation to look like.
fn document_with(pages: &[&str], entries: &str) -> Vec<u8> {
    let kids: Vec<String> = (0..pages.len())
        .map(|at| format!("{} 0 R", 3 + 2 * at))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Count {} /MediaBox [0 0 200 100] /Kids [{}] >>",
            pages.len(),
            kids.join(" ")
        ),
    ];
    for (at, drawing) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /Contents {} 0 R {entries} >>",
            4 + 2 * at
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{drawing}\nendstream",
            drawing.len()
        ));
    }
    objects.push(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 40 20] /Length 18 >>\nstream\n0 g 0 0 40 20 re f\nendstream"
            .to_owned(),
    );
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for (number, object) in (1..).zip(&objects) {
        let _ = writeln!(table, "{:010} 00000 n ", out.len());
        out.extend(format!("{number} 0 obj\n{object}\nendobj\n").bytes());
    }
    let at = out.len();
    out.extend(
        format!(
            "{table}trailer << /Size {} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    out
}

fn asked(was: Vec<u8>, is: Vec<u8>) -> AskedOfTwo {
    let one = |bytes| One {
        bytes: FileBytes::from(bytes),
        password: None,
    };
    AskedOfTwo {
        was: one(was),
        is: one(is),
        announced: Announced::default(),
        bounds: Bounds::default(),
        program: Some(PathBuf::from(WORKER)),
    }
}

fn started(asked: AskedOfTwo) -> (Two, Receiver<()>) {
    let (sender, woken) = channel();
    let two = Two::start(asked, move || {
        let _ = sender.send(());
    });
    (two, woken)
}

fn until((two, woken): &mut (Two, Receiver<()>), enough: impl Fn(&Two) -> bool) {
    while !enough(two) {
        assert!(woken.recv_timeout(LONG).is_ok(), "{:?}", two.why_ended());
        two.collect();
    }
}

const SQUARE: &str = "0 g 20 30 40 10 re f";

/// The same page written in other words is the same; one with its mark elsewhere is different where the
/// mark was and where it is, and only there; and a faint change is none by the rule of ADR 11397, for the
/// mean of no square moves by an eighth of the way from black to white.
#[test]
fn the_pages_that_look_different_are_named_with_their_places() {
    let was = document(&[SQUARE, SQUARE, "0.5 g 20 30 40 10 re f", SQUARE]);
    let is = document(&[
        "q 1 0 0 1 20 30 cm 0 0 0 rg 0 0 40 10 re f Q",
        "0 g 120 30 40 10 re f",
        "0.55 g 20 30 40 10 re f",
    ]);
    let mut two = started(asked(was, is));
    until(&mut two, Two::is_over);
    let two = two.0;
    assert_eq!(two.why_ended(), None);
    assert_eq!(two.pages(), Some((4, 3)));
    let different: Vec<usize> = two
        .found()
        .iter()
        .filter(|(_, looked_at)| looked_at.is_different())
        .map(|(page, _)| *page)
        .collect();
    assert_eq!(different, [1]);
    let place = |x: f32| Rect::from_corners(Point::new(x, 30.0), Point::new(x + 40.0, 40.0));
    assert_eq!(
        two.found().get(&1),
        Some(&LookedAt::Drawn(Beside {
            places: vec![place(20.0), place(120.0)],
            unexpected: vec![place(20.0), place(120.0)],
            reshaped: false,
            unread: false,
        }))
    );
}

/// A picture of `dots` across and one down, as grey as they are, forty points wide and high.
fn picture(dots: &[u8]) -> String {
    let mut data = String::new();
    for dot in dots {
        let _ = write!(data, "{dot:02x}");
    }
    format!(
        "q 40 0 0 40 20 30 cm BI /W {} /H 1 /BPC 8 /CS /G /F /AHx ID {data}> EI Q",
        dots.len()
    )
}

/// ADR 11739: of a picture with fewer dots nobody was told too little as long as every square as large as a
/// letter looks the same. A line over it, a picture that is another one, and a mark beside it are more than
/// that, and where the whole page was drawn as a picture a line that is gone is still more.
#[test]
fn a_picture_with_fewer_dots_is_expected_and_what_else_is_different_is_not() {
    let stripes: Vec<u8> = [0, 255].repeat(20);
    let (fine, coarse) = (picture(&stripes), picture(&[127]));
    let line = "0 g 25 48 30 3 re f";
    let was = [
        fine.clone(),
        format!("{fine} {line}"),
        picture(&[0]),
        format!("{fine} {SQUARE}"),
        fine.clone(),
        format!("{fine} {line}"),
    ];
    let is = [
        coarse.clone(),
        coarse.clone(),
        picture(&[255]),
        format!("{coarse} 0 g 120 30 40 10 re f"),
        coarse.clone(),
        coarse.clone(),
    ];
    let pages = |all: &[String]| document(&all.iter().map(String::as_str).collect::<Vec<_>>());
    let fewer = |everything| Expected::FewerDots {
        everything,
        grey: false,
    };
    let mut two = started(AskedOfTwo {
        announced: Announced {
            everywhere: fewer(false),
            on: [(4, Expected::Nothing), (5, fewer(true))].into(),
        },
        ..asked(pages(&was), pages(&is))
    });
    until(&mut two, Two::is_over);
    let found = |page: usize| match two.0.found().get(&page) {
        Some(LookedAt::Drawn(beside)) => beside.clone(),
        other => panic!("page {page}: {other:?}"),
    };
    assert_ne!(found(0).places, []);
    assert_eq!(found(0).unexpected, Vec::new());
    for page in [1, 5] {
        let [place] = found(page).unexpected[..] else {
            panic!("{:?}", found(page));
        };
        // The line is at (25, 48), 30 by 3 points, and stands in every square of six points around it.
        let near = Rect::from_corners(Point::new(19.0, 42.0), Point::new(61.0, 57.0));
        assert_eq!(place.union(near), near, "{place:?}");
    }
    assert_eq!(found(2).unexpected, found(2).places);
    assert!(
        found(3).unexpected.iter().any(|place| place.min.x >= 120.0),
        "{:?}",
        found(3)
    );
    assert_eq!(found(4).unexpected, found(4).places);
}

/// A page a person asks for is drawn twice at two dots a point, while the rest is compared and after it.
#[test]
fn a_page_is_drawn_twice_for_a_person() {
    let mut two = started(asked(
        document(&["", SQUARE]),
        document(&["", "0 g 120 30 40 10 re f"]),
    ));
    two.0.draw(1);
    until(&mut two, |two| two.drawn().is_some() && two.is_over());
    let (page, drawn) = two.0.drawn().unwrap();
    let drawn = drawn.unwrap().clone();
    assert_eq!((page, drawn.width, drawn.height), (1, 400, 200));
    // The middle of the square, counted from the top: 65 points down, 40 and 140 across.
    let dot = |picture: &[u8], across: usize| {
        let at = (130 * 400 + across) * 4;
        picture.get(at..at + 4).unwrap().to_vec()
    };
    let (black, white) = (vec![0, 0, 0, 255], vec![255; 4]);
    assert_eq!(
        (dot(&drawn.was, 80), dot(&drawn.was, 280)),
        (black.clone(), white.clone())
    );
    assert_eq!((dot(&drawn.is, 80), dot(&drawn.is, 280)), (white, black));
    two.0.draw(0);
    until(&mut two, |two| {
        two.drawn().is_some_and(|(page, _)| page == 0)
    });
    // A page neither has is no drawing, and no silence.
    two.0.draw(9);
    until(&mut two, |two| {
        two.drawn().is_some_and(|(page, _)| page == 9)
    });
    assert!(two.0.drawn().unwrap().1.is_none());
}

/// Neither a file that is none nor a program that is not there says that nothing looks different: no page
/// was looked at, and why is said.
#[test]
fn what_was_not_compared_is_not_the_same() {
    let none = started(asked(document(&[SQUARE]), b"no document".to_vec()));
    let missing = started(AskedOfTwo {
        program: Some(PathBuf::from("/nowhere/pdf-difference-worker")),
        ..asked(document(&[SQUARE]), document(&[SQUARE]))
    });
    for mut two in [none, missing] {
        until(&mut two, Two::is_over);
        assert!(two.0.why_ended().is_some());
        assert!(two.0.found().is_empty());
        two.0.draw(0);
        until(&mut two, |two| two.drawn().is_some());
        assert!(two.0.drawn().unwrap().1.is_none());
    }
}

/// Whoever has enough is not told that the rest is the same, and can still look at a page.
#[test]
fn what_is_stopped_can_still_be_looked_at() {
    let many = || document(&[SQUARE; 400]);
    let mut two = started(asked(many(), many()));
    two.0.enough();
    until(&mut two, Two::is_over);
    assert!(two.0.why_ended().is_some());
    assert!(two.0.found().len() < 400);
    two.0.draw(399);
    until(&mut two, |two| two.drawn().is_some());
    assert!(two.0.drawn().unwrap().1.is_some());
}

/// ISO 32000-2 §12.5.6.23 removes what a mark's box covers, and ADR 11741 takes the rest at its word: a letter
/// the box cuts goes whole, with the signature no new file can hold, and every other dot stays. The change on
/// the last page is a tenth of the way from black to white over two points, which the rule for two versions
/// (ADR 11397) calls none.
#[test]
fn of_a_page_that_was_blacked_out_nothing_else_may_be_different() {
    const FONT: &str =
        "/Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >>";
    const LETTERS: &str = "BT /F1 20 Tf 20 30 Td (AB) Tj ET 0 g 120 30 40 10 re f";
    let marks = format!(
        "{FONT} /Annots [<< /Type /Annot /Subtype /Redact /Rect [10 25 28 50] >> \
             << /Type /Annot /Subtype /Widget /FT /Sig /F 4 /Rect [100 70 140 90] \
             /V << /Type /Sig >> /AP << /N 11 0 R >> >>]"
    );
    let was = document_with(&[LETTERS; 4], &marks);
    let is = document_with(
        &[
            // A is gone with its right half, which stood outside the box; B stands.
            "BT /F1 20 Tf 20 30 Td [-667 (B)] TJ ET 0 g 120 30 40 10 re f 0 g 10 25 18 25 re f",
            // B is gone too.
            "0 g 120 30 40 10 re f 10 25 18 25 re f",
            // B stands half a point further.
            "BT /F1 20 Tf 20 30 Td [-692 (B)] TJ ET 0 g 120 30 40 10 re f 0 g 10 25 18 25 re f",
            "BT /F1 20 Tf 20 30 Td [-667 (B)] TJ ET 0 g 120 30 40 10 re f 0.1 g 130 32 2 2 re f \
             0 g 10 25 18 25 re f",
        ],
        FONT,
    );
    let mut two = started(AskedOfTwo {
        announced: Announced {
            everywhere: Expected::BlackedOut,
            on: [].into(),
        },
        ..asked(was, is)
    });
    until(&mut two, Two::is_over);
    let found = |page: usize| match two.0.found().get(&page) {
        Some(LookedAt::Drawn(beside)) => beside.clone(),
        other => panic!("page {page}: {other:?}"),
    };
    assert_eq!(found(0).unexpected, Vec::new());
    assert_ne!(found(0).places, []);
    for (page, x) in [(1, 34.0), (2, 34.0), (3, 130.0)] {
        let first = found(page).unexpected.first().copied();
        assert!(
            first.is_some_and(|place| (place.min.x - x).abs() < 3.0),
            "page {page}: {:?}",
            found(page)
        );
    }
}
