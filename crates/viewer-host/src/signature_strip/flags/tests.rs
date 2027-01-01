//! The flags beside documents that were each changed in one stated way after somebody signed them
//! (`crates/pdf-difference/tests/support/changed_documents.rs`), held to what was done to each and to
//! ADRs 11102, 11105 and 11463.

use pdf_difference::{Baselines, Budget, Report, Survey};
use pdf_syntax::Document;
use viewer_core::{Command, DocumentId, PageTarget, RotateView};
use viewer_seat::Seat;

use super::super::layout::round;
use super::super::{Look, Of, Plate, Room, Shape, Strip, Tone, in_a_window};
use crate::keys::Hold;
use crate::noting::Noting;
use crate::signed_changes::Compared;

/// The documents are made as they were for the comparison's own tests.
#[path = "../../../../pdf-difference/tests/support/changed_documents.rs"]
#[expect(dead_code, reason = "the comparison's tests use what is not used here")]
mod changed_documents;

const DOCUMENT: DocumentId = DocumentId(1);
const DESK: Room = Room {
    viewport: (1000, 800),
    scale: 1.0,
    presents: false,
};

fn bytes(name: &str) -> Vec<u8> {
    changed_documents::changed()
        .into_iter()
        .find(|sample| sample.name.starts_with(name))
        .expect("it is made")
        .bytes
}

/// `bytes` open, its signatures checked.
fn opened(bytes: &[u8]) -> Seat {
    let mut viewer = Seat::here(DESK.viewport.0, DESK.viewport.1, DESK.scale);
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes: bytes.to_vec().into(),
            password: None,
            fragment: None,
        },
        Command::Report,
    ] {
        viewer.handle(command).into_iter().for_each(drop);
    }
    viewer
}

/// The report on `bytes`: after the survey alone, and after every page was looked at.
fn reports(bytes: &[u8]) -> [Report; 2] {
    let document = Document::open(bytes.to_vec()).expect("it opens");
    let budget = Budget::new(u64::MAX, None);
    let baselines = Baselines::of(&document, &budget);
    let mut report = Report::default();
    report.surveyed(Survey::of(&baselines));
    let first = report.clone();
    for page in baselines.pages_to_look_at() {
        report.seen(page, baselines.look(&document, page, &budget));
    }
    [first, report]
}

const fn stands(report: &Report, came: u64) -> Compared<'_> {
    Compared {
        report,
        came,
        stands: true,
    }
}

/// The strip beside the document called `name`, compared to the end.
fn beside(name: &str) -> (Seat, Strip, Report) {
    let bytes = bytes(name);
    let mut viewer = opened(&bytes);
    let [_, report] = reports(&bytes);
    let mut strip = Strip::default();
    strip.follow(&mut viewer, DESK, Some(stands(&report, 1)));
    (viewer, strip, report)
}

fn flags(strip: &Strip) -> Vec<&Plate> {
    strip
        .shown()
        .into_iter()
        .flat_map(|shown| &shown.plates)
        .filter(|plate| plate.of.is_a_flag())
        .collect()
}

/// The words of the card of `of`.
fn card(strip: &Strip, viewer: &Seat, of: Of) -> String {
    strip
        .card(of, viewer.signed(), None)
        .expect("it is there")
        .words
}

/// The document of the first picture in `doc/products/signature-layer.md`: 100 became 900.
#[test]
fn a_changed_price_has_a_flag_at_its_height_and_a_frame_round_it() {
    let (viewer, strip, _) = beside("21-");
    let [flag] = flags(&strip)[..] else {
        panic!("one place was changed: {:?}", flags(&strip));
    };
    assert_eq!((flag.shape, flag.tone), (Shape::LoudChange, Tone::Look));
    assert_eq!(flag.heading, "Not as signed");
    assert!(flag.under.contains("100"), "{}", flag.under);
    assert!(
        flag.sentence
            .starts_with("Not as signed. Page 1 is not what "),
        "{}",
        flag.sentence
    );
    let [frame] = flag.frames[..] else {
        panic!("one frame")
    };
    assert!(!frame.dashed);
    let [_, top, _, bottom] = round(frame.quad);
    let at = flag.top + flag.height / 2.0;
    assert!(
        (at - f32::midpoint(top, bottom)).abs() < flag.height,
        "{at}"
    );

    let words = card(&strip, &viewer, flag.of);
    assert!(words.contains("The document says:"), "{words}");
    assert!(words.contains("Signed was: “100”"), "{words}");
    assert!(words.contains("Now: “900”"), "{words}");
    // Both had signed 100, so no signature covers what is there now.
    assert!(words.contains("Changed after "), "{words}");
    assert!(!words.contains(" and before "), "{words}");

    let inside = f32::midpoint(frame.quad[0], frame.quad[2]);
    assert_eq!(
        strip.at((inside, f32::midpoint(top, bottom))),
        Some(flag.of),
        "a press on the place opens its card"
    );
}

