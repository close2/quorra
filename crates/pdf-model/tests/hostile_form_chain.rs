//! A chain of form `XObject`s each placing the next twice, run alone in a child process under a
//! processor-time and a counted memory bound (review 2498's harness C8, ADR 4325).
//!
//! k forms placing the next twice are 2^k placements over k streams. A reading that enters every
//! placement spends time exponential in the file's size and keeps nothing: memory grows by about a
//! kilobyte a level (ADR 6109's measurement). A form that leaves nothing is decided once and not
//! read (ADR 4075), which is what reads such a chain in time linear in its forms; the test below is
//! the chain a redaction's hostile file used (ADR 6056's plant), whose last form ends inside a path
//! it never paints.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture's object numbers are small sums"
)]

use std::time::Duration;

use crate::hostile_shapes::{self, Bounds};

/// A one-page file whose page places form 5, and forms 5 onwards `levels` of them: each but the
/// last runs `link` over the next as `/N`, the last runs `last`.
fn chain(levels: usize, last: &str, link: &str) -> Vec<u8> {
    placed_by("/F Do", levels, last, link)
}

/// [`chain`] under a page whose content is `page`.
fn placed_by(page: &str, levels: usize, last: &str, link: &str) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
           /Resources << /XObject << /F 5 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        hostile_shapes::stream("", page.as_bytes()),
    ];
    for level in 0..levels {
        let (resources, content) = if level + 1 == levels {
            ("<< >>".to_owned(), last)
        } else {
            // Form `level` is object 5 + level; it places object 6 + level.
            (format!("<< /XObject << /N {} 0 R >> >>", 6 + level), link)
        };
        objects.push(hostile_shapes::stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources {resources}"),
            content.as_bytes(),
        ));
    }
    hostile_shapes::file(&objects, 1, "")
}

/// Ten seconds of processor time and 64 MiB counted: the linear reading takes milliseconds.
fn bounds() -> Bounds {
    Bounds::new(Duration::from_secs(10), 64 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    )
}

/// Forty forms, each placing the next twice, the last a path begun and never painted: 2^40
/// placements that leave nothing. §8.10.1 makes a form "a self-contained description", so the path
/// the last form ends inside reaches no stream that invoked it, and the chain is decided once and
/// not read. Before, a path the stream ended inside made the form one that is read, every
/// placement was entered, and the run took 2.7 µs a placement — over a month for forty levels.
#[test]
fn forty_forms_each_placed_twice_ending_inside_a_path_are_decided_once() {
    let bytes = chain(40, "0 0 m 200 200 l", "/N Do /N Do");
    let outcome = hostile_shapes::in_a_child(bounds(), move || {
        let document = pdf_syntax::Document::open(bytes).expect("the fixture opens");
        let page = pdf_model::Pages::new(&document)
            .get(0)
            .expect("the fixture has a page");
        let interpretation = pdf_model::interpret(&document, &page);
        assert!(
            interpretation.unsupported.is_empty(),
            "a chain that leaves nothing reports nothing: {:?}",
            interpretation.unsupported
        );
        assert_eq!(
            interpretation.display_list.command_count(),
            0,
            "nothing is painted"
        );
        assert!(
            interpretation.operators < 1_000,
            "the chain is read once a form, not once a placement: {} operators",
            interpretation.operators
        );
    });
    println!(
        "forty deep: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// The control: the same chain eight deep whose last form fills a square is read at every
/// placement, and paints its 2^7 squares — a chain that marks is drawn whole.
#[test]
fn a_chain_whose_last_form_paints_is_drawn_at_every_placement() {
    let bytes = chain(8, "0 0 m 1 0 l 1 1 l f", "/N Do /N Do");
    let document = pdf_syntax::Document::open(bytes).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused: {:?}",
        interpretation.unsupported
    );
    assert_eq!(interpretation.display_list.command_count(), 1 << 7);
}

/// A path a form ends inside is not painted by the stream that placed it: the page's `f` after the
/// `Do` finds no current path, as it would after a form that ended its path with `n`. Read the
/// same whether the form is decided once or read.
#[test]
fn a_path_a_form_ends_inside_does_not_reach_the_page() {
    for last in ["0 0 m 200 0 l 200 200 l", "0 0 m 200 0 l 200 200 l n"] {
        let bytes = placed_by("/F Do f", 1, last, "");
        let document = pdf_syntax::Document::open(bytes).expect("the fixture opens");
        let page = pdf_model::Pages::new(&document)
            .get(0)
            .expect("the fixture has a page");
        let interpretation = pdf_model::interpret(&document, &page);
        assert_eq!(
            interpretation.display_list.command_count(),
            0,
            "{last:?} paints nothing on the page"
        );
    }
}

/// Interprets page one of `bytes` under `allowance`, as a host states it.
#[expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open must fail loudly"
)]
fn under_allowance(bytes: Vec<u8>, allowance: Option<u64>) -> pdf_model::Interpretation {
    let document = pdf_syntax::Document::open(bytes).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let mut state = pdf_model::view::ViewState::of(&document);
    state.set_form_entry_allowance(allowance);
    pdf_model::content::interpret_with(&document, &page, &state)
}

