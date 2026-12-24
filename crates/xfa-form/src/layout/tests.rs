//! The positioned layout, a test per rule, each expected value derived from the XFA 3.3 page it
//! names. The host's metrics are a fixed-pitch face of the test's own: every character advances
//! half the font's size, and a line reaches 0.8 of it above the baseline and 0.2 below, so a line
//! is one size tall.

use super::{
    CaptionGraphic, Layout, LayoutError, LineMetrics, Node, Rect, Source, TextMetrics, lay_out,
    lay_out_counting, lay_out_within,
};
use crate::locale::LocaleSet;
use crate::merge::FormDom;
use crate::template::{Aspect, Figure, Font, Template};
use crate::xml::parse;

mod barcodes;
mod displayed;
mod draw_widgets;
mod flowed;
mod kerning;
mod leaders;
mod page_aligned;
mod page_sets;
mod paginated;
mod plain_direction;
mod progress;
mod rich;
mod sets;
mod tables;
mod tabs;
mod turned;

/// Points in an inch and in a centimetre (page 37).
const IN: f64 = 72.0;
const CM: f64 = 72.0 / 2.54;

/// The fixed-pitch host.
struct Pitch;

impl TextMetrics for Pitch {
    fn advance(&self, font: &Font, text: &str) -> f64 {
        let chars = text.chars().fold(0.0, |n, _| n + 1.0);
        chars * font.size / 2.0
    }

    fn line(&self, font: &Font) -> LineMetrics {
        LineMetrics {
            ascent: 0.8 * font.size,
            descent: 0.2 * font.size,
        }
    }
}

/// `body`, a root subform's content, inside a template whose one page area holds a content area
/// at the origin, laid out over `data` (a `datasets` packet's `xfa:data` content, or none).
fn laid_with(root: &str, body: &str, data: &str) -> (Template, Layout) {
    laid_with_in(root, body, data, &LocaleSet::default())
}

/// [`laid_with`] in `locales`, the form's `localeSet`.
fn laid_with_in(root: &str, body: &str, data: &str, locales: &LocaleSet) -> (Template, Layout) {
    let xdp = format!(
        "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\" {root}>\
         <pageSet><pageArea name=\"X\"><medium short=\"8.5in\" long=\"11in\"/>\
         <contentArea name=\"Y\" w=\"8in\" h=\"10in\"/></pageArea>\
         </pageSet>{body}</subform></template><xfa:datasets \
         xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>{data}</xfa:data>\
         </xfa:datasets></xdp:xdp>"
    );
    laid_xdp_in(&xdp, locales)
}

fn laid(body: &str) -> (Template, Layout) {
    laid_with("", body, "")
}

fn laid_xdp(xdp: &str) -> (Template, Layout) {
    laid_xdp_in(xdp, &LocaleSet::default())
}

fn laid_xdp_in(xdp: &str, locales: &LocaleSet) -> (Template, Layout) {
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let root = tree.first("template").expect("a template");
    let template = Template::read(&tree, root);
    let form = FormDom::from_xdp(xdp.as_bytes()).expect("merges");
    let layout = lay_out(&template, &form, locales, &Pitch).expect("lays out");
    (template, layout)
}

/// The node of the first page named `name`: a container's or a draw's.
fn named<'a>(template: &Template, layout: &'a Layout, name: &str) -> &'a Node {
    layout.pages[0]
        .nodes
        .iter()
        .find(|node| {
            let stated = match node.source {
                Source::Container { template: at, .. } => {
                    template.get(at).and_then(|c| c.name.as_deref())
                }
                Source::Draw(at) => template.draw(at).and_then(|d| d.name.as_deref()),
                _ => None,
            };
            stated == Some(name)
        })
        .unwrap_or_else(|| panic!("{name} is laid out"))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn at(node: &Node, x: f64, y: f64) {
    assert!(
        near(node.extent.x, x) && near(node.extent.y, y),
        "{:?} is not at ({x}, {y})",
        node.extent
    );
}

fn sized(node: &Node, w: f64, h: f64) {
    assert!(
        near(node.extent.w, w) && near(node.extent.h, h),
        "{:?} is not {w} by {h}",
        node.extent
    );
}

/// Pages 266–267 and 288–289, Examples 7.14 and 8.17: the content area at (2, 2) cm on the page,
/// the root subform at its top-left, field B 2 cm right and down of the subform and so at (4, 4),
/// C at (4, 9), the boilerplate at (3, 14), and the background at (1, 20) from the page area's own
/// origin; the page area first, its background ahead of the content area, then the content.
#[test]
fn example_7_14_places_each_object_by_its_offsets_up_the_tree() {
    let xdp = "<template><subform name=\"A\" layout=\"position\"><pageSet><pageArea name=\"X\">\
               <draw name=\"XBackground\" x=\"1cm\" y=\"20cm\"><value><text>background text</text>\
               </value></draw><contentArea name=\"Y\" x=\"2cm\" y=\"2cm\" w=\"13cm\" h=\"15cm\"/>\
               </pageArea></pageSet><draw name=\"ABoilerplate\" x=\"1cm\" y=\"12cm\"><value>\
               <text>boilerplate text</text></value></draw><field name=\"B\" x=\"2cm\" y=\"2cm\"/>\
               <field name=\"C\" x=\"2cm\" y=\"7cm\"/></subform></template>";
    let (template, layout) = laid_xdp(xdp);
    assert_eq!(layout.pages.len(), 1);
    at(named(&template, &layout, "B"), 4.0 * CM, 4.0 * CM);
    at(named(&template, &layout, "C"), 4.0 * CM, 9.0 * CM);
    at(
        named(&template, &layout, "ABoilerplate"),
        3.0 * CM,
        14.0 * CM,
    );
    at(
        named(&template, &layout, "XBackground"),
        1.0 * CM,
        20.0 * CM,
    );
    let nodes = &layout.pages[0].nodes;
    assert!(matches!(nodes[0].source, Source::PageArea(_)));
    assert!(matches!(nodes[2].source, Source::ContentArea(_)));
    let background = nodes
        .iter()
        .position(|node| matches!(node.source, Source::Draw(_)))
        .expect("the background is placed");
    assert_eq!(
        background, 1,
        "the background comes ahead of the content area"
    );
}

/// Pages 50 and 662: an offset is from the parent's nominal content region, the nominal extent
/// less the `margin` element's insets.
#[test]
fn an_offset_is_from_the_parent_s_content_region_inside_its_margins() {
    let (template, layout) = laid(
        "<subform name=\"S\" x=\"1in\" y=\"1in\" w=\"4in\" h=\"3in\"><margin leftInset=\"1cm\" \
         topInset=\"0.5cm\" rightInset=\"2mm\" bottomInset=\"3pt\"/><draw name=\"D\" w=\"1in\" \
         h=\"1in\"/></subform>",
    );
    let subform = named(&template, &layout, "S");
    at(subform, IN, IN);
    assert!(near(subform.content.x, IN + CM) && near(subform.content.y, IN + 0.5 * CM));
    assert!(near(subform.content.w, 4.0 * IN - CM - 0.2 * CM));
    assert!(near(subform.content.h, 3.0 * IN - 0.5 * CM - 3.0));
    at(named(&template, &layout, "D"), IN + CM, IN + 0.5 * CM);
}

/// Pages 267 and 728: the offset places the anchor point, so a bottom-right anchor puts the
/// extent's top-left corner one width left and one height up of it, and a centre anchor half.
#[test]
fn the_anchor_is_the_point_the_offset_places() {
    let (template, layout) = laid(
        "<field name=\"R\" x=\"5in\" y=\"5in\" w=\"2in\" h=\"1in\" anchorType=\"bottomRight\"/>\
         <field name=\"M\" x=\"5in\" y=\"5in\" w=\"2in\" h=\"1in\" anchorType=\"middleCenter\"/>\
         <field name=\"T\" x=\"5in\" y=\"5in\" w=\"2in\" h=\"1in\"/>",
    );
    at(named(&template, &layout, "R"), 3.0 * IN, 4.0 * IN);
    at(named(&template, &layout, "M"), 4.0 * IN, 4.5 * IN);
    at(named(&template, &layout, "T"), 5.0 * IN, 5.0 * IN);
}

/// Pages 52 and 278: a draw growable on both axes is as wide as its longest line and as tall as
/// its lines together, a newline starting the next, each line a run on its own baseline.
#[test]
fn growable_text_is_as_wide_as_its_longest_line_and_as_tall_as_its_lines() {
    let (template, layout) = laid(
        "<draw name=\"D\" x=\"1in\" y=\"1in\"><font size=\"10pt\"/><value><text>ab\nabcd</text>\
         </value></draw>",
    );
    let draw = named(&template, &layout, "D");
    sized(draw, 20.0, 20.0);
    let lines: Vec<(&str, f64)> = draw
        .text
        .iter()
        .map(|run| (run.text.as_str(), run.baseline))
        .collect();
    assert_eq!(lines, [("ab", IN + 8.0), ("abcd", IN + 18.0)]);
    assert!(draw.text.iter().all(|run| near(run.x, IN)));
}

