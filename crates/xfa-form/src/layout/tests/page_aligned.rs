//! Tab leaders aligned to the page (XFA 3.3 page 65's `leaderAlignment` `page`): "the leader is
//! aligned as though it started at the right edge of the page". Each fixture is Example 2.17
//! (page 63) with `page` added to its leader, on the test form's 8.5-inch page, whose right edge
//! lies at 612; in the fixed-pitch host's measures a full stop is 5 wide, so a dot's cycle starts
//! at 612 less a whole number of fives — at 2, 7, 12 and so on — where the margin's grid starts
//! one at every multiple of 5 from the margin.

use super::{laid, named, near};
use crate::layout::TextRun;

/// Each run's text and left edge against `expected`.
fn runs_are(runs: &[TextRun], expected: &[(&str, f64)]) {
    let placed: Vec<(&str, f64)> = runs.iter().map(|run| (run.text.as_str(), run.x)).collect();
    assert_eq!(placed.len(), expected.len(), "{placed:?}");
    for (run, want) in placed.iter().zip(expected) {
        assert!(
            run.0 == want.0 && near(run.1, want.1),
            "{placed:?} is not {expected:?}"
        );
    }
    assert!(runs.iter().all(|run| run.page_leader.is_none()), "{runs:?}");
}

/// Example 2.17 with `leader(dots() page)`: the room runs from where "1" ends at 5 to the stop at
/// 28.35; the page's grid starts a dot at 7, 12, 17 and 22, the one at 27 not whole before the
/// stop ("The XFA processor does not render these partial cycles"), and the one at 2 not inside
/// the room — where `none`'s grid starts them at 5 (Example 2.17's own test).
#[test]
fn example_2_17_aligned_to_the_page_lays_its_dots_from_the_right_edge() {
    let (template, layout) = laid(
        "<draw name=\"D\" w=\"6in\" h=\"1in\"><para tabStops=\"left leader(dots() page) 1cm\"/>\
         <value><text>1\tabcd\n2\tefghij</text></value></draw>",
    );
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "D").text,
        &[
            ("1", 0.0),
            ("....", 7.0),
            ("abcd", 28.346_456_7),
            ("2", 0.0),
            ("....", 7.0),
            ("efghij", 28.346_456_7),
        ],
    );
}

/// What the alignment is for (page 65: "to ensure that leaders on different lines of the page line
/// up vertically"): two draws whose margins lie 1 and 3 from the page's left edge. Aligned to the
/// page, both lay their dots on the cycles that start at 2 more than a multiple of 5 — "D"'s room,
/// 6 to 29.35, holds 7 to 27; "E"'s, 8 to 31.35, holds 12 to 27 — while `none` lays each on its own
/// margin's grid, at 6 and at 8.
#[test]
fn leaders_aligned_to_the_page_line_up_across_margins() {
    let draws = |alignment: &str| {
        format!(
            "<draw name=\"D\" x=\"1pt\" w=\"6in\" h=\"20pt\"><para tabStops=\"left \
             leader(dots() {alignment}) 1cm\"/><value><text>1\tabcd</text></value></draw>\
             <draw name=\"E\" x=\"3pt\" y=\"1in\" w=\"6in\" h=\"20pt\"><para tabStops=\"left \
             leader(dots() {alignment}) 1cm\"/><value><text>1\tabcd</text></value></draw>"
        )
    };
    let stop = 28.346_456_7;
    let (template, layout) = laid(&draws("page"));
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "D").text,
        &[("1", 1.0), ("....", 7.0), ("abcd", 1.0 + stop)],
    );
    runs_are(
        &named(&template, &layout, "E").text,
        &[("1", 3.0), ("...", 12.0), ("abcd", 3.0 + stop)],
    );
    let (template, layout) = laid(&draws("none"));
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "D").text,
        &[("1", 1.0), ("....", 6.0), ("abcd", 1.0 + stop)],
    );
    runs_are(
        &named(&template, &layout, "E").text,
        &[("1", 3.0), ("....", 8.0), ("abcd", 3.0 + stop)],
    );
}

/// A rule aligned to the page keeps its one run across the room, from 5 to the stop, and names
/// the page's right edge as its grid's origin: the room starts 607 to the left of it, so that a
/// dashed rule's whole cycles lie on the page's grid as dots do (ADR 7941's host counts them).
#[test]
fn a_rule_aligned_to_the_page_counts_its_cycles_from_the_right_edge() {
    let (template, layout) = laid(
        "<draw name=\"R\" w=\"6in\" h=\"1in\"><para tabStops=\"left leader(rule(dashed) page) \
         1cm\"/><value><text>1\tabcd</text></value></draw>",
    );
    assert_eq!(layout.declined, []);
    let runs = &named(&template, &layout, "R").text;
    runs_are(runs, &[("1", 0.0), ("", 5.0), ("abcd", 28.346_456_7)]);
    let rule = runs
        .get(1)
        .and_then(|run| run.rule)
        .expect("the room's rule");
    assert!(near(rule.from_grid, 5.0 - 612.0), "{rule:?}");
}

