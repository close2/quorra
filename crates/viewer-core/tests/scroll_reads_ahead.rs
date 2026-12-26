//! The page a scroll moves toward is read before the scroll reaches it (`doc/questions/A2806`,
//! review 3303's P04, ADRs 10246 and 10247).
//!
//! **The counted row.** A scripted scroll of a continuous column, and the number of its ticks that
//! find the page they uncover unread. No clock takes part: the script says at which tick a read
//! ends, so "slower than a page is read" is a number of ticks and the count is the same on every
//! machine. Every expectation is one of the owner's conditions; no clause decides any of them,
//! because none changes a mark.

use std::fmt::Write as _;

use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, FocusMove, PageTarget, PointerAction, Query,
    ReadAhead, Rendered, RestrictionPolicy, RestrictionScope, Selection, Viewer, Zoom,
};

/// The one document these tests open.
const DOCUMENT: DocumentId = DocumentId(1);

/// The window: one page wide and one page high, so that a tick uncovers one page at a time.
const WINDOW: (u32, u32) = (600, 800);

/// One tick of the wheel, in device pixels: eight to a page and its gap.
const TICK: f32 = 100.0;

/// `pages` pages of the window's size, each with its own grey.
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
        let content = format!("0.{page} g{}", " 10 10 20 20 re f".repeat(40));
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

/// A window whose reads end at the tick the script says: a read ahead is asked for after every
/// tick, runs beside the ticks that follow, and is taken in `length` ticks after it was handed out.
/// One whose page the scroll reaches first is waited for, as a window waits for a turn's read.
struct Window {
    viewer: Viewer,
    /// The read ahead that is out, and how many ticks it has still to run.
    reading: Option<(ReadAhead, usize)>,
    /// The read ahead whose page is on the screen and waits for it, and its ticks.
    arriving: Option<(ReadAhead, usize)>,
    /// How many ticks a read of a page lasts.
    length: usize,
    /// Every page a read ahead was handed out for, in order.
    handed: Vec<usize>,
    /// Every page read where the scroll stood, because no read ahead was of it.
    in_place: usize,
}

impl Window {
    /// The fixture open in `layout`, its first pages presented, and a read lasting `length` ticks.
    fn open(pages: usize, layout: PageLayout, length: usize) -> Self {
        let mut window = Self {
            viewer: Viewer::new(WINDOW.0, WINDOW.1, 1.0),
            reading: None,
            arriving: None,
            length,
            handed: Vec::new(),
            in_place: 0,
        };
        window.does(Command::Open {
            id: DOCUMENT,
            bytes: pages_of(pages).into(),
            password: None,
            fragment: None,
        });
        window.does(Command::Layout(layout));
        window
    }

    /// Carries `command` out whole and presents what it asks for.
    fn does(&mut self, command: Command) {
        let events = self.viewer.handle(command).collect();
        self.present(events);
    }

    /// Says every frame `events` asked for went up, and every frame those answers asked for.
    fn present(&mut self, events: Vec<Event>) {
        let mut owed = events;
        while let Some(event) = owed.pop() {
            if let Event::NeedsRender(request) = event {
                owed.extend(self.viewer.handle(Command::RenderReady {
                    token: request.token,
                    rendered: Rendered::Presented,
                }));
            }
        }
    }

    /// One tick of the clock the script keeps: a read runs on, and is taken in at its end.
    fn step(&mut self) {
        assert!(
            self.reading.is_none() || self.arriving.is_none(),
            "two reads at once"
        );
        match self.reading.take() {
            Some((ahead, 0)) => {
                self.viewer.read_ahead_done(ahead.read());
            }
            Some((ahead, left)) => self.reading = Some((ahead, left.saturating_sub(1))),
            None => {}
        }
        match self.arriving.take() {
            Some((ahead, 0)) => {
                let mut events: Vec<Event> = self
                    .viewer
                    .anticipated(ahead.read().arrived(), None)
                    .collect();
                events.extend(self.viewer.read_the_rest());
                self.present(events);
            }
            Some((ahead, left)) => self.arriving = Some((ahead, left.saturating_sub(1))),
            None => {}
        }
    }

    /// Hands a read ahead out where none is out and the core has one.
    fn ask(&mut self) {
        if self.reading.is_none()
            && let Some(ahead) = self.viewer.read_ahead()
        {
            self.handed.push(ahead.page());
            self.reading = Some((ahead, self.length));
        }
    }

