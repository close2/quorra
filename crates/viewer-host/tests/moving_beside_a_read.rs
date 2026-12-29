//! The view moved, and the document edited, while the read of a page is out (ADRs 10139, 10181).
//!
//! Every expectation is an order the person gave their commands in, or the page a viewer that read
//! everything in place would draw — no clause decides either, because neither changes a mark. The
//! window here is the two windows' own shape without their toolkits: the rule for what waits
//! ([`viewer_host::loading::waits`]) and what follows a read ([`viewer_host::loading::read_on`])
//! are the ones they call, and the read runs when a test says it has ended.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::collections::VecDeque;
use std::fmt::Write as _;

use pdf_model::progress::{Parts, Progress};
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Entered, Event, Find, FindDirection, PageTarget,
    PointerAction, Purpose, Query, ReadOut, RenderRequest, Rendered, Viewer, Zoom,
};
use viewer_host::Ahead;
use viewer_host::in_order::{Behind, next_due};
use viewer_host::loading::{
    ReadingAhead, Window, documents_with_an_edit, draws_beside_the_read, fields_changed_behind,
    holds_an_edit_up, may_turn, read_again, read_on, turned, turns_whatever_it_meets, uncovers,
    waits,
};

/// The one document these tests open.
const DOCUMENT: DocumentId = DocumentId(1);

/// The window every test opens: one page of the fixtures to a screen at a scale of one.
const WINDOW: Window = Window {
    width: 600,
    height: 800,
    inset: 0,
    row: 0,
    line: None,
    scale: 1.0,
};

/// Fills on each page: far past the interpreter's publishing interval, so that a page read on the
/// answering thread is seen by [`Progress`].
const FILLS: usize = 3_000;

/// `pages` pages of 600 by 800, each `FILLS` fills of its own grey: page one with a link to a
/// place on page four, page two with `annotation`.
fn pages_of(pages: usize, annotation: &str) -> Vec<u8> {
    pages_with(pages, annotation, &Extra::default())
}

/// What a fixture says beside its pages of grey fills.
#[derive(Default)]
struct Extra {
    /// Further entries of the catalog.
    catalog: &'static str,
    /// Page one's `/Resources`.
    resources: &'static str,
    /// Page one's annotations after its link.
    widgets: &'static str,
    /// What page one draws after its fills.
    marks: &'static str,
    /// Objects 100 on, each a body.
    objects: &'static [&'static str],
}

/// §8.7.3.1's `/TilingType` 1 over the whole of page one: the spacing is adjusted to the device's
/// pixels, so the marks are a function of the magnification and no content half is held.
const TILED: Extra = Extra {
    catalog: "",
    resources: "/Resources << /Pattern << /P 100 0 R >> >>",
    widgets: "",
    marks: " /Pattern cs /P scn 0 0 600 800 re f",
    objects: &[
        "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 7 7] /XStep 7 \
         /YStep 7 /Resources << >> /Length 24 >>\nstream\n0.5 0 0 rg 0 0 3 3 re f \nendstream",
    ],
};

/// §8.11.4.4's `/Zoom` usage on a layer page one draws in: on below a magnification of 1.5.
const ZOOMED_LAYER: Extra = Extra {
    catalog: "/OCProperties << /OCGs [100 0 R] /D << /Order [] /AS [<< /Event /View /Category \
              [/Zoom] /OCGs [100 0 R] >>] >> >>",
    resources: "/Resources << /Properties << /L 100 0 R >> >>",
    widgets: "",
    marks: " /OC /L BDC 1 0 0 rg 100 100 300 300 re f EMC",
    objects: &["<< /Type /OCG /Name (L) /Usage << /Zoom << /min 0 /max 1.5 >> >> >>"],
};

/// §14.7's structure over a paragraph page one draws, whose text a first read of the page leaves the
/// structure of for later.
const TAGGED: Extra = Extra {
    catalog: "/MarkInfo << /Marked true >> /Lang (en) /StructTreeRoot 100 0 R",
    resources: "/StructParents 0 /Resources << /Font << /F << /Type /Font /Subtype /Type1 \
                /BaseFont /Helvetica >> >> >>",
    widgets: "",
    marks: " /P << /MCID 0 >> BDC BT /F 12 Tf 100 100 Td (A paragraph) Tj ET EMC",
    objects: &[
        "<< /Type /StructTreeRoot /K 101 0 R /ParentTree << /Nums [0 [101 0 R]] >> >>",
        "<< /Type /StructElem /S /P /P 100 0 R /Pg 6 0 R /K 0 >>",
    ],
};

/// A check box on page one, on under the name `Yes`, that looks for a page when it is turned.
const BOX: Extra = Extra {
    catalog: "/AcroForm << /Fields [100 0 R] >>",
    resources: "",
    widgets: "100 0 R",
    marks: "",
    objects: &[
        "<< /Type /Annot /Subtype /Widget /FT /Btn /T (b) /V /Off /AS /Off /Rect [20 20 60 60] /AP \
         << /N << /Yes 5 0 R /Off 5 0 R >> >> >>",
    ],
};

/// A text field on page one.
const FORM: Extra = Extra {
    catalog: "/AcroForm << /Fields [100 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv << /Type \
              /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>",
    resources: "",
    widgets: "100 0 R",
    marks: "",
    objects: &[
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /DA (/Helv 12 Tf 0 g) /Rect [20 20 220 50] \
         >>",
    ],
};

/// [`FORM`] with a page `own` to be added (§12.7.7), and a link that asks for an FDF file.
const IMPORTING: Extra = Extra {
    catalog: "/AcroForm << /Fields [100 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv << /Type \
              /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >> \
              /Names << /Templates << /Names [(own) 101 0 R] >> >>",
    resources: "",
    widgets: "100 0 R 102 0 R",
    marks: "",
    objects: &[
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /DA (/Helv 12 Tf 0 g) /Rect [20 20 220 50] \
         >>",
        "<< /Type /Template /MediaBox [0 0 600 800] >>",
        "<< /Type /Annot /Subtype /Link /Rect [300 20 340 50] /A << /S /ImportData /F (d.fdf) >> >>",
    ],
};

/// The FDF file that adds the page `own`.
const ADDS_A_PAGE: &[u8] = b"%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [ << /Templates [ << /TRef << \
    /Name (own) >> >> ] >> ] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";

