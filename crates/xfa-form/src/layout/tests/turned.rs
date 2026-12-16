//! Turned containers (XFA 3.3 pages 55 and 732): "\[c]auses the object to be rotated about its
//! anchor point by the specified angle", "in degrees counter-clockwise", and "\[t]he value must be
//! a positive or negative multiple of 90". Each expected box is the object's extent turned about
//! its anchor point by hand, counterclockwise as the page is read, in coordinates whose y runs down
//! (page 267).

use super::{CM, IN, laid, laid_with, named, near};
use crate::layout::turn::footprint;
use crate::layout::{Layout, Matrix, Node, Rect, Source, Turn};
use crate::template::Template;

/// Points in a millimetre (page 37).
const MM: f64 = CM / 10.0;

/// The box the node named `name` on the first page covers as it is drawn.
fn drawn(template: &Template, layout: &Layout, name: &str) -> Rect {
    let page = &layout.pages[0];
    let node = named(template, layout, name);
    let at = page
        .nodes
        .iter()
        .position(|other| std::ptr::eq(other, node))
        .expect("on the page");
    page.matrix(at)
        .map_or(node.extent, |matrix| footprint(node.extent, matrix))
}

fn covers(rect: Rect, (x, y, w, h): (f64, f64, f64, f64)) {
    assert!(
        near(rect.x, x) && near(rect.y, y) && near(rect.w, w) && near(rect.h, h),
        "{rect:?} is not ({x}, {y}) {w} by {h}"
    );
}

fn declined(layout: &Layout) -> Vec<(&str, &str)> {
    layout
        .declined
        .iter()
        .map(|remark| (remark.object.as_str(), remark.what))
        .collect()
}

/// Example 2.15 (page 55): a field 78 mm wide and 50 mm tall, its top-left corner anchored at
/// (40, 100) mm and turned a quarter counterclockwise about it. Its top edge now runs up from the
/// anchor, 78 mm, and its left edge right from it, 50 mm: it covers x 40–90 mm and y 22–100 mm.
/// Its text is set unturned in its own coordinates and turns with it.
#[test]
fn example_2_15_turns_the_field_and_its_contents_about_its_anchor() {
    let (template, layout) = laid(
        "<field name=\"soliloquy\" anchorType=\"topLeft\" rotate=\"90\" y=\"100.00mm\" \
         x=\"40.00mm\" w=\"78.00mm\" h=\"50.00mm\"><value><text>To be, or not to be: that is \
         the</text></value></field>",
    );
    let node = named(&template, &layout, "soliloquy");
    assert_eq!(
        node.turn,
        Some(Turn {
            quarters: 1,
            about: (40.0 * MM, 100.0 * MM)
        })
    );
    covers(node.extent, (40.0 * MM, 100.0 * MM, 78.0 * MM, 50.0 * MM));
    covers(
        drawn(&template, &layout, "soliloquy"),
        (40.0 * MM, 22.0 * MM, 50.0 * MM, 78.0 * MM),
    );
    // The first line's start, below and right of the corner unturned, lies above and right of it
    // turned: its offset along the top edge becomes height above the anchor.
    let run = node.text.first().expect("a line");
    let page = &layout.pages[0];
    let at = page
        .nodes
        .iter()
        .position(|other| std::ptr::eq(other, node))
        .expect("on the page");
    let matrix = page.matrix(at).expect("turned");
    let (x, y) = matrix.apply((run.x, run.baseline));
    assert!(
        near(x - 40.0 * MM, run.baseline - 100.0 * MM),
        "{x} {y} {run:?}"
    );
    assert!(near(100.0 * MM - y, run.x - 40.0 * MM), "{x} {y} {run:?}");
    assert!(declined(&layout).is_empty(), "{:?}", layout.declined);
}

