//! What the strip holds beside made files, held to what the generator says each file is
//! (`crates/viewer-core/tests/fixtures/signature_marks/README.md`) and to ADRs 11102, 11106 and 11107.

use viewer_core::{Command, DocumentId, PageTarget, TrustPolicy};
use viewer_seat::Seat;

use super::{NARROW, Of, Over, Plate, Room, Shape, Shown, Strip, Tone, WIDE, in_a_window};
use crate::noting::Noting;

const DOCUMENT: DocumentId = DocumentId(1);
/// 2026-12-31 12:00 UTC, after the files were made.
const NOON: i64 = 1_798_718_400;

macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../viewer-core/tests/fixtures/signature_marks/",
            $name
        ))
        .as_slice()
    };
}

/// A window of this many logical pixels, one device pixel each.
const fn room(width: u32, height: u32) -> Room {
    Room {
        viewport: (width, height),
        scale: 1.0,
        presents: false,
    }
}

/// `bytes` open and reported on, its signers' root trusted where `trusted`.
fn opened(bytes: &[u8], trusted: bool, room: Room) -> Seat {
    let mut viewer = Seat::here(room.viewport.0, room.viewport.1, room.scale);
    let mut send = |command| viewer.handle(command).into_iter().for_each(drop);
    send(Command::Open {
        id: DOCUMENT,
        bytes: bytes.to_vec().into(),
        password: None,
        fragment: None,
    });
    if trusted {
        send(Command::Trust(TrustPolicy {
            anchors: pdf_signature::trust::Supply::of(
                vec![("root.cer".to_owned(), file!("root.cer").to_vec())],
                "the made files".to_owned(),
                pdf_signature::x509::Instant::from_unix_seconds(NOON),
            ),
            acceptance: pdf_signature::verdict::Acceptance::UnknownRevocationAccepted,
            lists: pdf_signature::trusted_list::Lists::none(),
            suites: pdf_signature::verdict::SuiteConstraint::default(),
        }));
    }
    send(Command::Report);
    viewer
}

/// The strip beside `bytes`.
fn beside(bytes: &[u8], trusted: bool, room: Room) -> (Seat, Strip) {
    let mut viewer = opened(bytes, trusted, room);
    let mut strip = Strip::default();
    strip.follow(&mut viewer, room, None);
    (viewer, strip)
}

fn shown(strip: &Strip) -> &Shown {
    strip.shown().expect("there is something to speak of")
}

fn plates(strip: &Strip) -> [&Plate; 2] {
    let plates: Vec<&Plate> = shown(strip).plates.iter().collect();
    plates.try_into().expect("two plates")
}

const DESK: Room = room(1000, 800);

/// A document that is shown as somebody signed it has a frame round its page, inside the page's edge, also
/// with the layer turned off; the document as it is has none.
#[test]
fn an_earlier_version_has_a_frame_round_its_page() {
    let (mut viewer, mut strip) = beside(file!("signed-then-changed.pdf"), true, DESK);
    let frame = |strip: &Strip| {
        let over = strip.over(None);
        let stroke = over
            .strokes
            .iter()
            .find(|stroke| stroke.colour == super::VERSION_COLOUR)?;
        Some((stroke.points.clone(), stroke.width))
    };
    assert_eq!(frame(&strip), None);
    let earlier = Command::OpenSignedRevision {
        id: DocumentId(9),
        of: DOCUMENT,
        signature: 0,
    };
    viewer.handle(earlier).into_iter().for_each(drop);
    strip.turn();
    strip.follow(&mut viewer, DESK, None);
    let page = viewer.shown_at(viewer_core::PlaceInTheFile::Page(0));
    let [left, top, right, _, _, bottom, _, _] = page.expect("on the screen");
    let corners = [
        (left + 2.0, top + 2.0),
        (right - 2.0, top + 2.0),
        (right - 2.0, bottom - 2.0),
        (left + 2.0, bottom - 2.0),
    ];
    assert_eq!(frame(&strip), Some((corners.to_vec(), 4.0)));
    strip.follow(
        &mut viewer,
        Room {
            presents: true,
            ..DESK
        },
        None,
    );
    assert_eq!(frame(&strip), None, "nothing lies over what is presented");
}

