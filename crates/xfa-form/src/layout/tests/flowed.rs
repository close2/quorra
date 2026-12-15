//! The flowing layouts — `tb`, `lr-tb` and `rl-tb` — a test per rule, each expected value derived
//! from the XFA 3.3 page it names, with the positioned layout's fixed-pitch host.

use super::{CM, IN, at, laid, laid_with, laid_xdp, named, sized};

/// A draw of a fixed size and no content, named.
fn block(name: &str, w: &str, h: &str) -> String {
    format!("<draw name=\"{name}\" w=\"{w}\" h=\"{h}\"/>")
}

/// The names of the declined remarks, in order.
fn declined(layout: &super::Layout) -> Vec<&str> {
    layout.declined.iter().map(|r| r.object.as_str()).collect()
}

/// Page 280: in `tb` each member lies below the nominal extent of the one before, against the
/// container's left edge, and its own `x`, `y` and anchor are ignored; a growable container is as
/// wide as its widest member and as tall as the stack.
#[test]
fn top_to_bottom_stacks_members_at_the_left_edge_ignoring_their_offsets() {
    let body = format!(
        "<subform name=\"S\" layout=\"tb\">{}{}{}</subform>",
        "<draw name=\"B\" x=\"3in\" y=\"3in\" w=\"2in\" h=\"1in\"/>",
        "<draw name=\"C\" anchorType=\"bottomRight\" w=\"3in\" h=\"0.5in\"/>",
        block("D", "1in", "2in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "B"), 0.0, 0.0);
    at(named(&template, &layout, "C"), 0.0, IN);
    at(named(&template, &layout, "D"), 0.0, 1.5 * IN);
    sized(named(&template, &layout, "S"), 3.0 * IN, 3.5 * IN);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Pages 280 and 50: the stack starts at the top-left of the container's content region, inside
/// its margins, and the container lies where its own parent places it.
#[test]
fn top_to_bottom_starts_inside_the_margins_of_a_positioned_container() {
    let body = format!(
        "<subform name=\"S\" layout=\"tb\" x=\"1in\" y=\"2in\">\
         <margin leftInset=\"0.5in\" topInset=\"0.25in\"/>{}{}</subform>",
        block("B", "1in", "1in"),
        block("C", "1in", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "B"), 1.5 * IN, 2.25 * IN);
    at(named(&template, &layout, "C"), 1.5 * IN, 3.25 * IN);
    sized(named(&template, &layout, "S"), 1.5 * IN, 2.25 * IN);
}

/// Pages 284–285, Examples 8.14 and 8.15: a growable field bound to data longer than its
/// minimum grows, and the field after it is relocated below its new extent.
#[test]
fn examples_8_14_and_8_15_a_grown_field_moves_the_next_one_down() {
    let fields = "<subform name=\"MySubform\" layout=\"tb\">\
         <field name=\"FieldA\" w=\"100mm\" minH=\"10mm\" maxH=\"100mm\">\
         <ui><textEdit multiLine=\"1\"/></ui></field>\
         <field name=\"FieldB\" w=\"100mm\" minH=\"10mm\" maxH=\"100mm\">\
         <ui><textEdit multiLine=\"1\"/></ui></field></subform>";
    let (template, layout) = laid_with("", fields, "");
    let mm = CM / 10.0;
    at(named(&template, &layout, "FieldA"), 0.0, 0.0);
    at(named(&template, &layout, "FieldB"), 0.0, 10.0 * mm);
    let data = "<A><MySubform><FieldA>To be or not to be, that is the question. Whether 'tis \
                nobler in the mind to bear the slings and arrows of outrageous fortune, or to \
                take arms against a sea of troubles and by opposing end them?</FieldA>\
                <FieldB>Hello world.</FieldB></MySubform></A>";
    let (template, layout) = laid_with("", fields, data);
    let a = named(&template, &layout, "FieldA");
    assert!(a.extent.h > 10.0 * mm, "FieldA grows: {:?}", a.extent);
    at(named(&template, &layout, "FieldB"), 0.0, a.extent.h);
}

/// Page 845 (the deprecated `hAlign` of a container) and page 284's Example 8.13: in a `tb`
/// parent a member aligns itself left, centred or right across the parent's width.
#[test]
fn example_8_13_a_member_of_a_tb_parent_aligns_itself_by_its_h_align() {
    let body = "<subform name=\"S\" layout=\"tb\" w=\"10cm\">\
                <subform name=\"R\" w=\"8cm\" h=\"1cm\" hAlign=\"right\"/>\
                <subform name=\"M\" w=\"8cm\" h=\"1cm\" hAlign=\"center\"/>\
                <subform name=\"L\" w=\"8cm\" h=\"1cm\" hAlign=\"left\"/></subform>";
    let (template, layout) = laid(body);
    at(named(&template, &layout, "R"), 2.0 * CM, 0.0);
    at(named(&template, &layout, "M"), CM, CM);
    at(named(&template, &layout, "L"), 0.0, 2.0 * CM);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Page 280, Example 8.7: in a `tb` record inside an `lr-tb` root each field lies against the
/// left edge below the one before, and D, wider than the content area, extends past its right
/// edge — no split is made across.
#[test]
fn example_8_7_a_member_wider_than_the_area_extends_past_its_right_edge() {
    let fields = "<field name=\"B\" w=\"1.75in\" h=\"1in\"/>\
                  <field name=\"C\" w=\"1.5in\" h=\"1in\"/>\
                  <field name=\"D\" w=\"2.25in\" h=\"1in\"/>\
                  <field name=\"E\" w=\"1.5in\" h=\"1in\"/>\
                  <field name=\"F\" w=\"1in\" h=\"1in\"/>";
    let xdp = format!(
        "<template><subform name=\"root\" layout=\"lr-tb\"><pageSet><pageArea>\
         <medium short=\"8.5in\" long=\"11in\"/><contentArea name=\"A\" w=\"2in\" h=\"9in\"/>\
         </pageArea></pageSet><subform name=\"DataRecord\" layout=\"tb\">{fields}</subform>\
         </subform></template>"
    );
    let (template, layout) = laid_xdp(&xdp);
    for (row, name) in ["B", "C", "D", "E", "F"].iter().enumerate() {
        let down = f64::from(u8::try_from(row).expect("five rows")) * IN;
        at(named(&template, &layout, name), 0.0, down);
    }
    let d = named(&template, &layout, "D");
    assert!(
        d.extent.right() > 2.0 * IN,
        "D extends past the area: {:?}",
        d.extent
    );
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Page 281: in `lr-tb` each member lies right of the one before, or where it will not fit the
/// line's remaining width, at the left edge below the line; the line is as tall as its tallest.
#[test]
fn left_to_right_wraps_a_member_that_does_not_fit_to_the_next_line() {
    let body = format!(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"5in\">{}{}{}</subform>",
        block("B", "2in", "1in"),
        block("C", "2in", "2in"),
        block("D", "2in", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "B"), 0.0, 0.0);
    at(named(&template, &layout, "C"), 2.0 * IN, 0.0);
    at(named(&template, &layout, "D"), 0.0, 2.0 * IN);
    sized(named(&template, &layout, "S"), 5.0 * IN, 3.0 * IN);
}

/// Page 281: a member that exactly fills the line's remaining width fits it.
#[test]
fn left_to_right_keeps_a_member_that_exactly_fills_the_line() {
    let body = format!(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"6in\">{}{}{}</subform>",
        block("B", "2in", "1in"),
        block("C", "2in", "1in"),
        block("D", "2in", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "D"), 4.0 * IN, 0.0);
}

/// Pages 280–281: a member wider than the line takes a line of its own and extends past the
/// container's right edge, and the member after it starts the next line.
#[test]
fn left_to_right_gives_a_member_wider_than_the_line_a_line_of_its_own() {
    let body = format!(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"3in\">{}{}{}</subform>",
        block("B", "2in", "1in"),
        block("C", "4in", "1in"),
        block("D", "1in", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "B"), 0.0, 0.0);
    at(named(&template, &layout, "C"), 0.0, IN);
    at(named(&template, &layout, "D"), 0.0, 2.0 * IN);
}

/// Pages 275–277 and 281: an empty flowing container holds nothing, so it takes its minimum.
#[test]
fn an_empty_flowing_container_takes_its_minimum() {
    let (template, layout) = laid(
        "<subform name=\"S\" layout=\"lr-tb\" minW=\"1in\" minH=\"0.5in\"/>\
         <subform name=\"T\" layout=\"tb\" y=\"1in\"/>",
    );
    sized(named(&template, &layout, "S"), IN, 0.5 * IN);
    sized(named(&template, &layout, "T"), 0.0, 0.0);
}

/// Pages 277 and 281: fixed and growable members flow together, each by its own extent — a text
/// draw as wide as its text — and a line is as tall as its tallest member.
#[test]
fn left_to_right_flows_fixed_and_growable_members_together() {
    let body = format!(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"4in\">\
         <draw name=\"T\"><value><text>abcd</text></value></draw>{}\
         <draw name=\"U\"><value><text>ef</text></value></draw></subform>",
        block("F", "4in", "1in"),
    );
    let (template, layout) = laid(&body);
    let t = named(&template, &layout, "T");
    at(t, 0.0, 0.0);
    sized(t, 20.0, 10.0);
    at(named(&template, &layout, "F"), 0.0, 10.0);
    at(named(&template, &layout, "U"), 0.0, 10.0 + IN);
}

/// Page 277 and 281: where the width grows to a `maxW` the line wraps there; where it grows
/// without a bound, every member shares one line and the container is as wide as the line.
#[test]
fn a_growable_flowing_width_wraps_at_its_maximum_or_not_at_all() {
    let members = format!("{}{}", block("B", "2in", "1in"), block("C", "2in", "1in"));
    let body = format!(
        "<subform name=\"Max\" layout=\"lr-tb\" maxW=\"3in\">{members}</subform>\
         <subform name=\"Free\" layout=\"lr-tb\" y=\"3in\">{}{}</subform>",
        block("D", "2in", "1in"),
        block("E", "2in", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "C"), 0.0, IN);
    sized(named(&template, &layout, "Max"), 2.0 * IN, 2.0 * IN);
    at(named(&template, &layout, "E"), 2.0 * IN, 3.0 * IN);
    sized(named(&template, &layout, "Free"), 4.0 * IN, IN);
}

/// Page 282: `rl-tb` is `lr-tb` from the right — the first member at the top-right, each next to
/// the left of the one before, a member that does not fit on a new line at the right edge.
#[test]
fn right_to_left_mirrors_the_tiled_flow() {
    let body = format!(
        "<subform name=\"S\" layout=\"rl-tb\" w=\"5in\">{}{}{}</subform>",
        block("B", "2in", "1in"),
        block("C", "2in", "2in"),
        block("D", "2in", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "B"), 3.0 * IN, 0.0);
    at(named(&template, &layout, "C"), IN, 0.0);
    at(named(&template, &layout, "D"), 3.0 * IN, 2.0 * IN);
}

/// Page 282, Example 8.10: `rl-tb` rows stacked in a `tb` parent, each aligned right in it.
#[test]
fn example_8_10_right_to_left_rows_in_a_tb_parent() {
    let body = format!(
        "<subform name=\"T\" layout=\"tb\" w=\"6in\">\
         <subform name=\"sf1\" layout=\"rl-tb\" hAlign=\"right\">{}{}</subform>\
         <subform name=\"sf2\" layout=\"rl-tb\" hAlign=\"right\">{}</subform></subform>",
        block("B", "1in", "1in"),
        block("C", "2in", "1in"),
        block("D", "1in", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "sf1"), 3.0 * IN, 0.0);
    at(named(&template, &layout, "B"), 5.0 * IN, 0.0);
    at(named(&template, &layout, "C"), 3.0 * IN, 0.0);
    at(named(&template, &layout, "sf2"), 5.0 * IN, IN);
    at(named(&template, &layout, "D"), 5.0 * IN, IN);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Pages 282–284, Examples 8.11 and 8.12: a member of a tiled flow that aligns itself against
/// the flow's direction is placed in the flow's direction and declined by name, because the pages
/// show where it lies only in figures; the flow's own direction is no remark.
#[test]
fn examples_8_11_and_8_12_an_h_align_against_a_tiled_flow_is_declined_by_name() {
    let (template, layout) = laid(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"10in\">\
         <subform hAlign=\"right\" w=\"2in\" h=\"1in\" name=\"A1\"/>\
         <subform hAlign=\"left\" w=\"2in\" h=\"1in\" name=\"B1\"/></subform>\
         <subform name=\"R\" layout=\"rl-tb\" w=\"10in\" y=\"2in\">\
         <subform hAlign=\"right\" w=\"2in\" h=\"1in\" name=\"A2\"/>\
         <subform hAlign=\"center\" w=\"2in\" h=\"1in\" name=\"C2\"/></subform>",
    );
    at(named(&template, &layout, "A1"), 0.0, 0.0);
    at(named(&template, &layout, "B1"), 2.0 * IN, 0.0);
    at(named(&template, &layout, "A2"), 8.0 * IN, 2.0 * IN);
    at(named(&template, &layout, "C2"), 6.0 * IN, 2.0 * IN);
    assert_eq!(declined(&layout), ["A1", "C2"]);
}

/// Pages 268 and 280: a flowing subform placed in a positioned one lies at its offsets and
/// flows its own content; a positioned subform in a flowing one is placed by the flow, its own
/// offsets ignored, and places its members by theirs.
#[test]
fn flows_nest_inside_positioned_containers_and_the_reverse() {
    let body = format!(
        "<subform name=\"P\" x=\"1in\" y=\"1in\" w=\"6in\" h=\"6in\">\
         <subform name=\"F\" layout=\"tb\" x=\"1in\" y=\"1in\">{}\
         <subform name=\"Q\" x=\"3in\" y=\"3in\" w=\"2in\" h=\"2in\">\
         <draw name=\"D\" x=\"0.5in\" y=\"0.25in\" w=\"1in\" h=\"1in\"/></subform>\
         </subform></subform>",
        block("B", "1in", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "F"), 2.0 * IN, 2.0 * IN);
    at(named(&template, &layout, "B"), 2.0 * IN, 2.0 * IN);
    at(named(&template, &layout, "Q"), 2.0 * IN, 3.0 * IN);
    at(named(&template, &layout, "D"), 2.5 * IN, 3.25 * IN);
}

/// Pages 268 and 280: an exclusion group is transparent to layout strategy, so in a `tb` parent
/// its members stack; one that states its own `layout` (page 714's grammar) keeps it.
#[test]
fn an_exclusion_group_takes_its_parent_s_flow_unless_it_states_its_own() {
    let (template, layout) = laid(
        "<subform name=\"S\" layout=\"tb\">\
         <exclGroup name=\"G\"><field name=\"R1\" x=\"1in\" w=\"1in\" h=\"0.5in\"/>\
         <field name=\"R2\" x=\"2in\" w=\"1in\" h=\"0.5in\"/></exclGroup>\
         <exclGroup name=\"H\" layout=\"position\"><field name=\"R3\" x=\"1in\" w=\"1in\" h=\"0.5in\"/>\
         </exclGroup></subform>",
    );
    at(named(&template, &layout, "R1"), 0.0, 0.0);
    at(named(&template, &layout, "R2"), 0.0, 0.5 * IN);
    at(named(&template, &layout, "H"), 0.0, IN);
    at(named(&template, &layout, "R3"), IN, IN);
}

/// Page 280: content that will not fit the remaining height is split into the next content area
/// (page 290), which is pagination's; a fixed height overflowed, and a root taller than its
/// content area, are declined by name, the members still placed.
#[test]
fn flowing_past_a_height_or_a_content_area_is_declined_by_name() {
    let fixed = format!(
        "<subform name=\"S\" layout=\"tb\" h=\"1in\">{}{}</subform>",
        block("B", "1in", "1in"),
        block("C", "1in", "1in"),
    );
    let (template, layout) = laid(&fixed);
    at(named(&template, &layout, "C"), 0.0, IN);
    assert_eq!(declined(&layout), ["S"]);
    let (_, layout) = laid_with("layout=\"tb\"", &block("B", "1in", "11in"), "");
    assert_eq!(declined(&layout), ["A"]);
}

/// Page 327 and slice 3: a table and its rows are not placed yet, and say so by name rather than
/// placing their members by offsets a flowed layout ignores; a value the grammar does not list
/// (page 846) is declined the same way.
#[test]
fn a_table_and_an_unlisted_layout_are_declined_by_name() {
    for layout in ["table", "row", "rl-row", "diagonal"] {
        let (_, laid) = laid_with(
            &format!("layout=\"{layout}\""),
            &block("D", "1in", "1in"),
            "",
        );
        assert_eq!(declined(&laid), ["A"], "{layout}");
        assert!(
            laid.pages[0]
                .nodes
                .iter()
                .all(|node| !matches!(node.source, super::super::Source::Draw(_))),
            "{layout}"
        );
    }
}

/// Page 286: a rotated member is flowed along the turned axes, which this layout does not turn,
/// so it is declined by name.
#[test]
fn a_rotated_member_of_a_flow_is_declined_by_name() {
    let (_, layout) = laid(
        "<subform name=\"S\" layout=\"lr-tb\"><field name=\"FieldA\" rotate=\"90\" w=\"1in\" \
         h=\"1in\"/><field name=\"FieldB\" rotate=\"360\" w=\"1in\" h=\"1in\"/></subform>",
    );
    assert_eq!(declined(&layout), ["FieldA"]);
}