    /// The person looks at the page: the clock runs on until nothing is left to read.
    fn rest(&mut self) {
        self.ask();
        while self.reading.is_some() || self.arriving.is_some() {
            self.step();
            self.ask();
        }
    }

    /// Scrolls by `dy`, and says whether the tick uncovered a page nobody had read.
    fn scroll(&mut self, dy: f32) -> bool {
        self.step();
        let command = Command::Scroll { dx: 0.0, dy };
        if self.arriving.is_some() {
            self.does(command);
            return false;
        }
        let mut events: Vec<Event> = self.viewer.handle_unread(command).collect();
        let unread = self.viewer.awaits_a_first_read();
        if self.reading.is_some() && self.viewer.read_ahead_arrived(WINDOW, 1.0).is_some() {
            self.arriving = self.reading.take();
        } else {
            self.in_place = self.in_place.saturating_add(usize::from(unread));
            events.extend(self.viewer.read_the_rest());
        }
        self.present(events);
        self.ask();
        unread
    }

    /// The page the read ahead now out is of, where it is still wanted.
    fn reads(&self) -> Option<usize> {
        self.reading
            .as_ref()
            .filter(|(ahead, _)| !ahead.cancelled())
            .map(|(ahead, _)| ahead.page())
    }
}

/// The figure the row is held to: how many ticks of a scroll slower than a page is read may find
/// the page they uncover unread. The owner's answer states it — none — and before the read ahead
/// ran beside a scroll this script counted 11, one at every page boundary.
const SCROLL_UNREAD_TICKS: usize = 0;

/// **The counted row** (review 3303's P04): of the ticks of a scroll down a column of twelve
/// pages, slower than a page is read, how many find the page they uncover unread. Then the same
/// scroll up from the last page, over pages nobody has seen, and down a column of spreads, whose
/// two pages are two reads.
#[test]
fn a_scroll_slower_than_a_page_is_read_finds_no_page_unread() {
    let count = |mut window: Window, dy: f32| {
        window.rest();
        (0..90).filter(|_| window.scroll(dy)).count()
    };
    let down = count(Window::open(12, PageLayout::OneColumn, 4), TICK);
    let mut last = Window::open(12, PageLayout::OneColumn, 4);
    last.does(Command::GoTo(PageTarget::Last));
    // The way up is known at its first tick, and the page above is read while that page is crossed.
    let up = {
        last.rest();
        let first = usize::from(last.scroll(-TICK));
        (first, (0..89).filter(|_| last.scroll(-TICK)).count())
    };
    let spreads = count(Window::open(12, PageLayout::TwoColumnLeft, 2), TICK / 2.0);
    println!("scroll_unread_ticks down {down} up {up:?} spreads {spreads}");
    assert_eq!(down, SCROLL_UNREAD_TICKS, "down");
    assert_eq!(up.1, SCROLL_UNREAD_TICKS, "up, once the way is known");
    assert_eq!(spreads, SCROLL_UNREAD_TICKS, "down a column of spreads");
}

/// Commands that leave the page wanted let its read run: a pointer's move, a scroll toward it, a
/// selection, a key that changes nothing, a frame answered.
#[test]
fn a_command_that_leaves_the_page_wanted_lets_its_read_run() {
    let mut window = Window::open(6, PageLayout::OneColumn, 100);
    window.scroll(TICK);
    let page = window.reads().expect("a read ahead");
    for command in [
        Command::Pointer {
            at: (30.0, 30.0),
            action: PointerAction::Moved,
        },
        Command::Scroll { dx: 0.0, dy: TICK },
        Command::Select(Selection::All),
        Command::Copy,
        Command::Focused(FocusMove::Next),
        Command::Tick { millis: 16 },
        Command::Resize {
            width: WINDOW.0,
            height: WINDOW.1,
            scale: 1.0,
        },
    ] {
        let said = format!("{command:?}");
        window.does(command);
        assert_eq!(window.reads(), Some(page), "{said} cancelled the read");
    }
}

