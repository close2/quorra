//! The next page read while the reader looks at this one, and the pages left kept
//! (`doc/questions/A1203`, ADRs 4227, 4228 and 10138).
//!
//! Every expectation is one of the owner's conditions for the read ahead, or the rule that a page
//! kept off the screen draws exactly what reading it again would — no clause decides either,
//! because neither changes a mark. Whether a turn interpreted anything is read off
//! `pdf_model::progress::Progress`, which the interpreter publishes to every few dozen operators of
//! a page's own stream: each fixture page states thousands, so a turn that interprets is seen, and
//! each test that asserts "nothing was interpreted" has a control beside it in which something is.

#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::progress::Progress;
use viewer_core::{Command, DocumentId, Event, PageTarget, RenderRequest, Rendered, Viewer};

/// The one document these tests open.
const DOCUMENT: DocumentId = DocumentId(1);

/// Fills on each page: far past the interpreter's publishing interval.
const FILLS: usize = 3_000;

/// Four pages, each `FILLS` rectangle fills of its own grey.
fn four_pages() -> Vec<u8> {
    pages_of(4)
}

/// `pages` pages, each `FILLS` rectangle fills of its own grey.
fn pages_of(pages: usize) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {pages} >>",
            (0..pages)
                .map(|page| format!("{} 0 R", page.saturating_mul(2).saturating_add(3)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ];
    for page in 0..pages {
        let mut content = format!("0.{page} g");
        for at in 0..FILLS {
            let _ = write!(
                content,
                " {} {} 2 2 re f",
                at % 590,
                (at / 590).saturating_mul(3)
            );
        }
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents {} 0 R >>",
            page.saturating_mul(2).saturating_add(4)
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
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

/// The render request among `events`.
fn asked(events: &[Event]) -> RenderRequest {
    events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request.clone()),
            _ => None,
        })
        .expect("a render was asked for")
}

/// Plays a tier-two host: says the request's frame went up.
fn present(viewer: &mut Viewer, request: &RenderRequest) {
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Presented,
        })
        .for_each(drop);
}

/// A viewer with the fixture open and page one presented, and page one's request.
fn presenting() -> (Viewer, RenderRequest) {
    let mut viewer = Viewer::new(600, 800, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: four_pages().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let first = asked(&events);
    present(&mut viewer, &first);
    (viewer, first)
}

/// `command` handled, and how many operators any interpretation it caused published.
fn watched(viewer: &mut Viewer, command: Command) -> (Vec<Event>, u64) {
    let progress = Progress::new();
    let events = progress.watch(|| viewer.handle(command).collect());
    (events, progress.read().operators)
}

/// Nothing is handed out before the page in front has gone up, so page one pays nothing; once it
/// has, the page after it is.
#[test]
fn nothing_is_read_ahead_before_the_page_in_front_is_presented() {
    let mut viewer = Viewer::new(600, 800, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: four_pages().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        viewer.read_ahead().is_none(),
        "read ahead of page one's frame"
    );
    present(&mut viewer, &asked(&events));
    let ahead = viewer
        .read_ahead()
        .expect("the next page, once page one is up");
    assert_eq!(ahead.page(), 1);
    assert!(viewer.read_ahead().is_none(), "one read out at a time");
}

/// A turn onto a page read ahead interprets nothing, and asks for the list the read made; the
/// same turn with nothing read ahead interprets, which is the control that the instrument sees.
#[test]
fn a_turn_onto_the_page_read_ahead_interprets_nothing() {
    let (mut cold, _) = presenting();
    let (events, operators) = watched(&mut cold, Command::GoTo(PageTarget::Next));
    assert!(operators > 0, "a turn with nothing read ahead interprets");
    let unread = asked(&events);

    let (mut viewer, _) = presenting();
    let ahead = viewer.read_ahead().expect("page two");
    let read = ahead.read();
    assert!(!read.cancelled());
    assert!(viewer.read_ahead_done(read), "kept");
    let (events, operators) = watched(&mut viewer, Command::GoTo(PageTarget::Next));
    assert_eq!(
        operators, 0,
        "the turn interpreted the page read ahead again"
    );
    let turned = asked(&events);
    assert_eq!(turned.page, 1);
    assert_eq!(
        format!("{:?}", turned.list),
        format!("{:?}", unread.list),
        "the page read ahead draws what the page read on the turn draws"
    );
}

/// A command that changes what the page draws cancels the read out, and what it then returns is
/// dropped; which commands let the read run is `tests/scroll_reads_ahead.rs`'s.
#[test]
fn a_change_of_ink_cancels_the_read_ahead_and_its_read_is_dropped() {
    let (mut viewer, _) = presenting();
    let ahead = viewer.read_ahead().expect("page two");
    viewer.handle(Command::Separations(true)).for_each(drop);
    let read = ahead.read();
    assert!(read.cancelled(), "a command came in and the read ran on");
    assert!(!viewer.read_ahead_done(read));
    let (_, operators) = watched(&mut viewer, Command::GoTo(PageTarget::Next));
    assert!(operators > 0, "a dropped read was used");
}

/// A turn back finds the page just left: no interpretation, and the very list it drew before.
#[test]
fn a_turn_back_finds_the_page_just_left() {
    let (mut viewer, first) = presenting();
    let events: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Next)).collect();
    present(&mut viewer, &asked(&events));
    let (events, operators) = watched(&mut viewer, Command::GoTo(PageTarget::Previous));
    assert_eq!(operators, 0, "the turn back interpreted the page just left");
    let back = asked(&events);
    assert_eq!(back.page, 0);
    assert!(Arc::ptr_eq(&back.list, &first.list));
}

