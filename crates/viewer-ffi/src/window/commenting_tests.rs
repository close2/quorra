//! The list of comments in a `quorra_window`, driven as a caller drives it: told that it is in sight, looked
//! at when the window asks, and read a row at a time (ADR 11422). What it finds and does is
//! `viewer_host::comment_list`'s and tested there.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use viewer_core::{Command, PageTarget};
use viewer_host::native_window::NativeWindow as _;

use super::{CommentActKind, CommentTextKind, Comments, CommentsTextKind, OwedKind, Run, Window};
use crate::Status;
use crate::window::noting::BoxButtonKind;

/// Longer than any of this takes on a busy machine.
const LONG: Duration = Duration::from_secs(30);

/// A window on a document whose pages hold a note for each of these words.
fn opened(name: &str, pages: &[&[&str]]) -> Window {
    let mut objects = vec![(1, "<< /Type /Catalog /Pages 2 0 R >>".to_owned())];
    let mut kids = String::new();
    let mut numbers = 1000_usize..;
    for (page, notes) in (3_usize..).zip(pages) {
        write!(kids, "{page} 0 R ").expect("a string takes it");
        let mut annots = String::new();
        for (words, next) in notes.iter().zip(&mut numbers) {
            write!(annots, "{next} 0 R ").expect("a string takes it");
            objects.push((
                next,
                format!(
                    "<< /Type /Annot /Subtype /Text /Rect [100 300 120 320] /T (Ada) \
                     /C [1 0 0] /Contents ({words}) >>"
                ),
            ));
        }
        objects.push((
            page,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{annots}] >>"),
        ));
    }
    objects.push((
        2,
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()),
    ));
    let mut bytes = b"%PDF-2.0\n".to_vec();
    let mut table = String::new();
    for (number, object) in &objects {
        writeln!(table, "{number} 1\n{:010} 00000 n ", bytes.len()).expect("a string takes it");
        bytes.extend(format!("{number} 0 obj\n{object}\nendobj\n").bytes());
    }
    let start = bytes.len();
    bytes.extend(
        format!(
            "xref\n0 1\n0000000000 65535 f \n{table}trailer\n<< /Size 200000 /Root 1 0 R >>\n\
             startxref\n{start}\n%%EOF\n"
        )
        .bytes(),
    );
    let path = std::env::temp_dir().join(format!(
        "quorra-ffi-comments-{}-{name}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, bytes).expect("the document is written");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let begun = Instant::now();
    while window.interval().is_some() && begun.elapsed() < LONG {
        window.tick();
    }
    window.presented();
    std::fs::remove_file(path).expect("the document is removed");
    let _ = window.take_owed();
    window
}

/// Whether the caller is told that the list has something else to say.
fn told(window: &mut Window) -> bool {
    let owed = window.take_owed();
    (0..owed.len()).any(|index| owed.kind(index) == Some(OwedKind::Comments))
}

/// A caller's own rows, moved as it is told, until the window asks for no other look.
struct Caller {
    rows: Vec<()>,
    last: Comments,
}

impl Caller {
    fn of(window: &mut Window) -> Self {
        let last = window.comments(false, false);
        assert!(last.anew, "a caller that has no rows takes them all");
        let mut caller = Self {
            rows: vec![(); last.rows],
            last,
        };
        caller.looks(window);
        caller
    }

    fn reads(&mut self, window: &mut Window, typing: bool) {
        let now = window.comments(false, typing);
        if now.anew {
            self.rows = vec![(); now.rows];
        }
        for change in &now.changes {
            let gone = change.at..change.at.saturating_add(change.removed);
            self.rows
                .splice(gone, std::iter::repeat_n((), change.added));
        }
        assert_eq!(self.rows.len(), now.rows);
        self.last = now;
    }

    fn looks(&mut self, window: &mut Window) {
        let begun = Instant::now();
        loop {
            window.tick();
            if told(window) {
                self.reads(window, false);
            }
            if !window.comments_want_a_look() {
                return;
            }
            assert!(begun.elapsed() < LONG, "the list never came to rest");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn said(window: &Window, row: usize, part: CommentTextKind) -> String {
    window.comment(row).expect("a row").text(part)
}

fn kinds(read: &Comments) -> Vec<CommentActKind> {
    read.acts.iter().map(|act| act.which).collect()
}

/// Nothing is read before the list is in sight; then the caller is told, and its rows moved by the changes
/// alone are the library's.
#[test]
fn the_rows_come_once_the_list_is_in_sight() {
    let mut window = opened("rows", &[&["one", "two"], &[], &["three"]]);
    window.tick();
    assert!(!told(&mut window));
    assert_eq!(window.interval(), None);

    window.comments_in_sight(true);
    assert!(told(&mut window));
    // A document this small may have been read by now, and then no other look is wanted.
    assert!(window.interval().is_none_or(|wait| wait <= 100));
    let caller = Caller::of(&mut window);
    assert_eq!(caller.rows.len(), 5);
    let heading = window.comment(0).expect("a row");
    assert!(heading.is_heading() && heading.colour().is_none());
    let row = window.comment(1).expect("a row");
    assert!(!row.is_heading() && !row.is_chosen());
    assert_eq!(row.colour(), Some([255, 0, 0]));
    assert_eq!(row.text(CommentTextKind::Words), "one");
    assert_eq!(said(&window, 4, CommentTextKind::Words), "three");
    assert_eq!(window.comment(5).err(), Some(Status::OutOfRange));
    let status = caller.last.text(CommentsTextKind::Status, 0);
    assert_eq!(status.as_deref(), Ok("3 comments"));
    assert_eq!(
        caller.last.text(CommentsTextKind::OfferLabel, 0),
        Err(Status::OutOfRange)
    );

    // Out of sight nothing is told and nothing is looked at; back in sight every row is taken anew.
    window.comments_in_sight(false);
    let _ = window.take_owed();
    window.dispatch(Command::GoTo(PageTarget::Index(2)));
    window.tick();
    assert!(!told(&mut window) && !window.comments_want_a_look());
    window.comments_in_sight(true);
    assert!(told(&mut window));
    let again = window.comments(false, false);
    assert!(again.anew && again.changes.is_empty());
    assert_eq!(again.rows, 5);
}

/// A row chosen takes the page there and is ringed; the keyboard goes over the pages' names, and with
/// Shift it chooses all between.
#[test]
fn a_chosen_row_takes_the_page_there() {
    let mut window = opened("chosen", &[&["one", "two"], &["three", "four"]]);
    window.comments_in_sight(true);
    let mut caller = Caller::of(&mut window);
    assert_eq!(kinds(&caller.last), []);
    window.comments_choose(&[Run { first: 4, many: 1 }]);
    assert!(told(&mut window));
    caller.reads(&mut window, false);
    assert_eq!(caller.last.current, Some(4));
    assert_eq!(caller.last.chosen, [Run { first: 4, many: 1 }]);
    assert_eq!(
        kinds(&caller.last),
        [
            CommentActKind::Reply,
            CommentActKind::Done,
            CommentActKind::Change,
            CommentActKind::Delete
        ]
    );
    let begun = Instant::now();
    while window.comment_ring().is_err() {
        assert!(begun.elapsed() < LONG, "the comment was never ringed");
        window.tick();
    }
    caller.looks(&mut window);
    assert_eq!(window.comment_ring(), Err(Status::NoAnswer));

    assert_eq!(window.comments_step(-1, false), Some(2));
    assert_eq!(window.comments_step(1, true), Some(4));
    caller.reads(&mut window, false);
    assert_eq!(
        caller.last.chosen,
        [Run { first: 2, many: 1 }, Run { first: 4, many: 1 }],
        "the page's name between them is not chosen"
    );
    assert!(kinds(&caller.last).contains(&CommentActKind::Accept));
    assert_eq!(window.comments_step(i32::MAX, false), Some(5));
    // A run past the rows is cut to them.
    window.comments_choose(&[Run {
        first: 0,
        many: usize::MAX,
    }]);
    caller.reads(&mut window, false);
    assert_eq!(
        caller.last.chosen,
        [Run { first: 1, many: 2 }, Run { first: 4, many: 2 }]
    );
}

/// The search leaves what it finds, offers ways to go on to who is typing, and its switch tells the page
/// what is pale.
#[test]
fn a_search_leaves_what_it_finds() {
    let mut window = opened("search", &[&["one", "two"], &["three"]]);
    window.comments_in_sight(true);
    let mut caller = Caller::of(&mut window);
    window.comments_seek("tw");
    caller.reads(&mut window, true);
    assert_eq!(caller.rows.len(), 2);
    assert_eq!(said(&window, 1, CommentTextKind::Words), "two");
    let status = caller.last.text(CommentsTextKind::Status, 0);
    assert_eq!(status.as_deref(), Ok("1 of 3 comments"));
    assert!(!caller.last.pale);
    window.comments_pale(true);
    caller.reads(&mut window, false);
    assert!(caller.last.pale);
    assert_eq!(caller.last.offers(), 0, "nobody is typing");
    window.comments_seek("by:");
    caller.reads(&mut window, true);
    assert!(caller.last.offers() > 0);
    let offer = caller.last.text(CommentsTextKind::OfferText, 0);
    assert!(offer.is_ok_and(|text| text.contains("Ada")));
    window.comments_pin(true);
    caller.reads(&mut window, false);
    assert!(caller.last.pinned);
}

/// Several are taken off in one step, and what empties the list is said of its panel; the answer to one is
/// written in its box.
#[test]
fn several_are_deleted_in_one_step() {
    let mut window = opened("several", &[&["one", "two"], &["three"]]);
    window.comments_in_sight(true);
    let mut caller = Caller::of(&mut window);
    let comments = crate::tabs::number(viewer_host::Tab::Comments).expect("the header names it");
    assert_eq!(window.why_empty(comments), Err(Status::NoAnswer));
    window.comments_choose(&[Run { first: 1, many: 1 }]);
    window.comments_act(CommentActKind::Reply);
    assert!(window.note_box().is_some());
    window.note_box_leave();
    window.note_box_leave();
    window.comments_open();
    assert!(window.note_box().is_some());
    window.note_box_leave();
    window.comments_choose(&[Run { first: 0, many: 5 }]);
    window.comments_act(CommentActKind::Delete);
    caller.looks(&mut window);
    assert_eq!(caller.rows.len(), 0);
    assert_eq!(
        window.why_empty(comments),
        Ok("No comments in this document.")
    );
    let past = viewer_host::past::lines(&window.state.viewer, window.state.documents.focused());
    assert_eq!(past.len(), 1, "one step to undo");
}

/// Whoever has no name yet is asked for one before a state is set, and then every one that was chosen has it,
/// in one step to undo; the rows say the state, in what is drawn and in what a screen reader says.
#[test]
fn a_state_waits_for_a_name_and_stands_in_the_rows() {
    let mut window = opened("states", &[&["one", "two"]]);
    window.comments_in_sight(true);
    let mut caller = Caller::of(&mut window);
    window.comments_choose(&[Run { first: 1, many: 2 }]);
    window.comments_act(CommentActKind::Accept);
    caller.looks(&mut window);
    assert_eq!(said(&window, 1, CommentTextKind::Said), "");
    window.note_box_typed("Cleo");
    window.note_box_press(BoxButtonKind::Keep);
    window.note_box_leave();
    caller.looks(&mut window);
    let past = viewer_host::past::lines(&window.state.viewer, window.state.documents.focused());
    assert_eq!(past.len(), 1, "one step to undo");
    for row in [1, 2] {
        for part in [CommentTextKind::Said, CommentTextKind::Spoken] {
            let words = said(&window, row, part);
            assert!(
                words.contains("Accepted") && words.contains("Cleo"),
                "{words}"
            );
        }
    }
    window.comments_choose(&[Run { first: 1, many: 1 }]);
    window.comments_act(CommentActKind::Done);
    caller.looks(&mut window);
    let words = said(&window, 1, CommentTextKind::Spoken);
    assert!(words.starts_with("Note by Ada. one. "), "{words}");
    assert!(words.contains("Done"), "{words}");
}

/// *Next Comment* asks the caller for the list, and goes on in it at each look from then on (ADR 11489).
#[test]
fn the_next_comment_puts_the_list_up_and_goes_on_in_it() {
    let next = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Next Comment")
        .expect("a command");
    let mut window = opened("next", &[&["one"], &[], &["two"]]);
    let (act, _) = window.choose(next).expect("it is there");
    assert_eq!(act, crate::ActKind::ShowPanel);
    window.comments_in_sight(true);
    let mut caller = Caller::of(&mut window);
    assert_eq!(said(&window, 1, CommentTextKind::Words), "one");
    assert_eq!(caller.last.current, Some(1));
    let _ = window.choose(next).expect("it is there");
    caller.looks(&mut window);
    caller.reads(&mut window, false);
    assert_eq!(caller.last.current, Some(3), "over the page without one");
}
