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

/// Page 281: members whose widths, stated in millimetres, fill the line exactly fit it, though
/// their sum converted to points exceeds the line's by a rounding (ADR 8374): 3.3mm and 40.7mm in
/// a line of 44mm, the second at 3.3mm, 9.354 points, from the left.
#[test]
fn left_to_right_keeps_members_that_fill_the_line_in_another_unit() {
    let body = format!(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"44mm\">{}{}</subform>",
        block("B", "3.3mm", "1in"),
        block("C", "40.7mm", "1in"),
    );
    let (template, layout) = laid(&body);
    at(named(&template, &layout, "C"), 3.3 * 72.0 / 25.4, 0.0);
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

/// Page 284, Example 8.12: three members of an `lr-tb` flow that each align right lie on one
/// line, in flow order, packed against its right edge, as the figure draws them (ADR 8855).
#[test]
fn example_8_12_members_aligned_right_pack_against_the_line_s_end() {
    let (template, layout) = laid(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"10in\">\
         <subform hAlign=\"right\" w=\"2in\" h=\"1in\" name=\"A1\"/>\
         <subform hAlign=\"right\" w=\"2in\" h=\"1in\" name=\"B1\"/>\
         <subform hAlign=\"right\" w=\"2in\" h=\"1in\" name=\"C1\"/></subform>",
    );
    at(named(&template, &layout, "A1"), 4.0 * IN, 0.0);
    at(named(&template, &layout, "B1"), 6.0 * IN, 0.0);
    at(named(&template, &layout, "C1"), 8.0 * IN, 0.0);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Page 283, Example 8.11: in an `rl-tb` flow, `A1` aligned right lies at the flow's own edge
/// and `B1` aligned left at the opposite one on the same line; `C1`, centred, would come before
/// `B1`'s zone, so it starts a line of its own and is centred on it, as the figure draws them
/// (ADR 8855).
#[test]
fn example_8_11_a_centred_member_after_the_far_edge_s_starts_a_line() {
    let (template, layout) = laid(
        "<subform name=\"S\" layout=\"rl-tb\" w=\"10in\">\
         <subform hAlign=\"right\" w=\"2in\" h=\"1in\" name=\"A1\"/>\
         <subform hAlign=\"left\" w=\"2in\" h=\"1in\" name=\"B1\"/>\
         <subform hAlign=\"center\" w=\"2in\" h=\"1in\" name=\"C1\"/></subform>",
    );
    at(named(&template, &layout, "A1"), 8.0 * IN, 0.0);
    at(named(&template, &layout, "B1"), 0.0, 0.0);
    at(named(&template, &layout, "C1"), 4.0 * IN, IN);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// A centred run between a start run and an end run on one `lr-tb` line is centred on the line
/// and moved off the start run where it would overlap it.
#[test]
fn a_centred_run_is_moved_off_the_start_run() {
    let (template, layout) = laid(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"10in\">\
         <subform w=\"4.5in\" h=\"1in\" name=\"L\"/>\
         <subform hAlign=\"center\" w=\"2in\" h=\"1in\" name=\"M\"/>\
         <subform hAlign=\"right\" w=\"1in\" h=\"1in\" name=\"R\"/></subform>",
    );
    at(named(&template, &layout, "L"), 0.0, 0.0);
    at(named(&template, &layout, "M"), 4.5 * IN, 0.0);
    at(named(&template, &layout, "R"), 9.0 * IN, 0.0);
}

/// Page 845 defines `justify` for lines of text: a member of a tiled flow aligned so is placed
/// at the flow's own edge and declined by name.
#[test]
fn a_justified_member_of_a_tiled_flow_is_declined_by_name() {
    let (template, layout) = laid(
        "<subform name=\"S\" layout=\"lr-tb\" w=\"10in\">\
         <subform hAlign=\"justify\" w=\"2in\" h=\"1in\" name=\"J\"/></subform>",
    );
    at(named(&template, &layout, "J"), 0.0, 0.0);
    assert_eq!(declined(&layout), ["J"]);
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

/// Page 290: an object that does not fit what is left of its region may be placed "allowing it
/// to extend past the limits of the region"; a container whose height is fixed keeps its extent,
/// and what it flows past it is placed below, unclipped and undeclined (ADR 8173).
#[test]
fn flowing_past_a_bounded_height_extends_past_it() {
    let fixed = format!(
        "<subform name=\"S\" layout=\"tb\" h=\"1in\">{}{}</subform>",
        block("B", "1in", "1in"),
        block("C", "1in", "1in"),
    );
    let (template, layout) = laid(&fixed);
    sized(named(&template, &layout, "S"), IN, IN);
    at(named(&template, &layout, "C"), 0.0, IN);
    assert_eq!(declined(&layout), Vec::<&str>::new());
}

/// Page 846: a `layout` the template grammar does not list is declined by name rather than
/// placing its members by offsets a flowed layout ignores. A table and its rows are placed (the
/// `tables` tests).
#[test]
fn an_unlisted_layout_is_declined_by_name() {
    let (_, laid) = laid_with("layout=\"diagonal\"", &block("D", "1in", "1in"), "");
    assert_eq!(declined(&laid), ["A"]);
    assert!(
        laid.pages[0]
            .nodes
            .iter()
            .all(|node| !matches!(node.source, super::super::Source::Draw(_)))
    );
}