/// Page 276's table: a stated `h` fixes the height and its `minH` and `maxH` are ignored; a
/// growable height is held between them.
#[test]
fn a_stated_size_is_fixed_and_a_growable_one_held_between_its_bounds() {
    let (template, layout) = laid(
        "<draw name=\"Fixed\" w=\"1in\" h=\"1in\" minH=\"2in\"><value><text>a</text></value></draw>\
         <draw name=\"Capped\" w=\"1in\" maxH=\"12pt\"><value><text>a\nb\nc</text></value></draw>\
         <draw name=\"Floored\" w=\"1in\" minH=\"1in\"><value><text>a</text></value></draw>",
    );
    sized(named(&template, &layout, "Fixed"), IN, IN);
    sized(named(&template, &layout, "Capped"), IN, 12.0);
    sized(named(&template, &layout, "Floored"), IN, IN);
}

/// Page 277: a maximum below the minimum is swapped with it, with a warning; and a maximum of
/// zero is no limit.
#[test]
fn a_maximum_below_the_minimum_is_swapped_and_a_zero_maximum_is_no_limit() {
    let (template, layout) = laid(
        "<draw name=\"Swapped\" h=\"1in\" minW=\"2in\" maxW=\"1in\"><value><text>a</text></value>\
         </draw><draw name=\"Unlimited\" h=\"1in\" maxW=\"0\"><value><text>abcdefgh</text>\
         </value></draw>",
    );
    sized(named(&template, &layout, "Swapped"), IN, IN);
    assert!(
        layout
            .warned
            .iter()
            .any(|remark| remark.object == "Swapped")
    );
    sized(named(&template, &layout, "Unlimited"), 40.0, IN);
}

/// Page 277: growth goes away from the anchor, so a bottom-right anchored growable draw keeps its
/// bottom-right corner at its offset however large its text makes it.
#[test]
fn growth_goes_away_from_the_anchor() {
    let (template, layout) = laid(
        "<draw name=\"D\" x=\"5in\" y=\"5in\" anchorType=\"bottomRight\"><value>\
         <text>abcdef\nab</text></value></draw>",
    );
    let draw = named(&template, &layout, "D");
    sized(draw, 30.0, 20.0);
    assert!(near(draw.extent.right(), 5.0 * IN) && near(draw.extent.bottom(), 5.0 * IN));
}

/// Page 264: an area grows to hold its members' nominal extents and has no margins of its own;
/// its members are placed from its top-left corner.
#[test]
fn an_area_grows_to_hold_its_members() {
    let (template, layout) = laid(
        "<area name=\"G\" x=\"1in\" y=\"1in\"><margin leftInset=\"1in\"/><draw name=\"D\" \
         x=\"1in\" w=\"1in\" h=\"1in\"/></area>",
    );
    let area = named(&template, &layout, "G");
    at(area, IN, IN);
    sized(area, 2.0 * IN, IN);
    at(named(&template, &layout, "D"), 2.0 * IN, IN);
}

/// Pages 731–732: `hidden` and `inactive` take no part in layout, and `invisible` takes space and
/// is not drawn.
#[test]
fn presence_decides_what_is_laid_out_and_what_is_drawn() {
    let (template, layout) = laid(
        "<draw name=\"Hidden\" presence=\"hidden\" w=\"1in\" h=\"1in\"/><draw name=\"Inactive\" \
         presence=\"inactive\" w=\"1in\" h=\"1in\"/><draw name=\"Invisible\" \
         presence=\"invisible\" w=\"1in\" h=\"1in\"/>",
    );
    let names: Vec<Option<&str>> = layout.pages[0]
        .nodes
        .iter()
        .filter_map(|node| match node.source {
            Source::Draw(at) => template.draw(at).map(|d| d.name.as_deref()),
            _ => None,
        })
        .collect();
    assert_eq!(names, [Some("Invisible")]);
    assert!(!named(&template, &layout, "Invisible").visible);
}

/// Page 68: "the inner containers inherit the outer container's restricted behavior regardless of
/// their presence values", so a visible draw inside an invisible subform takes its space and is not
/// drawn, as the subform is not.
#[test]
fn what_an_invisible_container_holds_is_not_drawn() {
    let (template, layout) = laid(
        "<subform name=\"Outer\" presence=\"invisible\" w=\"2in\" h=\"2in\"><draw \
         name=\"Inner\" presence=\"visible\" w=\"1in\" h=\"1in\"/></subform><draw \
         name=\"Beside\" y=\"3in\" w=\"1in\" h=\"1in\"/>",
    );
    assert!(!named(&template, &layout, "Outer").visible);
    let inner = named(&template, &layout, "Inner");
    assert!(!inner.visible);
    sized(inner, IN, IN);
    assert!(named(&template, &layout, "Beside").visible);
}

/// Page 276: a figure does not grow, so its minimum stands for an absent size.
#[test]
fn a_figure_takes_its_minimum_for_an_absent_size() {
    let (template, layout) =
        laid("<draw name=\"Box\" minW=\"1in\" minH=\"0.5in\"><value><rectangle/></value></draw>");
    sized(named(&template, &layout, "Box"), IN, 0.5 * IN);
}

/// Pages 264–265: a content area's size is mandatory, and where one is absent the layout infers
/// it from the minimum the element states, or takes zero, and carries on.
#[test]
fn a_content_area_without_a_size_takes_its_minimum() {
    let xdp = "<template><subform name=\"A\"><pageSet><pageArea name=\"X\"><contentArea \
               name=\"Y\" w=\"5in\" minH=\"2in\"/></pageArea></pageSet></subform></template>";
    let (_, layout) = laid_xdp(xdp);
    let area = &layout.pages[0].nodes[1];
    sized(area, 5.0 * IN, 2.0 * IN);
}

/// Page 288: the layout starts at a content area of a page area of the root subform's page set,
/// and a form without one is declined, with no page made.
#[test]
fn a_form_without_a_page_area_is_declined() {
    let (_, layout) =
        laid_xdp("<template><subform name=\"A\"><field name=\"F\"/></subform></template>");
    assert_eq!(layout.pages, []);
    assert_eq!(layout.declined.len(), 1);
}

/// Pages 51 and 180: a field's content is the value the merge bound to it, and a growable field
/// is as large as that text.
#[test]
fn a_field_grows_to_its_bound_value() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"F\" x=\"1in\" y=\"1in\"/>",
        "<A><F>hello</F></A>",
    );
    let field = named(&template, &layout, "F");
    sized(field, 25.0, 10.0);
    assert_eq!(field.text[0].text, "hello");
}

/// Page 851 gives a subform set no `x`, `y`, `w`, `h` or `margin`: the subforms it holds lie in its
/// parent's content region.
#[test]
fn a_subform_set_s_subforms_lie_in_its_parent() {
    let (template, layout) = laid(
        "<subform name=\"S\" x=\"1in\" y=\"1in\" w=\"4in\" h=\"4in\"><subformSet>\
         <subform name=\"T\" x=\"1in\" y=\"0\" w=\"1in\" h=\"1in\"/></subformSet></subform>",
    );
    at(named(&template, &layout, "T"), 2.0 * IN, IN);
}

/// Page 58: a word too wide for its region is broken between characters, and a character too
/// wide by itself extends beyond it, so each line holds at least one.
#[test]
fn a_word_wider_than_its_line_breaks_between_characters() {
    let (template, layout) = laid(
        "<draw name=\"Narrow\" w=\"10pt\"><value><text>abcd</text></value></draw>\
         <draw name=\"Thin\" w=\"3pt\" y=\"1in\"><value><text>ab</text></value></draw>",
    );
    let narrow = named(&template, &layout, "Narrow");
    assert_eq!(runs(narrow), [("ab", 0.0, 8.0), ("cd", 0.0, 18.0)]);
    sized(narrow, 10.0, 20.0);
    let thin = named(&template, &layout, "Thin");
    assert_eq!(texts(thin), ["a", "b"]);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Each run's text, left edge and baseline, in order.
fn runs(node: &Node) -> Vec<(&str, f64, f64)> {
    node.text
        .iter()
        .map(|run| (run.text.as_str(), run.x, run.baseline))
        .collect()
}

/// Each run's text, in order.
fn texts(node: &Node) -> Vec<&str> {
    node.text.iter().map(|run| run.text.as_str()).collect()
}

/// Pages 56 and 58: in a fixed-width region a record's text layout units, words delimited by white
/// space, go on a line until the next cannot be placed without passing the margin; the white space
/// a line ends with stays on it, and the height grows to the lines (page 279).
#[test]
fn a_fixed_width_draw_wraps_at_white_space() {
    let (template, layout) = laid(
        "<draw name=\"D\" x=\"1in\" y=\"1in\" w=\"40pt\"><value><text>To be or not to be</text>\
         </value></draw>",
    );
    let draw = named(&template, &layout, "D");
    assert_eq!(texts(draw), ["To be or ", "not to ", "be"]);
    assert!(draw.text.iter().all(|run| near(run.x, IN)));
    sized(draw, 40.0, 30.0);
}

/// Page 56: a newline starts a new line whatever room is left, and the record after it wraps on
/// its own.
#[test]
fn a_newline_starts_a_line_and_each_record_wraps_on_its_own() {
    let (template, layout) =
        laid("<draw name=\"D\" w=\"40pt\"><value><text>ab\nTo be or not</text></value></draw>");
    assert_eq!(
        texts(named(&template, &layout, "D")),
        ["ab", "To be or ", "not"]
    );
}

/// Page 866: a field's `textEdit` is single-line unless it states `multiLine="1"`, so only then
/// does its value wrap at the field's width; page 54 lets a line that does not fit extend beyond
/// the field.
#[test]
fn a_fixed_width_field_wraps_only_where_its_text_edit_is_multi_line() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"Multi\" w=\"40pt\"><ui><textEdit multiLine=\"1\"/></ui></field>\
         <field name=\"Single\" y=\"1in\" w=\"40pt\"><ui><textEdit/></ui></field>",
        "<A><Multi>To be or not</Multi><Single>To be or not</Single></A>",
    );
    assert_eq!(
        texts(named(&template, &layout, "Multi")),
        ["To be or ", "not"]
    );
    let single = named(&template, &layout, "Single");
    assert_eq!(texts(single), ["To be or not"]);
    sized(single, 40.0, 10.0);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Page 278: in a growable width the text grows the region until a width limit is reached, and
