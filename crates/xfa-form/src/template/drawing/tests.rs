//! The drawing properties read as XFA 3.3's template reference gives them, each test naming its
//! pages.

use super::{
    BLACK, Border, Cap, Corner, Edge, Figure, Fill, Hand, Hatch, Pen, Shade, Slope, Stroke, Toward,
    WHITE,
};
use crate::template::{Noted, Template};
use crate::xml::parse;

fn read(xml: &str) -> (Template, Vec<Noted>) {
    let tree = parse(xml.as_bytes()).expect("well formed");
    Template::read_noting(&tree, 0)
}

fn border_of(template: &Template) -> &Border {
    template
        .get(0)
        .and_then(|subform| subform.box_model.border.as_ref())
        .expect("the subform's border is read")
}

fn figure(template: &Template, draw: usize) -> &Figure {
    template
        .draw(draw)
        .and_then(|draw| draw.figure.as_ref())
        .expect("the draw's figure is read")
}

/// Pages 687–689 and 663–665: an edge's and a corner's defaults — half a point, solid, black,
/// visible, a square cap; a square, convex corner of no radius.
#[test]
fn an_edge_and_a_corner_take_their_defaults() {
    let (template, noted) =
        read("<template><subform><border><edge/><corner/></border></subform></template>");
    assert_eq!(noted, []);
    let border = border_of(&template);
    assert_eq!(border.outline.edges, [Edge::default()]);
    assert_eq!(
        Edge::default(),
        Edge {
            pen: Pen {
                thickness: 0.5,
                stroke: Stroke::Solid,
                colour: BLACK,
                visible: true,
            },
            cap: Cap::Square,
        }
    );
    assert_eq!(border.outline.corners, [Corner::default()]);
    assert!(!Corner::default().round && !Corner::default().inverted);
    assert_eq!(Corner::default().radius, 0.0);
    assert_eq!(border.outline.hand, Hand::Even);
    assert!(!border.open && border.visible);
    assert_eq!(border.outline.fill, None);
}

/// Page 38: the first edge is the top, then right, bottom and left, the corners top-left,
/// top-right, bottom-right, bottom-left, and fewer than four reuse the last; page 232's example
/// of two edges, top and bottom 3 points after its override, is the same rule.
#[test]
fn fewer_than_four_edges_or_corners_reuse_the_last() {
    let (template, _) = read(
        "<template><subform><border hand=\"right\" break=\"open\">\
         <edge thickness=\"3pt\" stroke=\"dashed\" cap=\"round\"><color value=\"255,0,0\"/></edge>\
         <edge thickness=\"1pt\" presence=\"invisible\"/>\
         <corner join=\"round\" radius=\"0.25in\" inverted=\"1\"/>\
         </border></subform></template>",
    );
    let border = border_of(&template);
    let thickness = |side| border.outline.edge(side).map(|edge| edge.pen.thickness);
    assert_eq!(
        [thickness(0), thickness(1), thickness(2), thickness(3)],
        [Some(3.0), Some(1.0), Some(1.0), Some(1.0)]
    );
    let top = border.outline.edge(0).expect("a top edge");
    assert_eq!(
        (top.pen.stroke, top.cap, top.pen.colour),
        (Stroke::Dashed, Cap::Round, [255, 0, 0])
    );
    assert!(!border.outline.edge(3).expect("a left edge").pen.visible);
    for vertex in 0..4 {
        let corner = border.outline.corner(vertex);
        assert!(corner.round && corner.inverted);
        assert_eq!(corner.radius, 18.0);
    }
    assert_eq!(border.outline.hand, Hand::Right);
    assert!(border.open);
}

/// Page 38: a border that states no edge at all is not drawn, and can still be filled; page 734:
/// a fill with no `color` is white and with no type element solid; page 38: the border's own
/// margin.
#[test]
fn a_border_without_edges_keeps_its_fill_and_margin() {
    let (template, _) = read(
        "<template><subform><border><fill/><margin topInset=\"2pt\"/></border></subform></template>",
    );
    let border = border_of(&template);
    assert_eq!(border.outline.edges, []);
    assert_eq!(border.outline.edge(0), None);
    assert_eq!(
        border.outline.fill,
        Some(Fill {
            colour: WHITE,
            shade: Shade::Solid,
            visible: true,
        })
    );
    assert_eq!(border.margin.top, 2.0);
}