/// [`pages_of`], with `extra`.
fn pages_with(pages: usize, annotation: &str, extra: &Extra) -> Vec<u8> {
    let page_object = |page: usize| page.saturating_mul(2).saturating_add(6);
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {} >>", extra.catalog),
        format!(
            "<< /Type /Pages /Count {pages} /Kids [{}] >>",
            (0..pages)
                .map(|page| format!("{} 0 R", page_object(page)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /Dest [{} 0 R /XYZ 0 500 1] >>",
            page_object(3)
        ),
        annotation.to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 14 >>\nstream\n\
         0 0 20 20 re f\nendstream"
            .to_owned(),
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
        let annotations = match page {
            0 => format!("/Annots [3 0 R {}] {}", extra.widgets, extra.resources),
            1 => "/Annots [4 0 R]".to_owned(),
            _ => String::new(),
        };
        if page == 0 {
            content.push_str(extra.marks);
        }
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents {} 0 R {annotations} >>",
            page_object(page).saturating_add(1)
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    if !extra.objects.is_empty() {
        objects.resize(99, "null".to_owned());
        objects.extend(extra.objects.iter().map(|&body| body.to_owned()));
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

/// An annotation whose place does not depend on the magnification.
const PLAIN: &str = "<< /Type /Annot /Subtype /Stamp /Rect [100 700 120 720] /AP << /N 5 0 R >> >>";

/// §12.5.3's `NoZoom` (bit 4) on the same annotation, whose place then does.
const NO_ZOOM: &str =
    "<< /Type /Annot /Subtype /Stamp /Rect [100 700 120 720] /F 8 /AP << /N 5 0 R >> >>";

/// A window's half of a page turn: the viewer, the read it has out, and what waits behind it.
struct Desk {
    /// The viewer.
    viewer: Viewer,
    /// The read out, which runs when [`Self::land`] is called.
    out: Option<ReadOut>,
    /// What waits behind it.
    behind: VecDeque<Behind>,
    /// The last request for each page, as a window holds them.
    requests: Vec<RenderRequest>,
    /// Whether the viewer has said that the document differs from its file.
    dirty: bool,
    /// Whether this window has work it does only while no read is out ([`read_on`]).
    other_work: bool,
    /// Whether a frame goes up only when [`Self::draw`] says it has been drawn, rather than at once.
    slow_drawing: bool,
    /// Frames that have gone up, by the page each is of.
    gone_up: Vec<usize>,
    /// Operators any interpretation on this thread — the answering one — published.
    read_here: u64,
}

impl Desk {
    /// A window on `pages` pages in Table 29's `OneColumn`, page one shown.
    fn open(pages: usize, annotation: &str) -> Self {
        Self::on(pages_of(pages, annotation))
    }

    /// The same window on `bytes`.
    fn on(bytes: Vec<u8>) -> Self {
        let mut desk = Self {
            viewer: Viewer::new(WINDOW.width, WINDOW.height, WINDOW.scale),
            out: None,
            behind: VecDeque::new(),
            requests: Vec::new(),
            dirty: false,
            other_work: false,
            slow_drawing: false,
            gone_up: Vec::new(),
            read_here: 0,
        };
        let opened: Vec<Event> = desk
            .viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .chain(desk.viewer.handle(Command::Layout(PageLayout::OneColumn)))
            .collect();
        desk.take(opened);
        desk
    }

    /// Takes in what the viewer raised: every request is answered as a frame gone up.
    fn take(&mut self, events: Vec<Event>) {
        for event in events {
            if let Event::Dirty { dirty, .. } = event {
                self.dirty = dirty;
            }
            if let Event::NeedsRender(request) = event {
                self.requests.retain(|held| held.page != request.page);
                let page = request.page;
                self.requests.push(request);
                if !self.slow_drawing {
                    self.draw(page);
                }
            }
        }
    }

    /// The last request for `page` has been drawn and goes up.
    fn draw(&mut self, page: usize) {
        let asked = self.requests.iter().find(|request| request.page == page);
        let token = asked.expect("a frame of the page was asked for").token;
        self.gone_up.push(page);
        self.dispatch(Command::RenderReady {
            token,
            rendered: Rendered::Presented,
        });
    }

    /// One round of the loop's other work where no read is out, and then the read that was put off for
    /// it. Answers whether the round had its turn.
    fn round(&mut self, work: Command) -> bool {
        if self.out.is_some() {
            return false;
        }
        let events: Vec<Event> = self.viewer.handle_unread(work).collect();
        self.take(events);
        let (events, next) = read_again(&mut self.viewer, Some(WINDOW));
        self.out = next;
        self.take(events);
        true
    }

    /// One command, as `NativeWindow::through_the_viewer` and `App::pump` take it.
    fn dispatch(&mut self, command: Command) {
        let out = self.out.is_some();
        if out && waits(&command, &self.viewer, &self.behind) {
            self.behind
                .push_back(Behind::new(command, &self.viewer, DOCUMENT));
            return;
        }
        let progress = Progress::new();
        let events = progress.watch(|| {
            if out || !may_turn(&command) {
                return self.viewer.handle(command).collect();
            }
            let uncovering = uncovers(&command);
            let certain = turns_whatever_it_meets(&command);
            let mut events: Vec<Event> = self.viewer.handle_unread(command).collect();
            if certain || uncovering || turned(&events) || self.viewer.awaits_a_read() {
                self.out = self.viewer.read_out(WINDOW.viewport(), WINDOW.scale);
            }
            if self.out.is_none() {
                events.extend(self.viewer.read_the_rest());
            }
            events
        });
        self.read_here = self.read_here.saturating_add(progress.read().operators);
        self.take(events);
    }

    /// The read out ends and is taken in, as the two windows' `take_the_turn` takes it.
    fn land(&mut self) {
        let read_out = self.out.take().expect("a read is out");
        let read = std::thread::scope(|scope| {
            scope
                .spawn(|| read_out.read(&Parts::new()))
                .join()
                .expect("the read on its own thread ends")
        });
        let progress = Progress::new();
        let events = progress.watch(|| {
            let mut events: Vec<Event> = self.viewer.anticipated(read, None).collect();
            let (asked, next) = read_on(
                &mut self.viewer,
                Some(WINDOW),
                self.behind.front().and_then(Behind::command),
                self.other_work,
            );
            events.extend(asked);
            self.out = next;
            events
        });
        self.read_here = self.read_here.saturating_add(progress.read().operators);
        self.take(events);
        let mut due = std::mem::take(&mut self.behind);
        while let Some(command) = next_due(&mut due, &self.viewer, None).command {
            self.dispatch(command);
        }
    }

    /// Lands every read until none is out.
    fn settle(&mut self) {
        while self.out.is_some() {
            self.land();
        }
        assert!(self.behind.is_empty(), "something waits for no read");
    }

    /// Scrolls down by `dy` a tick until a read is out.
    fn scroll_to_a_read(&mut self, dy: f32) {
        for _ in 0..200 {
            if self.out.is_some() {
                return;
            }
            self.dispatch(Command::Scroll { dx: 0.0, dy });
        }
        panic!("no scroll uncovered an unread page");
    }

    /// Where page `page`'s top-left corner stands, if it is on the screen.
    fn origin(&self, page: usize) -> Option<(f32, f32)> {
        match self.viewer.query(Query::PageGeometry(page)) {
            Answer::Geometry(geometry) => Some(geometry.origin),
            _ => None,
        }
    }

    /// Whether this window may put up a frame, as `quorra` asks it while a read is out.
    fn draws(&self) -> bool {
        self.out.is_none()
            || draws_beside_the_read(
                &self.viewer,
                &self.requests.iter().map(|request| request.page),
            )
    }

    /// The state of the ink page `page` was last asked for under.
    fn ink(&self, page: usize) -> Option<u64> {
        self.requests
            .iter()
            .find(|request| request.page == page)
            .map(|request| request.ink)
    }

    /// What the field `a` says, as a window reads it back at every key.
    fn value(&self) -> String {
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            panic!("a form is open");
        };
        fields
            .into_iter()
            .find(|field| field.name.qualified == "a")
            .and_then(|field| field.value)
            .map(|value| value.text)
            .expect("page one's field has a text value")
    }

    /// One key, as `quorra` makes an edit of it: the value the viewer answers with, and the
    /// character after it.
    fn key(&mut self, character: char) {
        let mut value = self.value();
        value.push(character);
        self.dispatch(set_field(&value));
    }

    /// The page the document stands at.
    fn current(&self) -> usize {
        match self.viewer.query(Query::CurrentPage) {
            Answer::Page { index, .. } => index,
            other => panic!("a document is open: {other:?}"),
        }
    }

    /// The pages on the screen, each with the list last asked for it, printed.
    fn shown(&self) -> Vec<(usize, String)> {
        let mut shown: Vec<(usize, String)> = self
            .requests
            .iter()
            .filter(|request| self.origin(request.page).is_some())
            .map(|request| (request.page, format!("{:?}", request.list)))
            .collect();
        shown.sort_unstable_by_key(|&(page, _)| page);
        shown
    }
}

/// `commands`, each handled whole in place: the order they were given in and nothing beside them,
/// which is what every sequence here has to come to.
fn in_place(pages: usize, annotation: &str, commands: Vec<Command>) -> Desk {
    let mut desk = Desk::open(pages, annotation);
    for command in commands {
        let events: Vec<Event> = desk.viewer.handle(command).collect();
        desk.take(events);
    }
    desk
}

/// The whole value of the field `a`, as an entry control sends it.
fn set_field(value: &str) -> Command {
    Command::Edit(Edit::SetField {
        field: pdf_model::view::QualifiedName::root("a"),
        value: Entered::Text(value.to_owned()),
    })
}

/// `count` ticks of `dy`.
fn ticks(count: usize, dy: f32) -> Vec<Command> {
    (0..count).map(|_| tick(dy)).collect()
}

/// A tick of a wheel.
const fn tick(dy: f32) -> Command {
    Command::Scroll { dx: 0.0, dy }
}

/// Every tick that comes while a page is read moves the pages already read, and none of them reads
/// anything on the thread that answers; the read, taken in, is the page.
///
/// The counted row: of ten ticks given while a read is out, ten move the view. Under a rule that
/// makes a scroll wait as a turn does, none does.
#[test]
fn a_scroll_goes_on_moving_while_a_page_is_read() {
    let mut desk = Desk::open(6, PLAIN);
    desk.read_here = 0;
    desk.scroll_to_a_read(40.0);
    let mut moved = 0;
    for _ in 0..10 {
        let was = desk.origin(0).expect("page one is still on the screen");
        desk.dispatch(tick(40.0));
        if desk.origin(0).is_some_and(|now| now.1 < was.1) {
            moved += 1;
        }
    }
    assert_eq!(moved, 10, "ticks that moved the view");
    assert!(desk.behind.is_empty(), "nothing waits");
    desk.settle();
    assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
    let whole = in_place(6, PLAIN, ticks(11, 40.0));
    assert_eq!(desk.origin(1), whole.origin(1));
    assert_eq!(desk.shown(), whole.shown());
}

/// A scroll that runs past the page being read leaves the pages it uncovers to the next read, the
/// page the person now looks at among them; the page passed is kept, so the way back reads nothing.
#[test]
fn a_scroll_past_the_page_being_read_is_handed_the_page_it_reached() {
    let mut desk = Desk::open(8, PLAIN);
    desk.read_here = 0;
    desk.scroll_to_a_read(100.0);
    assert_eq!(desk.out.as_ref().map(ReadOut::page), Some(1));
    for _ in 0..40 {
        desk.dispatch(tick(100.0));
    }
    let reached = desk.current();
    assert!(reached >= 4, "the view went on to page {reached}");
    assert!(desk.origin(1).is_none(), "and past the page being read");
    desk.land();
    let next = desk.out.as_ref().expect("the page reached is handed out");
    assert!(desk.origin(next.page()).is_some(), "a page on the screen");
    desk.settle();
    let whole = in_place(8, PLAIN, ticks(41, 100.0));
    assert_eq!(
        desk.shown(),
        whole.shown(),
        "every page on the screen is read"
    );

    desk.dispatch(Command::GoTo(PageTarget::Index(1)));
    let read_again = desk.out.as_ref().map(|out| (out.page(), out.pages()));
    assert_ne!(
        read_again.map(|(page, _)| page),
        Some(1),
        "the page passed while it was read is read again"
    );
    desk.settle();
    assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
}

/// A zoom while a page is read is a zoom at once, and the read is still the page: nothing of it
/// depends on the magnification, so nothing is read twice.
#[test]
fn a_zoom_while_a_page_is_read_is_not_a_second_read() {
    let mut desk = Desk::open(6, PLAIN);
    desk.read_here = 0;
    desk.scroll_to_a_read(40.0);
    let zoom = || Command::Zoom {
        zoom: Zoom::Scale(1.1),
        at: Some((0.0, 0.0)),
    };
    desk.dispatch(zoom());
    assert!(desk.behind.is_empty(), "the zoom does not wait");
    desk.land();
    assert!(desk.out.is_none(), "the read was dropped and made again");
    assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
    let whole = in_place(6, PLAIN, vec![tick(40.0), zoom()]);
    assert_eq!(desk.shown(), whole.shown());
}

/// §12.5.3's `NoZoom` places an annotation by the magnification, so a page read before a zoom and
/// taken in after it has its annotations placed again: the list is the one a page read at the new
/// magnification has, and not the one that was read.
#[test]
fn a_zoom_while_a_page_is_read_places_its_no_zoom_annotations_again() {
    let mut desk = Desk::open(6, NO_ZOOM);
    desk.scroll_to_a_read(40.0);
    let zoom = || Command::Zoom {
        zoom: Zoom::Scale(1.1),
        at: Some((0.0, 0.0)),
    };
    desk.dispatch(zoom());
    desk.settle();
    let whole = in_place(6, NO_ZOOM, vec![tick(40.0), zoom()]);
    assert_eq!(desk.shown(), whole.shown());
    let before = in_place(6, NO_ZOOM, vec![tick(40.0)]);
    assert_ne!(
        desk.shown().last(),
        before.shown().last(),
        "the control: the zoom moves the annotation"
    );
}

/// A turn waits for the read, and what comes after it waits behind it: the view ends where the
/// same commands handled one after another leave it.
#[test]
fn a_turn_while_a_page_is_read_waits_and_nothing_passes_it() {
    let mut desk = Desk::open(8, PLAIN);
    desk.scroll_to_a_read(40.0);
    desk.dispatch(tick(40.0));
    desk.dispatch(Command::GoTo(PageTarget::Index(5)));
    desk.dispatch(tick(70.0));
    desk.dispatch(Command::Separations(true));
    assert_eq!(desk.behind.len(), 3, "the turn and what came after it");
    assert_eq!(desk.current(), 0, "the turn waits");
    desk.settle();
    let whole = in_place(
        8,
        PLAIN,
        vec![
            tick(40.0),
            tick(40.0),
            Command::GoTo(PageTarget::Index(5)),
            tick(70.0),
            Command::Separations(true),
        ],
    );
    assert_eq!(desk.current(), whole.current());
    assert_eq!(desk.origin(5), whole.origin(5));
    assert_eq!(desk.shown(), whole.shown());
    assert!(desk.requests.iter().any(|request| request.ink > 0));
}

/// A command that changes the ink while a page is read is carried out at once. The page comes in as it
/// was read, says so by the ink it is asked for under, and is read once more (ADR 10181): it is never
/// said to be of the ink it was not read under, and what it ends as is the page as it stands.
#[test]
fn a_change_of_ink_while_a_page_is_read_shows_it_as_read_and_reads_it_again() {
    let mut desk = Desk::open(6, PLAIN);
    desk.scroll_to_a_read(40.0);
    let page = desk.out.as_ref().map(ReadOut::page).expect("a read is out");
    desk.dispatch(Command::Separations(true));
    assert_eq!(
        desk.ink(0),
        Some(1),
        "page one is asked for under the new ink"
    );
    desk.dispatch(tick(40.0));
    desk.land();
    assert_eq!(
        desk.ink(page),
        Some(0),
        "shown as it was read, and said to be"
    );
    assert!(desk.viewer.is_behind(page) && !desk.viewer.is_behind(0));
    assert!(desk.draws());
    assert_eq!(
        desk.out.as_ref().map(ReadOut::page),
        Some(page),
        "it is handed out again"
    );
    desk.settle();
    assert!(!desk.viewer.is_behind(page));
    assert!(desk.requests.iter().all(|request| request.ink == 1));
    let whole = in_place(
        6,
        PLAIN,
        vec![tick(40.0), Command::Separations(true), tick(40.0)],
    );
    assert_eq!(desk.shown(), whole.shown());
}

/// A page shown as an older ink had it is not kept when it leaves the screen: a wheel back over it
/// finds it unread, and what is then shown is the page as it stands.
#[test]
fn a_page_that_leaves_as_an_older_ink_had_it_is_not_kept() {
    let mut desk = Desk::open(8, PLAIN);
    desk.scroll_to_a_read(100.0);
    let page = desk.out.as_ref().map(ReadOut::page).expect("a read is out");
    desk.dispatch(Command::Separations(true));
    desk.land();
    assert!(desk.viewer.is_behind(page), "the control");
    for command in ticks(20, 100.0) {
        desk.dispatch(command);
    }
    assert!(desk.origin(page).is_none(), "the page has left the screen");
    for command in ticks(20, -100.0) {
        desk.dispatch(command);
    }
    assert!(desk.viewer.is_unread(page), "its older reading is gone");
    desk.settle();
    assert_eq!(desk.ink(page), Some(1), "read under the ink there is");
}

/// A document closed while its page is read takes the read with it.
#[test]
fn a_close_while_a_page_is_read_drops_the_read() {
    let mut desk = Desk::open(6, PLAIN);
    desk.scroll_to_a_read(40.0);
    let asked = desk.requests.len();
    desk.dispatch(Command::Close(DOCUMENT));
    assert!(desk.behind.is_empty(), "a close does not wait");
    desk.land();
    assert!(desk.out.is_none());
    assert_eq!(desk.requests.len(), asked, "nothing more is asked for");
}

/// A link followed states where on its page the view goes, which is applied once the page is read:
/// a scroll given after it waits, so that it moves the view from there and is not undone.
#[test]
fn a_scroll_after_a_jump_waits_for_the_place_the_jump_is_to() {
    let jump = || Command::Activate(pdf_syntax::ObjectId::new(3, 0));
    let mut desk = Desk::open(8, PLAIN);
    desk.dispatch(jump());
    assert_eq!(desk.out.as_ref().map(ReadOut::page), Some(3));
    desk.dispatch(tick(30.0));
    assert_eq!(desk.behind.len(), 1, "the scroll waits for the destination");
    desk.settle();
    let whole = in_place(8, PLAIN, vec![jump(), tick(30.0)]);
    assert_eq!(desk.current(), whole.current());
    assert_eq!(desk.origin(3), whole.origin(3));
    let jumped = in_place(8, PLAIN, vec![jump()]);
    assert_ne!(
        desk.origin(3),
        jumped.origin(3),
        "the control: the scroll moved the view"
    );
}

/// A turn that states no place on its page leaves the scroll after it free to move at once.
#[test]
fn a_scroll_after_a_turn_moves_the_page_being_read() {
    let mut desk = Desk::open(8, PLAIN);
    desk.dispatch(Command::GoTo(PageTarget::Index(4)));
    let was = desk.origin(4).expect("the page turned to is placed");
    desk.dispatch(tick(30.0));
    assert_eq!(
        desk.origin(4).map(|now| now.1.to_bits()),
        Some((was.1 - 30.0).to_bits())
    );
    desk.settle();
    let whole = in_place(
        8,
        PLAIN,
        vec![Command::GoTo(PageTarget::Index(4)), tick(30.0)],
    );
    assert_eq!(desk.origin(4), whole.origin(4));
    assert_eq!(desk.shown(), whole.shown());
}

/// A zoom about the window's top left corner.
fn zoom_to(scale: f32) -> Command {
    Command::Zoom {
        zoom: Zoom::Scale(scale),
        at: Some((0.0, 0.0)),
    }
}

/// **A page whose marks the magnification decides is not shown from the reading of another** (ADR
/// 10155): once a zoom has taken its reading, what a window still holds of it is of the old
/// magnification — or, for a layer, of the old state of its layers — and no frame goes up over it
/// until it is read again, off the thread that answers.
#[test]
fn a_page_that_lost_its_reading_to_a_zoom_is_not_shown_from_the_old_one() {
    // A tiling's cells are read again at every magnification and may come out as they were; the
    // layer's marks do not.
    for (extra, changes) in [(TILED, false), (ZOOMED_LAYER, true)] {
        let mut desk = Desk::on(pages_with(6, PLAIN, &extra));
        desk.read_here = 0;
        assert!(desk.draws());
        let before = desk.shown();
        desk.dispatch(zoom_to(2.0));
        assert!(desk.out.is_some(), "the control: the zoom took the reading");
        assert_eq!(
            desk.shown(),
            before,
            "what the window still holds is the old list"
        );
        assert!(!desk.draws(), "and it goes up at no place");
        desk.settle();
        assert!(desk.draws());
        assert!(
            !changes || desk.shown() != before,
            "the control: another page"
        );
        assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
    }
}

/// The same where the zoom comes while another page is read: the page that loses its reading to it
/// is handed out next and not read where the window is answered.
#[test]
fn a_page_that_loses_its_reading_beside_a_read_is_handed_out_next() {
    let mut desk = Desk::on(pages_with(6, PLAIN, &TILED));
    desk.scroll_to_a_read(40.0);
    assert_eq!(desk.out.as_ref().map(ReadOut::page), Some(1));
    desk.read_here = 0;
    desk.dispatch(zoom_to(1.1));
    assert!(desk.behind.is_empty(), "the zoom does not wait");
    assert!(desk.viewer.is_unread(0));
    assert!(!desk.draws(), "page one is on the screen at its old marks");
    desk.land();
    assert_eq!(desk.out.as_ref().map(ReadOut::page), Some(0));
    desk.settle();
    assert!(desk.draws());
    assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
}

/// **A page is seen after one read and is as it stands after the last, however the ink changes** (ADR
/// 10181): of five reads each of which meets a change of the ink, none is for nothing and no change
/// waits. Nothing of the page is read where the window is answered to get there.
#[test]
fn a_page_is_shown_though_the_ink_changes_during_every_read() {
    let mut desk = Desk::open(6, PLAIN);
    desk.scroll_to_a_read(40.0);
    let page = desk.out.as_ref().map(ReadOut::page).expect("a read is out");
    let mut on = false;
    for read in 0..5 {
        on = !on;
        let out = desk.out.as_ref().map(ReadOut::page);
        assert_eq!(out, Some(page), "read {read} is of the page");
        desk.dispatch(Command::Separations(on));
        assert!(desk.behind.is_empty(), "no change waits");
        desk.land();
        assert!(!desk.viewer.is_unread(page), "the page is on the screen");
        assert_eq!(desk.ink(page), Some(read), "as read {read} found it");
        assert!(desk.draws());
    }
    desk.read_here = 0;
    desk.settle();
    assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
    assert!(desk.requests.iter().all(|request| request.ink == 5));
    let whole = in_place(6, PLAIN, vec![tick(40.0), Command::Separations(true)]);
    assert_eq!(desk.shown(), whole.shown());
}

/// **A long zoom over a page the magnification marks shows it at every step once one read is in** (ADR
/// 10181): no step waits, each asks for the page at its own size, and the window may put it up. What
/// the zoom ends at is the page read at that magnification.
#[test]
fn a_long_zoom_over_a_page_it_marks_shows_new_pictures() {
    let mut desk = Desk::on(pages_with(6, PLAIN, &TILED));
    desk.read_here = 0;
    let mut scale = 1.05;
    desk.dispatch(zoom_to(scale));
    assert!(
        desk.viewer.is_unread(0),
        "the control: the zoom took the reading"
    );
    let mut widths = Vec::new();
    for step in 0..12 {
        scale += 0.05;
        desk.dispatch(zoom_to(scale));
        assert!(desk.behind.is_empty(), "no zoom waits");
        // A read lasts three steps of the wheel.
        if step % 3 == 2 {
            desk.land();
        }
        if step >= 2 {
            assert!(desk.draws(), "step {step} shows nothing new");
            let asked = desk.requests.iter().find(|request| request.page == 0);
            widths.push(asked.map(|request| request.target.width));
        }
    }
    let mut distinct = widths.clone();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        widths.len(),
        "a picture for each step: {widths:?}"
    );
    desk.settle();
    assert!(!desk.viewer.is_behind(0));
    assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
}

/// **A window that makes each edit out of the value it reads back loses no key**, whatever is read
/// meanwhile and whatever waits for it to turn the page (ADR 10181).
#[test]
fn keys_typed_while_pages_are_read_are_all_in_the_field() {
    let mut desk = Desk::on(pages_with(6, PLAIN, &FORM));
    // The field stands at the foot of page one, so the view may move by most of the page.
    desk.scroll_to_a_read(40.0);
    for character in ['a', 'b', 'c'] {
        desk.key(character);
        assert!(desk.behind.is_empty(), "an edit waits for no read");
        desk.land();
        assert!(
            desk.out.is_some(),
            "the control: the page is read once more"
        );
    }
    desk.key('d');
    desk.key('e');
    assert_eq!(desk.value(), "abcde");
    // A turn and a wheel wait, and a frame is answered behind them; the keys pass.
    desk.dispatch(Command::GoTo(PageTarget::Next));
    desk.dispatch(tick(10.0));
    desk.dispatch(Command::Keys(pdf_model::view::Keys::default()));
    desk.key('f');
    desk.dispatch(Command::Undo);
    desk.key('g');
    assert_eq!(
        desk.value(),
        "abcdeg",
        "a key, an undo and a key behind a turn"
    );
    assert!(desk.behind.iter().all(|waiting| {
        matches!(
            waiting.command(),
            Some(Command::GoTo(_) | Command::Scroll { .. } | Command::RenderReady { .. })
        )
    }));
    assert!(desk.dirty, "a close would ask");
    desk.settle();
    assert_eq!(desk.current(), 1, "and the turn was made");
    desk.dispatch(Command::GoTo(PageTarget::Previous));
    desk.settle();
    assert_eq!(desk.value(), "abcdeg");
}

/// An edit keeps its place behind what may change the document itself, and a window that is closed then
/// is told of it by the queue: the viewer has raised nothing yet (ADRs 10054, 10181).
#[test]
fn an_edit_behind_a_link_waits_and_is_known_to() {
    let mut desk = Desk::on(pages_with(6, PLAIN, &FORM));
    desk.scroll_to_a_read(40.0);
    desk.dispatch(Command::GoTo(PageTarget::Next));
    assert!(!holds_an_edit_up(&desk.behind), "a turn holds no edit up");
    desk.dispatch(Command::Activate(pdf_syntax::ObjectId::new(3, 0)));
    assert!(
        holds_an_edit_up(&desk.behind)
            && documents_with_an_edit(&desk.behind, &desk.viewer).is_empty()
    );
    assert_eq!(fields_changed_behind(&desk.behind).len(), 0);
    desk.dispatch(set_field("x"));
    assert!(!desk.dirty && documents_with_an_edit(&desk.behind, &desk.viewer).contains(&DOCUMENT));
    assert_eq!(
        fields_changed_behind(&desk.behind).len(),
        1,
        "a toolkit's control over it keeps what it shows (ADR 10192)"
    );
    desk.settle();
    assert_eq!(fields_changed_behind(&desk.behind).len(), 0);
    assert!(desk.dirty, "and it was made");
}

/// The answer to a script's question lands beside a read, between two keys, and holds neither up.
#[test]
fn an_answer_to_a_script_waits_for_no_read() {
    let mut desk = Desk::on(pages_with(6, PLAIN, &FORM));
    desk.scroll_to_a_read(40.0);
    desk.dispatch(Command::GoTo(PageTarget::Next));
    desk.key('a');
    desk.dispatch(Command::AnswerScripts {
        document: DOCUMENT,
        proceed: false,
    });
    desk.key('b');
    let acts = |waiting: &Behind| {
        matches!(
            waiting.command(),
            Some(Command::Edit(_) | Command::AnswerScripts { .. })
        )
    };
    assert!(!desk.behind.iter().any(acts), "none of the three waits");
    assert_eq!(desk.value(), "ab");
}

/// A pointer moved over a page while another is read holds nothing up: the wheel after it moves the
/// view before the read is in, however many reads have met a change (ADR 10181).
#[test]
fn a_pointer_moved_beside_a_read_does_not_hold_a_scroll() {
    let mut desk = Desk::open(6, PLAIN);
    desk.scroll_to_a_read(40.0);
    for on in [true, false, true] {
        desk.dispatch(Command::Separations(on));
        let was = desk.origin(0).expect("page one is on the screen");
        desk.dispatch(Command::Pointer {
            at: (300.0, 300.0),
            action: PointerAction::Moved,
        });
        desk.dispatch(tick(20.0));
        assert!(desk.behind.is_empty());
        assert!(desk.origin(0).is_some_and(|now| now.1 < was.1));
        desk.land();
    }
}

/// A command that waited behind a read and turns no page does not read, where the window is
/// answered, the pages the view uncovered meanwhile (ADR 10155).
#[test]
fn a_tick_behind_a_read_reads_no_page_where_the_window_is_answered() {
    let mut desk = Desk::open(8, PLAIN);
    desk.scroll_to_a_read(100.0);
    for _ in 0..20 {
        desk.dispatch(tick(100.0));
    }
    desk.read_here = 0;
    desk.dispatch(Command::Tick { millis: 16 });
    assert_eq!(desk.behind.len(), 1, "a tick waits");
    desk.land();
    assert!(desk.out.is_some(), "what the view uncovered is handed out");
    desk.settle();
    assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
    let whole = in_place(8, PLAIN, ticks(21, 100.0));
    assert_eq!(desk.shown(), whole.shown());
}

/// **A page read again and again keeps none of the loop's other work from its turn** (ADR 10192). A
/// search reads one page to a round of the loop and none while a read is out; somebody typing beside a
/// page that is slow to read has a read out always. Of five reads each met by a change, each is followed
/// by one step of the search, and the page being typed beside is read off the thread that answers.
#[test]
fn a_search_goes_on_while_every_read_meets_a_change() {
    let mut desk = Desk::open(30, PLAIN);
    desk.other_work = true;
    desk.dispatch(Command::Find(Find::Start {
        needle: "nowhere".to_owned(),
        direction: FindDirection::Forward,
    }));
    desk.scroll_to_a_read(40.0);
    let page = desk.out.as_ref().map(ReadOut::page);
    let mut steps = 0;
    for on in [true, false, true, false, true] {
        desk.dispatch(Command::Separations(on));
        desk.land();
        assert!(desk.draws(), "the page is on the screen meanwhile");
        steps += usize::from(desk.round(Command::Find(Find::Continue)));
        assert_eq!(desk.out.as_ref().map(ReadOut::page), page, "read again");
    }
    assert_eq!(steps, 5, "steps of the search, one to a read");
    desk.other_work = false;
    desk.settle();
    let whole = in_place(30, PLAIN, vec![tick(40.0), Command::Separations(true)]);
    assert_eq!(desk.shown(), whole.shown());
}

/// A page nobody has seen is not put off for the loop's other work: the person waits for that one.
#[test]
fn a_page_with_no_picture_yet_is_not_put_off() {
    let mut desk = Desk::open(8, PLAIN);
    desk.other_work = true;
    desk.scroll_to_a_read(100.0);
    for command in ticks(20, 100.0) {
        desk.dispatch(command);
    }
    desk.land();
    assert!(desk.out.is_some(), "the page reached is handed out at once");
}

/// **A question about a page shown as an older state had it reads nothing where the window is answered**
/// (ADR 10181). A first read of a page leaves §14.7's structure for the first question that needs it,
/// which is a second read; while the page is behind, one is out or next that will be of the page as it
/// stands, so the tree is without the page's text until then.
#[test]
fn an_assistive_technology_asks_nothing_of_a_page_that_is_behind() {
    let mut desk = Desk::on(pages_with(6, PLAIN, &TAGGED));
    let said = |desk: &Desk| {
        let progress = Progress::new();
        let tree = progress.watch(|| match desk.viewer.query(Query::AccessibilityTree) {
            Answer::Accessibility(tree) => format!("{tree:?}"),
            other => panic!("a document is open: {other:?}"),
        });
        (tree.contains("A paragraph"), progress.read().operators)
    };
    desk.dispatch(Command::GoTo(PageTarget::Index(4)));
    desk.settle();
    desk.dispatch(Command::Separations(true));
    desk.dispatch(Command::GoTo(PageTarget::First));
    assert_eq!(desk.out.as_ref().map(ReadOut::page), Some(0));
    desk.dispatch(Command::Separations(false));
    desk.land();
    assert!(desk.viewer.is_behind(0), "the control: page one is behind");
    assert_eq!(said(&desk), (false, 0), "operators read for the question");
    desk.settle();
    let (paragraph, operators) = said(&desk);
    assert!(paragraph, "the page as it stands says what it says");
    assert!(operators > 0, "the control: that answer costs a read");
}

/// **A reading that is of no state the document had is not shown** (ADR 10181): a zoom beside the read
/// switches the layer the page was read with, and what was read would be the page as it never stood at
/// this size. The last picture stands until the page is read as it is.
#[test]
fn a_page_read_with_a_layer_a_zoom_has_switched_since_is_not_shown() {
    let mut desk = Desk::on(pages_with(6, PLAIN, &ZOOMED_LAYER));
    desk.dispatch(zoom_to(2.0));
    assert_eq!(desk.out.as_ref().map(ReadOut::page), Some(0));
    desk.dispatch(zoom_to(1.0));
    let before = desk.shown();
    desk.land();
    assert!(desk.viewer.is_unread(0), "what was read is let go");
    assert_eq!(desk.shown(), before, "nothing new is asked for");
    assert!(!desk.draws(), "and the last picture stands");
    assert_eq!(desk.out.as_ref().map(ReadOut::page), Some(0), "read again");
    desk.settle();
    let whole = in_place(6, PLAIN, vec![zoom_to(1.0)]);
    assert_eq!(desk.shown().len(), whole.shown().len());
    assert!(desk.draws() && !desk.viewer.is_behind(0));
}

/// The same for §12.5.3's `NoZoom`, whose mark keeps one size on the screen: read under an older ink it
/// cannot be placed again, so a page that has it is shown behind at the magnification it was read at and
/// at no other.
#[test]
fn a_page_behind_with_a_no_zoom_mark_is_not_shown_at_another_size() {
    for zoom_first in [true, false] {
        let mut desk = Desk::open(6, NO_ZOOM);
        desk.scroll_to_a_read(40.0);
        let page = desk.out.as_ref().map(ReadOut::page).expect("a read is out");
        // Far enough in that the zoom leaves it on the screen.
        desk.dispatch(tick(160.0));
        desk.dispatch(Command::Separations(true));
        if zoom_first {
            desk.dispatch(zoom_to(1.1));
            desk.land();
        } else {
            desk.land();
            assert!(
                desk.viewer.is_behind(page),
                "shown at the size it was read at"
            );
            desk.dispatch(zoom_to(1.1));
        }
        assert!(desk.viewer.is_unread(page), "and not at another");
        desk.settle();
        let whole = in_place(
            6,
            NO_ZOOM,
            vec![
                tick(40.0),
                tick(160.0),
                Command::Separations(true),
                zoom_to(1.1),
            ],
        );
        assert_eq!(desk.shown(), whole.shown());
    }
}

/// **A page that is slow to draw as well is seen while it is read again** (ADR 10192): a frame of it is
/// drawn to its end before the next is asked for, or none would ever go up. Here each takes until just
/// after the next read is in.
#[test]
fn a_page_slow_to_draw_goes_up_while_every_read_meets_a_change() {
    let mut desk = Desk::open(6, PLAIN);
    desk.scroll_to_a_read(40.0);
    let page = desk.out.as_ref().map(ReadOut::page).expect("a read is out");
    desk.slow_drawing = true;
    desk.gone_up.clear();
    let token = |desk: &Desk| {
        let mut asked = desk.requests.iter();
        asked.find(|request| request.page == page).map(|r| r.token)
    };
    let mut on = false;
    for _ in 0..5 {
        on = !on;
        desk.dispatch(Command::Separations(on));
        let drawing = token(&desk);
        desk.land();
        if drawing.is_some() && drawing == token(&desk) {
            desk.draw(page);
        }
    }
    let seen = desk.gone_up.iter().filter(|&&shown| shown == page).count();
    assert!(
        seen >= 2,
        "frames of the page before the changes end: {seen}"
    );
    desk.slow_drawing = false;
    desk.draw(page);
    desk.settle();
    let whole = in_place(6, PLAIN, vec![tick(40.0), Command::Separations(true)]);
    assert_eq!(desk.shown(), whole.shown());
}

/// A check box turned beside a read is turned at once, so that the next click finds it as this one left
/// it (ADR 10192): the value of a click is the other one than the box has.
#[test]
fn a_box_turned_beside_a_read_waits_for_nothing() {
    let mut desk = Desk::on(pages_with(6, PLAIN, &BOX));
    desk.scroll_to_a_read(40.0);
    let turn = |desk: &Desk| {
        let Answer::Fields(fields) = desk.viewer.query(Query::Fields) else {
            panic!("a form is open");
        };
        let Some(pdf_model::form::Control::CheckBox { on, .. }) =
            fields.first().map(|field| field.control.clone())
        else {
            panic!("one check box: {fields:?}");
        };
        let widget = pdf_syntax::ObjectId::new(100, 0);
        let value = if on {
            Entered::Text("Off".to_owned())
        } else {
            Entered::Selected(widget)
        };
        let field = pdf_model::view::QualifiedName::root("b");
        let turned = viewer_host::form::turned(widget, field, value, None);
        (on, turned)
    };
    for expected in [false, true, false] {
        let (on, command) = turn(&desk);
        assert_eq!(on, expected);
        desk.dispatch(command);
        assert!(desk.behind.is_empty() && desk.out.is_some());
    }
    desk.dispatch(Command::GoTo(PageTarget::Next));
    let (_, command) = turn(&desk);
    desk.dispatch(command);
    assert_eq!(desk.behind.len(), 2, "behind a turn it keeps its place");
    desk.settle();
}

/// A page added after the last one, and an undo that takes it back, leave the reader's page where it
/// is (ADR 10228): beside a read neither holds the scroll or a key up. The page on the screen is read
/// once for the step, as for a key, and the pages handed out are the ones that would have been.
#[test]
fn a_page_added_beside_a_read_waits_for_nothing_and_is_one_edit() {
    let pages = |desk: &Desk| match desk.viewer.query(Query::PageCount) {
        Answer::Count(pages) => pages,
        other => panic!("a document is open: {other:?}"),
    };
    let add = |desk: &mut Desk| {
        desk.dispatch(Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(ADDS_A_PAGE.to_vec()),
        });
        assert_eq!(pages(desk), 7);
    };
    let take_back = |desk: &mut Desk| {
        desk.dispatch(Command::Undo);
        assert_eq!(pages(desk), 6);
    };
    // The pages read, in order, and what is on the screen at the end: with the step beside the first
    // of the reads, or without it.
    let run = |undoing: bool, stepping: bool| {
        let mut desk = Desk::on(pages_with(6, PLAIN, &IMPORTING));
        if undoing || stepping {
            desk.dispatch(Command::Activate(pdf_syntax::ObjectId::new(102, 0)));
            desk.settle();
        }
        if undoing {
            add(&mut desk);
            desk.settle();
        }
        desk.scroll_to_a_read(40.0);
        desk.read_here = 0;
        if stepping && undoing {
            take_back(&mut desk);
        } else if stepping {
            add(&mut desk);
        }
        assert!(desk.behind.is_empty() && desk.out.is_some());
        let for_the_step = std::mem::take(&mut desk.read_here);
        let was = desk.origin(0).expect("page one");
        desk.dispatch(tick(20.0));
        let now = desk.origin(0).expect("page one");
        assert!(now.1 < was.1, "the scroll goes on");
        assert_eq!(desk.read_here, 0, "a page was read for the scroll");
        desk.key('x');
        assert_eq!(desk.value(), "x", "the key is in the field");
        let for_the_key = std::mem::take(&mut desk.read_here);
        if stepping {
            assert_eq!(
                for_the_step, for_the_key,
                "the step is read for as a key is"
            );
        }
        let mut read = Vec::new();
        for _ in 0..12 {
            while let Some(out) = &desk.out {
                read.push(out.page());
                desk.land();
            }
            desk.dispatch(tick(40.0));
        }
        while let Some(out) = &desk.out {
            read.push(out.page());
            desk.land();
        }
        assert_eq!(desk.read_here, 0, "a page was read on the answering thread");
        assert_eq!(desk.value(), "x", "the key is still in the field");
        (read, desk.origin(1), desk.shown())
    };
    for undoing in [false, true] {
        assert_eq!(
            run(undoing, true),
            run(undoing, false),
            "undoing: {undoing}"
        );
    }
}

/// A scroll that comes to the page being read ahead waits for the rest of that read, on the thread
/// that began it, and the window takes it in as it takes a turn's: the page it then asks for is the
/// page a viewer that read it in place asks for (`doc/questions/A2806`, ADR 10247). The read is held
/// at its end until the test lets it go.
#[test]
fn a_page_reached_while_it_is_read_ahead_is_taken_in_as_a_turn_s_read_is() {
    let opened = || {
        let mut viewer = Viewer::new(WINDOW.width, WINDOW.height, WINDOW.scale);
        for command in [
            Command::Open {
                id: DOCUMENT,
                bytes: pages_of(4, "null").into(),
                password: None,
                fragment: None,
            },
            Command::Layout(PageLayout::OneColumn),
        ] {
            let mut owed: Vec<Event> = viewer.handle(command).collect();
            while let Some(event) = owed.pop() {
                if let Event::NeedsRender(request) = event {
                    owed.extend(viewer.handle(Command::RenderReady {
                        token: request.token,
                        rendered: Rendered::Presented,
                    }));
                }
            }
        }
        viewer
    };
    let asked = |events: Vec<Event>| -> RenderRequest {
        let mut asked = events.into_iter().filter_map(|event| match event {
            Event::NeedsRender(request) => Some(request),
            _ => None,
        });
        let request = asked.next().expect("the page is asked for");
        assert!(asked.next().is_none(), "and nothing else is");
        request
    };
    let scroll = || Command::Scroll { dx: 0.0, dy: 100.0 };

    let mut viewer = opened();
    let (go_on, held) = std::sync::mpsc::channel::<()>();
    let reading = ReadingAhead::spawn(viewer.read_ahead().expect("page two"), move || {
        // Dropped by the test, or sent to: either lets the thread end.
        let _ = held.recv();
    })
    .expect("a thread");
    viewer.handle_unread(scroll()).for_each(drop);
    let arrived = viewer
        .read_ahead_arrived(WINDOW.viewport(), WINDOW.scale)
        .expect("page two is on the screen, and its read is out");
    let ahead = Ahead::page_sized();
    ahead.window_is(WINDOW);
    let turning = ahead.take_over(reading, arrived, || ());
    assert_eq!(turning.page(), 1);
    assert!(!turning.ended(), "the read has not ended");
    assert!(
        viewer.view_moves_beside_the_read(),
        "the view goes on moving over the page that is read"
    );
    go_on.send(()).expect("the reading thread waits");
    while !turning.ended() {
        std::thread::yield_now();
    }
    let (mut events, _) = turning.land(&mut viewer);
    events.extend(viewer.read_the_rest());
    let request = asked(events);

    let in_place = asked(opened().handle(scroll()).collect());
    assert_eq!((request.page, request.target), (1, in_place.target));
    assert_eq!(
        format!("{:?}", request.list),
        format!("{:?}", in_place.list),
        "the page read ahead draws what the page read in place draws"
    );
}