/// there a new line starts; with no limit (a zero `maxW`, page 683) each record stays one line.
#[test]
fn a_growable_width_grows_to_its_maximum_and_wraps_there() {
    let (template, layout) = laid(
        "<draw name=\"Max\" maxW=\"40pt\"><value><text>To be or not</text></value></draw>\
         <draw name=\"Free\" y=\"1in\"><value><text>To be or not</text></value></draw>",
    );
    let max = named(&template, &layout, "Max");
    assert_eq!(texts(max), ["To be or ", "not"]);
    sized(max, 40.0, 20.0);
    let free = named(&template, &layout, "Free");
    assert_eq!(texts(free), ["To be or not"]);
    sized(free, 60.0, 10.0);
}

/// Page 61: the line height is the greater of the font's and `lineHeight`; a taller one puts its
/// space above the glyphs (ADR 7581), and a shorter one changes nothing.
#[test]
fn a_line_is_as_tall_as_the_greater_of_its_font_and_its_line_height() {
    let (template, layout) = laid(
        "<draw name=\"Tall\"><para lineHeight=\"20pt\"/><value><text>ab\ncd</text></value>\
         </draw><draw name=\"Short\" y=\"1in\"><para lineHeight=\"5pt\"/><value>\
         <text>ab\ncd</text></value></draw>",
    );
    let tall = named(&template, &layout, "Tall");
    assert_eq!(runs(tall), [("ab", 0.0, 18.0), ("cd", 0.0, 38.0)]);
    sized(tall, 10.0, 40.0);
    sized(named(&template, &layout, "Short"), 10.0, 20.0);
}

/// Pages 58 and 803: a paragraph's first line starts `textIndent` in from the left margin, and a
/// negative one hangs it out; the lines after it start at the margin, and the first line's room
/// is narrower by the indent.
#[test]
fn a_paragraph_s_first_line_is_indented_by_its_text_indent() {
    let (template, layout) = laid(
        "<draw name=\"In\" w=\"100pt\"><para textIndent=\"10pt\"/><value>\
         <text>ab\u{2029}cd\nef</text></value></draw><draw name=\"Hang\" y=\"1in\" \
         w=\"100pt\"><para marginLeft=\"10pt\" textIndent=\"-5pt\"/><value>\
         <text>ab\ncd</text></value></draw><draw name=\"Wrap\" y=\"2in\" w=\"40pt\">\
         <para textIndent=\"10pt\"/><value><text>To be or not</text></value></draw>",
    );
    let xs = |name| {
        named(&template, &layout, name)
            .text
            .iter()
            .map(|run| run.x)
            .collect::<Vec<_>>()
    };
    assert_eq!(xs("In"), [10.0, 10.0, 0.0]);
    assert_eq!(xs("Hang"), [5.0, 10.0]);
    assert_eq!(
        texts(named(&template, &layout, "Wrap")),
        ["To be ", "or not"]
    );
}

/// Page 61: plain text adds the greater of `spaceAbove` and `spaceBelow` between lines of
/// different paragraphs, and nothing above the first or below the last.
#[test]
fn paragraphs_lie_apart_by_the_greater_of_their_spaces() {
    let (template, layout) = laid(
        "<draw name=\"D\"><para spaceAbove=\"4pt\" spaceBelow=\"6pt\"/><value>\
         <text>ab\ncd\u{2029}ef</text></value></draw>",
    );
    let draw = named(&template, &layout, "D");
    assert_eq!(
        runs(draw),
        [("ab", 0.0, 8.0), ("cd", 0.0, 18.0), ("ef", 0.0, 34.0)]
    );
    sized(draw, 10.0, 36.0);
}

/// Page 59: `right` sets a line's last text layout unit against the margin, so the white space a
/// wrapped line ends with lies beyond it; `marginRight` moves that margin in (page 58).
#[test]
fn a_right_set_line_abuts_its_last_unit_on_the_right_margin() {
    let (template, layout) = laid(
        "<draw name=\"R\" w=\"40pt\"><para hAlign=\"right\" marginRight=\"6pt\"/><value>\
         <text>ab cd ef</text></value></draw>",
    );
    assert_eq!(
        runs(named(&template, &layout, "R")),
        [("ab cd ", 9.0, 8.0), ("ef", 24.0, 18.0)]
    );
}

/// Page 60: `vAlign="middle"` puts the middle of the lines at the middle of the region.
#[test]
fn a_middle_set_block_lies_in_the_middle_of_its_region() {
    let (template, layout) = laid(
        "<draw name=\"M\" w=\"100pt\" h=\"100pt\"><para vAlign=\"middle\"/><value>\
         <text>ab</text></value></draw>",
    );
    assert_eq!(runs(named(&template, &layout, "M")), [("ab", 0.0, 53.0)]);
}

/// Page 59: `justifyAll` replaces each breaking white-space character between units by a blank
/// region, all of one size, until the line fills the region; page 60: `justify` does the same
/// but sets a paragraph's last line left.
#[test]
fn justified_lines_fill_their_region() {
    let (template, layout) = laid(
        "<draw name=\"All\" w=\"100pt\"><para hAlign=\"justifyAll\"/><value>\
         <text>a b  c</text></value></draw><draw name=\"Just\" y=\"1in\" w=\"40pt\">\
         <para hAlign=\"justify\"/><value><text>aa bb cc dd</text></value></draw>",
    );
    let all = named(&template, &layout, "All");
    let blank = (100.0 - 15.0) / 3.0;
    let expected = [
        ("a", 0.0, 8.0),
        ("b", 5.0 + blank, 8.0),
        ("c", 10.0 + 3.0 * blank, 8.0),
    ];
    for (run, (text, x, baseline)) in runs(all).into_iter().zip(expected) {
        assert_eq!(run.0, text);
        assert!(near(run.1, x) && near(run.2, baseline), "{run:?}");
    }
    let last = all.text.last().expect("three units");
    assert!(near(last.x + last.advance, 100.0));
    assert_eq!(
        runs(named(&template, &layout, "Just")),
        [
            ("aa", 0.0, IN + 8.0),
            ("bb", 15.0, IN + 8.0),
            ("cc", 30.0, IN + 8.0),
            ("dd", 0.0, IN + 18.0)
        ]
    );
}

/// Page 644: a caption beside the content is as wide as its `reserve`, and its text wraps there
/// (page 56).
#[test]
fn a_caption_s_text_wraps_in_its_reserve() {
    let (template, layout) = laid(
        "<draw name=\"D\" w=\"100pt\"><caption placement=\"left\" reserve=\"30pt\"><value>\
         <text>ab cd ef</text></value></caption><value><text>x</text></value></draw>",
    );
    assert_eq!(texts(named(&template, &layout, "D")), ["ab cd ", "ef", "x"]);
}

/// What this slice does not set is declined by name: `radix` alignment (page 60), and a broken
/// line holding a character whose UAX #14 class page 56's breaking does not read — here U+0378,
/// which `LineBreak.txt` does not list. A tab (page 61), a hyphen, Basic Latin's punctuation, Greek, Arabic and
/// Armenian are read.
#[test]
fn radix_and_unread_break_classes_are_declined_by_name() {
    let (_, layout) = laid(
        "<draw name=\"Radix\"><para hAlign=\"radix\"/><value><text>1.5</text></value></draw>\
         <draw name=\"Tab\" y=\"1in\"><value><text>a\tb</text></value></draw>\
         <draw name=\"Hyphen\" y=\"2in\" w=\"20pt\"><value><text>ab-cd ef</text></value></draw>\
         <draw name=\"Plain\" y=\"3in\" w=\"20pt\"><value><text>ab cd, ef.</text></value></draw>\
         <draw name=\"Greek\" y=\"4in\" w=\"20pt\"><value><text>ab \u{3b1}\u{3b2} ef</text></value>\
         </draw>\
         <draw name=\"Arabic\" y=\"5in\" w=\"20pt\"><value><text>ab \u{627}\u{628} ef</text>\
         </value></draw>\
         <draw name=\"Armenian\" y=\"6in\" w=\"20pt\"><value><text>ab \u{531}\u{532} ef</text>\
         </value></draw>\
         <draw name=\"Unlisted\" y=\"7in\" w=\"20pt\"><value><text>ab \u{378}\u{378} ef</text>\
         </value></draw>",
    );
    let objects: Vec<&str> = layout
        .declined
        .iter()
        .map(|remark| remark.object.as_str())
        .collect();
    assert_eq!(objects, ["Radix", "Unlisted"]);
}