#[test]
fn a_change_between_two_signatures_says_between_which() {
    let (viewer, strip, _) = beside("22-");
    let [flag] = flags(&strip)[..] else {
        panic!("one place was changed");
    };
    let words = card(&strip, &viewer, flag.of);
    assert!(
        words.contains("Changed after Anna Berg signed and before Jonas Vale signed."),
        "{words}"
    );
}

/// What nobody can see has a dashed frame, and the card says what is there.
#[test]
fn what_cannot_be_seen_is_dashed() {
    let (viewer, strip, _) = beside("39-");
    let [flag] = flags(&strip)[..] else {
        panic!("white words were added");
    };
    assert!(flag.dashed && flag.frames.iter().all(|frame| frame.dashed));
    let words = card(&strip, &viewer, flag.of);
    assert!(words.contains("Nothing is to be seen here."), "{words}");
}

/// A script and a title are on no page: they stand at the foot, a script loud and a title told, and the
/// two are told apart by their shape and by a word.
#[test]
fn what_is_on_no_page_stands_at_the_foot() {
    let mut seen = Vec::new();
    for name in ["25-", "38-"] {
        let (_, strip, _) = beside(name);
        let [flag] = flags(&strip)[..] else {
            panic!("{name}: one thing was changed");
        };
        assert_eq!((flag.frames.len(), flag.elsewhere), (0, None), "{name}");
        assert!(
            flag.under.starts_with("Not on the page: "),
            "{}",
            flag.under
        );
        assert!(flag.top > 600.0, "{name}: {}", flag.top);
        seen.push((flag.shape, flag.heading.clone()));
    }
    assert_eq!(
        seen,
        [
            (Shape::LoudChange, "Not as signed".to_owned()),
            (Shape::ToldChange, "For information".to_owned())
        ]
    );
}

/// ADR 11105: what the author allows is said where a person asks. One flag at the foot, and the field
/// framed while its card is up.
#[test]
fn a_field_filled_in_by_leave_is_quiet() {
    let (viewer, strip, _) = beside("44-");
    let [flag] = flags(&strip)[..] else {
        panic!("one field was filled in: {:?}", flags(&strip));
    };
    assert_eq!((flag.of, flag.shape), (Of::Quiet, Shape::QuietChange));
    assert_eq!(flag.frames, []);
    let calm = strip.over(None).strokes.len();
    assert_eq!(strip.over(Some(Of::Quiet)).strokes.len(), calm + 1);
    assert!(card(&strip, &viewer, Of::Quiet).contains("filled in"));
}

/// Two signatures and nothing else: a signature that was added has its plate and no flag beside it, and
/// *nothing was changed* is not said before every page was compared.
#[test]
fn nothing_changed_has_no_flag() {
    let (viewer, strip, report) = beside("20-");
    assert_eq!(flags(&strip), Vec::<&Plate>::new());
    let facts = viewer.facts(DOCUMENT).expect("it is open");
    let sentence = |report: &Report| {
        crate::message_line::about::compared(&facts, report)
            .expect("it is signed")
            .sentence
    };
    let before = crate::message_line::about::document(&facts)
        .into_iter()
        .next()
        .expect("it is signed")
        .sentence;
    assert_eq!(sentence(&Report::default()), before);
    assert!(
        sentence(&report).starts_with("You see what "),
        "{}",
        sentence(&report)
    );
}

