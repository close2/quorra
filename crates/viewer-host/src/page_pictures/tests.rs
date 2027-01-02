//! The pictures of the pages held against a real document: which are drawn, when, and what becomes of them.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "a test document of a few pages, counted in small numbers"
)]

use std::fmt::Write as _;
use std::ops::Range;
use std::time::{Duration, Instant};

use viewer_core::{Command, DocumentId, Edit, PageWork, WhichPages};
use viewer_seat::Seat;

use super::{AT_ONCE, PagePictures};

const DOCUMENT: DocumentId = DocumentId(1);

/// The longer side a picture is shown with here.
const SIDE: f32 = 100.0;

/// `count` pages of 200 by 100, where page `n`, counted from nought, has a black bar `10 * n` high at its foot.
fn file(count: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..count).map(|n| format!("{} 0 R", 3 + 2 * n)).collect();
    let mut file = format!(
        "%PDF-2.0\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [{}] \
         /Count {count} /MediaBox [0 0 200 100] >>\nendobj\n",
        kids.join(" ")
    );
    for n in 0..count {
        let drawn = format!("0 0 200 {} re f", 10 * n);
        let _ = write!(
            file,
            "{} 0 obj\n<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>\nendobj\n{} 0 obj\n<< /Length {} >>\n\
             stream\n{drawn}\nendstream\nendobj\n",
            3 + 2 * n,
            4 + 2 * n,
            4 + 2 * n,
            drawn.len()
        );
    }
    file.push_str("trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    file.into_bytes()
}

struct Window {
    viewer: Seat,
    pictures: PagePictures,
}

impl Window {
    fn open(count: usize) -> Self {
        let mut viewer = crate::loading::viewer((400, 400));
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: file(count).into(),
                password: None,
                fragment: None,
            })
            .into_iter()
            .for_each(drop);
        Self {
            viewer,
            pictures: PagePictures::default(),
        }
    }

    fn look(&mut self, in_sight: Range<usize>, side: f32, busy: bool) -> Vec<usize> {
        self.pictures
            .attend(&mut self.viewer, DOCUMENT, in_sight, side, 1.0, busy)
    }

    /// Looks until nothing is wanted any more: every page that got a picture.
    fn settle(&mut self, in_sight: Range<usize>, side: f32) -> Vec<usize> {
        let began = Instant::now();
        let mut came = self.look(in_sight.clone(), side, false);
        while self.pictures.wants_a_look() {
            assert!(
                began.elapsed() < Duration::from_secs(60),
                "it comes to an end"
            );
            std::thread::sleep(Duration::from_millis(2));
            came.extend(self.look(in_sight.clone(), side, false));
        }
        came.sort_unstable();
        came
    }

    /// How high the black bar is in the picture of `page`, as a part of ten of the page.
    fn bar(&self, page: usize) -> u32 {
        let picture = self.pictures.picture(page).expect("it is drawn");
        let pixels = picture.rgba.as_chunks::<4>().0;
        let middle = usize::try_from(picture.width / 2).expect("small");
        let wide = usize::try_from(picture.width).expect("small");
        let black = pixels
            .iter()
            .skip(middle)
            .step_by(wide)
            .filter(|pixel| pixel[0] < 0x40)
            .count();
        u32::try_from(black * 10)
            .expect("small")
            .div_ceil(picture.height)
    }
}

/// Only what is in sight is drawn, in the shape of the page: 200 by 100 is half as high as wide.
#[test]
fn a_page_is_drawn_once_it_is_seen_and_no_other() {
    let mut window = Window::open(9);
    assert_eq!(window.settle(2..5, SIDE), [2, 3, 4]);
    let picture = window.pictures.picture(3).expect("drawn");
    assert_eq!((picture.width, picture.height), (100, 50));
    assert_eq!(window.bar(3), 3);
    assert!(window.pictures.picture(1).is_none() && window.pictures.picture(5).is_none());
    assert_eq!(window.settle(2..5, SIDE), [0_usize; 0], "and once only");
}

/// While the page a person reads is on its way nothing is drawn, and what is being drawn stops.
#[test]
fn a_page_that_is_waited_for_goes_first() {
    let mut window = Window::open(9);
    let _ = window.look(0..9, SIDE, true);
    assert!(window.pictures.drawing.is_empty());
    std::thread::sleep(super::STILL);
    let _ = window.look(0..9, SIDE, false);
    assert_eq!(window.pictures.drawing.len(), AT_ONCE);
    let _ = window.look(0..9, SIDE, true);
    assert!(window.pictures.drawing.is_empty());
    assert!(window.pictures.wants_a_look(), "they are drawn later");
}

/// A picture goes where its page goes, and is drawn again once the page is another.
#[test]
fn a_picture_goes_with_its_page_and_is_made_again() {
    let mut window = Window::open(4);
    window.settle(0..4, SIDE);
    let work = |window: &mut Window, which: usize, work: PageWork| {
        window
            .viewer
            .handle(Command::Edit(Edit::Pages {
                which: WhichPages::These(vec![which]),
                work,
            }))
            .into_iter()
            .for_each(drop);
    };
    work(&mut window, 0, PageWork::Delete);
    window
        .pictures
        .rearranged(DOCUMENT, &[None, Some(0), Some(1), Some(2)]);
    assert_eq!(window.bar(0), 1, "what was the second page stands first");
    assert!(window.pictures.picture(3).is_none());
    assert_eq!(window.settle(0..3, SIDE), [0, 1, 2], "and is drawn again");
    work(
        &mut window,
        1,
        PageWork::Turn(viewer_core::ViewTurn::Quarter),
    );
    window.settle(0..3, SIDE);
    let turned = window.pictures.picture(1).expect("drawn");
    assert_eq!((turned.width, turned.height), (50, 100));
}

/// From the grid back to the list nothing is drawn again; into it, everything larger is.
#[test]
fn a_larger_picture_does_for_a_smaller_one() {
    let mut window = Window::open(3);
    window.settle(0..3, SIDE);
    assert_eq!(window.settle(0..3, SIDE * 1.5), [0, 1, 2]);
    assert_eq!(window.settle(0..3, SIDE), [0_usize; 0]);
}

/// What is held has a bound, and what is in sight is never given up for it.
#[test]
fn what_is_held_has_a_bound() {
    let mut window = Window::open(1);
    window.look(0..1, SIDE, true);
    let of = |bytes: usize| {
        Some(crate::step_pictures::Small {
            width: 1,
            height: 1,
            rgba: std::sync::Arc::new(vec![0; bytes]),
        })
    };
    window.pictures.keep(0, 100, of(super::MOST_BYTES / 2));
    for page in 1..6 {
        window.pictures.keep(page, 100, of(super::MOST_BYTES / 4));
        assert!(window.pictures.bytes() <= super::MOST_BYTES);
    }
    assert!(window.pictures.picture(0).is_some(), "in sight");
    assert!(window.pictures.picture(5).is_some(), "the newest");
    assert!(window.pictures.picture(1).is_none());
}