#[test]
fn a_document_with_nothing_signed_has_no_strip() {
    for bytes in [file!("speaks-of-signing.pdf"), file!("an-empty-field.pdf")] {
        let (_, strip) = beside(bytes, false, DESK);
        assert_eq!(strip.shown(), None);
        assert_eq!(strip.width(), 0);
        assert_eq!(strip.over(None), Over::default());
    }
}

#[test]
fn the_real_one_has_its_name_and_the_drawn_one_says_what_it_is() {
    let (_, strip) = beside(file!("one-signed-one-drawn.pdf"), true, DESK);
    let [real, drawn] = plates(&strip);
    assert_eq!(
        (real.of, real.shape, real.tone),
        (Of::Signature(0), Shape::Tick, Tone::Good)
    );
    assert_eq!(
        (real.heading.as_str(), real.under.as_str()),
        ("Anna Berg", "Signed")
    );
    assert!(!real.dashed);
    assert!(
        real.sentence.starts_with("Signed by Anna Berg"),
        "{}",
        real.sentence
    );
    assert!(real.sentence.ends_with("On page 1."), "{}", real.sentence);
    assert_eq!(
        (drawn.of, drawn.shape, drawn.tone),
        (Of::LooksSigned(0), Shape::Drawn, Tone::Look)
    );
    assert_eq!(drawn.heading, "No signature here");
    assert!(drawn.dashed);
    assert_eq!(
        drawn.sentence,
        "The frame with “Jonas Vale” on page 1 is part of the page and no signature."
    );
    // The box lies above the drawn one on the page, and so does its plate.
    assert!(real.top + real.height < drawn.top);
}

/// Nobody vouches for Anna Berg here, so no plate says she signed.
#[test]
fn a_signer_nobody_vouches_for_has_no_tick() {
    let (_, strip) = beside(file!("one-signed-one-drawn.pdf"), false, DESK);
    let [real, _] = plates(&strip);
    assert_eq!((real.shape, real.tone), (Shape::Unknown, Tone::Look));
    assert_eq!(real.under, "Signer not confirmed");
}

#[test]
fn a_drawn_one_alone_is_quiet() {
    let (_, strip) = beside(file!("drawn-only.pdf"), false, DESK);
    let [only] = shown(&strip).plates.as_slice() else {
        panic!("one plate");
    };
    assert_eq!(only.tone, Tone::Quiet);
}

/// The strip is part of the window and takes its width from the page, so the width that decides is both
/// together: a strip that came does not make itself narrow, nor one that shrank make itself wide.
#[test]
fn the_width_does_not_flutter() {
    let bytes = file!("one-signed-one-drawn.pdf");
    let mut viewer = opened(bytes, true, DESK);
    let mut strip = Strip::default();
    strip.follow(&mut viewer, room(920, 800), None);
    assert_eq!((shown(&strip).width, shown(&strip).wide), (WIDE, true));
    strip.follow(&mut viewer, room(920 - 176, 800), None);
    assert!(
        shown(&strip).wide,
        "the same window, now with the strip in it"
    );
    strip.follow(&mut viewer, room(600, 800), None);
    assert_eq!((shown(&strip).width, shown(&strip).wide), (NARROW, false));
    assert_eq!(strip.width(), 44);
}

