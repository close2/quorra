//! Pagination's progress — that the pour ends, and ends in work the form's size bounds — a test
//! per route that once ran on for ever or past linear, each from the XFA 3.3 page it names, or
//! from principle 3 where the standard states no limit.

use super::paginated::{area, block, content, name_of, on, page_areas, paged, subform};
use super::{
    FormDom, Layout, LayoutError, LocaleSet, Pitch, Template, lay_out_counting, lay_out_within,
    parse,
};

/// A `tb` root subform holding `set` and `body`, laid out within `budget` nodes, and how many
/// looks the layout took.
fn counted(set: &str, body: &str, budget: usize) -> Result<(Layout, usize), LayoutError> {
    let xdp =
        format!("<template><subform name=\"R\" layout=\"tb\">{set}{body}</subform></template>");
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let template = Template::read(&tree, 0);
    let form = FormDom::from_xdp(xdp.as_bytes()).expect("merges");
    lay_out_counting(&template, &form, &LocaleSet::default(), &Pitch, budget)
}

/// A field holding a check box `size` tall, a widget, which page 291 never splits.
fn check(name: &str, size: &str) -> String {
    format!(
        "<field name=\"{name}\" w=\"1in\" h=\"{size}\"><ui><checkButton size=\"{size}\"/></ui>\
         </field>"
    )
}

/// Two content areas on two pages: the first `small` tall under the ID `small`, the second
/// `large` tall.
fn small_then_large(small: &str, large: &str) -> String {
    format!(
        "<pageSet>{}{}</pageSet>",
        area(
            "P1",
            "",
            &format!("<occur max=\"1\"/><contentArea id=\"small\" w=\"8in\" h=\"{small}\"/>")
        ),
        area("P2", "", &content(large)),
    )
}

/// Page 295: the processor refuses "to allow content overflow to result in leaving both the
/// current and next content areas empty". The next content area is the one the overflow goes to,
/// which its `target` names (page 366): one too small for the object is no better than the
/// current one, whatever the page set's next would hold.
#[test]
fn an_overflow_target_too_small_for_its_object_ends() {
    let body = subform(
        "S",
        "",
        &format!(
            "<overflow target=\"#small\"/>{}{}",
            check("A", "10pt"),
            check("B", "100pt")
        ),
    );
    let (template, layout) = paged(&small_then_large("20pt", "200pt"), &body);
    assert_eq!(page_areas(&template, &layout), ["P1", "P1"]);
    assert_eq!(on(&template, &layout, 1, "B").len(), 1);
}

/// Page 295 with an overflow leader: the leader chosen for the next content area takes its room
/// there, so an object that would fit the bare area and does not fit below the leader is laid
/// down over the boundary rather than sent on with its leader for ever.
#[test]
fn a_leader_that_leaves_no_room_for_its_object_ends() {
    let set = format!(
        "<pageSet>{}</pageSet><proto><subform id=\"L\" w=\"1in\" h=\"60pt\"/></proto>",
        area("P", "", &content("100pt"))
    );
    let body = subform(
        "S",
        "",
        &format!(
            "<overflow leader=\"#L\"/>{}{}",
            block("A", "50pt"),
            block("B", "90pt")
        ),
    );
    let (template, layout) = paged(&set, &body);
    assert_eq!(layout.pages.len(), 2);
    assert_eq!(on(&template, &layout, 1, "B").len(), 1);
}

/// Page 295 with an overflow trailer: the room its height reserves (page 320) is the reason the
/// object does not fit, in this content area and in every one after it.
#[test]
fn a_trailer_that_leaves_no_room_for_its_object_ends() {
    let set = format!(
        "<pageSet>{}</pageSet><proto><subform id=\"T\" w=\"1in\" h=\"60pt\"/></proto>",
        area("P", "", &content("100pt"))
    );
    let body = subform(
        "S",
        "",
        &format!(
            "<overflow trailer=\"#T\"/>{}{}{}",
            block("A", "50pt"),
            block("B", "50pt"),
            block("C", "50pt")
        ),
    );
    let (template, layout) = paged(&set, &body);
    assert!(layout.pages.len() <= 3, "{} pages", layout.pages.len());
    let last = layout.pages.len() - 1;
    assert_eq!(on(&template, &layout, last, "C").len(), 1);
}

