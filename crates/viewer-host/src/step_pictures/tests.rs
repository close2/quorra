//! The pictures held against a real document: which are drawn, of what moment, and what they hold.

use std::time::{Duration, Instant};

use viewer_core::{Command, DocumentId, Edit, Moment};
use viewer_seat::Seat;

use super::{BESIDE, HIGH, MOST_BYTES, STILL, Small, StepPictures, WIDE, bytes_of};

const DOCUMENT: DocumentId = DocumentId(1);

/// One empty page of 400 by 400, on which every mark is one of this session's.
const FILE: &[u8] = b"%PDF-2.0
1 0 obj
<< /Type /Catalog /Pages 2 0 R >>
endobj
2 0 obj
<< /Type /Pages /Kids [3 0 R] /Count 1 >>
endobj
3 0 obj
<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>
endobj
trailer
<< /Size 4 /Root 1 0 R >>
%%EOF
";

struct Window {
    viewer: Seat,
    pictures: StepPictures,
}

impl Window {
    fn open() -> Self {
        let mut viewer = crate::loading::viewer((400, 400));
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: FILE.to_vec().into(),
                password: None,
                fragment: None,
            })
            .into_iter()
            .for_each(drop);
        Self {
            viewer,
            pictures: StepPictures::default(),
        }
    }

    fn does(&mut self, command: Command) {
        self.viewer.handle(command).into_iter().for_each(drop);
    }

    /// Marks an area of the page to be blacked out: ink where there was none. The line it made.
    fn mark(&mut self, from: (f32, f32)) -> Moment {
        self.does(Command::Edit(Edit::Redact {
            at: viewer_core::Marking::Area {
                from,
                to: (from.0 + 40.0, from.1 + 40.0),
            },
            fill: pdf_model::view::MarkFill::Black,
        }));
        self.newest()
    }

    fn newest(&self) -> Moment {
        self.viewer.past(DOCUMENT)[0].at
    }

    fn look(&mut self, in_sight: &[Moment], scale: f32) {
        self.pictures
            .attend(&mut self.viewer, DOCUMENT, in_sight.to_vec(), scale, false);
    }

    /// Looks until nothing is wanted any more.
    fn settle(&mut self, in_sight: &[Moment], scale: f32) {
        let began = Instant::now();
        self.look(in_sight, scale);
        while self.pictures.wants_a_look() {
            assert!(
                began.elapsed() < Duration::from_secs(60),
                "it comes to an end"
            );
            std::thread::sleep(Duration::from_millis(2));
            self.look(in_sight, scale);
        }
    }

    fn picture(&self, at: Moment) -> &Small {
        self.pictures.picture(at).expect("it is drawn")
    }
}

/// How many pixels within the line round it are not the page's white.
fn inked(picture: &Small) -> usize {
    let wide = usize::try_from(picture.width).expect("small");
    let high = usize::try_from(picture.height).expect("small");
    let pixels = picture.rgba.as_chunks::<4>().0;
    assert_eq!(pixels.len(), wide.saturating_mul(high));
    assert!(pixels.iter().all(|pixel| pixel[3] == 0xFF), "all opaque");
    pixels
        .chunks(wide)
        .take(high.saturating_sub(1))
        .skip(1)
        .flat_map(|row| &row[1..wide.saturating_sub(1)])
        .filter(|pixel| pixel[..3] != [0xFF; 3])
        .count()
}

#[test]
fn a_line_has_its_picture_once_it_is_seen_and_not_before() {
    let mut window = Window::open();
    let first = window.mark((40.0, 40.0));
    let second = window.mark((300.0, 300.0));
    window.settle(&[], 1.0);
    assert_eq!(window.pictures.bytes(), 0, "nobody looks");
    window.settle(&[second], 1.0);
    assert!(window.pictures.picture(first).is_none(), "it is not seen");
    let picture = window.picture(second);
    assert_eq!((picture.width, picture.height), (WIDE, HIGH));
    assert!(inked(picture) > 0, "the mark is in it");
}

