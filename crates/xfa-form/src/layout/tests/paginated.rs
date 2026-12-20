//! Pagination — content poured from content area to content area and page to page, splitting,
//! breaks, the page sets' strategies and `keep` — a test per rule, each expected value derived
//! from the XFA 3.3 page it names, with the positioned layout's fixed-pitch host (a line of the
//! default ten-point font is ten points tall).

use super::{IN, Layout, Node, Source, Template, laid_xdp, near};

/// A page area named `name` stating `attributes`, of a letter-sized medium, holding `contents`.
pub(super) fn area(name: &str, attributes: &str, contents: &str) -> String {
    format!(
        "<pageArea name=\"{name}\" {attributes}><medium short=\"8.5in\" long=\"11in\"/>{contents}\
         </pageArea>"
    )
}

/// A content area at the page's top left, `h` tall.
pub(super) fn content(h: &str) -> String {
    format!("<contentArea w=\"8in\" h=\"{h}\"/>")
}

/// A draw of a fixed size and no content, which page 292 keeps intact.
pub(super) fn block(name: &str, h: &str) -> String {
    format!("<draw name=\"{name}\" w=\"1in\" h=\"{h}\"/>")
}

/// A subform named `name` holding `body`, after `attributes` and the properties `inside`.
pub(super) fn subform(name: &str, attributes: &str, inside: &str) -> String {
    format!("<subform name=\"{name}\" layout=\"tb\" {attributes}>{inside}</subform>")
}

/// A `tb` root subform holding the page set `set` and `body`.
pub(super) fn paged(set: &str, body: &str) -> (Template, Layout) {
    laid_xdp(&format!(
        "<template><subform name=\"R\" layout=\"tb\">{set}{body}</subform></template>"
    ))
}

/// The name of a node's template object.
pub(super) fn name_of<'t>(template: &'t Template, node: &Node) -> Option<&'t str> {
    match node.source {
        Source::Container { template: at, .. } | Source::PageArea(at) | Source::Laid(at) => {
            template.get(at).and_then(|c| c.name.as_deref())
        }
        Source::Draw(at) => template.draw(at).and_then(|d| d.name.as_deref()),
        Source::ContentArea(_) => None,
    }
}

/// Each page's page area, by name.
pub(super) fn page_areas<'t>(template: &'t Template, layout: &Layout) -> Vec<&'t str> {
    layout
        .pages
        .iter()
        .map(|page| {
            page.nodes
                .first()
                .and_then(|node| name_of(template, node))
                .unwrap_or("?")
        })
        .collect()
}

/// The nodes named `name` on the page `page`.
pub(super) fn on<'l>(
    template: &Template,
    layout: &'l Layout,
    page: usize,
    name: &str,
) -> Vec<&'l Node> {
    layout.pages[page]
        .nodes
        .iter()
        .filter(|node| name_of(template, node) == Some(name))
        .collect()
}

/// The one node named `name` on the page `page`.
pub(super) fn one<'l>(
    template: &Template,
    layout: &'l Layout,
    page: usize,
    name: &str,
) -> &'l Node {
    let found = on(template, layout, page, name);
    assert_eq!(found.len(), 1, "{name} is on page {page} once");
    found[0]
}

/// A field of `lines` lines of text, each one character.
pub(super) fn lines(name: &str, lines: usize, inside: &str) -> String {
    let text: Vec<String> = (0..lines).map(|n| (n % 10).to_string()).collect();
    format!(
        "<field name=\"{name}\" w=\"2in\" {inside}><ui><textEdit multiLine=\"1\"/></ui><value>\
         <text>{}</text></value></field>",
        text.join("\n")
    )
}

/// Pages 290, 294 and 295: an object that will not fit the rest of the content area and may not
/// split is moved whole to the next one, here the first of a new page of the same page area,
/// and the root subform it lies in is split around it, a fragment on each page.
#[test]
fn an_unsplittable_object_moves_whole_to_the_next_page() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let body = [block("B", "4in"), block("C", "4in"), block("D", "4in")].concat();
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["X", "X"]);
    let moved = one(&template, &layout, 1, "D");
    assert!(near(moved.extent.y, 0.0), "{:?}", moved.extent);
    assert_eq!(on(&template, &layout, 0, "D").len(), 0);
    assert!(near(one(&template, &layout, 0, "R").extent.h, 8.0 * IN));
    assert!(near(one(&template, &layout, 1, "R").extent.h, 4.0 * IN));
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Page 294: a full content area gives way to the next content area of the same page area in
/// document order before a new page is begun.
#[test]
fn the_next_content_area_of_the_page_comes_before_a_new_page() {
    let contents = "<contentArea w=\"8in\" h=\"5in\"/>\
                    <contentArea x=\"0.25in\" y=\"5.5in\" w=\"8in\" h=\"5in\"/>";
    let set = format!("<pageSet>{}</pageSet>", area("X", "", contents));
    let (template, layout) = paged(&set, &[block("B", "3in"), block("C", "3in")].concat());
    assert_eq!(layout.pages.len(), 1);
    let moved = one(&template, &layout, 0, "C");
    assert!(near(moved.extent.x, 0.25 * IN) && near(moved.extent.y, 5.5 * IN));
}