/// `use-content` with a `leaderPatternWidth` (page 64: "each repetition is padded with blank
/// space"): "ab" is 10 wide in a cycle of 14, so each whole cycle is a run of its own. 612 is 10
/// more than a multiple of 14, so the room from where "xy" ends at 10 to the stop at 1in, 72, holds
/// the cycles at 10, 24, 38 and 52, the one at 66 not whole before the stop; the margin's grid
/// would start them at 14.
#[test]
fn padded_content_aligned_to_the_page_is_a_run_a_cycle() {
    let (template, layout) = laid(
        "<draw name=\"C\" w=\"6in\" h=\"1in\"><para tabStops=\"left \
         leader(use-content('ab') page 14pt) 1in\"/><value><text>xy\tz</text></value></draw>",
    );
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "C").text,
        &[
            ("xy", 0.0),
            ("ab", 10.0),
            ("ab", 24.0),
            ("ab", 38.0),
            ("ab", 52.0),
            ("z", 72.0),
        ],
    );
}

/// Rich text's `xfa-tab-stops` (page 1208 sends it to page 63's grammar) aligns to the page as
/// plain text's `tabStops` does, and the alignment is placed rather than declined.
#[test]
fn rich_text_aligned_to_the_page_is_placed_and_not_declined() {
    let (template, layout) = laid(
        "<draw name=\"T\" w=\"6in\" h=\"1in\"><value><exData contentType=\"text/html\">\
         <body xmlns=\"http://www.w3.org/1999/xhtml\"><p style=\"xfa-tab-stops:left \
         leader(dots() page) 1cm\">1<span style=\"xfa-tab-count:1\" />abcd</p></body></exData>\
         </value></draw>",
    );
    assert_eq!(layout.declined, []);
    runs_are(
        &named(&template, &layout, "T").text,
        &[("1", 0.0), ("....", 7.0), ("abcd", 28.346_456_7)],
    );
}

/// Page 65: rotated text "aligns with the edge that corresponds. For example if the text is
/// rotated so that right becomes top, then the leader is aligned as though it starts at the top of
/// the page." Each draw holds Example 2.17's first line, its room 5 to 28.35 from its left edge,
/// and is turned about its top-left anchor (page 732); a distance is from the draw's left edge,
/// unturned. A quarter (right becomes top) anchored at (0, 433) takes that distance to height
/// above the anchor, so the top edge crosses its line 433 along and its dots start at 8; a half
/// anchored at (434, 72) runs its lines leftward, and the left edge crosses 434 along, dots from
/// 9, three whole before the stop; three quarters anchored at (72, 1) run them down, and the bottom edge, 792, crosses 791
/// along, dots from 6 — where the right edge's grid starts them at 7 and the margin's at 5.
#[test]
fn a_leader_aligned_to_the_page_in_turned_text_takes_the_edge_that_corresponds() {
    let draw = |name: &str, rotate: &str, x: &str, y: &str| {
        format!(
            "<draw name=\"{name}\" rotate=\"{rotate}\" x=\"{x}\" y=\"{y}\" w=\"6in\" \
             h=\"1in\"><para tabStops=\"left leader(dots() page) 1cm\"/><value><text>1\tabcd\
             </text></value></draw>"
        )
    };
    let body = [
        draw("Top", "90", "0pt", "433pt"),
        draw("Left", "180", "434pt", "72pt"),
        draw("Bottom", "270", "72pt", "1pt"),
    ]
    .concat();
    let (template, layout) = laid(&body);
    assert_eq!(layout.declined, []);
    for (name, dots, at) in [
        ("Top", "....", 8.0),
        ("Left", "...", 9.0),
        ("Bottom", "....", 6.0),
    ] {
        let node = named(&template, &layout, name);
        let (x, y) = (node.extent.x, node.extent.y);
        let shifted: Vec<TextRun> = node
            .text
            .iter()
            .map(|run| TextRun {
                x: run.x - x,
                baseline: run.baseline - y,
                ..run.clone()
            })
            .collect();
        runs_are(&shifted, &[("1", 0.0), (dots, at), ("abcd", 28.346_456_7)]);
    }
}

/// Content whose stated turn the layout does not build is laid unturned (an angle that is not a
/// multiple of 90, which page 732 does not allow, declined where it is placed), so it has no
/// corresponding edge: the leader keeps its
/// margin's grid — the cycles from where "1" ends, 5 further on — and the alignment is declined by
/// name.
#[test]
fn a_leader_aligned_to_the_page_in_text_laid_unturned_is_declined() {
    let (template, layout) = laid(
        "<subform layout=\"tb\"><draw name=\"T\" rotate=\"45\" w=\"6in\" h=\"1in\"><para \
         tabStops=\"left leader(dots() page) 1cm\"/><value><text>1\tabcd</text></value></draw>\
         </subform>",
    );
    assert!(
        layout
            .declined
            .iter()
            .any(|remark| remark.object == "T" && remark.what.contains("rotated text")),
        "{:?}",
        layout.declined
    );
    let runs = &named(&template, &layout, "T").text;
    let one = runs.first().expect("the first run");
    let dots = runs.get(1).expect("the leader");
    assert_eq!(dots.text, "....");
    assert!(near(dots.x - one.x, 5.0), "{runs:?}");
    assert!(runs.iter().all(|run| run.page_leader.is_none()));
}