/// The mark of the first line is far from that of the second, and is taken away by the third: each
/// picture shows the page as it was, and the document has not moved for it.
#[test]
fn a_picture_is_of_the_moment_and_the_document_stays() {
    let mut window = Window::open();
    let first = window.mark((40.0, 40.0));
    window.does(Command::Edit(Edit::DiscardRedactions));
    let none = window.newest();
    let before = (
        window.viewer.past(DOCUMENT),
        window.viewer.past_count(DOCUMENT),
        window.viewer.undo_and_redo(DOCUMENT),
    );
    window.settle(&[none, first], 1.0);
    assert!(inked(window.picture(first)) > 0, "it was there then");
    assert_eq!(inked(window.picture(none)), 0, "and is gone after");
    let after = (
        window.viewer.past(DOCUMENT),
        window.viewer.past_count(DOCUMENT),
        window.viewer.undo_and_redo(DOCUMENT),
    );
    assert_eq!(before, after);
}

/// After an undo something new is done at the same moment: the line has its own picture.
#[test]
fn another_line_at_the_same_moment_has_another_picture() {
    let mut window = Window::open();
    let was = window.mark((40.0, 40.0));
    window.settle(&[was], 1.0);
    let old = window.picture(was).clone();
    window.does(Command::Undo);
    window.settle(&[was], 1.0);
    assert_eq!(window.picture(was), &old, "taken back, and shown as it was");
    // In the corner of the page, where it stands elsewhere in its picture.
    let is = window.mark((0.0, 0.0));
    assert_eq!(was, is);
    window.look(&[is], 1.0);
    assert!(window.pictures.picture(is).is_none(), "not another's");
    window.settle(&[is], 1.0);
    assert_ne!(window.picture(is), &old);
}

#[test]
fn nothing_is_begun_for_a_busy_window_or_before_it_is_still() {
    let mut window = Window::open();
    let at = window.mark((40.0, 40.0));
    window.look(&[at], 1.0);
    assert!(window.pictures.drawing.is_none(), "just done");
    std::thread::sleep(STILL);
    window
        .pictures
        .attend(&mut window.viewer, DOCUMENT, vec![at], 1.0, true);
    assert!(window.pictures.drawing.is_none(), "the page comes first");
    assert!(window.pictures.wants_a_look());
    window.look(&[at], 1.0);
    assert!(window.pictures.drawing.is_some());
    window.pictures.leave();
    assert!(!window.pictures.wants_a_look(), "nobody looks any more");
}

/// More lines than there is room for, on the finest screen: the bound holds, the pictures in sight stay,
/// and the list comes to rest.
#[test]
fn what_is_held_is_bounded() {
    let mut window = Window::open();
    let room = MOST_BYTES / bytes_of(3.0);
    let lines: Vec<Moment> = (0..room + 5).map(|_| window.mark((40.0, 40.0))).collect();
    window.settle(&lines, 8.0);
    assert!(window.pictures.bytes() <= MOST_BYTES);
    let seen = &lines[room - 1..];
    window.settle(seen, 8.0);
    assert!(window.pictures.bytes() <= MOST_BYTES);
    for at in seen {
        assert_eq!(window.picture(*at).width, WIDE * 3);
    }
}

/// A field as wide as the page is shown from where its words begin, and a small thing in the middle.
#[test]
fn a_thing_larger_than_its_picture_is_shown_from_its_beginning() {
    let shows = |min: (f32, f32), max: (f32, f32)| {
        let place = viewer_core::ReadPlace {
            list: pdf_render::DisplayList::new(pdf_render::Size {
                width: 600.0,
                height: 800.0,
            }),
            at: Some(pdf_render::Rect::from_corners(
                pdf_render::Point::new(min.0, min.1),
                pdf_render::Point::new(max.0, max.1),
            )),
        };
        let target = super::target_of(&place, 1.0).expect("a page with a size");
        move |x, y| target.transform.apply(pdf_render::Point::new(x, y))
    };
    let field = shows((60.0, 400.0), (560.0, 424.0));
    assert!((field(60.0 - BESIDE, 412.0).x).abs() < 0.01);
    assert!(
        (field(60.0, 412.0).y - 24.0).abs() < 0.01,
        "its height is in the middle"
    );
    let tall = shows((60.0, 100.0), (100.0, 700.0));
    assert!((tall(80.0, 700.0 + BESIDE).y).abs() < 0.01, "from its top");
    let middle = tall(80.0, 700.0).x;
    assert!((middle - 36.0).abs() < 0.01);
}