/// Page 291: text splits below any line, at the line's lowest descender: a content area an inch
/// tall holds seven ten-point lines, and the other three continue at the top of the next page.
#[test]
fn text_splits_between_its_lines() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("1in")));
    let (template, layout) = paged(&set, &lines("F", 10, ""));
    assert_eq!(layout.pages.len(), 2);
    let top = one(&template, &layout, 0, "F");
    let rest = one(&template, &layout, 1, "F");
    assert_eq!((top.text.len(), rest.text.len()), (7, 3));
    assert!(near(top.extent.h, 70.0), "{:?}", top.extent);
    assert!(near(rest.extent.y, 0.0) && near(rest.extent.h, 30.0));
    // The first line of the second fragment has its ascent above its baseline (page 52).
    assert!(near(rest.text[0].baseline, 8.0), "{:?}", rest.text[0]);
    assert_eq!(rest.text[0].text, "7");
}

/// Page 292's Example 8.18: a subform kept intact is treated as unsplittable and placed whole in
/// the next content area; without the keep it splits between the lines of its field.
#[test]
fn a_subform_kept_intact_moves_whole_where_it_would_split() {
    let contents = "<contentArea w=\"8in\" h=\"1in\"/>\
                    <contentArea y=\"2in\" w=\"8in\" h=\"2in\"/>";
    let set = format!("<pageSet>{}</pageSet>", area("X", "", contents));
    let laid = |keep: &str| {
        paged(
            &set,
            &[
                block("C", "0.5in"),
                subform("D", "", &format!("{keep}{}", lines("F", 10, ""))),
            ]
            .concat(),
        )
    };
    let (template, kept) = laid("<keep intact=\"contentArea\"/>");
    let whole = one(&template, &kept, 0, "D");
    assert!(near(whole.extent.y, 2.0 * IN), "{:?}", whole.extent);
    assert_eq!(one(&template, &kept, 0, "F").text.len(), 10);
    let (template, split) = laid("");
    assert_eq!(
        on(&template, &split, 0, "D").len(),
        2,
        "D splits across the two areas"
    );
}

/// Page 295: an object taller than the content area it starts in and the next overrides the
/// boundary of the empty one, running past its bottom, rather than leaving both empty; what
/// follows continues in the next content area.
#[test]
fn an_object_taller_than_any_content_area_overrides_its_boundary() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let (template, layout) = paged(&set, &[block("B", "11in"), block("C", "1in")].concat());
    assert_eq!(layout.pages.len(), 2);
    let tall = one(&template, &layout, 0, "B");
    assert!(near(tall.extent.y, 0.0) && near(tall.extent.h, 11.0 * IN));
    assert!(near(one(&template, &layout, 1, "C").extent.y, 0.0));
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Pages 298–300's Example 8.23: by `orderedOccurrence`, a page area is repeated while its
/// maximum allows, then the next is taken, then a new instance of the page set, whose maximum
/// is unlimited by default.
#[test]
fn ordered_pagination_follows_each_page_area_s_maximum() {
    let set = format!(
        "<pageSet relation=\"orderedOccurrence\">{}{}</pageSet>",
        area("B", "", &format!("<occur max=\"1\"/>{}", content("10in"))),
        area("E", "", &format!("<occur max=\"2\"/>{}", content("10in"))),
    );
    let body = ["P", "Q", "S", "T"].map(|name| block(name, "6in")).concat();
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["B", "E", "E", "B"]);
}

/// Page 300: once every occurrence is used, the layout stops, keeps the pages laid out, and warns
/// that content is left.
#[test]
fn exhausted_occurrences_keep_the_pages_and_warn() {
    let set = format!(
        "<pageSet><occur max=\"1\"/>{}</pageSet>",
        area("B", "", &format!("<occur max=\"1\"/>{}", content("10in"))),
    );
    let (template, layout) = paged(&set, &[block("P", "6in"), block("Q", "6in")].concat());
    assert_eq!(page_areas(&template, &layout), ["B"]);
    assert_eq!(on(&template, &layout, 0, "Q").len(), 0);
    assert!(layout.warned.iter().any(|remark| remark.object == "R"));
}