/// A break where the pour already stands is taken, though what the content area begins with has
/// left it less than no room: page 269 breaks there whatever the room.
#[test]
fn a_break_below_a_leader_taller_than_its_content_area_is_taken() {
    let set = format!(
        "<pageSet>{}</pageSet><proto><subform id=\"L\" w=\"1in\" h=\"150pt\"/></proto>",
        area("P", "", &content("100pt"))
    );
    let body = subform(
        "S",
        "",
        &format!(
            "<overflow leader=\"#L\"/>{}{}{}",
            block("A", "60pt"),
            block("B", "60pt"),
            subform(
                "D",
                "",
                &format!(
                    "<breakBefore targetType=\"pageArea\" startNew=\"1\"/>{}",
                    block("C", "10pt")
                )
            )
        ),
    );
    let (_, layout) = paged(&set, &body);
    assert!(layout.pages.len() <= 4, "{} pages", layout.pages.len());
}

/// Page 298: a page set of pure boilerplate "must not have a value of -1 for its maximum
/// occurrence property", and one that does is laid out as though its maximum were 1, with a
/// warning. A page set nested in it is part of what it contains (page 309), so a set whose every
/// page area, at any depth, has no content area is as pure as one that holds them itself.
#[test]
fn a_nested_set_of_boilerplate_ends() {
    let set = format!(
        "<pageSet><pageSet name=\"N\"><pageSet>{}</pageSet></pageSet>{}</pageSet>",
        area("B", "", ""),
        area("P", "", &content("100pt")),
    );
    let (template, layout) = paged(&set, &block("K", "10pt"));
    assert_eq!(page_areas(&template, &layout), ["B", "P"]);
    assert_eq!(on(&template, &layout, 1, "K").len(), 1);
    assert!(
        layout
            .warned
            .iter()
            .any(|remark| remark.object == "N" && remark.what.contains("page 298")),
        "{:?}",
        layout.warned
    );
}

/// A page area that may never be laid down gives a page set no content area: the set is
/// boilerplate still (page 298).
#[test]
fn a_set_whose_content_page_may_not_occur_is_boilerplate() {
    let set = format!(
        "<pageSet><pageSet>{}{}</pageSet>{}</pageSet>",
        area("B", "", ""),
        area("Z", "", &format!("<occur max=\"0\"/>{}", content("100pt"))),
        area("P", "", &content("100pt")),
    );
    let (template, layout) = paged(&set, &block("K", "10pt"));
    assert_eq!(page_areas(&template, &layout), ["B", "P"]);
}

/// A page area's minimum (page 301) is laid down within the layout's node budget (principle 3).
#[test]
fn a_page_areas_minimum_is_charged() {
    let set = |inside: &str| format!("<pageSet>{}</pageSet>", area("P", "", inside));
    let many = format!("<occur min=\"4000000000\"/>{}", content("100pt"));
    assert_eq!(
        counted(&set(&many), &block("K", "10pt"), 1 << 12).err(),
        Some(LayoutError::TooLarge)
    );
    // Within the budget the minimum is laid down whole.
    let few = format!("<occur min=\"40\"/>{}", content("100pt"));
    let (layout, _) = counted(&set(&few), &block("K", "10pt"), 1 << 12).expect("within the budget");
    assert_eq!(layout.pages.len(), 40);
}

/// Page sets nested in one another, each asking a minimum of instances and none holding a page
/// area, lay down nothing however often they are begun, so each is begun once.
#[test]
fn a_nested_sets_empty_minimum_is_not_counted_out() {
    let mut nested = String::new();
    for _ in 0..8 {
        nested = format!("<pageSet><occur min=\"4000000000\"/>{nested}</pageSet>");
    }
    let set = format!(
        "<pageSet>{}{nested}</pageSet>",
        area("P", "", &format!("<occur max=\"1\"/>{}", content("100pt")))
    );
    let (template, layout) = paged(&set, &block("K", "10pt"));
    assert_eq!(page_areas(&template, &layout), ["P"]);
}

/// Content areas of no height hold nothing, so page 295 overrides each; content that may be cut
/// anywhere is then cut into slivers, which end at the budget rather than never.
#[test]
fn content_areas_of_no_height_end() {
    let set = format!("<pageSet>{}</pageSet>", area("P", "", &content("0pt")));
    let body = "<subform name=\"S\" w=\"1in\" h=\"1000pt\"/>";
    assert!(matches!(
        counted(&set, body, 1 << 12),
        Err(LayoutError::TooLarge | LayoutError::TooMuchWork)
    ));
}