/// While pages are still to be looked at a warning says *at least*, and that nobody vouches for a signer
/// is said beside it.
#[test]
fn the_line_says_what_is_known_and_who_is_not_confirmed() {
    let bytes = bytes("21-");
    let viewer = opened(&bytes);
    let facts = viewer.facts(DOCUMENT).expect("it is open");
    let [_, report] = reports(&bytes);
    let saying = crate::message_line::about::compared(&facts, &report).expect("it is signed");
    assert_eq!(saying.kind, crate::message_line::Kind::MayBeWrong);
    assert!(
        saying
            .sentence
            .ends_with(" signed. 1 place on page 1 is different. Who signed cannot be confirmed."),
        "{}",
        saying.sentence
    );
    assert!(saying.acts[0].is_some_and(|act| act.label == "Show What Was Signed"));
}

/// Where the signed bytes were altered nothing is marked, and the line stays the warning of the check.
#[test]
fn a_broken_signature_has_no_flag() {
    let (viewer, strip, report) = beside("40-");
    assert_eq!(flags(&strip), Vec::<&Plate>::new());
    let facts = viewer.facts(DOCUMENT).expect("it is open");
    let saying = crate::message_line::about::compared(&facts, &report).expect("it is signed");
    assert!(
        saying.sentence.starts_with("Do not rely on this"),
        "{}",
        saying.sentence
    );
    assert!(saying.longer.contains("Nobody can tell where."));
}

/// The page is another one now: the flag goes to the foot and names it, and a press brings the page back.
#[test]
fn a_change_on_another_page_is_at_the_foot() {
    let bytes = bytes("32-");
    let mut viewer = opened(&bytes);
    let [survey, report] = reports(&bytes);
    let mut strip = Strip::default();
    strip.follow(&mut viewer, DESK, Some(stands(&survey, 1)));
    assert_eq!(strip.take_news(), None, "more is to come");
    strip.follow(&mut viewer, DESK, Some(stands(&report, 2)));
    let news = strip.take_news().expect("it is told once");
    assert!(news.contains("Page 734 is not what "), "{news}");
    strip.follow(&mut viewer, DESK, Some(stands(&report, 2)));
    assert_eq!(strip.take_news(), None);

    let [flag] = flags(&strip)[..] else {
        panic!("one digit was changed");
    };
    assert_eq!(flag.elsewhere, Some(733));
    assert!(flag.under.ends_with(", on page 734"), "{}", flag.under);
    let of = flag.of;
    assert_eq!(strip.place(of), Some((Some(733), None)));
    viewer
        .handle(Command::GoTo(PageTarget::Index(733)))
        .into_iter()
        .for_each(drop);
    strip.follow(&mut viewer, DESK, Some(stands(&report, 2)));
    assert!(
        strip.place(of).is_some_and(|(_, quad)| quad.is_some()),
        "the same change, now in sight"
    );
}

/// ADR 11248: the view turned, the frame goes round with the page.
#[test]
fn a_frame_turns_with_the_view() {
    let (mut viewer, mut strip, report) = beside("21-");
    let shape = |strip: &Strip| {
        let [left, top, right, bottom] = round(flags(strip)[0].frames[0].quad);
        (right - left, bottom - top)
    };
    let (wide, high) = shape(&strip);
    assert!(wide > high, "three digits lie flat");
    viewer
        .handle(Command::RotateView(RotateView::Right))
        .into_iter()
        .for_each(drop);
    strip.follow(&mut viewer, DESK, Some(stands(&report, 1)));
    let (wide, high) = shape(&strip);
    assert!(high > wide, "and stand after a quarter turn");
}

/// While pages were put in and not saved a place of the file is on another page of the window, so there
/// is no flag, and one looks where they were and reads why.
#[test]
fn while_the_pages_are_others_the_strip_says_why_it_shows_none() {
    let (mut viewer, mut strip, report) = beside("21-");
    strip.follow(
        &mut viewer,
        DESK,
        Some(Compared {
            report: &report,
            came: 1,
            stands: false,
        }),
    );
    let [flag] = flags(&strip)[..] else {
        panic!("one that says why");
    };
    assert_eq!(flag.of, Of::Hidden);
    assert!(card(&strip, &viewer, Of::Hidden).contains("Save"));
}