/// Pages 300–301's Example 8.24: minimum occurrences lay down pages with no content — page area F
/// once in each of the page set's two instances, B only where content needs it.
#[test]
fn minimum_occurrences_lay_down_pages_without_content() {
    let set = format!(
        "<pageSet><occur min=\"2\"/>{}{}</pageSet>",
        area("B", "", &content("10in")),
        area(
            "F",
            "",
            "<occur min=\"1\"/><draw name=\"G\" w=\"1in\" h=\"1in\"/>"
        ),
    );
    let (template, layout) = paged(&set, &block("P", "1in"));
    assert_eq!(page_areas(&template, &layout), ["B", "F", "F"]);
    assert_eq!(on(&template, &layout, 2, "G").len(), 1);
}

/// Page 297's Example 8.21: a `breakAfter` to a new page area after each of five instances lays
/// each on its own page, and a blank page after the last, the page area's maximum of six allowing
/// it.
#[test]
fn a_break_after_lays_each_instance_on_its_own_page() {
    let set = format!(
        "<pageSet>{}</pageSet>",
        area("X", "", &format!("<occur max=\"6\"/>{}", content("10in")))
    );
    let body = subform(
        "S",
        "",
        &format!(
            "<occur min=\"5\" max=\"5\"/><breakAfter targetType=\"pageArea\" startNew=\"1\"/>{}",
            block("P", "1in")
        ),
    );
    let (template, layout) = paged(&set, &body);
    assert_eq!(layout.pages.len(), 6);
    for page in 0..5 {
        assert_eq!(on(&template, &layout, page, "S").len(), 1, "page {page}");
    }
    assert_eq!(on(&template, &layout, 5, "S").len(), 0);
}

/// Pages 269–270 and 360–361: a `breakBefore` to a content area moves to the next content area;
/// one to a page area by `#` and its XML ID begins a page of that page area; a second break to
/// the page area the layout is already in, without `startNew`, is satisfied where it is.
#[test]
fn breaks_go_to_the_next_content_area_or_the_named_page_area() {
    let two = "<contentArea w=\"8in\" h=\"5in\"/><contentArea y=\"5in\" w=\"8in\" h=\"5in\"/>";
    let set = format!(
        "<pageSet>{}{}</pageSet>",
        area("X", "", two),
        area("Z", "id=\"z\"", &content("10in")),
    );
    let to = |name: &str, break_to: &str| {
        subform(
            name,
            "",
            &format!(
                "<breakBefore {break_to}/>{}",
                block(&format!("{name}1"), "1in")
            ),
        )
    };
    // The first subform child's break would choose the first page (page 296), so one without a
    // break comes first.
    let body = [
        subform("A", "", &block("B", "1in")),
        to("S", "targetType=\"contentArea\""),
        to("T", "targetType=\"pageArea\" target=\"#z\""),
        to("U", "targetType=\"pageArea\" target=\"#z\""),
    ]
    .concat();
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["X", "Z"]);
    assert!(near(one(&template, &layout, 0, "S").extent.y, 5.0 * IN));
    assert!(near(one(&template, &layout, 1, "T").extent.y, 0.0));
    assert!(near(one(&template, &layout, 1, "U").extent.y, IN));
}

/// Pages 269–270 and 360: a break to a content area of the page the layout is on, before the one
/// it is in by document order but not yet used, is taken there rather than on a new page (ADR
/// 8374). The page's three content areas are `top`, `middle` and `bottom`; `A` breaks to `bottom`,
/// `B` to `top` and `C` to `middle`, each named by a SOM expression, and all three are on page one.
#[test]
fn a_break_takes_an_unused_content_area_before_the_current_one() {
    let three = "<contentArea name=\"top\" w=\"8in\" h=\"3in\"/>\
                 <contentArea name=\"middle\" y=\"3in\" w=\"8in\" h=\"3in\"/>\
                 <contentArea name=\"bottom\" y=\"6in\" w=\"8in\" h=\"3in\"/>";
    let set = format!("<pageSet>{}</pageSet>", area("X", "", three));
    let to = |name: &str, target: &str| {
        subform(
            name,
            "",
            &format!(
                "<breakBefore targetType=\"contentArea\" target=\"X.{target}\"/>{}",
                block(&format!("{name}1"), "1in")
            ),
        )
    };
    let body = [to("A", "bottom"), to("B", "top"), to("C", "middle")].concat();
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["X"]);
    assert!(near(one(&template, &layout, 0, "A").extent.y, 6.0 * IN));
    assert!(near(one(&template, &layout, 0, "B").extent.y, 0.0));
    assert!(near(one(&template, &layout, 0, "C").extent.y, 3.0 * IN));
}