/// Commands that make the page unwanted or stale cancel its read, and what the read then returns is
/// neither kept nor shown — in a host that has the pages read in place, and in one that reads them
/// itself.
#[test]
fn a_command_that_makes_the_page_unwanted_or_stale_cancels_its_read() {
    let commands = || {
        [
            // A jump elsewhere.
            Command::GoTo(PageTarget::Last),
            // An edit.
            Command::Edit(Edit::FreeText {
                from: (20.0, 20.0),
                to: (200.0, 80.0),
                colour: [0.0, 0.0, 0.0],
            }),
            // Settings that change marks, or who may do what with the document.
            Command::Separations(true),
            Command::Guidelines(true),
            Command::Restrict(RestrictionScope::Window(RestrictionPolicy::default())),
            Command::MemoBudget(1 << 20),
            // A size at which a mark may be another one.
            Command::Zoom {
                zoom: Zoom::In,
                at: None,
            },
            Command::Close(DOCUMENT),
        ]
    };
    let hosts = commands().into_iter().map(|command| (command, true));
    for (command, in_place) in hosts.chain(commands().into_iter().map(|command| (command, false))) {
        let said = format!("{command:?}, its pages read in place: {in_place}");
        let mut window = Window::open(9, PageLayout::OneColumn, 100);
        window.scroll(TICK);
        let (ahead, _) = window.reading.take().expect("a read ahead");
        if in_place {
            window.does(command);
        } else {
            window.viewer.handle_unread(command).for_each(drop);
        }
        assert!(ahead.cancelled(), "{said} let the read run");
        assert!(
            !window.viewer.read_ahead_done(ahead.read()),
            "{said}: a cancelled read was kept"
        );
    }
}

/// An edit made while the page is read ahead: the read is dropped, and the page the scroll then
/// comes to is read as the document stands after the edit.
#[test]
fn a_read_an_edit_overtook_is_not_shown() {
    let mut window = Window::open(6, PageLayout::OneColumn, 0);
    window.scroll(TICK);
    let (ahead, _) = window.reading.take().expect("a read ahead");
    window.does(Command::Edit(Edit::FreeText {
        from: (20.0, 20.0),
        to: (200.0, 80.0),
        colour: [0.0, 0.0, 0.0],
    }));
    assert!(!window.viewer.read_ahead_done(ahead.read()));
    let unread = (0..8)
        .filter(|_| {
            let events: Vec<Event> = window
                .viewer
                .handle_unread(Command::Scroll { dx: 0.0, dy: TICK })
                .collect();
            let unread = window.viewer.awaits_a_first_read();
            window.present(events);
            let rest = window.viewer.read_the_rest().collect();
            window.present(rest);
            unread
        })
        .count();
    assert_eq!(
        unread, 1,
        "the page read before the edit was put up after it"
    );
}

/// The way turns round at a page boundary: the read of the page now behind is cancelled, and the
/// page above, which nobody has read, is read instead, without the window having rested.
#[test]
fn a_reversal_cancels_the_page_behind_and_reads_the_other() {
    let mut window = Window::open(12, PageLayout::OneColumn, 100);
    window.does(Command::GoTo(PageTarget::Index(5)));
    window.scroll(TICK);
    assert_eq!(window.reads(), Some(7), "pages 5 and 6 are on the screen");
    let (below, _) = window.reading.take().expect("a read ahead");
    window.scroll(-TICK / 2.0);
    assert!(below.cancelled(), "the page now behind went on being read");
    assert_eq!(window.reads(), Some(4));
}

/// Turned round where the page above was left and is kept, there is nothing to read that way: the
/// page below stays the one wanted, and its read runs on.
#[test]
fn a_reversal_toward_a_page_already_read_lets_the_read_run() {
    let mut window = Window::open(12, PageLayout::OneColumn, 100);
    for _ in 0..10 {
        window.does(Command::Scroll { dx: 0.0, dy: TICK });
    }
    window.ask();
    assert_eq!(window.reads(), Some(3), "pages 1 and 2 are on the screen");
    window.scroll(-TICK / 2.0);
    assert_eq!(window.reads(), Some(3));
}

/// A scroll faster than a page is read: the read of the page it reaches goes on rather than begin
/// again, one read runs at a time (`Window::step` asserts it), and no page is read ahead twice.
#[test]
fn a_scroll_faster_than_a_page_is_read_begins_no_read_again() {
    let mut window = Window::open(6, PageLayout::OneColumn, 6);
    window.ask();
    assert!(window.scroll(TICK), "page two is reached before it is read");
    assert_eq!(window.in_place, 0, "its read was thrown away");
    assert!(window.arriving.is_some());
    assert!(
        window.viewer.read_ahead().is_none(),
        "a second read beside the one the screen waits for"
    );
    for _ in 0..60 {
        window.scroll(TICK);
    }
    window.rest();
    let mut once = window.handed.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), window.handed.len(), "{:?}", window.handed);
    assert!(!window.viewer.awaits_a_read(), "a page was left unread");
}