/// Many changes on one page: gathered, no plate over another, no signature's plate gone, and each of them
/// in some card.
#[test]
fn many_changes_are_gathered_and_leave_the_signatures_their_plates() {
    let bytes = bytes("21-");
    let mut viewer = opened(&bytes);
    let [mut report, whole] = reports(&bytes);
    let change = whole
        .changes()
        .into_iter()
        .find(|change| change.page() == Some(0));
    let Some(pdf_difference::What::Place { place, .. }) = change.map(|change| change.what) else {
        panic!("a place");
    };
    let places = (0..40_u8)
        .map(|at| {
            let mut place = place.clone();
            place.area.min.y = 60.0 + 17.0 * f32::from(at);
            place.area.max.y = place.area.min.y + 10.0;
            place.was = vec![at.to_string()];
            pdf_difference::Found {
                place,
                differs_from: vec![0, 1],
                since: pdf_difference::Since::TheLast,
            }
        })
        .collect();
    report.seen(
        0,
        pdf_difference::Seen {
            places,
            ..pdf_difference::Seen::default()
        },
    );
    for height in [160_u32, 300, 800] {
        let mut strip = Strip::default();
        let room = Room {
            viewport: (1000, height),
            ..DESK
        };
        viewer
            .handle(Command::Resize {
                width: 1000,
                height,
                scale: 1.0,
            })
            .into_iter()
            .for_each(drop);
        strip.follow(&mut viewer, room, Some(stands(&report, 1)));
        let shown = strip.shown().expect("there is much to say");
        let mut free = 0.0;
        for plate in &shown.plates {
            assert!(plate.top >= free, "{height}: {:?}", plate.of);
            free = plate.top + plate.height;
        }
        let members: std::collections::BTreeSet<usize> = shown
            .plates
            .iter()
            .flat_map(|plate| plate.members.clone())
            .collect();
        assert_eq!(members.len(), 40, "{height}: each stands for some");
        if height == 800 {
            let signatures = shown.plates.iter().filter(|plate| !plate.of.is_a_flag());
            assert_eq!(signatures.count(), 2);
        }
        let of = shown
            .plates
            .iter()
            .map(|plate| plate.of)
            .find(|of| matches!(of, Of::Gathered(_)));
        let of = of.expect("forty have no room");
        let mut noting = Noting::default();
        noting.tell(strip.card(of, viewer.signed(), None).expect("it is there"));
        in_a_window::card_follows(&strip, &mut noting);
        assert!(noting.is_open());
    }
}

/// The places a person goes through from the first one, forwards or back, as many as `count`.
fn tour(viewer: &Seat, strip: &mut Strip, backward: bool, count: usize) -> Vec<Of> {
    let mut open = None;
    (0..count)
        .map_while(|_| {
            open = strip.next_change(viewer, open, backward);
            open
        })
        .collect()
}

/// Document 27: a font was exchanged, and six places of the one page show another digit.
#[test]
fn from_one_changed_place_to_the_next_and_round() {
    let (viewer, mut strip, _) = beside("27-");
    let there = tour(&viewer, &mut strip, false, 7);
    let tops: Vec<f32> = there
        .iter()
        .map(|of| round(strip.place(*of).expect("it is there").1.expect("in sight"))[1])
        .collect();
    assert!(tops[..6].is_sorted(), "from the top of the page: {tops:?}");
    assert_eq!(there[6], there[0], "after the last comes the first");
    let numbers: std::collections::BTreeSet<_> = there.iter().map(|of| format!("{of:?}")).collect();
    assert_eq!(numbers.len(), 6, "each of them once: {there:?}");

    // The card of the first is closed again: the way back goes from the place last gone to.
    let back = tour(&viewer, &mut strip, true, 6);
    assert_eq!(back[0], there[5], "before the first comes the last");
    assert!(back.iter().eq(there[..6].iter().rev()));
}

