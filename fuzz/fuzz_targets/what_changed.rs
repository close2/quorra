//! Fuzzes the finding of what was changed after a signature (ADR 11103): the objects followed to
//! their pages, the marks, the words and the drawn pictures held against each other, and what no page
//! shows.
//!
//! The signature is not asked whether it holds, because no mutated file's does: the version it
//! states is cut out and compared all the same, which is the work a hostile file with an honest
//! signature would ask for. `Baselines::of`, which does ask, is run beside it.
//!
//! Properties: no panic, no unbounded loop; a page held against itself has no place that differs and
//! no picture stored again; every place has numbers for corners.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_difference::{Baselines, Budget, Changed, Page, Plan, look};
use pdf_model::Pages;
use pdf_signature::revision::Comparison;
use pdf_signature::signature;
use pdf_syntax::{Document, Limits};

/// What one question may cost here: enough for every seed, and few enough that a run is short.
const STEPS: u64 = 1 << 18;
/// What the looks at two versions may cost together: one A4 page drawn four times. A drawn dot is a step,
/// and under the sanitiser it takes a hundred times as long as without.
const TO_DRAW: u64 = 9 << 20;
/// The same for a page against itself, which is drawn where it is small.
const ITSELF: u64 = 1 << 20;
const MOST_SIGNATURES: usize = 3;
const MOST_PAGES: usize = 2;

fn corners_are_numbers(page: &Page) {
    let places = page.places.iter().map(|place| place.area);
    for area in places.chain(page.stored_again.iter().copied()) {
        let (min, max) = (area.min, area.max);
        assert!(
            [min.x, min.y, max.x, max.y]
                .iter()
                .all(|corner| corner.is_finite()),
            "a place nobody can draw: {area:?}"
        );
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(document) = Document::open_with_limits(data.to_vec(), Limits::DEFAULT) else {
        return;
    };
    let budget = || Budget::new(STEPS, None);
    let to_draw = Budget::new(TO_DRAW, None);
    let baselines = Baselines::of(&document, &budget());
    for page in baselines.pages_to_look_at().into_iter().take(MOST_PAGES) {
        let _ = baselines.look(&document, page, &budget());
    }

    let pages = Pages::new(&document);
    for signature in signature::signatures(&document)
        .iter()
        .take(MOST_SIGNATURES)
    {
        let Ok(comparison) = Comparison::of(signature, &document) else {
            continue;
        };
        let signed = comparison.signed_revision();
        let plan = Plan::of(signed, &document, &Changed::since(&comparison), &budget());
        for pair in plan.to_look_at().iter().take(MOST_PAGES) {
            if let (Some(was), Some(is)) = (Pages::new(signed).get(pair.was), pages.get(pair.is)) {
                corners_are_numbers(&look((signed, &was), (&document, &is), &to_draw));
            }
        }
    }

    if let Some(first) = pages.get(0) {
        let same = look(
            (&document, &first),
            (&document, &first),
            &Budget::new(ITSELF, None),
        );
        assert!(
            same.places.is_empty() && same.stored_again.is_empty(),
            "a page differs from itself: {same:?}"
        );
        if let Some(second) = pages.get(1) {
            corners_are_numbers(&look((&document, &first), (&document, &second), &to_draw));
        }
    }
});
