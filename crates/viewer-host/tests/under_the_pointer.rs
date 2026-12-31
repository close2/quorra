//! `viewer_host::context_menu` over a real document: what is under a point, what the keyboard is on,
//! what the reader's levels leave of the menu, and what a chosen line does to the document.
//!
//! The expected things are the file's own: ISO 32000-2 §12.5.6.5's link, a §12.5.6.4 note that lies
//! over a link, a §12.7.5.3 field and a §12.5.6.10 markup with Table 167's `Locked`.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::restriction::Operation;
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Edit, FocusMove, Holding, Query, RestrictionLevel,
    RestrictionPolicy, RestrictionScope, Viewer,
};
use viewer_host::context_menu::{CarriedOut, Link, Thing, carry_out, focused, offer, under};
use viewer_host::menu::{ENTRIES, decided};
use viewer_host::{Annotating, Decided, Mode, System};

const LINK: ObjectId = ObjectId::new(6, 0);
const COVERED: ObjectId = ObjectId::new(7, 0);
const OVER_IT: ObjectId = ObjectId::new(8, 0);
const LOCKED: ObjectId = ObjectId::new(10, 0);

/// Two pages of 400 by 400, on the first a link to the second at the top, a second link with a note
/// over it, a text field, a locked square, and nothing at its foot.
fn fixture() -> Vec<u8> {
    use std::fmt::Write as _;

    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [9 0 R] \
         /DA (/Helv 0 Tf 0 g) >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
         /Contents 5 0 R /Annots [6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
         /Contents 5 0 R >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Annot /Subtype /Link /Rect [50 350 150 370] /Dest [4 0 R /Fit] >>",
        "<< /Type /Annot /Subtype /Link /Rect [200 350 300 370] /Dest [4 0 R /Fit] >>",
        "<< /Type /Annot /Subtype /Square /Rect [200 350 300 370] /C [1 0 0] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 \
         /Rect [50 250 150 270] >>",
        "<< /Type /Annot /Subtype /Square /Rect [200 250 300 270] /C [1 0 0] /F 128 >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{object}\nendobj", at.saturating_add(1));
    }
    let xref = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The document at one device pixel to the unit, so that a point is `(x, 400 - y)`.
fn opened(level: RestrictionLevel) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let policy = RestrictionPolicy::default().with(Operation::Annotate, level);
    for command in [
        Command::Restrict(RestrictionScope::Window(policy)),
        Command::Open {
            id: DocumentId(1),
            bytes: fixture().into(),
            password: None,
            fragment: None,
        },
    ] {
        viewer.handle(command).for_each(drop);
    }
    viewer
}

/// The middle of a thing on the page, as the core places it.
fn middle(viewer: &Viewer, annotation: ObjectId) -> (f32, f32) {
    let Answer::Annotation { quad, .. } =
        viewer.query(Query::Annotation(Holding::Object(annotation)))
    else {
        panic!("{annotation:?} is on the page");
    };
    (
        f32::midpoint(quad[0], quad[4]),
        f32::midpoint(quad[1], quad[5]),
    )
}

fn labels(viewer: &Viewer, thing: Thing) -> Vec<&'static str> {
    offer(viewer, thing, &|_| true)
        .groups
        .concat()
        .iter()
        .map(|&at| ENTRIES[at].label)
        .collect()
}

fn entry(label: &str) -> usize {
    ENTRIES
        .iter()
        .position(|entry| entry.label == label)
        .expect("the table has it")
}

fn page(viewer: &Viewer) -> usize {
    match viewer.query(Query::CurrentPage) {
        Answer::Page { index, .. } => index,
        other => panic!("no page: {other:?}"),
    }
}

fn send(viewer: &mut Viewer, thing: Thing, label: &str) {
    let Some(CarriedOut::Send(commands)) = carry_out(viewer, thing, entry(label)) else {
        panic!("{label} is a message to the viewer");
    };
    for command in commands {
        viewer.handle(command).for_each(drop);
    }
}