/// Pages 770–771, 820, 806–807 and 839: each fill type with its own colour and its type; page
/// 839's rate an integer from 0 to 100, 50 where absent.
#[test]
fn each_fill_type_is_read_with_its_colour() {
    let fill = |inner: &str| {
        let (template, noted) = read(&format!(
            "<template><subform><border><fill><color value=\"1,2,3\"/>{inner}</fill></border>\
             </subform></template>"
        ));
        let fill = border_of(&template).outline.fill.expect("a fill");
        assert_eq!(fill.colour, [1, 2, 3]);
        (fill.shade, noted)
    };
    assert_eq!(
        fill("<linear type=\"toTop\"><color value=\"9,9,9\"/></linear>").0,
        Shade::Linear {
            toward: Toward::Top,
            end: [9, 9, 9]
        }
    );
    assert_eq!(
        fill("<linear/>").0,
        Shade::Linear {
            toward: Toward::Right,
            end: BLACK
        }
    );
    assert_eq!(
        fill("<radial type=\"toCenter\"/>").0,
        Shade::Radial {
            to_centre: true,
            end: BLACK
        }
    );
    assert_eq!(
        fill("<pattern type=\"diagonalLeft\"><color value=\"0,0,255\"/></pattern>").0,
        Shade::Pattern {
            hatch: Hatch::DiagonalLeft,
            foreground: [0, 0, 255]
        }
    );
    assert_eq!(
        fill("<stipple/>").0,
        Shade::Stipple {
            rate: 50,
            colour: BLACK
        }
    );
    assert_eq!(
        fill("<stipple rate=\"25\"/>").0,
        Shade::Stipple {
            rate: 25,
            colour: BLACK
        }
    );
    let (shade, noted) = fill("<stipple rate=\"101\"/>");
    assert_eq!(
        (shade, noted),
        (
            Shade::Stipple {
                rate: 50,
                colour: BLACK
            },
            vec![Noted::AttributeUnusable]
        )
    );
    assert_eq!(fill("<solid/>").0, Shade::Solid);
}

/// Pages 768–769: a line's slope, `\` where absent, and its edge; pages 604–605: an arc's
/// angles, 0 and 360 where absent, and `circular`; page 824: a rectangle's edges, corners and
/// fill.
#[test]
fn a_draw_s_figure_is_read_from_its_value() {
    let (template, noted) = read(
        "<template><subform>\
         <draw name=\"a\"><value><line slope=\"/\" hand=\"left\"><edge thickness=\"2pt\"/></line></value></draw>\
         <draw name=\"b\"><value><line/></value></draw>\
         <draw name=\"c\"><value><arc startAngle=\"90\" sweepAngle=\"180\" circular=\"1\"><fill/></arc></value></draw>\
         <draw name=\"d\"><value><arc/></value></draw>\
         <draw name=\"e\"><value><rectangle hand=\"right\"><corner radius=\"2pt\"/><fill/></rectangle></value></draw>\
         <draw name=\"f\"><value><text>no figure</text></value></draw>\
         </subform></template>",
    );
    assert_eq!(noted, []);
    let mut thick = Edge::default();
    thick.pen.thickness = 2.0;
    assert_eq!(
        *figure(&template, 0),
        Figure::Line {
            slope: Slope::Up,
            hand: Hand::Left,
            edge: thick
        }
    );
    assert_eq!(
        *figure(&template, 1),
        Figure::Line {
            slope: Slope::Down,
            hand: Hand::Even,
            edge: Edge::default()
        }
    );
    let Figure::EllipticArc {
        start,
        sweep,
        circular,
        fill,
        ..
    } = figure(&template, 2)
    else {
        panic!("an arc");
    };
    assert_eq!((*start, *sweep, *circular), (90.0, 180.0, true));
    assert!(fill.is_some());
    let Figure::EllipticArc {
        start,
        sweep,
        circular,
        fill,
        ..
    } = figure(&template, 3)
    else {
        panic!("an arc");
    };
    assert_eq!(
        (*start, *sweep, *circular, *fill),
        (0.0, 360.0, false, None)
    );
    let Figure::Rectangle(outline) = figure(&template, 4) else {
        panic!("a rectangle");
    };
    assert_eq!(outline.edges, [Edge::default()]);
    assert_eq!(outline.corner(2).radius, 2.0);
    assert_eq!(outline.hand, Hand::Right);
    assert!(outline.fill.is_some());
    assert_eq!(template.draw(5).and_then(|draw| draw.figure.as_ref()), None);
}

/// A value no grammar lists, and a measurement that does not read, are noted and the default
/// stands in.
#[test]
fn an_unlisted_value_is_noted_and_the_default_stands() {
    let (template, noted) = read(
        "<template><subform><border hand=\"sideways\"><edge thickness=\"thick\" stroke=\"wavy\">\
         <color value=\"red\"/></edge></border></subform></template>",
    );
    assert_eq!(noted, [Noted::AttributeUnusable]);
    let border = border_of(&template);
    assert_eq!(border.outline.hand, Hand::Even);
    assert_eq!(border.outline.edges, [Edge::default()]);
}

/// Audit 3173-S17: page 613 lists `checksum`'s keywords, and one it does not list is noted like any
/// other unusable attribute, so a symbol drawn without its check character says why.
#[test]
fn a_checksum_the_page_does_not_list_is_noted() {
    for (keyword, notes) in [("auto", 0), ("Auto", 1)] {
        let (_, noted) = read(&format!(
            "<template><subform><field><ui><barcode type=\"code3Of9\" checksum=\"{keyword}\"/>\
             </ui></field></subform></template>"
        ));
        assert_eq!(noted.len(), notes, "{keyword}: {noted:?}");
    }
}