/// The page a turn is to is read on from where its read ahead stood, and an edit made meanwhile
/// has the page read once more, as it has a turn's own read (ADR 10181).
#[test]
fn a_turn_onto_the_page_being_read_goes_on_with_its_read() {
    let mut window = Window::open(4, PageLayout::SinglePage, 100);
    window.ask();
    let (ahead, _) = window.reading.take().expect("page two");
    let turned: Vec<Event> = window
        .viewer
        .handle_unread(Command::GoTo(PageTarget::Next))
        .collect();
    let arrived = window
        .viewer
        .read_ahead_arrived(WINDOW, 1.0)
        .expect("the page the turn is to");
    assert_eq!((arrived.page, ahead.cancelled()), (1, false));
    assert_eq!(arrived.foreseen.map(|foreseen| foreseen.page), Some(1));
    window.present(turned);
    window.does(Command::Separations(true));
    assert!(
        !ahead.cancelled(),
        "the screen's read is stopped by nothing"
    );
    let events: Vec<Event> = window
        .viewer
        .anticipated(ahead.read().arrived(), Some(&arrived.parts))
        .collect();
    drop(events);
    assert!(
        window.viewer.awaits_a_read(),
        "the page as it was before the change is taken for the page as it stands"
    );
}

/// Above the first page and below the last there is nothing to read.
#[test]
fn nothing_is_read_past_either_end() {
    let mut window = Window::open(3, PageLayout::OneColumn, 0);
    for _ in 0..40 {
        window.scroll(TICK);
    }
    window.rest();
    for _ in 0..40 {
        window.scroll(-TICK);
    }
    window.rest();
    assert_eq!(
        window.handed,
        [2],
        "the first tick uncovers page two itself"
    );
}

/// Several pages on the screen: the page read is the one after the last of them, or before the
/// first where the scroll goes up.
#[test]
fn the_page_beyond_all_the_pages_on_the_screen_is_read() {
    let mut window = Window::open(30, PageLayout::OneColumn, 100);
    window.does(Command::Zoom {
        zoom: Zoom::Scale(0.25),
        at: None,
    });
    window.does(Command::GoTo(PageTarget::Index(10)));
    let on_screen = |window: &Window| {
        let shown = |page: &usize| {
            matches!(
                window.viewer.query(Query::PageGeometry(*page)),
                Answer::Geometry(_)
            )
        };
        let pages: Vec<usize> = (0..30).filter(shown).collect();
        (pages[0], pages[pages.len() - 1])
    };
    window.scroll(10.0);
    let (first, last) = on_screen(&window);
    assert!(last - first >= 3, "{first}..={last}");
    assert_eq!(window.reads(), Some(last + 1));
    window.reading = None;
    window.scroll(-20.0);
    let (first, _) = on_screen(&window);
    assert_eq!(window.reads(), Some(first - 1));
}

/// Where the arrangement shows a page at a time a scroll moves inside it, so up it as down it the
/// page read ahead is the one a turn forward brings on.
#[test]
fn a_scroll_inside_a_page_shown_by_itself_leaves_the_next_page_wanted() {
    let mut window = Window::open(6, PageLayout::SinglePage, 100);
    window.does(Command::GoTo(PageTarget::Index(2)));
    window.scroll(-TICK);
    assert!(!window.viewer.is_scrolling());
    assert_eq!(window.reads(), Some(3));
}

/// A scroll asks for no read before the first page's frame has gone up.
#[test]
fn a_scroll_reads_nothing_ahead_of_the_first_page_s_frame() {
    let mut viewer = Viewer::new(WINDOW.0, WINDOW.1, 1.0);
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes: pages_of(4).into(),
            password: None,
            fragment: None,
        },
        Command::Layout(PageLayout::OneColumn),
        Command::Scroll { dx: 0.0, dy: TICK },
    ] {
        viewer.handle(command).for_each(drop);
        assert!(viewer.read_ahead().is_none());
    }
}

/// A page read ahead that the budget has no room for is not read again at every frame of the
/// scroll: not until a page kept has gone.
#[test]
fn a_page_there_is_no_room_for_is_read_once() {
    let mut window = Window::open(6, PageLayout::OneColumn, 0);
    window.does(Command::MemoBudget(1));
    for _ in 0..6 {
        window.scroll(TICK);
    }
    assert_eq!(window.handed, [2], "read again for each frame");
}