/// What the screen's own pages are dropped for drops the kept ones: a change of ink — here
/// §10.8.3's simulation switched on — and the turn back reads the page again.
#[test]
fn a_change_of_ink_drops_the_page_kept() {
    let (mut viewer, first) = presenting();
    let events: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Next)).collect();
    present(&mut viewer, &asked(&events));
    let events: Vec<Event> = viewer.handle(Command::Separations(true)).collect();
    if let Some(request) = events.iter().find_map(|event| match event {
        Event::NeedsRender(request) => Some(request.clone()),
        _ => None,
    }) {
        present(&mut viewer, &request);
    }
    let (events, operators) = watched(&mut viewer, Command::GoTo(PageTarget::Previous));
    assert!(operators > 0, "a page kept under the old ink was used");
    assert!(!Arc::ptr_eq(&asked(&events).list, &first.list));
}

/// A host that keeps nothing across pages — a memo budget of zero — gets no read ahead and keeps
/// no page behind.
#[test]
fn a_memo_budget_of_zero_reads_nothing_ahead_and_keeps_nothing() {
    let (mut viewer, first) = presenting();
    viewer.handle(Command::MemoBudget(0)).for_each(drop);
    assert!(viewer.read_ahead().is_none());
    let events: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Next)).collect();
    present(&mut viewer, &asked(&events));
    let (events, operators) = watched(&mut viewer, Command::GoTo(PageTarget::Previous));
    assert!(operators > 0);
    assert!(!Arc::ptr_eq(&asked(&events).list, &first.list));
}

/// Every render request among `events`.
fn all_asked(events: &[Event]) -> Vec<RenderRequest> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::NeedsRender(request) => Some(request.clone()),
            _ => None,
        })
        .collect()
}

/// Says every frame `events` asked for went up, and every frame that asked for in turn.
fn present_all(viewer: &mut Viewer, events: &[Event]) {
    let mut owed = all_asked(events);
    while let Some(request) = owed.pop() {
        let answered: Vec<Event> = viewer
            .handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Presented,
            })
            .collect();
        owed.extend(all_asked(&answered));
    }
}

/// A viewer showing Table 29's `TwoPageLeft` spread of pages one and two, both presented.
fn presenting_a_spread() -> Viewer {
    let mut viewer = Viewer::new(1200, 800, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: four_pages().into(),
            password: None,
            fragment: None,
        })
        .collect();
    present_all(&mut viewer, &opened);
    let arranged: Vec<Event> = viewer
        .handle(Command::Layout(
            pdf_model::viewer_preferences::PageLayout::TwoPageLeft,
        ))
        .collect();
    present_all(&mut viewer, &arranged);
    viewer
}

/// Under a two-page arrangement both pages of the next spread are read ahead, one read after the
/// other, and the turn onto that spread interprets neither (ADR 4245). The control is the same
/// turn with nothing read ahead.
#[test]
fn a_spread_reads_both_pages_of_the_next_spread_ahead() {
    let mut cold = presenting_a_spread();
    let (_, operators) = watched(&mut cold, Command::GoTo(PageTarget::Index(2)));
    assert!(operators > 0, "a turn with nothing read ahead interprets");

    let mut viewer = presenting_a_spread();
    let mut read = Vec::new();
    while let Some(ahead) = viewer.read_ahead() {
        read.push(ahead.page());
        assert!(viewer.read_ahead_done(ahead.read()), "kept");
    }
    assert_eq!(read, [2, 3], "the next spread's two pages, in order");
    let (events, operators) = watched(&mut viewer, Command::GoTo(PageTarget::Index(2)));
    assert_eq!(
        operators, 0,
        "the turn interpreted a page of the spread read ahead"
    );
    let mut turned: Vec<usize> = all_asked(&events).iter().map(|asked| asked.page).collect();
    turned.sort_unstable();
    assert_eq!(turned, [2, 3]);
}