/// Page 296's start: the first subform child of the root states a break before it, and the layout
/// starts on the page area that break names rather than on the first.
#[test]
fn the_first_child_s_break_chooses_the_first_page() {
    let set = format!(
        "<pageSet>{}{}</pageSet>",
        area("X", "", &content("10in")),
        area("Y", "id=\"y\"", &content("10in")),
    );
    let body = subform(
        "S",
        "",
        &format!(
            "<breakBefore targetType=\"pageArea\" target=\"#y\"/>{}",
            block("P", "1in")
        ),
    );
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["Y"]);
}

/// Page 296's start with page 630's `presence`: a `hidden` subform takes no part in layout, so a
/// hidden first child's break chooses nothing, and the first child that does take part — here
/// one breaking to `Z` — chooses the start (ADR 8352).
#[test]
fn a_hidden_first_child_s_break_chooses_no_page() {
    let set = format!(
        "<pageSet>{}{}{}</pageSet>",
        area("X", "", &content("10in")),
        area("Y", "id=\"y\"", &content("10in")),
        area("Z", "id=\"z\"", &content("10in")),
    );
    let hidden = subform(
        "H",
        "presence=\"hidden\"",
        &format!(
            "<breakBefore targetType=\"pageArea\" target=\"#y\"/>{}",
            block("P", "1in")
        ),
    );
    let shown = subform(
        "S",
        "",
        &format!(
            "<breakBefore targetType=\"pageArea\" target=\"#z\"/>{}",
            block("Q", "1in")
        ),
    );
    let (template, layout) = paged(&set, &format!("{hidden}{shown}"));
    assert_eq!(page_areas(&template, &layout), ["Z"]);
}

/// Pages 270 and 305–306's Example 8.27: a break to an odd page with `startNew` from the first,
/// odd, page puts a filler page between; without `startNew` the odd page it is on satisfies it.
#[test]
fn a_break_to_an_odd_page_puts_a_filler_page_between() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let laid = |start_new: &str| {
        let first = subform(
            "S",
            "",
            &format!(
                "<breakAfter targetType=\"pageOdd\" {start_new}/>{}",
                block("P", "1in")
            ),
        );
        paged(
            &set,
            &[first, subform("T", "", &block("Q", "1in"))].concat(),
        )
    };
    let (template, layout) = laid("startNew=\"1\"");
    assert_eq!(layout.pages.len(), 3);
    assert_eq!(on(&template, &layout, 2, "T").len(), 1);
    let (template, layout) = laid("");
    assert_eq!(layout.pages.len(), 1);
    assert_eq!(on(&template, &layout, 0, "T").len(), 1);
}

/// Pages 304–305's Example 8.25: `simplexPaginated` takes the first page area qualified for the
/// page — B, which says `first`, for page one, and A, which says `rest`, for each after.
#[test]
fn simplex_pagination_qualifies_the_first_page_and_the_rest() {
    let set = format!(
        "<pageSet relation=\"simplexPaginated\">{}{}</pageSet>",
        area("A", "pagePosition=\"rest\"", &content("10in")),
        area("B", "pagePosition=\"first\"", &content("10in")),
    );
    let body = ["P", "Q", "S"].map(|name| block(name, "6in")).concat();
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["B", "A", "A"]);
}

/// Page 305's Example 8.26: `duplexPaginated` qualifies each surface as odd or even, C for the
/// first page and then B and A alternating as the page number does.
#[test]
fn duplex_pagination_alternates_odd_and_even_surfaces() {
    let set = format!(
        "<pageSet relation=\"duplexPaginated\">{}{}{}</pageSet>",
        area(
            "A",
            "oddOrEven=\"odd\" pagePosition=\"rest\"",
            &content("10in")
        ),
        area(
            "B",
            "oddOrEven=\"even\" pagePosition=\"rest\"",
            &content("10in")
        ),
        area("C", "pagePosition=\"first\"", &content("10in")),
    );
    let body = ["P", "Q", "S", "T"].map(|name| block(name, "6in")).concat();
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["C", "B", "A", "B"]);
}

/// Pages 306–307's Example 8.28: at the end of the content the last page is laid out again on the
/// page area qualified `last`, and replaces it because the content fits.
#[test]
fn termination_lays_the_last_page_again_on_the_last_page_area() {
    let set = format!(
        "<pageSet relation=\"simplexPaginated\">{}{}</pageSet>",
        area("A", "pagePosition=\"any\"", &content("10in")),
        area("B", "pagePosition=\"last\"", &content("10in")),
    );
    let body = subform(
        "S",
        "",
        &format!(
            "<occur min=\"3\" max=\"3\"/><breakBefore targetType=\"pageArea\"/>{}",
            block("P", "1in")
        ),
    );
    let (template, layout) = paged(&set, &body);
    assert_eq!(page_areas(&template, &layout), ["A", "A", "B"]);
}