/// UAX #14 section 5.4 and XFA 3.3 page 66: a line broken after a soft hyphen shows a hyphenation
/// mark there (U+002D, ADR 7981), and a soft hyphen the line does not break at shows nothing and
/// takes no room — fourteen characters fill 70 points, which the fifteen with the soft hyphen
/// would pass.
#[test]
fn a_soft_hyphen_shows_a_mark_only_where_the_line_breaks() {
    let (template, layout) = laid(
        "<draw name=\"Broken\" w=\"40pt\"><value><text>Silben\u{AD}trennung</text></value>\
         </draw><draw name=\"Whole\" y=\"1in\" w=\"70pt\"><value><text>Silben\u{AD}trennung\
         </text></value></draw>",
    );
    assert_eq!(layout.declined, []);
    assert_eq!(
        texts(named(&template, &layout, "Broken")),
        ["Silben-", "trennung"]
    );
    assert_eq!(
        texts(named(&template, &layout, "Whole")),
        ["Silbentrennung"]
    );
}

/// The node budget stops a layout that would pass it (principle 3).
#[test]
fn a_layout_past_its_budget_stops() {
    let xdp = "<template><subform name=\"A\"><pageSet><pageArea><contentArea w=\"1in\" \
               h=\"1in\"/></pageArea></pageSet><draw/><draw/></subform></template>";
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let template = Template::read(&tree, 0);
    let form =
        FormDom::merge(&template, None, &crate::merge::MergeOptions::default()).expect("merges");
    assert_eq!(
        lay_out_within(&template, &form, &LocaleSet::default(), &Pitch, 3),
        Err(LayoutError::TooLarge)
    );
    assert!(lay_out_within(&template, &form, &LocaleSet::default(), &Pitch, 5).is_ok());
}

/// Pages 780–781: the page is the page area's `medium`, the long edge across in `landscape`; a
/// medium stating no size is declined by name, its stock being a key into an XDC file.
#[test]
fn the_page_is_its_page_area_s_medium() {
    let (_, layout) = laid("");
    let page = &layout.pages[0].nodes[0];
    assert!(matches!(page.source, Source::PageArea(_)));
    assert_eq!((page.extent.w, page.extent.h), (8.5 * IN, 11.0 * IN));
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);

    let sized = |medium: &str| {
        laid_xdp(&format!(
            "<template><subform name=\"A\"><pageSet><pageArea name=\"X\">{medium}\
             <contentArea w=\"1in\" h=\"1in\"/></pageArea></pageSet></subform></template>"
        ))
        .1
    };
    let landscape = sized("<medium short=\"21cm\" long=\"29.7cm\" orientation=\"landscape\"/>");
    let extent = landscape.pages[0].nodes[0].extent;
    assert!(near(extent.w, 29.7 * CM) && near(extent.h, 21.0 * CM));
    let stock = sized("<medium stock=\"letter\"/>");
    assert_eq!(stock.pages[0].nodes[0].extent.w, 0.0);
    assert_eq!(
        stock
            .declined
            .iter()
            .map(|remark| remark.object.as_str())
            .collect::<Vec<_>>(),
        ["X"]
    );
}

/// The host is asked for a font only where text is set in it: an empty field and a subform set
/// nothing, and asking would load a face for nothing (ADR 4294).
#[test]
fn a_font_is_asked_for_only_where_text_is_set_in_it() {
    struct Asked(std::cell::RefCell<Vec<String>>);
    impl TextMetrics for Asked {
        fn advance(&self, font: &Font, text: &str) -> f64 {
            self.0.borrow_mut().push(font.typeface.clone());
            Pitch.advance(font, text)
        }
        fn line(&self, font: &Font) -> LineMetrics {
            self.0.borrow_mut().push(font.typeface.clone());
            Pitch.line(font)
        }
    }
    let xdp = "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\">\
               <pageSet><pageArea><medium short=\"8.5in\" long=\"11in\"/>\
               <contentArea w=\"8in\" h=\"10in\"/></pageArea></pageSet>\
               <field name=\"F\" w=\"1in\" h=\"1in\"/>\
               <draw><font typeface=\"Arial\"/><value><text>a</text></value></draw>\
               </subform></template></xdp:xdp>";
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let template = Template::read(&tree, tree.first("template").expect("a template"));
    let form = FormDom::from_xdp(xdp.as_bytes()).expect("merges");
    let asked = Asked(std::cell::RefCell::new(Vec::new()));
    lay_out(&template, &form, &LocaleSet::default(), &asked).expect("lays out");
    let asked = asked.0.into_inner();
    assert!(
        !asked.is_empty() && asked.iter().all(|typeface| typeface == "Arial"),
        "{asked:?}"
    );
}

/// A positioned page of `count` `draw`s and `count` subforms of distinct templates, each with
/// one instance, in a root subform; laid out, it answers how many nodes the layout looked at.
fn looked_at_on_a_wide_page(count: usize) -> usize {
    use std::fmt::Write as _;
    let mut body = String::new();
    for at in 0..count {
        body.push_str("<draw w=\"1pt\" h=\"1pt\"/>");
        let _ = write!(body, "<subform name=\"S{at}\" w=\"1pt\" h=\"1pt\"/>");
    }
    let xdp = format!(
        "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\">\
         <pageSet><pageArea name=\"X\"><medium short=\"8.5in\" long=\"11in\"/>\
         <contentArea name=\"Y\" w=\"8in\" h=\"10in\"/></pageArea></pageSet>{body}\
         </subform></template></xdp:xdp>"
    );
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let template = Template::read(&tree, tree.first("template").expect("a template"));
    let form = FormDom::from_xdp(xdp.as_bytes()).expect("merges");
    let (layout, looked_at) = lay_out_counting(
        &template,
        &form,
        &LocaleSet::default(),
        &Pitch,
        super::MAX_LAYOUT_NODES,
    )
    .expect("lays out");
    // The page area, its content area, the root subform, and the draws and subforms.
    assert_eq!(
        layout.pages[0].nodes.len(),
        count.saturating_mul(2).saturating_add(3)
    );
    looked_at
}

/// XFA 3.3 states no limit on a page's objects (pages 264 and 277), so the layout's work is a
/// resource question (principle 3): finding a node's members may not cost a look at every node
/// placed before it, nor a look at every child of the Form DOM node once per template member, or
/// a page within [`super::MAX_LAYOUT_NODES`] costs its square (2489-Z01). Doubling the page at
/// most doubles the nodes looked at.
#[test]
fn a_wide_positioned_subform_lays_out_in_linear_work() {
    let small = looked_at_on_a_wide_page(1 << 11);
    let large = looked_at_on_a_wide_page(1 << 12);
    assert!(
        large <= 2 * small + 16,
        "{small} nodes looked at for 2^11 members a kind, {large} for 2^12"
    );
}

/// Appendix B (page 1515): a field holding a check box is as large as its content, the
/// `checkButton`'s `size` (page 1512, 10pt where absent), with its caption and margins; its bound
/// value is the button's state and is set as no text (2489-Z02).
#[test]
fn a_check_box_field_takes_its_check_button_size_not_its_value_s_text() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"C\" x=\"1in\" y=\"1in\"><ui><checkButton size=\"12pt\"/></ui></field>\
         <field name=\"D\" x=\"3in\" y=\"1in\"><ui><checkButton/></ui></field>",
        "<A><C>1</C><D>0</D></A>",
    );
    let check = named(&template, &layout, "C");
    sized(check, 12.0, 12.0);
    assert_eq!(check.text, []);
    sized(named(&template, &layout, "D"), 10.0, 10.0);
}

/// Pages 54 and 750: an image field's value is its image, placed in the widget's region by the
/// template's `image` and set as no text (2489-Z02); its absent size defaults to 0 (page 54).
#[test]
fn an_image_field_s_value_is_no_text_run() {
    let data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA";
    let (template, layout) = laid_with(
        "",
        "<field name=\"I\" w=\"2in\" h=\"1in\"><ui><imageEdit><margin topInset=\"2pt\"/>\
         </imageEdit></ui><value><image aspect=\"width\" contentType=\"image/png\"/></value>\
         </field>",
        &format!("<A><I>{data}</I></A>"),
    );
    let field = named(&template, &layout, "I");
    assert_eq!(field.text, []);
    assert!(layout.declined.iter().all(|remark| remark.object != "I"));
    let image = field
        .image
        .as_ref()
        .expect("the value is placed as an image");
    assert_eq!(&*image.content.data, data);
    assert_eq!(image.content.aspect, Aspect::Width);
    assert!(near(image.region.y, field.content.y + 2.0) && near(image.region.h, IN - 2.0));
}

