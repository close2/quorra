//! What [`super`] keeps of the pictures drawn, and how many drawings that leaves to do.

use pdf_archive::Target;

use super::super::pictures::tests::busy;
use super::*;
use crate::ArchivePlan;
use crate::decisions::{Decisions, Spent};

/// A page of US Letter.
const LETTER: Size = Size {
    width: 612.0,
    height: 792.0,
};

/// What is asked for of the pages at `pages`, each of `size`.
fn asked(pages: impl IntoIterator<Item = usize>, size: Size) -> Vec<Asked<'static>> {
    pages
        .into_iter()
        .map(|page| Asked {
            key: Key {
                page,
                ..Key::default()
            },
            size,
            list: Box::new(move || DisplayList::new(size)),
        })
        .collect()
}

/// A dense page in place of its drawing: a third of an octet to the pixel and an eighth of a
/// megabyte whatever the resolution, so that it shrinks more slowly than its pixels, as a drawing
/// does. A page of Letter at full resolution comes to 2.9 MB.
#[expect(
    clippy::unnecessary_wraps,
    reason = "it stands where a drawing may fail"
)]
fn dense(list: &DisplayList, resolution: Resolution) -> Result<Picture, Because> {
    Ok(Picture {
        resolution,
        width: 0,
        height: 0,
        parts: Vec::new(),
        bytes: (pixels_at(list.page_size, resolution) / 3).saturating_add(1 << 17),
    })
}

/// A store under `bytes`.
fn under(bytes: u64) -> Pictures {
    Pictures {
        bounds: Bounds {
            bytes,
            ..Bounds::DOCUMENT
        },
        ..Pictures::default()
    }
}

#[test]
fn six_hundred_dense_pages_are_drawn_twice_however_often_they_are_decided() {
    let store = Pictures::default();
    let decide = |pages: &[Asked<'_>]| {
        let before = store.drawings();
        let drawn = store.within(pages, dense).expect("they are lowered to fit");
        assert!(drawn.iter().map(|one| one.bytes).sum::<u64>() <= MOST_BYTES);
        assert!(store.held.borrow().together <= MOST_BYTES);
        let resolutions: Vec<Resolution> = drawn.iter().map(|one| one.resolution).collect();
        (resolutions, store.drawings() - before)
    };
    // Once at full resolution, which says how large they are, and once at what fits.
    let (first, drawings) = decide(&asked(0..600, LETTER));
    assert_eq!(drawings, 1_200);
    assert!(first[0].dots_per_inch() < 300);
    // Every further decision of the same pages reads that off, in every pass of the conversion.
    for _ in 0..95 {
        assert_eq!(decide(&asked(0..600, LETTER)), (first.clone(), 0));
    }
    // One page more is that page twice, and one page fewer is nothing new.
    assert_eq!(decide(&asked(0..601, LETTER)).1, 2);
    assert_eq!(decide(&asked(1..600, LETTER)).1, 0);
}

#[test]
fn a_resolution_depends_on_the_pages_and_not_on_what_was_asked_before() {
    let before = Pictures::default();
    before
        .within(&asked(0..900, LETTER), dense)
        .expect("they are lowered to fit");
    let resolutions = |store: &Pictures| -> Vec<Resolution> {
        store
            .within(&asked(0..400, LETTER), dense)
            .expect("they are lowered to fit")
            .iter()
            .map(|one| one.resolution)
            .collect()
    };
    assert_eq!(resolutions(&before), resolutions(&Pictures::default()));
}

#[test]
fn a_page_is_drawn_again_only_where_a_font_it_shows_was_redrawn() {
    let (shown, other) = (ObjectId::new(7, 0), ObjectId::new(8, 0));
    let source = Pictures::default();
    let page = |store: &Pictures| {
        let mut asked = asked([0], LETTER);
        asked[0].key.redrawn = store.redrawn_among(Some(&BTreeSet::from([shown])));
        store.within(&asked, dense).expect("it is drawn");
        store.drawings()
    };
    assert_eq!(page(&source), 1);
    let trial =
        |fonts: &[ObjectId]| source.for_a_pass(Some(fonts.iter().copied().collect()), false);
    assert_eq!(page(&trial(&[other])), 1, "no font of the page's changed");
    assert_eq!(page(&trial(&[shown, other])), 2);
    assert_eq!(page(&trial(&[shown])), 2, "its font is redrawn one way");
    assert_eq!(page(&source.for_a_pass(None, false)), 2);
    // Where not every font a page shows is known, all that were redrawn count.
    assert_eq!(
        trial(&[shown, other]).redrawn_among(None),
        BTreeSet::from([shown, other])
    );
}