/// Pages 307–308's Example 8.29: a single page is laid out again on the page area qualified
/// `only`, which takes precedence over `first` and `last`.
#[test]
fn a_single_page_is_laid_out_again_on_the_only_page_area() {
    let set = format!(
        "<pageSet relation=\"simplexPaginated\">{}{}{}{}</pageSet>",
        area("A", "pagePosition=\"first\"", &content("10in")),
        area("B", "pagePosition=\"any\"", &content("10in")),
        area("C", "pagePosition=\"last\"", &content("10in")),
        area("D", "pagePosition=\"only\"", &content("10in")),
    );
    let (template, layout) = paged(&set, &block("P", "1in"));
    assert_eq!(page_areas(&template, &layout), ["D"]);
}

/// Pages 311–313's Example 8.33: C adheres to D and D to E, each kept intact; the three will not
/// fit what is left of the first content area, so all three are placed together in the next.
#[test]
fn adhering_objects_are_placed_together() {
    let contents = "<contentArea w=\"8in\" h=\"3in\"/>\
                    <contentArea y=\"4in\" w=\"8in\" h=\"6in\"/>";
    let set = format!("<pageSet>{}</pageSet>", area("X", "", contents));
    let kept = |name: &str, keep: &str| {
        subform(
            name,
            "",
            &format!("{keep}{}", block(&format!("{name}1"), "1in")),
        )
    };
    let body = [
        block("B", "1.5in"),
        kept("C", "<keep next=\"contentArea\" intact=\"contentArea\"/>"),
        kept("D", "<keep next=\"contentArea\" intact=\"contentArea\"/>"),
        kept("E", "<keep intact=\"contentArea\"/>"),
    ]
    .concat();
    let (template, layout) = paged(&set, &body);
    assert!(near(one(&template, &layout, 0, "C").extent.y, 4.0 * IN));
    assert!(near(one(&template, &layout, 0, "E").extent.y, 6.0 * IN));
}

/// Pages 293–294's Example 8.19: subform D, positioned, splits only where every object in it
/// accepts — never in its margins, never through image-like draws E or F, and in field G only
/// below a line — so the cut creeps up from the content area's bottom past F to G's eighth line.
#[test]
fn a_container_splits_where_all_its_members_agree() {
    let set = format!(
        "<pageSet>{}</pageSet>",
        area("X", "", "<contentArea w=\"15cm\" h=\"15cm\"/>")
    );
    let inside = format!(
        "<keep intact=\"none\"/><margin topInset=\"1cm\" bottomInset=\"1cm\" leftInset=\"1cm\" \
         rightInset=\"1cm\"/><draw name=\"E\" w=\"6cm\" h=\"4cm\"/>\
         <draw name=\"F\" y=\"5cm\" w=\"6cm\" h=\"4cm\"/>{}",
        lines("G", 12, "x=\"8cm\" y=\"2cm\" minH=\"1cm\"")
    );
    let body = format!(
        "<draw name=\"B\" w=\"8cm\" h=\"4cm\"/><draw name=\"C\" w=\"6cm\" h=\"4cm\"/>\
         <subform name=\"D\" layout=\"position\">{inside}</subform>"
    );
    let (template, layout) = paged(&set, &body);
    let cm = IN / 2.54;
    // G's first line starts 8 cm + 1 cm + 2 cm down the content area; eight lines fit above F's
    // top at 14 cm.
    let g_top = 11.0 * cm;
    let top = one(&template, &layout, 0, "G");
    assert_eq!(top.text.len(), 8);
    let d = one(&template, &layout, 0, "D");
    assert!(near(d.extent.bottom(), g_top + 80.0), "{:?}", d.extent);
    assert_eq!(one(&template, &layout, 1, "G").text.len(), 4);
    assert_eq!(on(&template, &layout, 1, "F").len(), 1);
}

/// Page 629: a border's `break` concerns an object cut across a content area's boundary, so the
/// pieces of Example 8.19's subform D carry where they were cut — the first below, the second
/// above — and each carries D's border.
#[test]
fn a_cut_object_s_pieces_say_where_they_were_cut() {
    let set = format!(
        "<pageSet>{}</pageSet>",
        area("X", "", "<contentArea w=\"15cm\" h=\"15cm\"/>")
    );
    let inside = format!(
        "<keep intact=\"none\"/><border break=\"open\"><edge/></border>\
         <draw name=\"E\" w=\"6cm\" h=\"4cm\"/>{}",
        lines("G", 12, "y=\"5cm\" minH=\"1cm\"")
    );
    let body = format!(
        "<draw name=\"B\" w=\"8cm\" h=\"4cm\"/><draw name=\"C\" w=\"6cm\" h=\"4cm\"/>\
         <subform name=\"D\" layout=\"position\">{inside}</subform>"
    );
    let (template, layout) = paged(&set, &body);
    let first = one(&template, &layout, 0, "D");
    let second = one(&template, &layout, 1, "D");
    assert_eq!((first.cut.above, first.cut.below), (false, true));
    assert_eq!((second.cut.above, second.cut.below), (true, false));
    for piece in [first, second] {
        assert!(piece.border.as_ref().is_some_and(|border| border.open));
    }
    assert_eq!(
        one(&template, &layout, 0, "E").cut,
        super::super::Cut::default()
    );
}

