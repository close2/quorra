//! `Command::RotateView` (ADR 11248): the view turned by quarters added to ISO 32000-2 §7.7.3.3's
//! `/Rotate`, and every place that maps between the page and the screen turned with it.
//!
//! The expected places are worked out here from Table 31's own words, "[t]he number of degrees by
//! which the page shall be rotated clockwise when displayed or printed", and never from the
//! program's transform: [`Page::place`] turns a point of the page about it by hand.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use pdf_model::viewer_preferences::PageLayout;
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, FocusMove, Holding, PageTarget, PointerAction,
    Printing, Query, RotateView, Selection, Sheet, ViewTurn, Viewer, Viewing, Zoom,
};

const DOCUMENT: DocumentId = DocumentId(1);
/// The pages' width and height in user space.
const SIZE: (f32, f32) = (200.0, 300.0);
const LINK: ObjectId = ObjectId::new(8, 0);
const FIELD: ObjectId = ObjectId::new(9, 0);
const NOTE: ObjectId = ObjectId::new(10, 0);
const LINK_RECT: [f32; 4] = [20.0, 250.0, 60.0, 270.0];
const FIELD_RECT: [f32; 4] = [20.0, 100.0, 120.0, 130.0];
const NOTE_RECT: [f32; 4] = [150.0, 40.0, 170.0, 60.0];
const WINDOW_RECT: [f32; 4] = [90.0, 200.0, 190.0, 240.0];