/// Page 54: a widget's own margin insets its value inside the region it fills, and adds to the
/// field's natural size; its own border lies about that region (pages 38 and 54).
#[test]
fn a_widget_s_margin_insets_its_value_and_its_border_frames_the_region() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"T\" x=\"0\" y=\"0\"><font size=\"10pt\"/><ui><textEdit>\
         <border><edge thickness=\"1pt\"/></border><margin leftInset=\"3pt\" \
         topInset=\"4pt\"/></textEdit></ui></field>",
        "<A><T>abcd</T></A>",
    );
    let field = named(&template, &layout, "T");
    // Pitch: four characters of a 10-point font are 20 points, a line 10 points tall.
    sized(field, 23.0, 14.0);
    let widget = field.widget.as_ref().expect("the widget is framed");
    assert_eq!(widget.region, field.content);
    assert!(widget.border.is_some());
    assert!(near(field.text[0].x, 3.0));
    assert!(near(field.text[0].baseline, 4.0 + 8.0));
}

/// Page 54: a text widget whose `margin` states no inset, inside a border, takes twice the
/// border's thickness on each side and the font's descent besides on top.
#[test]
fn an_unstated_margin_inside_a_border_is_page_54_s() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"T\"><font size=\"10pt\"/><ui><textEdit><border><edge \
         thickness=\"1pt\"/></border><margin/></textEdit></ui></field>",
        "<A><T>ab</T></A>",
    );
    // 10 points of text, 2 a side across; 10 of line, 2 below and 2 + 2 (the descent) above.
    sized(named(&template, &layout, "T"), 14.0, 16.0);
}

/// Pages 650–651 and 759: a check box is its `size` square in the widget, its shape and mark
/// read, asserted where the value is the first `items` value, the on value.
#[test]
fn a_check_box_is_asserted_by_its_on_value() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"C\" w=\"30pt\" h=\"20pt\"><para hAlign=\"center\" vAlign=\"middle\"/>\
         <ui><checkButton size=\"10pt\" shape=\"round\" mark=\"star\"/></ui>\
         <items><text>yes</text><text>no</text></items></field>\
         <field name=\"D\" y=\"1in\"><ui><checkButton/></ui>\
         <items><text>yes</text><text>no</text></items></field>",
        "<A><C>yes</C><D>no</D></A>",
    );
    let field = named(&template, &layout, "C");
    let check = field
        .widget
        .as_ref()
        .and_then(|widget| widget.check)
        .expect("a check box");
    assert!(check.asserted);
    assert_eq!(check.shape, crate::template::Shape::Round);
    assert_eq!(check.mark, crate::template::Mark::Star);
    assert!(near(check.region.x, field.content.x + 10.0) && near(check.region.w, 10.0));
    assert!(near(check.region.y, field.content.y + 5.0));
    let off = named(&template, &layout, "D")
        .widget
        .as_ref()
        .and_then(|widget| widget.check)
        .expect("a check box");
    assert!(!off.asserted);
    assert_eq!(off.mark.resolved(off.shape), crate::template::Mark::Cross);
}

/// Page 643: an inline caption precedes the text content on its first line and its baseline;
/// page 644 ignores its `reserve`.
#[test]
fn an_inline_caption_precedes_the_content_on_its_first_line() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"F\" x=\"0\" y=\"0\"><font size=\"10pt\"/><caption \
         placement=\"inline\" reserve=\"1in\"><font size=\"20pt\"/><value><text>No</text>\
         </value></caption></field>",
        "<A><F>abc</F></A>",
    );
    let field = named(&template, &layout, "F");
    assert!(layout.declined.iter().all(|remark| remark.object != "F"));
    // The caption: two characters of 20 points, 20 wide; the value three of 10, 15 wide.
    sized(field, 35.0, 20.0);
    let (caption, value) = (&field.text[0], &field.text[1]);
    assert_eq!((caption.text.as_str(), value.text.as_str()), ("No", "abc"));
    assert!(near(caption.x, 0.0) && near(value.x, 20.0));
    assert!(near(caption.baseline, value.baseline));
}

/// Page 643: an inline caption before a content that is not text is declined by name.
#[test]
fn an_inline_caption_that_cannot_precede_text_is_declined() {
    let (_, layout) = laid_with(
        "",
        "<field name=\"C\"><ui><checkButton/></ui><caption placement=\"inline\"><value>\
         <text>Yes</text></value></caption></field>",
        "",
    );
    assert!(layout.declined.iter().any(|remark| remark.object == "C"));
}

/// Page 645: a caption's `value` "encloses a single unit of data content", and an image or a
/// figure is one, placed in the caption's region less the caption's margin. `F`'s caption lies
/// left in a 30-point `reserve` spanning its 40-point height (pages 643–644), so less insets of
/// 2, 3, 1 and 4 its line runs over 25 by 35 from (2, 1), and the content's text starts at 30.
/// `I`'s lies below in a 20-point `reserve`, the bottom 20 of its 50 points an inch down, with no
/// margin. An `invisible` caption takes its region and draws nothing (page 732), and page 643's
/// inline caption, which places text before text, is declined by name for a figure.
#[test]
fn a_caption_s_image_or_figure_fills_its_region() {
    let (template, layout) = laid(
        "<draw name=\"F\" w=\"100pt\" h=\"40pt\"><caption placement=\"left\" reserve=\"30pt\">\
         <margin leftInset=\"2pt\" rightInset=\"3pt\" topInset=\"1pt\" bottomInset=\"4pt\"/>\
         <value><line/></value></caption><value><text>x</text></value></draw>\
         <draw name=\"I\" y=\"1in\" w=\"100pt\" h=\"50pt\"><caption placement=\"bottom\" \
         reserve=\"20pt\"><value><image aspect=\"actual\"/></value></caption></draw>\
         <draw name=\"V\" y=\"2in\" w=\"100pt\" h=\"20pt\"><caption presence=\"invisible\" \
         reserve=\"30pt\"><value><rectangle/></value></caption><value><text>x</text></value>\
         </draw>\
         <draw name=\"N\" y=\"3in\" w=\"100pt\"><caption placement=\"inline\"><value>\
         <rectangle/></value></caption><value><text>x</text></value></draw>",
    );
    let said = |object: &str| layout.declined.iter().any(|remark| remark.object == object);
    assert!(
        !said("F") && !said("I") && !said("V"),
        "{:?}",
        layout.declined
    );
    assert!(
        layout
            .declined
            .iter()
            .any(|remark| remark.object == "N" && remark.what.contains("inline")),
        "{:?}",
        layout.declined
    );
    let line = named(&template, &layout, "F");
    let Some(CaptionGraphic::Figure { figure, region }) = &line.caption_graphic else {
        panic!("{:?} holds no figure", line.caption_graphic);
    };
    assert!(matches!(figure, Figure::Line { .. }));
    let expected = Rect {
        x: 2.0,
        y: 1.0,
        w: 25.0,
        h: 35.0,
    };
    assert_eq!(*region, expected);
    assert!(line.text.first().is_some_and(|run| near(run.x, 30.0)));
    let image = named(&template, &layout, "I");
    let Some(CaptionGraphic::Image(placed)) = &image.caption_graphic else {
        panic!("{:?} holds no image", image.caption_graphic);
    };
    let expected = Rect {
        x: 0.0,
        y: 72.0 + 30.0,
        w: 100.0,
        h: 20.0,
    };
    assert_eq!(placed.region, expected);
    assert_eq!(placed.content.aspect, Aspect::Actual);
    assert!(image.image.is_none());
    let invisible = named(&template, &layout, "V");
    assert_eq!(invisible.caption_graphic, None);
    assert!(invisible.text.first().is_some_and(|run| near(run.x, 30.0)));
}

/// Page 643: an inline caption comes before the text content, so one of two lines ends on the
/// content's first line — its first line above, its last on the content's baseline and the
/// content's first line beginning where it ends — and the field is as tall as both lines.
#[test]
fn an_inline_caption_of_two_lines_ends_on_the_content_s_first_line() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"M\" x=\"0\" y=\"0\"><font size=\"10pt\"/><caption \
         placement=\"inline\"><font size=\"10pt\"/><value><text>Name&#10;No</text></value>\
         </caption></field>",
        "<A><M>abc</M></A>",
    );
    assert!(layout.declined.iter().all(|remark| remark.object != "M"));
    let field = named(&template, &layout, "M");
    // "Name" is 20 wide, "No" 10 and "abc" 15, each line 10 tall in the test's metrics.
    sized(field, 25.0, 20.0);
    let runs: Vec<(&str, f64, f64)> = field
        .text
        .iter()
        .map(|run| (run.text.as_str(), run.x, run.baseline))
        .collect();
    assert_eq!(runs.len(), 3);
    let (name, no, value) = (runs[0], runs[1], runs[2]);
    assert_eq!((name.0, no.0, value.0), ("Name", "No", "abc"));
    assert!(near(name.1, 0.0) && near(name.2, 8.0));
    assert!(near(no.1, 0.0) && near(no.2, 18.0));
    assert!(near(value.1, 10.0) && near(value.2, 18.0));
}