/// What pagination does not place yet is said by name: a break target named by a SOM expression
/// of a construction layout does not resolve (page 360, `..` of page 103), a break decided by a
/// script (page 363)
/// and a leader named by such an expression (page 322); a leader that does not exist is warned of
/// (page 323).
#[test]
fn what_pagination_does_not_place_is_declined_by_name() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let body = [
        subform("A", "", &block("A1", "1in")),
        subform(
            "S",
            "",
            "<breakBefore targetType=\"pageArea\" target=\"R..X\"/>",
        ),
        subform(
            "T",
            "",
            "<breakBefore targetType=\"contentArea\"><script>true</script></breakBefore>",
        ),
        subform(
            "U",
            "",
            "<overflow leader=\"$record.lead\" trailer=\"#nowhere\"/>",
        ),
    ]
    .concat();
    let (_, layout) = paged(&set, &body);
    let declined: Vec<&str> = layout.declined.iter().map(|r| r.object.as_str()).collect();
    for name in ["R", "T", "U"] {
        assert!(declined.contains(&name), "{name}: {declined:?}");
    }
    let said = |what: &str| layout.declined.iter().any(|r| r.what.contains(what));
    assert!(said("page 103") && said("page 91"), "{:?}", layout.declined);
    let warned: Vec<&str> = layout.warned.iter().map(|r| r.object.as_str()).collect();
    assert!(warned.contains(&"U"), "{warned:?}");
}

/// Pages 366–367, Example 9.28: a subform that overflows its content area goes on in the content
/// area its overflow's `target` names — F, on a page of the other page area — rather than in the
/// next one of its page, D, whether the target names it by `#` and an XML ID or by the SOM
/// expression `E.F`, evaluated from X (pages 114 and 360). A target that names nothing is warned
/// of and the next content area taken; one of a construction layout does not resolve is declined
/// by name and the same.
#[test]
fn example_9_28_an_overflow_target_is_the_next_layout_container() {
    let set = format!(
        "<pageSet>{}{}</pageSet>",
        area(
            "B",
            "",
            "<contentArea name=\"C\" w=\"8in\" h=\"0.2in\"/><contentArea name=\"D\" y=\"1in\" \
             w=\"8in\" h=\"5in\"/>"
        ),
        area(
            "E",
            "",
            "<contentArea name=\"F\" id=\"F_ID\" x=\"1in\" y=\"2in\" w=\"6in\" h=\"1in\"/>"
        ),
    );
    let laid = |target: &str| {
        let body = subform(
            "X",
            "",
            &format!("<overflow target=\"{target}\"/>{}", lines("Y", 5, "")),
        );
        paged(&set, &body)
    };
    for target in ["#F_ID", "E.F", "$template.R.#pageSet.E.F"] {
        let (template, layout) = laid(target);
        // C holds one ten-point line; the other four go on in F, at its top left.
        assert_eq!(page_areas(&template, &layout), ["B", "E"], "{target}");
        let rest = one(&template, &layout, 1, "Y");
        assert!(near(rest.extent.x, IN) && near(rest.extent.y, 2.0 * IN));
        assert!(near(rest.extent.h, 40.0), "{:?}", rest.extent);
        assert!(layout.declined.is_empty() && layout.warned.is_empty());
    }
    let targets = [
        ("#nothing", false),
        ("nothing", false),
        ("som(E.F)", false),
        ("E.F[*]", true),
    ];
    for (target, said) in targets {
        let (template, layout) = laid(target);
        assert_eq!(page_areas(&template, &layout), ["B"], "{target}");
        let rest = &on(&template, &layout, 0, "Y")[1];
        assert!(near(rest.extent.y, IN), "{target}");
        let remarks = if said {
            &layout.declined
        } else {
            &layout.warned
        };
        assert!(
            remarks.iter().any(|remark| remark.what.contains("page 791")
                || remark.what.contains("pages 366 and 791")),
            "{target}"
        );
    }
}