/// Page 339's `initial` instances of a leader's own subforms are the merge's to bound, and a
/// leader cut short by that bound says so.
#[test]
fn a_leaders_initial_count_is_bounded() {
    let set = format!(
        "<pageSet>{}</pageSet><proto><subform id=\"L\" w=\"1in\" h=\"10pt\"><subform name=\"I\">\
         <occur initial=\"4000000000\" max=\"-1\"/></subform></subform></proto>",
        area("P", "", &content("100pt"))
    );
    let body = subform(
        "S",
        "",
        &format!("<bookend leader=\"#L\"/>{}", block("K", "10pt")),
    );
    let (layout, _) = counted(&set, &body, super::super::MAX_LAYOUT_NODES).expect("lays out");
    assert!(
        layout
            .declined
            .iter()
            .any(|remark| remark.object == "S" && remark.what.contains("bound")),
        "{:?}",
        layout.declined
    );
}

/// The looks `small` and `large` count, the second of a form twice the size of the first, grow
/// with the form and a logarithm of it and not with its square.
fn linear(small: usize, large: usize) {
    let most = small.saturating_mul(5).div_ceil(2).saturating_add(64);
    assert!(
        large <= most,
        "{small} looks at a form and {large} at one twice its size"
    );
}

/// Pages 290 to 294: one subform a page, N of them over N pages, looks at each a bounded number
/// of times.
#[test]
fn many_members_over_many_pages_are_cut_in_linear_work() {
    let looks = |count: usize| {
        let set = format!("<pageSet>{}</pageSet>", area("P", "", &content("10pt")));
        let body = block("K", "10pt").repeat(count);
        let (layout, looks) =
            counted(&set, &body, super::super::MAX_LAYOUT_NODES).expect("lays out");
        assert_eq!(layout.pages.len(), count);
        looks
    };
    linear(looks(1 << 9), looks(1 << 10));
}

/// Pages 311 to 314: a chain of adhering subforms is crept up once a cut, not once for each of
/// its members, and not above where the pour stands.
#[test]
fn an_adhesion_chain_is_cut_in_linear_work() {
    let looks = |count: usize| {
        let set = format!("<pageSet>{}</pageSet>", area("P", "", &content("50pt")));
        let body = "<subform w=\"1in\" h=\"10pt\"><keep next=\"contentArea\" \
                    intact=\"contentArea\"/></subform>"
            .repeat(count);
        let (_, looks) = counted(&set, &body, super::super::MAX_LAYOUT_NODES).expect("lays out");
        looks
    };
    linear(looks(1 << 9), looks(1 << 10));
}

/// Page 291's lines: a text of N lines over N content areas is not read whole for each.
#[test]
fn a_long_text_over_many_pages_is_cut_in_linear_work() {
    let looks = |count: usize| {
        let set = format!("<pageSet>{}</pageSet>", area("P", "", &content("20pt")));
        let body = format!(
            "<field name=\"F\" w=\"1in\"><ui><textEdit multiLine=\"1\"/></ui><value><text>{}\
             </text></value></field>",
            "a\n".repeat(count)
        );
        let (_, looks) = counted(&set, &body, super::super::MAX_LAYOUT_NODES).expect("lays out");
        looks
    };
    linear(looks(1 << 9), looks(1 << 10));
}

/// Page 329: a table's columns are measured from its rows' own cells, each found once.
#[test]
fn a_tables_rows_are_measured_in_linear_work() {
    let looks = |count: usize| {
        let set = format!("<pageSet>{}</pageSet>", area("P", "", &content("10in")));
        let row = format!(
            "<subform layout=\"row\">{}{}</subform>",
            block("C", "1pt"),
            block("D", "1pt")
        );
        let body = format!("<subform layout=\"table\">{}</subform>", row.repeat(count));
        let (_, looks) = counted(&set, &body, super::super::MAX_LAYOUT_NODES).expect("lays out");
        looks
    };
    linear(looks(1 << 9), looks(1 << 10));
}