/// Appendix B (page 1515): a button field's natural size is its caption and margins — the
/// caption's text, placed left of the content by default (page 643), in its font (2489-Z02,
/// 2489-Z04). Its value is set as no text.
#[test]
fn a_button_field_is_as_large_as_its_caption() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"B\"><ui><button/></ui><caption><value><text>Go</text></value></caption>\
         </field>",
        "<A><B>pressed</B></A>",
    );
    let button = named(&template, &layout, "B");
    sized(button, 10.0, 10.0);
    assert_eq!(
        button
            .text
            .iter()
            .map(|run| run.text.as_str())
            .collect::<Vec<_>>(),
        ["Go"]
    );
}

/// Page 164, Rule 3: a field displays its value through its output (`format`) picture, so the
/// layout sets and measures the formatted value, not the canonical one (2489-Z02).
#[test]
fn a_field_is_set_through_its_format_picture() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"D\"><ui><dateTimeEdit/></ui><value><date/></value><format>\
         <picture>date{DD.MM.YYYY}</picture></format></field>",
        "<A><D>2024-01-31</D></A>",
    );
    let field = named(&template, &layout, "D");
    assert_eq!(field.text[0].text, "31.01.2024");
}

/// Appendix B (page 1514): a draw holding a typed value is laid out like text, as large as the
/// value's characters, and not as a figure that takes its minimum (2489-Z03).
#[test]
fn a_typed_value_draw_grows_like_text() {
    let (template, layout) =
        laid("<draw name=\"D\"><value><integer>12345</integer></value></draw>");
    let draw = named(&template, &layout, "D");
    sized(draw, 25.0, 10.0);
    assert_eq!(draw.text[0].text, "12345");
}

/// Page 54: an image's `w` and `h` are mandatory, and where they are absent the processor may
/// default them to 0, which this layout does; one whose `w` and `h` are stated is placed at them,
/// its image in its content region (pages 750 and 1513; 2489-Z03).
#[test]
fn an_image_draw_without_a_size_takes_its_minimum() {
    let (template, layout) = laid(
        "<draw name=\"P\"><value><image contentType=\"image/png\">iVBORw0KGgo=</image></value>\
         </draw><draw name=\"Q\" w=\"1in\" h=\"2in\"><value><image/></value></draw>",
    );
    assert_eq!(layout.declined, []);
    sized(named(&template, &layout, "P"), 0.0, 0.0);
    let draw = named(&template, &layout, "Q");
    sized(draw, IN, 2.0 * IN);
    let image = draw.image.as_ref().expect("the image is placed");
    assert_eq!(image.region, draw.content);
}

/// Pages 278–279, Example 8.6: a growable field with a caption region reserved below it grows to
/// hold its five lines and the 1 cm caption region, and its text sits just above that region
/// (2489-Z04).
#[test]
fn example_8_6_places_the_text_above_the_caption_region() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"FieldA\" x=\"2cm\" y=\"2cm\" w=\"15cm\"><para vAlign=\"bottom\" \
         hAlign=\"left\"/><caption placement=\"bottom\" reserve=\"1cm\"/></field>",
        "<A><FieldA>To be&#10;Whether&#10;The slings&#10;Or to take&#10;And by</FieldA></A>",
    );
    let field = named(&template, &layout, "FieldA");
    sized(field, 15.0 * CM, 50.0 + CM);
    let last = field.text.last().expect("five lines");
    assert_eq!(field.text.len(), 5);
    assert!(near(last.baseline, 2.0 * CM + 48.0), "{last:?}");
    assert!(last.baseline + 2.0 <= field.extent.bottom() - CM + 1e-9);
}

/// Page 800 (`para`): `hAlign="right"` sets each line against the right of the content region,
/// and `center` in its middle; `marginLeft` indents a left-set line (2489-Z04).
#[test]
fn a_para_aligns_its_lines() {
    let (template, layout) = laid(
        "<draw name=\"R\" x=\"0\" y=\"0\" w=\"100pt\"><para hAlign=\"right\"/><value>\
         <text>ab</text></value></draw><draw name=\"C\" x=\"0\" y=\"1in\" w=\"100pt\">\
         <para hAlign=\"center\"/><value><text>ab</text></value></draw><draw name=\"L\" x=\"0\" \
         y=\"2in\" w=\"100pt\"><para marginLeft=\"6pt\"/><value><text>ab</text></value></draw>",
    );
    assert!(near(named(&template, &layout, "R").text[0].x, 90.0));
    assert!(near(named(&template, &layout, "C").text[0].x, 45.0));
    assert!(near(named(&template, &layout, "L").text[0].x, 6.0));
}

/// Page 758: a choice list with two `items`, one flagged `save`, displays the item that stands
/// where its saved value stands; page 643: a `right` caption's region lies right of the content and
/// a `top` one's above it, each as large as its text where it reserves nothing.
#[test]
fn a_choice_list_shows_its_display_item_beside_its_caption() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"L\"><ui><choiceList/></ui><items><text>Austria</text><text>Peru</text>\
         </items><items save=\"1\"><text>AT</text><text>PE</text></items><caption \
         placement=\"right\"><value><text>Land</text></value></caption></field><field \
         name=\"T\" y=\"1in\"><caption placement=\"top\"><value><text>Up</text></value>\
         </caption></field>",
        "<A><L>PE</L><T>abcdef</T></A>",
    );
    let list = named(&template, &layout, "L");
    sized(list, 20.0 + 20.0, 10.0);
    let texts: Vec<_> = list
        .text
        .iter()
        .map(|run| (run.text.as_str(), run.x))
        .collect();
    assert_eq!(texts, [("Land", 20.0), ("Peru", 0.0)]);
    let top = named(&template, &layout, "T");
    sized(top, 30.0, 20.0);
    assert!(near(top.text[1].baseline, IN + 10.0 + 8.0));
}

/// Pages 653 and 483: a list open whenever the field is visible shows every display item, one row
/// each, and highlights the rows whose saved values its value holds — page 198's newline-separated
/// values for `multiSelect`, a value no item saves highlighting nothing; the field grows to its
/// rows (ADR 8406).
#[test]
fn an_open_choice_list_shows_its_rows_and_highlights_its_selection() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"L\" w=\"2in\"><ui><choiceList open=\"multiSelect\"/></ui><items>\
         <text>Austria</text><text>Peru</text><text>Chile</text></items><items save=\"1\">\
         <text>AT</text><text>PE</text><text>CL</text></items></field>\
         <field name=\"M\" y=\"2in\" w=\"2in\"><ui><choiceList open=\"always\"/></ui>\
         <items><text>one</text><text>two</text></items></field>",
        "<A><L><value>CL</value><value>XX</value><value>AT</value></L><M>three</M></A>",
    );
    assert_eq!(layout.declined, []);
    let list = named(&template, &layout, "L");
    sized(list, 144.0, 30.0);
    let rows: Vec<_> = list.text.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(rows, ["Austria", "Peru", "Chile"]);
    let widget = list.widget.as_ref().expect("a widget");
    let tops: Vec<_> = widget
        .selected
        .iter()
        .map(|row| row.y - widget.region.y)
        .collect();
    assert_eq!(tops, [0.0, 20.0]);
    assert!(
        widget
            .selected
            .iter()
            .all(|row| near(row.h, 10.0) && near(row.w, widget.region.w))
    );
    let other = named(&template, &layout, "M");
    let rows: Vec<_> = other.text.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(rows, ["one", "two"]);
    assert_eq!(other.widget.as_ref().expect("a widget").selected, []);
}

/// A layout node names its Form DOM node, and a host reads that node's value through
/// [`FormDom::node`]: what it needs to draw a check box's state or hit-test a widget (2489-Z13).
#[test]
fn a_container_s_form_node_is_readable_by_a_host() {
    let xdp = "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\">\
               <pageSet><pageArea name=\"X\"><contentArea name=\"Y\" w=\"8in\" h=\"10in\"/>\
               </pageArea></pageSet><field name=\"C\"><ui><checkButton/></ui></field></subform>\
               </template><xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
               <xfa:data><A><C>1</C></A></xfa:data></xfa:datasets></xdp:xdp>";
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let template = Template::read(&tree, tree.first("template").expect("a template"));
    let form = FormDom::from_xdp(xdp.as_bytes()).expect("merges");
    let layout = lay_out(&template, &form, &LocaleSet::default(), &Pitch).expect("lays out");
    let check = named(&template, &layout, "C");
    let Source::Container { form: at, .. } = check.source else {
        panic!("a container");
    };
    let node = form.node(at).expect("the layout's index is the Form DOM's");
    assert_eq!(node.value, Some("1"));
    assert_eq!(
        template.get(node.template).and_then(|c| c.name.as_deref()),
        Some("C")
    );
}