/// Pages 361 and 323: a break target or a leader that names no object of its type is a template
/// error, of which "\[i]t is recommended that in such a case the layout processor emit a warning
/// and go to the next available pageArea or contentArea", and a leader "not valid" is warned of
/// and not laid down. Text that is no SOM expression, page 227's `som(...)` among it, names
/// nothing: it is warned of and the layout goes on, where a construction of chapter 3 this layout
/// does not resolve is declined (ADR 9070).
#[test]
fn a_target_that_is_no_som_expression_is_warned_of_and_passed() {
    let set = format!(
        "<pageSet>{}{}</pageSet>",
        area("X", "", &content("10in")),
        area("Y", "", &content("10in"))
    );
    let laid = |target: &str| {
        let body = [
            subform("A", "", &block("A1", "1in")),
            subform(
                "S",
                "",
                &format!(
                    "<breakBefore targetType=\"pageArea\" target=\"{target}\" \
                     leader=\"{target}\"/>{}",
                    block("S1", "1in")
                ),
            ),
        ]
        .concat();
        paged(&set, &body)
    };
    for target in ["som(Y)", "som(#pageArea)", "Y Y"] {
        let (template, layout) = laid(target);
        assert!(
            layout.declined.is_empty(),
            "{target}: {:?}",
            layout.declined
        );
        // The next available page area: a new page of X, the one the content was on.
        assert_eq!(page_areas(&template, &layout), ["X", "X"], "{target}");
        assert!(
            near(one(&template, &layout, 1, "S1").extent.y, 0.0),
            "{target}"
        );
        let warned = |page: &str| {
            layout
                .warned
                .iter()
                .any(|remark| remark.what.contains(page))
        };
        assert!(
            warned("page 361") && warned("page 323"),
            "{target}: {:?}",
            layout.warned
        );
    }
    let (template, layout) = laid("R..Y");
    assert_eq!(page_areas(&template, &layout), ["X", "X"]);
    assert!(
        layout
            .declined
            .iter()
            .any(|remark| remark.what.contains("page 103") && remark.what.contains("page 360")),
        "{:?}",
        layout.declined
    );
}

/// A subform named `name` of `layout`, `attributes` and the properties and members `inside`.
fn container(name: &str, layout: &str, attributes: &str, inside: &str) -> String {
    format!("<subform name=\"{name}\" layout=\"{layout}\" {attributes}>{inside}</subform>")
}

/// Page 269: a `breakBefore` is acted on when the layout processor "is about to lay down that
/// subform", and page 281 begins an `lr-tb` flow at the top left of the region it fills. A tiled
/// member that breaks before itself is therefore laid down at the top left of the next page,
/// though the line it was on had room for it, and the member after it beside it (ADR 8934).
#[test]
fn a_tiled_member_that_breaks_before_begins_the_next_page() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let breaking = container(
        "B",
        "tb",
        "w=\"1in\"",
        &format!(
            "<breakBefore targetType=\"pageArea\"/>{}",
            block("B1", "1in")
        ),
    );
    let tiled = [block("A", "1in"), breaking, block("C", "1in")].concat();
    let body = container("T", "lr-tb", "w=\"8in\"", &tiled);
    let (template, layout) = paged(&set, &body);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
    assert_eq!(page_areas(&template, &layout), ["X", "X"]);
    assert_eq!(on(&template, &layout, 0, "B").len(), 0);
    let (b, c) = (
        one(&template, &layout, 1, "B"),
        one(&template, &layout, 1, "C"),
    );
    assert!(
        near(b.extent.x, 0.0) && near(b.extent.y, 0.0),
        "{:?}",
        b.extent
    );
    assert!(
        near(c.extent.x, IN) && near(c.extent.y, 0.0),
        "{:?}",
        c.extent
    );
    assert!(near(one(&template, &layout, 0, "A").extent.y, 0.0));
}

/// Page 269: a `breakAfter` is acted on after the layout processor lays its subform down, so
/// the member after it begins the next page's first line. The line the subform ends stays on
/// its page whole: A, taller than the subform beside it, is not cut at the subform's bottom.
#[test]
fn a_tiled_member_that_breaks_after_ends_its_line_and_page() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let breaking = container(
        "B",
        "tb",
        "w=\"1in\"",
        &format!(
            "<breakAfter targetType=\"pageArea\"/>{}",
            block("B1", "1in")
        ),
    );
    let tiled = [block("A", "3in"), breaking, block("C", "1in")].concat();
    let body = container("T", "lr-tb", "w=\"8in\"", &tiled);
    let (template, layout) = paged(&set, &body);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
    assert_eq!(page_areas(&template, &layout), ["X", "X"]);
    let a = one(&template, &layout, 0, "A");
    assert!(near(a.extent.h, 3.0 * IN), "{:?}", a.extent);
    assert!(near(one(&template, &layout, 0, "B").extent.x, IN));
    let c = one(&template, &layout, 1, "C");
    assert!(
        near(c.extent.x, 0.0) && near(c.extent.y, 0.0),
        "{:?}",
        c.extent
    );
}