/// ADR 11106, point 1: the leader runs from the frame round the box to the page's edge, as thick at every
/// magnification.
#[test]
fn a_leader_ties_the_frame_to_the_strip() {
    let (mut viewer, mut strip) = beside(file!("one-signed-one-drawn.pdf"), true, DESK);
    let over = strip.over(None);
    assert_eq!(over.strokes.len(), 4, "two frames and two leaders");
    assert_eq!(over.shade, None);
    let widths: Vec<f32> = over.strokes.iter().map(|stroke| stroke.width).collect();
    let [real, _] = plates(&strip);
    let frame = super::layout::round(real.frames.first().expect("its page is shown").quad);
    let leader = over.strokes.get(1).expect("counted");
    assert_eq!(leader.points.first().map(|at| at.0), Some(frame[2]));
    assert_eq!(leader.points.last().map(|at| at.0), Some(1000.0));
    assert!(!over.strokes[0].dashed && over.strokes[2].dashed);

    viewer
        .handle(Command::Zoom {
            zoom: viewer_core::Zoom::In,
            at: None,
        })
        .into_iter()
        .for_each(drop);
    strip.follow(&mut viewer, DESK, None);
    let nearer: Vec<f32> = strip
        .over(None)
        .strokes
        .iter()
        .map(|stroke| stroke.width)
        .collect();
    assert!(
        nearer
            .iter()
            .zip(&widths)
            .all(|(now, then)| (now - then).abs() < f32::EPSILON)
    );
}

/// ADR 11106, point 2: a click on the box opens its card and the page is dark but for it; a click beside
/// takes both away.
#[test]
fn a_click_on_the_box_opens_its_card() {
    let (viewer, strip) = beside(file!("one-signed-one-drawn.pdf"), true, DESK);
    let mut noting = Noting::default();
    let [real, drawn] = plates(&strip);
    let middle = |plate: &Plate| {
        let [left, top, right, bottom] =
            super::layout::round(plate.frames.first().expect("shown").quad);
        (f32::midpoint(left, right), f32::midpoint(top, bottom))
    };
    let at = middle(real);
    assert_eq!(in_a_window::clicked(&strip, &mut noting, &viewer, at), at);
    assert_eq!(noting.told(), Some(Of::Signature(0)));
    let mut preferences = crate::Preferences::default();
    let card = noting.shown(&viewer, &preferences).expect("a card is up");
    assert_eq!(card.name, "Anna Berg");
    assert!(
        card.words.starts_with("Signed by Anna Berg, dated "),
        "{}",
        card.words
    );
    assert!(
        card.words.contains("was drawn by the document"),
        "{}",
        card.words
    );
    assert_eq!(card.buttons.len(), 2);
    let shade = strip.over(noting.told()).shade.expect("the page is dark");
    assert_eq!(shade.1, real.frames.first().map(|frame| frame.quad));

    let came = noting.press(&viewer, &mut preferences, crate::noting::Button::ShowSigned);
    assert_eq!(came.show_signed, Some(0));
    assert!(!noting.is_open());

    in_a_window::clicked(&strip, &mut noting, &viewer, middle(drawn));
    let card = noting.shown(&viewer, &preferences).expect("a card is up");
    assert_eq!(card.name, "No signature here");
    assert!(
        card.words.starts_with("This is part of the page."),
        "{}",
        card.words
    );
    assert_eq!(
        card.buttons.len(),
        1,
        "nothing was signed that could be shown"
    );
    noting.pressed_beside(&viewer, &mut preferences, Some((1.0, 1.0)));
    assert!(!noting.is_open());
    assert_eq!(
        in_a_window::clicked(&strip, &mut noting, &viewer, (1.0, 1.0)),
        (1.0, 1.0)
    );
    assert!(!noting.is_open(), "nothing is there");
}