/// XFA 3.3 page 211: a draw's `value` is its proper `setProperty` target, and the text copied from
/// the data is what the draw sets; a copy into its font's `size` sets the text at that size.
#[test]
fn page_211_a_draw_sets_the_value_and_size_copied_into_it() {
    let (template, layout) = laid_with(
        "layout=\"position\"",
        "<draw name=\"Heading\" w=\"4in\" h=\"1in\"><value><text>Template</text></value>\
         <setProperty ref=\"$data.A.Title\" target=\"value\"/>\
         <setProperty ref=\"$data.A.Size\" target=\"font.size\"/></draw>",
        "<A><Title>From data</Title><Size>12pt</Size></A>",
    );
    let draw = named(&template, &layout, "Heading");
    assert_eq!(draw.text[0].text, "From data");
    assert!(near(draw.text[0].font.size, 12.0));
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Page 211: a field's copied typeface is the one its value is set in; a copied tool tip is a
/// property no layout draws, and is named as not applied.
#[test]
fn page_211_a_copy_the_layout_does_not_apply_is_named() {
    let (template, layout) = laid_with(
        "layout=\"position\"",
        "<field name=\"F\" w=\"2in\" h=\"1in\"><ui><textEdit/></ui>\
         <setProperty ref=\"$data.A.Face\" target=\"font.typeface\"/>\
         <setProperty ref=\"$data.A.Tip\" target=\"assist.toolTip\"/></field>",
        "<A><F>value</F><Face>Myriad Pro</Face><Tip>Help</Tip></A>",
    );
    let field = named(&template, &layout, "F");
    assert_eq!(field.text[0].text, "value");
    assert_eq!(field.text[0].font.typeface, "Myriad Pro");
    let names: Vec<&str> = layout.declined.iter().map(|r| r.object.as_str()).collect();
    assert_eq!(names, ["F.assist.toolTip"]);
}

/// Pages 212–213, Example 4.71: the choice list displays the label of the item whose value the
/// data saved — `Mastercard` for `MC` — from the items `bindItems` made, the template's lost.
#[test]
fn example_4_71_a_choice_list_displays_the_bound_items_label() {
    let (template, layout) = laid_with(
        "layout=\"position\"",
        "<field name=\"CardName\" w=\"3in\" h=\"1in\">\
         <bindItems ref=\"$data.A.ccs.cc[*]\" labelRef=\"uiname\" valueRef=\"token\"/>\
         <items><text>Old</text></items><items save=\"1\"><text>MC</text></items>\
         <ui><choiceList/></ui></field>",
        "<A><ccs><cc uiname=\"Visa\" token=\"VISA\"/><cc uiname=\"Mastercard\" token=\"MC\"/>\
         </ccs><CardName>MC</CardName></A>",
    );
    assert_eq!(
        named(&template, &layout, "CardName").text[0].text,
        "Mastercard"
    );
}

/// Page 877: a `draw`'s `ui` controls how its content is presented. A text widget frames it in
/// its own border, and page 54 gives such a widget whose `margin` states no inset twice the
/// border's thickness on each side and the font's descent besides on top; a widget a draw's fixed
/// value is not drawn in is declined by name, and the value set as text.
#[test]
fn a_draw_s_text_widget_frames_its_value_and_another_widget_is_declined() {
    let (template, layout) = laid(
        "<draw name=\"T\" w=\"2in\" h=\"1in\"><ui><textEdit><border><edge thickness=\"1pt\"/>\
         </border><margin/></textEdit></ui><font size=\"10pt\"/><value><text>abc</text></value>\
         </draw><draw name=\"C\" y=\"2in\"><ui><checkButton/></ui><value><text>1</text></value>\
         </draw>",
    );
    let framed = named(&template, &layout, "T");
    let widget = framed.widget.as_ref().expect("a widget frame");
    assert!(widget.border.is_some());
    assert!(near(widget.region.w, 144.0) && near(widget.region.h, 72.0));
    let value = framed.text.first().expect("its value");
    assert!(near(value.x, 2.0), "{}", value.x);
    // Its top margin: two points of border and the font's descent, 2; the line's baseline 8 below.
    assert!(near(value.baseline, 2.0 + 2.0 + 8.0), "{}", value.baseline);
    assert!(layout.declined.iter().all(|remark| remark.object != "T"));
    assert!(layout.declined.iter().any(|remark| remark.object == "C"));
    assert!(named(&template, &layout, "C").widget.is_none());
}

/// Page 832: a `signature` widget states a `border` and a `margin`; page 54 counts it a text
/// widget, so a `margin` stating no inset inside a border is twice the border's thickness a side
/// and the font's descent besides on top. Page 1517 leaves its content to the implementation and
/// page 567 says it never holds user data: it is its frame, with no text even where data binds to
/// it, named in `signatures` and not declined.
#[test]
fn a_signature_is_its_frame_and_is_named() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"S\"><font size=\"10pt\"/><ui><signature><border><edge \
         thickness=\"1pt\"/></border><margin/></signature></ui></field>\
         <field name=\"U\" y=\"1in\" w=\"2in\" h=\"1in\"><ui><signature/></ui></field>",
        "<A><S>data</S></A>",
    );
    let field = named(&template, &layout, "S");
    // No content: 2 points a side across, 2 below, and 2 + 2 (the descent) above.
    sized(field, 4.0, 6.0);
    let widget = field.widget.as_ref().expect("the widget is framed");
    assert!(widget.border.is_some());
    assert_eq!(field.text, []);
    let unframed = named(&template, &layout, "U");
    assert!(near(unframed.extent.w, 144.0) && near(unframed.extent.h, 72.0));
    assert!(
        unframed
            .widget
            .as_ref()
            .is_some_and(|widget| widget.border.is_none())
    );
    assert_eq!(layout.signatures, ["S", "U"]);
    assert!(
        layout
            .declined
            .iter()
            .all(|remark| remark.object != "S" && remark.object != "U"),
        "{:?}",
        layout.declined
    );
}

/// Page 805: a password field shows its `passwordChar` in place of each character of its value,
/// an asterisk where it states none; the value itself is never set.
#[test]
fn a_password_is_shown_as_its_echo_character() {
    let (template, layout) = laid_with(
        "",
        "<field name=\"P\"><ui><passwordEdit/></ui></field>\
         <field name=\"Q\" y=\"1in\"><ui><passwordEdit passwordChar=\"#\"/></ui></field>",
        "<A><P>secret</P><Q>abc</Q></A>",
    );
    assert!(layout.declined.iter().all(|remark| remark.object != "P"));
    let shown = |name| {
        named(&template, &layout, name)
            .text
            .iter()
            .map(|run| run.text.clone())
            .collect::<String>()
    };
    assert_eq!(shown("P"), "******");
    assert_eq!(shown("Q"), "###");
}

/// Pages 226–229: a draw whose prototype reference the reading does not follow — here one naming
/// its prototype in another document, which this reader does not fetch — keeps only what it
/// states itself, so the layout declines the reference by its text, once for the two draws that
/// name it, rather than laying them out in the defaults silently (ADR 8447). A reference naming no element
/// of the template is said by the reading and declines nothing: page 229's defaults are what the
/// form specifies (ADR 8462).
#[test]
fn an_unfollowed_prototype_reference_is_declined_by_its_text() {
    let reference = "styles.xdp#som($template.#subform.stylesheet.a_Para)";
    let (template, layout) = laid(&format!(
        "<draw name=\"D\" usehref=\"{reference}\"><value><text>a</text></value></draw>\
         <draw name=\"E\" usehref=\"{reference}\"><value><text>b</text></value></draw>\
         <draw name=\"F\" usehref=\".#som($template.#subform.missing)\"><value><text>c</text>\
         </value></draw>"
    ));
    assert_eq!(template.prototypes_unfollowed().len(), 3);
    assert_eq!(
        layout
            .declined
            .iter()
            .map(|remark| remark.object.as_str())
            .collect::<Vec<_>>(),
        [reference]
    );
}

/// The comb field `name` of `layout`: its widget frame, and its text's characters with where each
/// starts across its widget's region.
fn comb_of<'l>(
    template: &Template,
    layout: &'l Layout,
    name: &str,
) -> (&'l super::WidgetFrame, Vec<(String, f64)>) {
    let field = named(template, layout, name);
    let widget = field.widget.as_ref().expect("the widget is framed");
    let runs = field
        .text
        .iter()
        .map(|run| (run.text.clone(), run.x - widget.region.x))
        .collect();
    (widget, runs)
}