/// Page 732: positive angles turn counterclockwise and negative ones clockwise, every multiple of
/// 90 allowed; a 2-by-1-inch field anchored at its top-left corner at (4, 4) inches covers, turned
/// by a half, x 2–4 and y 3–4; by three quarters, or −90, x 3–4 and y 4–6; by 450, as 90, x 4–5
/// and y 2–4; and by 360 it is not turned at all.
#[test]
fn every_multiple_of_ninety_turns_the_way_page_732_says() {
    let field = |name: &str, rotate: &str| {
        format!(
            "<field name=\"{name}\" rotate=\"{rotate}\" x=\"4in\" y=\"4in\" w=\"2in\" h=\"1in\"/>"
        )
    };
    let body = [
        field("Half", "180"),
        field("Three", "270"),
        field("Back", "-90"),
        field("Again", "450"),
        field("Whole", "360"),
    ]
    .concat();
    let (template, layout) = laid(&body);
    covers(
        drawn(&template, &layout, "Half"),
        (2.0 * IN, 3.0 * IN, 2.0 * IN, IN),
    );
    covers(
        drawn(&template, &layout, "Three"),
        (3.0 * IN, 4.0 * IN, IN, 2.0 * IN),
    );
    covers(
        drawn(&template, &layout, "Back"),
        (3.0 * IN, 4.0 * IN, IN, 2.0 * IN),
    );
    covers(
        drawn(&template, &layout, "Again"),
        (4.0 * IN, 2.0 * IN, IN, 2.0 * IN),
    );
    assert_eq!(named(&template, &layout, "Whole").turn, None);
    covers(
        drawn(&template, &layout, "Whole"),
        (4.0 * IN, 4.0 * IN, 2.0 * IN, IN),
    );
}

/// Pages 267 and 732: the turn is about the anchor point, wherever `anchorType` puts it; a 2-by-1
/// field anchored at its centre at (4, 4) inches stays centred there turned, x 3.5–4.5 and y 3–5.
#[test]
fn the_turn_is_about_the_anchor_point_the_offset_places() {
    let (template, layout) = laid(
        "<field name=\"C\" rotate=\"90\" anchorType=\"middleCenter\" x=\"4in\" y=\"4in\" \
         w=\"2in\" h=\"1in\"/>",
    );
    covers(
        drawn(&template, &layout, "C"),
        (3.5 * IN, 3.0 * IN, IN, 2.0 * IN),
    );
}

/// Pages 264 and 277: a growable positioned container is the box its members' nominal extents
/// fill, a turned member's as it lies turned: a 2-by-0.5-inch draw anchored at (0, 2) inches and
/// turned a quarter reaches 0.5 inch right and 2 down, so its area is 0.5 by 2, not 2 by 2.5.
#[test]
fn a_turned_member_fills_its_growable_parent_as_it_lies_turned() {
    let (template, layout) = laid(
        "<area name=\"G\"><draw name=\"D\" rotate=\"90\" y=\"2in\" w=\"2in\" h=\"0.5in\"/></area>",
    );
    let area = named(&template, &layout, "G");
    covers(area.extent, (0.0, 0.0, 0.5 * IN, 2.0 * IN));
    covers(
        drawn(&template, &layout, "D"),
        (0.0, 0.0, 0.5 * IN, 2.0 * IN),
    );
}

/// Page 56: a container positions its content "using its own coordinate space", so a turned
/// member of a turned subform turns by both, its own turn first: two quarters make a half.
#[test]
fn a_turn_inside_a_turn_turns_by_both() {
    let (template, layout) = laid(
        "<subform name=\"S\" rotate=\"90\" x=\"4in\" y=\"4in\" w=\"2in\" h=\"2in\"><draw \
         name=\"D\" rotate=\"90\" x=\"1in\" y=\"1in\" w=\"1in\" h=\"0.5in\"/></subform>",
    );
    let page = &layout.pages[0];
    let position = |name: &str| {
        let node = named(&template, &layout, name);
        page.nodes
            .iter()
            .position(|other| std::ptr::eq(other, node))
            .expect("on the page")
    };
    let subform = named(&template, &layout, "S").turn.expect("turned");
    let draw = named(&template, &layout, "D").turn.expect("turned");
    let both = page.matrix(position("D")).expect("turned");
    assert_eq!(both, draw.matrix().then(subform.matrix()));
    let Matrix { a, b, c, d, .. } = both;
    assert!(
        near(a, -1.0) && near(b, 0.0) && near(c, 0.0) && near(d, -1.0),
        "{both:?}"
    );
    // D's anchor, at (5, 5) unturned inside S, turned a quarter about S's anchor at (4, 4):
    // (4 + 1, 4 − 1).
    let (x, y) = subform.matrix().apply(draw.about);
    assert!(near(x, 5.0 * IN) && near(y, 3.0 * IN), "{x} {y}");
}