/// Two pages, each turned by `rotate`: words at (40, 180), a link to a place on the second page, a
/// text field, and a note with its window open.
fn fixture(rotate: i32) -> Vec<u8> {
    let content = "BT /F1 20 Tf 40 180 Td (Hello) Tj ET";
    let rect = |[a, b, c, d]: [f32; 4]| format!("[{a} {b} {c} {d}]");
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [9 0 R] \
         /DA (/F1 12 Tf 0 g) /DR << /Font << /F1 5 0 R >> >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /Rotate {rotate} \
         /MediaBox [0 0 {} {}] /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 6 0 R \
         /Annots [8 0 R 9 0 R 10 0 R 11 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 6 0 R >>\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         6 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         7 0 obj\nnull\nendobj\n\
         8 0 obj\n<< /Type /Annot /Subtype /Link /Rect {} /Border [0 0 0] \
         /Dest [4 0 R /XYZ 50 250 2] >>\nendobj\n\
         9 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (abc) /Rect {} \
         /DA (/F1 12 Tf 0 g) >>\nendobj\n\
         10 0 obj\n<< /Type /Annot /Subtype /Text /Rect {} /Contents (a note) /Popup 11 0 R \
         >>\nendobj\n\
         11 0 obj\n<< /Type /Annot /Subtype /Popup /Parent 10 0 R /Rect {} /Open true \
         >>\nendobj\n",
        SIZE.0,
        SIZE.1,
        content.len(),
        rect(LINK_RECT),
        rect(FIELD_RECT),
        rect(NOTE_RECT),
        rect(WINDOW_RECT),
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

fn send(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

/// The fixture open in a window of `viewport` pixels, its page at `zoom`.
fn opened(rotate: i32, viewport: (u32, u32), zoom: Zoom) -> Viewer {
    let mut viewer = Viewer::new(viewport.0, viewport.1, 1.0);
    send(
        &mut viewer,
        Command::Open {
            id: DOCUMENT,
            bytes: fixture(rotate).into(),
            password: None,
            fragment: None,
        },
    );
    send(&mut viewer, Command::Zoom { zoom, at: None });
    viewer
}

/// How one page lies on the screen by this file's own reckoning.
#[derive(Debug, Clone, Copy)]
struct Page {
    /// Quarter turns clockwise, the page's own and the view's together.
    quarters: u16,
    origin: (f32, f32),
    scale: f32,
}

impl Page {
    /// The page's extent as it lies.
    fn extent(quarters: u16) -> (f32, f32) {
        if quarters.is_multiple_of(2) {
            SIZE
        } else {
            (SIZE.1, SIZE.0)
        }
    }

    /// Where the page `index` of `viewer` lies, whose extent is checked against the turn.
    fn of(viewer: &Viewer, index: usize, quarters: u16) -> Self {
        let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(index)) else {
            panic!("page {index} is on the screen");
        };
        assert_eq!(
            (geometry.page.width, geometry.page.height),
            Self::extent(quarters % 4),
            "page {index} lies the other way"
        );
        Self {
            quarters: quarters % 4,
            origin: geometry.origin,
            scale: geometry.scale,
        }
    }

    /// Where the point (x, y) of user space is on the screen, y counted down.
    ///
    /// Upright, x runs right and y up. A quarter turn clockwise sends the top edge to the right, so
    /// the page's bottom left corner comes to the top left: y runs right and x down. The other two
    /// follow by turning again.
    fn place(self, (x, y): (f32, f32)) -> (f32, f32) {
        let (width, height) = SIZE;
        let (right, down) = match self.quarters {
            0 => (x, height - y),
            1 => (y, x),
            2 => (width - x, y),
            _ => (height - y, width - x),
        };
        (
            self.origin.0 + right * self.scale,
            self.origin.1 + down * self.scale,
        )
    }

    /// The box `rect` of user space covers on the screen.
    fn covers(self, [x0, y0, x1, y1]: [f32; 4]) -> [f32; 4] {
        let (a, b) = (self.place((x0, y0)), self.place((x1, y1)));
        [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
    }

    fn middle_of(self, rect: [f32; 4]) -> (f32, f32) {
        self.place((
            f32::midpoint(rect[0], rect[2]),
            f32::midpoint(rect[1], rect[3]),
        ))
    }
}

/// The box a quadrilateral covers.
fn boxed(quad: [f32; 8]) -> [f32; 4] {
    let corners = quad.as_chunks::<2>().0;
    let across = corners.iter().map(|corner| corner[0]);
    let down = corners.iter().map(|corner| corner[1]);
    [
        across.clone().fold(f32::MAX, f32::min),
        down.clone().fold(f32::MAX, f32::min),
        across.fold(f32::MIN, f32::max),
        down.fold(f32::MIN, f32::max),
    ]
}

#[track_caller]
fn same(what: &str, got: [f32; 4], wanted: [f32; 4]) {
    assert!(
        got.iter()
            .zip(wanted)
            .all(|(got, wanted)| (got - wanted).abs() < 0.05),
        "{what} is at {got:?} and the page has it at {wanted:?}"
    );
}

/// `check` over the page's own turn, 0 and 90 degrees, and each turn of the view on top of it, with
/// the quarters the two come to.
fn at_every_turn(zoom: Zoom, check: impl Fn(&mut Viewer, u16)) {
    for (rotate, own) in [(0, 0), (90, 1)] {
        for view in 0_u16..4 {
            let mut viewer = opened(rotate, (400, 400), zoom);
            for _ in 0..view {
                send(&mut viewer, Command::RotateView(RotateView::Right));
            }
            check(&mut viewer, view.saturating_add(own));
        }
    }
}

/// The view's turns go round in both directions, *As in the File* undoes them all, and the answer
/// about the view says how it stands.
#[test]
fn the_view_turns_both_ways_and_back() {
    let mut viewer = opened(0, (400, 400), Zoom::FitPage);
    let turned = |viewer: &Viewer| match viewer.query(Query::View) {
        Answer::View(Viewing { turned, .. }) => turned.expect("an answer states the turn"),
        other => panic!("{other:?}"),
    };
    assert_eq!(turned(&viewer), ViewTurn::None);
    for (asked, wanted) in [
        (RotateView::Right, ViewTurn::Quarter),
        (RotateView::Right, ViewTurn::Half),
        (RotateView::Right, ViewTurn::ThreeQuarters),
        (RotateView::Right, ViewTurn::None),
        (RotateView::Left, ViewTurn::ThreeQuarters),
        (RotateView::Left, ViewTurn::Half),
        (RotateView::AsInTheFile, ViewTurn::None),
    ] {
        send(&mut viewer, Command::RotateView(asked));
        assert_eq!(turned(&viewer), wanted, "after {asked:?}");
        Page::of(&viewer, 0, wanted.degrees() / 90);
    }
}

/// A field, a link, a note with its window, and the frame around what the keyboard is on lie where
/// the turned page has them, and the pointer finds them there.
#[test]
fn what_stands_on_the_page_turns_with_it() {
    at_every_turn(Zoom::Scale(1.25), |viewer, quarters| {
        let page = Page::of(viewer, 0, quarters);

        let Answer::Fields(fields) = viewer.query(Query::Fields) else {
            panic!("the page has a field");
        };
        same(
            "the field",
            boxed(fields[0].widgets[0].quad),
            page.covers(FIELD_RECT),
        );
        let at = page.middle_of(FIELD_RECT);
        assert!(matches!(
            viewer.query(Query::FieldAt(at)),
            Answer::Field { .. }
        ));

        let at = page.middle_of(LINK_RECT);
        assert!(matches!(
            viewer.query(Query::LinkAt(at)),
            Answer::Link(true)
        ));

        for holding in [
            Holding::At(page.middle_of(NOTE_RECT)),
            Holding::Object(NOTE),
        ] {
            let Answer::Annotation { annotation, quad } = viewer.query(Query::Annotation(holding))
            else {
                panic!("the note can be held by {holding:?} at {quarters}");
            };
            assert_eq!(annotation, NOTE);
            same("the held note", boxed(quad), page.covers(NOTE_RECT));
        }

        let Answer::Popups(windows) = viewer.query(Query::Popups) else {
            panic!("the note's window is open");
        };
        same(
            "the note's window",
            boxed(windows[0].quad),
            page.covers(WINDOW_RECT),
        );

        send(viewer, Command::Focused(FocusMove::Next));
        let Answer::Focus { object, quad } = viewer.query(Query::Focus) else {
            panic!("the keyboard is on something");
        };
        let rect = if object == LINK {
            LINK_RECT
        } else {
            FIELD_RECT
        };
        assert!(object == LINK || object == FIELD, "{object:?}");
        same("the frame", boxed(quad), page.covers(rect));
    });
}

/// What the quads that lie in `within` cover together: a line that does not run along the screen is
/// marked a glyph at a time.
fn around(quads: &[[f32; 8]], within: [f32; 4]) -> [f32; 4] {
    quads
        .iter()
        .map(|quad| boxed(*quad))
        .filter(|quad| {
            quad[0] >= within[0] - 1.0
                && quad[1] >= within[1] - 1.0
                && quad[2] <= within[2] + 1.0
                && quad[3] <= within[3] + 1.0
        })
        .reduce(|all, quad| {
            [
                all[0].min(quad[0]),
                all[1].min(quad[1]),
                all[2].max(quad[2]),
                all[3].max(quad[3]),
            ]
        })
        .expect("something is marked where the words are")
}

/// The words marked keep being marked through a turn, and their marks, a search's marks and the
/// pointer over words lie on the turned words.
#[test]
fn marked_and_found_words_turn_with_the_page() {
    // Where the words are is read once from the upright page, whose user space the screen is.
    let mut upright = opened(0, (400, 400), Zoom::Scale(1.0));
    let page = Page::of(&upright, 0, 0);
    send(&mut upright, Command::Select(Selection::All));
    let Answer::Selected(selected) = upright.query(Query::Selection) else {
        panic!("the page has words");
    };
    let shown = boxed(selected.quads[0]);
    let words = [
        shown[0] - page.origin.0,
        SIZE.1 - (shown[3] - page.origin.1),
        shown[2] - page.origin.0,
        SIZE.1 - (shown[1] - page.origin.1),
    ];
    assert!(
        words[0] >= 39.0 && words[1] < 181.0 && words[3] > 185.0,
        "control: the words are at {words:?}"
    );

    at_every_turn(Zoom::Scale(1.0), |viewer, quarters| {
        send(viewer, Command::RotateView(RotateView::Left));
        send(viewer, Command::Select(Selection::All));
        send(viewer, Command::RotateView(RotateView::Right));
        let page = Page::of(viewer, 0, quarters);
        let Answer::Selected(selected) = viewer.query(Query::Selection) else {
            panic!("the words are still marked");
        };
        // The page's words, then what the field shows.
        assert_eq!(selected.text, "Hello\nabc");
        same(
            "the marking",
            around(&selected.quads, page.covers(words)),
            page.covers(words),
        );
        let Answer::Found(found) = viewer.query(Query::Find("hello")) else {
            panic!("the word is on the page");
        };
        same(
            "the word found",
            around(&found[0], page.covers(words)),
            page.covers(words),
        );
        assert!(matches!(
            viewer.query(Query::TextAt(page.middle_of(words))),
            Answer::OverText(true)
        ));

        // Marking by a drag from the word's one end to the other, wherever they lie now.
        send(viewer, Command::Select(Selection::None));
        let across = f32::midpoint(words[1], words[3]);
        for (action, x) in [
            (PointerAction::Pressed, words[0] + 1.0),
            (PointerAction::Dragged, words[2] - 1.0),
            (PointerAction::Released, words[2] - 1.0),
        ] {
            send(
                viewer,
                Command::Pointer {
                    at: page.place((x, across)),
                    action,
                },
            );
        }
        let Answer::Selected(selected) = viewer.query(Query::Selection) else {
            panic!("the drag marked words at {quarters}");
        };
        assert_eq!(selected.text, "Hello", "at {quarters}");
    });
}

/// A thing dragged on the turned page moves in the page's own space by the way it was dragged, and
/// words highlighted there are highlighted in the file where they stand.
#[test]
fn an_edit_on_a_turned_view_lands_where_it_was_made() {
    at_every_turn(Zoom::Scale(1.0), |viewer, quarters| {
        let page = Page::of(viewer, 0, quarters);
        let from = page.middle_of(NOTE_RECT);
        let to = page.place((60.0, 220.0));
        send(
            viewer,
            Command::Edit(Edit::Move {
                annotation: NOTE,
                from,
                to,
            }),
        );
        // The note's middle was at (160, 50), so it goes by (-100, 170).
        let Answer::Annotation { quad, .. } =
            viewer.query(Query::Annotation(Holding::Object(NOTE)))
        else {
            panic!("the note is there");
        };
        same(
            "the moved note",
            boxed(quad),
            page.covers([50.0, 210.0, 70.0, 230.0]),
        );
        let saved = send(viewer, Command::Save);
        let bytes = saved
            .iter()
            .find_map(|event| match event {
                Event::Saved { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .expect("the move is saved");
        let saved = pdf_syntax::Document::open(bytes).expect("the save opens");
        let note = saved.get(NOTE);
        let rect = saved.get_key(note.as_dict().expect("the note"), "Rect");
        let rect: Vec<f64> = rect
            .as_array()
            .expect("a rectangle")
            .iter()
            .filter_map(pdf_syntax::Object::as_number)
            .collect();
        assert!(
            rect.iter()
                .zip([50.0, 210.0, 70.0, 230.0])
                .all(|(got, wanted)| (got - wanted).abs() < 0.05),
            "{rect:?} at {quarters}"
        );
    });
}

/// §12.3.2.2's place is put at the window's corner as the page then lies: the point (50, 250) of the
/// second page, at twice its size.
#[test]
fn a_destination_is_found_on_the_turned_page() {
    for turns in 0..4 {
        let mut viewer = opened(0, (100, 100), Zoom::Scale(2.0));
        for _ in 0..turns {
            send(&mut viewer, Command::RotateView(RotateView::Right));
        }
        send(&mut viewer, Command::Activate(LINK));
        let page = Page::of(&viewer, 1, turns);
        let (x, y) = page.place((50.0, 250.0));
        // A window at the page's far edges cannot show the point at its corner; 100 pixels of the
        // 400 by 600 are never that far here except across a page turned half or three quarters.
        let (width, height) = Page::extent(turns);
        let furthest = (100.0 - width * 2.0, 100.0 - height * 2.0);
        let wanted = |place: f32, origin: f32, furthest: f32| {
            place.abs() < 1.0 || (origin - furthest).abs() < 1.0
        };
        assert!(
            wanted(x, page.origin.0, furthest.0) && wanted(y, page.origin.1, furthest.1),
            "the place is at ({x}, {y}) of the window after {turns} turns"
        );
    }
}

/// Fitting the page and its width measure the page as it lies: 200 by 300 upright and 300 by 200
/// after a quarter, in a window of 600 by 600.
#[test]
fn a_fit_measures_the_page_as_it_lies() {
    for (zoom, upright, turned) in [(Zoom::FitWidth, 3.0, 2.0), (Zoom::FitPage, 2.0, 2.0)] {
        let mut viewer = opened(0, (600, 600), zoom);
        assert!((Page::of(&viewer, 0, 0).scale - upright).abs() < 0.02);
        send(&mut viewer, Command::RotateView(RotateView::Left));
        assert!((Page::of(&viewer, 0, 3).scale - turned).abs() < 0.02);
    }
}

/// Two pages beside each other each lie turned, the second to the right of the first by the width
/// that has now.
#[test]
fn two_pages_beside_each_other_are_both_turned() {
    let mut viewer = opened(0, (900, 400), Zoom::Scale(1.0));
    send(&mut viewer, Command::Layout(PageLayout::TwoPageLeft));
    let apart = |viewer: &Viewer, quarters| {
        let (one, two) = (Page::of(viewer, 0, quarters), Page::of(viewer, 1, quarters));
        assert!((one.origin.1 - two.origin.1).abs() < 0.01);
        two.origin.0 - one.origin.0
    };
    let upright = apart(&viewer, 0);
    send(&mut viewer, Command::RotateView(RotateView::Right));
    let turned = apart(&viewer, 1);
    assert!(
        (turned - upright - 100.0).abs() < 0.01,
        "{upright} {turned}"
    );
}

/// What stood in the middle of the window stands there after a turn, in a column too, where the
/// middle is on the page after the current one.
#[test]
fn what_was_looked_at_stays_in_the_middle() {
    for (layout, index, scroll) in [
        (PageLayout::SinglePage, 0, (100.0, 400.0)),
        (PageLayout::OneColumn, 1, (300.0, 1500.0)),
    ] {
        for asked in [RotateView::Left, RotateView::Right] {
            let mut viewer = opened(0, (300, 300), Zoom::Scale(4.0));
            send(&mut viewer, Command::Layout(layout));
            send(
                &mut viewer,
                Command::Scroll {
                    dx: scroll.0,
                    dy: scroll.1,
                },
            );
            let before = Page::of(&viewer, index, 0);
            let looked_at = (
                (150.0 - before.origin.0) / 4.0,
                SIZE.1 - (150.0 - before.origin.1) / 4.0,
            );
            assert!((0.0..=SIZE.1).contains(&looked_at.1), "{looked_at:?}");
            send(&mut viewer, Command::RotateView(asked));
            let quarters = if asked == RotateView::Right { 1 } else { 3 };
            let (x, y) = Page::of(&viewer, index, quarters).place(looked_at);
            assert!(
                (x - 150.0).abs() <= 1.0 && (y - 150.0).abs() <= 1.0,
                "{looked_at:?} went to ({x}, {y}) under {layout:?}"
            );
        }
    }
}

/// A printer is given the page as the file has it, while the screen goes on showing it turned.
#[test]
fn a_print_does_not_turn() {
    let mut viewer = opened(0, (400, 400), Zoom::FitPage);
    send(&mut viewer, Command::RotateView(RotateView::Right));
    send(
        &mut viewer,
        Command::Print(Printing::Start(Sheet {
            media: None,
            scale: 1.0,
            page_scale: 1.0,
        })),
    );
    for index in [0, 1] {
        let Answer::PrintSize(size) = viewer.query(Query::PrintSize(index)) else {
            panic!("page {index} is printed");
        };
        assert_eq!((size.width, size.height), SIZE);
        let Answer::PrintPage(page) = viewer.query(Query::PrintPage(index)) else {
            panic!("page {index} is printed");
        };
        assert_eq!(
            (page.list.page_size.width, page.list.page_size.height),
            SIZE
        );
    }
    Page::of(&viewer, 0, 1);
    send(&mut viewer, Command::Print(Printing::Finish));
    Page::of(&viewer, 0, 1);
}

/// Nothing is written by a turn: the document is as it was, there is nothing to undo, another
/// document is not turned, and one opened again lies as its file says.
#[test]
fn a_turn_is_of_this_document_s_view_and_ends_with_it() {
    let mut viewer = opened(90, (400, 400), Zoom::FitPage);
    send(&mut viewer, Command::RotateView(RotateView::Right));
    assert!(matches!(viewer.query(Query::Dirty), Answer::Dirty(false)));
    send(&mut viewer, Command::Undo);
    Page::of(&viewer, 0, 2);
    let open = |viewer: &mut Viewer, id| {
        send(
            viewer,
            Command::Open {
                id,
                bytes: fixture(0).into(),
                password: None,
                fragment: None,
            },
        );
    };
    open(&mut viewer, DocumentId(2));
    Page::of(&viewer, 0, 0);
    send(&mut viewer, Command::Focus(DOCUMENT));
    Page::of(&viewer, 0, 2);
    send(&mut viewer, Command::Close(DOCUMENT));
    send(&mut viewer, Command::Close(DocumentId(2)));
    open(&mut viewer, DOCUMENT);
    Page::of(&viewer, 0, 0);
}

/// A step back along the history goes to the place that was left and leaves the view turned as it is
/// now; a view restored whole is turned as it was.
#[test]
fn the_history_keeps_the_turn_and_a_restored_view_brings_its_own() {
    let mut viewer = opened(0, (400, 400), Zoom::FitPage);
    send(&mut viewer, Command::RotateView(RotateView::Right));
    let Answer::View(turned) = viewer.query(Query::View) else {
        panic!("there is a view");
    };
    send(&mut viewer, Command::GoTo(PageTarget::Last));
    send(&mut viewer, Command::RotateView(RotateView::Right));
    send(&mut viewer, Command::History(viewer_core::Retrace::Back));
    Page::of(&viewer, 0, 2);
    send(&mut viewer, Command::View(turned));
    Page::of(&viewer, 0, 1);
}

/// A page being read on a host's thread while the view is turned is not shown the way it was read:
/// it is handed out again and lies turned.
#[test]
fn a_read_that_was_out_when_the_view_turned_is_made_again() {
    let mut viewer = opened(0, (400, 400), Zoom::FitPage);
    viewer
        .handle_unread(Command::GoTo(PageTarget::Next))
        .for_each(drop);
    let out = viewer
        .read_out((400, 400), 1.0)
        .expect("the page is handed out");
    send(&mut viewer, Command::RotateView(RotateView::Right));
    let read = out.read(&pdf_model::progress::Parts::new());
    viewer.anticipated(read, None).for_each(drop);
    assert!(viewer.awaits_a_read());
    let again = viewer
        .read_out((400, 400), 1.0)
        .expect("and once more, turned");
    let read = again.read(&pdf_model::progress::Parts::new());
    viewer.anticipated(read, None).for_each(drop);
    viewer.read_the_rest().for_each(drop);
    assert!(!viewer.awaits_a_read());
    Page::of(&viewer, 1, 1);
}