#[test]
fn the_pictures_asked_for_longest_ago_go_first_and_the_present_ones_never() {
    let store = Pictures::default();
    // Some 170 pages at full resolution are all the store holds.
    let first = store.within(&asked(0..100, LETTER), dense);
    let second = store.within(&asked(100..200, LETTER), dense);
    assert!(first.is_ok() && second.is_ok());
    assert_eq!(store.drawings(), 200);
    let held = |page: usize| {
        store
            .held
            .borrow()
            .pictures
            .keys()
            .any(|(key, _)| key.page == page)
    };
    assert!((100..200).all(held));
    assert!(!(0..100).all(held));
    assert!(store.held.borrow().together <= MOST_BYTES);
    // What was given up and is asked for again is drawn again, and nothing else is.
    let gone = (0..100).filter(|&page| !held(page)).count();
    store
        .within(&asked(0..100, LETTER), dense)
        .expect("they fit");
    assert_eq!(store.drawings(), 200 + gone);
}

#[test]
fn a_later_pass_has_half_of_what_the_file_leaves() {
    let store = Pictures::default();
    let whole = store.bounds;
    assert_eq!(store.beside(&[]).bounds.bytes, whole.bytes / 2);
    assert_eq!(store.for_a_pass(None, true).bounds.bytes, whole.bytes / 2);
    let bounds = Bounds::DOCUMENT;
    assert_eq!(bounds.halved().pixels, bounds.pixels / 2);
    // A later pass draws into the same count.
    store
        .beside(&[])
        .within(&asked([0], LETTER), dense)
        .expect("it is drawn");
    assert_eq!(store.drawings(), 1);
}

#[test]
fn the_highest_four_digits_of_a_number_of_pixels_are_kept() {
    assert_eq!(rounded(0b1011_0111_0101), 0b1011_0000_0000);
    assert_eq!(rounded(15), 15);
    assert_eq!(rounded(0), 0);
}

#[test]
fn a_document_past_its_bytes_is_drawn_again_at_less() {
    let size = Size::new(100.0, 100.0);
    let pages = || {
        let mut pages = asked([0, 1], size);
        for page in &mut pages {
            page.list = Box::new(|| busy(100.0));
        }
        pages
    };
    let full = Pictures::default().of(&pages()).expect("nothing bounds it");
    let bytes: u64 = full.iter().map(|picture| picture.bytes).sum();
    let less = under(bytes / 3).of(&pages()).expect("it is drawn");
    assert_eq!(less.len(), 2);
    assert!(less.iter().map(|picture| picture.bytes).sum::<u64>() <= bytes / 3);
    for (full, less) in full.iter().zip(&less) {
        assert_eq!(full.resolution, Resolution::full());
        assert!((20..300).contains(&less.resolution.dots_per_inch()));
    }
    // Bytes nothing fits in are said to be too few rather than asked for without end.
    assert!(under(1).of(&pages()).is_err());
}

#[test]
fn a_page_drawn_as_it_is_read_is_not_drawn_again() {
    let store = Pictures::default();
    let pages = asked([0], Size::new(50.0, 50.0));
    let mut waiting = store.reading();
    assert!(!waiting.with(pages[0].key.clone(), Resolution::full(), busy(50.0)));
    store.draw(&mut waiting).expect("it is drawn");
    assert!(store.known_at_full(&pages[0].key, &mut waiting));
    assert!(store.of(&pages).is_ok());
    assert_eq!(store.drawings(), 1);
}

/// `at-least-a-scan` to PDF/A-2b, as an operator asks for it.
fn a_plan() -> ArchivePlan {
    let target = Target::Two(pdf_archive::Level::B);
    let text = crate::profiles::named("at-least-a-scan")
        .expect("a shipped profile")
        .text;
    let config = crate::Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target,
        authorised: config.everywhere(),
        profile: None,
        press: None,
        substitute_fonts: true,
        supplied_fonts: BTreeMap::new(),
        cjk_pack: None,
        lgc_pack: None,
        envelope: None,
        departures: Vec::new(),
        claim_conformance: false,
        forms: crate::FormAnswers::default(),
        derivations: config.derivations(target),
        supplies: config.supplies(target),
        preservations: config.preservations(target),
        annotation_flags: config.annotation_flags,
        stopped: config.stopped(target),
        resolutions: config.resolutions(target),
        tool_outputs: pdf_transform::tool::ToolOutputs::new(),
        external_data: BTreeMap::new(),
        clock: crate::Clock::System,
        source_modified: None,
    }
}