/// What is on another page stands at the foot and says which, and its card goes with its place.
#[test]
fn another_page_leaves_the_plates_at_the_foot() {
    let (mut viewer, mut strip) = beside(file!("one-signed-one-drawn.pdf"), true, DESK);
    let mut noting = Noting::default();
    noting.tell(
        strip
            .card(Of::Signature(0), viewer.signed(), None)
            .expect("it is there"),
    );
    viewer
        .handle(Command::GoTo(PageTarget::Index(2)))
        .into_iter()
        .for_each(drop);
    strip.follow(&mut viewer, DESK, None);
    for plate in plates(&strip) {
        assert_eq!((plate.frames.len(), plate.elsewhere), (0, Some(0)));
        assert!(plate.under.ends_with(", on page 1"), "{}", plate.under);
        assert!(plate.top > 400.0);
    }
    assert_eq!(strip.over(None).strokes, []);
    in_a_window::card_follows(&strip, &mut noting);
    assert!(!noting.is_open());
}

#[test]
fn a_signature_without_a_box_says_so() {
    let (viewer, strip) = beside(
        include_bytes!("../../../pdf-signature/tests/fixtures/signed/self-made.pdf"),
        false,
        DESK,
    );
    let [only] = shown(&strip).plates.as_slice() else {
        panic!("one plate");
    };
    assert!(
        only.under.ends_with("; no place on the page"),
        "{}",
        only.under
    );
    let card = strip
        .card(only.of, viewer.signed(), None)
        .expect("it is there");
    assert!(
        card.words.contains("no place on any page"),
        "{}",
        card.words
    );
}

/// More marks than a low window has room for: no plate over another, none outside, the rest one press
/// away, and every one of them reached.
#[test]
fn plates_never_lie_over_one_another() {
    let mut said = Vec::new();
    for at in 0..12_u8 {
        let y = 100.0 + f32::from(at);
        said.push(super::Said {
            of: Of::Signature(usize::from(at)),
            shape: Shape::Tick,
            tone: Tone::Good,
            heading: String::new(),
            under: String::new(),
            sentence: String::new(),
            page: Some(0),
            quad: Some([10.0, y, 60.0, y, 60.0, y + 10.0, 10.0, y + 10.0]),
            looks: None,
            frames: Vec::new(),
            dashed: false,
            members: Vec::new(),
            grade: None,
            pressed: true,
        });
    }
    for height in [120_u32, 260, 400, 900] {
        let mut seen = std::collections::BTreeSet::new();
        let mut passed = 0;
        for _ in 0..12 {
            let shown = super::layout::laid_out(
                &said,
                &super::flags::Here::default(),
                room(1000, height),
                0,
                &mut passed,
            );
            let mut free = 0.0;
            for plate in &shown.plates {
                assert!(plate.top >= free, "{height}: {shown:?}");
                free = plate.top + plate.height;
                if let Of::Signature(at) = plate.of {
                    seen.insert(at);
                }
            }
            #[expect(clippy::cast_precision_loss, reason = "a small window")]
            let end = height as f32;
            assert!(free <= end, "{height}: {free}");
            passed += 1;
        }
        assert_eq!(seen.len(), 12, "{height}");
    }
}

/// ADR 11102, point 4: it is on as delivered, and off there is no strip, no frame and no click.
#[test]
fn turned_off_nothing_of_it_is_there() {
    let (mut viewer, mut strip) = beside(file!("one-signed-one-drawn.pdf"), true, DESK);
    assert!(strip.is_on());
    let frame = plates(&strip)[0].frames.first().expect("shown").quad;
    let inside = (frame[0] + 5.0, frame[1] + 5.0);
    assert_eq!(strip.at(inside), Some(Of::Signature(0)));
    assert_eq!(in_a_window::turned(&mut strip), super::TURNED_OFF);
    strip.follow(&mut viewer, DESK, None);
    assert_eq!((strip.shown(), strip.at(inside)), (None, None));
    assert_eq!(in_a_window::turned(&mut strip), super::TURNED_ON);
    strip.follow(&mut viewer, DESK, None);
    assert!(strip.shown().is_some());
    strip.follow(
        &mut viewer,
        Room {
            presents: true,
            ..DESK
        },
        None,
    );
    assert_eq!(
        strip.shown(),
        None,
        "full screen has nothing beside the page"
    );
}