/// Where a positioned member that breaks goes is not stated (ADR 8934's choice): the galley is
/// cut at its top, so it begins the next page and what lies below it keeps its distance from
/// it, while what lies wholly above it stays.
#[test]
fn a_positioned_member_that_breaks_is_cut_at_its_top() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let breaking = "<subform name=\"S\" y=\"2in\" w=\"1in\" h=\"1in\">\
                    <breakBefore targetType=\"pageArea\"/></subform>";
    let below = "<draw name=\"C\" y=\"4in\" w=\"1in\" h=\"1in\"/>";
    let positioned = [block("A", "1in"), breaking.to_owned(), below.to_owned()].concat();
    let body = format!("<subform name=\"P\" w=\"8in\">{positioned}</subform>");
    let (template, layout) = paged(&set, &body);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
    assert_eq!(page_areas(&template, &layout), ["X", "X"]);
    assert!(near(one(&template, &layout, 0, "A").extent.y, 0.0));
    assert!(near(one(&template, &layout, 1, "S").extent.y, 0.0));
    let c = one(&template, &layout, 1, "C");
    assert!(near(c.extent.y, 2.0 * IN), "{:?}", c.extent);
}

/// A cut at a positioned member's top that another member spans would split that member where
/// nothing asks for a split, and is declined by name; so is a break from inside a table's row.
#[test]
fn a_break_that_would_split_a_neighbour_or_a_row_is_declined() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let breaking = "<subform name=\"S\" y=\"1in\" w=\"1in\" h=\"1in\">\
                    <breakBefore targetType=\"pageArea\"/></subform>";
    let positioned = [block("A", "3in"), breaking.to_owned()].concat();
    let row = "<subform name=\"Tab\" layout=\"table\" columnWidths=\"2in\">\
               <subform name=\"Row\" layout=\"row\"><subform name=\"Cell\" w=\"2in\">\
               <breakBefore targetType=\"pageArea\"/></subform></subform></subform>";
    let body = [
        format!("<subform name=\"P\" w=\"8in\">{positioned}</subform>"),
        row.to_owned(),
    ]
    .concat();
    let (_, layout) = paged(&set, &body);
    let said = |object: &str, what: &str| {
        layout
            .declined
            .iter()
            .any(|r| r.object == object && r.what.contains(what))
    };
    assert!(
        said("S", "another of its members spans"),
        "{:?}",
        layout.declined
    );
    assert!(said("Cell", "table's row"), "{:?}", layout.declined);
}

/// Page 290: a positioned root is placed on its first content area and not poured, so it takes
/// no break, and a tiled member that states one shares its line as any other.
#[test]
fn a_positioned_root_takes_no_break_and_begins_no_line() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let breaking = container(
        "B",
        "tb",
        "w=\"1in\"",
        &format!(
            "<breakBefore targetType=\"pageArea\"/>{}",
            block("B1", "1in")
        ),
    );
    let tiled = container(
        "T",
        "lr-tb",
        "w=\"8in\"",
        &[block("A", "1in"), breaking].concat(),
    );
    let (template, layout) = laid_xdp(&format!(
        "<template><subform name=\"R\">{set}{tiled}</subform></template>"
    ));
    assert_eq!(layout.pages.len(), 1);
    let b = one(&template, &layout, 0, "B");
    assert!(
        near(b.extent.x, IN) && near(b.extent.y, 0.0),
        "{:?}",
        b.extent
    );
}

/// A container that flows top to bottom is cut at any height, as its own members' breaks are:
/// a member before the positioned one whose content reaches past its extent does not keep the
/// positioned member's break from being taken.
#[test]
fn a_reach_past_a_top_to_bottom_neighbour_does_not_hold_a_break_back() {
    let set = format!("<pageSet>{}</pageSet>", area("X", "", &content("10in")));
    let reaching = "<subform name=\"P1\" w=\"8in\" h=\"1in\">\
                    <draw name=\"Far\" y=\"5in\" w=\"1in\" h=\"1in\"/></subform>";
    let breaking = "<subform name=\"P2\" w=\"8in\"><subform name=\"S\" w=\"1in\" h=\"1in\">\
                    <breakBefore targetType=\"pageArea\"/></subform></subform>";
    let (template, layout) = paged(&set, &[reaching, breaking].concat());
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
    assert!(near(one(&template, &layout, 1, "S").extent.y, 0.0));
}
