//! What is written down of a key and a place out of an answer that has not come, and how much is asked.

use std::cell::{Cell, RefCell};
use std::fmt::Write as _;

use viewer_core::{Answer, Command, DocumentId, Query, Zoom};
use viewer_seat::Seat;

use super::{On, Standing, operates, standing_at};
use crate::answering::{Answering, NotYet};
use crate::{Key, Modifiers};

/// A viewer nothing has been heard of, and then one that says nothing has the focus.
struct Silent(Cell<bool>);

impl Answering for Silent {
    fn ask(&self, _: Query<'_>) -> Result<Answer<'_>, NotYet> {
        if self.0.get() {
            Err(NotYet)
        } else {
            Ok(Answer::None)
        }
    }
}

/// Space for a check box nobody had heard of, behind a page turn that takes the focus away: it is not
/// written down as the page's, so it turns no second page.
#[test]
fn a_key_whose_control_was_not_known_does_not_stand_as_the_page_s() {
    let viewer = Silent(Cell::new(true));
    let space = |viewer: &Silent| operates(viewer, Key::Space, Modifiers::NONE);
    let unknown = On::Key(Key::Space, Modifiers::NONE, space(&viewer));
    assert_eq!(unknown.stands(&viewer, true), Standing::NotKnown);
    viewer.0.set(false);
    assert_eq!(unknown.stands(&viewer, true), Standing::NotKnown);
    let the_page_s = On::Key(Key::Space, Modifiers::NONE, space(&viewer));
    assert_eq!(the_page_s.stands(&viewer, true), Standing::There);
}

/// A viewer that keeps count of the pages whose place is asked.
struct Counting {
    viewer: Seat,
    asked: RefCell<Vec<usize>>,
}

impl Answering for Counting {
    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        if let Query::PageGeometry(page) = query {
            self.asked.borrow_mut().push(page);
        }
        Ok(self.viewer.query(query))
    }
}

/// A document of `pages` empty pages, 200 points square, in one column (Table 29's `OneColumn`).
fn a_column(pages: usize) -> Vec<u8> {
    let kids = (0..pages).fold(String::new(), |mut kids, page| {
        let _ = write!(kids, "{} 0 R ", page.saturating_add(3));
        kids
    });
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /PageLayout /OneColumn >>".to_owned(),
        format!("<< /Type /Pages /Count {pages} /Kids [{kids}] >>"),
    ];
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>";
    objects.extend((0..pages).map(|_| page.to_owned()));
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// What stands under a click is asked of the pages shown and of the two beside them, however far into
/// the document they are, and is the page a walk of the whole document finds.
#[test]
fn what_stands_under_a_point_is_asked_of_the_pages_shown() {
    let mut viewer = Seat::here(400, 700, 1.0);
    for command in [
        Command::Open {
            id: DocumentId(1),
            bytes: a_column(60).into(),
            password: None,
            fragment: None,
        },
        Command::Zoom {
            zoom: Zoom::Scale(1.0),
            at: None,
        },
        Command::GoTo(viewer_core::PageTarget::Index(40)),
    ] {
        viewer.handle(command).into_iter().for_each(drop);
    }
    let shown: Vec<usize> = (0..60)
        .filter(|&page| matches!(viewer.query(Query::PageGeometry(page)), Answer::Geometry(_)))
        .collect();
    assert!(shown.len() > 2, "the control: a column is shown, {shown:?}");

    let viewer = Counting {
        viewer,
        asked: RefCell::default(),
    };
    for &page in &shown {
        let Answer::Geometry(placed) = viewer.viewer.query(Query::PageGeometry(page)) else {
            unreachable!("the page is shown");
        };
        let inside = (placed.origin.0 + 5.0, placed.origin.1 + 5.0);
        if inside.1 < 0.0 {
            continue;
        }
        assert_eq!(standing_at(&viewer, inside), Ok(Some((page, placed))));
        let asked = viewer.asked.take();
        assert!(asked.len() <= shown.len().saturating_add(2), "{asked:?}");
    }
    assert_eq!(standing_at(&viewer, (-5.0, 5.0)), Ok(None));
}