/// Document 44: a field was filled in by leave. Nobody is warned of it, and who asks is shown it.
#[test]
fn who_goes_through_the_changes_is_shown_the_quiet_ones_too() {
    let (viewer, mut strip, _) = beside("44-");
    assert_eq!(tour(&viewer, &mut strip, false, 2), [Of::Quiet, Of::Quiet]);
    assert!(card(&strip, &viewer, Of::Quiet).contains("IBAN"));
}

/// Document 20: both signed, and nothing was changed.
#[test]
fn there_is_no_next_change_where_nothing_was_changed() {
    let (viewer, mut strip, report) = beside("20-");
    assert_eq!(strip.next_change(&viewer, None, false), None);
    let facts = viewer.facts(DOCUMENT);
    let says = |compared| super::super::card::no_change(facts.as_ref(), compared);
    assert_eq!(
        says(Some(stands(&report, 1))),
        "No place was changed after signing."
    );
    assert_eq!(
        super::super::card::no_change(None, None),
        "Whether this document is signed is still being found out. Ask again in a moment."
    );
}

/// Document 21: 100 became 900 after both had signed. The page is seen as it was signed while the key is
/// held: under the frame of an earlier version, with nothing of today drawn over it, and in the strip's
/// company, for a page that moved could not be compared with itself.
#[test]
fn a_page_is_seen_as_it_was_signed_while_the_key_is_held() {
    let (mut viewer, mut strip, report) = beside("21-");
    let before = strip.shown().cloned();
    let page = viewer.shown_at(viewer_core::PlaceInTheFile::Page(0));
    let asked = strip.asks_to_look(&viewer, None, Hold::Begun);
    let Look::AsSigned(signature) = asked else {
        panic!("somebody signed another version: {asked:?}");
    };
    viewer
        .handle(Command::AsSigned(Some(signature)))
        .into_iter()
        .for_each(drop);
    strip.follow(&mut viewer, DESK, Some(stands(&report, 1)));
    assert_eq!(strip.shown(), before.as_ref());
    assert_eq!(viewer.shown_at(viewer_core::PlaceInTheFile::Page(0)), page);
    let over = strip.over(None);
    assert_eq!(over.strokes.len(), 1, "the frame of an earlier version");
    assert_eq!(over.strokes[0].colour, super::super::VERSION_COLOUR);

    assert_eq!(
        strip.asks_to_look(&viewer, None, Hold::Begun),
        Look::Not,
        "a held key repeats itself"
    );
    assert_eq!(strip.asks_to_look(&viewer, None, Hold::LetGo), Look::AsItIs);
    viewer
        .handle(Command::AsSigned(None))
        .into_iter()
        .for_each(drop);
    strip.follow(&mut viewer, DESK, Some(stands(&report, 1)));
    assert!(strip.over(None).strokes.len() > 1, "today's frames again");
    assert_eq!(strip.asks_to_look(&viewer, None, Hold::LetGo), Look::Not);

    // The command stays until it is chosen again, and no key let go ends it.
    let turned = strip.asks_to_look(&viewer, None, Hold::Turned);
    assert_eq!(turned, asked);
    viewer
        .handle(Command::AsSigned(Some(signature)))
        .into_iter()
        .for_each(drop);
    assert_eq!(strip.asks_to_look(&viewer, None, Hold::LetGo), Look::Not);
    assert_eq!(
        strip.asks_to_look(&viewer, None, Hold::Turned),
        Look::AsItIs
    );
}

/// Document 22: the price was changed between the two signatures, so the second one's version is today's
/// and it is the first one's that shows another.
#[test]
fn the_version_that_is_shown_is_one_that_differs() {
    let (viewer, mut strip, _) = beside("22-");
    let asked = strip.asks_to_look(&viewer, None, Hold::Begun);
    let Look::AsSigned(signature) = asked else {
        panic!("the first one signed another version: {asked:?}");
    };
    let facts = viewer.facts(DOCUMENT);
    assert_eq!(
        super::super::what_is_seen(facts.as_ref(), signature, Hold::Begun),
        "This is what Anna Berg signed. Let go of V to see the document as it is."
    );
}