/// Page 732: "\[t]he value must be a positive or negative multiple of 90"; an angle that is not
/// one is declined by name and the object placed unturned.
#[test]
fn an_angle_that_is_not_a_multiple_of_ninety_is_declined_by_name() {
    let (template, layout) =
        laid("<field name=\"Slant\" rotate=\"45\" x=\"1in\" y=\"1in\" w=\"1in\" h=\"1in\"/>");
    assert_eq!(named(&template, &layout, "Slant").turn, None);
    assert_eq!(
        declined(&layout),
        [(
            "Slant",
            "is rotated by an angle that is not a multiple of 90 degrees, which page 732 \
             requires; it is placed unturned"
        )]
    );
}

/// Page 286: a member of a flow is flowed along its turned axes, which this layout declines by
/// name; it is placed, and drawn, unturned, never turned where it was placed unturned.
#[test]
fn a_turned_member_of_a_flow_is_not_turned_where_it_is_declined() {
    let (template, layout) = laid(
        "<subform name=\"S\" layout=\"tb\"><field name=\"F\" rotate=\"90\" w=\"1in\" \
         h=\"1in\"/></subform>",
    );
    assert_eq!(named(&template, &layout, "F").turn, None);
    assert_eq!(declined(&layout).len(), 1, "{:?}", layout.declined);
}

/// Pages 290–291: pagination cuts by where content lies on the page, and "\[t]ext within rotated
/// containers cannot be split". A draw turned three quarters (clockwise) about its anchor 2 inches
/// down a positioned subform covers 2 to 4 inches down it, though its unturned extent ends at 2.5;
/// after a 7-inch draw, in a 10-inch content area, it crosses the area's end at 10 and moves whole
/// onto the next page, where unturned it would have fit on the first.
#[test]
fn pagination_cuts_by_where_a_turned_object_lies_turned() {
    let (template, layout) = laid_with(
        "layout=\"tb\"",
        "<draw name=\"Pad\" w=\"1in\" h=\"7in\"/><subform name=\"P\"><draw name=\"D\" \
         rotate=\"270\" x=\"1in\" y=\"2in\" w=\"2in\" h=\"0.5in\"/></subform>",
        "",
    );
    let pages_of = |name: &str| -> Vec<usize> {
        layout
            .pages
            .iter()
            .enumerate()
            .filter(|(_, page)| {
                page.nodes.iter().any(|node| match node.source {
                    Source::Draw(at) => {
                        template.draw(at).and_then(|draw| draw.name.as_deref()) == Some(name)
                    }
                    _ => false,
                })
            })
            .map(|(index, _)| index)
            .collect()
    };
    assert_eq!(pages_of("D"), [1], "{:?}", layout.declined);
    let page = &layout.pages[1];
    let (at, node): (usize, &Node) = page
        .nodes
        .iter()
        .enumerate()
        .find(|(_, node)| matches!(node.source, Source::Draw(_)))
        .expect("D on the second page");
    let turned = footprint(node.extent, page.matrix(at).expect("turned"));
    // The subform is cut at D's top, 9 inches down the galley, so D starts the second page's
    // content area.
    covers(turned, (0.5 * IN, 0.0, 0.5 * IN, 2.0 * IN));
}