/// ADR 11107, point 5: it answers for every document, one without a signature and one still being checked
/// too.
#[test]
fn is_this_signed_always_has_an_answer() {
    let answer = |bytes: &[u8], trusted| {
        let (viewer, strip) = beside(bytes, trusted, DESK);
        let facts = viewer.facts(DOCUMENT).expect("it is open");
        in_a_window::asked(&strip, &facts, None).words
    };
    let nobody = answer(file!("speaks-of-signing.pdf"), false);
    assert!(
        nobody.starts_with("No. This file holds no digital signature."),
        "{nobody}"
    );
    assert!(nobody.contains("a signature written by hand"), "{nobody}");
    let drawn = answer(file!("drawn-only.pdf"), false);
    assert!(
        drawn.contains("The frame with “Jonas Vale” on page 1 is part of the page"),
        "{drawn}"
    );
    let both = answer(file!("one-signed-one-drawn.pdf"), true);
    assert!(both.starts_with("Signed by Anna Berg."), "{both}");
    assert!(both.contains("“Jonas Vale”"), "{both}");

    let mut viewer = Seat::here(100, 100, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: file!("drawn-only.pdf").to_vec().into(),
            password: None,
            fragment: None,
        })
        .into_iter()
        .for_each(drop);
    let facts = viewer.facts(DOCUMENT).expect("it is open");
    let early = in_a_window::asked(&Strip::default(), &facts, None).words;
    assert!(early.contains("still being found out"), "{early}");
}

/// WCAG 2.2, success criterion 1.4.11: a mark stands out from its ground by three to one. The grounds are
/// white paper and the windows' own light and dark ones.
#[test]
fn every_mark_stands_out_from_its_ground() {
    /// Relative luminance as WCAG 2.2 defines it, from sRGB.
    fn luminance([r, g, b]: [u8; 3]) -> f64 {
        let part = |value: u8| {
            let value = f64::from(value) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b)
    }
    let contrast = |one, other| {
        let (one, other) = (luminance(one), luminance(other));
        (f64::max(one, other) + 0.05) / (f64::min(one, other) + 0.05)
    };
    for tone in [Tone::Good, Tone::Look, Tone::Bad, Tone::Quiet] {
        for (ground, dark) in [
            ([255; 3], false),
            ([0xeb; 3], false),
            ([0x35; 3], true),
            ([0x1e; 3], true),
        ] {
            let contrast = contrast(tone.colour(dark), ground);
            assert!(contrast >= 3.0, "{tone:?} on {ground:?}: {contrast:.2}");
        }
    }
}

/// Whoever signs types Table 255's `/Name`: where the certificate states another name, the card says both,
/// and has the certificate's at its head (ADR 11466). Where they agree there is nothing to say.
#[test]
fn a_typed_name_that_is_not_the_certificates_is_told_on_the_card() {
    let card = |bytes: &[u8]| {
        let viewer = opened(bytes, false, room(1200, 800));
        let signed = viewer
            .facts(DOCUMENT)
            .and_then(|facts| facts.signatures)
            .expect("the report was made");
        super::card::of_a_signature(&signed[0], None, None)
    };
    let other = card(include_bytes!(
        "../../../pdf-signature/tests/fixtures/signed/11-name-entry-says-another-person.pdf"
    ));
    assert!(!other.who.contains("Director"), "{}", other.who);
    assert!(
        other.words.contains(
            "The document says: the signer is “The Director, Example Test Company”. That name was typed by \
             whoever signed; the certificate has another."
        ),
        "{}",
        other.words
    );
    let same = card(include_bytes!(
        "../../../pdf-signature/tests/fixtures/signed/01-three-valid.pdf"
    ));
    assert!(!same.words.contains("typed"), "{}", same.words);
}