/// Page 657: a comb is "presented with vertical lines between the character positions", whose
/// count `numberOfCells` "\[s]pecifies"; "\[e]ach tine of the comb is the full height of the field.
/// Each tine's color and width is that defined for the widget border's third (bottom) edge." Eight
/// cells across two inches are 18 points each; a character of the test metrics' 5 points is
/// centred in its cell, 6.5 points in. The comb here is a prototype's, reached through a `proto`
/// (ADR 8693), and a draw's comb is placed as a field's (ADR 8749).
#[test]
fn a_comb_places_one_character_to_each_cell_between_tines() {
    let (template, layout) = laid(
        "<proto><field name=\"combed\"><ui><textEdit><border><edge thickness=\"1pt\"/>\
         <edge thickness=\"1pt\"/><edge thickness=\"2pt\"/></border><comb numberOfCells=\"8\"/>\
         </textEdit></ui></field></proto>\
         <field name=\"F\" w=\"2in\" h=\"0.3in\" usehref=\".#som($template.#subform.combed)\">\
         <value><text>31121960</text></value></field>\
         <draw name=\"D\" y=\"1in\" w=\"2in\" h=\"0.3in\"><ui><textEdit><comb numberOfCells=\"8\"/>\
         </textEdit></ui><value><text>ab</text></value></draw>",
    );
    assert!(
        !layout
            .declined
            .iter()
            .any(|remark| remark.what.contains("comb")),
        "{:?}",
        layout.declined
    );
    let (widget, runs) = comb_of(&template, &layout, "F");
    let expected: Vec<_> = "31121960"
        .chars()
        .zip(0_u32..)
        .map(|(c, cell)| (c.to_string(), 18.0 * f64::from(cell) + 6.5))
        .collect();
    assert_eq!(runs.len(), 8);
    for ((text, x), (want, at)) in runs.iter().zip(&expected) {
        assert!(text == want && near(*x, *at), "{runs:?}");
    }
    let baselines: Vec<f64> = named(&template, &layout, "F")
        .text
        .iter()
        .map(|run| run.baseline)
        .collect();
    assert!(
        baselines
            .iter()
            .all(|&baseline| near(baseline, baselines[0]))
    );
    let tines: Vec<f64> = widget.tines().iter().map(|x| x - widget.region.x).collect();
    assert_eq!(tines.len(), 7);
    assert!(
        tines
            .iter()
            .zip(1_u32..)
            .all(|(x, tine)| near(*x, 18.0 * f64::from(tine)))
    );
    let comb = widget.comb.expect("a comb");
    assert_eq!(comb.cells, 8);
    let tine = comb.tine.expect("the border's bottom edge");
    assert!(near(tine.pen.thickness, 2.0));
    let (_, drawn) = comb_of(&template, &layout, "D");
    assert_eq!(drawn.len(), 2);
    assert!(near(drawn[1].1, 18.0 + 6.5), "{drawn:?}");
}

/// Page 657: "When the value is 0 the XFA processor falls back upon the maxChars property of the
/// associated text element. If that is also 0 or unspecified then the XFA processor draws one
/// cell." Page 488 makes the comb "part of this border", so a widget that draws no border draws
/// no tine, and its characters still take their cells (ADR 8749); an empty comb is still framed.
#[test]
fn a_comb_s_cells_fall_back_on_max_chars_and_then_one() {
    let (template, layout) = laid(
        "<field name=\"M\" w=\"2in\" h=\"0.3in\"><ui><textEdit><comb numberOfCells=\"0\"/>\
         </textEdit></ui><value><text maxChars=\"4\">ab</text></value></field>\
         <field name=\"O\" y=\"1in\" w=\"2in\" h=\"0.3in\"><ui><textEdit><comb/></textEdit></ui>\
         <value><text/></value></field>\
         <field name=\"E\" y=\"2in\" w=\"2in\" h=\"0.3in\"><ui><textEdit><border><edge/>\
         </border><comb numberOfCells=\"6\"/></textEdit></ui></field>",
    );
    let (widget, runs) = comb_of(&template, &layout, "M");
    assert_eq!(widget.comb.map(|comb| comb.cells), Some(4));
    assert!(widget.comb.is_some_and(|comb| comb.tine.is_none()));
    assert_eq!(widget.tines().len(), 3);
    // Four cells of 36 points: the second character starts 36 + 15.5 in.
    assert!(near(runs[1].1, 51.5), "{runs:?}");
    let (one, _) = comb_of(&template, &layout, "O");
    assert_eq!(one.comb.map(|comb| comb.cells), Some(1));
    assert_eq!(one.tines(), []);
    let field = named(&template, &layout, "E");
    let empty = field.widget.as_ref().expect("the widget is framed");
    assert_eq!(field.text, []);
    assert_eq!(empty.tines().len(), 5);
    assert!(empty.comb.is_some_and(|comb| comb.tine.is_some()));
}

/// Page 657: "the combining characters count as characters but do not contribute to the cell
/// count": an acute accent sits in its letter's cell. Data longer than the cells "is preserved at
/// the cost of a less than optimal appearance", so a sixth character takes a sixth cell of the
/// same width past the widget's right edge (ADR 8749).
#[test]
fn a_combining_character_shares_its_base_s_cell_and_excess_runs_past_the_edge() {
    let (template, layout) = laid(
        "<field name=\"C\" w=\"2in\" h=\"0.3in\"><ui><textEdit><comb numberOfCells=\"4\"/>\
         </textEdit></ui><value><text>e\u{301}x</text></value></field>\
         <field name=\"X\" y=\"1in\" w=\"2in\" h=\"0.3in\"><ui><textEdit><comb numberOfCells=\"4\"/>\
         </textEdit></ui><value><text>abcdef</text></value></field>",
    );
    let (_, runs) = comb_of(&template, &layout, "C");
    let texts: Vec<_> = runs.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(texts, ["e\u{301}", "x"]);
    // The accented letter advances 10 points in the test metrics: (36 - 10) / 2 into cell 0.
    assert!(
        near(runs[0].1, 13.0) && near(runs[1].1, 36.0 + 15.5),
        "{runs:?}"
    );
    let (widget, excess) = comb_of(&template, &layout, "X");
    assert_eq!(excess.len(), 6);
    assert!(near(excess[5].1, 5.0 * 36.0 + 15.5), "{excess:?}");
    assert!(excess[5].1 > widget.region.w);
}

/// Page 657 says nothing of where fewer characters than cells lie; the paragraph's `hAlign`
/// places the run of filled cells — `right` against the last, `center` in the middle, the odd
/// cell to the right — a choice (ADR 8749).
#[test]
fn h_align_places_the_filled_cells_among_the_comb_s() {
    let (template, layout) = laid(
        "<field name=\"R\" w=\"2in\" h=\"0.3in\"><para hAlign=\"right\"/><ui><textEdit>\
         <comb numberOfCells=\"8\"/></textEdit></ui><value><text>abc</text></value></field>\
         <field name=\"M\" y=\"1in\" w=\"2in\" h=\"0.3in\"><para hAlign=\"center\"/><ui><textEdit>\
         <comb numberOfCells=\"8\"/></textEdit></ui><value><text>abc</text></value></field>",
    );
    let (_, right) = comb_of(&template, &layout, "R");
    assert!(near(right[0].1, 5.0 * 18.0 + 6.5), "{right:?}");
    let (_, centre) = comb_of(&template, &layout, "M");
    assert!(near(centre[0].1, 2.0 * 18.0 + 6.5), "{centre:?}");
}

/// Page 657: "Rich text is not supported in comb fields." Such a value is declined by name and
/// set as a line; the comb's tines stay (ADR 8749).
#[test]
fn rich_text_in_a_comb_is_declined_by_name() {
    let (template, layout) = laid(
        "<field name=\"T\" w=\"2in\" h=\"0.3in\"><ui><textEdit allowRichText=\"1\">\
         <border><edge/></border><comb numberOfCells=\"8\"/></textEdit></ui><value>\
         <exData contentType=\"text/html\"><body xmlns=\"http://www.w3.org/1999/xhtml\"><p>ab</p>\
         </body></exData></value></field>",
    );
    let combed: Vec<_> = layout
        .declined
        .iter()
        .filter(|remark| remark.what.contains("comb"))
        .map(|remark| remark.object.as_str())
        .collect();
    assert_eq!(combed, ["T"], "{:?}", layout.declined);
    let (widget, _) = comb_of(&template, &layout, "T");
    assert_eq!(widget.tines().len(), 7);
}

/// Pages 56 and 748: auto-hyphenation is used "when wrapping text from one line to the next";
/// this layout does not hyphenate, so a text whose paragraph enables it is declined by name where
/// it wraps, plain or rich, and laid out as it is where it does not (ADR 8463). The fixed-pitch
/// host sets every character 5 points wide.
#[test]
fn auto_hyphenation_is_declined_where_a_line_wraps() {
    let draw = |name: &str, width: &str, value: &str| {
        format!(
            "<draw name=\"{name}\" w=\"{width}\"><para><hyphenation hyphenate=\"1\"/></para>\
             <value>{value}</value></draw>"
        )
    };
    let rich = "<exData contentType=\"text/html\"><body \
                xmlns=\"http://www.w3.org/1999/xhtml\"><p>aaaa bbbb</p></body></exData>";
    let (template, layout) = laid(&format!(
        "{}{}{}{}",
        draw("Wraps", "30pt", "<text>aaaa bbbb</text>"),
        draw("Fits", "4in", "<text>aaaa bbbb</text>"),
        draw("RichWraps", "30pt", rich),
        "<draw name=\"Off\" w=\"30pt\"><value><text>aaaa bbbb</text></value></draw>",
    ));
    let mut declined: Vec<_> = layout
        .declined
        .iter()
        .filter(|remark| remark.what.contains("auto-hyphenation"))
        .map(|remark| remark.object.as_str())
        .collect();
    declined.sort_unstable();
    assert_eq!(declined, ["RichWraps", "Wraps"]);
    assert_eq!(template.prototypes_unfollowed(), []);
}