#[test]
fn a_pass_over_the_document_draws_into_the_store_of_the_whole_conversion() {
    // ADR 10059: a document is tried many times, and its pages are drawn once. The store alone does
    // not say so: what holds it is that a pass uses the one it is handed.
    let document = crate::counted::file_of(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << >> >>"
            .to_vec(),
        crate::counted::stream_of("", b"0 0 50 50 re f 1 2 Frobnicate"),
    ]);
    let (plan, store) = (a_plan(), Pictures::default());
    let (budget, spent) = (pdf_transform::Budget::default(), Spent::default());
    for _ in 0..2 {
        let run = crate::Run {
            plan: &plan,
            at: 0,
            documents: std::slice::from_ref(&document),
            budget: &budget,
            decisions: Decisions::over(&spent).for_a_trial(),
            pictures: &store,
            redrawn: None,
            pictured: None,
        };
        let sinks = pdf_transform::MemorySinks::new();
        let mut report = crate::Report::default();
        let conversion = crate::run_every_step(run, &sinks, &mut report, crate::Pass::Source)
            .expect("nothing refuses it");
        assert_eq!(report.outputs.len(), 1, "{}", conversion.render());
        assert_eq!(conversion.photographed.len(), 1);
        assert_eq!(store.drawings(), 1);
    }
}

/// Two pages that `at-least-a-scan` keeps as pictures: the first for an operator no standard defines,
/// the second for marks it blends in four components, which are asked about beside the first's.
fn two_pages_pictured_in_turn() -> pdf_syntax::Document {
    let page = |contents: usize, entries: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents {contents} 0 R {entries} >>"
        )
        .into_bytes()
    };
    crate::counted::file_of(&[
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [8 0 R] >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        page(5, "/Resources << >>"),
        page(
            6,
            "/Group << /S /Transparency /CS /DeviceCMYK >> /Resources << /ExtGState << /G0 7 0 R >> >>",
        ),
        crate::counted::stream_of("", b"0 0 50 50 re f 1 2 Frobnicate"),
        crate::counted::stream_of("", b"/G0 gs 0 0 0 1 k 0 0 50 50 re f"),
        b"<< /Type /ExtGState /OP true /op true /OPM 1 >>".to_vec(),
        b"<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB) \
          /DestOutputProfile 9 0 R >>"
            .to_vec(),
        crate::counted::stream_of(
            "/N 3",
            include_bytes!("../../../../../data/icc/sRGB2014.icc"),
        ),
    ])
}

/// The document is decided a bounded number of times (ADR 9983). Where that ends before a row was
/// given its picture, the refusal says so, and not that no picture answers it (ADR 10288).
#[test]
fn a_picture_the_count_of_decisions_leaves_unasked_is_said_to_be_unasked() {
    let document = two_pages_pictured_in_turn();
    let (plan, store) = (a_plan(), Pictures::default());
    let budget = pdf_transform::Budget::default();
    for spent_before in [false, true] {
        let spent = Spent::default();
        let decisions = Decisions::over(&spent);
        while spent_before && decisions.allow(1) {
            decisions.take();
        }
        let run = crate::Run {
            plan: &plan,
            at: 0,
            documents: std::slice::from_ref(&document),
            budget: &budget,
            decisions,
            pictures: &store,
            redrawn: None,
            pictured: None,
        };
        let sinks = pdf_transform::MemorySinks::new();
        let mut report = crate::Report::default();
        let conversion = crate::run_every_step(run, &sinks, &mut report, crate::Pass::Source)
            .expect("nothing refuses it");
        assert_eq!(
            report.outputs.is_empty(),
            spent_before,
            "{}",
            conversion.render()
        );
        let unasked = |text: &str| text.contains("its pages were not asked for as pictures");
        assert_eq!(
            unasked(&conversion.render()),
            spent_before,
            "{}",
            conversion.render()
        );
        assert_eq!(
            report.refused.iter().any(|one| unasked(&one.detail)),
            spent_before
        );
    }
}
