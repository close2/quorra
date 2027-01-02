//! The flat list against trees made by hand: what is left out, what an element is called, how a page's
//! text is put together, and what a bound says. Places and lengths are the test's own numbers.

use std::collections::HashMap;

use accesskit::{Node, NodeId, Rect, Role, Tree, TreeId, TreeUpdate};

use super::{Kind, MOST_WORDS, Told};

/// A tree of one page out of `nodes`, each with its number; the page holds `below`.
fn told(below: &[u64], nodes: Vec<(u64, Node)>) -> Told {
    let holds = |ids: &[u64]| ids.iter().map(|id| NodeId(*id)).collect::<Vec<_>>();
    let mut document = Node::new(Role::PdfRoot);
    document.set_children(holds(&[2]));
    let mut page = Node::new(Role::Document);
    page.set_label("page 1 of 1");
    page.set_children(holds(below));
    let mut all = vec![(NodeId(1), document), (NodeId(2), page)];
    all.extend(nodes.into_iter().map(|(id, node)| (NodeId(id), node)));
    let update = TreeUpdate {
        nodes: all,
        tree: Some(Tree::new(NodeId(1))),
        tree_id: TreeId::ROOT,
        focus: NodeId(1),
    };
    Told::read(&update, HashMap::new(), HashMap::new())
}

fn element(role: Role, name: &str, below: &[u64]) -> Node {
    let mut node = Node::new(role);
    if !name.is_empty() {
        node.set_label(name);
    }
    node.set_children(below.iter().map(|id| NodeId(*id)).collect::<Vec<_>>());
    node
}

/// Words ten high from (`x`, `y`), each of their letters five wide.
fn run(words: &str, x: f32, y: f32) -> Node {
    let count = u8::try_from(words.len()).expect("a short run");
    let mut node = Node::new(Role::TextRun);
    node.set_value(words);
    node.set_bounds(Rect {
        x0: f64::from(x),
        y0: f64::from(y),
        x1: f64::from(x + 5.0 * f32::from(count)),
        y1: f64::from(y + 10.0),
    });
    node.set_character_lengths(vec![1_u8; words.len()]);
    node.set_character_positions((0..count).map(|at| 5.0 * f32::from(at)).collect::<Vec<_>>());
    node.set_character_widths(vec![5.0_f32; words.len()]);
    node
}

fn named(told: &Told) -> Vec<(Kind, &str, bool)> {
    told.elements()
        .iter()
        .map(|element| (element.kind, element.name.as_str(), element.repeated))
        .collect()
}

/// A heading whose words all stand in a `Span` has them for its name, and the `Span` is marked as said.
#[test]
fn a_heading_is_called_by_everything_in_it() {
    let told = told(
        &[10, 11],
        vec![
            (10, element(Role::Heading, "Part", &[20, 12])),
            (12, element(Role::Label, "", &[21])),
            (20, run("Part ", 0.0, 0.0)),
            (21, run("One", 25.0, 0.0)),
            (11, element(Role::Paragraph, "It begins.", &[22])),
            (22, run("It begins.", 0.0, 30.0)),
        ],
    );
    assert_eq!(
        named(&told),
        [
            (Kind::Page, "page 1 of 1", false),
            (Kind::Heading, "Part One", false),
            (Kind::Words, "One", true),
            (Kind::Paragraph, "It begins.", false),
        ]
    );
    let page = told.page(0).expect("a page");
    assert_eq!(page.text, "Part One\nIt begins.");
    assert_eq!(page.lines, [0, 9]);
    assert_eq!(page.paragraphs, [0, 9]);
    assert_eq!(page.words(), [0, 5, 9, 12]);
    assert_eq!(told.elements()[1].text, (0, 8));
    assert_eq!(told.elements()[2].text, (5, 8));
    assert_eq!(told.elements()[3].text, (9, 19));
    assert_eq!(page.characters[5].bounds, [25.0, 0.0, 30.0, 10.0]);
}

/// A container is no element and what stands in it stands in its parent; a list inside an entry is not in
/// the entry's name.
#[test]
fn an_entry_is_called_by_what_it_says_without_the_list_in_it() {
    let told = told(
        &[10],
        vec![
            (10, element(Role::List, "", &[11])),
            (11, element(Role::ListItem, "", &[12, 13])),
            (12, element(Role::Label, "", &[20])),
            (13, element(Role::GenericContainer, "", &[14, 15])),
            (14, element(Role::Paragraph, "outer", &[21])),
            (15, element(Role::List, "", &[16])),
            (16, element(Role::ListItem, "inner", &[22])),
            (20, run("1.", 0.0, 0.0)),
            (21, run("outer", 20.0, 0.0)),
            (22, run("inner", 20.0, 20.0)),
        ],
    );
    assert_eq!(
        named(&told),
        [
            (Kind::Page, "page 1 of 1", false),
            (Kind::List, "", false),
            (Kind::ListItem, "1. outer", false),
            (Kind::Words, "1.", true),
            (Kind::Paragraph, "outer", true),
            (Kind::List, "", false),
            (Kind::ListItem, "inner", false),
        ]
    );
    assert_eq!(told.elements()[5].parent, Some(2));
}

/// Two lines of one paragraph are two lines and no two paragraphs, with a space where the document has
/// none; a picture's words stand in the text where the picture is, beside
/// the paragraph, and a section's title does not.
#[test]
fn a_line_ends_without_ending_the_paragraph() {
    let mut picture = element(Role::Image, "a boat", &[]);
    picture.set_bounds(Rect {
        x0: 0.0,
        y0: 40.0,
        x1: 50.0,
        y1: 90.0,
    });
    let told = told(
        &[10],
        vec![
            (10, element(Role::Region, "Harbours", &[11, 12])),
            (11, element(Role::Paragraph, "over the water", &[20, 21])),
            (12, picture),
            (20, run("over the", 0.0, 0.0)),
            (21, run("water", 0.0, 12.0)),
        ],
    );
    let page = told.page(0).expect("a page");
    assert_eq!(page.text, "over the water\na boat");
    assert_eq!(page.lines, [0, 9, 15]);
    assert_eq!(page.paragraphs, [0, 15]);
    assert_eq!(told.elements()[2].name, "over the water");
    assert_eq!(told.elements()[3].text, (15, 21));
}

/// A name longer than the bound is cut, and the cut is said beside it.
#[test]
fn a_name_that_is_cut_says_so() {
    let long = "é".repeat(MOST_WORDS);
    let told = told(&[10], vec![(10, element(Role::Image, &long, &[]))]);
    let picture = &told.elements()[1];
    assert_eq!(picture.name.len(), MOST_WORDS);
    assert_eq!(picture.description, super::BEGINNING);
}