/// A form whose every member reaches past every page asks for the square of its size: the
/// looks are bounded as the nodes are (principle 3).
#[test]
fn members_that_reach_over_every_page_end_at_the_budget() {
    let set = format!("<pageSet>{}</pageSet>", area("P", "", &content("10pt")));
    let body = "<subform w=\"1in\" h=\"10pt\"><draw y=\"0pt\" w=\"1pt\" h=\"5000pt\">\
                <keep intact=\"none\"/></draw></subform>"
        .repeat(500);
    assert!(matches!(
        counted(&set, &body, 1 << 11),
        Err(LayoutError::TooLarge | LayoutError::TooMuchWork)
    ));
}

/// Page 291: "\[t]ext includes anything consisting of printable characters and (optionally)
/// formatting information", so a rich-text draw page 292's `intact` lets split is cut between
/// its lines as a plain one is.
#[test]
fn a_rich_draw_that_may_split_splits() {
    let set = format!("<pageSet>{}</pageSet>", area("P", "", &content("50pt")));
    let body = format!(
        "<draw name=\"D\" w=\"2in\"><keep intact=\"none\"/><value><exData \
         contentType=\"text/html\"><body xmlns=\"http://www.w3.org/1999/xhtml\">{}</body></exData>\
         </value></draw>",
        "<p>line</p>".repeat(10)
    );
    let (template, layout) = paged(&set, &body);
    let lines: Vec<usize> = layout
        .pages
        .iter()
        .map(|page| {
            page.nodes
                .iter()
                .filter(|node| name_of(&template, node) == Some("D"))
                .map(|node| node.text.len())
                .sum()
        })
        .collect();
    assert_eq!(lines, [5, 5]);
}

/// Page 306, Example 8.27: "it is on the front side of the last sheet, so it renders another
/// blank page for the back of the sheet, again using page area B". The example's own two page
/// areas are both `rest` and so qualify for no first page (page 304); its page set here holds the
/// catch-all page 304 asks for, which its first page takes.
#[test]
fn example_8_27_ends_on_a_back_surface() {
    let set = |last: &str| {
        format!(
            "<pageSet relation=\"duplexPaginated\">{}{}{last}</pageSet>",
            area(
                "A",
                "oddOrEven=\"odd\" pagePosition=\"rest\"",
                &content("1in")
            ),
            area(
                "B",
                "oddOrEven=\"even\" pagePosition=\"rest\"",
                &content("1in")
            ),
        )
    };
    let body = format!(
        "{}{}",
        subform(
            "X",
            "",
            &format!(
                "{}<breakAfter targetType=\"pageOdd\" startNew=\"1\"/>",
                block("Y", "1in").repeat(3)
            )
        ),
        subform("Z", "", &block("W", "1in"))
    );
    let (template, layout) = paged(&set(&area("C", "", &content("1in"))), &body);
    assert_eq!(
        page_areas(&template, &layout),
        ["C", "B", "A", "B", "A", "B"]
    );
    // The page area and its content area, and nothing of the form.
    assert_eq!(layout.pages[5].nodes.len(), 2);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Where no page area qualifies for the back of the last sheet, page 304's fatal error costs the
/// form nothing it holds: the sheet's back is not laid down, and that is a warning.
#[test]
fn a_last_sheet_with_no_page_area_for_its_back_is_warned_of() {
    let set = format!(
        "<pageSet relation=\"duplexPaginated\">{}</pageSet>",
        area("A", "oddOrEven=\"odd\"", &content("1in"))
    );
    let (template, layout) = paged(&set, &block("K", "10pt"));
    assert_eq!(page_areas(&template, &layout), ["A"]);
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
    assert!(
        layout
            .warned
            .iter()
            .any(|remark| remark.what.contains("back")),
        "{:?}",
        layout.warned
    );
}

/// The budget is reached by the pages as by the nodes, and an error rather than a shorter form.
#[test]
fn the_pages_are_held_to_the_budget() {
    let xdp = format!(
        "<template><subform name=\"R\" layout=\"tb\"><pageSet>{}</pageSet>{}</subform></template>",
        area("P", "", &content("10pt")),
        block("K", "10pt").repeat(20)
    );
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let template = Template::read(&tree, 0);
    let form = FormDom::from_xdp(xdp.as_bytes()).expect("merges");
    let within = |budget| lay_out_within(&template, &form, &LocaleSet::default(), &Pitch, budget);
    assert_eq!(within(30).err(), Some(LayoutError::TooLarge));
    assert!(within(100).is_ok());
}