#[test]
fn the_topmost_thing_under_the_point_is_meant() {
    let viewer = opened(RestrictionLevel::On);
    let at = middle(&viewer, LINK);
    assert_eq!(
        under(&viewer, at),
        Thing::Link(Link {
            at: Some(at),
            annotation: Some(LINK)
        })
    );
    let at = middle(&viewer, OVER_IT);
    assert_eq!(viewer.link(Holding::At(at)), Some(COVERED));
    assert_eq!(under(&viewer, at), Thing::Comment(OVER_IT));
    let field = (at.0 - 150.0, middle(&viewer, LOCKED).1);
    assert_eq!(under(&viewer, field), Thing::Field);
    assert_eq!(under(&viewer, (at.0, 390.0)), Thing::Page);
}

/// Following the link goes to its page, and deleting the comment takes that comment, whatever is held.
#[test]
fn a_line_is_about_the_thing_it_was_opened_at() {
    let mut viewer = opened(RestrictionLevel::On);
    let comment = Thing::Comment(OVER_IT);
    assert_eq!(
        labels(&viewer, comment),
        [&ANSWERS[..], &["Move or Resize", "Delete"]].concat()
    );
    send(&mut viewer, comment, "Delete");
    let gone = viewer.query(Query::Annotation(Holding::Object(OVER_IT)));
    assert!(matches!(gone, Answer::None));

    let link = under(&viewer, middle(&viewer, LINK));
    assert_eq!(labels(&viewer, link), ["Follow the Link", "Delete"]);
    assert_eq!(page(&viewer), 0);
    send(&mut viewer, link, "Follow the Link");
    assert_eq!(page(&viewer), 1);
}

/// What is said of a comment without changing it.
const ANSWERS: [&str; 6] = [
    "Reply",
    "Done",
    "Accepted",
    "Rejected",
    "Cancelled",
    "Undecided",
];

/// Table 167's bit 8 at the reader's level `on` refuses to change the comment, so nothing is offered
/// that would only be refused: an answer to it changes nothing of it and stays. At `off` the same
/// comment has all its lines.
#[test]
fn a_locked_comment_is_offered_what_the_readers_level_allows() {
    let locked = Thing::Comment(LOCKED);
    assert_eq!(labels(&opened(RestrictionLevel::On), locked), ANSWERS);
    assert_eq!(
        labels(&opened(RestrictionLevel::Off), locked),
        [&ANSWERS[..], &["Move or Resize", "Delete"]].concat()
    );
}

/// The menu key opens at what §12.5.1's Tab walk is on, and the menu bar's own *Follow the Link* follows
/// that one.
#[test]
fn the_keyboard_reaches_a_link_and_follows_it() {
    let mut viewer = opened(RestrictionLevel::On);
    assert_eq!(focused(&viewer, None), (Thing::Page, None));
    let follow = &ENTRIES[entry("Follow the Link")];
    let does = |viewer: &Viewer| decided(System::Plain, viewer, Mode::Reading, follow);
    assert!(matches!(does(&viewer), Decided::Say(_)));

    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    let (thing, place) = focused(&viewer, None);
    assert_eq!(
        thing,
        Thing::Link(Link {
            at: None,
            annotation: Some(LINK)
        })
    );
    assert!(place.is_some());
    let Decided::Send(command) = does(&viewer) else {
        panic!("a focused link is followed");
    };
    viewer.handle(command).for_each(drop);
    assert_eq!(page(&viewer), 1);
}

/// *Move or Resize* takes hold of the comment that was pointed at, which Delete then deletes.
#[test]
fn a_comment_pointed_at_is_held() {
    let viewer = opened(RestrictionLevel::On);
    let Some(CarriedOut::Hold(annotation)) =
        carry_out(&viewer, Thing::Comment(OVER_IT), entry("Move or Resize"))
    else {
        panic!("the comment is held");
    };
    let mut annotating = Annotating::default();
    annotating.hold(annotation);
    assert!(annotating.is_arranging());
    let (thing, place) = focused(&viewer, annotating.held());
    assert_eq!((thing, place.is_some()), (Thing::Comment(OVER_IT), true));
    assert!(matches!(
        annotating.delete_held(&viewer),
        Some(Command::Edit(Edit::Delete {
            annotation: OVER_IT
        }))
    ));
}