/// Forty forms, each placing the next twice, the last selecting a colour space: ADR 4075 does not admit
/// `cs` (it names a resource, which can be refused and is then reported), so every one of the 2^40 - 1 placements
/// would be read. A host with no person to stop it states an allowance, and the page is refused by
/// name at the first placement past it, inside the bounds (the owner's A2239, ADR 6709).
#[test]
fn forty_forms_that_set_a_colour_are_refused_by_name_past_a_hosts_allowance() {
    let bytes = chain(40, "/DeviceGray cs", "/N Do /N Do");
    let outcome = hostile_shapes::in_a_child(bounds(), move || {
        let interpretation = under_allowance(bytes, Some(1_000));
        assert_eq!(
            interpretation.past_form_entry_allowance(),
            Some(pdf_model::FormEntryRefusal {
                allowance: 1_000,
                entries: 1_001,
            }),
            "the refusal names the allowance and the entry past it: {:?}",
            interpretation.unsupported
        );
        assert_eq!(
            interpretation.unsupported.len(),
            1,
            "the allowance is the one report: {:?}",
            interpretation.unsupported
        );
    });
    println!(
        "forty deep under an allowance: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// The interactive viewer states no allowance, and ADR 1809 holds: the same chain twelve deep is
/// read at every one of its 2^12 - 1 placements, nothing is refused, and the count is a figure.
/// Under an allowance of exactly that count it is still read whole, and one fewer refuses it —
/// each placement is charged once and the boundary is the allowance itself.
#[test]
fn with_no_allowance_every_placement_is_read_and_none_is_refused() {
    let entries = (1u64 << 12) - 1;
    let unbounded = under_allowance(chain(12, "/DeviceGray cs", "/N Do /N Do"), None);
    assert!(
        unbounded.unsupported.is_empty(),
        "no allowance, nothing refused: {:?}",
        unbounded.unsupported
    );
    assert_eq!(
        unbounded.form_entries, entries,
        "each placement entered once"
    );

    let at = under_allowance(chain(12, "/DeviceGray cs", "/N Do /N Do"), Some(entries));
    assert_eq!(
        at.past_form_entry_allowance(),
        None,
        "an allowance met is not passed"
    );
    assert_eq!(at.display_list, unbounded.display_list);

    let short = under_allowance(
        chain(12, "/DeviceGray cs", "/N Do /N Do"),
        Some(entries - 1),
    );
    assert_eq!(
        short.past_form_entry_allowance(),
        Some(pdf_model::FormEntryRefusal {
            allowance: entries - 1,
            entries,
        })
    );
}

/// A form ADR 4075 decides once is not read at its placements, so its placements are not charged:
/// the forty-level chain ending inside a path enters one stream a form, under any allowance.
#[test]
fn a_chain_decided_once_is_not_charged_per_placement() {
    let interpretation = under_allowance(chain(40, "0 0 m 200 200 l", "/N Do /N Do"), Some(100));
    assert_eq!(interpretation.past_form_entry_allowance(), None);
    assert!(
        interpretation.form_entries <= 40,
        "read once a form: {} entries",
        interpretation.form_entries
    );
}