/// A turn back onto a spread finds both its pages kept, not only the last of them (ADR 4245).
#[test]
fn a_turn_back_onto_a_spread_finds_both_pages_just_left() {
    let mut viewer = presenting_a_spread();
    let turned: Vec<Event> = viewer.handle(Command::GoTo(PageTarget::Index(2))).collect();
    present_all(&mut viewer, &turned);
    let (events, operators) = watched(&mut viewer, Command::GoTo(PageTarget::Index(0)));
    assert_eq!(
        operators, 0,
        "the turn back interpreted a page of the spread just left"
    );
    let mut back: Vec<usize> = all_asked(&events).iter().map(|asked| asked.page).collect();
    back.sort_unstable();
    assert_eq!(back, [0, 1]);
}

/// The host can stop a read ahead without sending a command — the confined worker's cancel
/// message (ADR 4244) — and what the read returns is then dropped.
#[test]
fn a_cancelled_read_ahead_is_dropped() {
    let (mut viewer, _) = presenting();
    let ahead = viewer.read_ahead().expect("page two");
    assert!(viewer.cancel_read_ahead(), "a read was out");
    assert!(!viewer.cancel_read_ahead(), "and is out no longer");
    let read = ahead.read();
    assert!(read.cancelled());
    assert!(!viewer.read_ahead_done(read));
}

/// A viewer showing Table 29's `OneColumn` of `pages` pages from the top, presented.
fn presenting_a_column(pages: usize) -> Viewer {
    let mut viewer = Viewer::new(600, 800, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: pages_of(pages).into(),
            password: None,
            fragment: None,
        })
        .collect();
    present_all(&mut viewer, &opened);
    let arranged: Vec<Event> = viewer
        .handle(Command::Layout(
            pdf_model::viewer_preferences::PageLayout::OneColumn,
        ))
        .collect();
    present_all(&mut viewer, &arranged);
    viewer
}

/// Scrolls by `dy` `ticks` times, presenting what each asks for, and answers how many of the
/// ticks interpreted a page.
fn ticks_that_read(viewer: &mut Viewer, dy: f32, ticks: usize) -> usize {
    (0..ticks)
        .filter(|_| {
            let (events, operators) = watched(viewer, Command::Scroll { dx: 0.0, dy });
            present_all(viewer, &events);
            operators > 0
        })
        .count()
}

/// A column scrolled to its end and back reads no page again on the way back, while the memo's
/// budget has room for the pages left (ADR 10138). The way down is the control: each page after
/// the first is read on the tick that uncovers it.
#[test]
fn a_scroll_back_over_pages_left_reads_none_of_them_again() {
    let mut viewer = presenting_a_column(12);
    assert_eq!(ticks_that_read(&mut viewer, 100.0, 90), 11, "the way down");
    assert_eq!(ticks_that_read(&mut viewer, -100.0, 90), 0, "the way back");
}

/// The pages left go with the ink they were read under, all of them, and not only the last
/// (ADR 10138): nothing kept from before a change is drawn after it.
#[test]
fn a_change_of_ink_drops_every_page_left() {
    let mut viewer = presenting_a_column(6);
    ticks_that_read(&mut viewer, 100.0, 45);
    let changed: Vec<Event> = viewer.handle(Command::Separations(true)).collect();
    present_all(&mut viewer, &changed);
    assert!(
        ticks_that_read(&mut viewer, -100.0, 45) >= 4,
        "a page kept under the old ink was drawn"
    );
}

/// A memo budget of zero keeps none of the pages left, so the way back reads them as the way
/// down did.
#[test]
fn a_memo_budget_of_zero_keeps_none_of_the_pages_left() {
    let mut viewer = presenting_a_column(6);
    viewer.handle(Command::MemoBudget(0)).for_each(drop);
    assert_eq!(ticks_that_read(&mut viewer, 100.0, 45), 5, "the way down");
    assert_eq!(ticks_that_read(&mut viewer, -100.0, 45), 5, "the way back");
}
